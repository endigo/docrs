//! JPEG, passed through as `DCTDecode` once its frame header is read. One
//! over the pixel budget is decoded, reduced and encoded again when it is
//! sequential and its first scan holds every component; reduced CMYK is
//! kept as decoded samples.

mod decode;
mod encode;

use std::sync::LazyLock;

use self::decode::{Component, Tables, Transform};
use super::reduce::Canvas;
use super::{
    Budget, Image, PROFILE_IGNORED, Samples, Space, Unreduced, be16, byte, bytes, copied,
    malformed, unsupported,
};
use crate::Result;

/// The natural position of each coefficient in zig-zag order.
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// The orthonormal DCT basis: entry `x * 8 + u` weighs frequency `u` at
/// sample `x`.
static IDCT: LazyLock<[f32; 64]> = LazyLock::new(|| {
    let mut basis = [0f32; 64];
    for (i, value) in basis.iter_mut().enumerate() {
        let (x, u) = ((i / 8) as f64, (i % 8) as f64);
        let scale = if u == 0.0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        *value = (scale / 2.0 * ((2.0 * x + 1.0) * u * std::f64::consts::PI / 16.0).cos()) as f32;
    }
    basis
});

const SOS: u8 = 0xDA;

struct Frame {
    width: u32,
    height: u32,
    components: Vec<Component>,
    /// Sequential and Huffman-coded, as this module decodes.
    sequential: bool,
}

/// What the segments before the first scan say.
struct Header<'a> {
    frame: Frame,
    /// The transform of Adobe's APP14 marker.
    adobe: Option<u8>,
    profile: bool,
    /// The Huffman, quantisation and restart segments, in file order.
    tables: Vec<(u8, &'a [u8])>,
    /// Where the scan header starts.
    scan: usize,
}

pub(super) fn read(data: &[u8], budget: &Budget) -> Result<Image> {
    let header = read_header(data)?;
    let frame = &header.frame;
    let source = [frame.width, frame.height];
    let whole_scan = usize::from(byte(data, header.scan + 2)?) == frame.components.len();
    let size = match (frame.sequential, whole_scan) {
        (true, true) => budget.check(frame.width, frame.height)?,
        (sequential, _) => {
            let why = if sequential {
                Unreduced::PartialScan
            } else {
                Unreduced::ProgressiveJpeg
            };
            budget.check_whole(frame.width, frame.height, why)?;
            source
        }
    };
    let space = space(&header)?;
    let mut image = if size == source {
        Image {
            width: frame.width,
            height: frame.height,
            inverted: space == Space::Cmyk,
            space,
            samples: Samples::Dct(copied(data)?),
            alpha: None,
            warnings: Vec::new(),
            reduced_from: None,
        }
    } else {
        reduce(data, &header, space, size)?
    };
    if header.profile {
        image.warn(PROFILE_IGNORED);
    }
    Ok(image)
}

fn read_header(data: &[u8]) -> Result<Header<'_>> {
    let mut frame = None;
    let mut adobe = None;
    let mut profile = false;
    let mut tables = Vec::new();
    let mut at = 2;
    loop {
        let (marker, next) = marker(data, at)?;
        at = next;
        match marker {
            SOS => break,
            0xD9 => return Err(malformed("the JPEG ends before its image data")),
            0x01 | 0xD0..=0xD8 => continue,
            _ => {}
        }
        let length = usize::from(be16(data, at)?);
        if length < 2 {
            return Err(malformed("a JPEG segment shorter than its length field"));
        }
        let segment = bytes(data, at + 2, length - 2)?;
        at += length;
        match marker {
            0xC0..=0xC2 if frame.is_none() => frame = Some(read_frame(segment, marker != 0xC2)?),
            0xC4 | 0xDB | 0xDD => tables.push((marker, segment)),
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(unsupported(
                    "a lossless, hierarchical or arithmetic-coded JPEG",
                ));
            }
            0xE2 if segment.starts_with(b"ICC_PROFILE\0") => profile = true,
            0xEE if segment.starts_with(b"Adobe") => adobe = Some(byte(segment, 11)?),
            _ => {}
        }
    }
    let frame = frame.ok_or_else(|| malformed("the JPEG has no frame header"))?;
    let scan = at.checked_add(usize::from(be16(data, at)?));
    if scan
        .and_then(|scan| data.get(scan..))
        .is_none_or(|rest| rest.is_empty() || rest.starts_with(&[0xFF, 0xD9]))
    {
        return Err(malformed(
            "the JPEG has no image data after its scan header",
        ));
    }
    Ok(Header {
        frame,
        adobe,
        profile,
        tables,
        scan: at,
    })
}

