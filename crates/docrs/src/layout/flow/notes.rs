//! Footnotes at the foot of each page, endnotes after the last block.
//!
//! A body line holding references needs its notes at the foot of its page,
//! below the separator when they are the page's first; when they don't fit,
//! the line moves on with them. The line's last note may instead start
//! here and go on under the continuation separator, when one of its lines
//! fits. The notes sit on the body's bottom edge (`w:pos` `pageBottom`), a
//! page whose note goes on keeping room for the continuation notice below.
//! In mode 15 every body line on a page with footnotes keeps its height and
//! its paragraph's space after above them.
//! Endnotes going on to another page move down under their continuation
//! separator without changing the page's lines.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::boxes::BoxIndex;
use super::{
    BOTTOM_EPSILON, CellLayout, Column, EPSILON, Flow, Item, Line, Point, RowLayout, Sink,
    cell_layout,
};
use crate::Result;
use crate::layout::FEATURE_IGNORED;
use crate::layout::fields::LayoutWarning;
use crate::layout::model::{
    Block, LineSpacing, Model, NoteCounter, NoteId, NoteKind, NoteStory, Para, Piece,
    SeparatorSpacing, StoryId,
};

/// Lines `from..to` of a note.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    note: NoteId,
    from: usize,
    to: usize,
    /// The space kept above the part.
    lead: f64,
}

/// The footnote area of one page.
#[derive(Debug, Clone, Default)]
pub(super) struct Area {
    parts: Vec<Part>,
    /// The separator's, the parts' and the continuation notice's.
    height: f64,
    /// The separator's share of `height`.
    separator: f64,
    /// Opens with the rest of a note from the page before.
    continued: bool,
    /// The bottom of the line whose note goes on: nothing more fits.
    full_at: Option<f64>,
    carry: Vec<Part>,
}

/// A note laid out in the column, and whether it holds a table.
struct Laid<'m> {
    layout: CellLayout<'m>,
    table: bool,
    /// A paragraph of it has space before or after.
    spaced: bool,
    /// A part of it keeps its last paragraph's space after on the page, as
    /// measured with listed separators.
    keeps_after: bool,
    /// The automatic space before the note keeps below another note, a
    /// continued one too; the area's first note drops it (Word for Mac,
    /// `an13`, `an21`, `an22`).
    lead: f64,
    boxes: BoxIndex,
}

impl Laid<'_> {
    fn len(&self) -> usize {
        self.layout.lines.len()
    }

    /// A note's first line starts at its top, space before included.
    fn start(&self, line: usize) -> f64 {
        if line == 0 { 0.0 } else { self.end(line) }
    }

    fn end(&self, line: usize) -> f64 {
        self.layout
            .lines
            .get(line)
            .map_or(self.layout.content, |l| l.offset)
    }

    fn height(&self, from: usize, to: usize) -> f64 {
        self.end(to) - self.start(from)
    }

    fn whole(&self) -> f64 {
        self.height(0, self.len())
    }

    /// Widow control would not break the note before `line`.
    fn widowed(&self, line: usize) -> bool {
        self.layout
            .lines
            .get(line)
            .is_some_and(|l| l.widow_cut.is_some())
    }

    /// How many lines from `from` fit in `room`.
    fn fitting(&self, from: usize, room: f64) -> usize {
        let start = self.start(from);
        let from = from.min(self.len());
        (from..self.len())
            .take_while(|&index| {
                let line = &self.layout.lines[index];
                let mut end = line.offset + line.height;
                if self.keeps_after {
                    end = end.max(self.end(index + 1));
                }
                end - start <= room + EPSILON
            })
            .count()
    }
}

/// The footnote separator or continuation separator, laid out as its
/// paragraphs.
struct Separator<'m> {
    layout: CellLayout<'m>,
    spacing: SeparatorSpacing,
    /// Sets a spacing property itself, zero included.
    own: bool,
    listed: bool,
}

