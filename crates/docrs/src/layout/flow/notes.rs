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

#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    note: NoteId,
    from: usize,
    to: usize,
    lead: f64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Area {
    parts: Vec<Part>,
    height: f64,
    separator: f64,
    continued: bool,
    full_at: Option<f64>,
    carry: Vec<Part>,
}

struct Laid<'m> {
    layout: CellLayout<'m>,
    table: bool,
    spaced: bool,
    keeps_after: bool,
    lead: f64,
    boxes: BoxIndex,
}

impl Laid<'_> {
    fn len(&self) -> usize {
        self.layout.lines.len()
    }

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

    fn widowed(&self, line: usize) -> bool {
        self.layout
            .lines
            .get(line)
            .is_some_and(|l| l.widow_cut.is_some())
    }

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

struct Separator<'m> {
    layout: CellLayout<'m>,
    spacing: SeparatorSpacing,
    own: bool,
    listed: bool,
}

impl Separator<'_> {
    fn single_height(&self) -> f64 {
        let lines = self.layout.drawn.iter().filter_map(|d| match &d.item {
            Item::Line(_, line) => Some(line.fit),
            Item::Row(..) | Item::Box(_) => None,
        });
        lines.sum()
    }

    fn single_end(&self) -> f64 {
        let fit = self.layout.drawn.iter().rev().find_map(|d| match &d.item {
            Item::Line(_, line) => Some(line.fit),
            Item::Row(..) | Item::Box(_) => None,
        });
        let top = self.layout.lines.last().map_or(0.0, |line| line.offset);
        top + fit.unwrap_or(0.0)
    }

    fn down(&self, share: f64) -> f64 {
        let inherited = self.spacing == SeparatorSpacing::Inherited;
        if !self.listed && (inherited || share < self.layout.content - EPSILON) {
            share - self.single_end()
        } else {
            0.0
        }
    }

    fn measured(&self, continued: bool, going_on: bool, legacy: bool) -> bool {
        if self.listed {
            self.spacing == SeparatorSpacing::Plain || !legacy
        } else {
            !self.own || !continued && !legacy && !going_on && !self.taller_than_single()
        }
    }

    fn taller_than_single(&self) -> bool {
        self.layout.drawn.iter().any(|drawn| match &drawn.item {
            Item::Line(para, line) => {
                !matches!(para.line, LineSpacing::Multiple(_)) || line.height > line.fit + EPSILON
            }
            Item::Row(..) | Item::Box(_) => false,
        })
    }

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
    separators: [Option<Separator<'m>>; 2],
    notice: f64,
    placed: HashSet<NoteId>,
    unplaced: HashSet<NoteId>,
    counter: NoteCounter,
    page_bottom: f64,
    pub(super) area: Area,
    endnotes: Vec<NoteId>,
    pub(super) in_endnotes: bool,
    endnote_continuation: Option<Separator<'m>>,
    pub(super) note_opens: bool,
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
            warnings: Vec::new(),
        }
    }

    fn separator_height(&self, continued: bool, going_on: bool, mode_15: bool) -> f64 {
        let Some(separator) = self.separators[usize::from(continued)].as_ref() else {
            return 0.0;
        };
        if !separator.listed && !continued && mode_15 {
            return separator.single_height();
        }
        let line_alone = !separator.listed
            && if continued {
                separator.spacing == SeparatorSpacing::Inherited
            } else {
                !mode_15 && !going_on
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

    fn body_bottom(&self) -> f64 {
        self.area
            .full_at
            .unwrap_or(self.page_bottom - self.area.height)
    }
}

impl Area {
    pub(super) fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub(super) fn going_on(&self) -> Option<NoteId> {
        self.carry.first().map(|part| part.note)
    }

    fn holds(&self, note: NoteId) -> bool {
        self.parts.iter().chain(&self.carry).any(|p| p.note == note)
    }

    fn admit(
        &mut self,
        notes: &Notes<'_>,
        refs: &[NoteId],
        line_bottom: f64,
        mode_15: bool,
    ) -> bool {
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
        let opening = self.opening(notes, refs, false, mode_15);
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
        let mut opening = self.opening(notes, refs, true, mode_15);
        let (mut left, mut fit) = lines(opening);
        let whole_opening = self.opening(notes, refs, false, mode_15);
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

    fn force(&mut self, notes: &Notes<'_>, refs: &[NoteId], line_bottom: f64, mode_15: bool) {
        let opening = self.opening(notes, refs, true, mode_15);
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

    fn opening(&self, notes: &Notes<'_>, refs: &[NoteId], going_on: bool, mode_15: bool) -> f64 {
        if self.continued || refs.is_empty() {
            return 0.0;
        }
        (notes.separator_height(false, going_on, mode_15) - self.separator).max(0.0)
    }

    fn open(&mut self, opening: f64) {
        self.separator += opening;
        self.height += opening;
    }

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

pub(super) fn citations(para: &Para, line: &Line, top: f64) -> Vec<(f64, NoteId)> {
    let bottom = citing_bottom(para, line, top);
    line_refs(para, line)
        .into_iter()
        .filter(|note| note.kind == NoteKind::Footnote)
        .map(|note| (bottom, note))
        .collect()
}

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
        let layout = cell_layout(
            blocks,
            self.model.typeset(),
            self.column_width(),
            Column::Story,
            self.lines_left(),
        );
        self.charge(layout.work)?;
        Ok(layout)
    }

    pub(super) fn admit(
        &mut self,
        area: &mut Area,
        refs: &[NoteId],
        line_bottom: f64,
    ) -> Result<bool> {
        let footnotes = self.new_footnotes(refs, area)?;
        Ok(area.admit(
            &self.notes,
            &footnotes,
            line_bottom,
            self.model.compat.mode_15,
        ))
    }

    pub(super) fn row_admits(&mut self, refs: &[NoteId], bottom: f64) -> Result<(bool, bool)> {
        let mut area = self.notes.area.clone();
        let whole = self.admit(&mut area, refs, bottom)?;
        Ok((whole, area.going_on().is_some()))
    }

    pub(super) fn admit_line(
        &mut self,
        area: &mut Area,
        para: &Para,
        line: &Line,
        line_bottom: f64,
    ) -> Result<bool> {
        if self.notes.in_endnotes && self.model.compat.mode_15 && !self.notes.area.is_empty() {
            self.doubt(StoryId::Endnotes, "an endnote above footnotes");
        }
        let refs = self.refs(para, line);
        let top = line_bottom - line.fit;
        let bottom = if !self.model.compat.mode_15 || area.is_empty() {
            note_bottom(&refs, para, line, top)
        } else {
            citing_bottom(para, line, top)
        };
        self.admit(area, &refs, bottom)
    }

    pub(super) fn reserve_line(&mut self, para: &Para, line: &Line, top: f64) -> Result<()> {
        let refs = self.refs(para, line);
        let bottom = note_bottom(&refs, para, line, top);
        self.check_kept_spacing(para, line, top, bottom);
        self.reserve(&refs, bottom)
    }

    fn check_kept_spacing(&mut self, para: &Para, line: &Line, top: f64, bottom: f64) {
        let area = &self.notes.area;
        if self.model.compat.mode_15 || area.is_empty() || !self.model.notes.footnotes.listed {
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

    pub(super) fn reserve(&mut self, refs: &[NoteId], line_bottom: f64) -> Result<()> {
        if refs.is_empty() {
            return Ok(());
        }
        let mut area = std::mem::take(&mut self.notes.area);
        let footnotes = self.new_footnotes(refs, &area)?;
        let mode_15 = self.model.compat.mode_15;
        if !footnotes.is_empty() && !area.admit(&self.notes, &footnotes, line_bottom, mode_15) {
            area.force(&self.notes, &footnotes, line_bottom, mode_15);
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

    pub(super) fn open_notes(&mut self) -> Result<bool> {
        let section = &self.model.sections[self.section()];
        self.notes.counter.page(&section.notes);
        self.notes.page_bottom = self.bottom;
        let carry = std::mem::take(&mut self.notes.area.carry);
        self.notes.area = Area::default();
        if carry.is_empty() {
            return Ok(false);
        }
        let separator = self
            .notes
            .separator_height(true, true, self.model.compat.mode_15);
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
        let room = self.notes.page_bottom
            - self.top
            - self
                .notes
                .separator_height(true, true, self.model.compat.mode_15);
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
        let unlisted = !self.model.notes.footnotes.listed;
        if !self.model.compat.mode_15 && unlisted && slot == 1 && !self.at_top {
            self.doubt(StoryId::Footnotes, "body text above a note going on");
        }
        if !self.model.compat.mode_15
            && self.notes.notice > 0.0
            && self.notes.area.going_on().is_some()
        {
            self.doubt(StoryId::Footnotes, "a continuation notice's room");
        }
        if !self.model.compat.mode_15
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
        if unlike || !separator.measured(slot == 1, going_on, !self.model.compat.mode_15) {
            self.doubt(StoryId::Footnotes, "a note separator's spacing");
        }
        if slot == 1 && separator.indented_full_rule() {
            self.doubt(StoryId::Footnotes, "an indented continuation separator");
        }
    }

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
        if self.model.compat.mode_15 {
            if note.widowed(rest.from) {
                self.doubt(StoryId::Footnotes, "widow control in a split note");
            }
            return;
        }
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

    fn check_endnote_separator(&mut self, story: &NoteStory) {
        let plain = story.separator_spacing == SeparatorSpacing::Plain;
        let unlisted_own = story.separator_own && !story.listed;
        if unlisted_own || !plain && (!story.listed || !self.model.compat.mode_15) {
            self.doubt(StoryId::Endnotes, "a note separator's spacing");
        }
    }

    pub(super) fn continue_endnotes(&mut self) -> Result<()> {
        let Some(separator) = self.notes.endnote_continuation.take() else {
            return Ok(());
        };
        if !separator.listed || !self.model.compat.mode_15 {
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

    pub(super) fn check_endnote_opening(&mut self) {
        if std::mem::take(&mut self.notes.note_opens) && self.at_top && self.shift > 0.0 {
            self.doubt(StoryId::Endnotes, "an endnote continuation separator");
        }
    }

    pub(super) fn finish_document(&mut self) -> Result<()> {
        while !self.notes.area.carry.is_empty() {
            self.new_page()?;
        }
        self.close_page()
    }
}
