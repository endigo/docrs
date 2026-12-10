use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use super::chain::{self, Chain, Draw, Drawn};
use super::decorate::{self, Span};
use super::font::colour::{Colours, Glyph as ColourGlyph};
use super::font::{FaceRef, FontResources, PdfFont, Shape};
use super::picture::{Pictures, Rect, clip_to, inline_rect};
use super::places::{Painted, Places};
use super::table::Cap;
use super::writer::{Ref, Writer, write_hex, write_name, write_number};
use super::{PdfLimits, check_page};
use crate::layout::anchor::{Framed, Placer, is_furniture};
use crate::layout::bitmaps::Bitmaps;
use crate::layout::flow::{Line, PageStart, ParaBox, Point, RowSlice, Sink};
use crate::layout::fonts::{Face, FontFile, Ttf, joined_glyph};
use crate::layout::gsub::{JOINED, LIGATURE};
use crate::layout::mark_characters;
use crate::layout::model::Table;
use crate::layout::model::{
    self, Appearance, Ligature, LineSpacing, Model, NoteId, Para, Piece, Rgb, TabKind,
};
use crate::layout::strokes::{Stroke, drawn_strokes};
use crate::txn::Txn;
use crate::{Error, Result};

const SYNTHETIC_STROKE: f64 = 1.0 / 32.3;
const SYNTHETIC_HEIGHT: f64 = 0.98;
const SYNTHETIC_SHEAR: f64 = 87.0 / 256.0;

pub(super) struct Page {
    pub size: (f64, f64),
    pub contents: Ref,
}

pub(super) struct Painter<'m, 't, 'c, 'b> {
    model: &'m Model,
    txn: &'t Txn<'t>,
    chain: &'c mut Chain<'b>,
    pub writer: Writer,
    pub fonts: FontResources,
    faces: HashMap<usize, FaceRef>,
    programs: HashMap<usize, Arc<[u8]>>,
    twins: HashMap<usize, FaceRef>,
    glyph_pictures: Vec<GlyphPicture>,
    glyph_picture_at: HashMap<(usize, u16), usize>,
    pub colours: Colours,
    pub pictures: Pictures,
    pub pages: Vec<Page>,
    pub places: Places,
    page: Option<PageStart>,
    cells: [Vec<u8>; 2],
    strokes: [Vec<Stroke>; 2],
    fills: [Vec<u8>; 2],
    content: Vec<u8>,
    body_at: Option<usize>,
    placer: Placer,
    state: TextState,
    max_pages: u32,
    drawn: u64,
    max_drawn: u64,
    stand_in: Option<Arc<Face>>,
    note_marks: HashMap<NoteId, String>,
    text_box: Option<OpenTextBox>,
    last_glyph: Option<LastGlyph>,
}

struct LastGlyph {
    key: (u32, char, bool),
    warning: Option<usize>,
    glyphed: Glyphed,
}

#[derive(Clone)]
struct Glyphed {
    font: PdfFont,
    code: u16,
    advance: f64,
    synthetic: (bool, bool),
    picture: Option<usize>,
    invisible: bool,
    actual: Option<String>,
}

struct PaintedGlyph {
    glyphs: Vec<Glyphed>,
    ligated: bool,
    warning: Option<usize>,
}

impl Glyphed {
    fn text(font: PdfFont, code: u16, advance: f64, synthetic: (bool, bool)) -> Glyphed {
        Glyphed {
            font,
            code,
            advance,
            synthetic,
            picture: None,
            invisible: false,
            actual: None,
        }
    }

    fn copy_tail(font: PdfFont, code: u16, synthetic: (bool, bool), invisible: bool) -> Glyphed {
        Glyphed {
            invisible,
            actual: Some(String::new()),
            ..Self::text(font, code, 0.0, synthetic)
        }
    }
}

struct GlyphPicture {
    name: String,
    left: f64,
    bottom: f64,
    width: f64,
    height: f64,
}

struct OpenTextBox {
    outer: Vec<u8>,
    frame: Vec<u8>,
    fills: Vec<u8>,
    state: TextState,
    fill: Option<Rgb>,
    behind: bool,
    order: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct TextState {
    fill: [u8; 3],
    scale: f64,
    stroke: Option<f64>,
}

const PAGE_START: TextState = TextState {
    fill: [0, 0, 0],
    scale: 1.0,
    stroke: None,
};

struct Glyph {
    code: u16,
    x: f64,
    advance: f64,
    picture: Option<usize>,
    invisible: bool,
    actual: Option<String>,
}

#[derive(Clone)]
struct Mark {
    ch: char,
    look: u32,
    x: f64,
    label: bool,
    ligature: Ligature,
    joined: String,
}

const MAX_CONTENT_RATIO: u64 = 16;

const BAR_WIDTH: f64 = 0.24;

const SEPARATOR_STEP: f64 = 0.24;

struct Run<'a> {
    font: PdfFont,
    look: &'a Appearance,
    size: f64,
    synthetic: (bool, bool),
    glyphs: Vec<Glyph>,
}

impl<'m, 't, 'c, 'b> Painter<'m, 't, 'c, 'b> {
    pub(super) fn new(
        model: &'m Model,
        txn: &'t Txn<'t>,
        chain: &'c mut Chain<'b>,
        limits: &PdfLimits,
        places: Places,
        stand_in: Option<Arc<Face>>,
    ) -> Result<Self> {
        Ok(Painter {
            model,
            txn,
            chain,
            writer: Writer::new(limits.max_output_bytes)?,
            fonts: FontResources::default(),
            faces: HashMap::new(),
            programs: HashMap::new(),
            twins: HashMap::new(),
            glyph_pictures: Vec::new(),
            glyph_picture_at: HashMap::new(),
            colours: Colours::default(),
            pictures: Pictures::new(*limits),
            pages: Vec::new(),
            places,
            page: None,
            cells: Default::default(),
            fills: Default::default(),
            content: Vec::new(),
            body_at: None,
            placer: Placer::default(),
            strokes: Default::default(),
            state: PAGE_START,
            max_pages: limits.max_pages,
            drawn: 0,
            max_drawn: limits.max_output_bytes.saturating_mul(MAX_CONTENT_RATIO),
            stand_in,
            note_marks: HashMap::new(),
            text_box: None,
            last_glyph: None,
        })
    }

