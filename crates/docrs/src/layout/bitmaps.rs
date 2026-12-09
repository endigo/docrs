use super::fonts::{FontError, Parsed, Ttf, be16, be32};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1A\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Table {
    Sbix,
    Cbdt,
}

#[derive(Debug)]
pub(crate) struct Bitmaps {
    table: Table,
    strike: usize,
    ppem: u16,
    count: u32,
    glyphs: Box<[u16]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter reads it")
)]
pub(crate) struct Picture<'a> {
    pub png: &'a [u8],
    pub left: f64,
    pub bottom: f64,
    pub width: f64,
    pub height: f64,
}

impl Bitmaps {
    pub(crate) fn read(ttf: &Ttf<'_>, glyphs: u32, budget: &mut usize) -> Parsed<Option<Bitmaps>> {
        let found = if let Some(sbix) = ttf.table(b"sbix") {
            sbix_strike(sbix, glyphs).map(|(strike, ppem)| (Table::Sbix, strike, ppem))
        } else if let Some(cblc) = ttf.table(b"CBLC").filter(|_| ttf.table(b"CBDT").is_some()) {
            cblc_strike(cblc).map(|(strike, ppem)| (Table::Cbdt, strike, ppem))
        } else {
            None
        };
        let Some((table, strike, ppem)) = found else {
            return Ok(None);
        };
        let mut bitmaps = Bitmaps {
            table,
            strike,
            ppem,
            count: glyphs,
            glyphs: Box::new([]),
        };
        *budget = budget
            .checked_sub(glyphs as usize)
            .ok_or(FontError::TooLarge)?;
        bitmaps.glyphs = (0..glyphs)
            .filter_map(|glyph| u16::try_from(glyph).ok())
            .filter(|glyph| bitmaps.picture(ttf, *glyph).is_some())
            .collect();
        Ok(Some(bitmaps))
    }

    pub(crate) fn has(&self, glyph: u16) -> bool {
        self.glyphs.binary_search(&glyph).is_ok()
    }

    pub(crate) fn picture<'a>(&self, ttf: &Ttf<'a>, glyph: u16) -> Option<Picture<'a>> {
        let (png, left, bottom, size) = match self.table {
            Table::Sbix => sbix_glyph(ttf.table(b"sbix")?, self.strike, self.count, glyph, 1)?,
            Table::Cbdt => {
                cbdt_glyph(ttf.table(b"CBLC")?, ttf.table(b"CBDT")?, self.strike, glyph)?
            }
        };
        let [width, height] = size.or_else(|| png_size(png))?;
        let ppem = f64::from(self.ppem);
        (width > 0 && height > 0).then(|| Picture {
            png,
            left: f64::from(left) / ppem,
            bottom: f64::from(bottom) / ppem,
            width: f64::from(width) / ppem,
            height: f64::from(height) / ppem,
        })
    }
}

fn png_size(png: &[u8]) -> Option<[u32; 2]> {
    if !png.starts_with(PNG_SIGNATURE) || png.get(12..16)? != b"IHDR" {
        return None;
    }
    Some([be32(png, 16)?, be32(png, 20)?])
}

type Placed<'a> = (&'a [u8], i32, i32, Option<[u32; 2]>);

fn sbix_strike(sbix: &[u8], glyphs: u32) -> Option<(usize, u16)> {
    let strikes = (be32(sbix, 4)? as usize).min(sbix.len() / 4);
    (0..strikes)
        .filter_map(|n| {
            let at = be32(sbix, 8 + 4 * n)? as usize;
            let offsets = (glyphs as usize + 1).checked_mul(4)?;
            sbix.get(at..at.checked_add(4 + offsets)?)?;
            Some((at, be16(sbix, at)?))
        })
        .filter(|(_, ppem)| *ppem > 0)
        .min_by_key(|(_, ppem)| std::cmp::Reverse(*ppem))
}

