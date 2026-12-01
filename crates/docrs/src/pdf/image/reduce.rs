//! Decoded pixels in display order, kept whole or reduced by area
//! averaging as the rows arrive. A reduced picture holds its output, two
//! output rows of sums, one output row and a share per source column.

use super::{Image, Space, grow, too_large};
use crate::{Error, Result};

/// The planes of a decoded image. Each pixel arrives as its colour
/// samples followed by one opacity.
pub(super) struct Canvas {
    source: [u32; 2],
    planes: Planes,
    reducer: Option<Reducer>,
    next: u32,
}

/// The output's colour and opacity, rows from the top.
struct Planes {
    size: [u32; 2],
    components: usize,
    color: Vec<u8>,
    alpha: Vec<u8>,
    /// Rows a reducer has delivered.
    filled: u32,
}

impl Canvas {
    /// A `source`-sized image of `components` colour samples per pixel,
    /// drawn at `size`: smaller reduces it.
    pub(super) fn new(source: [u32; 2], size: [u32; 2], components: usize) -> Result<Canvas> {
        let reducer = if size == source {
            None
        } else {
            Some(Reducer::new(source, size, components)?)
        };
        Ok(Canvas {
            source,
            planes: Planes {
                size,
                components,
                color: Vec::new(),
                alpha: Vec::new(),
                filled: 0,
            },
            reducer,
            next: 0,
        })
    }

    pub(super) fn reduces(&self) -> bool {
        self.reducer.is_some()
    }

    /// Row `y`; a reduced canvas takes its rows from the top, in order.
    pub(super) fn row(&mut self, y: u32, pixels: &[u8]) -> Result<()> {
        let stride = self.planes.components + 1;
        if pixels.len() != self.source[0] as usize * stride {
            return Err(outside());
        }
        let planes = &mut self.planes;
        let Some(reducer) = &mut self.reducer else {
            planes.cover(y + 1)?;
            for (x, pixel) in pixels.chunks_exact(stride).enumerate() {
                planes.put(x as u32, y, pixel)?;
            }
            return Ok(());
        };
        if y != self.next {
            return Err(Error::internal(
                "pdf_image_row_order",
                "a reduced image's rows out of order",
            ));
        }
        self.next += 1;
        reducer.add(y, pixels, &mut |row| planes.push(row))
    }

    /// One pixel of a canvas kept whole, whose rows down to `y` are
    /// covered.
    pub(super) fn put(&mut self, x: u32, y: u32, pixel: &[u8]) -> Result<()> {
        self.planes.put(x, y, pixel)
    }

    /// Grows the planes to hold the first `rows` rows, so that memory
    /// follows the data read and not the size the header claims.
    pub(super) fn cover(&mut self, rows: u32) -> Result<()> {
        self.planes.cover(rows)
    }

    /// The image, every row not delivered left transparent.
    pub(super) fn finish(mut self, space: Space) -> Result<Image> {
        let planes = &mut self.planes;
        if let Some(reducer) = &mut self.reducer {
            reducer.finish(&mut |row| planes.push(row))?;
        }
        planes.cover(planes.size[1])?;
        let [width, height] = planes.size;
        let reduced = planes.size != self.source;
        let mut image = Image::decoded(
            width,
            height,
            space,
            std::mem::take(&mut planes.color),
            Some(std::mem::take(&mut planes.alpha)),
        );
        if reduced {
            image.reduced_from = Some(self.source);
        }
        Ok(image)
    }
}

impl Planes {
    fn put(&mut self, x: u32, y: u32, pixel: &[u8]) -> Result<()> {
        let at = y as usize * self.size[0] as usize + x as usize;
        let (color, alpha) = pixel.split_at(self.components);
        self.color
            .get_mut(at * self.components..(at + 1) * self.components)
            .ok_or_else(outside)?
            .copy_from_slice(color);
        *self.alpha.get_mut(at).ok_or_else(outside)? = alpha.first().copied().unwrap_or(0);
        Ok(())
    }

    fn cover(&mut self, rows: u32) -> Result<()> {
        let pixels = |rows: u32| {
            (self.size[0] as usize)
                .checked_mul(rows.min(self.size[1]) as usize)
                .ok_or_else(too_large)
        };
        let (len, full) = (pixels(rows)?, pixels(self.size[1])?);
        let scale = |n: usize| n.checked_mul(self.components).ok_or_else(too_large);
        grow(&mut self.alpha, len, full)?;
        grow(&mut self.color, scale(len)?, scale(full)?)
    }