    pub(super) fn close_page(&mut self) -> Result<()> {
        let Some(page) = self.page.take() else {
            return Ok(());
        };
        let geometry = self.geometry(&page);
        let size = (geometry.width, geometry.height);
        let content = std::mem::take(&mut self.content);
        let (furniture, body) = content.split_at(self.body_at.take().unwrap_or(content.len()));
        let [body_cells, furniture_cells] = std::mem::take(&mut self.cells);
        let [body_strokes, furniture_strokes] = std::mem::take(&mut self.strokes);
        let [body_fills, furniture_fills] = std::mem::take(&mut self.fills);
        let mut under = furniture_cells;
        under.extend_from_slice(&furniture_fills);
        under.extend_from_slice(furniture);
        let mut text = body_cells;
        text.extend_from_slice(&body_fills);
        text.extend_from_slice(body);
        let taken = self.drawn + self.pictures.layered() as u64;
        let cap = |other: &[u8]| Cap {
            max: self.max_drawn,
            taken: taken + other.len() as u64,
        };
        super::table::borders(&mut under, furniture_strokes, size.1, cap(&text))?;
        super::table::borders(&mut text, body_strokes, size.1, cap(&under))?;
        let stream = self.pictures.page_stream(&under, &text);
        self.drawn += stream.len() as u64;
        self.check_drawn()?;
        let contents = super::page_content(&mut self.writer, &stream)?;
        self.pages.push(Page { size, contents });
        Ok(())
    }

    fn geometry(&self, page: &PageStart) -> model::Page {
        self.model.sections[page.section].page.on(page.odd)
    }

    fn objects(
        &mut self,
        pieces: &[Piece],
        origins: &[f64],
        left: f64,
        baseline: f64,
        clip: Option<(f64, f64)>,
    ) -> Result<()> {
        let height = self.page_height()?;
        let width = self.page_width()?;
        for (piece, x) in pieces.iter().zip(origins) {
            if let Piece::Object { object, .. } = piece {
                let object = &self.model.objects[*object as usize];
                let rect = inline_rect(object, left + x, baseline);
                let clipped = clip.filter(|(_, tall)| rect.height > *tall);
                if let Some((top, tall)) = clipped {
                    let band = Rect {
                        x: 0.0,
                        y: top,
                        width,
                        height: tall,
                    };
                    self.content.extend_from_slice(b"q\n");
                    clip_to(&mut self.content, band, height)?;
                }
                self.pictures.draw(
                    &mut self.writer,
                    self.txn,
                    object,
                    rect,
                    height,
                    &mut self.content,
                )?;
                if clipped.is_some() {
                    self.content.extend_from_slice(b"Q\n");
                }
            }
        }
        Ok(())
    }

    fn anchors(&mut self, at: Point, para: &Para, line: &Line, origins: &[f64]) -> Result<()> {
        let Some(page) = self.page else {
            return Err(no_page());
        };
        let geometry = self.geometry(&page);
        let placed = self
            .placer
            .line(&geometry, page.odd, self.model, at, para, line, origins);
        for placed in &placed {
            let object = &self.model.objects[placed.anchor.object as usize];
            self.pictures
                .anchored(&mut self.writer, self.txn, object, placed, geometry.height)?;
        }
        Ok(())
    }

    fn page_width(&self) -> Result<f64> {
        let page = self.page.as_ref().ok_or_else(no_page)?;
        Ok(self.geometry(page).width)
    }

    fn page_height(&self) -> Result<f64> {
        let page = self.page.as_ref().ok_or_else(no_page)?;
        Ok(self.geometry(page).height)
    }

    fn drawing(&self, index: u32) -> &Arc<Face> {
        let face = &self.model.faces[index as usize].face;
        match &self.stand_in {
            Some(stand_in) if face.file().is_none() => stand_in,
            _ => face,
        }
    }

    fn face(&mut self, face: &Arc<Face>) -> Result<FaceRef> {
        let key = Arc::as_ptr(face) as usize;
        if let Some(known) = self.faces.get(&key) {
            return Ok(*known);
        }
        let file = face.file().ok_or_else(|| {
            Error::internal(
                "pdf_font_unchecked",
                "a face without a program reached the painter",
            )
        })?;
        let data = self.program(file, &face.family)?;
        let resource = self.fonts.add_face(data, file.index(), face.instance())?;
        self.faces.insert(key, resource);
        Ok(resource)
    }

    fn glyph(&mut self, mark: &Mark, copy: &mut CopyPosition) -> Result<Vec<Glyphed>> {
        let key = (mark.look, mark.ch, mark.label);
        let cacheable = mark.joined.is_empty() && copy.prefix.is_empty();
        if cacheable && let Some(last) = self.last_glyph.as_ref().filter(|last| last.key == key) {
            self.chain.paint_again(last.warning);
            return Ok(vec![last.glyphed.clone()]);
        }
        let painted = self.painted(mark, Text::Joined(&mark.joined), copy)?;
        if cacheable && painted.glyphs.len() == 1 && painted.glyphs[0].actual.is_none() {
            self.last_glyph = Some(LastGlyph {
                key,
                warning: painted.warning,
                glyphed: painted.glyphs[0].clone(),
            });
        }
        Ok(painted.glyphs)
    }

