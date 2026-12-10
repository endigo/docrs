//! Fonts for layout: faces, metrics and font sets.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, OnceLock};

use super::bitmaps::Bitmaps;
use super::ccmp::{self, Ccmp};
use super::colr::Colr;
use super::gpos;
use super::gsub::{self, Cluster, JOINED, LIGATURE, Ligatures};
use super::ignorable::unmapped;
use super::model::MathScripts;
use super::morx::{self, Morx};
use super::pictographic::emoji;
use super::variation::{Fvar, Style, optical_label};
use crate::error::{Error, Result};
use crate::txn::Txn;

/// One face's metrics, in font units.
#[derive(Debug, Clone)]
pub struct Face {
    /// Family name as documents name it (`Calibri Light`, `Aptos`).
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    symbol: bool,
    serif: Option<bool>,
    east_asian: EastAsian,
    embeddable: bool,
    outlines: bool,
    bitmaps: Option<Arc<Bitmaps>>,
    colour: Arc<[u16]>,
    colr: Option<Arc<Colr>>,
    units_per_em: f64,
    ascender: f64,
    descender: f64,
    line_gap: f64,
    hhea_ascent: f64,
    average_width: f64,
    script_sizes: [f64; 2],
    script_offsets: [f64; 2],
    codepoints: Arc<[u32]>,
    widths: Arc<[u16]>,
    glyphs: Arc<[u16]>,
    kerning: [Arc<[KernPair]>; 2],
    ligatures: Option<Arc<Ligatures>>,
    ccmp: Option<Arc<Ccmp>>,
    morx: Option<Arc<Morx>>,
    underline: Option<Stroke>,
    strikeout: Option<Stroke>,
    math: Option<MathScripts>,
    file: Option<Arc<FontFile>>,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    instance: Option<Style>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stroke {
    pub offset: f64,
    pub thickness: f64,
}

const MAX_STROKE: f64 = 0.2;

impl Stroke {
    fn read(
        top: Option<u16>,
        thickness: Option<u16>,
        units_per_em: f64,
        tops: std::ops::RangeInclusive<f64>,
    ) -> Option<Stroke> {
        let top = f64::from(top? as i16) / units_per_em;
        let thickness = f64::from(thickness? as i16) / units_per_em;
        (thickness > 0.0 && thickness <= MAX_STROKE && tops.contains(&top)).then(|| Stroke {
            offset: top - thickness / 2.0,
            thickness,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EastAsian {
    No,
    Tall,
    TallUnmeasured,
    Unmeasured,
}

impl EastAsian {
    fn read(os2: Option<&[u8]>, mapping: &[(u32, u16)], family: &str, cff: bool) -> EastAsian {
        let claims = os2
            .and_then(|os2| be16(os2, 78))
            .is_some_and(|high| high & 0x003E != 0);
        let maps = [0x4E00, 0x3042, 0xAC00]
            .iter()
            .any(|code| mapping.binary_search_by_key(code, |(c, _)| *c).is_ok());
        let unmeasured = cff && maps || family.starts_with("PingFang");
        match os2 {
            _ if unmeasured && (claims || os2.is_none() && maps) => EastAsian::TallUnmeasured,
            _ if claims => EastAsian::Tall,
            None if maps => EastAsian::Tall,
            Some(_) if maps => EastAsian::Unmeasured,
            _ => EastAsian::No,
        }
    }

    fn of_builtin(family: &str) -> EastAsian {
        if EAST_ASIAN_BUILTINS.contains(&family) {
            EastAsian::Tall
        } else {
            EastAsian::No
        }
    }
}

const EAST_ASIAN_BUILTINS: [&str; 2] = ["Brush Script MT", "MS Gothic"];

const UNDERLINE: Stroke = Stroke {
    offset: -0.142_578,
    thickness: 0.073_242,
};
const STRIKEOUT: Stroke = Stroke {
    offset: 0.233_887,
    thickness: 0.049_805,
};

/// The font program a face was read from, and where the face's table
/// directory starts in it.
pub struct FontFile {
    source: FileSource,
    offset: usize,
    index: u32,
}

enum FileSource {
    Bytes(Arc<[u8]>),
    Part { name: String, key: Option<[u8; 16]> },
}

impl FontFile {
    #[cfg_attr(not(feature = "pdf"), allow(dead_code))]
    pub(crate) fn read<'a>(&'a self, txn: &'a Txn<'_>) -> Option<Cow<'a, [u8]>> {
        match &self.source {
            FileSource::Bytes(bytes) => Some(Cow::Borrowed(bytes)),
            FileSource::Part { name, key: None } => txn.binary(name),
            FileSource::Part {
                name,
                key: Some(key),
            } => {
                let mut bytes = txn.binary(name)?.into_owned();
                xor_font_key(&mut bytes, key);
                Some(Cow::Owned(bytes))
            }
        }
    }

    /// Offset of the face's table directory (0 outside a collection).
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// The face's index in its collection (0 outside one).
    pub fn index(&self) -> u32 {
        self.index
    }

    pub(crate) fn bytes(&self) -> Option<&Arc<[u8]>> {
        match &self.source {
            FileSource::Bytes(bytes) => Some(bytes),
            FileSource::Part { .. } => None,
        }
    }
}

impl std::fmt::Debug for FontFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("FontFile");
        match &self.source {
            FileSource::Bytes(bytes) => out.field("bytes", &bytes.len()),
            FileSource::Part { name, key } => {
                out.field("part", name).field("keyed", &key.is_some())
            }
        };
        out.field("offset", &self.offset).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FontError {
    Malformed(&'static str),
    Unnamed,
    Unsupported(&'static str),
    CmapUnsorted,
    CmapReversedRange,
    CmapOutOfRange,
    TooLarge,
}

impl FontError {
    pub(crate) fn into_error(self) -> Error {
        let (reason, message) = match self {
            FontError::Malformed(table) => (
                "font_malformed",
                format!("font table {table} is missing or malformed"),
            ),
            FontError::Unnamed => (
                "font_malformed",
                "the font names no family or style (name ids 1 and 2)".into(),
            ),
            FontError::Unsupported(message) => ("font_format_unsupported", message.to_string()),
            FontError::CmapUnsorted => (
                "font_cmap_invalid",
                "cmap ranges are unsorted or overlap".into(),
            ),
            FontError::CmapReversedRange => (
                "font_cmap_invalid",
                "a cmap range ends before it starts".into(),
            ),
            FontError::CmapOutOfRange => (
                "font_cmap_invalid",
                "a cmap range maps past the last code point or glyph".into(),
            ),
            FontError::TooLarge => (
                "font_too_large",
                "the font maps or kerns too many entries".into(),
            ),
        };
        Error::invalid_argument(reason, message)
    }
}

pub(crate) type Parsed<T> = std::result::Result<T, FontError>;

type KernPair = ((u32, u32), i16);

/// The pairs Word for Mac kerns by: in compatibility mode 15, the `GPOS`
/// `kern` feature where the font has one, else its `kern` table; below
/// mode 15 the `kern` table alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kerning {
    /// The `GPOS` `kern` feature's pairs where the font has one, else its
    /// `kern` table's.
    Mode15 = 0,
    /// The `kern` table's pairs alone.
    KernTable = 1,
}

const MAX_MAPPINGS: usize = 0x11_0000;

pub(crate) const FILE_BUDGET: usize = 4 * MAX_MAPPINGS;

const MAX_LIGATURES: usize = 255 - KERN_CODEPOINTS.len();

const KERN_CODEPOINTS: [u32; 103] = {
    let mut out = [0u32; 103];
    let mut index = 0;
    while index < 95 {
        out[index] = 0x20 + index as u32;
        index += 1;
    }
    let extra = [0xA0, 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026];
    let mut k = 0;
    while k < extra.len() {
        out[95 + k] = extra[k];
        k += 1;
    }
    out
};

impl Face {
    /// Advance width of `ch` in ems (the average width when the face has
    /// no glyph for it).
    pub fn advance(&self, ch: char) -> f64 {
        let width = match self.mapped(ch) {
            Some(index) if self.widths[index] < UNKNOWN => f64::from(self.widths[index]),
            _ => self.average_width,
        };
        width / self.units_per_em
    }

    /// The glyph `ch` maps to, when the face was read from a font file.
    pub fn glyph(&self, ch: char) -> Option<u16> {
        self.glyphs.get(self.mapped(ch)?).copied()
    }

    pub(crate) fn shown_as(&self, ch: char) -> char {
        let soft = ch == '\u{AD}' && !self.symbol && !symbol_encoded(&self.family);
        if soft || ch == '\u{2011}' && self.glyph(ch).is_none() {
            '-'
        } else {
            ch
        }
    }

    pub(crate) fn math_scripts(&self) -> Option<MathScripts> {
        self.math
    }

    /// The font file the face was read from, for subsetting.
    pub fn file(&self) -> Option<&FontFile> {
        self.file.as_deref()
    }

    pub(crate) fn embeddable(&self) -> bool {
        self.file.is_some() && self.embeddable
    }

    pub(crate) fn lacks(&self, ch: char) -> bool {
        match self.file {
            Some(_) => self.glyph(ch).is_none(),
            None => fallback_symbol(ch) && self.recorded(ch) == Some(MISSING),
        }
    }

    pub(crate) fn has(&self, ch: char) -> bool {
        match self.file {
            Some(_) => self.glyph(ch).is_some(),
            None => self.recorded(ch).is_some_and(|width| width < UNKNOWN),
        }
    }

    fn recorded(&self, ch: char) -> Option<u16> {
        self.mapped(ch).map(|at| self.widths[at])
    }

    pub(crate) fn ligate(&self, features: u8, text: &[u32]) -> Option<Vec<Cluster>> {
        self.ligatures
            .as_ref()
            .filter(|ligatures| ligatures.offers(features))?
            .ligate(features, text)
    }

    pub(crate) fn ligates(&self, features: u8) -> bool {
        self.ligatures
            .as_ref()
            .is_some_and(|ligatures| ligatures.offers(features))
    }

    pub(crate) fn joined(&self, text: &[char]) -> Option<u16> {
        self.join_glyphs(text, false).or_else(|| {
            text.contains(&'\u{FE0F}')
                .then(|| self.join_glyphs(text, true))
                .flatten()
        })
    }

    fn join_glyphs(&self, text: &[char], skip_selector: bool) -> Option<u16> {
        let mut glyphs: Vec<u16> = text
            .iter()
            .filter(|&&ch| !(skip_selector && ch == '\u{FE0F}') && !unmapped(self, ch))
            .map(|ch| self.glyph(*ch))
            .collect::<Option<_>>()?;
        let substituted = match (&self.ccmp, &self.morx) {
            (Some(ccmp), _) => ccmp.substitute(&mut glyphs),
            (None, Some(morx)) => morx.substitute(&mut glyphs),
            (None, None) => return None,
        };
        match (substituted, &glyphs[..]) {
            (true, [glyph]) => Some(*glyph),
            _ => None,
        }
    }

    pub(crate) fn key_advance(&self, key: u32) -> f64 {
        let joined = joined_glyph(key).and_then(|glyph| match (&self.ccmp, &self.morx) {
            (Some(ccmp), _) => ccmp.advance(glyph),
            (None, morx) => morx.as_ref()?.advance(glyph),
        });
        match joined.or_else(|| self.ligatures.as_ref()?.advance(key)) {
            Some(width) => f64::from(width) / self.units_per_em,
            None => char::from_u32(key).map_or(0.0, |ch| self.advance(ch)),
        }
    }

    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub(crate) fn ligature_glyph(&self, key: u32) -> Option<u16> {
        joined_glyph(key).or_else(|| self.ligatures.as_ref()?.glyph(key))
    }

    pub(crate) fn draws(&self, ch: char) -> bool {
        self.glyph(ch).is_some_and(|glyph| self.draws_glyph(glyph))
    }

    pub(crate) fn draws_glyph(&self, glyph: u16) -> bool {
        self.embeddable()
            && (self.bitmaps().is_some_and(|b| b.has(glyph))
                || self.outlines && !self.undrawn_colour(glyph))
    }

    pub(crate) fn bitmaps(&self) -> Option<&Bitmaps> {
        self.bitmaps.as_deref()
    }

    fn undrawn_colour(&self, glyph: u16) -> bool {
        self.colour.binary_search(&glyph).is_ok() && self.layers(glyph).is_none()
    }

    pub(crate) fn layers(&self, glyph: u16) -> Option<&[super::colr::Layer]> {
        self.colr.as_ref().filter(|_| self.outlines)?.layers(glyph)
    }

    pub(crate) fn colour_glyph(&self, ch: char) -> bool {
        self.glyph(ch).is_some() && !self.outlined(ch)
    }

    fn outlined(&self, ch: char) -> bool {
        self.glyph(ch)
            .is_some_and(|glyph| !self.undrawn_colour(glyph))
    }

    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub(crate) fn instance(&self) -> Option<Style> {
        self.instance
    }

    fn instanced(&self, style: Style) -> Option<Face> {
        use skrifa::{GlyphId, MetadataProvider, instance::Size};
        let file = self.file.as_deref()?;
        let data = file.bytes()?;
        let fvar = Ttf::new_at(data, file.offset).ok()?.table(b"fvar")?;
        let variation = Fvar::read(fvar).variation(style);
        if variation.is_empty() {
            return None;
        }
        let font = skrifa::FontRef::from_index(data, file.index).ok()?;
        let location = font.axes().location(
            variation
                .iter()
                .map(|(tag, value)| (skrifa::Tag::new(tag), *value)),
        );
        let metrics = font.glyph_metrics(Size::unscaled(), &location);
        let widths = self
            .glyphs
            .iter()
            .map(|glyph| {
                metrics
                    .advance_width(GlyphId::new(u32::from(*glyph)))
                    .map_or(0, |width| (width.round() as u16).min(u16::MAX - 1))
            })
            .collect();
        let ligatures = self.ligatures.as_ref().map(|ligatures| {
            Arc::new(ligatures.with_advances(|glyph| {
                metrics
                    .advance_width(GlyphId::new(u32::from(glyph)))
                    .map_or(0, |width| (width.round() as u16).min(u16::MAX - 1))
            }))
        });
        let axis = |tag: &[u8; 4]| variation.iter().find(|(t, _)| t == tag).map(|(_, v)| *v);
        Some(Face {
            bold: self.bold || axis(b"wght").is_some_and(|weight| weight >= 600.0),
            italic: self.italic || axis(b"ital").is_some() || axis(b"slnt").is_some(),
            widths,
            ligatures,
            instance: Some(style),
            ..self.clone()
        })
    }

    fn mapped(&self, ch: char) -> Option<usize> {
        let mut code = ch as u32;
        if self.symbol && (0x20..0x100).contains(&code) {
            code |= 0xF000;
        }
        self.codepoints.binary_search(&code).ok()
    }

    /// Kerning between `left` and `right` in ems by compatibility mode 15's
    /// pairs (0 when the face has no pair for them).
    pub fn kern(&self, left: char, right: char) -> f64 {
        self.kern_in(left, right, Kerning::Mode15)
    }

    /// Kerning between `left` and `right` in ems by `source`'s pairs (0
    /// when the face has no pair for them).
    pub fn kern_in(&self, left: char, right: char, source: Kerning) -> f64 {
        self.kern_keys(left as u32, right as u32, source)
    }

    pub(crate) fn kern_keys(&self, left: u32, right: u32, source: Kerning) -> f64 {
        let pairs = &self.kerning[source as usize];
        let find = |key| pairs.binary_search_by_key(&key, |(key, _)| *key).ok();
        let index = find((left, right)).or_else(|| {
            let ligatures = self.ligatures.as_deref()?;
            let letters = (ligatures.kerns_as(left, 0)?, ligatures.kerns_as(right, 1)?);
            (letters != (left, right)).then(|| find(letters)).flatten()
        });
        index.map_or(0.0, |index| f64::from(pairs[index].1) / self.units_per_em)
    }

    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub(crate) fn underline(&self) -> Stroke {
        self.underline.unwrap_or(UNDERLINE)
    }

    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub(crate) fn strikeout(&self) -> Stroke {
        self.strikeout.unwrap_or(STRIKEOUT)
    }

    /// Single line height in ems (Word for Mac: hhea ascender + descender
    /// + line gap).
    pub fn line_height(&self) -> f64 {
        (self.ascender + self.descender + self.line_gap) / self.units_per_em
    }

    #[cfg(feature = "pdf")]
    pub(crate) fn line_box_unmeasured(&self) -> bool {
        matches!(
            self.east_asian,
            EastAsian::Unmeasured | EastAsian::TallUnmeasured
        )
    }

    pub(crate) fn line_box(&self) -> (f64, f64) {
        if !matches!(self.east_asian, EastAsian::Tall | EastAsian::TallUnmeasured) {
            return (self.line_height(), self.ascent());
        }
        let height = (self.ascender + self.descender) / self.units_per_em;
        (1.3 * height, self.ascender() + 0.15 * height)
    }

    #[cfg(test)]
    pub(crate) fn with_script_metrics(family: &str, metrics: [u16; 6]) -> Face {
        let [ascender, descender, line_gap, size, sup, sub] = metrics.map(f64::from);
        Face {
            family: family.to_string(),
            units_per_em: 2048.0,
            ascender,
            descender,
            line_gap,
            hhea_ascent: ascender + line_gap,
            script_sizes: [size / 2048.0; 2],
            script_offsets: [sup / 2048.0, sub / 2048.0],
            ..(*builtin()[0]).clone()
        }
    }

    pub(crate) fn script_size(&self, superscript: bool) -> f64 {
        self.script_sizes[usize::from(!superscript)]
    }

    pub(crate) fn script_offset(&self, superscript: bool) -> f64 {
        self.script_offsets[usize::from(!superscript)]
    }

    pub(crate) fn ascender(&self) -> f64 {
        self.ascender / self.units_per_em
    }

    pub(crate) fn hhea_ascent(&self) -> f64 {
        self.hhea_ascent / self.units_per_em
    }

    /// Ascent plus line gap in ems.
    pub fn ascent(&self) -> f64 {
        (self.ascender + self.line_gap) / self.units_per_em
    }

    pub(crate) fn descent(&self) -> f64 {
        self.descender / self.units_per_em
    }

    /// Metrics read from a TrueType/OpenType font file (one face of a
    /// collection), keeping the advances of every mapped code point.
    pub fn parse(data: &[u8], family: &str, bold: bool, italic: bool) -> Option<Face> {
        Face::try_parse(data, family, bold, italic).ok()
    }

    /// [`Face::parse`], saying why a face could not be read
    /// (`invalid_argument`: `font_malformed`, `font_cmap_invalid`,
    /// `font_too_large`, or `font_format_unsupported` for a cmap without
    /// format 4 or 12).
    pub fn try_parse(data: &[u8], family: &str, bold: bool, italic: bool) -> Result<Face> {
        let mut budget = FILE_BUDGET;
        Ttf::face(data, 0)
            .and_then(|ttf| Face::from_ttf(&ttf, family, bold, italic, &mut budget))
            .map_err(FontError::into_error)
    }

    pub(crate) fn parse_embedded(
        plain: &[u8],
        part: &str,
        key: Option<[u8; 16]>,
        family: &str,
        budget: &mut usize,
    ) -> Parsed<Face> {
        let offset = face_view(plain, 0).ok_or(FontError::Malformed("ttcf"))?;
        let face = Face::from_ttf(&Ttf::new_at(plain, offset)?, family, false, false, budget)?;
        let name = part.to_string();
        Ok(face.with_file(FontFile {
            source: FileSource::Part { name, key },
            offset,
            index: 0,
        }))
    }

    #[cfg(feature = "pdf")]
    pub(crate) fn read_at(data: &Arc<[u8]>, index: usize) -> Result<Face> {
        let mut budget = FILE_BUDGET;
        read_face(data, index, &mut budget)
            .map(|named| named.face)
            .map_err(FontError::into_error)
    }

    fn with_file(self, file: FontFile) -> Face {
        Face {
            file: Some(Arc::new(file)),
            ..self
        }
    }

    pub(crate) fn restyled(&self, family: &str, bold: bool, italic: bool) -> Face {
        Face {
            family: family.to_string(),
            bold,
            italic,
            ..self.clone()
        }
    }

    fn from_ttf(
        ttf: &Ttf<'_>,
        family: &str,
        bold: bool,
        italic: bool,
        budget: &mut usize,
    ) -> Parsed<Face> {
        let head = ttf.table(b"head").ok_or(FontError::Malformed("head"))?;
        let units_per_em = be16(head, 18)
            .filter(|u| *u != 0)
            .ok_or(FontError::Malformed("head"))?;
        let units_per_em = f64::from(units_per_em);
        let hhea = ttf.table(b"hhea").ok_or(FontError::Malformed("hhea"))?;
        let field = |at| be16(hhea, at).ok_or(FontError::Malformed("hhea"));
        let ascender = f64::from(field(4)? as i16);
        let descender = -f64::from(field(6)? as i16);
        let line_gap = f64::from(field(8)? as i16);
        let (line_gap, hhea_ascent) =
            word_measured_copy(family, (bold, italic), [units_per_em, ascender, descender]).map_or(
                (line_gap, ascender + line_gap),
                |face| {
                    let hhea_ascent = if line_gap == 0.0 {
                        face.hhea_ascent
                    } else {
                        ascender + line_gap
                    };
                    (face.line_gap, hhea_ascent)
                },
            );
        let metrics = usize::from(field(34)?);
        let hmtx = ttf
            .table(b"hmtx")
            .filter(|hmtx| metrics != 0 && hmtx.len() / 4 >= metrics)
            .ok_or(FontError::Malformed("hmtx"))?;
        let os2 = ttf.table(b"OS/2");
        let post = ttf.table(b"post");
        let average_width = os2
            .and_then(|os2| be16(os2, 2))
            .map_or(units_per_em / 2.0, |w| f64::from(w as i16).max(1.0));
        let script = |at, fallback| {
            os2.and_then(|os2| be16(os2, at))
                .map(|value| f64::from(value as i16) / units_per_em)
                .filter(|ems| *ems > 0.0 && *ems <= 1.0)
                .unwrap_or(fallback)
        };
        let glyphs = ttf
            .table(b"maxp")
            .and_then(|maxp| be16(maxp, 4))
            .map_or(0x1_0000, u32::from);
        let mut mapping = cmap(
            ttf.table(b"cmap").ok_or(FontError::Malformed("cmap"))?,
            glyphs,
            budget,
        )?;
        let mapping_is_symbol = !mapping.iter().any(|(c, _)| *c == 0x41)
            && mapping.iter().any(|(c, _)| (0xF020..0xF100).contains(c));
        mapping.sort_unstable();
        mapping.dedup_by_key(|(c, _)| *c);
        let advance = |glyph: u16| {
            let index = usize::from(glyph).min(metrics - 1);
            be16(hmtx, index * 4).map_or(0, |width| width.min(u16::MAX - 1))
        };
        let ligatures = ttf
            .table(b"GSUB")
            .and_then(|table| read_ligatures(table, glyphs, &mapping, advance, budget));
        let kerning = kerning(ttf, &mapping, ligatures.as_deref(), budget)?;
        let ccmp = ttf
            .table(b"GSUB")
            .filter(|_| maps_emoji_parts(&mapping))
            .and_then(|table| read_joins(table, glyphs, &advance, budget, ccmp::read));
        let morx = ttf
            .table(b"morx")
            .filter(|_| ccmp.is_none() && maps_emoji_parts(&mapping))
            .and_then(|table| read_joins(table, glyphs, &advance, budget, morx::read));
        Ok(Face {
            family: family.to_string(),
            bold,
            italic,
            symbol: mapping_is_symbol,
            serif: os2
                .and_then(|os2| os2.get(33))
                .and_then(|&style| panose_serif(style)),
            east_asian: EastAsian::read(os2, &mapping, family, ttf.table(b"CFF ").is_some()),
            embeddable: licence(ttf).0,
            outlines: ttf.table(b"glyf").is_some() || ttf.table(b"CFF ").is_some(),
            bitmaps: Bitmaps::read(ttf, glyphs, budget)?.map(Arc::new),
            colour: match ttf.table(b"COLR") {
                Some(colr) => colour_glyphs(colr, budget)?,
                None => Arc::new([]),
            },
            colr: match (ttf.table(b"COLR"), ttf.table(b"CPAL")) {
                (Some(colr), Some(cpal)) => Colr::read(colr, cpal, glyphs, budget)?.map(Arc::new),
                _ => None,
            },
            units_per_em,
            ascender,
            descender,
            line_gap,
            hhea_ascent,
            average_width,
            script_sizes: [script(20, SCRIPT_SIZE), script(12, SCRIPT_SIZE)],
            script_offsets: [script(24, SCRIPT_OFFSETS[0]), script(16, SCRIPT_OFFSETS[1])],
            codepoints: mapping.iter().map(|(c, _)| *c).collect(),
            widths: mapping.iter().map(|(_, glyph)| advance(*glyph)).collect(),
            glyphs: mapping.iter().map(|(_, glyph)| *glyph).collect(),
            kerning,
            ligatures,
            ccmp,
            morx,
            underline: post.and_then(|post| {
                Stroke::read(be16(post, 8), be16(post, 10), units_per_em, -0.5..=0.0)
            }),
            strikeout: os2.and_then(|os2| {
                Stroke::read(be16(os2, 28), be16(os2, 26), units_per_em, 0.0..=1.0)
            }),
            math: ttf
                .table(b"MATH")
                .and_then(|table| MathScripts::read(table, units_per_em)),
            file: None,
            instance: None,
        })
    }
}

pub(crate) fn joined_glyph(key: u32) -> Option<u16> {
    (JOINED..LIGATURE)
        .contains(&key)
        .then(|| (key - JOINED) as u16)
}

fn colour_glyphs(colr: &[u8], budget: &mut usize) -> Parsed<Arc<[u16]>> {
    let base_glyphs = (be16(colr, 2).map(u32::from), be32(colr, 4));
    let paint_list = be16(colr, 0)
        .filter(|version| *version >= 1)
        .and_then(|_| be32(colr, 14))
        .filter(|at| *at != 0);
    let paints = paint_list.map_or((None, None), |at| {
        (be32(colr, at as usize), at.checked_add(4))
    });
    let mut glyphs = Vec::new();
    for (count, at) in [base_glyphs, paints] {
        let (Some(count), Some(at)) = (count, at) else {
            continue;
        };
        let at = at as usize;
        let count = (count as usize).min(colr.len().saturating_sub(at) / 6);
        *budget = budget.checked_sub(count).ok_or(FontError::TooLarge)?;
        glyphs.extend((0..count).filter_map(|n| be16(colr, at + 6 * n)));
    }
    glyphs.sort_unstable();
    glyphs.dedup();
    Ok(glyphs.into())
}

fn read_ligatures(
    table: &[u8],
    glyphs: u32,
    mapping: &[(u32, u16)],
    advance: impl Fn(u16) -> u16,
    budget: &mut usize,
) -> Option<Arc<Ligatures>> {
    let kerned: Vec<(u32, u16)> = mapping
        .iter()
        .filter(|(c, _)| KERN_CODEPOINTS.contains(c))
        .copied()
        .collect();
    let allowed = *budget / 2;
    let mut left = allowed;
    let read = gsub::ligature_rules(table, glyphs, &mut left)
        .and_then(|rules| gsub::by_code_point(rules, &kerned, MAX_LIGATURES, advance, &mut left));
    *budget -= allowed - left;
    read.ok().flatten().map(Arc::new)
}

fn maps_emoji_parts(mapping: &[(u32, u16)]) -> bool {
    let pictographs = mapping.partition_point(|(c, _)| *c < 0x1F000);
    let keycap = mapping.binary_search_by_key(&0x20E3, |(c, _)| *c).is_ok();
    keycap || mapping.get(pictographs).is_some_and(|(c, _)| *c < 0x1FB00)
}

fn read_joins<A: Fn(u16) -> u16, T>(
    table: &[u8],
    glyphs: u32,
    advance: A,
    budget: &mut usize,
    read: impl FnOnce(&[u8], u32, A, &mut usize) -> Parsed<Option<T>>,
) -> Option<Arc<T>> {
    let allowed = *budget / 2;
    let mut left = allowed;
    let read = read(table, glyphs, advance, &mut left);
    *budget -= allowed - left;
    read.ok().flatten().map(Arc::new)
}

fn kerning(
    ttf: &Ttf<'_>,
    mapping: &[(u32, u16)],
    ligatures: Option<&Ligatures>,
    budget: &mut usize,
) -> Parsed<[Arc<[KernPair]>; 2]> {
    let mut by_glyph: HashMap<u16, Vec<u32>> = HashMap::new();
    for (c, glyph) in mapping {
        if KERN_CODEPOINTS.contains(c) {
            by_glyph.entry(*glyph).or_default().push(*c);
        }
    }
    let ligature_glyphs = ligatures.map_or(&[][..], Ligatures::glyphs);
    for (index, glyph) in ligature_glyphs.iter().enumerate() {
        by_glyph
            .entry(*glyph)
            .or_default()
            .push(LIGATURE + index as u32);
    }
    let mut glyphs: Vec<u16> = by_glyph.keys().copied().collect();
    glyphs.sort_unstable();
    let gpos = match ttf.table(b"GPOS") {
        Some(table) => gpos::kerning(table, &glyphs, budget)?,
        None => None,
    };
    let table = match ttf.table(b"kern") {
        Some(table) => kern_table_pairs(table, &by_glyph, budget)?,
        None => HashMap::new(),
    };
    let table: Arc<[KernPair]> = by_code_point(table, &by_glyph, budget)?.into();
    let mode_15 = match gpos {
        Some(pairs) => by_code_point(pairs, &by_glyph, budget)?,
        None => return Ok([table.clone(), table]),
    };
    if *mode_15 == *table {
        return Ok([table.clone(), table]);
    }
    Ok([mode_15.into(), table])
}

fn by_code_point(
    by_pair: HashMap<(u16, u16), i16>,
    by_glyph: &HashMap<u16, Vec<u32>>,
    budget: &mut usize,
) -> Parsed<Vec<KernPair>> {
    let pairs: usize = by_pair
        .keys()
        .map(|(left, right)| by_glyph[left].len() * by_glyph[right].len())
        .sum();
    *budget = budget.checked_sub(pairs).ok_or(FontError::TooLarge)?;
    let mut out = Vec::with_capacity(pairs);
    for ((left, right), value) in by_pair {
        for l in &by_glyph[&left] {
            for r in &by_glyph[&right] {
                out.push(((*l, *r), value));
            }
        }
    }
    out.sort_unstable_by_key(|(key, _)| *key);
    Ok(out)
}

fn kern_table_pairs(
    table: &[u8],
    by_glyph: &HashMap<u16, Vec<u32>>,
    budget: &mut usize,
) -> Parsed<HashMap<(u16, u16), i16>> {
    let mut by_pair: HashMap<(u16, u16), i16> = HashMap::new();
    let mut records = table.len() / 6;
    let mut exhausted = false;
    let mut read = |at: usize| -> Option<()> {
        let pairs = usize::from(be16(table, at)?);
        for index in 0..pairs {
            records = records.checked_sub(1)?;
            let Some(left_budget) = budget.checked_sub(1) else {
                exhausted = true;
                return None;
            };
            *budget = left_budget;
            let record = at.checked_add(8 + 6 * index)?;
            let (left, right) = (be16(table, record)?, be16(table, record + 2)?);
            let value = be16(table, record + 4)? as i16;
            if value != 0 && by_glyph.contains_key(&left) && by_glyph.contains_key(&right) {
                by_pair.entry((left, right)).or_insert(value);
            }
        }
        Some(())
    };
    if be16(table, 0) == Some(0) {
        let count = usize::from(be16(table, 2).unwrap_or(0));
        let mut at = 4;
        for _ in 0..count {
            let (Some(length), Some(coverage)) = (be16(table, at + 2), be16(table, at + 4)) else {
                break;
            };
            if coverage >> 8 == 0 && coverage & 1 != 0 && coverage & 6 == 0 {
                read(at + 6);
            }
            at += usize::from(length).max(6);
            if at >= table.len() {
                break;
            }
        }
    } else if be32(table, 0) == Some(0x0001_0000) {
        let count = be32(table, 4).unwrap_or(0).min(64);
        let mut at = 8;
        for _ in 0..count {
            let (Some(length), Some(coverage)) = (be32(table, at), be16(table, at + 4)) else {
                break;
            };
            if coverage & 0xFF == 0 && coverage & 0xE000 == 0 {
                read(at + 8);
            }
            match at.checked_add((length as usize).max(8)) {
                Some(next) if next < table.len() => at = next,
                _ => break,
            }
        }
    }
    if exhausted {
        return Err(FontError::TooLarge);
    }
    Ok(by_pair)
}

impl Face {
    /// Every face of a font file (one, or each of the first 64 of a
    /// collection), named and styled the way documents name fonts: the
    /// family, with a style other than regular, bold, italic or bold italic
    /// appended. Faces that cannot be read are skipped.
    pub fn parse_file(data: &[u8]) -> Vec<Face> {
        let mut budget = FILE_BUDGET;
        read_faces(&Arc::from(data), &mut budget)
            .into_iter()
            .filter_map(|read| read.ok().map(|named| named.face))
            .collect()
    }
}

const SCRIPT_SIZE: f64 = 1331.0 / 2048.0;

const SCRIPT_OFFSETS: [f64; 2] = [977.0 / 2048.0, 283.0 / 2048.0];

const MAX_COLLECTION_FACES: usize = 64;

struct Named {
    face: Face,
    info: FontInfo,
    names: [Option<String>; 3],
    unsupported: Option<&'static str>,
}

fn read_faces(data: &Arc<[u8]>, budget: &mut usize) -> Vec<Parsed<Named>> {
    let count = match data.get(..4) {
        Some(b"ttcf") => be32(data, 8).unwrap_or(0) as usize,
        Some(b"true" | b"OTTO" | [0, 1, 0, 0]) => 1,
        Some(b"wOFF" | b"wOF2") => {
            return vec![Err(FontError::Unsupported(
                "WOFF and WOFF2 fonts are not supported; supply the TTF or OTF file",
            ))];
        }
        Some(b"typ1" | b"%!PS" | b"%!Fo" | [0x80, 0x01, ..]) => {
            return vec![Err(FontError::Unsupported(
                "Type 1 fonts are not supported",
            ))];
        }
        _ => {
            return vec![Err(FontError::Unsupported(
                "not a TrueType or OpenType font (TTF, OTF, TTC or OTC)",
            ))];
        }
    };
    (0..count.min(MAX_COLLECTION_FACES))
        .map(|index| read_face(data, index, budget))
        .collect()
}

fn read_face(data: &Arc<[u8]>, index: usize, budget: &mut usize) -> Parsed<Named> {
    let offset = face_view(data, index).ok_or(FontError::Malformed("ttcf"))?;
    if !matches!(
        be32(data, offset),
        Some(0x0001_0000 | 0x7472_7565 | 0x4F54_544F)
    ) {
        return Err(FontError::Malformed("table directory"));
    }
    let ttf = Ttf::new_at(data, offset)?;
    let [Some(family), Some(subfamily), full, postscript] = ttf
        .table(b"name")
        .map(|table| names(table, [1, 2, 4, 6]))
        .unwrap_or_default()
    else {
        return Err(FontError::Unnamed);
    };
    let cff = ttf.table(b"CFF ").is_some();
    let unsupported = if ttf.table(b"CFF2").is_some() {
        Some("CFF2 fonts are not supported")
    } else if ttf.table(b"glyf").is_none() && !cff && !colour_bitmaps(&ttf) {
        Some("bitmap-only fonts other than sbix or CBDT colour fonts are not supported")
    } else {
        None
    };
    let (family, bold, italic) = document_style(family, &subfamily);
    let word_family = word_family(&ttf, &family);
    let face = Face::from_ttf(&ttf, &family, bold, italic, budget)
        .map_err(|error| unsupported.map_or(error, FontError::Unsupported))?;
    let (embeddable, subsettable) = licence(&ttf);
    let info = FontInfo {
        family,
        bold,
        italic,
        variable: ttf.table(b"fvar").is_some(),
        cff,
        embeddable,
        subsettable,
        word_family: word_family.clone(),
    };
    Ok(Named {
        face: face.with_file(FontFile {
            source: FileSource::Bytes(data.clone()),
            offset,
            index: index as u32,
        }),
        info,
        names: [full, postscript, word_family],
        unsupported,
    })
}

fn colour_bitmaps(ttf: &Ttf<'_>) -> bool {
    ttf.table(b"sbix").is_some() || ttf.table(b"CBDT").is_some() && ttf.table(b"CBLC").is_some()
}

fn word_family(ttf: &Ttf<'_>, family: &str) -> Option<String> {
    let fvar = Fvar::read(ttf.table(b"fvar")?);
    let label = optical_label(&fvar, ttf.table(b"STAT")?)?;
    let [label] = names(ttf.table(b"name")?, [label]);
    Some(format!("{family} {}", label?))
}

fn document_style(family: String, subfamily: &str) -> (String, bool, bool) {
    let words: Vec<&str> = subfamily
        .split_whitespace()
        .map(|w| if w == "Oblique" { "Italic" } else { w })
        .collect();
    let italic = words.contains(&"Italic");
    let rest: Vec<&str> = words.into_iter().filter(|w| *w != "Italic").collect();
    let bold = rest == ["Bold"];
    let plain = matches!(
        rest.as_slice(),
        [] | ["Regular"] | ["Roman"] | ["Plain"] | ["Book"] | ["Normal"] | ["Bold"]
    );
    let extra = rest.join(" ");
    let family = if plain || family.ends_with(&extra) {
        family
    } else {
        format!("{family} {extra}")
    };
    (family, bold, italic)
}

pub(crate) fn licence(ttf: &Ttf<'_>) -> (bool, bool) {
    let Some(os2) = ttf.table(b"OS/2") else {
        return (true, true);
    };
    let fs_type = be16(os2, 8).unwrap_or(0);
    let defined = |bit: u16| be16(os2, 0).is_some_and(|version| version >= 2) && fs_type & bit != 0;
    let restricted = fs_type & 0x000E == 0x0002;
    (!restricted && !defined(0x0200), !defined(0x0100))
}

/// The most bytes one face of a font collection reads: its table
/// directory and the tables it lists, or the whole file for a face that
/// cannot be measured.
pub fn collection_face_bytes(data: &[u8]) -> u64 {
    let whole = data.len() as u64;
    let count = be32(data, 8).map_or(0, |count| count as usize);
    (0..count.min(MAX_COLLECTION_FACES))
        .map(|index| {
            face_view(data, index)
                .and_then(|offset| face_table_bytes(data, offset))
                .unwrap_or(whole)
        })
        .max()
        .unwrap_or(whole)
}

fn face_table_bytes(data: &[u8], offset: usize) -> Option<u64> {
    let tables = usize::from(be16(data, offset.checked_add(4)?)?);
    let directory = 12 + 16 * tables;
    offset.checked_add(directory)?;
    let mut total = directory as u64;
    for record in (0..tables).map(|at| offset + 12 + 16 * at) {
        let start = be32(data, record + 8)? as usize;
        let length = be32(data, record + 12)? as usize;
        total = total.saturating_add(length.min(data.len().saturating_sub(start)) as u64);
    }
    Some(total)
}

fn face_view(data: &[u8], index: usize) -> Option<usize> {
    if data.get(..4)? == b"ttcf" {
        Some(be32(data, 12 + 4 * index)? as usize)
    } else {
        (index == 0).then_some(0)
    }
}

pub(crate) fn names<const N: usize>(table: &[u8], ids: [u16; N]) -> [Option<String>; N] {
    let mut best: [Option<(u8, String)>; N] = std::array::from_fn(|_| None);
    let (Some(count), Some(strings)) = (be16(table, 2), be16(table, 4)) else {
        return std::array::from_fn(|_| None);
    };
    for index in 0..usize::from(count) {
        let at = 6 + 12 * index;
        let (Some(platform), Some(language), Some(id), Some(length), Some(offset)) = (
            be16(table, at),
            be16(table, at + 4),
            be16(table, at + 6),
            be16(table, at + 8),
            be16(table, at + 10),
        ) else {
            continue;
        };
        let rank = match (platform, language) {
            (3, 0x409 | 0) => 3,
            (0, _) => 2,
            (1, 0) => 1,
            _ => continue,
        };
        let Some(slot) = ids.iter().position(|wanted| *wanted == id) else {
            continue;
        };
        if best[slot].as_ref().is_some_and(|(kept, _)| *kept >= rank) {
            continue;
        }
        let start = usize::from(strings) + usize::from(offset);
        let Some(raw) = table.get(start..start + usize::from(length)) else {
            continue;
        };
        let text = if platform == 1 {
            raw.iter().map(|b| char::from(*b)).collect()
        } else {
            let units: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            String::from_utf16_lossy(&units)
        };
        best[slot] = Some((rank, text));
    }
    best.map(|name| name.map(|(_, text)| text))
}

pub(crate) fn be16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

pub(crate) fn be32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

pub(crate) struct Ttf<'a> {
    data: &'a [u8],
    tables: Vec<([u8; 4], usize, usize)>,
}

impl<'a> Ttf<'a> {
    pub(crate) fn face(data: &'a [u8], index: u32) -> Parsed<Ttf<'a>> {
        let view = face_view(data, index as usize).ok_or(FontError::Malformed("ttcf"))?;
        Ttf::new_at(data, view)
    }

    fn new_at(data: &'a [u8], offset: usize) -> Parsed<Ttf<'a>> {
        let malformed = FontError::Malformed("table directory");
        let directory = offset.checked_add(12).ok_or(malformed)?;
        let count = usize::from(be16(data, offset + 4).ok_or(malformed)?);
        if data.len().saturating_sub(directory) / 16 < count {
            return Err(malformed);
        }
        let mut tables = Vec::with_capacity(count);
        for index in 0..count {
            let record = directory + 16 * index;
            let read = || -> Option<([u8; 4], usize, usize)> {
                let tag: [u8; 4] = data.get(record..record + 4)?.try_into().ok()?;
                let start = be32(data, record + 8)? as usize;
                let length = be32(data, record + 12)? as usize;
                data.get(start..start.checked_add(length)?)?;
                Some((tag, start, length))
            };
            tables.push(read().ok_or(malformed)?);
        }
        Ok(Ttf { data, tables })
    }

    pub(crate) fn table(&self, tag: &[u8; 4]) -> Option<&'a [u8]> {
        let (_, start, length) = self.tables.iter().find(|(t, _, _)| t == tag)?;
        self.data.get(*start..start + length)
    }

    #[cfg(feature = "pdf")]
    pub(crate) fn tables(&self) -> impl Iterator<Item = ([u8; 4], &'a [u8])> + '_ {
        self.tables
            .iter()
            .map(|&(tag, start, length)| (tag, &self.data[start..start + length]))
    }
}

fn cmap(table: &[u8], glyphs: u32, budget: &mut usize) -> Parsed<Vec<(u32, u16)>> {
    let malformed = FontError::Malformed("cmap");
    let field16 = |at| be16(table, at).ok_or(malformed);
    let field32 = |at| be32(table, at).ok_or(malformed);
    let count = usize::from(field16(2)?);
    let mut best: Option<(u8, usize, u16)> = None;
    for index in 0..count {
        let platform = field16(4 + 8 * index)?;
        let encoding = field16(6 + 8 * index)?;
        let offset = field32(8 + 8 * index)? as usize;
        let format = field16(offset)?;
        let rank = match (platform, encoding) {
            (3, 10) | (0, 4) => 3,
            (3, 1) | (0, 3) => 2,
            (3, 0) => 1,
            _ => 0,
        };
        if matches!(format, 4 | 12) && best.is_none_or(|(r, _, _)| rank > r) {
            best = Some((rank, offset, format));
        }
    }
    let (_, offset, format) = best.ok_or(match count {
        0 => malformed,
        _ => FontError::Unsupported("the font has no Unicode cmap (format 4 or 12)"),
    })?;
    let mut out = Vec::new();
    let mut charge = || -> Parsed<()> {
        *budget = budget.checked_sub(1).ok_or(FontError::TooLarge)?;
        Ok(())
    };
    if format == 4 {
        let length = usize::from(field16(offset + 2)?);
        let sub = table.get(offset..offset + length).ok_or(malformed)?;
        let field = |at| be16(sub, at).ok_or(malformed);
        let seg_x2 = usize::from(field(6)?);
        if seg_x2 == 0 || seg_x2 % 2 != 0 || 16 + 4 * seg_x2 > length {
            return Err(malformed);
        }
        let segments = seg_x2 / 2;
        let (ends, starts) = (14, 16 + seg_x2);
        let (deltas, ranges) = (starts + seg_x2, starts + 2 * seg_x2);
        if field(ends + seg_x2 - 2)? != 0xFFFF {
            return Err(malformed);
        }
        let mut previous_end: Option<u16> = None;
        for s in 0..segments {
            let end = field(ends + 2 * s)?;
            let start = field(starts + 2 * s)?;
            let delta = field(deltas + 2 * s)?;
            let range_offset = usize::from(field(ranges + 2 * s)?);
            if start > end {
                return Err(FontError::CmapReversedRange);
            }
            if previous_end.is_some_and(|p| end < p) {
                return Err(FontError::CmapUnsorted);
            }
            previous_end = Some(end);
            for c in start..=end {
                charge()?;
                if c == 0xFFFF {
                    continue;
                }
                let glyph = match range_offset {
                    0 => c.wrapping_add(delta),
                    _ => match field(ranges + 2 * s + range_offset + 2 * usize::from(c - start))? {
                        0 => 0,
                        g => g.wrapping_add(delta),
                    },
                };
                if glyph == 0 {
                    continue;
                }
                if u32::from(glyph) >= glyphs {
                    return Err(FontError::CmapOutOfRange);
                }
                push(&mut out, u32::from(c), glyph)?;
            }
        }
    } else {
        let length = field32(offset + 4)? as usize;
        let sub = offset
            .checked_add(length)
            .and_then(|end| table.get(offset..end))
            .ok_or(malformed)?;
        let field32 = |at| be32(sub, at).ok_or(malformed);
        let groups = field32(12)? as usize;
        let needed = groups.checked_mul(12).and_then(|n| n.checked_add(16));
        if needed.is_none_or(|n| n > length) {
            return Err(malformed);
        }
        let mut previous_end: Option<u32> = None;
        for g in 0..groups {
            let at = 16 + 12 * g;
            let start = field32(at)?;
            let end = field32(at + 4)?;
            let glyph = field32(at + 8)?;
            if start > end {
                return Err(FontError::CmapReversedRange);
            }
            if previous_end.is_some_and(|p| start <= p) {
                return Err(FontError::CmapUnsorted);
            }
            previous_end = Some(end);
            if end > 0x10_FFFF || u64::from(glyph) + u64::from(end - start) >= u64::from(glyphs) {
                return Err(FontError::CmapOutOfRange);
            }
            for c in start..=end {
                charge()?;
                push(&mut out, c, (glyph + (c - start)) as u16)?;
            }
        }
    }
    Ok(out)
}

fn push(out: &mut Vec<(u32, u16)>, c: u32, glyph: u16) -> Parsed<()> {
    if out.len() >= MAX_MAPPINGS {
        return Err(FontError::TooLarge);
    }
    out.try_reserve(1).map_err(|_| FontError::TooLarge)?;
    out.push((c, glyph));
    Ok(())
}

const MISSING: u16 = u16::MAX;
const UNKNOWN: u16 = u16::MAX - 1;

#[derive(Default)]
struct Table {
    faces: Vec<Arc<Face>>,
    cascade: Vec<Arc<Face>>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| read_table(include_bytes!("font_metrics.bin")).unwrap_or_default())
}

fn builtin() -> &'static [Arc<Face>] {
    &table().faces
}

const SAME_PAIRS: u16 = 0xFFFF;

fn kern_pairs_at(
    data: &[u8],
    codepoints: &[u32],
    at: &mut usize,
    count: usize,
) -> Option<Arc<[KernPair]>> {
    let mut pairs = Vec::with_capacity(count);
    for _ in 0..count {
        let left = *codepoints.get(usize::from(*data.get(*at)?))?;
        let right = *codepoints.get(usize::from(*data.get(*at + 1)?))?;
        let value = i16::from_le_bytes([*data.get(*at + 2)?, *data.get(*at + 3)?]);
        pairs.push(((left, right), value));
        *at += 4;
    }
    pairs.sort_unstable_by_key(|(key, _)| *key);
    Some(pairs.into())
}

struct BundledLigatures {
    ligatures: Option<Arc<Ligatures>>,
    keys: Vec<u32>,
}

fn bundled_ligatures(
    data: &[u8],
    kern_codepoints: &[u32],
    at: &mut usize,
) -> Option<BundledLigatures> {
    let mut byte = || {
        let value = *data.get(*at)?;
        *at += 1;
        Some(value)
    };
    let count = byte()?;
    let mut advances = Vec::with_capacity(usize::from(count));
    let mut flags = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        advances.push(u16::from_le_bytes([byte()?, byte()?]));
        flags.push(byte()?);
    }
    let keys: Vec<u32> = kern_codepoints
        .iter()
        .copied()
        .chain((0..u32::from(count)).map(|index| LIGATURE + index))
        .collect();
    let mut rules = Vec::new();
    for _ in 0..u16::from_le_bytes([byte()?, byte()?]) {
        let (lookup, features, length) = (byte()?, byte()?, byte()?);
        let mut rule_keys = Vec::with_capacity(usize::from(length));
        for _ in 0..length {
            rule_keys.push(*keys.get(usize::from(byte()?))?);
        }
        rules.push(gsub::KeyRule {
            lookup: u16::from(lookup),
            features,
            keys: rule_keys,
            ligature: u16::from(byte()?),
        });
    }
    let ligatures = Ligatures::new(rules, advances, Vec::new(), flags).map(Arc::new);
    Some(BundledLigatures { ligatures, keys })
}

fn read_table(packed: &[u8]) -> Option<Table> {
    let mut data = Vec::new();
    flate2::read::ZlibDecoder::new(packed)
        .read_to_end(&mut data)
        .ok()?;
    let le16 = |at: usize| Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]));
    if data.get(..4)? != b"DCFM" || le16(4)? != 6 {
        return None;
    }
    let set_count = usize::from(le16(6)?);
    let mut at = 8;
    let mut sets: Vec<Arc<[u32]>> = Vec::with_capacity(set_count);
    for _ in 0..set_count {
        let count = usize::from(le16(at)?);
        at += 2;
        let mut codepoints = Vec::with_capacity(count);
        for _ in 0..count {
            codepoints.push(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
            at += 4;
        }
        sets.push(codepoints.into());
    }
    let kern_count = usize::from(*data.get(at)?);
    at += 1;
    let mut kern_codepoints = Vec::with_capacity(kern_count);
    for _ in 0..kern_count {
        kern_codepoints.push(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
        at += 4;
    }
    let faces = usize::from(le16(at)?);
    at += 2;
    let mut out = Table::default();
    for _ in 0..faces {
        let length = usize::from(*data.get(at)?);
        let family = String::from_utf8(data.get(at + 1..at + 1 + length)?.to_vec()).ok()?;
        at += 1 + length;
        let flags = *data.get(at)?;
        let codepoints = sets.get(usize::from(*data.get(at + 1)?))?.clone();
        at += 2;
        let units_per_em = f64::from(le16(at)?);
        let ascender = f64::from(le16(at + 2)? as i16);
        let descender = f64::from(le16(at + 4)? as i16);
        let line_gap = f64::from(le16(at + 6)? as i16);
        let average_width = f64::from(le16(at + 8)?).max(1.0);
        at += 10;
        let hhea_gap = if family == "Helvetica" && ascender + descender == units_per_em {
            0.0
        } else {
            line_gap
        };
        let mut widths = Vec::with_capacity(codepoints.len());
        for _ in 0..codepoints.len() {
            widths.push(le16(at)?);
            at += 2;
        }
        let BundledLigatures { ligatures, keys } =
            bundled_ligatures(&data, &kern_codepoints, &mut at)?;
        let count = usize::from(le16(at)?);
        at += 2;
        let mode_15 = kern_pairs_at(&data, &keys, &mut at, count)?;
        let count = le16(at)?;
        at += 2;
        let table = if count == SAME_PAIRS {
            mode_15.clone()
        } else {
            kern_pairs_at(&data, &keys, &mut at, usize::from(count))?
        };
        let face = Arc::new(Face {
            east_asian: EastAsian::of_builtin(&family),
            family,
            bold: flags & 1 != 0,
            italic: flags & 2 != 0,
            symbol: flags & 4 != 0,
            serif: match flags & 48 {
                16 => Some(false),
                32 => Some(true),
                _ => None,
            },
            embeddable: false,
            outlines: true,
            bitmaps: None,
            colour: Arc::new([]),
            colr: None,
            units_per_em,
            ascender,
            descender,
            line_gap,
            hhea_ascent: ascender + hhea_gap,
            average_width,
            script_sizes: [SCRIPT_SIZE; 2],
            script_offsets: SCRIPT_OFFSETS,
            codepoints,
            widths: widths.into(),
            glyphs: Arc::new([]),
            kerning: [mode_15, table],
            ligatures,
            ccmp: None,
            morx: None,
            underline: None,
            strikeout: None,
            math: None,
            file: None,
            instance: None,
        });
        if flags & 8 != 0 {
            out.cascade.push(face);
        } else {
            out.faces.push(face);
        }
    }
    Some(out)
}

fn panose_serif(style: u8) -> Option<bool> {
    match style {
        2..=10 => Some(true),
        11..=15 => Some(false),
        _ => None,
    }
}

/// How Word for Mac substitutes a font it does not have: a font
/// the font table declares roman, or does not declare at all, is laid out
/// in Cambria; any other declared font in Calibri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontKind {
    /// Declared `w:family="roman"`, or not in the font table.
    Serif,
    /// Declared with another family, or none.
    Sans,
    /// Declared fixed pitch (Word still substitutes Calibri).
    Mono,
}

