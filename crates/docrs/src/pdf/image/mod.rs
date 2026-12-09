#![warn(clippy::indexing_slicing)]

mod bmp;
mod gif;
mod jpeg;
mod png;
mod reduce;
#[cfg(any(test, feature = "test-support"))]
mod sample;

use std::cell::Cell;
use std::collections::BTreeMap;

use super::limits::PdfLimits;
use super::writer::{Dict, Object, Ref, Writer, count, name};
use crate::{Error, ErrorDetails, Result};

#[cfg(any(test, feature = "test-support"))]
pub(crate) use self::sample::image_document;

pub(crate) const UNSUPPORTED: &str = "pdf_image_unsupported";
pub(crate) const MALFORMED: &str = "pdf_image_malformed";
pub(crate) const PROFILE_IGNORED: &str = "pdf_image_profile_ignored";
pub(crate) const ANIMATED: &str = "pdf_image_animated";

#[derive(Debug)]
pub(crate) struct Image {
    width: u32,
    height: u32,
    space: Space,
    samples: Samples,
    inverted: bool,
    alpha: Option<Vec<u8>>,
    warnings: Vec<&'static str>,
    reduced_from: Option<[u32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Space {
    Gray,
    Rgb,
    Cmyk,
    Indexed(Vec<u8>),
}

#[derive(Debug)]
enum Samples {
    Dct(Vec<u8>),
    Png(Vec<u8>),
    Raw(Vec<u8>),
}

impl Space {
    fn components(&self) -> u32 {
        match self {
            Space::Gray | Space::Indexed(_) => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
        }
    }

    fn object(&self) -> Result<Object> {
        Ok(match self {
            Space::Gray => name("DeviceGray"),
            Space::Rgb => name("DeviceRGB"),
            Space::Cmyk => name("DeviceCMYK"),
            Space::Indexed(palette) => vec![
                name("Indexed"),
                name("DeviceRGB"),
                count((palette.len() / 3).saturating_sub(1))?,
                Object::Bytes(palette.clone()),
            ]
            .into(),
        })
    }
}

impl Image {
    fn read(data: &[u8], budget: &Budget) -> Result<Image> {
        match format(data) {
            Format::Png => png::read(data, budget),
            Format::Jpeg => jpeg::read(data, budget),
            Format::Gif => gif::read(data, budget),
            Format::Bmp => bmp::read(data, budget),
            Format::Other(what) => Err(unsupported(what)),
        }
    }

    pub(crate) fn write(&self, writer: &mut Writer, interpolate: bool) -> Result<Ref> {
        let mut dict = self.xobject(&self.space)?;
        if interpolate {
            dict.set("Interpolate", true);
        }
        if self.inverted {
            let decode: Vec<Object> = (0..self.space.components())
                .flat_map(|_| [1.into(), 0.into()])
                .collect();
            dict.set("Decode", decode);
        }
        let reduced = self.reduced_from.is_some();
        if let Some(alpha) = &self.alpha {
            let mask = writer.alloc()?;
            let mask_dict = self.xobject(&Space::Gray)?;
            if reduced {
                self.write_predicted(writer, mask, mask_dict, alpha, 1)?;
            } else {
                writer.stream(mask, mask_dict, alpha)?;
            }
            dict.set("SMask", mask);
        }
        let at = writer.alloc()?;
        let components = self.space.components();
        match &self.samples {
            Samples::Dct(data) => writer.stream_raw(at, dict, Some("DCTDecode"), data)?,
            Samples::Png(data) => writer.stream_raw(
                at,
                dict.with("DecodeParms", self.predictor(components)),
                Some("FlateDecode"),
                data,
            )?,
            Samples::Raw(data) if reduced => {
                self.write_predicted(writer, at, dict, data, components)?
            }
            Samples::Raw(data) => writer.stream(at, dict, data)?,
        }
        Ok(at)
    }

    fn predictor(&self, components: u32) -> Dict {
        Dict::new()
            .with("Predictor", 15)
            .with("Colors", components)
            .with("BitsPerComponent", 8)
            .with("Columns", self.width)
    }

    fn write_predicted(
        &self,
        writer: &mut Writer,
        at: Ref,
        dict: Dict,
        samples: &[u8],
        components: u32,
    ) -> Result<()> {
        let bpp = components as usize;
        let length = self.width as usize * bpp;
        let mut stream =
            writer.begin_stream(at, dict.with("DecodeParms", self.predictor(components)))?;
        let mut line = zeroed(length + 1)?;
        let zeros = zeroed(length)?;
        let mut previous: &[u8] = &zeros;
        for row in samples.chunks_exact(length.max(1)) {
            let (filter, out) = line
                .split_first_mut()
                .ok_or_else(|| Error::internal("pdf_image_row", "an empty filtered row"))?;
            *filter = 4;
            for (i, (slot, &value)) in out.iter_mut().zip(row).enumerate() {
                let back = |row: &[u8]| i.checked_sub(bpp).and_then(|at| row.get(at)).copied();
                let up = previous.get(i).copied().unwrap_or(0);
                let predicted = paeth(back(row).unwrap_or(0), up, back(previous).unwrap_or(0));
                *slot = value.wrapping_sub(predicted);
            }
            stream.write(&line)?;
            previous = row;
        }
        stream.finish(writer)
    }

    fn xobject(&self, space: &Space) -> Result<Dict> {
        Ok(Dict::new()
            .with("Type", name("XObject"))
            .with("Subtype", name("Image"))
            .with("Width", self.width)
            .with("Height", self.height)
            .with("ColorSpace", space.object()?)
            .with("BitsPerComponent", 8))
    }

    fn decoded(
        width: u32,
        height: u32,
        space: Space,
        samples: Vec<u8>,
        alpha: Option<Vec<u8>>,
    ) -> Image {
        Image {
            width,
            height,
            space,
            samples: Samples::Raw(samples),
            inverted: false,
            alpha: alpha.filter(|alpha| alpha.iter().any(|&a| a != u8::MAX)),
            warnings: Vec::new(),
            reduced_from: None,
        }
    }

    fn warn(&mut self, code: &'static str) {
        if !self.warnings.contains(&code) {
            self.warnings.push(code);
        }
    }
}

enum Format {
    Png,
    Jpeg,
    Gif,
    Bmp,
    Other(&'static str),
}

fn format(data: &[u8]) -> Format {
    let text = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let text = text.trim_ascii_start();
    if data.starts_with(b"\x89PNG\r\n\x1A\n") {
        Format::Png
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Format::Jpeg
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Format::Gif
    } else if data.starts_with(b"BM") {
        Format::Bmp
    } else if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        Format::Other("a TIFF image")
    } else if data.starts_with(&[1, 0, 0, 0]) && data.get(40..44) == Some(b" EMF") {
        Format::Other("an EMF image")
    } else if data.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A])
        || data.starts_with(&[1, 0, 9, 0])
        || data.starts_with(&[2, 0, 9, 0])
    {
        Format::Other("a WMF image")
    } else if text.starts_with(b"<") {
        Format::Other("an SVG or other XML image")
    } else {
        Format::Other("an image in an unrecognised format")
    }
}

