//! Rows across pages: each cell continues from its own cut, page after
//! page, and a nested table splits with the cell holding it.

use std::ops::Range;

use super::boxes::BoxIndex;
use super::merge::continues;
use super::{
    CellPart, EPSILON, Flow, HANGING_LINE, Headers, Item, MIN_SKIP, ParaOffset, Placed, Point,
    RowLayout, Sink, TopEdge, closing, notes,
};
use super::{RowSlice, Table};
use crate::Result;
use crate::layout::model::NoteId;
use crate::layout::model::{Cell, Row};

/// What is left of a cell's content: from `start`, the content offset at
/// the top of this page's part.
struct Rest<'a, 'm> {
    part: &'a CellPart<'m>,
    /// Where the content ends with the space after its last paragraph and
    /// the cell's bottom margin, which the last line needs room for; none
    /// in a vertical merge's part.
    end_room: Option<f64>,
    /// The row's bottom margin, which a part needs below its last line.
    below: f64,
    /// Holds a vertical merge going on below the row.
    runs_on: bool,
    /// Compatibility mode under 15, or none.
    legacy: bool,
    /// Where the content starts on a later page: below the border drawn at
    /// the cut and the cell's top margin.
    continued_top: f64,
    start: f64,
    /// The next of the cell's lines, drawn items and top-down paragraphs.
    line: usize,
    item: usize,
    para: usize,
    /// Into the cell's paragraphs, top down.
    paras: Vec<usize>,
    /// Nested rows begun above `start` that end below it.
    open: Vec<usize>,
    done: bool,
    boxes: BoxIndex,
}

impl<'a, 'm> Rest<'a, 'm> {
    fn new(
        part: &'a CellPart<'m>,
        row: &Row,
        cell: &Cell,
        runs_on: bool,
        legacy: bool,
    ) -> Rest<'a, 'm> {
        let offsets = &part.layout.paras;
        let mut paras: Vec<usize> = (0..offsets.len()).collect();
        paras.sort_by(|&a, &b| offsets[a].offset.total_cmp(&offsets[b].offset));
        Rest {
            part,
            end_room: (!part.merged).then(|| part.layout.content + cell.margins[1]),
            below: cell.margins[1],
            runs_on,
            legacy,
            continued_top: row.border_cut + cell.margins[0],
            start: 0.0,
            line: 0,
            item: 0,
            para: 0,
            paras,
            open: Vec::new(),
            done: false,
            boxes: BoxIndex::new(&part.layout.drawn),
        }
    }

    /// The first line that moves to the next page when this part's top is
    /// `top` below a slice of `available` points, widow control applied;
    /// none when the rest fits. Also the lines looked at. Before Word 2013,
    /// Word for Mac 16.115 applies no widow control here.
    fn cut(&self, top: f64, available: f64) -> (Option<usize>, u64) {
        if self.done {
            return (None, 0);
        }
        let lines = &self.part.layout.lines;
        let shift = top - self.start;
        let over = |end: f64| shift + end > available + EPSILON;
        let found = (self.line..lines.len()).find(|&k| {
            let line = &lines[k];
            over(line.offset + line.height + line.after + self.below)
        });
        // Word for Mac 16.115 also moves the last line when only what follows
        // it does not fit.
        let trailing =
            found.is_none() && self.line < lines.len() && self.end_room.is_some_and(over);
        let Some(k) = found.or_else(|| trailing.then(|| lines.len() - 1)) else {
            return (None, (lines.len() - self.line) as u64);
        };
        (Some(self.widowed(k)), (k + 1 - self.line) as u64)
    }

    /// The first line to move when line `k` is the first that does not
    /// fit: an earlier one under widow control.
    fn widowed(&self, k: usize) -> usize {
        let lines = &self.part.layout.lines;
        let at = lines[k]
            .widow_cut
            .filter(|cut| *cut >= self.start - EPSILON && !self.legacy)
            .unwrap_or(lines[k].offset);
        self.line + lines[self.line..k].partition_point(|l| l.offset < at - EPSILON)
    }

    /// The content's top below the part's top.
    fn top(&self, first: bool) -> f64 {
        if first {
            self.part.top
        } else {
            self.continued_top + self.open_borders()
        }
    }