impl Separator<'_> {
    /// Its lines at single spacing, without paragraph spacing.
    fn single_height(&self) -> f64 {
        let lines = self.layout.drawn.iter().filter_map(|d| match &d.item {
            Item::Line(_, line) => Some(line.fit),
            Item::Row(..) | Item::Box(_) => None,
        });
        lines.sum()
    }

    /// Down to the end of its last line's single height, without multiple
    /// spacing's extra.
    fn single_end(&self) -> f64 {
        let fit = self.layout.drawn.iter().rev().find_map(|d| match &d.item {
            Item::Line(_, line) => Some(line.fit),
            Item::Row(..) | Item::Box(_) => None,
        });
        let top = self.layout.lines.last().map_or(0.0, |line| line.offset);
        top + fit.unwrap_or(0.0)
    }

    /// How far down its share of the note area it starts. Word draws a
    /// listed separator as its paragraph, spacing after and multiple
    /// spacing's extra below the rule. An unlisted one keeps its own
    /// spacing where the paragraph has it; inherited spacing goes above,
    /// the line's single height ending on the notes.
    fn down(&self, share: f64) -> f64 {
        let inherited = self.spacing == SeparatorSpacing::Inherited;
        if !self.listed && (inherited || share < self.layout.content - EPSILON) {
            share - self.single_end()
        } else {
            0.0
        }
    }

    /// Whether Word was measured counting and placing it this way: a listed
    /// one with spacing in mode 15; an unlisted one where it sets no spacing
    /// itself, not even to zero, or as the footnote separator in mode 15
    /// with a line no taller than single and no note going on.
    fn measured(&self, continued: bool, going_on: bool, legacy: bool) -> bool {
        if self.listed {
            self.spacing == SeparatorSpacing::Plain || !legacy
        } else {
            !self.own || !continued && !legacy && !going_on && !self.taller_than_single()
        }
    }

    /// A line of it has multiple spacing's extra, or an exact or at-least
    /// height.
    fn taller_than_single(&self) -> bool {
        self.layout.drawn.iter().any(|drawn| match &drawn.item {
            Item::Line(para, line) => {
                !matches!(para.line, LineSpacing::Multiple(_)) || line.height > line.fit + EPSILON
            }
            Item::Row(..) | Item::Box(_) => false,
        })
    }

    /// Indented, with a rule running from indent to indent.
    fn indented_full_rule(&self) -> bool {
        self.layout.drawn.iter().any(|drawn| match &drawn.item {
            Item::Line(para, line) => {
                line.rules.iter().any(|rule| rule.full)
                    && [para.left, para.right, para.first] != [0.0; 3]
            }
            Item::Row(..) | Item::Box(_) => false,
        })
    }
}

pub(super) struct Notes<'m> {
    any: bool,
    laid: HashMap<NoteId, Laid<'m>>,
    /// The separator and the continuation separator.
    separators: [Option<Separator<'m>>; 2],
    /// The continuation notice's height.
    notice: f64,
    placed: HashSet<NoteId>,
    unplaced: HashSet<NoteId>,
    counter: NoteCounter,
    /// The page body's bottom without notes.
    page_bottom: f64,
    pub(super) area: Area,
    /// Endnotes in reference order.
    endnotes: Vec<NoteId>,
    /// Laying out the endnotes: their paragraphs are not body paragraphs.
    pub(super) in_endnotes: bool,
    /// Drawn atop each further page of endnotes.
    endnote_continuation: Option<Separator<'m>>,
    /// The next endnote paragraph opens its note.
    pub(super) note_opens: bool,
    /// Below compatibility mode 15, an unlisted separator's paragraph
    /// spacing counts only above a note going on to the next page. The
    /// corpus's reference and compat-word2003/2007 showcases need this; its
    /// mode-15 showcases (builtin-table-style-only and seven more) need the
    /// spacing.
    pub(super) legacy: bool,
    pub(super) warnings: Vec<LayoutWarning>,
}

impl<'m> Notes<'m> {
    pub(super) fn new(model: &'m Model) -> Notes<'m> {
        let notes = &model.notes;
        Notes {
            any: !notes.footnotes.notes.is_empty() || !notes.endnotes.notes.is_empty(),
            laid: HashMap::new(),
            separators: [None, None],
            notice: 0.0,
            placed: HashSet::new(),
            unplaced: HashSet::new(),
            counter: NoteCounter::new(&model.sections[0].notes),
            page_bottom: 0.0,
            area: Area::default(),
            endnotes: Vec::new(),
            in_endnotes: false,
            endnote_continuation: None,
            note_opens: false,
            legacy: model.page_break_keeps_space,
            warnings: Vec::new(),
        }
    }

    /// The separator's height, its paragraph spacing included (Word for
    /// Mac 16.115, corpus and Word checks) except an unlisted one's: the
    /// separator's in mode 15, which takes its line's single height alone;
    /// below mode 15, while the page's notes fit whole; and the continuation
    /// separator's inherited spacing.
    fn separator_height(&self, continued: bool, going_on: bool) -> f64 {
        let Some(separator) = self.separators[usize::from(continued)].as_ref() else {
            return 0.0;
        };
        if !separator.listed && !continued && !self.legacy {
            return separator.single_height();
        }
        let line_alone = !separator.listed
            && if continued {
                separator.spacing == SeparatorSpacing::Inherited
            } else {
                self.legacy && !going_on
            };
        if line_alone {
            separator.layout.lines.iter().map(|l| l.height).sum()
        } else {
            separator.layout.content
        }
    }

    fn laid(&self, note: NoteId) -> &Laid<'m> {
        &self.laid[&note]
    }