/// One face a [`FontSet`] provides, named as a document names it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontInfo {
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    /// Has variation axes; layout measures its default instance.
    pub variable: bool,
    /// Has CFF outlines (an OpenType `.otf`), not TrueType ones.
    pub cff: bool,
    /// The font's `fsType` allows embedding its outlines.
    pub embeddable: bool,
    /// The font's `fsType` allows embedding a subset.
    pub subsettable: bool,
    /// The name Word for Mac gives a variable font, when it is not
    /// `family` ("Fraunces 9pt"); the face answers to both.
    pub word_family: Option<String>,
}

/// Font files the caller supplies to lay out with. Immutable and cheap to
/// clone; build one with [`FontSet::builder`].
#[derive(Debug, Clone, Default)]
pub struct FontSet(Arc<FontSetInner>);

#[derive(Debug, Default)]
struct FontSetInner {
    faces: Vec<Arc<Face>>,
    infos: Vec<FontInfo>,
    index: HashMap<String, [Option<usize>; 4]>,
    aliases: HashMap<String, Alias>,
    fallbacks: [Option<String>; 3],
}

#[derive(Debug, Clone)]
struct Alias {
    to: String,
    tested: bool,
}

const METRIC_ALIASES: &[(&str, &str)] = &[
    ("arial", "liberation sans"),
    ("times new roman", "liberation serif"),
    ("times", "liberation serif"),
    ("courier new", "liberation mono"),
];

