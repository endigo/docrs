pub(super) mod colour;
mod face;
mod program;
#[cfg(any(test, feature = "test-support"))]
mod sample;
mod shapes;
mod to_unicode;
mod unembedded;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use subsetter::GlyphRemapper;

use self::face::{FaceInfo, Instance, Outlines};
use self::program::Advances;
use super::writer::{Dict, Object, Ref, Writer, count, name, text};
use crate::layout::fonts::Face;
use crate::{Error, Result};

#[cfg(any(test, feature = "test-support"))]
pub use self::sample::SampleLine;
#[cfg(any(test, feature = "test-support"))]
pub(crate) use self::sample::{glyphs_by_cmap, text_document};
pub(crate) use self::shapes::Shape;
use self::shapes::Shapes;
use self::unembedded::Unembedded;
pub(crate) use self::unembedded::code as win_ansi;
pub use crate::layout::variation::Style;

pub(crate) type Cid = u16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FaceRef(usize);

impl FaceRef {
    pub(crate) fn resource_name(self) -> String {
        format!("F{}", self.0 + 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PdfFont {
    Embedded(FaceRef),
    Shapes(usize),
    Colour(usize),
    Named(usize),
}

impl PdfFont {
    pub(crate) fn resource_name(self) -> String {
        match self {
            PdfFont::Embedded(face) => face.resource_name(),
            PdfFont::Shapes(at) => format!("S{}", at + 1),
            PdfFont::Colour(at) => format!("C{}", at + 1),
            PdfFont::Named(at) => format!("N{}", at + 1),
        }
    }

    pub(crate) fn code_bytes(self) -> usize {
        match self {
            PdfFont::Embedded(_) => 2,
            PdfFont::Shapes(_) | PdfFont::Colour(_) | PdfFont::Named(_) => 1,
        }
    }
}

#[derive(Default)]
pub(crate) struct FontResources {
    files: Vec<SourceFile>,
    seen: HashMap<(usize, usize), usize>,
    infos: HashMap<(usize, u32), Arc<FaceInfo>>,
    refs: HashMap<InstanceKey, FaceRef>,
    faces: Vec<Resource>,
    shapes: Shapes,
    named: Vec<Unembedded>,
}

type InstanceKey = (usize, u32, Vec<([u8; 4], u32)>);

struct SourceFile {
    data: Arc<[u8]>,
    digest: [u8; 32],
}

struct Resource {
    file: usize,
    index: u32,
    info: Arc<FaceInfo>,
    instance: Instance,
    remapper: GlyphRemapper,
    glyphs: BTreeMap<Cid, (u16, String, bool)>,
    cids: HashMap<(u16, bool), Vec<(String, Cid)>>,
}

impl FontResources {
    fn bounds(&self, face: FaceRef) -> [f64; 4] {
        let info = &self.faces[face.0].info;
        info.bbox.map(|value| value * 1000.0 / info.units_per_em)
    }

    pub(crate) fn add_face(
        &mut self,
        data: Arc<[u8]>,
        index: u32,
        style: Option<Style>,
    ) -> Result<FaceRef> {
        let file = self.file(data);
        let info = self.info(file, index)?;
        let instance = info.instance(style);
        let key = (
            file,
            index,
            instance
                .variation
                .iter()
                .map(|(tag, value)| (*tag, value.to_bits()))
                .collect(),
        );
        if let Some(known) = self.refs.get(&key) {
            return Ok(*known);
        }
        let face = FaceRef(self.faces.len());
        self.faces.push(Resource {
            file,
            index,
            info,
            instance,
            remapper: GlyphRemapper::new(),
            glyphs: BTreeMap::new(),
            cids: HashMap::new(),
        });
        self.refs.insert(key, face);
        Ok(face)
    }

    pub(crate) fn add_blank_twin(&mut self, data: &[u8], index: u32) -> Result<FaceRef> {
        let twin = program::blank_twin(data, index)?;
        self.add_face(twin.into(), 0, None)
    }

    fn file(&mut self, data: Arc<[u8]>) -> usize {
        let address = (Arc::as_ptr(&data) as *const u8 as usize, data.len());
        if let Some(file) = self.seen.get(&address) {
            return *file;
        }
        let digest: [u8; 32] = Sha256::digest(&data).into();
        if let Some(file) = self.files.iter().position(|file| file.digest == digest) {
            return file;
        }
        self.seen.insert(address, self.files.len());
        self.files.push(SourceFile { data, digest });
        self.files.len() - 1
    }

    fn info(&mut self, file: usize, index: u32) -> Result<Arc<FaceInfo>> {
        if let Some(info) = self.infos.get(&(file, index)) {
            return Ok(info.clone());
        }
        let data = &self.files[file].data;
        Face::read_at(data, index as usize)?;
        let info = Arc::new(FaceInfo::read(data, index)?);
        if !info.embeddable {
            return Err(Error::invalid_argument(
                "pdf_font_embedding_restricted",
                format!(
                    "the licence of {} does not allow embedding it in a PDF",
                    info.label
                ),
            ));
        }
        self.infos.insert((file, index), info.clone());
        Ok(info)
    }

    pub(crate) fn use_glyph(&mut self, face: FaceRef, glyph: u16, text: &str) -> Result<Cid> {
        self.use_glyph_with_width(face, glyph, text, false)
    }

    pub(crate) fn use_zero_width_glyph(
        &mut self,
        face: FaceRef,
        glyph: u16,
        text: &str,
    ) -> Result<Option<Cid>> {
        if self.faces[face.0].info.outlines == Outlines::Cff {
            return Ok(None);
        }
        self.use_glyph_with_width(face, glyph, text, true).map(Some)
    }

    fn use_glyph_with_width(
        &mut self,
        face: FaceRef,
        glyph: u16,
        text: &str,
        zero_width: bool,
    ) -> Result<Cid> {
        let face = &mut self.faces[face.0];
        if glyph >= face.info.glyphs {
            return Err(Error::invalid_argument(
                "pdf_glyph_out_of_range",
                format!("{} has no glyph {glyph}", face.info.label),
            ));
        }
        let key = (glyph, zero_width);
        let known = face.cids.get(&key).and_then(|texts| {
            texts
                .iter()
                .find(|(drawn, _)| drawn == text)
                .map(|(_, cid)| *cid)
        });
        if let Some(cid) = known {
            return Ok(cid);
        }
        let cid = match face.info.outlines {
            Outlines::Cff => face.keep(glyph),
            Outlines::TrueType | Outlines::Cff2 => {
                let cid = Cid::try_from(face.glyphs.len() + 1).map_err(|_| {
                    Error::invalid_argument(
                        "pdf_font_too_many_glyphs",
                        format!("{} draws more than 65,535 distinct glyphs", face.info.label),
                    )
                })?;
                face.keep(glyph);
                cid
            }
        };
        let entry = face
            .glyphs
            .entry(cid)
            .or_insert_with(|| (glyph, text.to_string(), zero_width));
        if entry.1.is_empty() {
            entry.1.push_str(text);
        }
        face.cids
            .entry(key)
            .or_default()
            .push((text.to_string(), cid));
        Ok(cid)
    }

    pub(crate) fn use_shape(&mut self, shape: Shape, text: &str) -> (PdfFont, u8, f64) {
        let (font, code) = self.shapes.code(shape, text);
        (PdfFont::Shapes(font), code, shape.width())
    }

    pub(crate) fn named(
        &mut self,
        family: &str,
        bold: bool,
        italic: bool,
        face: &Arc<Face>,
        program: Option<(&[u8], u32)>,
    ) -> usize {
        if let Some(at) = self
            .named
            .iter()
            .position(|font| font.is(family, bold, italic))
        {
            return at;
        }
        let info = program.and_then(|(data, index)| FaceInfo::read(data, index).ok());
        let font = Unembedded::new(family, bold, italic, face.clone(), info);
        self.named.push(font);
        self.named.len() - 1
    }

    pub(crate) fn named_width(&self, font: usize, code: u8) -> f64 {
        self.named[font].width(code)
    }

    pub(crate) fn finish(self, writer: &mut Writer) -> Result<Vec<(String, Ref)>> {
        let mut out = Vec::new();
        for (index, face) in self.faces.iter().enumerate() {
            let data = &self.files[face.file].data;
            out.push((FaceRef(index).resource_name(), face.write(data, writer)?));
        }
        for font in 0..self.shapes.fonts() {
            let name = PdfFont::Shapes(font).resource_name();
            out.push((name, self.shapes.write(font, writer)?));
        }
        for (at, font) in self.named.iter().enumerate() {
            out.push((PdfFont::Named(at).resource_name(), font.write(writer)?));
        }
        Ok(out)
    }
}

impl Resource {
    fn write(&self, data: &[u8], writer: &mut Writer) -> Result<Ref> {
        let program = program::embed(
            data,
            self.index,
            &self.info,
            &self.instance.variation,
            &self.remapper,
        )?;
        let advances = Advances::read(&program)?;
        let cff = self.info.outlines == Outlines::Cff;
        let base_font = self.base_font();
        let type0 = writer.alloc()?;
        let cid_font = writer.alloc()?;
        let font_descriptor = writer.alloc()?;
        let file = writer.alloc()?;
        let to_unicode = writer.alloc()?;
        let mut file_dict = Dict::new();
        if cff {
            file_dict.set("Subtype", name("OpenType"));
        } else {
            file_dict.set("Length1", count(program.len())?);
        }
        writer.stream(file, file_dict, &program)?;
        let program = if cff { "FontFile3" } else { "FontFile2" };
        let dict = descriptor(&self.info, &self.instance, &base_font, SYMBOLIC).with(program, file);
        writer.dict(font_descriptor, dict)?;
        let mut cid_dict = Dict::new()
            .with("Type", name("Font"))
            .with(
                "Subtype",
                name(if cff { "CIDFontType0" } else { "CIDFontType2" }),
            )
            .with("BaseFont", name(&base_font))
            .with(
                "CIDSystemInfo",
                Dict::new()
                    .with("Registry", text("Adobe"))
                    .with("Ordering", text("Identity"))
                    .with("Supplement", 0_i64),
            )
            .with("FontDescriptor", font_descriptor)
            .with("W", self.widths(&advances));
        if !cff {
            let map = writer.alloc()?;
            writer.stream(map, Dict::new(), &self.cid_to_gid())?;
            cid_dict.set("CIDToGIDMap", map);
        }
        writer.dict(cid_font, cid_dict)?;
        let texts = self
            .glyphs
            .iter()
            .map(|(cid, (_, text, _))| (*cid, text.as_str()));
        writer.stream(to_unicode, Dict::new(), &to_unicode::cmap(texts, 2))?;
        let type0_name = if cff {
            format!("{base_font}-Identity-H")
        } else {
            base_font
        };
        writer.dict(
            type0,
            Dict::new()
                .with("Type", name("Font"))
                .with("Subtype", name("Type0"))
                .with("BaseFont", name(&type0_name))
                .with("Encoding", name("Identity-H"))
                .with("DescendantFonts", vec![Object::from(cid_font)])
                .with("ToUnicode", to_unicode),
        )?;
        Ok(type0)
    }

    fn keep(&mut self, glyph: u16) -> u16 {
        if self.info.subsettable {
            self.remapper.remap(glyph)
        } else {
            glyph
        }
    }

    fn embedded(&self, glyph: u16) -> u16 {
        if self.info.subsettable {
            self.remapper.get(glyph).unwrap_or(0)
        } else {
            glyph
        }
    }

    fn base_font(&self) -> String {
        if self.info.subsettable {
            format!("{}+{}", self.tag(), self.instance.postscript_name)
        } else {
            self.instance.postscript_name.clone()
        }
    }

    fn tag(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(self.instance.postscript_name.as_bytes());
        for (axis, value) in &self.instance.variation {
            hash.update(axis);
            hash.update(value.to_be_bytes());
        }
        for (cid, (glyph, _, _)) in &self.glyphs {
            hash.update(cid.to_be_bytes());
            hash.update(glyph.to_be_bytes());
        }
        hash.finalize()[..6]
            .iter()
            .map(|byte| char::from(b'A' + byte % 26))
            .collect()
    }

    fn widths(&self, advances: &Advances) -> Vec<Object> {
        let mut out = Vec::new();
        let mut run: Option<(Cid, Vec<Object>)> = None;
        for (cid, (glyph, _, zero_width)) in &self.glyphs {
            let width = Object::Real(if *zero_width {
                0.0
            } else {
                advances.width(self.embedded(*glyph))
            });
            match &mut run {
                Some((first, widths))
                    if usize::from(*first) + widths.len() == usize::from(*cid) =>
                {
                    widths.push(width);
                }
                _ => {
                    if let Some((first, widths)) = run.take() {
                        out.extend([Object::from(u32::from(first)), widths.into()]);
                    }
                    run = Some((*cid, vec![width]));
                }
            }
        }
        if let Some((first, widths)) = run {
            out.extend([Object::from(u32::from(first)), widths.into()]);
        }
        out
    }

    fn cid_to_gid(&self) -> Vec<u8> {
        let last = self.glyphs.keys().next_back().copied().unwrap_or(0);
        let mut map = vec![0; 2 * (usize::from(last) + 1)];
        for (cid, (glyph, _, _)) in &self.glyphs {
            let at = 2 * usize::from(*cid);
            map[at..at + 2].copy_from_slice(&self.embedded(*glyph).to_be_bytes());
        }
        map
    }
}

fn descriptor(info: &FaceInfo, instance: &Instance, base_font: &str, encoding: u32) -> Dict {
    let scale = |value: f64| (value * 1000.0 / info.units_per_em).round();
    let mut flags = encoding;
    if info.fixed_pitch {
        flags |= FIXED_PITCH;
    }
    if info.serif {
        flags |= SERIF;
    }
    if instance.italic {
        flags |= ITALIC;
    }
    let weight = f64::from(instance.weight);
    Dict::new()
        .with("Type", name("FontDescriptor"))
        .with("FontName", name(base_font))
        .with("Flags", flags)
        .with(
            "FontBBox",
            info.bbox.map(|v| Object::Real(scale(v))).to_vec(),
        )
        .with("ItalicAngle", instance.italic_angle)
        .with("Ascent", scale(info.ascent))
        .with("Descent", scale(info.descent))
        .with("CapHeight", scale(info.cap_height))
        .with("StemV", (10.0 + 0.244 * (weight - 50.0)).round().max(0.0))
        .with(
            "FontWeight",
            ((weight / 100.0).round() * 100.0).clamp(100.0, 900.0),
        )
}

const FIXED_PITCH: u32 = 1;
const SERIF: u32 = 1 << 1;
const SYMBOLIC: u32 = 1 << 2;
const NONSYMBOLIC: u32 = 1 << 5;
const ITALIC: u32 = 1 << 6;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_allocation_of_a_file_is_held() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/liberation/LiberationSerif-Regular.ttf"
        );
        let first: Arc<[u8]> = std::fs::read(path).unwrap().into();
        let mut fonts = FontResources::default();
        let face = fonts.add_face(first.clone(), 0, None).unwrap();
        for _ in 0..3 {
            let copy: Arc<[u8]> = first.to_vec().into();
            assert_eq!(fonts.add_face(copy, 0, None).unwrap(), face);
        }
        assert_eq!((fonts.files.len(), fonts.seen.len()), (1, 1));
        assert!(Arc::ptr_eq(&fonts.files[0].data, &first));
        assert_eq!(fonts.add_face(first, 0, None).unwrap(), face);
    }

    #[test]
    fn a_program_that_cannot_be_read_gives_a_named_font_estimated_metrics() {
        use crate::layout::fonts::{FontBook, FontKind};
        let arial = FontBook::default().face("Arial", false, false, FontKind::Sans);
        let mut fonts = FontResources::default();
        let at = fonts.named("Arial", false, false, &arial, Some((b"not a font", 0)));
        assert_eq!(fonts.named_width(at, b'a'), 556.0);
        let mut writer = Writer::new(1 << 20).unwrap();
        let written = fonts.finish(&mut writer).unwrap();
        assert_eq!(written[0].0, "N1");
        let body = String::from_utf8_lossy(writer.body()).into_owned();
        assert!(body.contains("/BaseFont /Arial"), "{body}");
        assert!(body.contains("/FontBBox [0 -212 1000 938]"), "{body}");
    }
}