    fn painted(
        &mut self,
        mark: &Mark,
        text: Text<'_>,
        copy: &mut CopyPosition,
    ) -> Result<PaintedGlyph> {
        let model = self.model;
        let look = &model.looks[mark.look as usize];
        let ch = mark.ch;
        let joined = match text {
            Text::Ligature(key, _) => joined_glyph(key),
            Text::Joined(_) => None,
        };
        let drawn = match self.chain.paint(model, look, ch, mark.label, joined) {
            Some(drawn) => drawn,
            None => {
                return Err(self.chain.refusal(model).unwrap_or_else(|| {
                    Error::internal(
                        "pdf_font_unchecked",
                        "an undrawable character reached the painter",
                    )
                }));
            }
        };
        let warning = drawn.warning();
        let (glyphs, ligated) = self.drawn_glyph(look, ch, drawn, text, copy)?;
        Ok(PaintedGlyph {
            glyphs,
            ligated,
            warning,
        })
    }

    fn drawn_glyph(
        &mut self,
        look: &Appearance,
        ch: char,
        drawn: Drawn,
        text: Text<'_>,
        copy: &mut CopyPosition,
    ) -> Result<(Vec<Glyphed>, bool)> {
        let tagged_space = ch == ' ' && !copy.prefix.is_empty();
        let (face, shown) = match drawn.draw {
            Draw::Face(ref face, shown) => (face.clone(), shown),
            Draw::StandIn => {
                let stand_in = self.stand_in.clone().ok_or_else(|| {
                    Error::internal("pdf_font_unchecked", "no stand-in to draw with")
                })?;
                let shown = stand_in.shown_as(look.caps.apply(ch, look.size).0);
                let shown = if stand_in.glyph(shown).is_some() {
                    shown
                } else {
                    ' '
                };
                (stand_in, shown)
            }
            Draw::Shape(shape) => {
                let copy = copy.text(text.of(&drawn));
                let bold = matches!(shape, Shape::Fallback { bold: true, .. });
                let (font, code, advance) = self.fonts.use_shape(shape, &copy.head);
                let mut out = vec![Glyphed {
                    actual: copy.actual,
                    ..Glyphed::text(font, u16::from(code), advance, (bold, false))
                }];
                if let Some(tail) = copy.tail {
                    out.push(self.zero_shape(&tail));
                }
                return Ok((out, false));
            }
            Draw::Named(code) => {
                let run = &self.model.faces[look.face(ch) as usize];
                let program = run.face.file().and_then(|file| {
                    let data = self.program(file, &run.face.family).ok()?;
                    Some((data, file.index()))
                });
                let program = program.as_ref().map(|(data, index)| (&data[..], *index));
                let at = self
                    .fonts
                    .named(&run.family, run.bold, run.italic, &run.face, program);
                let advance = self.fonts.named_width(at, code);
                let copy = copy.text(text.of(&drawn));
                if tagged_space {
                    return Ok((vec![self.tagged_space(copy, advance)], false));
                }
                let mut out = vec![Glyphed {
                    actual: copy.actual,
                    ..Glyphed::text(PdfFont::Named(at), u16::from(code), advance, (false, false))
                }];
                if let Some(tail) = copy.tail {
                    out.push(self.zero_shape(&tail));
                }
                return Ok((out, false));
            }
        };
        let ligated = match text {
            Text::Ligature(key, text) => face.ligature_glyph(key).map(|glyph| (key, text, glyph)),
            Text::Joined(_) => None,
        };
        let (glyph, text, advance) = match ligated {
            Some((key, text, glyph)) => (glyph, Cow::Borrowed(text), face.key_advance(key)),
            None => (
                face.glyph(shown).unwrap_or(0),
                text.of(&drawn),
                face.advance(shown),
            ),
        };
        let copy = copy.text(text);
        let width = advance * 1000.0;
        if tagged_space {
            return Ok((vec![self.tagged_space(copy, width)], false));
        }
        if let Some(bitmaps) = face.bitmaps().filter(|bitmaps| bitmaps.has(glyph)) {
            let picture = self.glyph_picture(&face, bitmaps, glyph)?;
            let twin = self.blank_twin(&face)?;
            let cid = self.fonts.use_glyph(twin, glyph, &copy.head)?;
            let mut out = vec![Glyphed {
                picture: Some(picture),
                actual: copy.actual,
                ..Glyphed::text(
                    PdfFont::Embedded(twin),
                    cid,
                    advance * 1000.0,
                    (false, false),
                )
            }];
            if let Some(tail) = copy.tail {
                out.push(self.zero_glyph(twin, glyph, &tail, (false, false), false)?);
            }
            return Ok((out, ligated.is_some()));
        }
        let font = self.face(&face)?;
        let italic = look.italic && !face.italic;
        let out = if let Some(layers) = face.layers(glyph) {
            let cap = self.content_cap();
            let (colour_font, code) = self.colours.use_glyph(
                &mut self.writer,
                &mut self.fonts,
                ColourGlyph {
                    face: font,
                    glyph,
                    width,
                    layers,
                },
                &copy.head,
                cap,
            )?;
            let mut out = vec![Glyphed {
                actual: copy.actual,
                ..Glyphed::text(colour_font, code, width, (false, italic))
            }];
            if let Some(tail) = copy.tail {
                let (colour_font, code) = self.colours.use_zero_width(
                    &mut self.writer,
                    &mut self.fonts,
                    font,
                    &tail,
                    cap,
                )?;
                out.push(Glyphed::copy_tail(
                    colour_font,
                    code,
                    (false, italic),
                    false,
                ));
            }
            out
        } else {
            let synthetic = (look.bold && !face.bold, italic);
            let cid = self.fonts.use_glyph(font, glyph, &copy.head)?;
            let mut out = vec![Glyphed {
                actual: copy.actual,
                ..Glyphed::text(PdfFont::Embedded(font), cid, width, synthetic)
            }];
            if let Some(tail) = copy.tail {
                out.push(self.zero_glyph(font, glyph, &tail, synthetic, true)?);
            }
            out
        };
        Ok((out, ligated.is_some()))
    }