#[derive(Default)]
pub(crate) struct ImageResources {
    placed: BTreeMap<String, Result<Placed>>,
    glyphs: Vec<Placed>,
    pixels: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub(crate) name: String,
    pub(crate) xobject: Ref,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) warnings: Vec<&'static str>,
    pub(crate) reduced_from: Option<[u32; 2]>,
}

impl ImageResources {
    pub(crate) fn add(
        &mut self,
        writer: &mut Writer,
        part: &str,
        data: &[u8],
        limits: &PdfLimits,
    ) -> Result<&Placed> {
        if !self.placed.contains_key(part) {
            let placed = self.place(writer, part, data, limits, false);
            self.placed.insert(part.to_string(), placed);
        }
        let placed = self
            .placed
            .get(part)
            .ok_or_else(|| Error::internal("pdf_image_unplaced", "an image left no entry"))?;
        placed.as_ref().map_err(Error::repeated)
    }

    pub(crate) fn add_glyph(
        &mut self,
        writer: &mut Writer,
        label: &str,
        data: &[u8],
        limits: &PdfLimits,
    ) -> Result<String> {
        let placed = self.place(writer, label, data, limits, true)?;
        let name = placed.name.clone();
        self.glyphs.push(placed);
        Ok(name)
    }

    fn place(
        &mut self,
        writer: &mut Writer,
        part: &str,
        data: &[u8],
        limits: &PdfLimits,
        interpolate: bool,
    ) -> Result<Placed> {
        let number = self.placed.len() + self.glyphs.len() + 1;
        let budget = Budget {
            part,
            limits,
            used: self.pixels,
            claimed: Cell::new(0),
        };
        let placed = Image::read(data, &budget).and_then(|image| {
            Ok(Placed {
                name: format!("Im{number}"),
                xobject: image.write(writer, interpolate)?,
                width: image.width,
                height: image.height,
                warnings: image.warnings,
                reduced_from: image.reduced_from,
            })
        });
        self.pixels = self.pixels.saturating_add(budget.claimed.get());
        placed
    }

