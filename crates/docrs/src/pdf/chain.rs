use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use super::font::{Shape, win_ansi};
use super::{PdfFontUse, PdfWarning};
use crate::layout::NumberFormat;
use crate::layout::fonts::{
    Face, FaceSource, FontBook, FontKind, blank_in_symbol_font, metric_alias_differs, style_name,
    symbol_encoded, symbol_font, unicode_symbol_font,
};
use crate::layout::ignorable::unmapped;
use crate::layout::model::{
    Appearance, Block, Ligature, Model, NoteId, NoteKind, NoteNumbering, Para, Piece, Restart,
    RunFace, read_as,
};
use crate::layout::symbols::meaning;
use crate::layout::variation::Style;
use crate::{Error, ErrorDetails, MissingFont, Result};

#[derive(Clone)]
pub(super) enum Draw {
    Face(Arc<Face>, char),
    Shape(Shape),
    Named(u8),
    StandIn,
}

#[derive(Clone)]
pub(super) struct Drawn {
    pub draw: Draw,
    pub text: String,
    warning: Option<Noted>,
}

impl Drawn {
    pub(super) fn warning(&self) -> Option<usize> {
        self.warning.as_ref().map(|noted| noted.at)
    }
}

#[derive(Clone)]
struct Noted {
    at: usize,
    item: Arc<str>,
}

struct Warning {
    code: &'static str,
    subject: &'static str,
    items: Vec<Arc<str>>,
    count: usize,
    painted_items: Vec<Arc<str>>,
    painted: usize,
    face: Option<Arc<str>>,
}

const MAX_ITEMS: usize = 5;

pub(super) struct Chain<'b> {
    book: &'b mut FontBook,
    allow_unembedded: bool,
    stand_in: bool,
    decided: HashMap<(u32, char, char, bool), Option<Drawn>>,
    missing: BTreeMap<(String, bool, bool), String>,
    restricted: BTreeSet<String>,
    no_glyph: BTreeSet<String>,
    warnings: Vec<Warning>,
    fonts: Vec<PdfFontUse>,
    mark_alphabets: HashMap<NoteKind, BTreeSet<char>>,
}

impl<'b> Chain<'b> {
    pub(super) fn new(book: &'b mut FontBook, allow_unembedded: bool, stand_in: bool) -> Self {
        Chain {
            book,
            allow_unembedded,
            stand_in,
            decided: HashMap::new(),
            missing: BTreeMap::new(),
            restricted: BTreeSet::new(),
            no_glyph: BTreeSet::new(),
            warnings: Vec::new(),
            fonts: Vec::new(),
            mark_alphabets: HashMap::new(),
        }
    }

    pub(super) fn check(&mut self, model: &Model) -> Result<()> {
        let formats = number_formats(model);
        each_drawn_para(model, &mut |para, _| {
            self.count_para(model, para);
            self.decide_fields(model, para, &formats);
        });
        self.count_line_boxes(model);
        each_drawn_para(model, &mut |para, _| self.count_empty_line(model, para));
        self.refusal(model).map_or(Ok(()), Err)
    }

    fn count_line_boxes(&mut self, model: &Model) {
        for run in &model.faces {
            if run.face.line_box_unmeasured() {
                let item = run.face.family.clone();
                let noted = self.warn("pdf_layout_feature_ignored", "East Asian line height", item);
                self.warnings[noted.at].count += 1;
            }
        }
    }

    fn count_empty_line(&mut self, model: &Model, para: &Para) {
        let run = &model.faces[para.mark_face as usize];
        let substitute = matches!(
            run.source,
            FaceSource::Fallback | FaceSource::Alias { tested: false }
        );
        if substitute && para.pieces.is_empty() && para.label.is_none() {
            let noted = self.warn("pdf_font_substituted", "font", substituted(run, ""));
            self.warnings[noted.at].count += 1;
        }
    }

