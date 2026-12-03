//! How each character is drawn, decided once for the check before painting
//! and the painter alike: in the face that measured it when that face has
//! the glyph in a program the PDF may embed; else in the next face of the
//! chain, the built-in symbol font, a font referenced by name
//! (`allow_unembedded`), or not at all (a refusal naming what is missing).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use super::font::{Shape, win_ansi};
use super::{PdfFontUse, PdfWarning};
use crate::layout::NumberFormat;
use crate::layout::fonts::{
    Face, FaceSource, FontBook, FontKind, blank_in_symbol_font, metric_alias_differs,
    symbol_encoded, symbol_font, unicode_symbol_font,
};
use crate::layout::model::{
    Appearance, Block, Model, NoteId, NoteKind, NoteNumbering, Para, Piece, Restart, RunFace,
    read_as,
};
use crate::layout::symbols::meaning;
use crate::layout::variation::Style;
use crate::{Error, ErrorDetails, MissingFont, Result};

#[derive(Clone)]
pub(super) enum Draw {
    /// The glyph of the character from the face's program.
    Face(Arc<Face>, char),
    Shape(Shape),
    /// Referenced by name, at this `WinAnsiEncoding` code.
    Named(u8),
    /// The tests' stand-in face.
    StandIn,
}

#[derive(Clone)]
pub(super) struct Drawn {
    pub draw: Draw,
    /// The text it extracts as.
    pub text: String,
    /// For each character drawn so.
    warning: Option<Noted>,
}

impl Drawn {
    /// Into the warnings, the one each character drawn so earns.
    pub(super) fn warning(&self) -> Option<usize> {
        self.warning.as_ref().map(|noted| noted.at)
    }
}

/// A warning a character earns, and what its message quotes for it.
#[derive(Clone)]
struct Noted {
    /// Into the warnings.
    at: usize,
    item: Arc<str>,
}

struct Warning {
    code: &'static str,
    subject: &'static str,
    items: Vec<Arc<str>>,
    count: usize,
    /// The items of what the painter drew, which a warning only painting
    /// earned quotes.
    painted_items: Vec<Arc<str>>,
    /// Glyphs the painter drew so.
    painted: usize,
}

/// Items quoted in a warning's message.
const MAX_ITEMS: usize = 5;