    pub(crate) fn resources(&self) -> Dict {
        self.placed
            .values()
            .flatten()
            .chain(&self.glyphs)
            .fold(Dict::new(), |dict, placed| {
                dict.with(&placed.name, placed.xobject)
            })
    }
}

struct Budget<'a> {
    part: &'a str,
    limits: &'a PdfLimits,
    used: u64,
    claimed: Cell<u64>,
}

pub(crate) const REDUCIBLE: u64 = 4;

const MAX_REDUCED_WIDTH: u32 = 65_535;

const WIDEST_SUGGESTED: u32 = (png::MAX_ROW_BYTES / 8) as u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unreduced {
    InterlacedPng,
    InterlacedGif,
    ProgressiveJpeg,
    PartialScan,
    TooWide,
}

impl Unreduced {
    fn remedy(self) -> &'static str {
        match self {
            Unreduced::InterlacedPng => {
                "an interlaced PNG; save it without interlacing or shrink it"
            }
            Unreduced::InterlacedGif => {
                "an interlaced GIF; save it without interlacing or shrink it"
            }
            Unreduced::ProgressiveJpeg => {
                "a progressive JPEG; save it as a baseline JPEG or shrink it"
            }
            Unreduced::PartialScan => {
                "a JPEG whose first scan lacks a component; save it as a baseline JPEG or shrink it"
            }
            Unreduced::TooWide => "wider than 65,535 pixels; shrink it",
        }
    }
}