    pub(super) fn count_para(&mut self, model: &Model, para: &Para) {
        each_char(para, &mut |g| match g.joined {
            Some(glyph) => self.count_joined(model, g.look, g.ch, g.label, glyph),
            None => self.count(model, g.look, g.ch, g.label),
        });
        for piece in &para.pieces {
            if let Piece::NoteRef { note, look, .. } = piece {
                self.count_mark(model, *note, *look);
            }
        }
    }

    fn decide_fields(&mut self, model: &Model, para: &Para, formats: &[NumberFormat]) {
        for (look, ch) in field_chars(para, formats).into_iter().flatten() {
            self.drawn(model, &model.looks[look as usize], ch, false);
        }
    }

    fn count_mark(&mut self, model: &Model, note: NoteId, look: u32) {
        let Some(shown) = model.notes.note(note).filter(|n| !n.custom) else {
            return;
        };
        let appearance = &model.looks[look as usize];
        for ch in alphabet_of(&mut self.mark_alphabets, model, note.kind).clone() {
            self.drawn(model, appearance, ch, false);
        }
        for ch in shown.mark.chars() {
            self.count(model, look, ch, false);
        }
    }

    pub(super) fn count(&mut self, model: &Model, look: u32, ch: char, label: bool) {
        if blank(model, look, ch) {
            return;
        }
        let look = &model.looks[look as usize];
        if let Some(noted) = self.drawn(model, look, ch, label).and_then(|d| d.warning) {
            self.warnings[noted.at].count += 1;
        }
    }

    fn count_joined(&mut self, model: &Model, look: u32, ch: char, label: bool, glyph: u16) {
        let look = &model.looks[look as usize];
        if let Some(noted) = self
            .joined(model, look, ch, label, glyph)
            .and_then(|d| d.warning)
        {
            self.warnings[noted.at].count += 1;
        }
    }

    fn joined(
        &mut self,
        model: &Model,
        look: &Appearance,
        ch: char,
        label: bool,
        glyph: u16,
    ) -> Option<Drawn> {
        let run = &model.faces[look.face(ch) as usize];
        if run.source == FaceSource::Substitute || !run.face.draws_glyph(glyph) {
            return self.drawn(model, look, ch, label);
        }
        let warning = self.own_face(run, ch);
        Some(self.face(run.face.clone(), ch, ch.to_string(), warning))
    }

    pub(super) fn paint(
        &mut self,
        model: &Model,
        look: &Appearance,
        ch: char,
        label: bool,
        joined: Option<u16>,
    ) -> Option<Drawn> {
        let drawn = match joined {
            Some(glyph) => self.joined(model, look, ch, label, glyph),
            None => self.drawn(model, look, ch, label),
        };
        if let Some(noted) = drawn.as_ref().and_then(|d| d.warning.as_ref()) {
            let warning = &mut self.warnings[noted.at];
            warning.painted += 1;
            quote(&mut warning.painted_items, &noted.item);
        }
        drawn
    }

    pub(super) fn paint_again(&mut self, warning: Option<usize>) {
        if let Some(at) = warning {
            self.warnings[at].painted += 1;
        }
    }

    pub(super) fn refusal(&self, model: &Model) -> Option<Error> {
        if !self.missing.is_empty() {
            let mut faces: BTreeMap<(String, bool, bool), bool> = BTreeMap::new();
            for ((_, bold, italic), family) in &self.missing {
                let face = (model.font_table.resolved(family), *bold, *italic);
                *faces.entry(face).or_default() |= self.restricted.contains(family);
            }
            let names: Vec<String> = faces
                .into_iter()
                .map(|((family, bold, italic), restricted)| {
                    let restricted = if restricted {
                        " (its licence does not allow embedding)"
                    } else {
                        ""
                    };
                    format!("{family} {}{restricted}", style_name(bold, italic))
                })
                .collect();
            let details = ErrorDetails {
                missing_fonts: self
                    .missing
                    .iter()
                    .map(|((name, bold, italic), family)| MissingFont {
                        family: name.clone(),
                        bold: *bold,
                        italic: *italic,
                        resolved: model.font_table.resolved(family),
                        candidates: model.font_table.candidates(name),
                    })
                    .collect(),
                ..ErrorDetails::default()
            };
            let message = format!(
                "no font program for {}; supply the font files",
                names.join(", ")
            );
            return Some(
                Error::unsupported("pdf_font_program_missing", message).with_details(details),
            );
        }
        let missing: Vec<&str> = self.no_glyph.iter().map(String::as_str).collect();
        (!missing.is_empty()).then(|| {
            Error::unsupported(
                "pdf_glyph_missing",
                format!("no font draws {}", missing.join(", ")),
            )
        })
    }