pub(super) struct Chain<'b> {
    book: &'b mut FontBook,
    allow_unembedded: bool,
    stand_in: bool,
    /// By face index, character, the character drawn, and label.
    decided: HashMap<(u32, char, char, bool), Option<Drawn>>,
    /// By name and style, the family it is drawn under.
    missing: BTreeMap<(String, bool, bool), String>,
    restricted: BTreeSet<String>,
    no_glyph: BTreeSet<String>,
    warnings: Vec<Warning>,
    fonts: Vec<PdfFontUse>,
    /// By kind of note, every character a mark of that kind can show.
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

    /// Decides every character of the body, the headers and footers some
    /// page shows and the notes, marks and page field values included,
    /// counting what the report states; refuses a family and style without
    /// a program, naming every one (`pdf_font_program_missing`), and a
    /// character nothing draws (`pdf_glyph_missing`).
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

    /// Every face layout measured, as an empty line takes its height too.
    fn count_line_boxes(&mut self, model: &Model) {
        for run in &model.faces {
            if run.face.line_box_unmeasured() {
                let item = run.face.family.clone();
                let noted = self.warn("pdf_layout_feature_ignored", "East Asian line height", item);
                self.warnings[noted.at].count += 1;
            }
        }
    }

    /// An empty paragraph is as tall as its mark's face, which draws no
    /// character to report a substitute by.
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

    /// Decides the characters of `para`: its label, its text and its tab
    /// leaders. Paragraphs outside the body are checked through this too.
    pub(super) fn count_para(&mut self, model: &Model, para: &Para) {
        each_char(para, &mut |g| self.count(model, g.look, g.ch, g.label));
        for piece in &para.pieces {
            if let Piece::NoteRef { note, look, .. } = piece {
                self.count_mark(model, *note, *look);
            }
        }
    }

    /// Decides every character `para`'s live fields can show, in the face
    /// the layout writes it in, since pagination writes their values. Only
    /// painting counts what they show.
    fn decide_fields(&mut self, model: &Model, para: &Para, formats: &[NumberFormat]) {
        for (look, ch) in field_chars(para, formats).into_iter().flatten() {
            self.drawn(model, &model.looks[look as usize], ch, false);
        }
    }

    /// Decides every character a mark of `note`'s kind can show, since
    /// pagination numbers the marks; counts those of the mark layout
    /// measures.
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

    /// Decides `ch` in look `look`, counting its warning.
    pub(super) fn count(&mut self, model: &Model, look: u32, ch: char, label: bool) {
        let look = &model.looks[look as usize];
        if let Some(noted) = self.drawn(model, look, ch, label).and_then(|d| d.warning) {
            self.warnings[noted.at].count += 1;
        }
    }

    /// [`Self::drawn`] for a glyph the painter draws.
    pub(super) fn paint(
        &mut self,
        model: &Model,
        look: &Appearance,
        ch: char,
        label: bool,
    ) -> Option<Drawn> {
        let drawn = self.drawn(model, look, ch, label);
        if let Some(noted) = drawn.as_ref().and_then(|d| d.warning.as_ref()) {
            let warning = &mut self.warnings[noted.at];
            warning.painted += 1;
            quote(&mut warning.painted_items, &noted.item);
        }
        drawn
    }

    /// Counts a glyph [`Self::paint`] gave, with `warning`, drawn again.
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

    /// How `ch` in `look` is drawn; `None` when nothing draws it.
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
        // A substitute is not a symbol font; the run's code stays its own.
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
            // A space inks nothing, so it needs no program.
            return Some(self.shape(run, Shape::Blank, ch.to_string(), None));
        }
        if run.restricted {
            self.restricted.insert(run.family.clone());
        }
        self.missing
            .entry((run.name.clone(), run.bold, run.italic))
            .or_insert_with(|| run.family.clone());
        None
    }

    fn face(&self, face: Arc<Face>, drawn: char, text: String, warning: Option<Noted>) -> Drawn {
        Drawn {
            draw: Draw::Face(face, drawn),
            text,
            warning,
        }
    }

    /// What drawing in the run's own face states.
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
        warning.map(|(code, subject, item)| self.warn(code, subject, item))
    }

    /// A character of a symbol font drawn without its program, a bullet in
    /// Courier New the converter writes, or a space with no font: the
    /// built-in font draws the converter's own shapes; another symbol is
    /// drawn as what it stands for by a declared fallback, else as a box
    /// (`pdf_symbol_substituted`).
    /// MS Gothic's other text takes a declared fallback, else nothing here.
    fn symbol(&mut self, run: &RunFace, drawn: char, ch: char, label: bool) -> Option<Drawn> {
        let meant = meaning(&run.family, drawn);
        let text = meant.map_or_else(|| ch.to_string(), String::from);
        if let Some(shape) = own_shape(run, drawn, label) {
            // Word sets the space in the family's own width.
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
            // Layout gives the body's characters such a face; this is for
            // what it does not measure one by one, as a tab's leader.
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
        // A fallback symbol is measured in the face of Word's cascade.
        let selected = (run.source == FaceSource::Symbols).then(|| run.face.family.clone());
        let entry = PdfFontUse {
            requested_family: run.family.clone(),
            bold: run.bold,
            italic: run.italic,
            selected_family: selected,
            source: "symbols",
            synthesized: matches!(shape, Shape::Fallback { bold: true, .. }),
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
            requested_family: run.family.clone(),
            bold: run.bold,
            italic: run.italic,
            selected_family: Some(selected.to_string()),
            source,
            synthesized: face.file().is_some()
                && ((run.bold && !face.bold) || (run.italic && !face.italic)),
        };
        if !self.fonts.contains(&entry) {
            self.fonts.push(entry);
        }
    }

    fn warn(&mut self, code: &'static str, subject: &'static str, item: String) -> Noted {
        let at = match self
            .warnings
            .iter()
            .position(|w| w.code == code && w.subject == subject)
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
                });
                self.warnings.len() - 1
            }
        };
        let item: Arc<str> = item.into();
        quote(&mut self.warnings[at].items, &item);
        Noted { at, item }
    }

    /// The warnings and the fonts drawn with.
    pub(super) fn report(&self) -> (Vec<PdfWarning>, Vec<PdfFontUse>) {
        let warnings = self.warnings_counting(|w| (w.count, &w.items));
        (warnings, self.fonts.clone())
    }

    /// The warnings only painting earned: what a page field or a note mark
    /// shows that no checked character does.
    pub(super) fn painted_only(&self) -> Vec<PdfWarning> {
        self.warnings_counting(|w| {
            let painted = if w.count == 0 { w.painted } else { 0 };
            (painted, &w.painted_items)
        })
    }

    fn warnings_counting(
        &self,
        counted: impl Fn(&Warning) -> (usize, &[Arc<str>]),
    ) -> Vec<PdfWarning> {
        self.warnings
            .iter()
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

/// Adds `item` to the items a message quotes, while there is room.
fn quote(items: &mut Vec<Arc<str>>, item: &Arc<str>) {
    if items.len() < MAX_ITEMS && !items.contains(item) {
        items.push(item.clone());
    }
}

/// `run`'s family named with the face standing in for it.
fn substituted(run: &RunFace, licence: &str) -> String {
    let style = style_name(run.bold, run.italic);
    let face = &run.face.family;
    format!("{} {style} ({licence}drawn in {face})", run.family)
}

/// Each section's page number format.
pub(super) fn number_formats(model: &Model) -> Vec<NumberFormat> {
    model.sections.iter().map(|s| s.number_format).collect()
}

/// For each of `para`'s live page fields, every character pagination can
/// write into it, with the look of the face that writes it.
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

/// The characters of every mark of `kind`, kept in `known`.
pub(super) fn alphabet_of<'a>(
    known: &'a mut HashMap<NoteKind, BTreeSet<char>>,
    model: &Model,
    kind: NoteKind,
) -> &'a BTreeSet<char> {
    known
        .entry(kind)
        .or_insert_with(|| mark_alphabet(model, kind))
}

