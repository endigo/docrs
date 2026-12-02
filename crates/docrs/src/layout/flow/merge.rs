//! Vertical merges: the first cell's content runs on through the rows it
//! covers. The first of them holds at least the first line and the space
//! above it, unless that line is taller than its other cells' content, and
//! only the last grows to hold the rest (Word for Mac 16.115,
//! `table-merged-nested`, `banded-table-style` and 30 and 36 point lines,
//! with and without space before, beside 10 and 11 point rows).
//!
//! The rows are laid out from the unbroken table, so a row split over
//! pages must end no higher against its merged lines than it does whole,
//! or the next row's merged lines are drawn over them.
//!
//! Centred and bottom-aligned content is aligned in the whole merged box,
//! or, across pages, in the box's part on its first page (Word for Mac).
//! Alignment moves only where content is drawn: rows and pages break as
//! when it is aligned to the top.

use std::collections::{BTreeMap, VecDeque};

use super::{
    CellLayout, CellLine, CellPart, Drawn, EPSILON, Item, ParaOffset, Table, Work, row_layout,
};
use crate::layout::model::{Cell, Metric};

/// A merge's first line: the space above it and its height. The default,
/// for a cell starting none, is no line.
#[derive(Debug, Clone, Copy)]
pub(super) struct FirstLine {
    above: f64,
    height: f64,
}

impl FirstLine {
    /// What it holds its row open by, beside cells `others` tall.
    pub(super) fn holds(self, others: Option<f64>) -> f64 {
        match others {
            Some(others) if self.height > others + EPSILON => others,
            _ => self.above + self.height,
        }
    }
}

/// The merges open at a table's next row, rows taken top down.
#[derive(Default)]
pub(super) struct Merges<'m> {
    /// The next row's top, from the first's.
    top: f64,
    /// By grid column.
    open: BTreeMap<usize, Merge<'m>>,
    /// How far down each aligned merge's content goes in its whole box, by
    /// its first row and column: as given, and as these rows leave room
    /// for.
    shifts: BTreeMap<MergeAt, f64>,
    found: BTreeMap<MergeAt, f64>,
    /// These are the header rows to draw again, this many.
    headers: Option<usize>,
    /// These rows are laid out for their heights only, so tables nested
    /// in them are not measured in turn.
    pub(super) measuring: bool,
    /// What measuring the shifts took.
    pub(super) work: Work,
}

/// A merge by its first row and grid column.
pub(crate) type MergeAt = (usize, usize);

/// A merge of one table of the model.
pub(crate) type MergeKey = (*const Table, MergeAt);

/// An aligned merge at a row it covers, with the room below its content
/// if its box ended with the row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MergeRoom {
    pub at: MergeAt,
    pub room: f64,
}

/// The pages a merge is drawn on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
    /// The first page, and of the last row part on it: the room it leaves,
    /// and whether it ends its row.
    pub page: u32,
    room: f64,
    ends_row: bool,
    crosses: bool,
}

impl Placement {
    pub(super) fn on(page: u32) -> Placement {
        Placement {
            page,
            room: 0.0,
            ends_row: false,
            crosses: false,
        }
    }

    pub(super) fn row(&mut self, page: u32, room: f64, ends_row: bool) {
        if page == self.page {
            (self.room, self.ends_row) = (room, ends_row);
        } else {
            self.crosses = true;
        }
    }

    pub(super) fn crosses(&self) -> bool {
        self.crosses
    }

    /// The room to align in across pages, as Word was measured to: the
    /// first page's part ends between rows and holds all the content.
    pub(crate) fn first_page_room(&self) -> Option<f64> {
        (self.ends_row && self.room >= -EPSILON).then(|| self.room.max(0.0))
    }
}

/// What is left of a merge's content, its offsets from the content's top.
struct Merge<'m> {
    first_row: usize,
    /// The share of the room left that goes above the content.
    share: f64,
    /// Its whole box has room to move the content down in, and how far it
    /// is drawn below its place at the top.
    aligned: bool,
    down: f64,
    /// The content's top from the table's first row, its height, and the
    /// bottom its last row must reach.
    at: f64,
    content: f64,
    bottom: f64,
    /// The lowest baseline drawn so far, from the table's first row.
    baseline: f64,
    lines: VecDeque<CellLine>,
    paras: VecDeque<ParaOffset>,
    drawn: VecDeque<Drawn<'m>>,
}

