//! Sequential Huffman-coded JPEG (ITU T.81), decoded one row of MCUs at a
//! time into a [`Canvas`].

use super::super::reduce::Canvas;
use super::super::{be16, byte, bytes, malformed, zeroed};
use super::{IDCT, ZIGZAG};
use crate::Result;

/// The tables the segments before the scan define.
#[derive(Default)]
pub(super) struct Tables {
    /// Quantisation values in zig-zag order.
    quant: [Option<[u16; 64]>; 4],
    dc: [Option<Huffman>; 4],
    ac: [Option<Huffman>; 4],
    /// MCUs between restart markers; 0 for none.
    restart: u16,
}

pub(super) struct Component {
    pub(super) id: u8,
    pub(super) h: u8,
    pub(super) v: u8,
    pub(super) quant: u8,
}

/// How the decoded components become colour samples.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Transform {
    None,
    /// YCbCr to RGB.
    Ycc,
    /// YCCK to CMYK: the YCC to RGB, each less than 255.
    Ycck,
}

impl Tables {
    pub(super) fn quantisation(&mut self, segment: &[u8]) -> Result<()> {
        let mut at = 0;
        while at < segment.len() {
            let spec = byte(segment, at)?;
            let wide = spec >> 4 == 1;
            let size = if wide { 128 } else { 64 };
            let values = bytes(segment, at + 1, size)?;
            let mut table = [0u16; 64];
            for (i, value) in table.iter_mut().enumerate() {
                *value = if wide {
                    be16(values, i * 2)?
                } else {
                    byte(values, i)?.into()
                };
            }
            *self
                .quant
                .get_mut(usize::from(spec & 15))
                .ok_or_else(|| malformed("a JPEG quantisation table past 3"))? = Some(table);
            at += 1 + size;
        }
        Ok(())
    }

    pub(super) fn huffman(&mut self, segment: &[u8]) -> Result<()> {
        let mut at = 0;
        while at < segment.len() {
            let spec = byte(segment, at)?;
            let counts = bytes(segment, at + 1, 16)?;
            let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
            let values = bytes(segment, at + 17, total)?;
            let table = Huffman::new(counts, values)?;
            let slot = match spec >> 4 {
                0 => self.dc.get_mut(usize::from(spec & 15)),
                1 => self.ac.get_mut(usize::from(spec & 15)),
                _ => None,
            };
            *slot.ok_or_else(|| malformed("an invalid JPEG Huffman table"))? = Some(table);
            at += 17 + total;
        }
        Ok(())
    }

    pub(super) fn restart_interval(&mut self, segment: &[u8]) -> Result<()> {
        self.restart = be16(segment, 0)?;
        Ok(())
    }
}

/// A Huffman table: codes of up to eight bits looked up at once, longer
/// ones by length (T.81 F.2.2.3).
struct Huffman {
    /// For each eight-bit prefix, the code's length and value; length 0
    /// for a longer code.
    fast: Vec<(u8, u8)>,
    /// The largest code of each length, or -1.
    max: [i32; 17],
    /// The value index of each length's first code, less that code.
    offset: [i32; 17],
    values: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8], values: &[u8]) -> Result<Huffman> {
        let mut table = Huffman {
            fast: vec![(0, 0); 256],
            max: [-1; 17],
            offset: [0; 17],
            values: values.to_vec(),
        };
        let mut code = 0i32;
        let mut index = 0i32;
        for (length, &count) in (1..=16).zip(counts) {
            let count = i32::from(count);
            if count > 0 {
                if let Some(offset) = table.offset.get_mut(length) {
                    *offset = index - code;
                }
                for _ in 0..count {
                    if length <= 8 {
                        let shift = 8 - length;
                        let first = (code << shift) as usize;
                        let value = values.get(index as usize).copied().unwrap_or(0);
                        for slot in table.fast.iter_mut().skip(first).take(1 << shift) {
                            *slot = (length as u8, value);
                        }
                    }
                    code += 1;
                    index += 1;
                }
                if let Some(max) = table.max.get_mut(length) {
                    *max = code - 1;
                }
            }
            if code > 1 << length {
                return Err(malformed("an invalid JPEG Huffman table"));
            }
            code <<= 1;
        }
        Ok(table)
    }
}

/// The entropy-coded data, read bit by bit; past a marker it reads zeros,
/// and taking any of them marks the data as ending early.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    held: u64,
    count: u32,
    /// The zeros at the end of `held`.
    padding: u32,
    overrun: bool,
}