impl Budget<'_> {
    fn check(&self, width: u32, height: u32) -> Result<[u32; 2]> {
        if width == 0 || height == 0 {
            return Err(malformed(format!("the image is {width} × {height} pixels")));
        }
        let pixels = u64::from(width) * u64::from(height);
        let allowed = self.limits.max_image_pixels;
        let ceiling = allowed.saturating_mul(REDUCIBLE);
        if pixels > ceiling {
            return Err(self.past_ceiling(width, height, ceiling));
        }
        if pixels > allowed && width > MAX_REDUCED_WIDTH {
            return Err(self.unreduced(width, height, Unreduced::TooWide));
        }
        let total = self.used.saturating_add(pixels);
        if total > self.limits.max_document_pixels {
            return Err(Error::limit(
                "max_document_pixels",
                self.limits.max_document_pixels,
                total,
            ));
        }
        self.claimed.set(pixels);
        Ok(if pixels > allowed {
            fit(width, height, allowed)
        } else {
            [width, height]
        })
    }

    fn size(&self, width: u32, height: u32, whole: Option<Unreduced>) -> Result<[u32; 2]> {
        match whole {
            Some(why) => self
                .check_whole(width, height, why)
                .map(|()| [width, height]),
            None => self.check(width, height),
        }
    }

    fn check_whole(&self, width: u32, height: u32, why: Unreduced) -> Result<()> {
        if u64::from(width) * u64::from(height) > self.limits.max_image_pixels {
            return Err(self.unreduced(width, height, why));
        }
        self.check(width, height).map(drop)
    }

    fn past_ceiling(&self, width: u32, height: u32, ceiling: u64) -> Error {
        let [fit_width, fit_height] = self.fits(width, height);
        self.too_large(width, height, ceiling).context(format!(
            "the picture {} is {width} × {height} pixels, more than {REDUCIBLE} times the \
             {} a picture may have; shrink it to at most {fit_width} × {fit_height} and \
             insert it again",
            self.part, self.limits.max_image_pixels
        ))
    }

    fn unreduced(&self, width: u32, height: u32, why: Unreduced) -> Error {
        let [fit_width, fit_height] = self.fits(width, height);
        self.too_large(width, height, self.limits.max_image_pixels)
            .context(format!(
                "the picture {} is {width} × {height} pixels, over the {} a picture may \
                 have, and is not reduced: it is {} to at most {fit_width} × {fit_height} \
                 and insert it again",
                self.part,
                self.limits.max_image_pixels,
                why.remedy()
            ))
    }

    fn fits(&self, width: u32, height: u32) -> [u32; 2] {
        let [fit_width, fit_height] = fit(width, height, self.limits.max_image_pixels);
        if fit_width <= WIDEST_SUGGESTED {
            return [fit_width, fit_height];
        }
        let narrowed = u64::from(height) * u64::from(WIDEST_SUGGESTED) / u64::from(width);
        [WIDEST_SUGGESTED, (narrowed as u32).clamp(1, fit_height)]
    }

    fn too_large(&self, width: u32, height: u32, refused: u64) -> Error {
        let details = ErrorDetails {
            shrink_to: Some(self.fits(width, height)),
            ..ErrorDetails::default()
        };
        Error::limit(
            "max_image_pixels",
            refused,
            u64::from(width) * u64::from(height),
        )
        .with_details(details)
    }
}

fn fit(width: u32, height: u32, allowed: u64) -> [u32; 2] {
    let scale = (allowed as f64 / (f64::from(width) * f64::from(height))).sqrt();
    let side = |length: u32| ((f64::from(length) * scale).floor() as u32).clamp(1, length);
    let within = |length: u32, other: u32| {
        let most = u32::try_from(allowed / u64::from(other)).unwrap_or(u32::MAX);
        length.min(most).max(1)
    };
    let fit_width = within(side(width), side(height));
    [fit_width, within(side(height), fit_width)]
}

const REDUCED_ROW: &str = "a reduced image row";

const ENCODED_JPEG: &str = "an encoded JPEG";

fn zeroed(len: usize) -> Result<Vec<u8>> {
    filled(len, 0, format_args!("{len} bytes"))
}

fn filled<T: Clone>(len: usize, value: T, what: impl std::fmt::Display) -> Result<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(len)
        .map_err(|_| Error::out_of_memory(what))?;
    out.resize(len, value);
    Ok(out)
}

fn extend(out: &mut Vec<u8>, bytes: &[u8], what: impl std::fmt::Display) -> Result<()> {
    out.try_reserve(bytes.len())
        .map_err(|_| Error::out_of_memory(what))?;
    out.extend_from_slice(bytes);
    Ok(())
}

fn sample(value: f32) -> u8 {
    (value + 0.5).clamp(0.0, 255.0) as u8
}

fn grow(plane: &mut Vec<u8>, len: usize, full: usize) -> Result<()> {
    if plane.len() >= len {
        return Ok(());
    }
    if plane.capacity() < len {
        let capacity = len.max(plane.capacity() * 2).min(full);
        plane
            .try_reserve_exact(capacity - plane.len())
            .map_err(|_| Error::out_of_memory(format_args!("{capacity} bytes")))?;
    }
    plane.resize(len, 0);
    Ok(())
}