    /// The next row from the top.
    fn push(&mut self, row: &[u8]) -> Result<()> {
        let y = self.filled;
        self.cover(y + 1)?;
        let stride = self.components + 1;
        for (x, pixel) in row.chunks_exact(stride).enumerate() {
            self.put(x as u32, y, pixel)?;
        }
        self.filled += 1;
        Ok(())
    }
}

fn outside() -> Error {
    Error::internal(
        "pdf_image_pixel_outside",
        "a decoded pixel outside its image",
    )
}

/// Where one source column or row falls in the output: the output index
/// it starts in and the share of it there; the rest falls in the next.
#[derive(Clone, Copy)]
struct Share {
    at: usize,
    first: f32,
}

/// The share of source pixel `i` along a side of `from` pixels reduced to
/// `to`: each output pixel averages the source area it covers.
fn share(i: u32, from: u32, to: u32) -> Share {
    let scale = f64::from(from) / f64::from(to);
    let at = ((f64::from(i) / scale) as usize).min(to as usize - 1);
    let edge = (at + 1) as f64 * scale;
    let first = if at + 1 < to as usize && f64::from(i) + 1.0 > edge {
        (edge - f64::from(i)) as f32
    } else {
        1.0
    };
    Share { at, first }
}

/// `len` copies of `value`, or `out_of_memory`.
fn filled<T: Clone>(len: usize, value: T) -> Result<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(len)
        .map_err(|_| Error::out_of_memory("a reduced image row"))?;
    out.resize(len, value);
    Ok(out)
}

/// Area averaging over two output rows of sums: for each output pixel, the
/// covered area, the opacity times area, and each colour times opacity
/// times area, so that transparent pixels lend no colour.
struct Reducer {
    columns: Vec<Share>,
    /// Source and output rows.
    heights: [u32; 2],
    components: usize,
    /// The output row `sums[0]` adds up.
    top: usize,
    sums: [Vec<f32>; 2],
    row: Vec<u8>,
}

impl Reducer {
    fn new(source: [u32; 2], size: [u32; 2], components: usize) -> Result<Reducer> {
        let width = size[0] as usize;
        let len = width.checked_mul(components + 2).ok_or_else(too_large)?;
        let mut columns = filled(source[0] as usize, Share { at: 0, first: 1.0 })?;
        for (i, column) in (0..source[0]).zip(&mut columns) {
            *column = share(i, source[0], size[0]);
        }
        Ok(Reducer {
            columns,
            heights: [source[1], size[1]],
            components,
            top: 0,
            sums: [filled(len, 0.0)?, filled(len, 0.0)?],
            row: filled(width * (components + 1), 0)?,
        })
    }

    /// Adds source row `y`, passing each output row it completes to `emit`.
    fn add(
        &mut self,
        y: u32,
        pixels: &[u8],
        emit: &mut dyn FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let [from, to] = self.heights;
        if y >= from {
            return Ok(());
        }
        let share = share(y, from, to);
        while self.top < share.at {
            self.shift(emit)?;
        }
        self.accumulate(0, pixels, share.first);
        if share.first < 1.0 {
            self.accumulate(1, pixels, 1.0 - share.first);
        }
        Ok(())
    }

    fn finish(&mut self, emit: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        while self.top < self.heights[1] as usize {
            self.shift(emit)?;
        }
        Ok(())
    }

    fn accumulate(&mut self, which: usize, pixels: &[u8], weight: f32) {
        let stride = self.components + 1;
        let slot = self.components + 2;
        let components = self.components;
        let Some(sums) = self.sums.get_mut(which) else {
            return;
        };
        for (pixel, share) in pixels.chunks_exact(stride).zip(&self.columns) {
            let (color, alpha) = pixel.split_at(components);
            let alpha = f32::from(alpha.first().copied().unwrap_or(0));
            for (at, area) in [
                (share.at, weight * share.first),
                (share.at + 1, weight * (1.0 - share.first)),
            ] {
                if area <= 0.0 {
                    continue;
                }
                let Some(sum) = sums.get_mut(at * slot..(at + 1) * slot) else {
                    continue;
                };
                let [covered, opacity, colors @ ..] = sum else {
                    continue;
                };
                *covered += area;
                *opacity += area * alpha;
                for (total, &value) in colors.iter_mut().zip(color) {
                    *total += area * alpha * f32::from(value);
                }
            }
        }
    }

