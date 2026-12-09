use std::borrow::Cow;

use subsetter::{GlyphRemapper, Tag};

use super::face::{FaceInfo, Outlines};
use crate::layout::fonts::{FontError, Ttf, be16};
use crate::layout::variation::Variation;
use crate::{Error, Result};

pub(super) fn embed(
    data: &[u8],
    index: u32,
    info: &FaceInfo,
    variation: &Variation,
    remapper: &GlyphRemapper,
) -> Result<Vec<u8>> {
    if info.subsettable {
        return subset(data, index, info, variation, remapper);
    }
    if variation.is_empty() && info.outlines != Outlines::Cff2 {
        return standalone(data, index, info.outlines);
    }
    let every_glyph = GlyphRemapper::new_from_glyphs_sorted(&(0..info.glyphs).collect::<Vec<_>>());
    subset(data, index, info, variation, &every_glyph)
}

fn subset(
    data: &[u8],
    index: u32,
    info: &FaceInfo,
    variation: &Variation,
    remapper: &GlyphRemapper,
) -> Result<Vec<u8>> {
    let coordinates: Vec<(Tag, f32)> = variation
        .iter()
        .map(|(tag, value)| (Tag::new(tag), *value))
        .collect();
    subsetter::subset_with_variations(data, index, &coordinates, remapper).map_err(|err| {
        Error::invalid_argument(
            "pdf_font_subset_failed",
            format!("{} could not be subset for embedding: {err}", info.label),
        )
    })
}

fn standalone(data: &[u8], index: u32, outlines: Outlines) -> Result<Vec<u8>> {
    if data.get(..4) != Some(b"ttcf") {
        return Ok(data.to_vec());
    }
    let ttf = Ttf::face(data, index).map_err(FontError::into_error)?;
    let tables: Vec<([u8; 4], Cow<[u8]>)> = ttf
        .tables()
        .map(|(tag, table)| (tag, Cow::Borrowed(table)))
        .collect();
    let total = tables
        .iter()
        .try_fold(0_usize, |sum, (_, table)| sum.checked_add(table.len()));
    if tables.len() >= 4096 || total.is_none_or(|total| total > data.len()) {
        return Err(FontError::Malformed("table directory").into_error());
    }
    Ok(sfnt(tables, outlines))
}

pub(super) fn blank_twin(data: &[u8], index: u32) -> Result<Vec<u8>> {
    let ttf = Ttf::face(data, index).map_err(FontError::into_error)?;
    let table = |tag: &[u8; 4]| {
        let table = ttf
            .table(tag)
            .ok_or(FontError::Malformed("table directory"));
        table.map_err(FontError::into_error)
    };
    let glyphs = be16(table(b"maxp")?, 4).ok_or(FontError::Malformed("maxp").into_error())?;
    let mut head = table(b"head")?.to_vec();
    if head.len() < 54 {
        return Err(FontError::Malformed("head").into_error());
    }
    head[50..52].fill(0);
    let mut maxp = vec![0; 32];
    maxp[..4].copy_from_slice(&[0, 1, 0, 0]);
    maxp[4..6].copy_from_slice(&glyphs.to_be_bytes());
    maxp[14..16].copy_from_slice(&1u16.to_be_bytes());
    let mut post = ttf
        .table(b"post")
        .unwrap_or_default()
        .get(..32)
        .map_or_else(|| vec![0; 32], <[u8]>::to_vec);
    post[..4].copy_from_slice(&[0, 3, 0, 0]);
    let mut tables: Vec<([u8; 4], Cow<[u8]>)> = vec![
        (*b"head", Cow::Owned(head)),
        (*b"maxp", Cow::Owned(maxp)),
        (*b"post", Cow::Owned(post)),
        (*b"loca", Cow::Owned(blank_loca(glyphs))),
        (*b"glyf", Cow::Borrowed(&EMPTY_GLYPH)),
    ];
    for tag in [b"cmap", b"hhea", b"hmtx", b"name", b"OS/2"] {
        if let Some(found) = ttf.table(tag) {
            tables.push((*tag, Cow::Borrowed(found)));
        }
    }
    Ok(sfnt(tables, Outlines::TrueType))
}

const EMPTY_GLYPH: [u8; 12] = [0; 12];

fn blank_loca(glyphs: u16) -> Vec<u8> {
    let end = (EMPTY_GLYPH.len() as u16 / 2).to_be_bytes();
    let mut loca = vec![0, 0];
    loca.extend(std::iter::repeat_n(end, usize::from(glyphs)).flatten());
    loca
}