#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter calls it")
)]
const METRIC_ALIAS_DIFFERENCES: &[(&str, char)] = &[
    ("arial", '\u{2010}'),
    ("times new roman", '\u{2010}'),
    ("times", '\u{2010}'),
];

#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter calls it")
)]
pub(crate) fn metric_alias_differs(family: &str, ch: char) -> bool {
    let family = family.trim().to_lowercase();
    METRIC_ALIAS_DIFFERENCES.contains(&(family.as_str(), ch))
}

impl FontSet {
    pub fn builder() -> FontSetBuilder {
        FontSetBuilder {
            faces: Vec::new(),
            infos: Vec::new(),
            names: Vec::new(),
            aliases: HashMap::new(),
            fallbacks: Default::default(),
            budget: FILE_BUDGET,
        }
    }

    /// Every face, in the order added.
    pub fn faces(&self) -> &[FontInfo] {
        &self.0.infos
    }

    /// Whether a face answers to `name` (family, full, PostScript or Word's
    /// name), ignoring case.
    pub fn provides(&self, name: &str) -> bool {
        self.0.index.contains_key(&name.trim().to_lowercase())
    }

    pub(crate) fn from_faces(faces: Vec<Face>) -> FontSet {
        let infos = faces
            .iter()
            .map(|face| FontInfo {
                family: face.family.clone(),
                bold: face.bold,
                italic: face.italic,
                variable: false,
                cff: false,
                embeddable: false,
                subsettable: false,
                word_family: None,
            })
            .collect();
        let faces: Vec<Arc<Face>> = faces.into_iter().map(Arc::new).collect();
        FontSet(Arc::new(FontSetInner {
            index: index(&faces),
            faces,
            infos,
            ..FontSetInner::default()
        }))
    }
}