fn cell_at(table: &Table, row: usize, column: usize) -> Option<&Cell> {
    let cells = &table.rows.get(row)?.cells;
    let index = cells.binary_search_by_key(&column, |cell| cell.column);
    Some(&cells[index.ok()?])
}

/// What a row takes of its merges.
pub(super) struct Shared {
    /// How far their lines and nested rows reach below the row.
    pub overhang: f64,
    /// The aligned merges covering it.
    pub aligned: Vec<MergeRoom>,
    /// A merge ending in it has a line's baseline below it.
    pub below: bool,
}

pub(super) fn continues(table: &Table, row: usize, column: usize) -> bool {
    cell_at(table, row + 1, column).is_some_and(|cell| cell.vmerge == 2)
}

/// `limit` moved down to the end of any nested row begun above it: such a
/// row stays whole, with all it holds, in the row its top is in, and splits
/// over pages there.
fn past_nested_rows(drawn: &VecDeque<Drawn<'_>>, mut limit: f64) -> f64 {
    for drawn in drawn {
        if drawn.offset >= limit - EPSILON {
            break;
        }
        if let Item::Row(.., slice) = &drawn.item {
            limit = limit.max(drawn.offset + slice.height);
        }
    }
    limit
}

/// Move out the items above `limit`.
fn take<T>(items: &mut VecDeque<T>, limit: f64, offset: impl Fn(&T) -> f64) -> Vec<T> {
    let count = items
        .iter()
        .take_while(|item| offset(item) < limit - EPSILON)
        .count();
    items.drain(..count).collect()
}