fn sfnt(mut tables: Vec<([u8; 4], Cow<[u8]>)>, outlines: Outlines) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);
    let count = tables.len() as u16;
    let selector = count.checked_ilog2().unwrap_or(0) as u16;
    let search_range = 16 << selector;
    let version: &[u8; 4] = match outlines {
        Outlines::TrueType => &[0, 1, 0, 0],
        Outlines::Cff | Outlines::Cff2 => b"OTTO",
    };
    let mut out = version.to_vec();
    for field in [count, search_range, selector, count * 16 - search_range] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    let mut adjustment = None;
    for (tag, table) in &mut tables {
        if tag == b"head" && table.len() >= 12 {
            table.to_mut()[8..12].fill(0);
            adjustment = Some(offset + 8);
        }
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(table).to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(table.len() as u32).to_be_bytes());
        offset += table.len().next_multiple_of(4);
    }
    for (_, table) in &tables {
        out.extend_from_slice(table);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    if let Some(at) = adjustment {
        let value = CHECKSUM_MAGIC.wrapping_sub(checksum(&out));
        out[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;

fn checksum(table: &[u8]) -> u32 {
    table.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

pub(super) struct Advances<'a> {
    hmtx: &'a [u8],
    metrics: usize,
    scale: f64,
}

impl<'a> Advances<'a> {
    pub(super) fn read(program: &'a [u8]) -> Result<Advances<'a>> {
        let ttf = Ttf::face(program, 0).map_err(FontError::into_error)?;
        let malformed = |table| FontError::Malformed(table).into_error();
        let units_per_em = ttf
            .table(b"head")
            .and_then(|head| be16(head, 18))
            .filter(|units| *units > 0)
            .ok_or_else(|| malformed("head"))?;
        let metrics = ttf
            .table(b"hhea")
            .and_then(|hhea| be16(hhea, 34))
            .map(usize::from)
            .ok_or_else(|| malformed("hhea"))?;
        let hmtx = ttf
            .table(b"hmtx")
            .filter(|hmtx| metrics > 0 && hmtx.len() / 4 >= metrics)
            .ok_or_else(|| malformed("hmtx"))?;
        Ok(Advances {
            hmtx,
            metrics,
            scale: 1000.0 / f64::from(units_per_em),
        })
    }

    pub(super) fn width(&self, glyph: u16) -> f64 {
        let at = usize::from(glyph).min(self.metrics - 1) * 4;
        be16(self.hmtx, at).map_or(0.0, |width| f64::from(width) * self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Face;

    #[test]
    fn checksums_pad_the_last_word_with_zeros() {
        assert_eq!(checksum(&[0, 0, 0, 1, 0, 0, 0, 2]), 3);
        assert_eq!(checksum(&[1]), 0x0100_0000);
        assert_eq!(checksum(&[0xFF; 8]), 0xFFFF_FFFE);
    }

    fn collection(count: u16) -> Vec<u8> {
        let mut data = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10\0\x01\0\0".to_vec();
        data.extend_from_slice(&count.to_be_bytes());
        data.resize(data.len() + 6 + 16 * usize::from(count), 0);
        data
    }

    #[test]
    fn a_blank_twin_keeps_the_faces_glyphs_and_advances_with_every_glyph_blank_and_subsets() {
        let font = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/noto-emoji/NotoEmoji-Regular.ttf"
        ))
        .unwrap();
        let twin = blank_twin(&font, 0).unwrap();
        let (font, twin): (std::sync::Arc<[u8]>, std::sync::Arc<[u8]>) = (font.into(), twin.into());
        let (face, copy) = (
            Face::read_at(&font, 0).unwrap(),
            Face::read_at(&twin, 0).unwrap(),
        );
        for ch in ['\u{2705}', '\u{274C}', ' '] {
            assert_eq!(copy.glyph(ch), face.glyph(ch), "{ch:?}");
            assert_eq!(copy.advance(ch), face.advance(ch), "{ch:?}");
        }
        let info = FaceInfo::read(&twin, 0).unwrap();
        assert_eq!(info.outlines, Outlines::TrueType);
        let ttf = Ttf::face(&twin, 0).unwrap();
        let glyphs = usize::from(info.glyphs);
        let loca = ttf.table(b"loca").unwrap();
        assert_eq!(loca.len(), 2 * (glyphs + 1));
        let ends: Vec<u16> = (1..=glyphs).map(|at| be16(loca, 2 * at).unwrap()).collect();
        assert!(
            ends.iter()
                .all(|end| usize::from(*end) * 2 == EMPTY_GLYPH.len())
        );
        let check = face.glyph('\u{2705}').unwrap();
        let remapper = GlyphRemapper::new_from_glyphs_sorted(&[0, check]);
        assert!(subset(&twin, 0, &info, &Variation::new(), &remapper).is_ok());
    }

    #[test]
    fn a_table_directory_its_header_cannot_count_is_refused() {
        let font = standalone(&collection(4095), 0, Outlines::TrueType).unwrap();
        assert_eq!(font[4..12], [0x0F, 0xFF, 0x80, 0, 0, 0x0B, 0x7F, 0xF0]);
        let error = standalone(&collection(4096), 0, Outlines::TrueType).unwrap_err();
        assert!(error.to_string().contains("table directory"), "{error}");
    }
}