/// Collects font files for a [`FontSet`].
#[derive(Debug)]
pub struct FontSetBuilder {
    faces: Vec<Arc<Face>>,
    infos: Vec<FontInfo>,
    names: Vec<[Option<String>; 3]>,
    aliases: HashMap<String, Alias>,
    fallbacks: [Option<String>; 3],
    budget: usize,
}

impl FontSetBuilder {
    /// Adds every face of a TTF, OTF, TTC or OTC file (the first 64 of a
    /// collection). Refuses the whole file, adding nothing, when a face
    /// cannot be read (`invalid_argument`: `font_format_unsupported`,
    /// `font_malformed`, `font_cmap_invalid` or `font_too_large`). The
    /// files added share one parse budget, which a refused file spends too.
    pub fn add(&mut self, bytes: impl Into<Arc<[u8]>>) -> Result<Vec<FontInfo>> {
        let faces = read_faces(&bytes.into(), &mut self.budget)
            .into_iter()
            .map(|read| read.and_then(supported))
            .collect::<Parsed<Vec<Named>>>()
            .and_then(|faces| {
                if faces.is_empty() {
                    Err(FontError::Malformed("ttcf"))
                } else {
                    Ok(faces)
                }
            })
            .map_err(FontError::into_error)?;
        let infos: Vec<FontInfo> = faces.iter().map(|named| named.info.clone()).collect();
        for named in faces {
            self.faces.push(Arc::new(named.face));
            self.infos.push(named.info);
            self.names.push(named.names);
        }
        Ok(infos)
    }

    /// Lays out `family` with `to`'s faces (from this set, else the bundled
    /// table) when neither the document nor this set has faces of
    /// `family`. Aliases are single-hop: `to` is not itself aliased. An
    /// alias to a family found nowhere is ignored. A PDF drawn through one
    /// reports it (`pdf_font_substituted`), unless it is one of the pairs
    /// [`metric_aliases`](Self::metric_aliases) adds: those are tested, so
    /// only a character where the pair differs from Word's font is reported.
    pub fn alias(&mut self, family: &str, to: &str) -> &mut Self {
        let (family, to) = (family.trim().to_lowercase(), to.trim().to_lowercase());
        let tested = METRIC_ALIASES.contains(&(family.as_str(), to.as_str()));
        self.aliases.insert(family, Alias { to, tested });
        self
    }

    /// Adds the aliases whose advances equal those of Word's font, so a
    /// PDF drawn through them breaks lines as Word does: Arial to
    /// Liberation Sans, Times New Roman and Times to Liberation Serif,
    /// Courier New to Liberation Mono. Off by default; aliases already set
    /// are kept. One exception: Word's Arial and Times New Roman draw
    /// U+2010 HYPHEN wider than the Liberation fonts do, so a PDF reports
    /// each one drawn through them (`pdf_font_substituted`).
    pub fn metric_aliases(&mut self) -> &mut Self {
        for (family, to) in METRIC_ALIASES {
            self.aliases.entry(family.to_string()).or_insert(Alias {
                to: to.to_string(),
                tested: true,
            });
        }
        self
    }

    /// For a PDF ([`LayoutTarget::Pdf`]), lays out and draws in `family`'s
    /// faces from this set a family of `kind` that neither the document
    /// nor this set provides (nor an alias), and draws in it a character
    /// the run's face lacks, a fallback symbol only when Word's cascade has
    /// none; the PDF reports it (`pdf_font_substituted`).
    /// Word's layout ignores it, so a .docx's contents page numbers keep
    /// the metrics of the fonts Word has. Symbol fonts never fall back:
    /// their characters stand for others.
    pub fn fallback(&mut self, kind: FontKind, family: &str) -> &mut Self {
        self.fallbacks[kind as usize] = Some(family.trim().to_lowercase());
        self
    }

    pub fn build(&self) -> FontSet {
        let mut index = index(&self.faces);
        let families: HashSet<String> = index.keys().cloned().collect();
        for (at, names) in self.names.iter().enumerate() {
            for key in names.iter().flatten().map(|name| name.to_lowercase()) {
                if !families.contains(&key) {
                    index.entry(key).or_default()[slot(&self.faces[at])].get_or_insert(at);
                }
            }
        }
        FontSet(Arc::new(FontSetInner {
            faces: self.faces.clone(),
            infos: self.infos.clone(),
            index,
            aliases: self.aliases.clone(),
            fallbacks: self.fallbacks.clone(),
        }))
    }
}

fn supported(named: Named) -> Parsed<Named> {
    match named.unsupported {
        Some(message) => Err(FontError::Unsupported(message)),
        None => Ok(named),
    }
}

/// What a layout measures for. Experimental.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LayoutTarget {
    /// Word's pages (the contents page numbers of a .docx): a family Word
    /// has keeps the bundled table's metrics, and declared fallbacks are
    /// ignored.
    #[default]
    Word,
    /// A PDF, which draws with the faces that measure it: declared
    /// fallbacks apply, and a face whose licence forbids embedding counts
    /// as missing unless it is referenced by name (`allow_unembedded`).
    Pdf { allow_unembedded: bool },
}

/// Faces by family for one layout: the document's embedded fonts first,
/// then the caller's [`FontSet`] (the family's own faces, an alias, and
/// for a PDF the declared fallback for its kind), then the bundled table.
#[derive(Default)]
pub struct FontBook {
    own: Vec<Arc<Face>>,
    own_index: HashMap<String, [Option<usize>; 4]>,
    fonts: FontSet,
    target: LayoutTarget,
    cache: HashMap<(String, FontKind), Option<(Found, Slots)>>,
    /// Families that had to be substituted, as the document names them.
    pub missing: Vec<String>,
    missing_seen: HashSet<String>,
    pub(crate) upright_from_italic: Vec<String>,
    instances: HashMap<(usize, Style), Arc<Face>>,
}

fn slot(face: &Face) -> usize {
    usize::from(face.bold) | (usize::from(face.italic) << 1)
}

fn index(faces: &[Arc<Face>]) -> HashMap<String, [Option<usize>; 4]> {
    let mut out: HashMap<String, [Option<usize>; 4]> = HashMap::new();
    for (at, face) in faces.iter().enumerate() {
        out.entry(face.family.to_lowercase()).or_default()[slot(face)].get_or_insert(at);
    }
    out
}

fn word_measured_copy(
    family: &str,
    (bold, italic): (bool, bool),
    [units_per_em, ascender, descender]: [f64; 3],
) -> Option<&'static Face> {
    builtin_index()
        .get(&family.to_lowercase())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|&at| builtin().get(at))
        .find(|face| {
            (face.bold, face.italic) == (bold, italic)
                && [face.units_per_em, face.ascender, face.descender]
                    == [units_per_em, ascender, descender]
        })
        .map(|face| &**face)
}

fn builtin_index() -> &'static HashMap<String, [Option<usize>; 4]> {
    static INDEX: OnceLock<HashMap<String, [Option<usize>; 4]>> = OnceLock::new();
    INDEX.get_or_init(|| index(builtin()))
}

#[cfg_attr(not(feature = "pdf"), allow(dead_code, reason = "PDF reports redact"))]
pub(crate) fn bundled(family: &str) -> bool {
    builtin_index().contains_key(canonical(&family.trim().to_lowercase()))
}

pub(crate) fn symbol_font(family: &str) -> bool {
    let family = family.trim();
    [
        "symbol",
        "wingdings",
        "wingdings 2",
        "wingdings 3",
        "webdings",
        "ms gothic",
    ]
    .iter()
    .any(|name| family.eq_ignore_ascii_case(name))
}

pub(crate) fn symbol_encoded(family: &str) -> bool {
    symbol_font(family) && !unicode_symbol_font(family)
}

pub(crate) fn unicode_symbol_font(family: &str) -> bool {
    family.trim().eq_ignore_ascii_case("ms gothic")
}

const FALLBACK_SYMBOLS: &str = "\u{2713}\u{2714}\u{2715}\u{2716}\u{2717}\u{2718}\u{2190}\u{2191}\u{2192}\u{2193}\u{2194}\u{21D2}\u{25A0}\u{25A1}\u{25AA}\u{25AB}\u{25B2}\u{25B3}\u{25B6}\u{25BA}\u{25BC}\u{25BD}\u{25C0}\u{25C6}\u{25C7}\u{25CB}\u{25CF}\u{25E6}\u{2605}\u{2606}\u{2610}\u{2611}\u{2612}";

pub(crate) fn fallback_symbol(ch: char) -> bool {
    matches!(ch, '\u{2190}'..='\u{2718}') && FALLBACK_SYMBOLS.contains(ch)
}

pub(crate) const SYNTHETIC_BOLD_ADVANCE: f64 = 0.02;

#[cfg(feature = "pdf")]
pub(crate) fn gothic_advance(ch: char) -> f64 {
    let (_, at) = builtin_slots("ms gothic")
        .and_then(|slots| slots[0])
        .expect("bundled MS Gothic");
    builtin()[at].advance(ch)
}

const EMOJI: &str = "apple color emoji";

fn cascade(serif: bool) -> [&'static str; 4] {
    let text = if serif { "times new roman" } else { "arial" };
    [EMOJI, text, "cambria math", "segoe ui symbol"]
}

pub(crate) fn blank_in_symbol_font(ch: char) -> bool {
    ch.is_whitespace() && ch != '\u{1680}'
}

#[derive(Clone, Copy)]
enum Source {
    Own,
    Fonts,
    Builtin,
}

type Slots = [Option<(Source, usize)>; 4];

fn tagged(source: Source, faces: Option<&[Option<usize>; 4]>) -> Option<Slots> {
    faces.map(|faces| faces.map(|face| face.map(|at| (source, at))))
}

#[derive(Clone, Copy)]
enum Found {
    Direct,
    Alias { tested: bool },
    Fallback,
    Builtin,
    Substitute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter reads it")
)]
pub(crate) enum FaceSource {
    Document,
    Supplied,
    Alias { tested: bool },
    Fallback,
    Glyph,
    Symbols,
    Measured,
    Substitute,
}

#[derive(Clone)]
pub(crate) struct Resolved {
    pub face: Arc<Face>,
    pub source: FaceSource,
    pub style_missing: bool,
    pub restricted: bool,
}

fn canonical(key: &str) -> &str {
    match key {
        "times" => "times new roman",
        _ => key,
    }
}

pub(crate) fn style_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    }
}

pub(crate) fn substitute_family(kind: FontKind) -> &'static str {
    match kind {
        FontKind::Serif => "Cambria",
        FontKind::Sans | FontKind::Mono => "Calibri",
    }
}

pub(crate) fn word_reads_as(name: &str, kind: FontKind) -> Option<&'static str> {
    let named = |family: &'static str| {
        let rest = name.get(family.len()..)?;
        let prefix = name.get(..family.len())?;
        (prefix.eq_ignore_ascii_case(family) && rest.starts_with([';', ',', '-'])).then_some(family)
    };
    ["Arial", "Courier New", "Times New Roman"]
        .into_iter()
        .find_map(named)
        .or_else(|| name.starts_with('*').then(|| substitute_family(kind)))
}

pub(crate) fn word_picks_by_class(name: &str) -> bool {
    name.contains(';') && word_reads_as(name, FontKind::Serif).is_none()
}

pub(crate) fn candidates(name: &str, alt: Option<&str>, kind: FontKind) -> Vec<String> {
    let last = word_reads_as(name, kind)
        .or_else(|| word_picks_by_class(name).then(|| substitute_family(kind)));
    let mut out: Vec<String> = Vec::new();
    for family in [Some(name), alt, last].into_iter().flatten().map(str::trim) {
        if family.is_empty() || out.iter().any(|known| known.eq_ignore_ascii_case(family)) {
            continue;
        }
        out.push(family.to_string());
        if builtin_slots(&family.to_lowercase()).is_some() {
            break;
        }
    }
    out
}

fn builtin_slots(key: &str) -> Option<Slots> {
    tagged(Source::Builtin, builtin_index().get(canonical(key)))
}

fn merged(own: Option<Slots>, supplied: Option<Slots>) -> Option<Slots> {
    match (own, supplied) {
        (Some(own), Some(supplied)) => Some(std::array::from_fn(|at| own[at].or(supplied[at]))),
        (own, supplied) => own.or(supplied),
    }
}

fn pick(set: &Slots, wanted: usize) -> (Source, usize) {
    let supplied_italic_of_weight =
        set[2 | (wanted & 1)].filter(|(from, _)| !matches!(from, Source::Own));
    [wanted, wanted & 1, wanted & 2, 0, 1]
        .iter()
        .find_map(|&slot| set[slot])
        .or(supplied_italic_of_weight)
        .or(set[2])
        .or(set[3])
        .expect("a face set has a face")
}

fn wanted(style: Style) -> usize {
    usize::from(style.weight >= 600) | (usize::from(style.italic) << 1)
}

impl FontBook {
    /// A font book with `own` faces taking precedence over the table.
    pub fn new(own: Vec<Face>) -> FontBook {
        FontBook::with_fonts(own, &FontSet::default())
    }

    pub(crate) fn with_fonts(own: Vec<Face>, fonts: &FontSet) -> FontBook {
        let own: Vec<Arc<Face>> = own.into_iter().map(Arc::new).collect();
        FontBook {
            own_index: index(&own),
            own,
            fonts: fonts.clone(),
            ..FontBook::default()
        }
    }

    pub(crate) fn draws_pdf(&self) -> bool {
        self.target != LayoutTarget::Word
    }

    pub(crate) fn with_target(self, target: LayoutTarget) -> FontBook {
        FontBook { target, ..self }
    }

    fn direct(&self, key: &str) -> Option<Slots> {
        merged(self.drawable(self.own_slots(key)), self.supplied(key))
    }

    fn own_slots(&self, key: &str) -> Option<Slots> {
        tagged(Source::Own, self.own_index.get(canonical(key)))
    }

    fn supplied_slots(&self, key: &str) -> Option<Slots> {
        tagged(Source::Fonts, self.fonts.0.index.get(canonical(key)))
    }

    fn supplied(&self, key: &str) -> Option<Slots> {
        self.drawable(self.supplied_slots(key))
    }

    fn drawable(&self, slots: Option<Slots>) -> Option<Slots> {
        let mut slots = slots?;
        if self.target
            == (LayoutTarget::Pdf {
                allow_unembedded: false,
            })
        {
            for slot in &mut slots {
                if slot.is_some_and(|(from, at)| self.forbids_embedding(from, at)) {
                    *slot = None;
                }
            }
        }
        slots.iter().any(Option::is_some).then_some(slots)
    }

    fn forbids_embedding(&self, from: Source, at: usize) -> bool {
        let face = self.face_at(from, at);
        face.file().is_some() && !face.embeddable()
    }

    fn restricted(&self, key: &str, wanted: usize) -> bool {
        let own = merged(self.own_slots(key), self.supplied_slots(key));
        self.target
            == (LayoutTarget::Pdf {
                allow_unembedded: false,
            })
            && own.is_some_and(|slots| {
                let (from, at) = pick(&slots, wanted);
                self.forbids_embedding(from, at)
            })
    }

    fn alias(&self, key: &str) -> Option<(Found, Slots)> {
        let alias = self.fonts.0.aliases.get(key)?;
        let measured = || builtin_slots(&alias.to).filter(|_| !alias.tested);
        let slots = self.supplied(&alias.to).or_else(measured)?;
        Some((
            Found::Alias {
                tested: alias.tested,
            },
            slots,
        ))
    }

    fn fallbacks(&self, key: &str, kind: FontKind) -> Vec<Slots> {
        if self.target == LayoutTarget::Word || symbol_font(key) {
            return Vec::new();
        }
        let declared = &self.fonts.0.fallbacks;
        std::iter::once(kind as usize)
            .chain(0..declared.len())
            .filter_map(|at| declared[at].as_deref())
            .filter_map(|family| self.supplied(family))
            .collect()
    }

    fn found(&mut self, family: &str, kind: FontKind) -> Option<(Found, Slots)> {
        let key = family.trim().to_lowercase();
        if let Some(found) = self.cache.get(&(key.clone(), kind)) {
            return *found;
        }
        let by_class = word_picks_by_class(&key);
        let own = self
            .direct(&key)
            .map(|slots| (Found::Direct, slots))
            .or_else(|| self.alias(&key));
        if own.is_none() && by_class {
            self.note_missing(family);
        }
        let declared = self.fonts.0.fallbacks[kind as usize].as_deref();
        let for_pdf = self.target != LayoutTarget::Word;
        let found = own
            .or_else(|| {
                let substitute = substitute_family(kind).to_lowercase();
                (by_class && for_pdf).then_some(())?;
                Some((Found::Fallback, self.direct(&substitute)?))
            })
            .or_else(|| {
                let fallback = declared.filter(|_| for_pdf && !symbol_font(&key))?;
                Some((Found::Fallback, self.supplied(fallback)?))
            })
            .or_else(|| builtin_slots(&key).map(|slots| (Found::Builtin, slots)));
        self.cache.insert((key, kind), found);
        found
    }

    /// Whether metrics exist for `family` (a declared fallback aside).
    pub fn knows(&self, family: &str) -> bool {
        let key = family.trim().to_lowercase();
        self.direct(&key).is_some() || self.alias(&key).is_some() || builtin_slots(&key).is_some()
    }

    pub(crate) fn supplies(&mut self, family: &str) -> bool {
        let key = family.trim().to_lowercase();
        let slots = self
            .direct(&key)
            .or_else(|| self.alias(&key).map(|(_, slots)| slots));
        slots.is_some_and(|slots| {
            slots
                .iter()
                .flatten()
                .any(|(source, _)| !matches!(source, Source::Builtin))
        })
    }