    pub(super) fn drawn(
        &mut self,
        model: &Model,
        look: &Appearance,
        ch: char,
        label: bool,
    ) -> Option<Drawn> {
        let index = look.face(ch);
        let drawn = look.caps.apply(ch, look.size).0;
        let key = (index, ch, drawn, label);
        if let Some(known) = self.decided.get(&key) {
            return known.clone();
        }
        let decision = self.decide(&model.faces[index as usize], drawn, ch, label);
        self.decided.insert(key, decision.clone());
        decision
    }

    fn decide(&mut self, run: &RunFace, drawn: char, ch: char, label: bool) -> Option<Drawn> {
        let face = &run.face;
        let drawn = if drawn == '\u{AD}' && symbol_encoded(&run.family) {
            drawn
        } else {
            face.shown_as(drawn)
        };
        let ch = if drawn == '-' { read_as(ch) } else { ch };
        let substitute = run.source == FaceSource::Substitute;
        if !substitute && face.draws(drawn) {
            let warning = self.own_face(run, drawn);
            let meant = symbol_font(&run.family).then(|| meaning(&run.family, drawn));
            let text = meant.flatten().unwrap_or(ch).to_string();
            return Some(self.face(face.clone(), drawn, text, warning));
        }
        if run.source == FaceSource::Symbols
            && let Some(shape) = Shape::fallback(drawn, face.advance(drawn), run.bold)
        {
            return Some(self.shape(run, shape, ch.to_string(), None));
        }
        if let Some(symbol) = self.symbol(run, drawn, ch, label) {
            return Some(symbol);
        }
        if let Some(code) = win_ansi(drawn).filter(|_| self.allow_unembedded) {
            let item = format!("{} {}", run.family, style_name(run.bold, run.italic));
            let warning = self.warn("pdf_font_not_embedded", "font", item);
            self.used(run, &run.family.clone(), "not_embedded", face);
            return Some(Drawn {
                draw: Draw::Named(code),
                text: ch.to_string(),
                warning: Some(warning),
            });
        }
        if self.stand_in {
            return Some(Drawn {
                draw: Draw::StandIn,
                text: ch.to_string(),
                warning: None,
            });
        }
        if !substitute && face.embeddable() {
            if let Some(shape) = Shape::of(drawn).filter(|shape| *shape != Shape::Ring) {
                let item = format!("U+{:04X} in {}", drawn as u32, run.family);
                let warning = self.warn("pdf_symbol_substituted", "symbol", item);
                return Some(self.shape(run, shape, ch.to_string(), Some(warning)));
            }
            self.no_glyph
                .insert(format!("U+{:04X} ({})", drawn as u32, run.family));
            return None;
        }
        if blank_in_symbol_font(drawn) {
            return Some(self.shape(run, Shape::Blank, ch.to_string(), None));
        }
        if run.restricted {
            self.restricted.insert(run.family.to_string());
        }
        self.missing
            .entry((run.name.to_string(), run.bold, run.italic))
            .or_insert_with(|| run.family.to_string());
        None
    }

    fn face(&self, face: Arc<Face>, drawn: char, text: String, warning: Option<Noted>) -> Drawn {
        Drawn {
            draw: Draw::Face(face, drawn),
            text,
            warning,
        }
    }