fn copied(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.try_reserve_exact(data.len())
        .map_err(|_| Error::out_of_memory(format_args!("{} bytes", data.len())))?;
    out.extend_from_slice(data);
    Ok(out)
}

fn outside() -> Error {
    Error::internal(
        "pdf_image_pixel_outside",
        "a decoded pixel outside its image",
    )
}

fn too_large() -> Error {
    Error::out_of_memory("an image larger than this machine can address")
}

fn malformed(what: impl std::fmt::Display) -> Error {
    Error::malformed(MALFORMED, format!("malformed image: {what}"))
}

fn unsupported(what: impl std::fmt::Display) -> Error {
    Error::unsupported(UNSUPPORTED, format!("the PDF engine does not draw {what}"))
}

fn bytes(data: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    at.checked_add(len)
        .and_then(|end| data.get(at..end))
        .ok_or_else(|| malformed("it ends early"))
}

fn byte(data: &[u8], at: usize) -> Result<u8> {
    data.get(at)
        .copied()
        .ok_or_else(|| malformed("it ends early"))
}

fn be16(data: &[u8], at: usize) -> Result<u16> {
    let b = bytes(data, at, 2)?;
    Ok(u16::from_be_bytes([byte(b, 0)?, byte(b, 1)?]))
}

fn be32(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from(be16(data, at)?) << 16 | u32::from(be16(data, at + 2)?))
}

fn le16(data: &[u8], at: usize) -> Result<u16> {
    Ok(be16(data, at)?.swap_bytes())
}