    /// The face for `family` in a style: the exact style, else the nearest
    /// one the family has (Word synthesizes the rest); a family with no
    /// metrics takes `kind`'s substitute and is recorded in `missing`.
    pub fn face(&mut self, family: &str, bold: bool, italic: bool, kind: FontKind) -> Arc<Face> {
        self.resolve(family, Style::of(bold, italic), kind).face
    }

    pub(crate) fn resolve(&mut self, family: &str, style: Style, kind: FontKind) -> Resolved {
        let wanted = wanted(style);
        let (found, set) = match self.found(family, kind) {
            Some(found) => found,
            None => (Found::Substitute, self.substitute(family, kind)),
        };
        let (from, at) = pick(&set, wanted);
        let face = self.styled(self.face_at(from, at), style);
        let source = match found {
            Found::Direct if matches!(from, Source::Own) => FaceSource::Document,
            Found::Direct => FaceSource::Supplied,
            Found::Alias { tested } => FaceSource::Alias { tested },
            Found::Fallback => FaceSource::Fallback,
            Found::Builtin => FaceSource::Measured,
            Found::Substitute => FaceSource::Substitute,
        };
        let synthesized = slot(&face) != wanted;
        let key = family.trim().to_lowercase();
        let restricted = self.restricted(&key, wanted);
        let style_missing = synthesized
            && matches!(found, Found::Direct | Found::Alias { .. })
            && (restricted || builtin_slots(&key).is_some_and(|slots| slots[wanted].is_some()));
        Resolved {
            face,
            source,
            style_missing,
            restricted,
        }
    }

    fn substitute(&mut self, family: &str, kind: FontKind) -> Slots {
        self.note_missing(family);
        let substitute = substitute_family(kind).to_lowercase();
        self.direct(&substitute)
            .or_else(|| builtin_slots(&substitute))
            .expect("bundled substitute fonts")
    }

    pub(crate) fn note_upright_from_italic(&mut self, family: &str, bold: bool, face: &Face) {
        let wanted = style_name(bold, false);
        let drawn = style_name(face.bold, face.italic);
        let item = format!("{family} {wanted} (drawn in {} {drawn})", face.family);
        if !self.upright_from_italic.contains(&item) {
            self.upright_from_italic.push(item);
        }
    }

    fn note_missing(&mut self, family: &str) {
        if !family.is_empty() && self.missing_seen.insert(family.to_ascii_lowercase()) {
            self.missing.push(family.to_string());
        }
    }

    fn face_at(&self, source: Source, at: usize) -> Arc<Face> {
        match source {
            Source::Own => self.own[at].clone(),
            Source::Fonts => self.fonts.0.faces[at].clone(),
            Source::Builtin => builtin()[at].clone(),
        }
    }

    pub(crate) fn family_drawing(
        &mut self,
        family: &str,
        style: Style,
        ch: char,
    ) -> Option<Arc<Face>> {
        let key = family.trim().to_lowercase();
        let sets: Vec<Slots> = [
            self.supplied(&key),
            self.alias(&key).map(|(_, slots)| slots),
        ]
        .into_iter()
        .flatten()
        .collect();
        self.first_drawing(&sets, style, ch)
    }

    pub(crate) fn fallback_drawing(
        &mut self,
        family: &str,
        style: Style,
        kind: FontKind,
        ch: char,
    ) -> Option<Arc<Face>> {
        let sets = self.fallbacks(&family.trim().to_lowercase(), kind);
        self.first_drawing(&sets, style, ch)
    }

    pub(crate) fn symbol_fallback(
        &mut self,
        run: &Face,
        style: Style,
        kind: FontKind,
        ch: char,
    ) -> Option<(Arc<Face>, FaceSource)> {
        if !fallback_symbol(ch) {
            let face = emoji(ch).then(|| self.emoji_drawing(style, ch));
            return face.flatten().map(|face| (face, FaceSource::Symbols));
        }
        for family in cascade(run.serif.unwrap_or(kind == FontKind::Serif)) {
            let supplied = self.cascade_slot(family);
            if let Some(face) = self.first_drawing(&supplied, style, ch) {
                return Some((face, FaceSource::Symbols));
            }
            let bundled = match builtin_slots(family) {
                Some(slots) => {
                    let (from, at) = pick(&slots, wanted(style));
                    Some(self.face_at(from, at))
                }
                None => table()
                    .cascade
                    .iter()
                    .find(|face| face.family.eq_ignore_ascii_case(family))
                    .cloned(),
            };
            if let Some(face) = bundled.filter(|face| face.has(ch)) {
                return Some((face, FaceSource::Symbols));
            }
        }
        None
    }

    pub(crate) fn emoji_drawing(&mut self, style: Style, ch: char) -> Option<Arc<Face>> {
        let sets = self.cascade_slot(EMOJI);
        self.first_drawing(&sets, style, ch)
    }

    fn cascade_slot(&self, family: &str) -> Vec<Slots> {
        let aliased = || {
            let alias = self.fonts.0.aliases.get(family)?;
            self.supplied(&alias.to)
        };
        let alias = (family == EMOJI).then(aliased).flatten();
        self.direct(family).into_iter().chain(alias).collect()
    }

    pub(crate) fn declared_drawing(
        &mut self,
        style: Style,
        kind: FontKind,
        ch: char,
    ) -> Option<Arc<Face>> {
        let sets = self.fallbacks("", kind);
        self.first_drawing(&sets, style, ch)
    }

    fn first_drawing(&mut self, sets: &[Slots], style: Style, ch: char) -> Option<Arc<Face>> {
        for set in sets {
            let (from, at) = pick(set, wanted(style));
            let face = self.styled(self.face_at(from, at), style);
            if face.draws(ch) {
                return Some(face);
            }
        }
        None
    }

    fn styled(&mut self, face: Arc<Face>, style: Style) -> Arc<Face> {
        let key = (Arc::as_ptr(&face) as usize, style);
        if let Some(instance) = self.instances.get(&key) {
            return instance.clone();
        }
        let instance = face.instanced(style).map_or(face, Arc::new);
        self.instances.insert(key, instance.clone());
        instance
    }
}

/// Deobfuscate an embedded font (`.odttf`, ECMA-376 Part 1 §17.8.1): the
/// first 32 bytes are XORed with the font key GUID's bytes, reversed.
pub fn deobfuscate(data: &[u8], key: &str) -> Option<Vec<u8>> {
    let key = font_key(key)?;
    let mut out = data.to_vec();
    xor_font_key(&mut out, &key);
    Some(out)
}

pub(crate) fn font_key(key: &str) -> Option<[u8; 16]> {
    let hex: String = key.chars().filter(char::is_ascii_hexdigit).collect();
    if hex.len() != 32 {
        return None;
    }
    let mut guid = [0u8; 16];
    for (index, byte) in guid.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * index..2 * index + 2], 16).ok()?;
    }
    guid.reverse();
    Some(guid)
}