    /// The body's bottom with this page's notes.
    fn body_bottom(&self) -> f64 {
        self.area
            .full_at
            .unwrap_or(self.page_bottom - self.area.height)
    }
}

impl Area {
    /// No footnote is drawn on the page.
    pub(super) fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The note going on to the next page.
    pub(super) fn going_on(&self) -> Option<NoteId> {
        self.carry.first().map(|part| part.note)
    }

    fn holds(&self, note: NoteId) -> bool {
        self.parts.iter().chain(&self.carry).any(|p| p.note == note)
    }

    /// Take the notes of a line ending at `line_bottom`; false, with the
    /// area unchanged, when the line and its notes don't fit.
    fn admit(&mut self, notes: &Notes<'_>, refs: &[NoteId], line_bottom: f64) -> bool {
        if self.full_at.is_some() {
            return false;
        }
        let heights: Vec<f64> = refs
            .iter()
            .enumerate()
            .map(|(index, &note)| {
                let laid = notes.laid(note);
                let lead = if index == 0 {
                    self.lead(notes, note, 0)
                } else {
                    laid.lead
                };
                lead + laid.whole()
            })
            .collect();
        let whole: f64 = heights.iter().sum();
        let room = notes.page_bottom - line_bottom - self.height;
        let opening = self.opening(notes, refs, false);
        if whole <= room - opening + BOTTOM_EPSILON {
            self.open(opening);
            self.take_whole(notes, refs);
            return true;
        }
        let (Some((last, earlier)), Some(last_height)) = (refs.split_last(), heights.last()) else {
            return false;
        };
        let laid = notes.laid(*last);
        let lead = last_height - laid.whole();
        let lines = |opening: f64| {
            let room = room - opening - (whole - last_height) - notes.notice - lead;
            (room, laid.fitting(0, room))
        };
        let mut opening = self.opening(notes, refs, true);
        let (mut left, mut fit) = lines(opening);
        // A note that then does not go on keeps the whole notes' separator.
        let whole_opening = self.opening(notes, refs, false);
        if fit == laid.len() && opening < whole_opening {
            opening = whole_opening;
            (left, fit) = lines(opening);
        }
        if left <= 0.0 || fit == 0 {
            return false;
        }
        self.open(opening);
        self.take_whole(notes, earlier);
        self.split(notes, *last, 0, fit, line_bottom);
        true
    }

    /// Take the notes of a line placed although they don't fit: those that
    /// do, then a part of the next, the rest going on.
    fn force(&mut self, notes: &Notes<'_>, refs: &[NoteId], line_bottom: f64) {
        let opening = self.opening(notes, refs, true);
        let mut room = notes.page_bottom - line_bottom - self.height - opening;
        for &note in refs {
            let laid = notes.laid(note);
            let lead = self.lead(notes, note, 0);
            if self.full_at.is_some() {
                self.carry.push(Part {
                    note,
                    from: 0,
                    to: laid.len(),
                    lead: 0.0,
                });
            } else if lead + laid.whole() <= room + EPSILON {
                self.take_whole(notes, &[note]);
                room -= lead + laid.whole();
            } else {
                let fit = if room - lead > notes.notice {
                    laid.fitting(0, room - lead - notes.notice)
                } else {
                    0
                };
                self.split(notes, note, 0, fit, line_bottom);
            }
        }
        if !self.parts.is_empty() {
            self.open(opening);
        }
    }

    /// What the separator above the page's notes adds for `refs`: all of
    /// it above the first, its spacing once a note goes on.
    fn opening(&self, notes: &Notes<'_>, refs: &[NoteId], going_on: bool) -> f64 {
        if self.continued || refs.is_empty() {
            return 0.0;
        }
        (notes.separator_height(false, going_on) - self.separator).max(0.0)
    }

    fn open(&mut self, opening: f64) {
        self.separator += opening;
        self.height += opening;
    }

    /// The space `note` keeps above its lines from `from` here.
    fn lead(&self, notes: &Notes<'_>, note: NoteId, from: usize) -> f64 {
        if from == 0 && !self.parts.is_empty() {
            notes.laid(note).lead
        } else {
            0.0
        }
    }

    fn take_whole(&mut self, notes: &Notes<'_>, refs: &[NoteId]) {
        for &note in refs {
            let lead = self.lead(notes, note, 0);
            self.parts.push(Part {
                note,
                from: 0,
                to: usize::MAX,
                lead,
            });
            self.height += lead + notes.laid(note).whole();
        }
    }