    fn tagged_space(&mut self, copy: CopyText<'_>, width: f64) -> Glyphed {
        let (font, code, advance) = self
            .fonts
            .use_shape(Shape::Space(width.round() as u32), &copy.head);
        Glyphed {
            actual: copy.actual,
            ..Glyphed::text(font, u16::from(code), advance, (false, false))
        }
    }

    fn zero_shape(&mut self, text: &str) -> Glyphed {
        let (font, code, _) = self.fonts.use_shape(Shape::Zero, text);
        Glyphed::copy_tail(font, u16::from(code), (false, false), false)
    }

    fn zero_glyph(
        &mut self,
        font: FaceRef,
        glyph: u16,
        text: &str,
        synthetic: (bool, bool),
        invisible: bool,
    ) -> Result<Glyphed> {
        Ok(match self.fonts.use_zero_width_glyph(font, glyph, text)? {
            Some(cid) => Glyphed::copy_tail(PdfFont::Embedded(font), cid, synthetic, invisible),
            None => self.zero_shape(text),
        })
    }

    fn blank_twin(&mut self, face: &Face) -> Result<FaceRef> {
        let file = bitmap_file(face)?;
        let key = file as *const FontFile as usize;
        if let Some(twin) = self.twins.get(&key) {
            return Ok(*twin);
        }
        let data = self.program(file, &face.family)?;
        let twin = self.fonts.add_blank_twin(&data, file.index())?;
        self.twins.insert(key, twin);
        Ok(twin)
    }

    fn glyph_picture(&mut self, face: &Face, bitmaps: &Bitmaps, glyph: u16) -> Result<usize> {
        let file = bitmap_file(face)?;
        let key = (file as *const FontFile as usize, glyph);
        if let Some(at) = self.glyph_picture_at.get(&key) {
            return Ok(*at);
        }
        let data = self.program(file, &face.family)?;
        let label = format!("glyph {glyph} of {}", face.family);
        let picture = Ttf::face(&data, file.index())
            .ok()
            .and_then(|ttf| bitmaps.picture(&ttf, glyph))
            .ok_or_else(|| {
                Error::malformed(
                    "pdf_image_malformed",
                    format!("the picture of {label} cannot be read"),
                )
            })?;
        let name = self.pictures.glyph(&mut self.writer, &label, picture.png)?;
        self.glyph_pictures.push(GlyphPicture {
            name,
            left: picture.left,
            bottom: picture.bottom,
            width: picture.width,
            height: picture.height,
        });
        let at = self.glyph_pictures.len() - 1;
        self.glyph_picture_at.insert(key, at);
        Ok(at)
    }

    fn glyphs(
        &mut self,
        marks: &[Option<Mark>],
        at: usize,
        copy: &mut CopyPosition,
    ) -> Result<(Vec<(Glyphed, f64)>, usize)> {
        let Some(mark) = &marks[at] else {
            return Ok((Vec::new(), 1));
        };
        let look = &self.model.looks[mark.look as usize];
        let em = look.size * look.scale / 1000.0;
        let key = match mark.ligature {
            Ligature::Head(index) => LIGATURE + u32::from(index),
            Ligature::Joined(glyph) => JOINED + u32::from(glyph),
            _ => {
                copy.followed_by_space = marks.get(at + 1).is_some_and(space_mark);
                let items = self.glyph(mark, copy)?;
                return Ok((place_glyphs(items, mark.x, em), 1));
            }
        };
        let tails: Vec<char> = marks[at + 1..]
            .iter()
            .map_while(|tail| {
                tail.as_ref()
                    .filter(|t| t.ligature == Ligature::Tail)
                    .map(|t| t.ch)
            })
            .collect();
        let text: String = std::iter::once(mark.ch)
            .chain(tails.iter().copied())
            .collect();
        copy.followed_by_space = marks.get(at + 1 + tails.len()).is_some_and(space_mark);
        let painted = self.painted(mark, Text::Ligature(key, &text), copy)?;
        let mut x = mark.x;
        let mut out = Vec::with_capacity(painted.glyphs.len());
        for item in painted.glyphs {
            let advance = item.advance * em;
            out.push((item, x));
            x += advance;
        }
        if !painted.ligated {
            for &ch in &tails {
                let tail = Mark {
                    ch,
                    joined: String::new(),
                    ..mark.clone()
                };
                for item in self.glyph(&tail, copy)? {
                    let advance = item.advance * em;
                    out.push((item, x));
                    x += advance;
                }
            }
        }
        Ok((out, 1 + tails.len()))
    }

    fn program(&mut self, file: &FontFile, family: &str) -> Result<Arc<[u8]>> {
        if let Some(bytes) = file.bytes() {
            return Ok(bytes.clone());
        }
        let key = file as *const FontFile as usize;
        if let Some(data) = self.programs.get(&key) {
            return Ok(data.clone());
        }
        let data: Arc<[u8]> = file
            .read(self.txn)
            .ok_or_else(|| {
                Error::malformed(
                    "pdf_embedded_font_unreadable",
                    format!("the embedded font of {family} cannot be read"),
                )
            })?
            .into();
        self.programs.insert(key, data.clone());
        Ok(data)
    }