impl<'m> Merges<'m> {
    /// For heights only: nothing is aligned.
    pub(super) fn measuring() -> Merges<'m> {
        Merges {
            measuring: true,
            ..Merges::default()
        }
    }

    /// The merges of `table`, which is first laid out to measure the room
    /// its rows leave when a merge in it is centred or bottom-aligned.
    pub(super) fn of(
        table: &'m Table,
        metrics: &[Metric],
        default_tab: f64,
        most: u64,
    ) -> Merges<'m> {
        let aligns = table.rows.iter().enumerate().any(|(row, cells)| {
            cells.cells.iter().any(|cell| {
                cell.vmerge == 1 && cell.valign.share() > 0.0 && continues(table, row, cell.column)
            })
        });
        if !aligns {
            return Merges::default();
        }
        let mut measured = Merges::measuring();
        let mut work = Work::default();
        for row in 0..table.rows.len() {
            if work.lines > most {
                break;
            }
            let room = most.saturating_sub(work.lines);
            work += row_layout(table, row, metrics, default_tab, &mut measured, room).work;
        }
        Merges {
            shifts: measured.found,
            work,
            ..Merges::default()
        }
    }

    /// The same table's merges for its first `headers` rows drawn again:
    /// a merge going on below them is shown there aligned to the top.
    pub(super) fn repeated(&self, headers: usize) -> Merges<'m> {
        Merges {
            shifts: self.shifts.clone(),
            headers: Some(headers),
            ..Merges::default()
        }
    }

    /// The layout `cell` keeps in `row`: a merge it starts takes all of it,
    /// leaving its first line's place.
    pub(super) fn start(
        &mut self,
        table: &Table,
        row: usize,
        cell: &Cell,
        mut layout: CellLayout<'m>,
    ) -> (CellLayout<'m>, Option<FirstLine>) {
        if cell.vmerge != 1 || !continues(table, row, cell.column) {
            return (layout, None);
        }
        let at = self.top + table.rows[row].border_top + cell.margins[0];
        let first = layout.lines.first();
        let first = FirstLine {
            above: first.map_or(0.0, |line| line.offset),
            height: first.map_or(0.0, |line| line.height),
        };
        let whole = self.shifts.get(&(row, cell.column)).copied();
        let whole = whole.unwrap_or(0.0);
        let leaves_headers = self
            .headers
            .is_some_and(|headers| (row..headers).all(|row| continues(table, row, cell.column)));
        let down = if leaves_headers {
            0.0
        } else {
            cell.merge_shift.unwrap_or(whole)
        };
        layout.paras.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        let merge = Merge {
            first_row: row,
            share: cell.valign.share(),
            aligned: whole > EPSILON,
            down,
            at,
            content: layout.content,
            bottom: at + layout.content + cell.margins[1],
            baseline: 0.0,
            lines: std::mem::take(&mut layout.lines).into(),
            paras: std::mem::take(&mut layout.paras).into(),
            drawn: std::mem::take(&mut layout.drawn).into(),
        };
        self.open.insert(cell.column, merge);
        layout.content = 0.0;
        (layout, Some(first))
    }

    /// The least height, inside its borders, of `row` for the merges ending
    /// in it.
    pub(super) fn needed(&self, table: &Table, row: usize) -> f64 {
        let top = self.top + table.rows[row].border_top;
        self.open
            .iter()
            .filter(|(column, _)| !continues(table, row, **column))
            .map(|(_, merge)| merge.bottom - top)
            .fold(0.0, f64::max)
    }

    /// Give `row`'s cells the merged content starting above the next row's,
    /// all of it in a merge's last row.
    pub(super) fn share(
        &mut self,
        table: &Table,
        row: usize,
        height: f64,
        cells: &mut [CellPart<'m>],
    ) -> Shared {
        let next_top = self.top + height;
        let mut overhang = 0.0f64;
        let mut aligned = Vec::new();
        let mut below = false;
        for (part, cell) in cells.iter_mut().zip(&table.rows[row].cells) {
            let Some(merge) = self.open.get_mut(&cell.column) else {
                continue;
            };
            let last = !continues(table, row, cell.column);
            let limit = match cell_at(table, row + 1, cell.column) {
                Some(next) if !last => {
                    next_top + table.rows[row + 1].border_top + next.margins[0] - merge.at
                }
                _ => f64::INFINITY,
            };
            part.merged = true;
            let limit = past_nested_rows(&merge.drawn, limit);
            let by = merge.at - self.top - part.top;
            let layout = &mut part.layout;
            // The whole row's bottom, from the content's top.
            let end = height - part.top - cell.margins[1] - table.rows[row].border_bottom;
            for line in take(&mut merge.lines, limit, |line| line.offset) {
                let line = line.shifted(by);
                // A line may hang into the next row: a split row holds its
                // top and does not grow by what hangs.
                let held = (line.offset + line.height).min(end);
                layout.content = layout.content.max(held).max(line.offset + 2.0 * EPSILON);
                overhang = overhang.max(part.top + line.offset + line.height - height);
                layout.lines.push(line);
            }
            for drawn in take(&mut merge.drawn, limit, |drawn| drawn.offset) {
                let offset = drawn.offset + by;
                if let Item::Row(.., slice) = &drawn.item {
                    // A nested row is cut at its cell's content.
                    layout.content = layout.content.max(offset + slice.height);
                    overhang = overhang.max(part.top + offset + slice.height - height);
                }
                let down = drawn.down + merge.down;
                let drawn = Drawn {
                    offset,
                    down,
                    ..drawn
                };
                if let Some(baseline) = drawn.baseline() {
                    merge.baseline = merge.baseline.max(self.top + part.top + baseline);
                }
                layout.drawn.push(drawn);
            }
            // The last row holds the content's end too: the space below its
            // last line.
            if last {
                layout.content = layout.content.max(by + merge.content);
            }
            layout.paras.extend(
                take(&mut merge.paras, limit, |para| para.offset)
                    .into_iter()
                    .map(|para| ParaOffset {
                        down: para.down + merge.down,
                        ..para.shifted(by)
                    }),
            );
            layout.lines.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            layout.drawn.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            let room = next_top - table.rows[row].border_bottom - merge.bottom;
            if merge.aligned {
                aligned.push(MergeRoom {
                    at: (merge.first_row, cell.column),
                    room,
                });
            }
            if last {
                below |= merge.baseline > next_top + EPSILON;
                let shift = merge.share * room.max(0.0);
                self.found.insert((merge.first_row, cell.column), shift);
                self.open.remove(&cell.column);
            }
        }
        self.top = next_top;
        Shared {
            overhang,
            aligned,
            below,
        }
    }
}