    /// What sits above the open nested rows' content on a later page: the
    /// borders drawn at the cut and their cells' top margins.
    fn open_borders(&self) -> f64 {
        self.open.iter().map(|&index| self.cut_top(index)).sum()
    }

    /// A nested row's border at the cut and its top margin, which Word
    /// keeps above its content on a later page (`beta-docs/probe-nested-565`:
    /// 5.65 pt side and 2.85 pt top margins at both levels).
    fn cut_top(&self, index: usize) -> f64 {
        match &self.part.layout.drawn[index].item {
            Item::Row(table, row, _) => {
                let row = &table.rows[*row];
                row.border_cut + row.cells.first().map_or(0.0, |cell| cell.margins[0])
            }
            Item::Line(..) | Item::Box(_) => 0.0,
        }
    }

    /// Whether nothing of this cell keeps the row from splitting at `cut`:
    /// it places a line there, or has none left.
    fn lets_split(&self, cut: Option<usize>) -> bool {
        self.done || self.line >= self.part.layout.lines.len() || self.places_a_line(cut)
    }

    fn places_a_line(&self, cut: Option<usize>) -> bool {
        let lines = &self.part.layout.lines;
        !self.done
            && cut.map_or(self.line < lines.len(), |k| {
                k > self.line && lines[k].cut > lines[self.line].cut + EPSILON
            })
    }

    /// The next line fits in `room` when this part's top is `top` below it.
    fn fits_in(&self, top: f64, room: f64) -> bool {
        self.part
            .layout
            .lines
            .get(self.line)
            .is_none_or(|line| top - self.start + line.offset + line.height <= room + EPSILON)
    }

    /// The first cut below the next line.
    fn forced(&self) -> Option<usize> {
        let lines = &self.part.layout.lines;
        let from = lines.get(self.line).filter(|_| !self.done)?.cut;
        (self.line + 1..lines.len()).find(|&k| lines[k].cut > from + EPSILON)
    }

    /// The bottom of the last line kept above `cut` when this part's top is
    /// `top`; none when no line is kept.
    fn kept_bottom(&self, top: f64, cut: Option<usize>) -> Option<f64> {
        let lines = &self.part.layout.lines;
        let end = cut.unwrap_or(lines.len());
        let line = lines.get(self.line..end)?.last().filter(|_| !self.done)?;
        Some(top - self.start + line.offset + line.height)
    }

    /// Moves `cut` up to the first line ending below `limit`; true where no
    /// line is left, which Word's rows close up after and these do not
    /// (`leftovers-c1`), or widow control moves one more (unmeasured).
    fn cut_below(&self, top: f64, limit: f64, cut: &mut Option<usize>) -> bool {
        let lines = &self.part.layout.lines;
        let shift = top - self.start;
        let end = cut.unwrap_or(lines.len());
        let below = |k: &usize| shift + lines[*k].offset + lines[*k].height > limit + EPSILON;
        let Some(k) = (self.line..end).find(below).filter(|_| !self.done) else {
            return false;
        };
        let moved = self.widowed(k);
        *cut = Some(moved);
        moved != k || moved == self.line
    }

    /// The drawn items in this page's part up to `cut`, which the cell's
    /// order by offset keeps together.
    fn held(&self, cut: Option<usize>) -> Range<usize> {
        if self.done {
            return 0..0;
        }
        let drawn = &self.part.layout.drawn;
        let from = drawn.partition_point(|d| d.offset < self.start - EPSILON);
        let to = drawn.partition_point(|d| d.offset < self.end(cut) - EPSILON);
        from..to.max(from)
    }

    fn end(&self, cut: Option<usize>) -> f64 {
        cut.map_or(self.part.layout.content, |k| self.part.layout.lines[k].cut)
    }

    /// A later page's part holding all that is left: at least the next
    /// line, which a merged cell's content need not reach the bottom of.
    fn height(&self, cell: &Cell) -> f64 {
        let next = self.part.layout.lines.get(self.line);
        let bottom = next.map_or(0.0, |line| line.offset + line.height);
        self.top(false) + self.part.layout.content.max(bottom) - self.start + cell.margins[1]
    }