impl Bits<'_> {
    fn fill(&mut self) {
        while self.count <= 56 {
            let byte = match self.data.get(self.at) {
                Some(&0xFF) if self.data.get(self.at + 1) == Some(&0) => {
                    self.at += 2;
                    0xFF
                }
                Some(&0xFF) | None => {
                    self.padding += 8;
                    0
                }
                Some(&value) => {
                    self.at += 1;
                    value
                }
            };
            self.held |= u64::from(byte) << (56 - self.count);
            self.count += 8;
        }
    }

    fn peek(&mut self, n: u32) -> u32 {
        self.fill();
        (self.held >> (64 - n)) as u32
    }

    fn skip(&mut self, n: u32) {
        self.held <<= n;
        self.count -= n;
        self.overrun |= self.count < self.padding;
    }

    fn take(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let value = self.peek(n);
        self.skip(n);
        value
    }

    fn decode(&mut self, table: &Huffman) -> Result<u8> {
        let (length, value) = table
            .fast
            .get(self.peek(8) as usize)
            .copied()
            .unwrap_or_default();
        if length > 0 {
            self.skip(u32::from(length));
            return Ok(value);
        }
        for length in 9..=16 {
            let code = self.peek(length) as i32;
            let max = table.max.get(length as usize).copied().unwrap_or(-1);
            if code <= max {
                self.skip(length);
                let offset = table.offset.get(length as usize).copied().unwrap_or(0);
                return table
                    .values
                    .get((code + offset) as usize)
                    .copied()
                    .ok_or_else(|| malformed("the JPEG image data is corrupt"));
            }
        }
        Err(malformed("the JPEG image data is corrupt"))
    }

    /// A signed value of `size` bits (T.81 F.2.2.1 EXTEND).
    fn signed(&mut self, size: u8) -> i32 {
        let size = u32::from(size.min(16));
        let value = self.take(size) as i32;
        if size > 0 && value < 1 << (size - 1) {
            value - (1 << size) + 1
        } else {
            value
        }
    }

    /// Past the restart marker the data should reach next.
    fn restart(&mut self) {
        self.held = 0;
        self.count = 0;
        self.padding = 0;
        while self.data.get(self.at) == Some(&0xFF) {
            self.at += 1;
        }
        if self
            .data
            .get(self.at)
            .is_some_and(|m| (0xD0..=0xD7).contains(m))
        {
            self.at += 1;
        }
    }
}

/// One component of the scan, with its tables and a row of MCUs' samples.
struct Plane<'a> {
    h: usize,
    v: usize,
    quant: &'a [u16; 64],
    dc: &'a Huffman,
    ac: &'a Huffman,
    predictor: i32,
    stride: usize,
    samples: Vec<u8>,
}

/// Decodes the scan whose header starts at `at`, passing each row of
/// pixels, its colour samples each followed by an opaque alpha, to
/// `canvas`.
pub(super) fn decode(
    data: &[u8],
    at: usize,
    size: [u32; 2],
    components: &[Component],
    tables: &Tables,
    transform: Transform,
    canvas: &mut Canvas,
) -> Result<()> {
    let length = usize::from(be16(data, at)?);
    let header = bytes(data, at + 2, length.saturating_sub(2))?;
    let count = usize::from(byte(header, 0)?);
    if count != components.len() {
        return Err(malformed("the JPEG scan does not hold every component"));
    }
    if components
        .iter()
        .any(|c| !(1..=4).contains(&c.h) || !(1..=4).contains(&c.v))
    {
        return Err(malformed("an invalid JPEG sampling factor"));
    }
    let single = count == 1;
    let blocks: u32 = components
        .iter()
        .map(|c| u32::from(c.h) * u32::from(c.v))
        .sum();
    if !single && blocks > 10 {
        return Err(malformed("a JPEG MCU of more than ten blocks"));
    }
    let mut planes = Vec::new();
    for (i, component) in components.iter().enumerate() {
        let id = byte(header, 1 + i * 2)?;
        let selectors = byte(header, 2 + i * 2)?;
        if id != component.id {
            return Err(malformed("the JPEG scan lists its components out of order"));
        }
        let (h, v) = if single {
            (1, 1)
        } else {
            (usize::from(component.h), usize::from(component.v))
        };
        planes.push(Plane {
            h,
            v,
            quant: tables
                .quant
                .get(usize::from(component.quant))
                .and_then(Option::as_ref)
                .ok_or_else(|| malformed("a JPEG quantisation table is missing"))?,
            dc: huffman(&tables.dc, selectors >> 4)?,
            ac: huffman(&tables.ac, selectors & 15)?,
            predictor: 0,
            stride: 0,
            samples: Vec::new(),
        });
    }
    let hmax = planes.iter().map(|p| p.h).max().unwrap_or(1);
    let vmax = planes.iter().map(|p| p.v).max().unwrap_or(1);
    let [width, height] = size.map(|side| side as usize);
    let columns = width.div_ceil(8 * hmax);
    let rows = height.div_ceil(8 * vmax);
    for plane in &mut planes {
        plane.stride = columns * plane.h * 8;
        plane.samples = zeroed(plane.stride * plane.v * 8)?;
    }
    let mut bits = Bits {
        data: data.get(at + length..).unwrap_or_default(),
        at: 0,
        held: 0,
        count: 0,
        padding: 0,
        overrun: false,
    };
    let channels = components.len() + 1;
    let mut line = zeroed(width * channels)?;
    let mut decoded = 0usize;
    for row in 0..rows {
        for column in 0..columns {
            if tables.restart > 0
                && decoded > 0
                && decoded.is_multiple_of(usize::from(tables.restart))
            {
                bits.restart();
                planes.iter_mut().for_each(|p| p.predictor = 0);
            }
            for plane in &mut planes {
                for by in 0..plane.v {
                    for bx in 0..plane.h {
                        let block = read_block(&mut bits, plane)?;
                        let x = (column * plane.h + bx) * 8;
                        let y = by * 8;
                        put_block(&block, plane, x, y);
                    }
                }
            }
            if bits.overrun {
                return Err(malformed("the JPEG image data ends early"));
            }
            decoded += 1;
        }
        for dy in 0..8 * vmax {
            let y = row * 8 * vmax + dy;
            if y >= height {
                break;
            }
            for (x, pixel) in line.chunks_exact_mut(channels).enumerate() {
                for (sample, plane) in pixel.iter_mut().zip(&planes) {
                    let at = dy * plane.v / vmax * plane.stride + x * plane.h / hmax;
                    *sample = plane.samples.get(at).copied().unwrap_or(0);
                }
                match transform {
                    Transform::None => {}
                    Transform::Ycc => ycc_to_rgb(pixel),
                    Transform::Ycck => {
                        ycc_to_rgb(pixel);
                        pixel.iter_mut().take(3).for_each(|v| *v = u8::MAX - *v);
                    }
                }
                if let Some(alpha) = pixel.last_mut() {
                    *alpha = u8::MAX;
                }
            }
            canvas.row(y as u32, &line)?;
        }
    }
    Ok(())
}