    fn own_face(&mut self, run: &RunFace, drawn: char) -> Option<Noted> {
        let face = &run.face;
        let style = style_name(run.bold, run.italic);
        let licence = if run.restricted {
            "its licence forbids embedding; "
        } else {
            ""
        };
        let substituted = || Some(("pdf_font_substituted", "font", substituted(run, licence)));
        let (source, warning) = match run.source {
            FaceSource::Document => ("document", None),
            FaceSource::Supplied => ("supplied", None),
            FaceSource::Alias { tested } if tested && !run.restricted => {
                let item = format!(
                    "{} {style} (drawn in {}, whose U+{:04X} is another width than Word's)",
                    run.family, face.family, drawn as u32
                );
                let differs = metric_alias_differs(&run.family, drawn);
                (
                    "alias",
                    differs.then_some(("pdf_font_substituted", "font", item)),
                )
            }
            FaceSource::Alias { .. } => ("alias", substituted()),
            FaceSource::Fallback => ("fallback", substituted()),
            FaceSource::Glyph => {
                let item = format!(
                    "U+{:04X} ({}, drawn in {})",
                    drawn as u32, run.family, face.family
                );
                ("glyph_fallback", Some(("pdf_glyph_missing", "glyph", item)))
            }
            FaceSource::Symbols => ("symbols", None),
            FaceSource::Measured | FaceSource::Substitute => ("measured", None),
        };
        let warning = warning.or_else(|| {
            let from = style_name(face.bold, face.italic);
            let item = format!("{} {style} ({licence}drawn from {from})", run.family);
            run.style_missing
                .then_some(("pdf_font_substituted", "style", item))
        });
        self.used(run, &face.family, source, face);
        if let Some((code, subject, item)) = warning {
            return Some(self.warn(code, subject, item));
        }
        run.upright_from_italic().then(|| {
            let drawn = format!("{} {}", face.family, style_name(face.bold, face.italic));
            let item = format!("{} {style} (drawn in {drawn})", run.family);
            self.note(super::UPRIGHT_FROM_ITALIC, "style", item)
        })
    }

    fn symbol(&mut self, run: &RunFace, drawn: char, ch: char, label: bool) -> Option<Drawn> {
        let meant = meaning(&run.family, drawn);
        let text = meant.map_or_else(|| ch.to_string(), String::from);
        if let Some(shape) = own_shape(run, drawn, label) {
            let measured_elsewhere =
                run.source == FaceSource::Substitute && !unicode_symbol_font(&run.family);
            let warning = measured_elsewhere
                .then(|| self.warn("pdf_font_substituted", "font", substituted(run, "")));
            return Some(self.shape(run, shape, text, warning));
        }
        if !courier_bullet(run, drawn, label) && !symbol_font(&run.family) {
            return None;
        }
        let style = Style::of(run.bold, run.italic);
        if unicode_symbol_font(&run.family) {
            let face = self.book.declared_drawing(style, FontKind::Sans, drawn)?;
            let item = format!(
                "{} {} (drawn in {})",
                run.family,
                style_name(run.bold, run.italic),
                face.family
            );
            let warning = Some(self.warn("pdf_font_substituted", "font", item));
            self.used(run, &face.family, "fallback", &face);
            return Some(self.face(face, drawn, text, warning));
        }
        let item = format!("U+{:04X} in {}", drawn as u32, run.family);
        let warning = Some(self.warn("pdf_symbol_substituted", "symbol", item));
        let face = meant.and_then(|m| {
            let face = self.book.declared_drawing(style, FontKind::Serif, m)?;
            Some((face, m))
        });
        if let Some((face, m)) = face {
            self.used(run, &face.family, "symbol_fallback", &face);
            return Some(self.face(face, m, text, warning));
        }
        Some(self.shape(run, Shape::Unknown, text, warning))
    }