    /// Emits the finished top row and clears its sums for the row after
    /// the next.
    fn shift(&mut self, emit: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        let slot = self.components + 2;
        let mut out = self.row.iter_mut();
        for sum in self.sums[0].chunks_exact(slot) {
            let &[area, opacity, ref colors @ ..] = sum else {
                continue;
            };
            let opacity_of = |color: f32| if opacity > 0.0 { color / opacity } else { 0.0 };
            let values = colors.iter().map(|&c| byte(opacity_of(c)));
            for value in values.chain([byte(if area > 0.0 { opacity / area } else { 0.0 })]) {
                if let Some(slot) = out.next() {
                    *slot = value;
                }
            }
        }
        emit(&self.row)?;
        self.sums.swap(0, 1);
        self.sums[1].fill(0.0);
        self.top += 1;
        Ok(())
    }
}

fn byte(value: f32) -> u8 {
    (value + 0.5).clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reduce(source: [u32; 2], size: [u32; 2], rows: &[Vec<u8>]) -> Image {
        let mut canvas = Canvas::new(source, size, 1).unwrap();
        for (y, row) in rows.iter().enumerate() {
            canvas.row(y as u32, row).unwrap();
        }
        canvas.finish(Space::Gray).unwrap()
    }

    fn grey(image: &Image) -> &[u8] {
        match &image.samples {
            super::super::Samples::Raw(samples) => samples,
            _ => panic!("not decoded"),
        }
    }

    #[test]
    fn each_output_pixel_averages_the_area_it_covers() {
        let row = |values: &[u8]| values.iter().flat_map(|&v| [v, 255]).collect::<Vec<u8>>();
        let image = reduce(
            [4, 2],
            [2, 1],
            &[row(&[0, 100, 200, 40]), row(&[20, 80, 0, 0])],
        );
        assert_eq!(grey(&image), [50, 60]);
        assert!(image.alpha.is_none());
        assert_eq!(image.reduced_from, Some([4, 2]));

        let image = reduce([3, 1], [2, 1], &[row(&[0, 90, 180])]);
        assert_eq!(grey(&image), [30, 150]);
    }

    #[test]
    fn transparent_pixels_lend_no_colour() {
        let image = reduce([2, 1], [1, 1], &[vec![200, 255, 0, 0]]);
        assert_eq!(grey(&image), [200]);
        assert_eq!(image.alpha.as_deref(), Some(&[128][..]));
    }

    /// The bytes a canvas's buffers hold.
    fn held(canvas: &Canvas) -> usize {
        let planes = canvas.planes.color.capacity() + canvas.planes.alpha.capacity();
        planes
            + canvas.reducer.as_ref().map_or(0, |r| {
                r.columns.capacity() * size_of::<Share>()
                    + r.sums.iter().map(|s| s.capacity() * 4).sum::<usize>()
                    + r.row.capacity()
            })
    }

    #[test]
    fn a_reduced_canvas_holds_its_output_and_a_few_rows_whatever_its_shape() {
        for (source, size) in [
            ([1, 400_000], [1, 100_000]),
            ([400, 1_000], [200, 500]),
            ([65_535, 4], [32_767, 2]),
        ] {
            let mut canvas = Canvas::new(source, size, 3).unwrap();
            let row = vec![200u8; source[0] as usize * 4];
            for y in 0..source[1] {
                canvas.row(y, &row).unwrap();
            }
            let output = (size[0] * size[1]) as usize * 4;
            let columns = source[0] as usize * size_of::<Share>();
            let rows = size[0] as usize * (2 * 5 * 4 + 4);
            assert!(
                held(&canvas) <= output + columns + rows,
                "{source:?}: {} bytes for {output} of output",
                held(&canvas)
            );
            let image = canvas.finish(Space::Rgb).unwrap();
            assert_eq!([image.width, image.height], size);
            assert!(grey(&image).iter().all(|&v| v == 200));
        }
    }

    #[test]
    fn shares_cover_every_output_pixel_once() {
        for (from, to) in [(7, 3), (10, 5), (4000, 1999), (5, 4)] {
            let mut area = vec![0.0f64; to as usize];
            for share in (0..from).map(|i| share(i, from, to)) {
                *area.get_mut(share.at).unwrap() += f64::from(share.first);
                if share.first < 1.0 {
                    *area.get_mut(share.at + 1).unwrap() += f64::from(1.0 - share.first);
                }
            }
            let scale = f64::from(from) / f64::from(to);
            assert!(area.iter().all(|a| (a - scale).abs() < 1e-3), "{area:?}");
        }
    }
}