fn huffman(list: &[Option<Huffman>; 4], at: u8) -> Result<&Huffman> {
    list.get(usize::from(at))
        .and_then(Option::as_ref)
        .ok_or_else(|| malformed("a JPEG Huffman table is missing"))
}

/// One block's coefficients, dequantised, in natural order.
fn read_block(bits: &mut Bits, plane: &mut Plane) -> Result<[f32; 64]> {
    let mut block = [0f32; 64];
    let size = bits.decode(plane.dc)?;
    plane.predictor = plane.predictor.wrapping_add(bits.signed(size));
    let quant = |k: usize| f32::from(plane.quant.get(k).copied().unwrap_or(0));
    if let Some(dc) = block.first_mut() {
        *dc = plane.predictor as f32 * quant(0);
    }
    let mut k = 1;
    while k < 64 {
        let symbol = bits.decode(plane.ac)?;
        let (run, size) = (usize::from(symbol >> 4), symbol & 15);
        if size == 0 {
            if run != 15 {
                break;
            }
            k += 16;
            continue;
        }
        k += run;
        let natural = ZIGZAG
            .get(k)
            .ok_or_else(|| malformed("the JPEG image data is corrupt"))?;
        if let Some(slot) = block.get_mut(usize::from(*natural)) {
            *slot = bits.signed(size) as f32 * quant(k);
        }
        k += 1;
    }
    Ok(block)
}

/// The block's samples, by the inverse DCT, at `x`, `y` in the plane.
fn put_block(block: &[f32; 64], plane: &mut Plane, x: usize, y: usize) {
    let mut rows = [0f32; 64];
    for (out, coefficients) in rows
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(block.as_chunks::<8>().0.iter())
    {
        for (value, basis) in out.iter_mut().zip(IDCT.as_chunks::<8>().0.iter()) {
            *value = coefficients.iter().zip(basis).map(|(c, b)| c * b).sum();
        }
    }
    for column in 0..8 {
        for (row, basis) in IDCT.as_chunks::<8>().0.iter().enumerate() {
            let value: f32 = rows
                .iter()
                .skip(column)
                .step_by(8)
                .zip(basis)
                .map(|(r, b)| r * b)
                .sum();
            let at = (y + row) * plane.stride + x + column;
            if let Some(sample) = plane.samples.get_mut(at) {
                *sample = (value + 128.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

fn ycc_to_rgb(pixel: &mut [u8]) {
    let [y, cb, cr, ..] = *pixel else {
        return;
    };
    let (y, cb, cr) = (f32::from(y), f32::from(cb) - 128.0, f32::from(cr) - 128.0);
    let rgb = [
        y + 1.402 * cr,
        y - 0.344_136 * cb - 0.714_136 * cr,
        y + 1.772 * cb,
    ];
    for (sample, value) in pixel.iter_mut().zip(rgb) {
        *sample = (value + 0.5).clamp(0.0, 255.0) as u8;
    }
}