fn sbix_glyph(
    sbix: &[u8],
    strike: usize,
    glyphs: u32,
    glyph: u16,
    dupes: u8,
) -> Option<Placed<'_>> {
    if u32::from(glyph) >= glyphs {
        return None;
    }
    let entry = strike + 4 + 4 * usize::from(glyph);
    let (from, to) = (be32(sbix, entry)? as usize, be32(sbix, entry + 4)? as usize);
    let data = sbix.get(strike.checked_add(from)?..strike.checked_add(to)?)?;
    let (x, y) = (be16(data, 0)? as i16, be16(data, 2)? as i16);
    let graphic = data.get(8..)?;
    match data.get(4..8)? {
        b"png " => Some((graphic, i32::from(x), i32::from(y), None)),
        b"dupe" if dupes > 0 => sbix_glyph(sbix, strike, glyphs, be16(graphic, 0)?, dupes - 1),
        _ => None,
    }
}

const BITMAP_SIZE: usize = 48;

fn cblc_strike(cblc: &[u8]) -> Option<(usize, u16)> {
    let sizes = (be32(cblc, 4)? as usize).min(cblc.len() / BITMAP_SIZE);
    (0..sizes)
        .map(|n| 8 + BITMAP_SIZE * n)
        .filter_map(|at| Some((at, u16::from(*cblc.get(at + 45)?))))
        .filter(|(_, ppem)| *ppem > 0)
        .min_by_key(|(_, ppem)| std::cmp::Reverse(*ppem))
}

fn cbdt_glyph<'a>(cblc: &[u8], cbdt: &'a [u8], size: usize, glyph: u16) -> Option<Placed<'a>> {
    let array = be32(cblc, size)? as usize;
    let count = (be32(cblc, size + 8)? as usize).min(cblc.len() / 8);
    let record = |n: usize| array.checked_add(n.checked_mul(8)?);
    let n = last_at_most(count, glyph, |n| be16(cblc, record(n)?))?;
    let record = record(n)?;
    let (first, last) = (be16(cblc, record)?, be16(cblc, record + 2)?);
    if glyph > last {
        return None;
    }
    let sub = array.checked_add(be32(cblc, record + 4)? as usize)?;
    let (index_format, image_format) = (be16(cblc, sub)?, be16(cblc, sub + 2)?);
    let image_data = be32(cblc, sub + 4)? as usize;
    let n = usize::from(glyph - first);
    let (from, to, metrics) = match index_format {
        1 => (
            be32(cblc, sub + 8 + 4 * n)? as usize,
            be32(cblc, sub + 12 + 4 * n)? as usize,
            None,
        ),
        3 => (
            usize::from(be16(cblc, sub + 8 + 2 * n)?),
            usize::from(be16(cblc, sub + 10 + 2 * n)?),
            None,
        ),
        2 => {
            let size = be32(cblc, sub + 8)? as usize;
            let from = n.checked_mul(size)?;
            (from, from.checked_add(size)?, cblc.get(sub + 12..sub + 20))
        }
        4 => {
            let pairs = (be32(cblc, sub + 8)? as usize).min(cblc.len() / 4);
            let at = last_at_most(pairs, glyph, |p| be16(cblc, sub + 12 + 4 * p))
                .filter(|&p| be16(cblc, sub + 12 + 4 * p) == Some(glyph))?;
            let pair = sub + 12 + 4 * at;
            (
                usize::from(be16(cblc, pair + 2)?),
                usize::from(be16(cblc, pair + 6)?),
                None,
            )
        }
        5 => {
            let size = be32(cblc, sub + 8)? as usize;
            let ids = (be32(cblc, sub + 20)? as usize).min(cblc.len() / 2);
            let at = last_at_most(ids, glyph, |i| be16(cblc, sub + 24 + 2 * i))
                .filter(|&i| be16(cblc, sub + 24 + 2 * i) == Some(glyph))?;
            let from = at.checked_mul(size)?;
            (from, from.checked_add(size)?, cblc.get(sub + 12..sub + 20))
        }
        _ => return None,
    };
    let data = cbdt.get(image_data.checked_add(from)?..image_data.checked_add(to)?)?;
    let (metrics, png) = match image_format {
        17 => (Metrics::small(data)?, data.get(5..)?),
        18 => (Metrics::big(data)?, data.get(8..)?),
        19 => (Metrics::big(metrics?)?, data),
        _ => return None,
    };
    let length = be32(png, 0)? as usize;
    let png = png.get(4..4usize.checked_add(length)?)?;
    let bottom = i32::from(metrics.bearing_y) - i32::from(metrics.height);
    let size = [u32::from(metrics.width), u32::from(metrics.height)];
    Some((png, i32::from(metrics.bearing_x), bottom, Some(size)))
}