    fn runs(&mut self, marks: &[Option<Mark>]) -> Result<Vec<Run<'m>>> {
        let model = self.model;
        let mut runs: Vec<Run<'m>> = Vec::new();
        let mut open = false;
        let mut at = 0;
        let mut copy = CopyPosition::default();
        while at < marks.len() {
            let (glyphs, taken) = self.glyphs(marks, at, &mut copy)?;
            let mark = &marks[at];
            at += taken;
            let Some(Mark { ch, look, .. }) = *mark else {
                open = false;
                continue;
            };
            let look = &model.looks[look as usize];
            let size = look.caps.apply(ch, look.size).1;
            for (glyphed, x) in glyphs {
                let Glyphed {
                    font,
                    code,
                    advance,
                    synthetic,
                    picture,
                    invisible,
                    actual,
                } = glyphed;
                let glyph = Glyph {
                    code,
                    x,
                    advance,
                    picture,
                    invisible,
                    actual,
                };
                match runs.last_mut() {
                    Some(run)
                        if open
                            && run.font == font
                            && std::ptr::eq(run.look, look)
                            && run.size == size
                            && run.synthetic == synthetic =>
                    {
                        run.glyphs.push(glyph);
                    }
                    _ => runs.push(Run {
                        font,
                        look,
                        size,
                        synthetic,
                        glyphs: vec![glyph],
                    }),
                }
                open = true;
            }
        }
        Ok(runs)
    }

    fn bars(&mut self, at: Point, para: &Para, line: &Line) -> Result<()> {
        let height = self.page_height()?;
        let after = if line.ends(para) {
            para.after_spacing()
        } else {
            0.0
        };
        for stop in para.tabs.iter().filter(|stop| stop.kind == TabKind::Bar) {
            let x = at.x + stop.pos + BAR_WIDTH / 2.0;
            let out = &mut self.content;
            out.extend_from_slice(b"q 0 0 0 RG ");
            write_number(out, BAR_WIDTH)?;
            out.extend_from_slice(b" w ");
            for (y, operator) in [(at.y, "m"), (at.y + line.height + after, "l")] {
                write_number(out, x)?;
                out.push(b' ');
                write_number(out, height - y)?;
                out.push(b' ');
                out.extend_from_slice(operator.as_bytes());
                out.push(b' ');
            }
            out.extend_from_slice(b"S Q\n");
        }
        Ok(())
    }

    fn separators(&mut self, at: Point, para: &Para, line: &Line, origins: &[f64]) -> Result<()> {
        let height = self.page_height()?;
        let first = line.pieces.start as usize;
        for (index, (piece, x)) in line_pieces(para, line).iter().zip(origins).enumerate() {
            let Piece::Separator { look, .. } = piece else {
                continue;
            };
            let Some(rule) = line
                .rules
                .iter()
                .find(|rule| rule.piece as usize == first + index)
            else {
                continue;
            };
            let length = rule.to - rule.from;
            let x = if rule.full { rule.from } else { *x };
            let look = &self.model.looks[*look as usize];
            let face = &self.model.faces[look.face('-') as usize].face;
            let strikeout = face.strikeout();
            let steps = (strikeout.thickness * look.size / SEPARATOR_STEP).round();
            let thickness = steps.max(1.0) * SEPARATOR_STEP;
            let above = (strikeout.offset + strikeout.thickness / 2.0) * look.size + look.rise;
            let top = at.y + line.baseline - above;
            let out = &mut self.content;
            out.extend_from_slice(b"q ");
            decorate::colour(out, decorate::ink(look.colour, look, para.shade))?;
            out.extend_from_slice(b"rg ");
            for value in [at.x + x, height - top - thickness, length, thickness] {
                write_number(out, value)?;
                out.push(b' ');
            }
            out.extend_from_slice(b"re f Q\n");
        }
        Ok(())
    }

    fn check_drawn(&self) -> Result<()> {
        self.content_cap().check(self.content.len())
    }

    fn content_cap(&self) -> Cap {
        let layers: usize = self.cells.iter().chain(&self.fills).map(Vec::len).sum();
        let other = layers + self.pictures.layered();
        Cap {
            max: self.max_drawn,
            taken: self.drawn + other as u64,
        }
    }

    fn spans(
        &self,
        pieces: &[Piece],
        origins: &[f64],
        left: f64,
        tab_end: impl Fn(usize) -> Option<f64>,
    ) -> Vec<Span<'m>> {
        let model = self.model;
        let look_of = |piece: &Piece| match piece {
            Piece::Char { look, .. } | Piece::Tab { look, .. } => {
                Some(&model.looks[*look as usize])
            }
            _ => None,
        };
        if !pieces.iter().filter_map(look_of).any(decorate::decorated) {
            return Vec::new();
        }
        let visible = pieces.iter().rposition(|piece| match piece {
            Piece::Char { ch, .. } => *ch != ' ',
            Piece::Tab { .. } | Piece::Object { .. } | Piece::NoteRef { .. } => true,
            Piece::LineBreak { .. }
            | Piece::PageBreak
            | Piece::SoftHyphen { .. }
            | Piece::Separator { .. } => false,
        });
        let mut spans = Vec::new();
        for (at, (piece, x)) in pieces.iter().zip(origins).enumerate() {
            let (look, face, end, blank) = match piece {
                Piece::Char {
                    ch, look, width, ..
                } => {
                    let look = &model.looks[*look as usize];
                    (look, look.face(*ch), x + width, ch.is_whitespace())
                }
                Piece::Tab { look, .. } => {
                    let look = &model.looks[*look as usize];
                    (look, look.ascii, tab_end(at).unwrap_or(*x), true)
                }
                _ => continue,
            };
            let to = origins.get(at + 1).copied().unwrap_or(end);
            spans.push(Span {
                look,
                face: self.drawing(face).clone(),
                from: left + x,
                to: left + to,
                blank,
                trailing: visible.is_none_or(|last| at > last),
            });
        }
        spans
    }

    fn line_spans(&self, left: f64, para: &Para, line: &Line) -> Vec<Span<'m>> {
        let (origins, label_origins) = line.origins(para);
        let mut spans = Vec::new();
        if let Some(label) = para.label.as_ref().filter(|_| line.label.is_some()) {
            spans = self.spans(&label.pieces, &label_origins, left, |_| None);
        }
        let first = line.pieces.start as usize;
        spans.extend(self.spans(&line.drawn(para), &origins, left, |at| {
            let tab = line
                .tabs
                .iter()
                .find(|tab| tab.piece as usize == first + at);
            tab.map(|tab| tab.to)
        }));
        spans
    }

    fn under(&self, para: &Para) -> Option<Rgb> {
        para.shade
            .or_else(|| self.text_box.as_ref().and_then(|open| open.fill))
    }

    fn draw(&mut self, run: &Run, baseline: f64, under: Option<Rgb>) -> Result<()> {
        let height = self.page_height()?;
        let look = run.look;
        let state = TextState {
            fill: decorate::ink(look.colour, look, under),
            scale: look.scale,
            stroke: run.synthetic.0.then_some(run.size * SYNTHETIC_STROKE),
        };
        let out = &mut self.content;
        if state.fill != self.state.fill {
            decorate::colour(out, state.fill)?;
            out.extend_from_slice(b"rg\n");
        }
        if let Some(width) = state.stroke.filter(|_| state != self.state) {
            decorate::colour(out, state.fill)?;
            out.extend_from_slice(b"RG ");
            write_number(out, width)?;
            out.extend_from_slice(b" w\n");
        }
        out.extend_from_slice(b"BT ");
        write_name(out, &run.font.resource_name())?;
        out.push(b' ');
        write_number(out, run.size)?;
        out.extend_from_slice(b" Tf ");
        if state.scale != self.state.scale {
            write_number(out, state.scale * 100.0)?;
            out.extend_from_slice(b" Tz ");
        }
        if state.stroke.is_some() != self.state.stroke.is_some() {
            out.extend_from_slice(if state.stroke.is_some() {
                b"2 Tr "
            } else {
                b"0 Tr "
            });
        }
        let first = run.glyphs.first().map_or(0.0, |glyph| glyph.x);
        let shear = if run.synthetic.1 {
            SYNTHETIC_SHEAR
        } else {
            0.0
        };
        let vertical = if run.synthetic.0 {
            SYNTHETIC_HEIGHT
        } else {
            1.0
        };
        let y = height - baseline + look.rise;
        for value in [1.0, 0.0, shear, vertical, first, y] {
            write_number(out, value)?;
            out.push(b' ');
        }
        out.extend_from_slice(b"Tm ");
        let normal_tr: &[u8] = if state.stroke.is_some() {
            b"2 Tr "
        } else {
            b"0 Tr "
        };
        draw_glyphs(
            out,
            &run.glyphs,
            run.size * state.scale,
            run.font.code_bytes(),
            normal_tr,
        )?;
        out.extend_from_slice(b"ET\n");
        self.state = state;
        for glyph in &run.glyphs {
            if let Some(at) = glyph.picture {
                self.glyph_picture_drawn(at, glyph.x, y, run.size, state.scale)?;
            }
        }
        Ok(())
    }

    fn glyph_picture_drawn(
        &mut self,
        at: usize,
        x: f64,
        y: f64,
        size: f64,
        scale: f64,
    ) -> Result<()> {
        let picture = &self.glyph_pictures[at];
        let out = &mut self.content;
        out.extend_from_slice(b"q ");
        let (width, height) = (picture.width * size * scale, picture.height * size);
        let (left, bottom) = (x + picture.left * size * scale, y + picture.bottom * size);
        for value in [width, 0.0, 0.0, height, left, bottom] {
            write_number(out, value)?;
            out.push(b' ');
        }
        out.extend_from_slice(b"cm ");
        write_name(out, &picture.name)?;
        out.extend_from_slice(b" Do Q\n");
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Text<'a> {
    Joined(&'a str),
    Ligature(u32, &'a str),
}

impl Text<'_> {
    fn of(self, drawn: &Drawn) -> Cow<'_, str> {
        match self {
            Text::Joined(joined) if !joined.is_empty() => Cow::Owned(drawn.text.clone() + joined),
            _ => Cow::Borrowed(&drawn.text),
        }
    }
}