    fn shape(
        &mut self,
        run: &RunFace,
        shape: Shape,
        text: String,
        warning: Option<Noted>,
    ) -> Drawn {
        let selected = (run.source == FaceSource::Symbols).then(|| run.face.family.clone());
        let synthesized = matches!(shape, Shape::Fallback { bold: true, .. });
        let entry = PdfFontUse {
            requested_family: run.family.to_string(),
            bold: run.bold,
            italic: run.italic,
            selected_bold: selected.is_some() && run.face.bold && !synthesized,
            selected_italic: selected.is_some() && run.face.italic,
            selected_family: selected,
            source: "symbols",
            synthesized,
        };
        if !self.fonts.contains(&entry) {
            self.fonts.push(entry);
        }
        Drawn {
            draw: Draw::Shape(shape),
            text,
            warning,
        }
    }

    fn used(&mut self, run: &RunFace, selected: &str, source: &'static str, face: &Face) {
        let entry = PdfFontUse {
            requested_family: run.family.to_string(),
            bold: run.bold,
            italic: run.italic,
            selected_family: Some(selected.to_string()),
            selected_bold: face.bold,
            selected_italic: face.italic,
            source,
            synthesized: face.file().is_some()
                && ((run.bold && !face.bold) || (run.italic && !face.italic)),
        };
        if !self.fonts.contains(&entry) {
            self.fonts.push(entry);
        }
    }

    fn warn(&mut self, code: &'static str, subject: &'static str, item: String) -> Noted {
        self.entry(code, subject, item, false)
    }

    fn note(&mut self, code: &'static str, subject: &'static str, item: String) -> Noted {
        self.entry(code, subject, item, true)
    }

    fn entry(
        &mut self,
        code: &'static str,
        subject: &'static str,
        item: String,
        per_face: bool,
    ) -> Noted {
        let item: Arc<str> = item.into();
        let face = per_face.then(|| item.clone());
        let at = match self
            .warnings
            .iter()
            .position(|w| w.code == code && w.subject == subject && w.face == face)
        {
            Some(at) => at,
            None => {
                self.warnings.push(Warning {
                    code,
                    subject,
                    items: Vec::new(),
                    count: 0,
                    painted_items: Vec::new(),
                    painted: 0,
                    face,
                });
                self.warnings.len() - 1
            }
        };
        quote(&mut self.warnings[at].items, &item);
        Noted { at, item }
    }

    pub(super) fn report(&self) -> (Vec<PdfWarning>, Vec<PdfFontUse>) {
        let warnings = self.warnings_counting(false, |w| (w.count, &w.items));
        (warnings, self.fonts.clone())
    }

    pub(super) fn notes(&self) -> Vec<PdfWarning> {
        self.warnings_counting(true, |w| match w.count {
            0 => (w.painted, &w.painted_items),
            count => (count, &w.items),
        })
    }

    pub(super) fn painted_only(&self) -> Vec<PdfWarning> {
        self.warnings_counting(false, |w| {
            let painted = if w.count == 0 { w.painted } else { 0 };
            (painted, &w.painted_items)
        })
    }

    fn warnings_counting(
        &self,
        notes: bool,
        counted: impl Fn(&Warning) -> (usize, &[Arc<str>]),
    ) -> Vec<PdfWarning> {
        self.warnings
            .iter()
            .filter(|w| w.face.is_some() == notes)
            .filter_map(|w| {
                let (count, items) = counted(w);
                (count > 0).then(|| PdfWarning {
                    code: w.code,
                    subject: w.subject,
                    message: format!("{}: {}", super::description(w.code), items.join("; ")),
                    locations: Vec::new(),
                    count,
                })
            })
            .collect()
    }
}

fn quote(items: &mut Vec<Arc<str>>, item: &Arc<str>) {
    if items.len() < MAX_ITEMS && !items.contains(item) {
        items.push(item.clone());
    }
}

fn substituted(run: &RunFace, licence: &str) -> String {
    let style = style_name(run.bold, run.italic);
    let face = &run.face.family;
    format!("{} {style} ({licence}drawn in {face})", run.family)
}