/// The converter's own shape for `drawn` set in `run`'s family, which the
/// built-in font draws: a list bullet in Symbol or Wingdings, or a label's
/// `o` or ◦ in Courier New, a fallback symbol in MS Gothic, and a space in
/// MS Gothic or a family with no font.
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

/// Whether `drawn` set in `run` is drawn with no program for its face: a
/// space, the converter's own shape, or a symbol of Word's cascade the
/// built-in font draws.
pub(super) fn needs_no_program(run: &RunFace, drawn: char, label: bool) -> bool {
    let cascaded = || {
        run.source == FaceSource::Symbols
            && Shape::fallback(drawn, run.face.advance(drawn), run.bold).is_some()
    };
    blank_in_symbol_font(drawn) || own_shape(run, drawn, label).is_some() || cascaded()
}

/// Word's second-level bullet `o`, or the converter's ◦.
fn courier_bullet(run: &RunFace, drawn: char, label: bool) -> bool {
    label && matches!(drawn, 'o' | '\u{25E6}') && run.family.eq_ignore_ascii_case("courier new")
}

/// Consecutive numbers that show every character a longer run of a note
/// format shows (roman numerals reach `m` at 1000).
const MARK_RUN: u32 = 1000;

/// The characters of every mark of `kind` a section's numbering gives,
/// from each number its marks run from to one past as many as there are
/// notes.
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

/// Each section's numbering with every number its marks can run from, once
/// per format: its own start and, unless it restarts each section, the
/// number the section before ran from, which carries over (onto its first
/// page, for one that restarts each page).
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

/// Every paragraph a PDF draws: the body, the headers and footers some
/// page shows with their text boxes, and the notes the body references with
/// their separators, with whether it is surely drawn: a header or footer
/// only the first page is sure to show, a continuation separator never.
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

/// A character a paragraph can draw.
#[derive(Clone, Copy)]
pub(super) struct Glyph {
    pub(super) look: u32,
    pub(super) ch: char,
    /// In the list label.
    pub(super) label: bool,
    /// Drawn wherever the paragraph is: not a tab's leader nor a soft
    /// hyphen's hyphen, which only some line breaks draw.
    pub(super) sure: bool,
}

/// Every character `para` can draw but its note marks: its tabs' leaders
/// and its soft hyphens' hyphens included.
pub(super) fn each_char(para: &Para, f: &mut dyn FnMut(Glyph)) {
    let glyph = |look: &u32, ch: char, label: bool, sure: bool| Glyph {
        look: *look,
        ch,
        label,
        sure,
    };
    for piece in para.label.iter().flat_map(|label| &label.pieces) {
        if let Piece::Char { ch, look, .. } = piece {
            f(glyph(look, *ch, true, true));
        }
    }
    for piece in &para.pieces {
        match piece {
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

pub(super) fn style_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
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