fn space(header: &Header) -> Result<Space> {
    // Adobe's four-component JPEGs store CMYK inverted; DCTDecode undoes
    // YCCK (transform 2) itself, as the marker asks.
    Ok(match (header.frame.components.len(), header.adobe) {
        (1, _) => Space::Gray,
        (3, _) => Space::Rgb,
        (4, Some(0 | 2)) => Space::Cmyk,
        (4, None) => {
            return Err(unsupported(
                "a four-component JPEG without Adobe's CMYK or YCCK marker",
            ));
        }
        (4, Some(transform)) => {
            return Err(unsupported(format!(
                "a four-component JPEG with Adobe's transform {transform}"
            )));
        }
        (other, _) => return Err(unsupported(format!("a JPEG with {other} components"))),
    })
}

/// The marker at `at` and where its segment starts; fill bytes before a
/// marker are skipped.
fn marker(data: &[u8], mut at: usize) -> Result<(u8, usize)> {
    if byte(data, at)? != 0xFF {
        return Err(malformed("a JPEG segment does not start with a marker"));
    }
    while byte(data, at)? == 0xFF {
        at += 1;
    }
    Ok((byte(data, at)?, at + 1))
}

/// The image decoded and reduced to `size`; grey and RGB are encoded as a
/// JPEG again.
fn reduce(data: &[u8], header: &Header, space: Space, size: [u32; 2]) -> Result<Image> {
    let components = header.frame.components.len();
    let mut image = decode(data, header, space, size)?;
    if image.space == Space::Cmyk {
        image.inverted = true;
    } else if let Samples::Raw(samples) = &image.samples {
        image.samples = Samples::Dct(encode::encode(
            image.width,
            image.height,
            components,
            samples,
        )?);
    }
    Ok(image)
}

/// The image's samples at `size`, as stored: CMYK inverted.
fn decode(data: &[u8], header: &Header, space: Space, size: [u32; 2]) -> Result<Image> {
    let mut tables = Tables::default();
    for &(marker, segment) in &header.tables {
        match marker {
            0xC4 => tables.huffman(segment)?,
            0xDB => tables.quantisation(segment)?,
            _ => tables.restart_interval(segment)?,
        }
    }
    let frame = &header.frame;
    let transform = match (frame.components.len(), header.adobe) {
        (1, _) | (3 | 4, Some(0)) => Transform::None,
        (4, _) => Transform::Ycck,
        _ => Transform::Ycc,
    };
    let source = [frame.width, frame.height];
    let mut canvas = Canvas::new(source, size, frame.components.len())?;
    decode::decode(
        data,
        header.scan,
        source,
        &frame.components,
        &tables,
        transform,
        &mut canvas,
    )?;
    canvas.finish(space)
}