    /// Lines `from..from + fit` of `note` here, the rest on the next page.
    fn split(
        &mut self,
        notes: &Notes<'_>,
        note: NoteId,
        from: usize,
        fit: usize,
        line_bottom: f64,
    ) {
        let laid = notes.laid(note);
        let to = from + fit;
        let rest = to < laid.len();
        if fit > 0 || !rest {
            let lead = self.lead(notes, note, from);
            self.parts.push(Part {
                note,
                from,
                to,
                lead,
            });
            self.height += lead + laid.height(from, to);
        }
        if rest {
            if fit > 0 {
                self.height += notes.notice;
            }
            self.carry.push(Part {
                note,
                from: to,
                to: laid.len(),
                lead: 0.0,
            });
            self.full_at = Some(line_bottom);
        }
    }
}

/// Where a line at `top` ends for the bottom margin and the notes on it,
/// unless mode 15 has footnotes above the line. Multiple spacing's extra may
/// run past them, but a line citing footnotes keeps it and its paragraph's
/// space after above them (Word for Mac 16.115).
fn note_bottom(refs: &[NoteId], para: &Para, line: &Line, top: f64) -> f64 {
    if refs.iter().all(|n| n.kind != NoteKind::Footnote) {
        return top + line.fit;
    }
    citing_bottom(para, line, top)
}

fn citing_bottom(para: &Para, line: &Line, top: f64) -> f64 {
    let ends = line.pieces.end as usize >= para.pieces.len();
    let after = if ends { para.after_spacing() } else { 0.0 };
    top + line.height + after
}

/// The footnotes a line at `top` cites, each with the line's bottom above
/// the notes.
pub(super) fn citations(para: &Para, line: &Line, top: f64) -> Vec<(f64, NoteId)> {
    let bottom = citing_bottom(para, line, top);
    line_refs(para, line)
        .into_iter()
        .filter(|note| note.kind == NoteKind::Footnote)
        .map(|note| (bottom, note))
        .collect()
}

/// The notes a line refers to, footnotes and endnotes alike.
fn line_refs(para: &Para, line: &Line) -> Vec<NoteId> {
    if para.story != StoryId::Body {
        return Vec::new();
    }
    let pieces = para
        .pieces
        .get(line.pieces.start as usize..line.pieces.end as usize)
        .unwrap_or_default();
    pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::NoteRef { note, .. } => Some(*note),
            _ => None,
        })
        .collect()
}