const MIN_SHIFT: f64 = 0.01;

fn space_mark(mark: &Option<Mark>) -> bool {
    matches!(
        mark,
        Some(Mark {
            ch: ' ',
            ligature: Ligature::None,
            ..
        })
    )
}

#[derive(Default)]
struct CopyPosition {
    prefix: String,
    followed_by_space: bool,
}

struct CopyText<'a> {
    head: Cow<'a, str>,
    tail: Option<String>,
    actual: Option<String>,
}

impl CopyPosition {
    fn text<'a>(&mut self, original: Cow<'a, str>) -> CopyText<'a> {
        let selector = |ch| matches!(ch, '\u{FE0E}' | '\u{FE0F}');
        let mut changed = original.contains(selector) || !self.prefix.is_empty();
        let mut head = if changed {
            let mut mapped = std::mem::take(&mut self.prefix);
            mapped.extend(original.chars().filter(|ch| !selector(*ch)));
            Cow::Owned(mapped)
        } else {
            original.clone()
        };
        let mut tail = None;
        if head.ends_with('\u{E007F}')
            && let Some(at) = head.find(|ch| matches!(ch, '\u{E0020}'..='\u{E007F}'))
            && at > 0
        {
            let mut tags = head.to_mut().split_off(at);
            changed = true;
            if self.followed_by_space {
                self.prefix = tags;
            } else {
                // pdf.js skips format-only glyphs and removes NUL from clipboard text.
                tags.push('\0');
                tail = Some(tags);
            }
        } else if head.ends_with('\u{200D}') {
            changed = true;
            head.to_mut().push('\0');
        }
        let actual = changed.then(|| original.into_owned());
        CopyText { head, tail, actual }
    }
}