pub(super) fn number_formats(model: &Model) -> Vec<NumberFormat> {
    model.sections.iter().map(|s| s.number_format).collect()
}

pub(super) fn field_chars(para: &Para, formats: &[NumberFormat]) -> Vec<Vec<(u32, char)>> {
    para.fields
        .iter()
        .map(|field| {
            let chars = field.value_chars(formats).into_iter();
            chars
                .filter_map(|ch| match field.pen.piece(ch) {
                    Piece::Char { look, .. } => Some((look, ch)),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

pub(super) fn alphabet_of<'a>(
    known: &'a mut HashMap<NoteKind, BTreeSet<char>>,
    model: &Model,
    kind: NoteKind,
) -> &'a BTreeSet<char> {
    known
        .entry(kind)
        .or_insert_with(|| mark_alphabet(model, kind))
}

pub(super) fn own_shape(run: &RunFace, drawn: char, label: bool) -> Option<Shape> {
    let courier = courier_bullet(run, drawn, label);
    let no_program = run.source == FaceSource::Substitute || unicode_symbol_font(&run.family);
    if no_program && blank_in_symbol_font(drawn) {
        return Some(Shape::Blank);
    }
    if !courier && !symbol_font(&run.family) {
        return None;
    }
    if unicode_symbol_font(&run.family)
        && !matches!(drawn, '\u{2610}'..='\u{2612}')
        && let Some(shape) = Shape::fallback(drawn, run.face.advance(drawn), run.bold)
    {
        return Some(shape);
    }
    meaning(&run.family, drawn)
        .and_then(Shape::of)
        .filter(|shape| courier || *shape != Shape::Ring)
}

pub(super) fn needs_no_program(run: &RunFace, drawn: char, label: bool) -> bool {
    let cascaded = || {
        run.source == FaceSource::Symbols
            && Shape::fallback(drawn, run.face.advance(drawn), run.bold).is_some()
    };
    blank_in_symbol_font(drawn) || own_shape(run, drawn, label).is_some() || cascaded()
}

fn courier_bullet(run: &RunFace, drawn: char, label: bool) -> bool {
    label && matches!(drawn, 'o' | '\u{25E6}') && run.family.eq_ignore_ascii_case("courier new")
}

const MARK_RUN: u32 = 1000;

fn mark_alphabet(model: &Model, kind: NoteKind) -> BTreeSet<char> {
    let count = (model.notes.story(kind).notes.len() as u32).min(MARK_RUN - 1);
    let numberings = model.sections.iter().map(|s| s.notes.get(kind));
    let mut alphabet = BTreeSet::new();
    for (numbering, from) in mark_runs(numberings) {
        for number in from..=from.saturating_add(count) {
            alphabet.extend(numbering.mark(number).chars());
        }
    }
    alphabet
}

fn mark_runs<'a>(
    numberings: impl Iterator<Item = &'a NoteNumbering>,
) -> Vec<(&'a NoteNumbering, u32)> {
    let mut runs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut carried: Option<u32> = None;
    for numbering in numberings {
        let mut run = |from: u32| {
            if seen.insert((&*numbering.format, from)) {
                runs.push((numbering, from));
            }
        };
        let from = match (numbering.restart, carried) {
            (Restart::Continuous, Some(from)) => from,
            (Restart::Page, Some(from)) => {
                run(from);
                numbering.start
            }
            _ => numbering.start,
        };
        run(from);
        carried = Some(from);
    }
    runs
}

fn each_para(blocks: &[Block], visit: &mut dyn FnMut(&Para)) {
    for block in blocks {
        match block {
            Block::Para(para) => visit(para),
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    each_para(&cell.blocks, visit);
                }
            }
        }
    }
}

