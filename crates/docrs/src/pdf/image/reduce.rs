//! Decoded pixels in display order, kept whole or reduced by area
//! averaging as the rows arrive, so a reduced picture holds no more than
//! two output rows of sums besides its output.

use super::{Image, Space, grow, too_large};
use crate::{Error, Result};

/// The planes of a decoded image. Each pixel arrives as its colour
/// samples followed by one opacity.
pub(super) struct Canvas {
    source: [u32; 2],
    size: [u32; 2],
    components: usize,
    color: Vec<u8>,
    alpha: Vec<u8>,
    reducer: Option<Reducer>,
    next: u32,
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
            size,
            components,
            color: Vec::new(),
            alpha: Vec::new(),
            reducer,
            next: 0,
        })
    }

    pub(super) fn reduces(&self) -> bool {
        self.reducer.is_some()
    }

    /// Row `y`; a reduced canvas takes its rows from the top, in order.
    pub(super) fn row(&mut self, y: u32, pixels: &[u8]) -> Result<()> {
        let stride = self.components + 1;
        if pixels.len() != self.source[0] as usize * stride {
            return Err(outside());
        }
        if self.reducer.is_none() {
            self.cover(y + 1)?;
            for (x, pixel) in pixels.chunks_exact(stride).enumerate() {
                self.put(x as u32, y, pixel)?;
            }
            return Ok(());
        }
        if y != self.next {
            return Err(Error::internal(
                "pdf_image_row_order",
                "a reduced image's rows out of order",
            ));
        }
        self.next += 1;
        let Some(reducer) = &mut self.reducer else {
            return Ok(());
        };
        for row in reducer.add(y, pixels) {
            self.emit(&row?)?;
        }
        Ok(())
    }

    /// One pixel of a canvas kept whole, whose rows down to `y` are
    /// covered.
    pub(super) fn put(&mut self, x: u32, y: u32, pixel: &[u8]) -> Result<()> {
        let at = y as usize * self.size[0] as usize + x as usize;
        let (color, alpha) = pixel.split_at(self.components);
        self.color
            .get_mut(at * self.components..(at + 1) * self.components)
            .ok_or_else(outside)?
            .copy_from_slice(color);
        *self.alpha.get_mut(at).ok_or_else(outside)? = alpha.first().copied().unwrap_or(0);
        Ok(())
    }

    /// Grows the planes to hold the first `rows` rows, so that memory
    /// follows the data read and not the size the header claims.
    pub(super) fn cover(&mut self, rows: u32) -> Result<()> {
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

    fn emit(&mut self, row: &[u8]) -> Result<()> {
        let y = u32::try_from(self.alpha.len() / self.size[0] as usize).map_err(|_| outside())?;
        self.cover(y + 1)?;
        let stride = self.components + 1;
        for (x, pixel) in row.chunks_exact(stride).enumerate() {
            self.put(x as u32, y, pixel)?;
        }
        Ok(())
    }

    /// The image, every row not delivered left transparent.
    pub(super) fn finish(mut self, space: Space) -> Result<Image> {
        if let Some(reducer) = self.reducer.take() {
            for row in reducer.finish() {
                self.emit(&row?)?;
            }
        }
        self.cover(self.size[1])?;
        let [width, height] = self.size;
        let mut image = Image::decoded(width, height, space, self.color, Some(self.alpha));
        if self.size != self.source {
            image.reduced_from = Some(self.source);
        }
        Ok(image)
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

/// The share of each source pixel along a side of `from` pixels reduced to
/// `to`: each output pixel averages the source area it covers.
fn shares(from: u32, to: u32) -> Result<Vec<Share>> {
    let scale = f64::from(from) / f64::from(to);
    let mut shares = Vec::new();
    shares
        .try_reserve_exact(from as usize)
        .map_err(|_| Error::out_of_memory("the shares of a reduced image"))?;
    shares.extend((0..from).map(|i| {
        let at = ((f64::from(i) / scale) as usize).min(to as usize - 1);
        let edge = (at + 1) as f64 * scale;
        let first = if at + 1 < to as usize && f64::from(i) + 1.0 > edge {
            (edge - f64::from(i)) as f32
        } else {
            1.0
        };
        Share { at, first }
    }));
    Ok(shares)
}

/// Area averaging over two output rows of sums: for each output pixel, the
/// covered area, the opacity times area, and each colour times opacity
/// times area, so that transparent pixels lend no colour.
struct Reducer {
    columns: Vec<Share>,
    rows: Vec<Share>,
    width: usize,
    components: usize,
    /// The output row `sums[0]` adds up.
    top: usize,
    height: usize,
    sums: [Vec<f32>; 2],
}

impl Reducer {
    fn new(source: [u32; 2], size: [u32; 2], components: usize) -> Result<Reducer> {
        let width = size[0] as usize;
        let len = width.checked_mul(components + 2).ok_or_else(too_large)?;
        let sums = || -> Result<Vec<f32>> {
            let mut sums = Vec::new();
            sums.try_reserve_exact(len)
                .map_err(|_| Error::out_of_memory("the sums of a reduced image row"))?;
            sums.resize(len, 0.0);
            Ok(sums)
        };
        Ok(Reducer {
            columns: shares(source[0], size[0])?,
            rows: shares(source[1], size[1])?,
            width,
            components,
            top: 0,
            height: size[1] as usize,
            sums: [sums()?, sums()?],
        })
    }

    /// Adds source row `y`, returning the output rows it completes.
    fn add(&mut self, y: u32, pixels: &[u8]) -> Vec<Result<Vec<u8>>> {
        let Some(&share) = self.rows.get(y as usize) else {
            return Vec::new();
        };
        let mut done = Vec::new();
        while self.top < share.at {
            done.push(self.shift());
        }
        self.accumulate(0, pixels, share.first);
        if share.first < 1.0 {
            self.accumulate(1, pixels, 1.0 - share.first);
        }
        done
    }

    fn finish(mut self) -> Vec<Result<Vec<u8>>> {
        (self.top..self.height).map(|_| self.shift()).collect()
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

    /// The finished top row, its sums cleared for the row after the next.
    fn shift(&mut self) -> Result<Vec<u8>> {
        let slot = self.components + 2;
        let mut row = Vec::new();
        row.try_reserve_exact(self.width * (self.components + 1))
            .map_err(|_| Error::out_of_memory("a reduced image row"))?;
        for sum in self.sums[0].chunks_exact(slot) {
            let &[area, opacity, ref colors @ ..] = sum else {
                continue;
            };
            for &color in colors {
                row.push(byte(if opacity > 0.0 { color / opacity } else { 0.0 }));
            }
            row.push(byte(if area > 0.0 { opacity / area } else { 0.0 }));
        }
        self.sums.swap(0, 1);
        self.sums[1].fill(0.0);
        self.top += 1;
        Ok(row)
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

    #[test]
    fn shares_cover_every_output_pixel_once() {
        for (from, to) in [(7, 3), (10, 5), (4000, 1999), (5, 4)] {
            let mut area = vec![0.0f64; to as usize];
            for share in shares(from, to).unwrap() {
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