pub(crate) fn xor_font_key(data: &mut [u8], key: &[u8; 16]) {
    for (index, byte) in data.iter_mut().take(32).enumerate() {
        *byte ^= key[index % 16];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoration_line_out_of_bounds_is_left_to_the_default() {
        let read = |top: i16, thickness: i16| {
            Stroke::read(Some(top as u16), Some(thickness as u16), 1000.0, -0.5..=0.0)
        };
        assert_eq!(
            read(-100, 50),
            Some(Stroke {
                offset: -0.125,
                thickness: 0.05
            })
        );
        assert_eq!(read(-100, 0), None);
        assert_eq!(read(-100, 900), None);
        assert_eq!(read(-2000, 50), None);
        assert_eq!(read(300, 50), None);
    }

    #[test]
    fn a_colrv1_base_glyph_list_offset_near_u32_max_reads_no_glyphs_instead_of_overflowing() {
        let mut colr = vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        colr.extend(0xFFFF_FFFC_u32.to_be_bytes());
        colr.extend([0; 16]);
        let mut budget = FILE_BUDGET;
        assert!(colour_glyphs(&colr, &mut budget).unwrap().is_empty());
    }

    #[test]
    fn the_bundled_table_reads() {
        let faces = builtin();
        assert!(faces.len() > 100);
        let mut book = FontBook::default();
        let arial = book.face("Arial", false, false, FontKind::Sans);
        assert!((arial.advance('a') - 1139.0 / 2048.0).abs() < 1e-9);
        assert!((arial.line_height() - 2355.0 / 2048.0).abs() < 1e-9);
        assert!(book.knows("calibri") && book.knows("Aptos"));
        assert!(book.missing.is_empty());
        book.face("No Such Font", true, false, FontKind::Serif);
        assert_eq!(book.missing, ["No Such Font"]);
        for source in [Kerning::Mode15, Kerning::KernTable] {
            assert!((arial.kern_in('A', 'V', source) + 152.0 / 2048.0).abs() < 1e-9);
            assert_eq!(arial.kern_in('a', 'b', source), 0.0);
        }
        let aptos = book.face("Aptos", false, false, FontKind::Sans);
        assert!((aptos.kern_in('l', 'l', Kerning::Mode15) + 18.0 / 2048.0).abs() < 1e-9);
        assert!((aptos.kern_in('s', 'a', Kerning::Mode15) + 20.0 / 2048.0).abs() < 1e-9);
        assert_eq!(aptos.kern_in('l', 'l', Kerning::KernTable), 0.0);
        assert_eq!(aptos.kern_in('s', 'a', Kerning::KernTable), 0.0);
        assert_eq!(
            aptos.kern('l', 'l'),
            aptos.kern_in('l', 'l', Kerning::Mode15)
        );
    }

    #[test]
    fn every_bundled_text_face_records_each_fallback_symbol_and_ms_gothic_has_them_all() {
        for face in builtin().iter().chain(&table().cascade) {
            if face.symbol {
                continue;
            }
            for ch in FALLBACK_SYMBOLS.chars() {
                assert!(face.recorded(ch).is_some(), "{} {ch}", face.family);
            }
        }
        let mut book = FontBook::default();
        let gothic = book.face("MS Gothic", false, false, FontKind::Sans);
        assert!(FALLBACK_SYMBOLS.chars().all(|ch| gothic.has(ch)));
    }

    #[test]
    fn a_fallback_symbol_takes_the_face_word_s_cascade_gives_it() {
        let mut book = FontBook::default();
        let regular = Style::of(false, false);
        let mut pick = |family: &str, ch: char| {
            let run = book.face(family, false, false, FontKind::Serif);
            if !run.lacks(ch) {
                return (family.to_string(), run.advance(ch));
            }
            let (face, source) = book
                .symbol_fallback(&run, regular, FontKind::Serif, ch)
                .unwrap();
            assert_eq!(source, FaceSource::Symbols);
            (face.family.clone(), face.advance(ch))
        };
        for (family, ch, face, advance) in [
            ("Georgia", '\u{2713}', "Segoe UI Symbol", 0.749),
            ("Georgia", '\u{2714}', "Apple Color Emoji", 1.0),
            ("Georgia", '\u{2191}', "Times New Roman", 0.5),
            ("Georgia", '\u{21D2}', "Cambria Math", 0.866),
            ("Georgia", '\u{25CF}', "Georgia", 0.604),
            ("Cambria", '\u{25AA}', "Apple Color Emoji", 1.0),
            ("Cambria", '\u{25A0}', "Times New Roman", 0.604),
            ("Calibri", '\u{25B2}', "Arial", 0.990),
            ("Verdana", '\u{2194}', "Apple Color Emoji", 1.0),
            ("Aptos", '\u{2610}', "Aptos", 0.75),
            ("Aptos", '\u{2612}', "Segoe UI Symbol", 0.861),
        ] {
            let (picked, measured) = pick(family, ch);
            assert_eq!(picked, face, "{family} {ch}");
            assert!(
                (measured - advance).abs() < 0.001,
                "{family} {ch}: {measured}"
            );
        }
    }

    #[test]
    fn a_face_whose_symbols_were_not_measured_measures_its_own() {
        let mut book = FontBook::default();
        let face = book.face("Liberation Sans", false, false, FontKind::Sans);
        assert_eq!(face.recorded('\u{2714}'), Some(UNKNOWN));
        assert!(!face.lacks('\u{2714}') && !face.has('\u{2714}'));
        assert_eq!(
            face.advance('\u{2714}'),
            face.average_width / face.units_per_em
        );
        assert!(face.lacks('\u{2713}'));
    }

    #[test]
    fn deobfuscation_xors_the_first_32_bytes() {
        let key = "{01234567-89AB-CDEF-0123-456789ABCDEF}";
        let data = vec![0u8; 40];
        let out = deobfuscate(&data, key).unwrap();
        assert_eq!(out[0], 0xEF);
        assert_eq!(out[15], 0x01);
        assert_eq!(out[16], 0xEF);
        assert_eq!(&out[32..], &[0u8; 8]);
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    #[test]
    fn common_document_fonts_are_measured() {
        let mut book = FontBook::default();
        for family in [
            "Arial",
            "Calibri",
            "Calibri Light",
            "Cambria",
            "Aptos",
            "Aptos Display",
            "Consolas",
            "Symbol",
            "Liberation Sans",
            "Lucida Bright",
            "Segoe UI",
            "Tahoma",
            "Trebuchet MS",
            "Times New Roman",
            "Courier New",
            "Webdings",
            "Wingdings",
            "MS Gothic",
        ] {
            assert!(book.knows(family), "{family}");
        }
        let gothic = book.face("MS Gothic", false, false, FontKind::Sans);
        for ch in ['\u{2610}', '\u{2611}', '\u{2612}'] {
            assert!((gothic.advance(ch) - 1.0).abs() < 1e-9, "{ch}");
        }
        assert!((gothic.advance('A') - 0.5).abs() < 1e-9);
        assert!((gothic.line_height() - 1.0).abs() < 1e-9);
        let symbol = book.face("Symbol", false, false, FontKind::Serif);
        assert!(symbol.advance('\u{F0B7}') > 0.2);
        assert!((symbol.advance('\u{B7}') - symbol.advance('\u{F0B7}')).abs() < 1e-9);
        let courier = book.face("Courier New", false, false, FontKind::Mono);
        assert!((courier.advance('\u{25E6}') - courier.advance('o')).abs() < 1e-9);
    }

    #[test]
    fn an_east_asian_line_is_words() {
        for (family, [upm, ascender, descender, line_gap], word) in [
            ("MS Mincho", [256, 220, 36, 0], 14.23),
            ("SimSun", [256, 220, 36, 36], 14.23),
            ("PMingLiU", [1024, 820, 204, 204], 14.23),
            ("Batang", [1024, 879, 145, 152], 14.23),
            ("Yu Gothic", [2048, 1802, 455, 1024], 15.91),
            ("DengXian", [2048, 1659, 475, 0], 14.95),
            ("Meiryo", [2048, 2171, 901, 0], 21.43),
            ("Microsoft YaHei", [2048, 2167, 536, 0], 19.03),
            ("Arial Unicode MS", [2048, 2189, 555, 0], 19.27),
            ("Brush Script MT", [2048, 1820, 692, 0], 17.35),
        ] {
            let [upm, ascender, descender, line_gap] =
                [upm, ascender, descender, line_gap].map(f64::from);
            let face = Face {
                east_asian: EastAsian::Tall,
                units_per_em: upm,
                ascender,
                descender,
                line_gap,
                ..(*builtin()[0]).clone()
            };
            let (height, ascent) = face.line_box();
            assert!((11.0 * height - word).abs() <= 0.25, "{family}");
            let above = 11.0 * (ascender + 0.15 * (ascender + descender)) / upm;
            assert!((11.0 * ascent - above).abs() < 1e-9, "{family}");

            let latin = Face {
                east_asian: EastAsian::No,
                ..face
            };
            assert_eq!(latin.line_box(), (latin.line_height(), latin.ascent()));
        }
    }

    #[test]
    fn east_asian_glyphs_without_an_os2_table_take_the_taller_line() {
        let os2 = |page: u8| {
            let mut table = vec![0; 86];
            table[1] = 1;
            table[79] = page;
            table
        };
        let (claims, silent) = (os2(0x02), os2(0x01));
        let latin = [(0x41, 1)];
        for (table, code, east_asian) in [
            (None, 0x4E00, EastAsian::Tall),
            (None, 0x3042, EastAsian::Tall),
            (None, 0xAC00, EastAsian::Tall),
            (None, 0x0410, EastAsian::No),
            (Some(&silent), 0xAC00, EastAsian::Unmeasured),
            (Some(&claims), 0x0410, EastAsian::Tall),
        ] {
            let mapping = [latin[0], (code, 2)];
            assert_eq!(
                EastAsian::read(table.map(Vec::as_slice), &mapping, "Gothic", false),
                east_asian,
                "{code:#x}"
            );
        }
        assert_eq!(
            EastAsian::read(Some(&silent), &latin, "Latin", true),
            EastAsian::No
        );
        let han = [latin[0], (0x4E00, 2)];
        for (family, cff, mapping, east_asian) in [
            ("Hiragino", true, &han, EastAsian::TallUnmeasured),
            ("PingFang SC", false, &han, EastAsian::TallUnmeasured),
            ("Latin", true, &[latin[0], (0x42, 2)], EastAsian::Tall),
        ] {
            let found = EastAsian::read(Some(&claims), mapping, family, cff);
            assert_eq!(found, east_asian, "{family}");
        }
    }

    #[test]
    fn the_bundled_east_asian_faces_take_the_taller_line() {
        let mut book = FontBook::default();
        for (family, height) in [
            ("MS Gothic", 1.3),
            ("Brush Script MT", 1.3 * 2512.0 / 2048.0),
            ("Arial", 2355.0 / 2048.0),
        ] {
            let face = book.face(family, false, false, FontKind::Sans);
            assert!((face.line_box().0 - height).abs() < 1e-9, "{family}");
        }
    }

    #[test]
    fn a_literal_u00ad_stays_its_own_code_in_a_symbol_font() {
        let mut book = FontBook::new(Vec::new());
        let mut face = Face::clone(&book.face("Arial", false, false, FontKind::Sans));
        face.symbol = false;
        for family in ["Symbol", "Wingdings", "Wingdings 2", "Webdings"] {
            face.family = family.to_string();
            assert_eq!(face.shown_as('\u{AD}'), '\u{AD}', "{family}");
        }
        for family in ["Arial", "MS Gothic"] {
            face.family = family.to_string();
            assert_eq!(face.shown_as('\u{AD}'), '-', "{family}");
        }
    }
}

#[cfg(test)]
mod hostile {
    pub(super) use super::super::gpos::tests::be;
    use super::*;
    use proptest::prelude::*;
    use std::time::{Duration, Instant};

    pub(super) type Tables = Vec<([u8; 4], Vec<u8>)>;

    pub(super) fn sfnt(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 1, 0, 0];
        out.extend((tables.len() as u16).to_be_bytes());
        out.extend([0; 6]);
        let mut at = 12 + 16 * tables.len();
        let mut body = Vec::new();
        for (tag, data) in tables {
            out.extend(tag);
            out.extend([0; 4]);
            out.extend((at as u32).to_be_bytes());
            out.extend((data.len() as u32).to_be_bytes());
            body.extend(data);
            while body.len() % 4 != 0 {
                body.push(0);
            }
            at = 12 + 16 * tables.len() + body.len();
        }
        out.extend(body);
        out
    }

    pub(super) fn name_table(records: &[(u16, &str)]) -> Vec<u8> {
        let texts: Vec<Vec<u8>> = records
            .iter()
            .map(|(_, text)| text.encode_utf16().flat_map(u16::to_be_bytes).collect())
            .collect();
        let mut out = be(&[0, records.len() as u16, 6 + 12 * records.len() as u16]);
        let mut offset = 0;
        for ((id, _), text) in records.iter().zip(&texts) {
            out.extend(be(&[3, 1, 0x409, *id, text.len() as u16, offset]));
            offset += text.len() as u16;
        }
        out.extend(texts.concat());
        out
    }

    fn face_tables(glyphs: u16, cmap: Vec<u8>, kern: Option<Vec<u8>>) -> Vec<u8> {
        face_with_metrics(glyphs, cmap, kern, 3)
    }

    fn face_with_metrics(
        glyphs: u16,
        cmap: Vec<u8>,
        kern: Option<Vec<u8>>,
        metrics: u16,
    ) -> Vec<u8> {
        let mut tables = base_tables(glyphs, cmap, metrics);
        tables.push((*b"name", name_table(&[(1, "Test"), (2, "Regular")])));
        if let Some(kern) = kern {
            tables.push((*b"kern", kern));
        }
        sfnt(&tables)
    }

    pub(super) fn base_tables(glyphs: u16, cmap: Vec<u8>, metrics: u16) -> Tables {
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[4..6].copy_from_slice(&800u16.to_be_bytes());
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
        hhea[34..36].copy_from_slice(&metrics.to_be_bytes());
        let mut maxp = vec![0, 0, 0x50, 0];
        maxp.extend(glyphs.to_be_bytes());
        let hmtx: Vec<u8> = (0..metrics).flat_map(|g| be(&[500 + 100 * g, 0])).collect();
        vec![
            (*b"head", head),
            (*b"hhea", hhea),
            (*b"maxp", maxp),
            (*b"hmtx", hmtx),
            (*b"cmap", cmap),
            (*b"glyf", Vec::new()),
        ]
    }

    #[test]
    fn a_one_em_file_of_a_font_word_measures_taller_takes_the_measured_line() {
        let face = |family, ascender: u16| {
            let mut tables = base_tables(
                2,
                format4(&[(65, 65, 1u16.wrapping_sub(65)), (0xFFFF, 0xFFFF, 1)]),
                2,
            );
            tables[0].1[18..20].copy_from_slice(&2048u16.to_be_bytes());
            tables[1].1[4..6].copy_from_slice(&ascender.to_be_bytes());
            tables[1].1[6..8].copy_from_slice(&(ascender as i16 - 2048).to_be_bytes());
            Face::try_parse(&sfnt(&tables), family, false, false).unwrap()
        };
        let line = |family, ascender| face(family, ascender).line_height();
        assert!((line("Helvetica", 1577) - 1.2007).abs() < 0.001);
        assert_eq!(face("Helvetica", 1577).hhea_ascent(), 1577.0 / 2048.0);
        assert_eq!(line("Helvetica", 1600), 1.0, "another design");
        assert_eq!(line("Test", 1577), 1.0, "a font Word did not measure");
    }

    #[test]
    fn words_own_times_new_roman_takes_the_system_copys_gap() {
        let face = |family, gap: i16| {
            let mut tables = base_tables(
                2,
                format4(&[(65, 65, 1u16.wrapping_sub(65)), (0xFFFF, 0xFFFF, 1)]),
                2,
            );
            tables[0].1[18..20].copy_from_slice(&2048u16.to_be_bytes());
            tables[1].1[4..6].copy_from_slice(&1825i16.to_be_bytes());
            tables[1].1[6..8].copy_from_slice(&(-443i16).to_be_bytes());
            tables[1].1[8..10].copy_from_slice(&gap.to_be_bytes());
            Face::try_parse(&sfnt(&tables), family, false, false).unwrap()
        };
        let words = face("Times New Roman", 0);
        assert_eq!(words.line_height(), 2355.0 / 2048.0);
        assert_eq!(words.hhea_ascent(), 1912.0 / 2048.0);
        assert_eq!(face("Times New Roman", 40).line_height(), 2355.0 / 2048.0);
        assert_eq!(face("Test", 0).line_height(), 2268.0 / 2048.0);
    }

    #[test]
    fn a_supplied_abadi_takes_words_measured_line() {
        let face = |italic| {
            let mut tables = base_tables(
                2,
                format4(&[(65, 65, 1u16.wrapping_sub(65)), (0xFFFF, 0xFFFF, 1)]),
                2,
            );
            tables[0].1[18..20].copy_from_slice(&2048u16.to_be_bytes());
            tables[1].1[4..6].copy_from_slice(&1817i16.to_be_bytes());
            tables[1].1[6..8].copy_from_slice(&(-504i16).to_be_bytes());
            tables[1].1[8..10].copy_from_slice(&303i16.to_be_bytes());
            Face::try_parse(&sfnt(&tables), "Abadi", false, italic).unwrap()
        };
        assert!((face(false).line_height() - 1.15909).abs() < 0.001);
        assert!((face(true).line_height() - 1.28127).abs() < 0.001);
        assert_eq!(face(false).hhea_ascent(), 2120.0 / 2048.0);
    }

    #[test]
    fn ebrima_bold_has_its_own_measured_line() {
        let line = |bold| {
            builtin()
                .iter()
                .find(|face| face.family == "Ebrima" && face.bold == bold && !face.italic)
                .unwrap()
                .line_height()
        };
        assert!((line(false) - 1.35780).abs() < 0.001);
        assert!((line(true) - 1.27560).abs() < 0.001);
    }

    pub(super) fn format4(segments: &[(u16, u16, u16)]) -> Vec<u8> {
        let segments: Vec<_> = segments.iter().map(|&(s, e, d)| (s, e, d, 0)).collect();
        format4_with(&segments, &[])
    }

    pub(super) fn format4_with(segments: &[(u16, u16, u16, u16)], glyph_ids: &[u16]) -> Vec<u8> {
        let n = segments.len();
        let length = (16 + 8 * n + 2 * glyph_ids.len()) as u16;
        let mut out = be(&[0, 1, 3, 1, 0, 12, 4, length, 0, 2 * n as u16, 0, 0, 0]);
        out.extend(segments.iter().flat_map(|s| s.1.to_be_bytes()));
        out.extend(be(&[0]));
        out.extend(segments.iter().flat_map(|s| s.0.to_be_bytes()));
        out.extend(segments.iter().flat_map(|s| s.2.to_be_bytes()));
        out.extend(segments.iter().flat_map(|s| s.3.to_be_bytes()));
        out.extend(be(glyph_ids));
        out
    }

    pub(super) fn format12(groups: impl ExactSizeIterator<Item = (u32, u32, u32)>) -> Vec<u8> {
        let mut out = be(&[0, 1, 3, 10, 0, 12, 12, 0]);
        out.extend((16 + 12 * groups.len() as u32).to_be_bytes());
        out.extend([0; 4]);
        out.extend((groups.len() as u32).to_be_bytes());
        for (start, end, glyph) in groups {
            out.extend(start.to_be_bytes());
            out.extend(end.to_be_bytes());
            out.extend(glyph.to_be_bytes());
        }
        out
    }

    fn full_unicode_cmap() -> Vec<u8> {
        format12(
            (0..0x11_0000u32)
                .step_by(0xFFFF)
                .map(|start| (start, (start + 0xFFFE).min(0x10_FFFF), 0)),
        )
    }

    pub(super) fn rebase(font: &[u8], base: usize) -> Vec<u8> {
        let mut font = font.to_vec();
        for index in 0..usize::from(be16(&font, 4).unwrap()) {
            let at = 12 + 16 * index + 8;
            let offset = be32(&font, at).unwrap() as usize + base;
            font[at..at + 4].copy_from_slice(&(offset as u32).to_be_bytes());
        }
        font
    }

    pub(super) fn collection(faces: &[Vec<u8>], count: usize) -> Vec<u8> {
        let mut out = b"ttcf".to_vec();
        out.extend(be(&[1, 0]));
        out.extend((count as u32).to_be_bytes());
        let mut base = 12 + 4 * count;
        let mut offsets = Vec::new();
        for face in faces {
            offsets.push(base);
            base += face.len();
        }
        for index in 0..count {
            out.extend((offsets[index % faces.len()] as u32).to_be_bytes());
        }
        for (face, offset) in faces.iter().zip(offsets) {
            out.extend(rebase(face, offset));
        }
        out
    }

    fn read(font: &[u8], budget: &mut usize) -> Parsed<Face> {
        Face::from_ttf(&Ttf::face(font, 0)?, "Test", false, false, budget)
    }

    fn refusal(font: &[u8]) -> Option<FontError> {
        let mut budget = FILE_BUDGET;
        read(font, &mut budget).err()
    }

    pub(super) fn ab_cmap() -> Vec<u8> {
        format4(&[(0x41, 0x42, 1u16.wrapping_sub(0x41)), (0xFFFF, 0xFFFF, 1)])
    }

    fn valid() -> Vec<u8> {
        let kern = {
            let mut kern = be(&[0, 1, 0, 6 + 8 + 6, 1, 1, 0, 0, 0]);
            kern.extend(be(&[1, 2, (-50i16) as u16]));
            kern
        };
        face_tables(3, ab_cmap(), Some(kern))
    }

    fn quickly<T>(run: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let out = run();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        out
    }

    #[test]
    fn a_gsub_over_its_budget_ligates_nothing_and_the_face_still_reads() {
        let ranges: Vec<u16> = (0..40).flat_map(|_| [0, u16::MAX, 0]).collect();
        let coverage: Vec<u8> = [2, 40]
            .iter()
            .chain(&ranges)
            .flat_map(|v| v.to_be_bytes())
            .collect();
        let subtable = [be(&[1, 6, 0]), coverage].concat();
        let gsub = gpos::tests::table(
            &[(b"latn", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(4, &[subtable])],
        );
        let mut tables = base_tables(3, ab_cmap(), 3);
        tables.push((*b"GSUB", gsub));
        let mut budget = FILE_BUDGET;
        let face = quickly(|| read(&sfnt(&tables), &mut budget)).unwrap();
        assert!(face.ligatures.is_none());
        assert!(budget >= FILE_BUDGET / 2 - 0x1_0000);
    }

    #[test]
    fn a_face_s_ligatures_are_read_from_its_gsub() {
        let ligature = gsub::tests::ligature_subtable(&[(1, &[(&[2], 2)])]);
        let gsub = gpos::tests::table(
            &[(b"latn", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(4, &[ligature])],
        );
        let mut tables = base_tables(3, ab_cmap(), 3);
        tables.push((*b"GSUB", gsub));
        let face = read(&sfnt(&tables), &mut FILE_BUDGET.clone()).unwrap();
        let text = ['A' as u32, 'B' as u32];
        let clusters = face.ligate(gsub::LIGA, &text).unwrap();
        assert_eq!(
            clusters,
            [Cluster {
                key: LIGATURE,
                chars: 2
            }]
        );
        assert_eq!(face.ligature_glyph(LIGATURE), Some(2));
        assert!(face.ligate(gsub::DLIG, &text).is_none());
    }

    fn abc_face(glyphs: u16, subtable: Vec<u8>) -> Face {
        let gsub = gpos::tests::table(
            &[(b"latn", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(4, &[subtable])],
        );
        let cmap = format4(&[(0x41, 0x43, 1u16.wrapping_sub(0x41)), (0xFFFF, 0xFFFF, 1)]);
        let mut tables = base_tables(glyphs, cmap, 4);
        tables.push((*b"GSUB", gsub));
        quickly(|| read(&sfnt(&tables), &mut FILE_BUDGET.clone())).unwrap()
    }

    #[test]
    fn a_ligature_past_the_font_s_glyphs_is_skipped() {
        let past = abc_face(5, gsub::tests::ligature_subtable(&[(1, &[(&[2], 65000)])]));
        assert!(past.ligatures.is_none());
        let component = abc_face(5, gsub::tests::ligature_subtable(&[(1, &[(&[9], 4)])]));
        assert!(component.ligatures.is_none());
        let kept = abc_face(5, gsub::tests::ligature_subtable(&[(1, &[(&[2], 4)])]));
        assert!(kept.ligates(gsub::LIGA));
    }

    #[test]
    fn a_gsub_of_aliased_rules_keeps_few_and_ligates_quickly() {
        let copies = 32_000u16;
        let body = 2 + 2 * copies;
        let set = [
            be(&[copies]),
            be(&vec![body; usize::from(copies)]),
            be(&[3, 2, 2]),
        ]
        .concat();
        let head = be(&[1, 26, 10]);
        let subtable = [head, be(&[36; 10]), be(&[2, 1, 1, 10, 0]), set].concat();
        let face = abc_face(u16::MAX, subtable);
        assert!(face.ligatures.as_ref().unwrap().bytes() < 0x1_0000);
        let text: Vec<u32> = "AB".repeat(100_000).chars().map(u32::from).collect();
        let clusters = quickly(|| face.ligate(gsub::LIGA, &text)).unwrap();
        assert_eq!(clusters.len(), 100_000);
    }

    #[test]
    fn a_chain_of_ligatures_over_a_doubled_key_stays_small() {
        let chain = gsub::tests::ligature_subtable(&[(1, &[(&[2], 3)]), (3, &[(&[3; 18], 4)])]);
        let face = abc_face(5, chain);
        assert!(face.ligatures.as_ref().unwrap().bytes() < 0x1_0000);
    }

    #[test]
    fn a_fixpoint_over_long_rules_pays_for_every_glyph_it_reads() {
        let length = u16::MAX - 1;
        let body = [be(&[2, length]), be(&vec![1; usize::from(length) - 1])].concat();
        let set = [be(&[30]), be(&[62; 30]), body].concat();
        let subtable = [be(&[1, 8, 1, 14]), be(&[1, 1, 1]), set].concat();
        let face = abc_face(5, subtable);
        assert!(face.ligatures.is_none());
    }

    #[test]
    fn the_bundled_calibri_ligates_from_a_small_table() {
        let calibri = builtin()
            .iter()
            .find(|face| face.family == "Calibri" && !face.bold && !face.italic)
            .unwrap();
        assert!(calibri.ligates(gsub::LIGA) && calibri.ligates(gsub::DLIG));
        assert!(!calibri.ligates(gsub::HLIG | gsub::CALT));
        assert!(calibri.ligatures.as_ref().unwrap().bytes() < 1024);
    }

    #[test]
    fn a_small_valid_font_reads() {
        let face = Face::try_parse(&valid(), "Test", false, false).unwrap();
        assert!((face.advance('A') - 0.6).abs() < 1e-9);
        assert!((face.advance('B') - 0.7).abs() < 1e-9);
        assert!((face.kern_in('A', 'B', Kerning::KernTable) + 0.05).abs() < 1e-9);
        assert!((face.line_height() - 1.0).abs() < 1e-9);
        let faces = Face::parse_file(&valid());
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].family, "Test");
    }

    #[test]
    fn repeated_format_12_groups_are_refused_quickly() {
        let font = face_tables(
            0xFFFF,
            format12((0..0x1_0000).map(|_| (0, 0xFFFE, 0))),
            None,
        );
        assert!(font.len() > 700 * 1024);
        assert_eq!(quickly(|| refusal(&font)), Some(FontError::CmapUnsorted));
        assert!(quickly(|| Face::parse_file(&font)).is_empty());
        let error = Face::try_parse(&font, "Test", false, false).unwrap_err();
        assert_eq!(
            (error.code(), error.reason()),
            ("invalid_argument", "font_cmap_invalid")
        );
    }

    #[test]
    fn inconsistent_format_12_groups_are_refused() {
        let parse = |groups: &[(u32, u32, u32)]| {
            refusal(&face_tables(3, format12(groups.iter().copied()), None))
        };
        assert_eq!(parse(&[(0x41, 0x42, 1)]), None);
        assert_eq!(
            parse(&[(0x42, 0x41, 1)]),
            Some(FontError::CmapReversedRange)
        );
        assert_eq!(
            parse(&[(0x42, 0x42, 1), (0x41, 0x41, 2)]),
            Some(FontError::CmapUnsorted)
        );
        assert_eq!(
            parse(&[(0x41, 0x42, 1), (0x42, 0x43, 2)]),
            Some(FontError::CmapUnsorted)
        );
        assert_eq!(parse(&[(0x41, 0x43, 1)]), Some(FontError::CmapOutOfRange));
        assert_eq!(
            parse(&[(0x11_0000, 0x11_0000, 1)]),
            Some(FontError::CmapOutOfRange)
        );
    }

    #[test]
    fn repeated_format_4_segments_are_refused_quickly() {
        let mut segments = vec![(0, 0xFFFE, 0); 7999];
        segments.push((0xFFFF, 0xFFFF, 1));
        let font = face_tables(0xFFFF, format4(&segments), None);
        assert_eq!(quickly(|| refusal(&font)), Some(FontError::TooLarge));
        assert!(quickly(|| Face::parse_file(&font)).is_empty());
        let too_long = face_tables(0xFFFF, format4(&vec![(0, 0xFFFE, 0); 0x7FFF]), None);
        assert_eq!(
            quickly(|| refusal(&too_long)),
            Some(FontError::Malformed("cmap"))
        );
    }

    #[test]
    fn a_format_4_subtable_must_be_whole() {
        let malformed = Some(FontError::Malformed("cmap"));
        let patched = |at: usize, value: u16| {
            let mut cmap = ab_cmap();
            cmap[12 + at..14 + at].copy_from_slice(&value.to_be_bytes());
            refusal(&face_tables(3, cmap, None))
        };
        let length = (ab_cmap().len() - 12) as u16;
        assert_eq!(patched(2, length), None);
        assert_eq!(patched(2, length + 2), malformed);
        assert_eq!(patched(2, length - 2), malformed);
        assert_eq!(patched(6, 3), malformed);
        assert_eq!(patched(6, 0), malformed);
        let to_a = 1u16.wrapping_sub(0x41);
        assert_eq!(
            refusal(&face_tables(3, format4(&[(0x41, 0x42, to_a)]), None)),
            malformed
        );
    }

    #[test]
    fn a_format_4_glyph_index_must_stay_in_its_subtable() {
        let segments = [(0x41, 0x42, 0, 4), (0xFFFF, 0xFFFF, 1, 0)];
        let mut budget = FILE_BUDGET;
        let face = read(
            &face_tables(3, format4_with(&segments, &[1, 2]), None),
            &mut budget,
        )
        .unwrap();
        assert!((face.advance('B') - 0.7).abs() < 1e-9);
        let mut short = format4_with(&segments, &[1]);
        short.extend(be(&[2]));
        assert_eq!(
            refusal(&face_tables(3, short, None)),
            Some(FontError::Malformed("cmap"))
        );
    }

    #[test]
    fn inconsistent_format_4_segments_are_refused() {
        let parse = |segments: &[(u16, u16, u16)]| {
            let mut segments = segments.to_vec();
            segments.push((0xFFFF, 0xFFFF, 1));
            refusal(&face_tables(3, format4(&segments), None))
        };
        let to_a = 1u16.wrapping_sub(0x41);
        assert_eq!(
            parse(&[(0x42, 0x41, to_a)]),
            Some(FontError::CmapReversedRange)
        );
        assert_eq!(
            parse(&[(0x41, 0x42, to_a), (0x40, 0x41, to_a)]),
            Some(FontError::CmapUnsorted)
        );
        assert_eq!(
            parse(&[(0x41, 0x43, to_a)]),
            Some(FontError::CmapOutOfRange)
        );
    }

    #[test]
    fn format_4_segments_may_share_one_code_point() {
        let to_a = 1u16.wrapping_sub(0x41);
        let segments = [
            (0x41, 0x42, to_a),
            (0x42, 0x42, 1u16.wrapping_sub(0x42)),
            (0xFFFF, 0xFFFF, 1),
        ];
        let mut budget = FILE_BUDGET;
        let face = read(&face_tables(3, format4(&segments), None), &mut budget).unwrap();
        assert!((face.advance('A') - 0.6).abs() < 1e-9);
        assert!((face.advance('B') - 0.6).abs() < 1e-9);
    }

    #[test]
    fn a_format_12_subtable_must_be_whole() {
        let patched = |length: u32| {
            let mut cmap = format12([(0x41, 0x42, 1)].into_iter());
            cmap[16..20].copy_from_slice(&length.to_be_bytes());
            refusal(&face_tables(3, cmap, None))
        };
        assert_eq!(patched(28), None);
        assert_eq!(patched(27), Some(FontError::Malformed("cmap")));
        assert_eq!(patched(32), Some(FontError::Malformed("cmap")));
    }

    #[test]
    fn a_collection_skips_its_inconsistent_face() {
        let bad = face_tables(3, format12([(0x42, 0x41, 1)].into_iter()), None);
        let faces = Face::parse_file(&collection(&[bad, valid()], 2));
        assert_eq!(faces.len(), 1);
        assert!((faces[0].advance('A') - 0.6).abs() < 1e-9);
    }

    #[test]
    fn a_face_with_an_empty_hmtx_is_refused_before_its_cmap() {
        let face = face_with_metrics(0xFFFF, full_unicode_cmap(), None, 0);
        let mut budget = FILE_BUDGET;
        assert_eq!(
            read(&face, &mut budget).err(),
            Some(FontError::Malformed("hmtx"))
        );
        assert_eq!(budget, FILE_BUDGET);
        let ttc = collection(&[face], 64);
        assert!(ttc.len() < 800, "{}", ttc.len());
        assert!(quickly(|| Face::parse_file(&ttc)).is_empty());
    }

    #[test]
    fn a_collection_sharing_one_full_cmap_stops_at_the_file_budget() {
        let ttc = collection(&[face_tables(0xFFFF, full_unicode_cmap(), None)], 64);
        let faces = quickly(|| Face::parse_file(&ttc));
        assert_eq!(faces.len(), FILE_BUDGET / MAX_MAPPINGS);
        assert!(faces.iter().all(|face| face.widths.len() == MAX_MAPPINGS));
    }

    #[test]
    fn a_refused_face_is_charged_for_the_entries_it_read() {
        let mut groups: Vec<_> = (0..0x10_0000u32)
            .step_by(0xFFFF)
            .map(|start| (start, start + 0xFFFE, 0))
            .collect();
        groups.push((0, 0, 0));
        let face = face_tables(0xFFFF, format12(groups.into_iter()), None);
        let mut budget = FILE_BUDGET;
        assert_eq!(
            read(&face, &mut budget).err(),
            Some(FontError::CmapUnsorted)
        );
        assert!(FILE_BUDGET - budget >= 0x10_0000);
        let ttc = collection(&[face, valid()], 64);
        assert!(quickly(|| Face::parse_file(&ttc)).len() < 32);
    }

    #[test]
    fn a_gpos_kern_feature_replaces_the_kern_table() {
        use super::super::gpos::tests::{pair_list, table};
        let n = |v: i16| v as u16;
        let mut kern = be(&[0, 1, 0, 6 + 8 + 12, 1, 2, 0, 0, 0]);
        kern.extend(be(&[1, 2, n(-50), 2, 2, n(-40)]));
        let face_of = |gpos: Option<Vec<u8>>, kern: Option<Vec<u8>>| {
            let mut tables = base_tables(3, ab_cmap(), 3);
            tables.push((*b"name", name_table(&[(1, "Test"), (2, "Regular")])));
            tables.extend(kern.map(|kern| (*b"kern", kern)));
            tables.extend(gpos.map(|gpos| (*b"GPOS", gpos)));
            let face = read(&sfnt(&tables), &mut FILE_BUDGET.clone()).unwrap();
            [Kerning::Mode15, Kerning::KernTable].map(|source| {
                [('A', 'B'), ('B', 'B'), ('B', 'A')]
                    .map(|(l, r)| (face.kern_in(l, r, source) * 1000.0).round())
            })
        };
        let face = |gpos: Option<Vec<u8>>| face_of(gpos, Some(kern.clone()));
        let table_only = [-50.0, -40.0, 0.0];
        let pairs = pair_list(
            (4, 0),
            &[(1, &[(2, &[-80], &[])]), (2, &[(1, &[-30], &[])])],
        );
        let kerned = table(
            &[(b"latn", Some(&[0]))],
            &[(b"kern", &[0])],
            &[(2, std::slice::from_ref(&pairs))],
        );
        assert_eq!(
            face(Some(kerned.clone())),
            [[-80.0, 0.0, -30.0], table_only]
        );
        assert_eq!(face_of(Some(kerned), None), [[-80.0, 0.0, -30.0], [0.0; 3]]);
        let unkerned = table(
            &[(b"latn", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(2, &[pairs])],
        );
        assert_eq!(face(Some(unkerned)), [table_only; 2]);
        assert_eq!(face(None), [table_only; 2]);
    }

    #[test]
    fn a_kern_pair_listed_twice_takes_its_first_value() {
        let mut kern = be(&[0, 1, 0, 6 + 8 + 12, 1, 2, 0, 0, 0]);
        kern.extend(be(&[1, 2, (-50i16) as u16, 1, 2, (-30i16) as u16]));
        let mut budget = FILE_BUDGET;
        let face = read(&face_tables(3, ab_cmap(), Some(kern)), &mut budget).unwrap();
        assert!((face.kern_in('A', 'B', Kerning::KernTable) + 0.05).abs() < 1e-9);
    }

    #[test]
    fn overlapping_kern_subtables_are_read_quickly() {
        let mut kern = be(&[0, 0xFFFF]);
        for _ in 0..0xFFFF {
            kern.extend(be(&[0xFFFF, 6, 1]));
        }
        let font = face_tables(3, ab_cmap(), Some(kern));
        let mut budget = FILE_BUDGET;
        let face = quickly(|| read(&font, &mut budget)).unwrap();
        assert_eq!(face.kern_in('A', 'B', Kerning::Mode15), 0.0);
    }

    proptest! {
        #[test]
        fn mutated_fonts_never_panic(
            edits in proptest::collection::vec((any::<usize>(), any::<u8>()), 1..16),
            cut in any::<usize>(),
        ) {
            let mut font = valid();
            for (at, byte) in edits {
                let at = at % font.len();
                font[at] = byte;
            }
            font.truncate(font.len() - cut % 8);
            let _ = Face::try_parse(&font, "Test", false, false);
            let _ = Face::parse_file(&font);
        }
    }
}

#[cfg(test)]
mod font_set {
    use super::hostile::{
        Tables, ab_cmap, base_tables, be, collection, format12, name_table, sfnt,
    };
    use super::*;

    fn font(style: &str, extra: Tables) -> Vec<u8> {
        family_font("Brand", style, extra)
    }

    fn family_font(family: &str, style: &str, extra: Tables) -> Vec<u8> {
        let mut tables = base_tables(3, ab_cmap(), 3);
        let (full, postscript) = (format!("{family} {style}"), format!("{family}-{style}"));
        tables.push((
            *b"name",
            name_table(&[(1, family), (2, style), (4, &full), (6, &postscript)]),
        ));
        tables.extend(extra);
        sfnt(&tables)
    }

    fn os2(version: u16, fs_type: u16) -> ([u8; 4], Vec<u8>) {
        let mut table = vec![0; 96];
        table[0..2].copy_from_slice(&version.to_be_bytes());
        table[2..4].copy_from_slice(&550u16.to_be_bytes());
        table[8..10].copy_from_slice(&fs_type.to_be_bytes());
        (*b"OS/2", table)
    }

    fn set_of(files: &[Vec<u8>]) -> FontSet {
        let mut builder = FontSet::builder();
        for file in files {
            builder.add(file.clone()).unwrap();
        }
        builder.build()
    }

    fn refusal(file: Vec<u8>) -> (&'static str, &'static str) {
        let error = FontSet::builder().add(file).unwrap_err();
        (error.code(), error.reason())
    }

    #[test]
    fn faces_are_found_by_family_full_and_postscript_name() {
        let fonts = set_of(&[font("Regular", vec![]), font("Bold", vec![])]);
        let styles: Vec<_> = fonts.faces().iter().map(|f| (&*f.family, f.bold)).collect();
        assert_eq!(styles, [("Brand", false), ("Brand", true)]);
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        for name in ["brand", "Brand Bold", "BRAND-BOLD", "Brand-Regular"] {
            assert!(book.knows(name), "{name}");
        }
        let bold = book.face("Brand", true, false, FontKind::Sans);
        assert!(bold.bold && (bold.advance('A') - 0.6).abs() < 1e-9);
        assert!(book.face("Brand Bold", false, false, FontKind::Sans).bold);
        assert!(!book.face("Brand", false, false, FontKind::Sans).bold);
        assert!(book.missing.is_empty());
    }

    #[test]
    fn a_face_keeps_its_glyphs_and_file() {
        let regular = font("Regular", vec![]);
        let bold = font("Bold", vec![]);
        let ttc = collection(&[regular.clone(), bold], 2);
        let mut builder = FontSet::builder();
        let added = builder.add(ttc.clone()).unwrap();
        assert_eq!(added.len(), 2);
        let mut book = FontBook::with_fonts(Vec::new(), &builder.build());
        let face = book.face("Brand", true, false, FontKind::Sans);
        assert_eq!(
            (face.glyph('A'), face.glyph('B'), face.glyph('C')),
            (Some(1), Some(2), None)
        );
        let file = face.file().unwrap();
        let document = crate::Document::new();
        let txn = Txn::new(&document);
        assert_eq!(*file.read(&txn).unwrap(), *ttc);
        assert_eq!(file.offset(), 20 + regular.len());
        let regular_face = book.face("Brand", false, false, FontKind::Sans);
        assert_eq!(regular_face.file().unwrap().offset(), 20);
    }

    #[test]
    fn only_the_bundled_helvetica_leaves_its_gap_out_of_the_hhea_ascent() {
        let mut left_out = 0;
        for face in builtin() {
            if face.hhea_ascent() == face.ascent() {
                continue;
            }
            assert_eq!(face.family, "Helvetica");
            assert_eq!(face.hhea_ascent(), face.ascender());
            left_out += 1;
        }
        assert_eq!(left_out, 4);
    }

    #[test]
    fn script_offsets_are_read_from_os2_or_fall_back_to_arial_s() {
        let face = |offsets: Option<(i16, i16)>| {
            let extra = offsets.map(|(sup, sub)| {
                let (tag, mut table) = os2(4, 0);
                table[16..18].copy_from_slice(&sub.to_be_bytes());
                table[24..26].copy_from_slice(&sup.to_be_bytes());
                (tag, table)
            });
            let face = &Face::parse_file(&font("Regular", extra.into_iter().collect()))[0];
            [face.script_offset(true), face.script_offset(false)]
        };
        assert_eq!(face(Some((350, 75))), [0.35, 0.075]);
        for absurd in [None, Some((0, -300)), Some((1001, i16::MIN))] {
            assert_eq!(face(absurd), SCRIPT_OFFSETS, "{absurd:?}");
        }
    }

    #[test]
    fn script_sizes_are_read_from_os2_or_fall_back_to_1331_of_2048() {
        let face = |sizes: Option<(i16, i16)>| {
            let extra = sizes.map(|(sup, sub)| {
                let (tag, mut table) = os2(4, 0);
                table[12..14].copy_from_slice(&sub.to_be_bytes());
                table[20..22].copy_from_slice(&sup.to_be_bytes());
                (tag, table)
            });
            let face = &Face::parse_file(&font("Regular", extra.into_iter().collect()))[0];
            [face.script_size(true), face.script_size(false)]
        };
        assert_eq!(face(Some((600, 550))), [0.6, 0.55]);
        for absurd in [None, Some((0, -300)), Some((1001, i16::MIN))] {
            assert_eq!(face(absurd), [SCRIPT_SIZE; 2], "{absurd:?}");
        }
        let arial = FontBook::default().face("Arial", false, false, FontKind::Sans);
        assert_eq!(arial.script_size(true), 1331.0 / 2048.0);
    }

    #[test]
    fn a_variable_font_is_accepted_and_flagged() {
        let fonts = set_of(&[font("Regular", vec![(*b"fvar", vec![0; 16])])]);
        assert!(fonts.faces()[0].variable);
        assert!(!set_of(&[font("Regular", vec![])]).faces()[0].variable);
    }

    #[test]
    fn fs_type_is_read_per_os2_version() {
        for (version, fs_type, embeddable, subsettable) in [
            (4, 0x0000, true, true),
            (4, 0x0002, false, true),
            (4, 0x0003, false, true),
            (4, 0x0004, true, true),
            (4, 0x0008, true, true),
            (1, 0x000A, true, true),
            (4, 0x0100, true, false),
            (4, 0x0200, false, true),
            (2, 0x0308, false, false),
            (1, 0x0300, true, true),
        ] {
            let fonts = set_of(&[font("Regular", vec![os2(version, fs_type)])]);
            let face = &fonts.faces()[0];
            assert_eq!(
                (face.embeddable, face.subsettable),
                (embeddable, subsettable),
                "version {version}, {fs_type:#06x}"
            );
        }
    }

    #[test]
    fn an_alias_lays_a_family_out_in_another() {
        let mut builder = FontSet::builder();
        builder.add(font("Regular", vec![])).unwrap();
        let fonts = builder
            .alias("Calibri", "Brand")
            .alias("Helvetica", "Arial")
            .build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        assert_eq!(
            book.face("calibri", false, false, FontKind::Sans).family,
            "Brand"
        );
        assert_eq!(
            book.face("Helvetica", false, false, FontKind::Sans).family,
            "Arial"
        );
        let embedded = Face::try_parse(&font("Regular", vec![]), "Calibri", false, false).unwrap();
        let mut book = FontBook::with_fonts(vec![embedded], &fonts);
        assert_eq!(
            book.face("Calibri", false, false, FontKind::Sans).family,
            "Calibri"
        );
    }

    #[test]
    fn an_alias_to_a_family_found_nowhere_is_ignored() {
        let fonts = FontSet::builder()
            .alias("Calibri", "Not Loaded")
            .alias("Arial", "Not Loaded")
            .alias("Cambria", "Not Loaded")
            .build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        assert!(book.knows("Arial") && book.knows("Calibri"));
        let arial = book.face("Arial", false, false, FontKind::Sans);
        assert_eq!(arial.family, "Arial");
        assert_eq!(
            book.face("No Such Font", false, false, FontKind::Sans)
                .family,
            "Calibri"
        );
        assert_eq!(
            book.face("No Such Serif", false, false, FontKind::Serif)
                .family,
            "Cambria"
        );
        assert_eq!(book.missing, ["No Such Font", "No Such Serif"]);
    }

    #[test]
    fn a_substitute_ignores_aliases() {
        let mut builder = FontSet::builder();
        builder.add(font("Regular", vec![])).unwrap();
        let fonts = builder.alias("Calibri", "Brand").build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        assert_eq!(
            book.face("No Such Font", false, false, FontKind::Sans)
                .family,
            "Calibri"
        );
    }

    #[test]
    fn names_no_font_has_are_read_as_word_reads_them() {
        let serif = |name| word_reads_as(name, FontKind::Serif);
        for (name, read) in [
            ("Arial;Eurostile", Some("Arial")),
            ("Courier New;Arial", Some("Courier New")),
            ("Times New Roman;Arial", Some("Times New Roman")),
            ("Arial-Bold-Identity-H", Some("Arial")),
            ("Arial-BoldMT", Some("Arial")),
            ("arial,Bold", Some("Arial")),
            ("Eurostile;Arial", None),
            ("Georgia;Arial", None),
            ("*Arial-Bold-Identity-H", Some("Cambria")),
            ("*Arial", Some("Cambria")),
            ("Arial", None),
            ("Arial Narrow", None),
            ("Eurostile", None),
            ("Georgia-Bold", None),
        ] {
            assert_eq!(serif(name), read, "{name}");
        }
        assert_eq!(word_reads_as("*Arial", FontKind::Sans), Some("Calibri"));
        assert!(word_picks_by_class("Eurostile;Arial"));
        assert!(!word_picks_by_class("Arial;Eurostile"));
        assert!(!word_picks_by_class("*Arial;Eurostile"));
    }

    #[test]
    fn candidates_follow_words_order_and_end_at_a_font_word_has() {
        for (name, alt, kind, expected) in [
            (
                "Eurostile;Arial",
                None,
                FontKind::Serif,
                &["Eurostile;Arial", "Cambria"][..],
            ),
            (
                "Eurostile;Arial",
                None,
                FontKind::Mono,
                &["Eurostile;Arial", "Calibri"],
            ),
            (
                "Eurostile;Arial",
                Some("Brand"),
                FontKind::Sans,
                &["Eurostile;Arial", "Brand", "Calibri"],
            ),
            (
                "Eurostile;Arial",
                Some("Georgia"),
                FontKind::Sans,
                &["Eurostile;Arial", "Georgia"],
            ),
            (
                "Arial;Eurostile",
                Some("Brand"),
                FontKind::Serif,
                &["Arial;Eurostile", "Brand", "Arial"],
            ),
            (
                "*Arial-Bold-Identity-H",
                None,
                FontKind::Sans,
                &["*Arial-Bold-Identity-H", "Calibri"],
            ),
            (
                "Brand",
                Some("Cambria"),
                FontKind::Serif,
                &["Brand", "Cambria"],
            ),
            ("Brand", Some(" brand "), FontKind::Serif, &["Brand"]),
            ("Brand", None, FontKind::Serif, &["Brand"]),
            ("Georgia", Some("Brand"), FontKind::Serif, &["Georgia"]),
        ] {
            assert_eq!(candidates(name, alt, kind), expected, "{name} {alt:?}");
        }
    }

    #[test]
    fn aliases_apply_before_times_is_read_as_times_new_roman() {
        let mut builder = FontSet::builder();
        builder.add(font("Regular", vec![])).unwrap();
        let fonts = builder
            .alias("Times", "Brand")
            .alias("Foo", "Times")
            .build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        assert_eq!(
            book.face("Times", false, false, FontKind::Serif).family,
            "Brand"
        );
        assert_eq!(
            book.face("Foo", false, false, FontKind::Serif).family,
            "Times New Roman"
        );
        assert!(book.missing.is_empty());
        let mut plain = FontBook::default();
        assert_eq!(
            plain.face("Times", false, false, FontKind::Serif).family,
            "Times New Roman"
        );
    }

    #[test]
    fn embedded_and_supplied_faces_merge_per_style() {
        let regular = Face::try_parse(&font("Regular", vec![]), "Brand", false, false).unwrap();
        let bold = Face::try_parse(&font("Bold", vec![]), "Brand", true, false).unwrap();
        let mut book = FontBook::with_fonts(vec![regular], &FontSet::from_faces(vec![bold]));
        assert!(book.face("Brand", true, false, FontKind::Sans).bold);
        assert!(!book.face("Brand", false, false, FontKind::Sans).bold);
        assert!(!book.face("Brand", false, true, FontKind::Sans).bold);
    }

    #[test]
    fn a_bold_run_of_a_family_in_italics_alone_takes_its_bold_italic_unless_embedded() {
        let faces = || {
            ["Italic", "Bold Italic"].map(|style| {
                let bold = style.starts_with("Bold");
                Face::try_parse(&font(style, vec![]), "Brand", bold, true).unwrap()
            })
        };
        let mut supplied = FontBook::with_fonts(Vec::new(), &FontSet::from_faces(faces().into()));
        let mut embedded = FontBook::with_fonts(faces().into(), &FontSet::default());
        for (book, drawn) in [(&mut supplied, "Bold Italic"), (&mut embedded, "Italic")] {
            let face = book.face("Brand", true, false, FontKind::Sans);
            assert_eq!(style_name(face.bold, face.italic), drawn);
        }
    }

    #[test]
    fn unicode_platform_names_are_read() {
        let mut tables = base_tables(3, ab_cmap(), 3);
        let mut name = name_table(&[(1, "Brand"), (2, "Bold")]);
        for record in [6, 18] {
            name[record..record + 2].copy_from_slice(&0u16.to_be_bytes());
            name[record + 2..record + 4].copy_from_slice(&3u16.to_be_bytes());
        }
        tables.push((*b"name", name));
        let fonts = set_of(&[sfnt(&tables)]);
        assert_eq!(
            (&*fonts.faces()[0].family, fonts.faces()[0].bold),
            ("Brand", true)
        );
    }

    #[test]
    fn parse_file_keeps_faces_a_font_set_refuses() {
        let cff2 = font("Regular", vec![(*b"CFF2", vec![0; 8])]);
        let mut bitmap = font("Regular", vec![]);
        let glyf = bitmap.windows(4).position(|w| w == b"glyf").unwrap();
        bitmap[glyf..glyf + 4].copy_from_slice(b"EBDT");
        for file in [cff2, bitmap.clone()] {
            assert_eq!(Face::parse_file(&file).len(), 1);
            assert_eq!(refusal(file).1, "font_format_unsupported");
        }
        let head = bitmap.windows(4).position(|w| w == b"head").unwrap();
        bitmap[head..head + 4].copy_from_slice(b"bhed");
        assert!(Face::parse_file(&bitmap).is_empty());
        let error = FontSet::builder().add(bitmap).unwrap_err();
        assert_eq!(error.reason(), "font_format_unsupported");
        assert!(error.message().contains("bitmap-only"), "{error}");
    }

    #[test]
    fn invalid_bytes_are_refused_and_add_nothing() {
        let bad = sfnt(&{
            let mut tables = base_tables(3, format12([(0x42, 0x41, 1)].into_iter()), 3);
            tables.push((*b"name", name_table(&[(1, "Bad"), (2, "Regular")])));
            tables
        });
        let mut builder = FontSet::builder();
        let error = builder
            .add(collection(&[font("Regular", vec![]), bad], 2))
            .unwrap_err();
        assert_eq!(error.reason(), "font_cmap_invalid");
        builder.add(font("Bold", vec![])).unwrap();
        let fonts = builder.build();
        assert_eq!(fonts.faces().len(), 1);
        assert!(fonts.faces()[0].bold);

        let unsupported = ("invalid_argument", "font_format_unsupported");
        let malformed = ("invalid_argument", "font_malformed");
        let mut woff = font("Regular", vec![]);
        woff[..4].copy_from_slice(b"wOF2");
        assert_eq!(refusal(woff), unsupported);
        assert_eq!(refusal(b"%!PS-AdobeFont-1.0: Brand".to_vec()), unsupported);
        assert_eq!(refusal(vec![0x80, 0x01, 0, 0, 0, 0]), unsupported);
        assert_eq!(refusal(b"plain text".to_vec()), unsupported);
        assert_eq!(
            refusal(font("Regular", vec![(*b"CFF2", vec![0; 8])])),
            unsupported
        );
        let mut bitmap = font("Regular", vec![]);
        let glyf = bitmap.windows(4).position(|w| w == b"glyf").unwrap();
        bitmap[glyf..glyf + 4].copy_from_slice(b"EBDT");
        assert_eq!(refusal(bitmap), unsupported);
        assert_eq!(refusal(font("Regular", vec![])[..40].to_vec()), malformed);
        assert_eq!(refusal(collection(&[], 0)), malformed);
        let mut nameless = font("Regular", vec![]);
        let name = nameless.windows(4).position(|w| w == b"name").unwrap();
        nameless[name..name + 4].copy_from_slice(b"xxxx");
        let error = FontSet::builder().add(nameless).unwrap_err();
        assert_eq!(error.reason(), "font_malformed");
        assert!(error.message().contains("names no family"), "{error}");
        let mut format13 = base_tables(3, Vec::new(), 3);
        format13[4].1 = be(&[0, 1, 3, 10, 0, 12, 13, 0, 0, 0, 28, 0, 0, 0, 0, 0, 0, 0, 1]);
        format13.push((*b"name", name_table(&[(1, "Brand"), (2, "Regular")])));
        assert_eq!(refusal(sfnt(&format13)), unsupported);
    }

    #[test]
    fn otf_outlines_are_measured() {
        let mut tables = base_tables(3, ab_cmap(), 3);
        tables.retain(|(tag, _)| tag != b"glyf");
        tables.push((*b"CFF ", vec![1, 0, 4, 1]));
        tables.push((*b"name", name_table(&[(1, "Brand"), (2, "Regular")])));
        let mut otf = sfnt(&tables);
        otf[..4].copy_from_slice(b"OTTO");
        let mut book = FontBook::with_fonts(Vec::new(), &set_of(&[otf]));
        assert!(
            (book
                .face("Brand", false, false, FontKind::Sans)
                .advance('B')
                - 0.7)
                .abs()
                < 1e-9
        );
    }

    fn resolve(book: &mut FontBook, family: &str, bold: bool, kind: FontKind) -> Resolved {
        book.resolve(family, Style::of(bold, false), kind)
    }

    #[test]
    fn a_list_word_picks_by_class_is_missing_and_drawn_in_the_substitute() {
        let mut builder = FontSet::builder();
        builder
            .add(family_font("Cambria", "Regular", vec![]))
            .unwrap();
        let fonts = builder.build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts).with_target(PDF);
        let list = resolve(&mut book, "Eurostile;Arial", false, FontKind::Serif);
        assert_eq!(
            (list.face.family.as_str(), list.source),
            ("Cambria", FaceSource::Fallback)
        );
        let mut word = FontBook::with_fonts(Vec::new(), &fonts);
        let list = resolve(&mut word, "Eurostile;Arial", false, FontKind::Serif);
        assert_eq!(
            (list.face.family.as_str(), list.source),
            ("Cambria", FaceSource::Substitute)
        );
        assert_eq!(book.missing, ["Eurostile;Arial"]);
        assert_eq!(word.missing, ["Eurostile;Arial"]);
    }

    #[test]
    fn a_list_word_picks_by_class_with_an_alias_or_its_own_font_is_not_missing() {
        let mut aliased = FontSet::builder();
        aliased
            .add(family_font("Cambria", "Regular", vec![]))
            .unwrap();
        aliased.alias("Eurostile;Arial", "Cambria");
        let mut own = FontSet::builder();
        own.add(family_font("Eurostile;Arial", "Regular", vec![]))
            .unwrap();
        for (fonts, source) in [
            (aliased.build(), FaceSource::Alias { tested: false }),
            (own.build(), FaceSource::Supplied),
        ] {
            let mut book = FontBook::with_fonts(Vec::new(), &fonts).with_target(PDF);
            let list = resolve(&mut book, "Eurostile;Arial", false, FontKind::Serif);
            assert_eq!(list.source, source);
            assert_eq!(book.missing, Vec::<String>::new());
        }
    }

    #[test]
    fn a_declared_fallback_stands_in_for_a_family_found_nowhere() {
        let mut builder = FontSet::builder();
        builder.add(font("Regular", vec![])).unwrap();
        let fonts = builder.fallback(FontKind::Sans, "brand ").build();
        let mut word = FontBook::with_fonts(Vec::new(), &fonts);
        let calibri = resolve(&mut word, "Calibri", false, FontKind::Sans);
        assert_eq!(
            (calibri.face.family.as_str(), calibri.source),
            ("Calibri", FaceSource::Measured),
            "Word's pages keep Word's metrics"
        );
        let mut book = FontBook::with_fonts(Vec::new(), &fonts).with_target(PDF);
        let calibri = resolve(&mut book, "Calibri", false, FontKind::Sans);
        assert_eq!(
            (calibri.face.family.as_str(), calibri.source),
            ("Brand", FaceSource::Fallback)
        );
        let serif = resolve(&mut book, "Calibri", false, FontKind::Serif);
        assert_eq!(
            (serif.face.family.as_str(), serif.source),
            ("Calibri", FaceSource::Measured)
        );
        let symbol = resolve(&mut book, "Symbol", false, FontKind::Sans);
        assert_eq!(
            symbol.source,
            FaceSource::Measured,
            "symbol fonts never fall back"
        );
        assert!(!book.knows("No Such Font"));
        let nowhere = resolve(&mut book, "No Such Font", false, FontKind::Serif);
        assert_eq!(nowhere.source, FaceSource::Substitute);
        assert_eq!(book.missing, ["No Such Font"]);
    }

    const PDF: LayoutTarget = LayoutTarget::Pdf {
        allow_unembedded: false,
    };

    #[test]
    fn a_face_whose_licence_forbids_embedding_is_passed_over_for_a_pdf() {
        let restricted = font("Regular", vec![os2(4, 0x0002)]);
        let fonts = {
            let mut builder = FontSet::builder();
            builder.add(restricted).unwrap();
            builder
                .add(family_font("Other", "Regular", vec![]))
                .unwrap();
            builder.fallback(FontKind::Sans, "Other").build()
        };
        let mut word = FontBook::with_fonts(Vec::new(), &fonts);
        let brand = resolve(&mut word, "Brand", false, FontKind::Sans);
        assert_eq!(
            (brand.face.family.as_str(), brand.restricted),
            ("Brand", false)
        );
        let mut pdf = FontBook::with_fonts(Vec::new(), &fonts).with_target(PDF);
        let brand = resolve(&mut pdf, "Brand", false, FontKind::Sans);
        assert_eq!(
            (brand.face.family.as_str(), brand.source, brand.restricted),
            ("Other", FaceSource::Fallback, true)
        );
        let unembedded = LayoutTarget::Pdf {
            allow_unembedded: true,
        };
        let mut named = FontBook::with_fonts(Vec::new(), &fonts).with_target(unembedded);
        let brand = resolve(&mut named, "Brand", false, FontKind::Sans);
        assert_eq!(
            (brand.face.family.as_str(), brand.source),
            ("Brand", FaceSource::Supplied)
        );
    }

    #[test]
    fn a_style_passed_over_for_its_licence_is_drawn_from_another_and_noted() {
        let fonts = set_of(&[font("Regular", vec![]), font("Bold", vec![os2(4, 0x0002)])]);
        let mut word = FontBook::with_fonts(Vec::new(), &fonts);
        let bold = resolve(&mut word, "Brand", true, FontKind::Sans);
        assert!(bold.face.bold && !bold.style_missing && !bold.restricted);
        let mut pdf = FontBook::with_fonts(Vec::new(), &fonts).with_target(PDF);
        let bold = resolve(&mut pdf, "Brand", true, FontKind::Sans);
        assert_eq!(
            (
                bold.face.bold,
                bold.source,
                bold.style_missing,
                bold.restricted
            ),
            (false, FaceSource::Supplied, true, true)
        );
        let regular = resolve(&mut pdf, "Brand", false, FontKind::Sans);
        assert!(!regular.style_missing && !regular.restricted);
    }

    #[test]
    fn a_supplied_family_comes_before_its_alias_and_metric_aliases_need_their_fonts() {
        let mut builder = FontSet::builder();
        builder.add(font("Regular", vec![])).unwrap();
        let fonts = builder.alias("Brand", "Arial").metric_aliases().build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        assert_eq!(
            resolve(&mut book, "Brand", false, FontKind::Sans).source,
            FaceSource::Supplied
        );
        let arial = resolve(&mut book, "Arial", false, FontKind::Sans);
        assert_eq!(
            (arial.face.family.as_str(), arial.source),
            ("Arial", FaceSource::Measured)
        );
        let mut builder = FontSet::builder();
        builder
            .add(family_font("Liberation Sans", "Regular", vec![]))
            .unwrap();
        let fonts = builder
            .metric_aliases()
            .alias("Courier New", "Liberation Sans")
            .build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        let arial = resolve(&mut book, "Arial", false, FontKind::Sans);
        assert_eq!(
            (arial.face.family.as_str(), arial.source),
            ("Liberation Sans", FaceSource::Alias { tested: true })
        );
        let courier = resolve(&mut book, "Courier New", false, FontKind::Mono);
        assert_eq!(
            courier.source,
            FaceSource::Alias { tested: false },
            "set before"
        );
        let fonts = builder.alias("Arial", " Liberation Sans ").build();
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        let arial = resolve(&mut book, "Arial", false, FontKind::Sans);
        assert_eq!(
            arial.source,
            FaceSource::Alias { tested: true },
            "a tested pair declared with alias()"
        );
    }

    #[test]
    fn a_style_words_fonts_have_but_the_set_lacks_is_noted() {
        let fonts = set_of(&[
            family_font("Arial", "Regular", vec![]),
            family_font("Brand", "Regular", vec![]),
        ]);
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        let arial = resolve(&mut book, "Arial", true, FontKind::Sans);
        assert!(arial.style_missing && !arial.face.bold);
        assert!(!resolve(&mut book, "Arial", false, FontKind::Sans).style_missing);
        let brand = resolve(&mut book, "Brand", true, FontKind::Sans);
        assert!(
            !brand.style_missing,
            "Word synthesizes a style the family lacks"
        );
    }

    fn inter() -> Vec<u8> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/inter/Inter[opsz,wght].ttf"
        );
        std::fs::read(path).unwrap()
    }

    fn default_opsz_not_elidable(font: &[u8]) -> Vec<u8> {
        let stat = Ttf::face(font, 0).unwrap().table(b"STAT").unwrap();
        let start = stat.as_ptr() as usize - font.as_ptr() as usize;
        let offsets = be32(stat, 14).unwrap() as usize;
        let mut out = font.to_vec();
        for index in 0..usize::from(be16(stat, 12).unwrap()) {
            let at = offsets + usize::from(be16(stat, offsets + 2 * index).unwrap());
            let record = (be16(stat, at), be16(stat, at + 2), be32(stat, at + 8));
            if record == (Some(1), Some(0), Some(14 << 16)) {
                out[start + at + 5] &= !0x02;
            }
        }
        out
    }

    #[test]
    fn a_variable_font_answers_to_the_name_word_gives_it() {
        let inter = inter();
        let plain = set_of(std::slice::from_ref(&inter));
        assert_eq!(
            plain.faces()[0].word_family,
            None,
            "Inter's 14pt is elidable"
        );
        let fonts = set_of(&[default_opsz_not_elidable(&inter)]);
        assert_eq!(fonts.faces()[0].word_family.as_deref(), Some("Inter 14pt"));
        let mut book = FontBook::with_fonts(Vec::new(), &fonts);
        for name in ["Inter 14pt", "inter 14PT", "Inter"] {
            let found = resolve(&mut book, name, false, FontKind::Sans);
            assert_eq!(
                (found.face.family.as_str(), found.source),
                ("Inter", FaceSource::Supplied),
                "{name}"
            );
        }
    }

    #[test]
    fn metric_aliases_match_words_fonts() {
        let mut differ = Vec::new();
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/liberation"
        );
        for (family, to) in METRIC_ALIASES {
            let style = to.trim_start_matches("liberation ");
            let file = format!(
                "{dir}/Liberation{}{}-Regular.ttf",
                style[..1].to_uppercase(),
                &style[1..]
            );
            let alias = Face::parse_file(&std::fs::read(&file).unwrap()).remove(0);
            let slots = builtin_slots(family).unwrap_or_else(|| panic!("{family}"));
            let word = &builtin()[slots[0].unwrap().1];
            let mut compared = 0;
            for code in word.codepoints.iter() {
                let Some(ch) = char::from_u32(*code).filter(|ch| alias.glyph(*ch).is_some()) else {
                    continue;
                };
                let expected = word.advance(ch);
                if (alias.advance(ch) - expected).abs() >= 1e-9 {
                    differ.push((*family, *code));
                }
                compared += 1;
            }
            assert!(compared > 200, "{family}: {compared} code points");
        }
        let known: Vec<(&str, u32)> = METRIC_ALIAS_DIFFERENCES
            .iter()
            .map(|(family, ch)| (*family, *ch as u32))
            .collect();
        assert_eq!(differ, known);
    }
}