fn place_glyphs(items: Vec<Glyphed>, mut x: f64, em: f64) -> Vec<(Glyphed, f64)> {
    items
        .into_iter()
        .map(|item| {
            let at = x;
            x += item.advance * em;
            (item, at)
        })
        .collect()
}

fn draw_glyphs(
    out: &mut Vec<u8>,
    glyphs: &[Glyph],
    em: f64,
    bytes: usize,
    normal_tr: &[u8],
) -> Result<()> {
    let mut pen = glyphs.first().map_or(0.0, |glyph| glyph.x);
    let mut hidden = false;
    let mut at = 0;
    while at < glyphs.len() {
        let invisible = glyphs[at].invisible;
        let actual = glyphs[at].actual.as_deref();
        let end = if actual.is_some() {
            at + 1
        } else {
            glyphs[at + 1..]
                .iter()
                .position(|g| g.invisible != invisible || g.actual.is_some())
                .map_or(glyphs.len(), |n| at + 1 + n)
        };
        if invisible != hidden {
            out.extend_from_slice(if invisible { b"3 Tr " } else { normal_tr });
            hidden = invisible;
        }
        if let Some(actual) = actual {
            let mut utf16 = vec![0xFE, 0xFF];
            utf16.extend(actual.encode_utf16().flat_map(u16::to_be_bytes));
            out.extend_from_slice(b"/Span <</ActualText ");
            write_hex(out, &utf16);
            out.extend_from_slice(b">> BDC ");
        }
        pen = tj(out, &glyphs[at..end], pen, em, bytes)?;
        out.extend_from_slice(b" TJ ");
        if actual.is_some() {
            out.extend_from_slice(b"EMC ");
        }
        at = end;
    }
    if hidden {
        out.extend_from_slice(normal_tr);
    }
    Ok(())
}

fn tj(out: &mut Vec<u8>, glyphs: &[Glyph], mut pen: f64, em: f64, bytes: usize) -> Result<f64> {
    out.push(b'[');
    let mut codes = Vec::new();
    for glyph in glyphs {
        let shift = round((pen - glyph.x) * 1000.0 / em);
        if shift.abs() >= MIN_SHIFT {
            if !codes.is_empty() {
                write_hex(out, &codes);
                codes.clear();
            }
            write_number(out, shift)?;
            pen -= shift * em / 1000.0;
        }
        codes.extend_from_slice(&glyph.code.to_be_bytes()[2 - bytes..]);
        pen += round(glyph.advance) * em / 1000.0;
    }
    if !codes.is_empty() {
        write_hex(out, &codes);
    }
    out.push(b']');
    Ok(pen)
}

fn bitmap_file(face: &Face) -> Result<&FontFile> {
    face.file()
        .ok_or_else(|| Error::internal("pdf_font_unchecked", "a bitmap glyph without a font file"))
}