fn last_at_most(count: usize, glyph: u16, key: impl Fn(usize) -> Option<u16>) -> Option<usize> {
    let (mut low, mut high) = (0, count);
    while low < high {
        let mid = low + (high - low) / 2;
        if key(mid)? <= glyph {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low.checked_sub(1)
}

struct Metrics {
    height: u8,
    width: u8,
    bearing_x: i8,
    bearing_y: i8,
}

impl Metrics {
    fn small(data: &[u8]) -> Option<Metrics> {
        let [height, width, x, y, ..] = *data.get(..5)? else {
            return None;
        };
        Some(Metrics {
            height,
            width,
            bearing_x: x as i8,
            bearing_y: y as i8,
        })
    }

    fn big(data: &[u8]) -> Option<Metrics> {
        Metrics::small(data.get(..8)?)
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod sample {
    use super::{BITMAP_SIZE, PNG_SIGNATURE};

    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend([0, 0, 0, 13]);
        png.extend(b"IHDR");
        png.extend(width.to_be_bytes());
        png.extend(height.to_be_bytes());
        png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        png
    }

    pub type Record<'a> = Option<(i16, i16, &'a [u8; 4], Vec<u8>)>;

    pub fn sbix(strikes: &[(u16, &[Record<'_>])]) -> Vec<u8> {
        let mut head = vec![0, 1, 0, 1];
        head.extend((strikes.len() as u32).to_be_bytes());
        let mut at = 8 + 4 * strikes.len();
        let mut bodies = Vec::new();
        for (ppem, glyphs) in strikes {
            head.extend((at as u32).to_be_bytes());
            let mut strike = [ppem.to_be_bytes(), 72u16.to_be_bytes()].concat();
            let mut data = Vec::new();
            let mut offset = 4 + 4 * (glyphs.len() + 1);
            for glyph in *glyphs {
                strike.extend((offset as u32).to_be_bytes());
                if let Some((x, y, kind, graphic)) = glyph {
                    let record = [&x.to_be_bytes()[..], &y.to_be_bytes(), *kind, graphic].concat();
                    offset += record.len();
                    data.extend(record);
                }
            }
            strike.extend((offset as u32).to_be_bytes());
            strike.extend(data);
            at += strike.len();
            bodies.extend(strike);
        }
        [head, bodies].concat()
    }

    pub fn cblc_cbdt(ppem: u8, first: u16, glyphs: &[Option<Vec<u8>>]) -> (Vec<u8>, Vec<u8>) {
        let mut cbdt = vec![0, 3, 0, 0];
        let mut offsets = Vec::new();
        for glyph in glyphs {
            offsets.push(cbdt.len() as u32 - 4);
            if let Some(png) = glyph {
                let (width, height) = (png[19], png[23]);
                cbdt.extend([height, width, 2, height.wrapping_sub(10), width]);
                cbdt.extend((png.len() as u32).to_be_bytes());
                cbdt.extend(png);
            }
        }
        offsets.push(cbdt.len() as u32 - 4);
        let last = first + glyphs.len() as u16 - 1;
        let mut cblc = vec![0, 3, 0, 0, 0, 0, 0, 1];
        let array = 8 + BITMAP_SIZE;
        cblc.extend((array as u32).to_be_bytes());
        cblc.extend([0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        cblc.extend([0; 24]);
        cblc.extend(first.to_be_bytes());
        cblc.extend(last.to_be_bytes());
        cblc.extend([ppem, ppem, 32, 1]);
        cblc.extend(first.to_be_bytes());
        cblc.extend(last.to_be_bytes());
        cblc.extend(8u32.to_be_bytes());
        cblc.extend([0, 1, 0, 17, 0, 0, 0, 4]);
        cblc.extend(offsets.iter().flat_map(|o| o.to_be_bytes()));
        (cblc, cbdt)
    }
}

#[cfg(test)]
mod tests {
    use super::sample::{cblc_cbdt, png, sbix};
    use super::*;

    fn ttf_with(tables: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut font = vec![0, 1, 0, 0];
        font.extend((tables.len() as u16).to_be_bytes());
        font.extend([0; 6]);
        let mut at = 12 + 16 * tables.len();
        let mut bodies = Vec::new();
        for (tag, data) in tables {
            font.extend(*tag);
            font.extend([0; 4]);
            font.extend((at as u32).to_be_bytes());
            font.extend((data.len() as u32).to_be_bytes());
            at += data.len();
            bodies.extend(*data);
        }
        [font, bodies].concat()
    }

    fn read(
        tables: &[(&[u8; 4], &[u8])],
        glyphs: u32,
    ) -> Option<(Vec<u16>, Vec<Picture<'static>>)> {
        let font: &'static [u8] = ttf_with(tables).leak();
        let ttf = Ttf::face(font, 0).unwrap();
        let mut budget = usize::MAX;
        let bitmaps = Bitmaps::read(&ttf, glyphs, &mut budget).unwrap()?;
        let pictures = bitmaps
            .glyphs
            .iter()
            .map(|glyph| bitmaps.picture(&ttf, *glyph).unwrap())
            .collect();
        Some((bitmaps.glyphs.to_vec(), pictures))
    }

    #[test]
    fn the_largest_sbix_strike_is_drawn_from_its_origin_offset_at_one_ppem_per_em() {
        let small = png(20, 20);
        let large = png(160, 160);
        let sbix = sbix(&[
            (20, &[None, Some((0, 0, b"png ", small))]),
            (
                160,
                &[
                    None,
                    Some((8, -16, b"png ", large)),
                    Some((0, 0, b"dupe", vec![0, 1])),
                    Some((0, 0, b"jpg ", vec![0xFF, 0xD8])),
                ],
            ),
        ]);
        let (glyphs, pictures) = read(&[(b"sbix", &sbix)], 4).unwrap();
        assert_eq!(glyphs, [1, 2]);
        assert_eq!(pictures[0], pictures[1]);
        let Picture {
            png,
            left,
            bottom,
            width,
            height,
        } = pictures[0];
        assert_eq!(png.len(), 33);
        assert_eq!([left, bottom, width, height], [0.05, -0.1, 1.0, 1.0]);
    }

    #[test]
    fn a_cbdt_glyph_is_placed_by_its_bearings_and_a_missing_one_is_not_a_bitmap() {
        let (cblc, cbdt) = cblc_cbdt(100, 3, &[Some(png(100, 100)), None, Some(png(1, 1))]);
        let (glyphs, pictures) = read(&[(b"CBDT", &cbdt), (b"CBLC", &cblc)], 6).unwrap();
        assert_eq!(glyphs, [3, 5]);
        let Picture {
            left,
            bottom,
            width,
            height,
            ..
        } = pictures[0];
        assert_eq!([left, bottom, width, height], [0.02, -0.1, 1.0, 1.0]);
    }

    #[test]
    fn a_crafted_cblc_listing_every_glyph_id_is_searched_not_scanned_per_glyph() {
        let (cblc, cbdt) = cblc_cbdt(100, 0, &[Some(png(100, 100))]);
        let image = (cbdt.len() - 4) as u16;
        let last = u16::MAX - 1;
        let mut crafted = cblc[..8 + BITMAP_SIZE].to_vec();
        crafted.extend([0, 0]);
        crafted.extend(last.to_be_bytes());
        crafted.extend(8u32.to_be_bytes());
        crafted.extend([0, 4, 0, 17, 0, 0, 0, 4]);
        crafted.extend(u32::from(u16::MAX).to_be_bytes());
        for glyph in 0..=last {
            crafted.extend(glyph.to_be_bytes());
            crafted.extend([0, 0]);
        }
        crafted.extend(u16::MAX.to_be_bytes());
        crafted.extend(image.to_be_bytes());
        let started = std::time::Instant::now();
        let (glyphs, _) = read(
            &[(b"CBDT", &cbdt), (b"CBLC", &crafted)],
            u32::from(u16::MAX),
        )
        .unwrap();
        assert_eq!(glyphs, [last]);
        assert!(
            started.elapsed() < std::time::Duration::from_millis(500),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn an_sbix_dupe_of_a_glyph_past_the_count_is_not_a_bitmap() {
        let strike = sbix(&[(
            160,
            &[
                Some((0, 0, b"dupe", vec![0, 2])),
                Some((0, 0, b"dupe", vec![0, 1])),
                Some((0, 0, b"png ", png(160, 160))),
            ],
        )]);
        assert_eq!(read(&[(b"sbix", &strike)], 2).unwrap().0, Vec::<u16>::new());
        assert_eq!(read(&[(b"sbix", &strike)], 3).unwrap().0, [0, 2]);
    }

    #[test]
    fn truncated_or_malformed_tables_read_as_far_as_they_go_without_panicking() {
        let strike = sbix(&[(160, &[Some((0, 0, b"png ", png(160, 160)))])]);
        let (cblc, cbdt) = cblc_cbdt(100, 0, &[Some(png(100, 100))]);
        for cut in 0..strike.len() {
            read(&[(b"sbix", &strike[..cut])], 1);
        }
        for cut in 0..cblc.len() {
            read(&[(b"CBDT", &cbdt), (b"CBLC", &cblc[..cut])], 1);
        }
        for cut in 0..cbdt.len() {
            read(&[(b"CBDT", &cbdt[..cut]), (b"CBLC", &cblc)], 1);
        }
        let mut huge = cblc.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        huge[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        read(&[(b"CBDT", &cbdt), (b"CBLC", &huge)], 1);
        for format in [2u16, 3, 4, 5, 99] {
            let mut other = cblc.clone();
            let sub = 8 + BITMAP_SIZE + 8;
            other[sub..sub + 2].copy_from_slice(&format.to_be_bytes());
            read(&[(b"CBDT", &cbdt), (b"CBLC", &other)], 1);
        }
        let mut looped = sbix(&[(160, &[Some((0, 0, b"dupe", vec![0, 0]))])]);
        looped.push(0);
        assert_eq!(read(&[(b"sbix", &looped)], 1).unwrap().0, Vec::<u16>::new());
    }

    #[test]
    fn a_strike_the_glyph_count_overruns_is_not_read() {
        let sbix = sbix(&[(160, &[Some((0, 0, b"png ", png(160, 160)))])]);
        assert!(read(&[(b"sbix", &sbix)], 1000).is_none());
        let mut budget = 0;
        let font: &'static [u8] = ttf_with(&[(b"sbix", &sbix)]).leak();
        let ttf = Ttf::face(font, 0).unwrap();
        assert_eq!(
            Bitmaps::read(&ttf, 1, &mut budget).unwrap_err(),
            FontError::TooLarge
        );
    }
}
