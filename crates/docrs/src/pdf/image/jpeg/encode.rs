//! Baseline JPEG of grey or RGB samples: YCbCr without chroma subsampling,
//! the example tables of ITU T.81 Annex K scaled to a quality.

use super::{IDCT, ZIGZAG};
use crate::{Error, Result};

/// The quality reduced pictures are encoded at, on the usual 1 to 100 scale
/// of the Annex K tables (50 the tables as they are, 100 all ones).
pub(super) const QUALITY: u32 = 90;

const LUMA_QUANT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const CHROMA_QUANT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

const LUMA_DC: ([u8; 16], &[u8]) = (
    [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
);

const CHROMA_DC: ([u8; 16], &[u8]) = (
    [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
);

const LUMA_AC: ([u8; 16], &[u8]) = (
    [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7D],
    &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52,
        0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6,
        0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3,
        0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8,
        0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
    ],
);

const CHROMA_AC: ([u8; 16], &[u8]) = (
    [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
    &[
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
        0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33,
        0x52, 0xF0, 0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18,
        0x19, 0x1A, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44,
        0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63,
        0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A,
        0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97,
        0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4,
        0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA,
        0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7,
        0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
    ],
);

/// A component's tables: quantisation in zig-zag order, and the code and
/// length of each DC and AC symbol.
struct Tables {
    quant: [f32; 64],
    dc: Vec<(u16, u8)>,
    ac: Vec<(u16, u8)>,
}

fn codes((counts, values): ([u8; 16], &[u8])) -> Vec<(u16, u8)> {
    let mut table = vec![(0, 0); 256];
    let mut code = 0u16;
    let mut values = values.iter();
    for (length, &count) in (1..=16u8).zip(&counts) {
        for _ in 0..count {
            if let Some(slot) = values.next().and_then(|&v| table.get_mut(usize::from(v))) {
                *slot = (code, length);
            }
            code += 1;
        }
        code <<= 1;
    }
    table
}

/// The base table scaled to `quality`, in zig-zag order.
fn scaled(base: &[u8; 64], quality: u32) -> [u8; 64] {
    let scale = if quality < 50 {
        5000 / quality
    } else {
        200 - quality * 2
    };
    let mut table = [0u8; 64];
    for (slot, &natural) in table.iter_mut().zip(&ZIGZAG) {
        let value = base.get(usize::from(natural)).copied().unwrap_or(1);
        *slot = ((u32::from(value) * scale + 50) / 100).clamp(1, 255) as u8;
    }
    table
}

/// `samples`, `components` (1 or 3) to a pixel, as a baseline JPEG.
pub(super) fn encode(
    width: u32,
    height: u32,
    components: usize,
    samples: &[u8],
) -> Result<Vec<u8>> {
    let luma = scaled(&LUMA_QUANT, QUALITY);
    let chroma = scaled(&CHROMA_QUANT, QUALITY);
    let mut out = Vec::new();
    extend(&mut out, &[0xFF, 0xD8])?;
    segment(&mut out, 0xDB, &[&[0], &luma, &[1], &chroma])?;
    let mut frame = vec![8];
    frame.extend_from_slice(&(height as u16).to_be_bytes());
    frame.extend_from_slice(&(width as u16).to_be_bytes());
    frame.push(components as u8);
    for id in 0..components as u8 {
        frame.extend_from_slice(&[id + 1, 0x11, id.min(1)]);
    }
    segment(&mut out, 0xC0, &[&frame])?;
    for (class, (counts, values)) in [
        (0x00, LUMA_DC),
        (0x10, LUMA_AC),
        (0x01, CHROMA_DC),
        (0x11, CHROMA_AC),
    ] {
        segment(&mut out, 0xC4, &[&[class], &counts, values])?;
    }
    let mut scan = vec![components as u8];
    for id in 0..components as u8 {
        scan.extend_from_slice(&[id + 1, if id == 0 { 0x00 } else { 0x11 }]);
    }
    scan.extend_from_slice(&[0, 63, 0]);
    segment(&mut out, 0xDA, &[&scan])?;
    let tables = [
        Tables {
            quant: luma.map(f32::from),
            dc: codes(LUMA_DC),
            ac: codes(LUMA_AC),
        },
        Tables {
            quant: chroma.map(f32::from),
            dc: codes(CHROMA_DC),
            ac: codes(CHROMA_AC),
        },
    ];
    let mut bits = Writer {
        out,
        held: 0,
        count: 0,
    };
    let mut predictors = [0i32; 3];
    let (width, height) = (width as usize, height as usize);
    for top in (0..height).step_by(8) {
        for left in (0..width).step_by(8) {
            let blocks = gather(samples, width, height, components, left, top)?;
            for (c, block) in blocks.iter().take(components).enumerate() {
                let table = if c == 0 { &tables[0] } else { &tables[1] };
                let predictor = predictors.get_mut(c).ok_or_else(|| {
                    Error::internal("pdf_jpeg_component", "a JPEG of more than three components")
                })?;
                bits.block(&forward(block), table, predictor)?;
            }
        }
    }
    let mut out = bits.finish()?;
    extend(&mut out, &[0xFF, 0xD9])?;
    Ok(out)
}

/// `bytes` appended, or `out_of_memory`.
fn extend(out: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    out.try_reserve(bytes.len())
        .map_err(|_| Error::out_of_memory("an encoded JPEG"))?;
    out.extend_from_slice(bytes);
    Ok(())
}

/// A marker segment of the concatenated `parts`.
fn segment(out: &mut Vec<u8>, marker: u8, parts: &[&[u8]]) -> Result<()> {
    let length: usize = parts.iter().map(|p| p.len()).sum::<usize>() + 2;
    extend(out, &[0xFF, marker])?;
    extend(out, &(length as u16).to_be_bytes())?;
    parts.iter().try_for_each(|part| extend(out, part))
}

/// The 8 × 8 block at `left`, `top` of each component as Y, Cb, Cr (or
/// grey) less 128, its edge pixels repeated past the image.
fn gather(
    samples: &[u8],
    width: usize,
    height: usize,
    components: usize,
    left: usize,
    top: usize,
) -> Result<[[f32; 64]; 3]> {
    let mut blocks = [[0f32; 64]; 3];
    for i in 0..64 {
        let x = (left + i % 8).min(width - 1);
        let y = (top + i / 8).min(height - 1);
        let at = (y * width + x) * components;
        let pixel = samples
            .get(at..at + components)
            .ok_or_else(|| Error::internal("pdf_jpeg_samples", "fewer samples than pixels"))?;
        let values = match *pixel {
            [r, g, b] => {
                let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
                [
                    0.299 * r + 0.587 * g + 0.114 * b - 128.0,
                    -0.168_736 * r - 0.331_264 * g + 0.5 * b,
                    0.5 * r - 0.418_688 * g - 0.081_312 * b,
                ]
            }
            [grey, ..] => [f32::from(grey) - 128.0, 0.0, 0.0],
            [] => [0.0; 3],
        };
        for (block, value) in blocks.iter_mut().zip(values) {
            if let Some(slot) = block.get_mut(i) {
                *slot = value;
            }
        }
    }
    Ok(blocks)
}

/// The forward DCT of a block, in natural order: the transpose of the
/// inverse's basis.
fn forward(block: &[f32; 64]) -> [f32; 64] {
    let mut rows = [0f32; 64];
    for (out, samples) in rows
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(block.as_chunks::<8>().0.iter())
    {
        for (u, value) in out.iter_mut().enumerate() {
            *value = samples
                .iter()
                .zip(IDCT.iter().skip(u).step_by(8))
                .map(|(s, b)| s * b)
                .sum();
        }
    }
    let mut out = [0f32; 64];
    for (v, row) in out.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        for (u, value) in row.iter_mut().enumerate() {
            *value = rows
                .iter()
                .skip(u)
                .step_by(8)
                .zip(IDCT.iter().skip(v).step_by(8))
                .map(|(r, b)| r * b)
                .sum();
        }
    }
    out
}

/// The bits a value's magnitude takes (T.81 F.1.2.1).
fn category(value: i32) -> u8 {
    (32 - value.unsigned_abs().leading_zeros()) as u8
}

/// Entropy-coded data with its 0xFF bytes stuffed.
struct Writer {
    out: Vec<u8>,
    held: u32,
    count: u32,
}

impl Writer {
    fn put(&mut self, (code, length): (u16, u8)) -> Result<()> {
        self.bits(u32::from(code), u32::from(length))
    }

    fn bits(&mut self, value: u32, length: u32) -> Result<()> {
        self.held = (self.held << length) | (value & ((1 << length) - 1));
        self.count += length;
        while self.count >= 8 {
            let byte = (self.held >> (self.count - 8)) as u8;
            let stuffed: &[u8] = if byte == 0xFF { &[0xFF, 0] } else { &[byte] };
            extend(&mut self.out, stuffed)?;
            self.count -= 8;
        }
        self.held &= (1 << self.count) - 1;
        Ok(())
    }

    fn block(
        &mut self,
        coefficients: &[f32; 64],
        table: &Tables,
        predictor: &mut i32,
    ) -> Result<()> {
        let mut quantised = [0i32; 64];
        for ((slot, &natural), q) in quantised.iter_mut().zip(&ZIGZAG).zip(&table.quant) {
            let value = coefficients
                .get(usize::from(natural))
                .copied()
                .unwrap_or(0.0);
            *slot = (value / q).round() as i32;
        }
        let [dc, ac @ ..] = quantised;
        let diff = dc - *predictor;
        *predictor = dc;
        let size = category(diff);
        self.put(table.dc.get(usize::from(size)).copied().unwrap_or_default())?;
        self.magnitude(diff, size)?;
        let mut run = 0;
        for value in ac {
            if value == 0 {
                run += 1;
                continue;
            }
            while run >= 16 {
                self.put(table.ac.get(0xF0).copied().unwrap_or_default())?;
                run -= 16;
            }
            let size = category(value);
            let symbol = (run << 4) | usize::from(size);
            self.put(table.ac.get(symbol).copied().unwrap_or_default())?;
            self.magnitude(value, size)?;
            run = 0;
        }
        if run > 0 {
            self.put(table.ac.first().copied().unwrap_or_default())?;
        }
        Ok(())
    }

    fn magnitude(&mut self, value: i32, size: u8) -> Result<()> {
        if size == 0 {
            return Ok(());
        }
        let bits = if value < 0 { value - 1 } else { value };
        self.bits(bits as u32, u32::from(size))
    }

    /// The data, its last byte padded with ones.
    fn finish(mut self) -> Result<Vec<u8>> {
        if self.count > 0 {
            let pad = 8 - self.count;
            self.bits((1 << pad) - 1, pad)?;
        }
        Ok(self.out)
    }
}