fn le32(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from(le16(data, at)?) | u32::from(le16(data, at + 2)?) << 16)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = (
        (p - i16::from(a)).abs(),
        (p - i16::from(b)).abs(),
        (p - i16::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_memory_names_what_was_being_reserved() {
        let message = |err: Error| err.message().to_string();
        assert_eq!(
            message(filled(usize::MAX, 0u8, REDUCED_ROW).unwrap_err()),
            "could not reserve memory for a reduced image row"
        );
        assert_eq!(
            message(Error::out_of_memory(ENCODED_JPEG)),
            "could not reserve memory for an encoded JPEG"
        );
        assert_eq!(
            message(zeroed(usize::MAX).unwrap_err()),
            format!("could not reserve memory for {} bytes", usize::MAX)
        );
    }

    #[test]
    fn the_format_comes_from_the_bytes() {
        let limits = PdfLimits::default();
        let unsupported = |data: &[u8]| {
            let budget = Budget {
                part: "word/media/image1.bin",
                limits: &limits,
                used: 0,
                claimed: Cell::new(0),
            };
            let err = Image::read(data, &budget).unwrap_err();
            assert_eq!(err.reason(), UNSUPPORTED, "{err}");
            err.to_string()
        };
        assert!(unsupported(b"II*\0rest").contains("TIFF"));
        assert!(unsupported(b"MM\0*rest").contains("TIFF"));
        let mut emf = vec![1, 0, 0, 0];
        emf.resize(40, 0);
        emf.extend_from_slice(b" EMF");
        assert!(unsupported(&emf).contains("EMF"));
        assert!(unsupported(&[0xD7, 0xCD, 0xC6, 0x9A, 0, 0]).contains("WMF"));
        assert!(unsupported(b"\xEF\xBB\xBF  <svg/>").contains("SVG"));
        assert!(unsupported(b"plain text").contains("unrecognised"));
    }

    #[test]
    fn budgets_are_checked_with_the_document_total() {
        let limits = PdfLimits {
            max_image_pixels: 100,
            max_document_pixels: 150,
            ..PdfLimits::default()
        };
        let budget = |used| Budget {
            part: "word/media/image1.png",
            limits: &limits,
            used,
            claimed: Cell::new(0),
        };
        let fits = budget(0);
        assert_eq!(fits.check(10, 10).unwrap(), [10, 10]);
        assert_eq!(fits.claimed.get(), 100);
        let reduced = budget(0);
        assert_eq!(reduced.check(10, 11).unwrap(), [9, 10]);
        assert_eq!(reduced.claimed.get(), 110, "the decoded pixels count");
        let err = budget(0).check(20, 21).unwrap_err();
        assert_eq!(err.reason(), "max_image_pixels");
        assert_eq!(
            err.limit_exceeded().unwrap().allowed,
            400,
            "four times the budget"
        );
        assert_eq!(err.details().unwrap().shrink_to, Some([9, 10]));
        assert!(
            err.message().starts_with(
                "the picture word/media/image1.png is 20 × 21 pixels, more than 4 times the \
                 100 a picture may have; shrink it to at most 9 × 10 and insert it again"
            ),
            "{err}"
        );
        let err = budget(0)
            .check_whole(10, 11, Unreduced::ProgressiveJpeg)
            .unwrap_err();
        assert_eq!(err.reason(), "max_image_pixels");
        assert_eq!(err.limit_exceeded().unwrap().allowed, 100);
        assert_eq!(err.details().unwrap().shrink_to, Some([9, 10]));
        assert!(
            err.message().starts_with(
                "the picture word/media/image1.png is 10 × 11 pixels, over the 100 a picture \
                 may have, and is not reduced: it is a progressive JPEG; save it as a \
                 baseline JPEG or shrink it to at most 9 × 10 and insert it again"
            ),
            "{err}"
        );
        assert!(
            err.redacted_message()
                .ends_with("; shrink the picture to at most 9 × 10 pixels"),
            "{}",
            err.redacted_message()
        );
        let err = budget(60).check(10, 10).unwrap_err();
        assert_eq!(err.reason(), "max_document_pixels");
        assert_eq!(err.limit_exceeded().unwrap().observed, 160);
        let err = budget(0).check(0, 5).unwrap_err();
        assert_eq!(err.reason(), "pdf_image_malformed");
    }

    #[test]
    fn a_picture_over_the_budget_is_shrunk_at_its_shape() {
        assert_eq!(fit(2891, 3000, 4_000_000), [1963, 2037]);
        assert_eq!(fit(4000, 1, 100), [100, 1]);
        assert_eq!(fit(1, 4000, 100), [1, 100]);
        for (width, height, allowed) in [(2891, 3000, 4_000_000), (7, 13, 50), (1000, 999, 998_000)]
        {
            let [w, h] = fit(width, height, allowed);
            assert!(u64::from(w) * u64::from(h) <= allowed);
        }
    }

    fn bmp(side: u8, rows: usize) -> Vec<u8> {
        let mut file = b"BM".to_vec();
        file.extend_from_slice(&[0; 8]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&[side, 0, 0, 0, side, 0, 0, 0, 1, 0, 24, 0]);
        file.resize(54 + rows, 0);
        file
    }

    #[test]
    fn a_failed_part_is_read_once_and_its_pixels_count() {
        let limits = PdfLimits {
            max_document_pixels: 150,
            ..PdfLimits::default()
        };
        let mut writer = Writer::new(1 << 20).unwrap();
        let mut images = ImageResources::default();
        let truncated = bmp(10, 0);
        for _ in 0..2 {
            let err = images
                .add(&mut writer, "a", &truncated, &limits)
                .unwrap_err();
            assert_eq!(err.reason(), "pdf_image_malformed");
        }
        let err = images
            .add(&mut writer, "a", &bmp(10, 400), &limits)
            .unwrap_err();
        assert_eq!(
            err.reason(),
            "pdf_image_malformed",
            "the first outcome stays"
        );
        assert_eq!(images.pixels, 100);
        let err = images
            .add(&mut writer, "b", &bmp(10, 400), &limits)
            .unwrap_err();
        assert_eq!(err.reason(), "max_document_pixels");
        assert!(
            images
                .add(&mut writer, "c", &bmp(7, 7 * 24), &limits)
                .is_ok()
        );
        let names: Vec<&str> = images
            .placed
            .values()
            .flatten()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(names, ["Im3"]);
    }
}