    /// Paragraphs above `end`, in document order.
    fn take_paras(&mut self, end: f64) -> Vec<ParaOffset> {
        let offsets = &self.part.layout.paras;
        let from = self.para;
        while self
            .paras
            .get(self.para)
            .is_some_and(|&i| offsets[i].offset < end - EPSILON)
        {
            self.para += 1;
        }
        let mut taken = self.paras[from..self.para].to_vec();
        taken.sort_unstable();
        taken.into_iter().map(|i| offsets[i]).collect()
    }
}

fn rests<'a, 'm>(
    layout: &'a RowLayout<'m>,
    table: &Table,
    index: usize,
    legacy: bool,
) -> Vec<Rest<'a, 'm>> {
    let row = &table.rows[index];
    layout
        .cells
        .iter()
        .zip(&row.cells)
        .map(|(part, cell)| {
            let runs_on = part.merged && continues(table, index, cell.column);
            Rest::new(part, row, cell, runs_on, legacy)
        })
        .collect()
}

/// Where a row splits, a merge going on below it keeps no line ending below
/// what the other cells keep, even if it then keeps none (Word for Mac
/// 16.115, `leftovers-t1` E and F, `leftovers-c1`); one ending in the row
/// keeps what fits (`row-move/q7`). True where that is not followed.
fn cut_running_merges(rests: &[Rest<'_, '_>], cuts: &mut [Option<usize>], first: bool) -> bool {
    let others = || {
        rests
            .iter()
            .zip(cuts.iter())
            .filter(|(rest, _)| !rest.runs_on)
    };
    let splitting = others().any(|(_, cut)| cut.is_some());
    let lowest = others()
        .filter_map(|(rest, cut)| rest.kept_bottom(rest.top(first), *cut))
        .reduce(f64::max);
    let Some(lowest) = lowest.filter(|_| splitting) else {
        return false;
    };
    let mut unmeasured = false;
    for (rest, cut) in rests.iter().zip(cuts).filter(|(rest, _)| rest.runs_on) {
        unmeasured |= rest.cut_below(rest.top(first), lowest, cut);
    }
    unmeasured
}

/// The row's bottom margin, which all its cells share.
fn bottom_margin(rests: &[Rest<'_, '_>]) -> f64 {
    rests.first().map_or(0.0, |rest| rest.below)
}

fn any_places_a_line(rests: &[Rest<'_, '_>], cuts: &[Option<usize>]) -> bool {
    rests
        .iter()
        .zip(cuts)
        .any(|(rest, cut)| rest.places_a_line(*cut))
}

/// Word for Mac 16.115 splits a row between lines only where every cell
/// with a line left places one; else it moves the row whole.
fn every_cell_lets_split(rests: &[Rest<'_, '_>], cuts: &[Option<usize>]) -> bool {
    rests
        .iter()
        .zip(cuts)
        .all(|(rest, cut)| rest.lets_split(*cut))
}