pub(super) fn each_drawn_para(model: &Model, f: &mut dyn FnMut(&Para, bool)) {
    let mut referenced: HashSet<NoteId> = HashSet::new();
    for (story, blocks) in model.texts().filter(|(story, _)| model.shows(*story)) {
        let sure = model.shows_first(story);
        each_para(blocks, &mut |para| {
            referenced.extend(note_refs(para));
            f(para, sure);
        });
    }
    for kind in [NoteKind::Footnote, NoteKind::Endnote] {
        let story = model.notes.story(kind);
        let mut shown = false;
        for (index, note) in story.notes.iter().enumerate() {
            if referenced.contains(&NoteId {
                kind,
                index: index as u32,
            }) {
                each_para(&note.blocks, &mut |para| f(para, true));
                shown = true;
            }
        }
        if shown {
            each_para(&story.separator, &mut |para| f(para, true));
            each_para(&story.continuation, &mut |para| f(para, false));
        }
    }
}

fn note_refs(para: &Para) -> impl Iterator<Item = NoteId> + '_ {
    para.pieces.iter().filter_map(|piece| match piece {
        Piece::NoteRef { note, .. } => Some(*note),
        _ => None,
    })
}

#[derive(Clone, Copy)]
pub(super) struct Glyph {
    pub(super) look: u32,
    pub(super) ch: char,
    pub(super) label: bool,
    pub(super) sure: bool,
    pub(super) joined: Option<u16>,
}

pub(super) fn blank(model: &Model, look: u32, ch: char) -> bool {
    let look = &model.looks[look as usize];
    unmapped(&model.faces[look.face(ch) as usize].face, ch)
}

pub(super) fn each_char(para: &Para, f: &mut dyn FnMut(Glyph)) {
    let glyph = |look: &u32, ch: char, label: bool, sure: bool| Glyph {
        look: *look,
        ch,
        label,
        sure,
        joined: None,
    };
    for piece in para.label.iter().flat_map(|label| &label.pieces) {
        if let Piece::Char { ch, look, .. } = piece {
            f(glyph(look, *ch, true, true));
        }
    }
    let mut in_joined = false;
    for piece in &para.pieces {
        in_joined = match piece {
            Piece::Char {
                ligature: Ligature::Joined(_),
                ..
            } => true,
            Piece::Char {
                ligature: Ligature::Tail,
                ..
            } => in_joined,
            _ => false,
        };
        match piece {
            Piece::Char {
                ligature: Ligature::Tail,
                ..
            } if in_joined => {}
            Piece::Char {
                ch,
                look,
                ligature: Ligature::Joined(joined),
                ..
            } => f(Glyph {
                joined: Some(*joined),
                ..glyph(look, *ch, false, true)
            }),
            Piece::Char { ch, look, .. } => f(glyph(look, *ch, false, true)),
            Piece::SoftHyphen { look, .. } => f(glyph(look, '-', false, false)),
            Piece::Tab { look, .. } => {
                for ch in para.tabs.iter().filter_map(|tab| tab.leader.char()) {
                    f(glyph(look, ch, false, false));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::model::NotePosition;

    #[test]
    fn marks_run_from_the_number_continuous_numbering_carries() {
        let numbering = |format: &str, start: u32, restart: Restart| NoteNumbering {
            format: format.into(),
            start,
            restart,
            position: NotePosition::PageBottom,
        };
        let sections = [
            numbering("decimal", 50, Restart::Continuous),
            numbering("lowerRoman", 1, Restart::Continuous),
            numbering("upperLetter", 5, Restart::Section),
            numbering("decimal", 7, Restart::Page),
            numbering("decimal", 1, Restart::Continuous),
        ];
        let runs: Vec<(&str, u32)> = mark_runs(sections.iter())
            .into_iter()
            .map(|(numbering, from)| (&*numbering.format, from))
            .collect();
        assert_eq!(
            runs,
            [
                ("decimal", 50),
                ("lowerRoman", 50),
                ("upperLetter", 5),
                ("decimal", 5),
                ("decimal", 7),
            ]
        );
    }
}