/// The notes a row's lines refer to, those of nested rows included, and
/// the items looked at.
pub(super) fn row_refs(
    layout: &RowLayout<'_>,
    held: impl Fn(usize, &CellLayout<'_>) -> Range<usize>,
) -> (Vec<NoteId>, u64) {
    let mut refs = Vec::new();
    let mut looked = 0;
    for (cell, part) in layout.cells.iter().enumerate() {
        let items = &part.layout.drawn[held(cell, &part.layout)];
        looked += items.len() as u64;
        for drawn in items {
            if let Item::Line(para, line) = &drawn.item {
                refs.extend(line_refs(para, line));
            }
        }
    }
    (refs, looked)
}

impl<'m, S: Sink> Flow<'m, '_, S> {
    /// The footnotes among `refs` not placed yet, laid out.
    fn new_footnotes(&mut self, refs: &[NoteId], area: &Area) -> Result<Vec<NoteId>> {
        let mut out: Vec<NoteId> = Vec::new();
        for &note in refs {
            if note.kind != NoteKind::Footnote
                || self.notes.placed.contains(&note)
                || area.holds(note)
                || out.contains(&note)
                || self.model.notes.note(note).is_none()
            {
                continue;
            }
            self.lay_out(note)?;
            out.push(note);
        }
        Ok(out)
    }

    fn lay_out(&mut self, note: NoteId) -> Result<()> {
        if self.notes.laid.contains_key(&note) {
            return Ok(());
        }
        let blocks = self.model.notes.note(note).map_or(&[][..], |n| &n.blocks);
        let layout = self.stack(blocks)?;
        let table = blocks.iter().any(|b| matches!(b, Block::Table(_)));
        if layout.overrun {
            let story = match note.kind {
                NoteKind::Footnote => StoryId::Footnotes,
                NoteKind::Endnote => StoryId::Endnotes,
            };
            self.doubt(story, "text below an exact-height row");
        }
        let spaced = blocks
            .iter()
            .any(|b| matches!(b, Block::Para(p) if p.before > 0.0 || p.after > 0.0));
        let lead = match blocks.first() {
            Some(Block::Para(para)) => para.before_spacing() - para.opening_spacing(),
            _ => 0.0,
        };
        let laid = Laid {
            boxes: BoxIndex::new(&layout.drawn),
            layout,
            table,
            spaced,
            keeps_after: self.model.notes.footnotes.listed,
            lead,
        };
        self.notes.laid.insert(note, laid);
        if self.notes.separators[0].is_none() {
            let story = &self.model.notes.footnotes;
            let listed = story.listed;
            let first = (story.separator_spacing, story.separator_own);
            let next = (story.continuation_spacing, story.continuation_own);
            self.notes.separators = [
                Some(self.separator(&story.separator, first, listed)?),
                Some(self.separator(&story.continuation, next, listed)?),
            ];
            self.notes.notice = self.stack(&story.notice)?.content;
        }
        Ok(())
    }

    fn separator(
        &mut self,
        blocks: &'m [Block],
        (spacing, own): (SeparatorSpacing, bool),
        listed: bool,
    ) -> Result<Separator<'m>> {
        let layout = self.stack(blocks)?;
        Ok(Separator {
            layout,
            spacing,
            own,
            listed,
        })
    }

    /// Report what this page draws that Word was not measured on.
    fn doubt(&mut self, story: StoryId, subject: &'static str) {
        let known = |w: &LayoutWarning| w.story == story && w.subject == subject;
        if !self.notes.warnings.iter().any(known) {
            self.notes.warnings.push(LayoutWarning {
                code: FEATURE_IGNORED,
                subject,
                story,
                page: Some(self.page),
            });
        }
    }

    fn stack(&mut self, blocks: &'m [Block]) -> Result<CellLayout<'m>> {
        let model = self.model;
        let layout = cell_layout(
            blocks,
            &model.metrics,
            self.column_width(),
            model.default_tab,
            Column::Story,
            self.lines_left(),
        );
        self.charge(layout.work)?;
        Ok(layout)
    }

    /// Whether a line ending at `line_bottom` fits with its notes, which
    /// `area` then takes.
    pub(super) fn admit(
        &mut self,
        area: &mut Area,
        refs: &[NoteId],
        line_bottom: f64,
    ) -> Result<bool> {
        let footnotes = self.new_footnotes(refs, area)?;
        Ok(area.admit(&self.notes, &footnotes, line_bottom))
    }

    /// Whether a row ending at `bottom` fits with its notes, and whether
    /// one of them would then go on to the next page.
    pub(super) fn row_admits(&mut self, refs: &[NoteId], bottom: f64) -> Result<(bool, bool)> {
        let mut area = self.notes.area.clone();
        let whole = self.admit(&mut area, refs, bottom)?;
        Ok((whole, area.going_on().is_some()))
    }

    /// `admit` for a paragraph's line.
    pub(super) fn admit_line(
        &mut self,
        area: &mut Area,
        para: &Para,
        line: &Line,
        line_bottom: f64,
    ) -> Result<bool> {
        // Endnote paragraphs above footnotes are not measured.
        if self.notes.in_endnotes && !self.notes.legacy && !self.notes.area.is_empty() {
            self.doubt(StoryId::Endnotes, "an endnote above footnotes");
        }
        let refs = self.refs(para, line);
        let top = line_bottom - line.fit;
        // Mode 15 keeps every line under footnotes, cited or not, whole above
        // them with its paragraph's space after.
        let bottom = if self.notes.legacy || area.is_empty() {
            note_bottom(&refs, para, line, top)
        } else {
            citing_bottom(para, line, top)
        };
        self.admit(area, &refs, bottom)
    }

    /// `reserve` for a paragraph's line placed at `top`.
    pub(super) fn reserve_line(&mut self, para: &Para, line: &Line, top: f64) -> Result<()> {
        let refs = self.refs(para, line);
        let bottom = note_bottom(&refs, para, line, top);
        self.check_kept_spacing(para, line, top, bottom);
        self.reserve(&refs, bottom)
    }

    /// Below mode 15 a line keeps its space after above the notes only when
    /// it cites a footnote. With listed separators that is not measured for
    /// a line's space after, nor under a note going on from the page before:
    /// report a line that keeping it would have moved. Unlisted separators
    /// were measured keeping it out, and `finish_notes` reports their pages
    /// under a note going on.
    fn check_kept_spacing(&mut self, para: &Para, line: &Line, top: f64, bottom: f64) {
        let area = &self.notes.area;
        if !self.notes.legacy || area.is_empty() || !self.model.notes.footnotes.listed {
            return;
        }
        let ends = line.pieces.end as usize >= para.pieces.len();
        let spaced = ends && para.after_spacing() > 0.0;
        let edge = self.notes.page_bottom - area.height + EPSILON;
        if (area.continued || spaced) && bottom <= edge && citing_bottom(para, line, top) > edge {
            self.doubt(StoryId::Footnotes, "space after above footnotes");
        }
    }

    pub(super) fn refs(&self, para: &Para, line: &Line) -> Vec<NoteId> {
        if self.notes.any {
            line_refs(para, line)
        } else {
            Vec::new()
        }
    }

    /// Place the notes of a line placed with its bottom at `line_bottom`,
    /// and number them; before the line is drawn.
    pub(super) fn reserve(&mut self, refs: &[NoteId], line_bottom: f64) -> Result<()> {
        if refs.is_empty() {
            return Ok(());
        }
        let mut area = std::mem::take(&mut self.notes.area);
        let footnotes = self.new_footnotes(refs, &area)?;
        if !footnotes.is_empty() && !area.admit(&self.notes, &footnotes, line_bottom) {
            area.force(&self.notes, &footnotes, line_bottom);
        }
        self.notes.area = area;
        self.bottom = self.notes.body_bottom();
        self.charge(refs.len() as u64)?;
        for &note in refs {
            self.number(note)?;
        }
        self.report_split_tables()
    }

    fn number(&mut self, note: NoteId) -> Result<()> {
        let Some(shown) = self.model.notes.note(note) else {
            return Ok(());
        };
        if !self.notes.placed.insert(note) {
            return Ok(());
        }
        if note.kind == NoteKind::Endnote {
            self.notes.endnotes.push(note);
        }
        let mark = if shown.custom {
            String::new()
        } else {
            let number = self.notes.counter.take(note.kind);
            self.model.sections[self.section()]
                .notes
                .get(note.kind)
                .mark(number)
        };
        self.charge(mark.len() as u64)?;
        self.sink.note(note, &mark)
    }

    /// Word never splits a note holding a table: report one going on.
    fn report_split_tables(&mut self) -> Result<()> {
        let split: Vec<NoteId> = self
            .notes
            .area
            .carry
            .iter()
            .map(|part| part.note)
            .filter(|note| self.notes.laid(*note).table && !self.notes.unplaced.contains(note))
            .collect();
        for note in split {
            self.notes.unplaced.insert(note);
            self.sink.note_unplaced(note)?;
        }
        Ok(())
    }

    pub(super) fn section_notes(&mut self) {
        let section = &self.model.sections[self.section()];
        self.notes.counter.section(&section.notes);
    }

    /// A new page's area: the rest of a note from the page before, under
    /// the continuation separator. True when it fills the page.
    pub(super) fn open_notes(&mut self) -> Result<bool> {
        let section = &self.model.sections[self.section()];
        self.notes.counter.page(&section.notes);
        self.notes.page_bottom = self.bottom;
        let carry = std::mem::take(&mut self.notes.area.carry);
        self.notes.area = Area::default();
        if carry.is_empty() {
            return Ok(false);
        }
        let separator = self.notes.separator_height(true, true);
        let mut area = Area {
            continued: true,
            height: separator,
            separator,
            ..Area::default()
        };
        for part in carry {
            let laid = self.notes.laid(part.note);
            let room = self.notes.page_bottom - self.top - area.height;
            let lead = area.lead(&self.notes, part.note, part.from);
            let rest = lead + laid.height(part.from, part.to);
            if area.full_at.is_some() {
                area.carry.push(part);
            } else if rest <= room + EPSILON {
                area.parts.push(Part { lead, ..part });
                area.height += rest;
            } else {
                // Each page takes at least one line of a note going on.
                let fit = laid
                    .fitting(part.from, room - lead - self.notes.notice)
                    .max(usize::from(area.parts.is_empty()));
                area.split(&self.notes, part.note, part.from, fit, self.top);
            }
        }
        let full = area.full_at.is_some();
        self.notes.area = area;
        self.bottom = self.notes.body_bottom();
        self.report_split_tables()?;
        Ok(full)
    }

    /// Before a section starting a new page, with a note still going on:
    /// Word finishes a note that needs two or more pages on pages of its
    /// own. One page's rest goes on the page an odd or even start leaves
    /// blank; elsewhere that is not measured.
    pub(super) fn end_section_notes(&mut self, blank: bool) -> Result<()> {
        let carry = &self.notes.area.carry;
        if carry.is_empty() {
            return Ok(());
        }
        let rest: f64 = carry
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let laid = self.notes.laid(part.note);
                let lead = if index > 0 && part.from == 0 {
                    laid.lead
                } else {
                    0.0
                };
                lead + laid.height(part.from, part.to)
            })
            .sum();
        let room = self.notes.page_bottom - self.top - self.notes.separator_height(true, true);
        if rest > room + EPSILON {
            self.new_page()?;
        } else if !blank {
            self.doubt(
                StoryId::Footnotes,
                "a footnote going on into the next section",
            );
        }
        Ok(())
    }

    /// Draw the page's notes on the body's bottom edge.
    pub(super) fn finish_notes(&mut self) -> Result<()> {
        let parts = std::mem::take(&mut self.notes.area.parts);
        if parts.is_empty() {
            return Ok(());
        }
        let laid = std::mem::take(&mut self.notes.laid);
        let slot = usize::from(self.notes.area.continued);
        let separator = self.notes.separators[slot].take();
        if let Some(separator) = &separator {
            self.check_separator(separator, slot);
            self.check_split(&laid, separator, slot);
        }
        // Below mode 15, with unlisted separators, Word can fit one more body
        // line than this above a note going on from the page before.
        let unlisted = !self.model.notes.footnotes.listed;
        if self.notes.legacy && unlisted && slot == 1 && !self.at_top {
            self.doubt(StoryId::Footnotes, "body text above a note going on");
        }
        // Room for a continuation notice was measured in mode 15.
        if self.notes.legacy && self.notes.notice > 0.0 && self.notes.area.going_on().is_some() {
            self.doubt(StoryId::Footnotes, "a continuation notice's room");
        }
        // Splitting a note with paragraph spacing was measured in mode 15.
        if self.notes.legacy
            && self
                .notes
                .area
                .going_on()
                .is_some_and(|note| laid[&note].spaced)
        {
            self.doubt(StoryId::Footnotes, "a split note's paragraph spacing");
        }
        let drawn = self.draw_notes(&laid, separator.as_ref(), &parts);
        self.notes.laid = laid;
        self.notes.separators[slot] = separator;
        drawn
    }

    fn check_separator(&mut self, separator: &Separator<'m>, slot: usize) {
        let going_on = self.notes.area.going_on().is_some();
        let unlike = slot == 1 && self.model.notes.footnotes.continuation_unlike;
        if unlike || !separator.measured(slot == 1, going_on, self.notes.legacy) {
            self.doubt(StoryId::Footnotes, "a note separator's spacing");
        }
        // Below mode 15 the continuation rule was measured without indents.
        if slot == 1 && separator.indented_full_rule() {
            self.doubt(StoryId::Footnotes, "an indented continuation separator");
        }
    }

    /// What else Word was not measured on where an unlisted separator's
    /// note goes on.
    fn check_split(
        &mut self,
        laid: &HashMap<NoteId, Laid<'m>>,
        separator: &Separator<'m>,
        slot: usize,
    ) {
        let area = &self.notes.area;
        let Some(rest) = area.carry.first().filter(|_| !separator.listed) else {
            return;
        };
        let note = &laid[&rest.note];
        if !self.notes.legacy {
            if note.widowed(rest.from) {
                self.doubt(StoryId::Footnotes, "widow control in a split note");
            }
            return;
        }
        // Below mode 15 one file has room for more of the note than the
        // separator's full height leaves, and another, whose next lines
        // widow control keeps together, does not. Report a page where the
        // line's height alone would take more of the note.
        let gain = area.separator - separator.single_height();
        let Some(full) = area.full_at.filter(|_| slot == 0 && gain > EPSILON) else {
            return;
        };
        let room = self.notes.page_bottom - area.height - full + gain;
        let next = (rest.from + 1..note.len())
            .find(|&line| !note.widowed(line))
            .unwrap_or(note.len());
        if note.height(rest.from, next) <= room + EPSILON {
            self.doubt(StoryId::Footnotes, "a note separator's spacing");
        }
    }

    fn draw_notes(
        &mut self,
        laid: &HashMap<NoteId, Laid<'m>>,
        separator: Option<&Separator<'m>>,
        parts: &[Part],
    ) -> Result<()> {
        let left = self.column_left();
        // A line taller than the page runs past its bottom, not its top.
        let mut y = (self.notes.page_bottom - self.notes.area.height).max(self.top);
        if let Some(separator) = separator {
            let down = separator.down(self.notes.area.separator);
            self.draw_separator(&separator.layout, left, y + down)?;
            y += self.notes.area.separator;
        }
        for part in parts {
            let note = &laid[&part.note];
            y += part.lead;
            self.draw_note_part(note, part, left, y)?;
            y += note.height(part.from, part.to);
        }
        Ok(())
    }

    fn draw_separator(&mut self, separator: &CellLayout<'m>, left: f64, y: f64) -> Result<()> {
        for drawn in &separator.drawn {
            if let Item::Line(para, line) = &drawn.item {
                let at = Point {
                    x: left + drawn.x,
                    y: y + drawn.offset + drawn.down,
                };
                self.line(at, para, line)?;
            }
        }
        Ok(())
    }

    fn draw_note_part(&mut self, note: &Laid<'m>, part: &Part, left: f64, y: f64) -> Result<()> {
        let (start, end) = (note.start(part.from), note.end(part.to));
        let last = part.to >= note.len();
        let drawn = &note.layout.drawn;
        let first = part.from == 0;
        let from = if first {
            0
        } else {
            drawn.partition_point(|d| d.offset < start - EPSILON)
        };
        let to = if last {
            drawn.len()
        } else {
            drawn.partition_point(|d| d.offset < end - EPSILON)
        };
        let (mut order, looked) = note.boxes.between(
            if first { f64::NEG_INFINITY } else { start },
            if last { f64::INFINITY } else { end },
        );
        order.extend((from..to).filter(|&i| !matches!(drawn[i].item, Item::Box(_))));
        order.sort_unstable();
        self.charge(looked + (to - from) as u64)?;
        for item in order.into_iter().map(|index| &drawn[index]) {
            let at = Point {
                x: left + item.x,
                y: y + item.offset + item.down - start,
            };
            if let Item::Box(boxed) = &item.item {
                let from = if first { f64::NEG_INFINITY } else { y };
                let to = if last { f64::INFINITY } else { y + end - start };
                if let Some(boxed) = boxed.moved(at).within(from, to) {
                    self.para_box(boxed)?;
                }
                continue;
            }
            match &item.item {
                Item::Line(para, line) => self.line(at, para, line)?,
                Item::Row(table, row, slice) => self.row(at, table, *row, slice)?,
                Item::Box(_) => {}
            }
        }
        Ok(())
    }

    /// The endnotes, after the last block: their separator, then each in
    /// reference order.
    pub(super) fn endnotes(&mut self) -> Result<()> {
        let order = std::mem::take(&mut self.notes.endnotes);
        if order.is_empty() {
            return Ok(());
        }
        let story = &self.model.notes.endnotes;
        self.notes.in_endnotes = true;
        self.place_blocks(&story.separator)?;
        self.check_endnote_separator(story);
        if !story.continuation.is_empty() {
            let spacing = (story.continuation_spacing, story.continuation_own);
            let separator = self.separator(&story.continuation, spacing, story.listed)?;
            self.notes.endnote_continuation = Some(separator);
        }
        let first = self.page;
        for note in order {
            if let Some(note) = story.notes.get(note.index as usize) {
                self.notes.note_opens = true;
                self.place_blocks(&note.blocks)?;
            }
        }
        self.notes.endnote_continuation = None;
        if self.page != first && !story.notice.is_empty() {
            self.doubt(StoryId::Endnotes, "an endnote continuation notice");
        }
        Ok(())
    }

    /// Word was measured on a listed separator's spacing in mode 15.
    fn check_endnote_separator(&mut self, story: &NoteStory) {
        let plain = story.separator_spacing == SeparatorSpacing::Plain;
        let unlisted_own = story.separator_own && !story.listed;
        if unlisted_own || !plain && (!story.listed || self.notes.legacy) {
            self.doubt(StoryId::Endnotes, "a note separator's spacing");
        }
    }

    /// Atop a further page of endnotes, their listed continuation separator;
    /// the page keeps its lines, moved down by it (Word for Mac 16.115, mode
    /// 15). An unlisted one is not measured and is not drawn.
    pub(super) fn continue_endnotes(&mut self) -> Result<()> {
        let Some(separator) = self.notes.endnote_continuation.take() else {
            return Ok(());
        };
        if !separator.listed || self.notes.legacy {
            self.doubt(StoryId::Endnotes, "an endnote continuation separator");
        }
        if self.model.notes.endnotes.continuation_unlike {
            self.doubt(StoryId::Endnotes, "a note separator's spacing");
        }
        if !separator.listed {
            return Ok(());
        }
        if separator.indented_full_rule() {
            self.doubt(StoryId::Endnotes, "an indented continuation separator");
        }
        let height = separator.layout.content;
        let y = self.top + separator.down(height);
        self.draw_separator(&separator.layout, self.column_left(), y)?;
        self.shift = height;
        self.notes.endnote_continuation = Some(separator);
        Ok(())
    }

    /// A further page opening with a new endnote is not measured.
    pub(super) fn check_endnote_opening(&mut self) {
        if std::mem::take(&mut self.notes.note_opens) && self.at_top && self.shift > 0.0 {
            self.doubt(StoryId::Endnotes, "an endnote continuation separator");
        }
    }

    /// Pages for the notes still going on after the last block.
    pub(super) fn finish_document(&mut self) -> Result<()> {
        while !self.notes.area.carry.is_empty() {
            self.new_page()?;
        }
        self.close_page()
    }
}