impl<'m, S: Sink> Flow<'m, '_, S> {
    /// Word for Mac moves, not splits, a row whose set height does not fit
    /// below `y`.
    fn set_height_overflows(&self, row: &Row, y: f64) -> bool {
        matches!(row.height, Some((set, false)) if y + set + row.border_close > self.bottom + EPSILON)
    }

    /// Whether [`Self::split_row`] would place a part of the row at `y`
    /// below other content, leaving the rest for the next page.
    pub(super) fn splits_at(
        &mut self,
        table: &Table,
        row: usize,
        layout: &RowLayout<'m>,
        y: f64,
    ) -> Result<bool> {
        let index = row;
        let row = &table.rows[index];
        if self.set_height_overflows(row, y) {
            return Ok(false);
        }
        let rests = rests(layout, table, index, self.model.page_break_keeps_space);
        let available = self.bottom - y - row.border_close;
        let cuts = self.cuts_with_notes(layout, &rests, true, (y, available))?;
        Ok(every_cell_lets_split(&rests, &cuts) && cuts.iter().any(Option::is_some))
    }

    /// Split a row between lines, page after page until all of it is
    /// placed; false, with nothing placed, when no line of it fits here
    /// or all of them do. `top` is drawn above its first part, and each
    /// part a page ends with keeps room for the table's bottom border.
    /// Below other content it starts only where every cell lets it.
    pub(super) fn split_row(
        &mut self,
        table: &'m Table,
        (row_index, layout): (usize, &RowLayout<'m>),
        mut top: TopEdge,
        headers: Option<Headers<'_, 'm>>,
        following: Option<&RowLayout<'m>>,
    ) -> Result<bool> {
        let row = &table.rows[row_index];
        if !self.at_top && self.set_height_overflows(row, self.y) {
            return Ok(false);
        }
        let mut rests = rests(layout, table, row_index, self.model.page_break_keeps_space);
        let paras: u64 = rests.iter().map(|rest| rest.paras.len() as u64).sum();
        self.charge(paras)?;
        let mut first = true;
        loop {
            let available = self.bottom - self.y - row.border_close;
            let mut cuts = self.cuts_with_notes(layout, &rests, first, (self.y, available))?;
            if self.at_top {
                // Headers and footers leave each page its own room. A line
                // taller than any page's room is placed now; else, as a
                // paragraph's line, one is placed only when no cell can
                // place one, so each page places a line and the loop ends.
                let page = &self.model.sections[self.section()].page;
                let most = available + page.height - page.top - page.bottom - self.body_height();
                for (rest, cut) in rests.iter().zip(cuts.iter_mut()) {
                    if !rest.places_a_line(*cut) && !rest.fits_in(rest.top(first), most) {
                        *cut = rest.forced();
                    }
                }
                if !any_places_a_line(&rests, &cuts) {
                    cuts = rests.iter().map(Rest::forced).collect();
                }
            } else if !every_cell_lets_split(&rests, &cuts) {
                return Ok(false);
            }
            // Not before the row is known to split: a merge it leaves no
            // line does not move it whole.
            let unmeasured = cut_running_merges(&rests, &mut cuts, first);
            let last = cuts.iter().all(Option::is_none);
            if first && last {
                // No line can move on, only padding: Word moves the row whole.
                return Ok(false);
            }
            let (refs, looked) = notes::row_refs(layout, |cell, _| rests[cell].held(cuts[cell]));
            self.charge(looked)?;
            let kept = slice_bottom(layout, &rests, &cuts, first);
            self.reserve(&refs, self.y + kept)?;
            // An earlier row's merged line reaches below all this part
            // keeps, where the page ends.
            if !last && (unmeasured || self.hanging > self.y + kept + EPSILON) {
                self.doubt_table(table, HANGING_LINE);
            }
            self.hanging = self.hanging.max(self.y + kept);
            let mut height = if last {
                // With the table's bottom border, below its last row.
                let content = rests
                    .iter()
                    .zip(&row.cells)
                    .filter(|(rest, _)| !rest.done)
                    .map(|(rest, cell)| rest.height(cell))
                    .fold(0.0, f64::max);
                // A continued part is at least the row's set height
                // (measured), no further than the page's bottom, which
                // Word was not measured against.
                let room = self.bottom - self.y - closing(table, row_index);
                let set = match row.height {
                    Some((set, false)) if !first => {
                        let set = set + row.border_top + row.border_bottom;
                        if set > room + EPSILON {
                            self.doubt_table(table, "a set row height past the bottom margin");
                        }
                        set.min(room)
                    }
                    _ => 0.0,
                };
                (content + row.border_bottom).max(set)
            } else if row.height.is_some() {
                self.bottom - self.y
            } else {
                // Word closes the part a bottom margin below its content.
                let bottom = self.hanging.max(self.y + kept + bottom_margin(&rests));
                (bottom - self.y + row.border_close).min(self.bottom - self.y)
            };
            let ends_page = match following.filter(|_| last) {
                Some(following) => {
                    !self.starts_at(table, row_index + 1, following, self.y + height)?
                }
                None => !last,
            };
            if last
                && ends_page
                && (layout.hang > EPSILON || self.hanging > self.y + height + EPSILON)
            {
                self.doubt_table(table, HANGING_LINE);
            }
            if first && layout.overrun {
                self.doubt_table(table, "text below an exact-height row");
            }
            // The last part's own height has no room for the border yet,
            // which goes below every line, a merged one hanging included.
            let closed = match closing(table, row_index) {
                closing if last && ends_page && closing > 0.0 => {
                    let unclosed = height;
                    height = height.max(self.hanging - self.y) + closing;
                    height - unclosed
                }
                _ => 0.0,
            };
            let slice = RowSlice {
                aligned: layout.aligned.clone(),
                height,
                first,
                last,
                repeat: false,
                top,
                ends_page,
                cells: rests
                    .iter()
                    .zip(&cuts)
                    .map(|(rest, cut)| {
                        let end = rest.end(*cut);
                        if rest.done { end..end } else { rest.start..end }
                    })
                    .collect(),
            };
            let left = self.table_left(table);
            self.row(Point { x: left, y: self.y }, table, row_index, &slice)?;
            for ((rest, cut), cell) in rests.iter_mut().zip(&cuts).zip(&row.cells) {
                if rest.done {
                    continue;
                }
                // Only the row's last part aligns its content vertically.
                let shift = if last && cell.vmerge == 0 {
                    let room = height - closed - row.border_bottom - rest.height(cell);
                    cell.valign.share() * room.max(0.0)
                } else {
                    0.0
                };
                let top = rest.top(first) + shift;
                let end = rest.end(*cut);
                let origin = Point {
                    x: left + rest.part.x,
                    y: self.y + top - rest.start,
                };
                self.draw_rest(rest, origin, end)?;
                for para in rest.take_paras(end) {
                    self.place(ParaOffset {
                        offset: top + para.offset - rest.start,
                        ..para
                    })?;
                }
                match cut {
                    Some(k) => {
                        rest.start = end;
                        rest.line = *k;
                    }
                    None => rest.done = true,
                }
            }
            if first {
                self.emit(Placed {
                    node: row.node,
                    page: self.page,
                    y: self.y,
                    row_end: true,
                })?;
            }
            if last {
                self.y += height;
                break;
            }
            // The part goes on below the objects blocking its first line.
            let headed = self.continue_table(table, headers, MIN_SKIP)?;
            top = if headed {
                TopEdge::Header
            } else {
                TopEdge::Table
            };
            first = false;
        }
        self.placed_something();
        Ok(true)
    }

    /// Each cell's cut for a slice at `y` of `available` points, moved up until
    /// the notes of what it keeps fit: each retry drops the deepest kept
    /// line, until none is kept. When a note goes on to the next page, the
    /// slice ends at the line citing it, as a paragraph's page does.
    fn cuts_with_notes(
        &mut self,
        layout: &RowLayout<'m>,
        rests: &[Rest<'_, 'm>],
        first: bool,
        (y, mut available): (f64, f64),
    ) -> Result<Vec<Option<usize>>> {
        loop {
            let mut cuts = Vec::with_capacity(rests.len());
            for rest in rests {
                let (cut, looked) = rest.cut(rest.top(first), available);
                self.charge(1 + looked)?;
                cuts.push(cut);
            }
            let (refs, looked) = notes::row_refs(layout, |cell, _| rests[cell].held(cuts[cell]));
            self.charge(looked)?;
            let Some(kept) = kept_bottom(rests, &cuts, first) else {
                return Ok(cuts);
            };
            if refs.is_empty() {
                return Ok(cuts);
            }
            let mut area = self.notes.area.clone();
            let bottom = slice_bottom(layout, rests, &cuts, first);
            if !self.admit(&mut area, &refs, y + bottom)? {
                available = kept + bottom_margin(rests) - 2.0 * EPSILON;
                continue;
            }
            let citing = area.going_on().and_then(|going_on| {
                citations(layout, rests, &cuts, first)
                    .into_iter()
                    .filter(|(_, note)| *note == going_on)
                    .map(|(bottom, _)| bottom)
                    .reduce(f64::min)
            });
            match citing {
                Some(bottom) if bottom < kept - EPSILON => {
                    available = bottom + bottom_margin(rests);
                }
                _ => return Ok(cuts),
            }
        }
    }

    /// Draw a cell's items from `rest.start` to `end`, the content offset 0
    /// at `origin`: nested rows begun above first, as parts.
    fn draw_rest(&mut self, rest: &mut Rest<'_, 'm>, origin: Point, end: f64) -> Result<()> {
        let drawn = &rest.part.layout.drawn;
        let start = if rest.start > 0.0 {
            rest.start
        } else {
            f64::NEG_INFINITY
        };
        let from = origin.y + start;
        let (boxes, looked) = rest.boxes.between(start, end);
        self.charge(looked)?;
        for item in boxes.into_iter().map(|index| &drawn[index]) {
            if let Item::Box(boxed) = &item.item {
                let at = Point {
                    x: origin.x + item.x,
                    y: origin.y + item.offset + item.down,
                };
                if let Some(boxed) = boxed.moved(at).within(from, origin.y + end) {
                    self.para_box(boxed)?;
                }
            }
        }
        let mut above = rest.open_borders();
        let open = std::mem::take(&mut rest.open);
        for index in open {
            self.draw_part(rest, index, origin, end, above)?;
            above -= rest.cut_top(index);
        }
        while let Some(item) = drawn.get(rest.item).filter(|d| d.offset < end - EPSILON) {
            let at = Point {
                x: origin.x + item.x,
                y: origin.y + item.offset + item.down,
            };
            match &item.item {
                Item::Line(para, line) => self.line(at, para, line)?,
                Item::Row(..) => self.draw_part(rest, rest.item, origin, end, 0.0)?,
                Item::Box(_) => {}
            }
            rest.item += 1;
        }
        Ok(())
    }

    /// Draw the part of the nested row `drawn[index]` between `rest.start`
    /// and `end`, `above` points of cut borders over its content; it stays
    /// open when it continues below `end`.
    fn draw_part(
        &mut self,
        rest: &mut Rest<'_, 'm>,
        index: usize,
        origin: Point,
        end: f64,
        above: f64,
    ) -> Result<()> {
        let drawn = &rest.part.layout.drawn[index];
        let Item::Row(table, row, whole) = &drawn.item else {
            return Ok(());
        };
        let from = (rest.start - drawn.offset).max(0.0);
        let to = (end - drawn.offset).min(whole.height);
        let at = Point {
            x: origin.x + drawn.x,
            y: origin.y + drawn.offset + drawn.down + from - above,
        };
        let mut slice = whole.part(&table.rows[*row], from, to);
        slice.height += above;
        self.row(at, table, *row, &slice)?;
        if to < whole.height - EPSILON {
            rest.open.push(index);
        }
        Ok(())
    }
}