fn no_page() -> Error {
    Error::internal("pdf_no_page", "a line before the first page")
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

impl Sink for Painter<'_, '_, '_, '_> {
    fn page(&mut self, page: &PageStart) -> Result<()> {
        self.close_page()?;
        let observed = self.pages.len() as u64 + 1;
        if observed > u64::from(self.max_pages) {
            return Err(Error::limit(
                "max_pdf_pages",
                u64::from(self.max_pages),
                observed,
            ));
        }
        let geometry = self.geometry(page);
        check_page(geometry.width, geometry.height)?;
        if self.pages.is_empty() {
            self.places
                .first_page(geometry.left, geometry.height - geometry.top);
        }
        self.page = Some(*page);
        self.placer.new_page();
        self.state = PAGE_START;
        Ok(())
    }

    fn note(&mut self, note: NoteId, mark: &str) -> Result<()> {
        self.note_marks.insert(note, mark.to_string());
        Ok(())
    }

    fn note_unplaced(&mut self, note: NoteId) -> Result<()> {
        Err(Error::unsupported(
            super::FOOTNOTE_LAYOUT_UNSUPPORTED,
            format!(
                "footnote {} holds a table that would go on to the next page",
                note.index + 1
            ),
        ))
    }

    fn lines_moved(&mut self, by: f64) -> Result<()> {
        self.placer.lines_moved(by);
        Ok(())
    }

    fn margin_from(&mut self, top: f64) -> Result<()> {
        self.placer.margin_from(top);
        Ok(())
    }

    fn line(&mut self, at: Point, para: &Para, line: &Line) -> Result<()> {
        let marks = marks(self.model, &self.note_marks, at.x, para, line);
        let runs = self.runs(&marks)?;
        let spans = self.line_spans(at.x, para, line);
        let height = self.page_height()?;
        let width = self.page_width()?;
        let baseline = at.y + line.baseline;
        if !is_furniture(para.story) && self.body_at.is_none() {
            self.body_at = Some(self.content.len());
        }
        let (below_top, tall) = filled(para, line);
        decorate::backgrounds(&mut self.content, &spans, height, at.y + below_top, tall)?;
        let under = self.under(para);
        for run in &runs {
            self.draw(run, baseline, under)?;
        }
        let cap = self.content_cap();
        let from_bottom = height - baseline;
        let out = &mut self.content;
        decorate::decorations(out, &spans, width, from_bottom, under, cap)?;
        self.bars(at, para, line)?;
        let painted = Painted {
            page: self.pages.len(),
            height,
            at,
            para,
            line,
        };
        self.places.line(self.model, &painted);
        self.check_drawn()?;
        let (origins, _) = line.origins(para);
        self.separators(at, para, line, &origins)?;
        let clip = matches!(para.line, LineSpacing::Exact(_)).then_some((at.y, line.height));
        self.objects(line_pieces(para, line), &origins, at.x, baseline, clip)?;
        self.anchors(at, para, line, &origins)?;
        self.check_drawn()
    }

    fn row(&mut self, origin: Point, table: &Table, row: usize, slice: &RowSlice) -> Result<()> {
        let height = self.page_height()?;
        let layer = usize::from(is_furniture(table.story));
        super::table::fills(&mut self.cells[layer], origin, (table, row), slice, height)?;
        self.strokes[layer].extend(drawn_strokes(origin, table, row, slice));
        self.check_drawn()
    }

    fn para_box(&mut self, boxed: &ParaBox) -> Result<()> {
        let height = self.page_height()?;
        let layer = usize::from(is_furniture(boxed.story));
        let fills = match &mut self.text_box {
            Some(open) => &mut open.fills,
            None => &mut self.fills[layer],
        };
        super::boxes::fill(fills, boxed, height)?;
        super::boxes::lines(&mut self.content, boxed, height)?;
        self.check_drawn()
    }

    fn text_box(&mut self, framed: &Framed) -> Result<()> {
        let mut frame = Vec::new();
        super::boxes::open_text_box(&mut frame, framed, self.page_height()?)?;
        self.text_box = Some(OpenTextBox {
            outer: std::mem::take(&mut self.content),
            frame,
            fills: Vec::new(),
            state: std::mem::replace(&mut self.state, PAGE_START),
            fill: framed.frame.fill,
            behind: framed.behind,
            order: framed.order,
        });
        Ok(())
    }

    fn text_box_end(&mut self) -> Result<()> {
        let open = self.text_box.take().ok_or_else(|| {
            Error::internal("pdf_text_box_unopened", "a text box ended before it began")
        })?;
        let text = std::mem::replace(&mut self.content, open.outer);
        let content = [open.frame, open.fills, text, b"Q\n".to_vec()].concat();
        self.state = open.state;
        self.pictures.text_box(open.behind, open.order, content);
        self.check_drawn()
    }
}

fn line_pieces<'p>(para: &'p Para, line: &Line) -> &'p [Piece] {
    para.pieces
        .get(line.pieces.start as usize..line.pieces.end as usize)
        .unwrap_or_default()
}

fn marks(
    model: &Model,
    note_marks: &HashMap<NoteId, String>,
    left: f64,
    para: &Para,
    line: &Line,
) -> Vec<Option<Mark>> {
    let (origins, label_origins) = line.origins(para);
    let mut leaders = line.leaders(para, model, left).into_iter().peekable();
    let blank = |piece: &Piece| {
        matches!(piece, Piece::Char { ch, look, ligature, .. }
            if *ligature != Ligature::Tail && chain::blank(model, *look, *ch))
    };
    let char_mark = |piece: &Piece, x: f64, label: bool| match piece {
        Piece::Char {
            ch, look, ligature, ..
        } => Some(Mark {
            ch: *ch,
            look: *look,
            x: left + x,
            label,
            ligature: *ligature,
            joined: String::new(),
        }),
        _ => None,
    };
    let mut out = Vec::new();
    if let Some(label) = para.label.as_ref().filter(|_| line.label.is_some()) {
        out.extend(
            label
                .pieces
                .iter()
                .zip(&label_origins)
                .filter(|(p, _)| !blank(p))
                .map(|(p, x)| char_mark(p, *x, true)),
        );
        out.push(None);
    }
    let first = line.pieces.start;
    let pieces = line.drawn(para);
    for (at, (piece, x)) in pieces.iter().zip(&origins).enumerate() {
        match piece {
            Piece::SoftHyphen { .. } => {}
            Piece::Char { ch, ligature, .. }
                if joiner(*ch)
                    && *ligature != Ligature::Tail
                    && matches!(out.last(), Some(Some(_))) =>
            {
                if let Some(Some(mark)) = out.last_mut() {
                    mark.joined.push(*ch);
                }
            }
            piece if blank(piece) => {}
            Piece::NoteRef {
                note, width, look, ..
            } => {
                let mark = note_marks.get(note).map_or("", String::as_str);
                out.extend(mark_characters(mark, *width, left + x).map(|(ch, x)| {
                    Some(Mark {
                        ch,
                        look: *look,
                        x,
                        label: false,
                        ligature: Ligature::None,
                        joined: String::new(),
                    })
                }));
            }
            _ => out.push(char_mark(piece, *x, false)),
        }
        let piece = first + at as u32;
        let Some(leader) = leaders.next_if(|leader| leader.piece == piece) else {
            continue;
        };
        out.extend(leader.origins.iter().map(|x| {
            Some(Mark {
                ch: leader.ch,
                look: leader.look,
                x: *x,
                label: false,
                ligature: Ligature::None,
                joined: String::new(),
            })
        }));
        out.push(None);
    }
    out
}

fn joiner(ch: char) -> bool {
    matches!(
        ch,
        '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{E0020}'..='\u{E007F}'
    )
}

fn filled(para: &Para, line: &Line) -> (f64, f64) {
    let bottom = match para.line {
        LineSpacing::Exact(_) => line.height,
        _ => line.height.min(line.baseline + line.below),
    };
    (line.lead, bottom - line.lead)
}