fn read_frame(segment: &[u8], sequential: bool) -> Result<Frame> {
    let precision = byte(segment, 0)?;
    if precision != 8 {
        return Err(unsupported(format!("a {precision}-bit JPEG")));
    }
    let height = u32::from(be16(segment, 1)?);
    if height == 0 {
        return Err(unsupported("a JPEG whose height follows its first scan"));
    }
    let components = byte(segment, 5)?;
    if segment.len() != 6 + 3 * usize::from(components) {
        return Err(malformed(
            "the JPEG frame header does not list its components",
        ));
    }
    let components = (0..usize::from(components))
        .map(|i| {
            let sampling = byte(segment, 7 + i * 3)?;
            Ok(Component {
                id: byte(segment, 6 + i * 3)?,
                h: sampling >> 4,
                v: sampling & 15,
                quant: byte(segment, 8 + i * 3)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Frame {
        width: u32::from(be16(segment, 3)?),
        height,
        components,
        sequential,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::pdf::limits::PdfLimits;

    fn fixture(name: &str) -> Vec<u8> {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/pdf/images/"
        );
        std::fs::read(format!("{dir}{name}")).unwrap()
    }

    /// The samples of a PNM file after its three header lines.
    fn pnm(name: &str) -> Vec<u8> {
        let file = fixture(name);
        let mut lines = 0;
        let start = file
            .iter()
            .position(|&b| {
                lines += usize::from(b == b'\n');
                lines == 3
            })
            .unwrap();
        file.get(start + 1..).unwrap().to_vec()
    }

    fn samples(image: &Image) -> &[u8] {
        match &image.samples {
            Samples::Raw(samples) => samples,
            _ => panic!("not decoded"),
        }
    }

    /// Every sample decoded at its own size.
    fn whole(data: &[u8]) -> Image {
        let header = read_header(data).unwrap();
        let size = [header.frame.width, header.frame.height];
        decode(data, &header, space(&header).unwrap(), size).unwrap()
    }

    /// The mean and largest difference of two runs of samples.
    fn difference(a: &[u8], b: &[u8]) -> (f64, u8) {
        assert_eq!(a.len(), b.len());
        let diffs = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
        let total: u64 = diffs.clone().map(u64::from).sum();
        (total as f64 / a.len() as f64, diffs.max().unwrap())
    }

    #[test]
    fn baseline_jpegs_decode_as_a_reference_decoder_does() {
        for (jpeg, reference, components, size) in [
            ("photo-grey.jpg", "photo-grey.pgm", 1, (48, 32)),
            ("photo-rgb.jpg", "photo-rgb.ppm", 3, (48, 32)),
            ("photo-restart.jpg", "photo-restart.ppm", 3, (48, 32)),
            ("photo-422.jpg", "photo-422.ppm", 3, (37, 29)),
            ("photo-440.jpg", "photo-440.ppm", 3, (37, 29)),
        ] {
            let image = whole(&fixture(jpeg));
            assert_eq!((image.width, image.height), size);
            assert_eq!(image.space.components(), components);
            let (mean, _) = difference(samples(&image), &pnm(reference));
            assert!(mean < 0.1, "{jpeg}: mean difference {mean}");
            let reduced = reduced(&fixture(jpeg), u64::from(size.0 * size.1 / 3)).unwrap();
            assert!(reduced.width < size.0 && reduced.height < size.1, "{jpeg}");
        }
    }

    #[test]
    fn ycck_decodes_to_its_stored_cmyk() {
        let ycck = whole(&fixture("photo-ycck.jpg"));
        assert_eq!(ycck.space, Space::Cmyk);
        let (mean, _) = difference(samples(&ycck), &fixture("photo-ycck.cmyk"));
        assert!(mean < 0.1, "mean difference {mean}");
    }

    #[test]
    fn encoded_samples_decode_close_to_themselves() {
        let (width, height) = (21u32, 13u32);
        for components in [1usize, 3] {
            let original: Vec<u8> = (0..width * height)
                .flat_map(|i| {
                    let (x, y) = (i % width, i / width);
                    [x * 12, y * 19, (x + y) * 7].map(|v| v.min(255) as u8)
                })
                .collect::<Vec<u8>>()
                .chunks(3)
                .flat_map(|rgb| rgb.get(..components).unwrap().to_vec())
                .collect();
            let jpeg = encode::encode(width, height, components, &original).unwrap();
            let image = whole(&jpeg);
            assert_eq!((image.width, image.height), (width, height));
            let (mean, max) = difference(samples(&image), &original);
            assert!(mean < 2.0 && max < 24, "{components}: {mean} {max}");
        }
    }

    #[test]
    fn a_jpeg_over_the_budget_is_reduced_and_encoded_again() {
        let limits = PdfLimits {
            max_image_pixels: 24 * 16,
            ..PdfLimits::default()
        };
        let budget = Budget {
            part: "word/media/image1.jpeg",
            limits: &limits,
            used: 0,
            claimed: Cell::new(0),
        };
        let image = read(&fixture("photo-rgb.jpg"), &budget).unwrap();
        assert_eq!((image.width, image.height), (24, 16));
        assert_eq!(image.reduced_from, Some([48, 32]));
        let Samples::Dct(jpeg) = &image.samples else {
            panic!("not a JPEG");
        };
        let reduced = whole(jpeg);
        let reference = pnm("photo-rgb.ppm");
        let expected: Vec<u8> = (0..24 * 16 * 3)
            .map(|i| {
                let (pixel, channel) = (i / 3, i % 3);
                let (x, y) = (pixel % 24 * 2, pixel / 24 * 2);
                let at = |x: usize, y: usize| {
                    u32::from(*reference.get((y * 48 + x) * 3 + channel).unwrap())
                };
                ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1) + 2) / 4) as u8
            })
            .collect();
        let data = fixture("photo-rgb.jpg");
        let header = read_header(&data).unwrap();
        let unencoded = decode(&data, &header, Space::Rgb, [24, 16]).unwrap();
        let (mean, max) = difference(samples(&unencoded), &expected);
        assert!(mean < 0.1 && max <= 2, "reduced: {mean} {max}");
        let (mean, _) = difference(samples(&reduced), &expected);
        assert!(mean < 3.0, "encoded: mean difference {mean}");

        let image = read(&fixture("photo-cmyk.jpg"), &budget).unwrap();
        assert!(matches!(image.samples, Samples::Raw(_)));
        assert!(image.inverted);
        assert_eq!(image.space, Space::Cmyk);

        let err = read(&fixture("photo-progressive.jpg"), &budget).unwrap_err();
        assert_eq!(err.reason(), "max_image_pixels");
        assert_eq!(err.limit_exceeded().unwrap().allowed, 24 * 16);
    }

    /// `data` read with a budget of `pixels`.
    fn reduced(data: &[u8], pixels: u64) -> Result<Image> {
        let limits = PdfLimits {
            max_image_pixels: pixels,
            ..PdfLimits::default()
        };
        let budget = Budget {
            part: "word/media/image1.jpeg",
            limits: &limits,
            used: 0,
            claimed: Cell::new(0),
        };
        read(data, &budget)
    }

    fn refused(data: &[u8], pixels: u64) -> String {
        let err = reduced(data, pixels).unwrap_err();
        assert_eq!(err.reason(), "pdf_image_malformed", "{err}");
        err.message().to_string()
    }

    #[test]
    fn a_hostile_jpeg_over_the_budget_is_refused_as_malformed() {
        let jpeg = fixture("photo-rgb.jpg");
        let sof = jpeg.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        let budget = 24 * 16;

        let truncated = jpeg.get(..jpeg.len() * 2 / 3).unwrap();
        assert!(refused(truncated, budget).contains("ends early"));

        let mut claimed = jpeg.clone();
        claimed
            .get_mut(sof + 5..sof + 9)
            .unwrap()
            .copy_from_slice(&[0x07, 0xD0, 0x07, 0xD0]);
        assert!(
            refused(&claimed, 1_000_000).contains("ends early"),
            "a 2000 × 2000 header over 1 KB of data"
        );

        let mut unhuffed = Vec::new();
        let mut at = 0;
        while let Some(&byte) = jpeg.get(at) {
            if jpeg.get(at..at + 2) == Some(&[0xFF, 0xC4][..]) {
                at += 2 + usize::from(be16(&jpeg, at + 2).unwrap());
            } else {
                unhuffed.push(byte);
                at += 1;
            }
        }
        assert!(refused(&unhuffed, budget).contains("Huffman table is missing"));

        let mut crowded = jpeg.clone();
        for component in 0..3 {
            *crowded.get_mut(sof + 11 + component * 3).unwrap() = 0x22;
        }
        assert!(refused(&crowded, budget).contains("more than ten blocks"));
        assert!(reduced(&jpeg, budget).is_ok());
    }
}