/// Where the slice ends above its notes: its deepest kept line, or a line
/// citing a footnote with its paragraph's space after.
fn slice_bottom(
    layout: &RowLayout<'_>,
    rests: &[Rest<'_, '_>],
    cuts: &[Option<usize>],
    first: bool,
) -> f64 {
    citations(layout, rests, cuts, first)
        .into_iter()
        .map(|(bottom, _)| bottom)
        .chain(kept_bottom(rests, cuts, first))
        .fold(0.0, f64::max)
}

/// The bottom of the deepest line the cells keep above their cuts, from
/// the slice's top; none when no cell keeps one.
fn kept_bottom(rests: &[Rest<'_, '_>], cuts: &[Option<usize>], first: bool) -> Option<f64> {
    rests
        .iter()
        .zip(cuts)
        .filter_map(|(rest, cut)| rest.kept_bottom(rest.top(first), *cut))
        .reduce(f64::max)
}

/// The footnotes the kept lines cite, each with its line's bottom above the
/// notes, from the slice's top.
fn citations(
    layout: &RowLayout<'_>,
    rests: &[Rest<'_, '_>],
    cuts: &[Option<usize>],
    first: bool,
) -> Vec<(f64, NoteId)> {
    let mut out = Vec::new();
    for ((rest, part), cut) in rests.iter().zip(&layout.cells).zip(cuts) {
        for drawn in &part.layout.drawn[rest.held(*cut)] {
            if let Item::Line(para, line) = &drawn.item {
                let top = rest.top(first) - rest.start + drawn.offset;
                out.extend(notes::citations(para, line, top));
            }
        }
    }
    out
}
