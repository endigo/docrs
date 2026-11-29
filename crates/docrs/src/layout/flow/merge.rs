//! Vertical merges: the first cell's content runs on through the rows it
//! covers. The first of them holds at least its first line, and only the
//! last grows to hold the rest (Word for Mac 16.115, `table-merged-nested`
//! and `banded-table-style`).
//!
//! The rows are laid out from the unbroken table, so a row split over
//! pages must end no higher against its merged lines than it does whole,
//! or the next row's merged lines are drawn over them.
//!
//! Centred and bottom-aligned content is aligned in the whole merged box.
//! How Word aligns a box that crosses a page is not measured: layout keeps
//! the unbroken table's places and tells the sink, and a PDF refuses.

use std::collections::{BTreeMap, VecDeque};

use super::{CellLayout, CellLine, CellPart, Drawn, EPSILON, Item, ParaOffset, Table, row_layout};
use crate::layout::model::{Cell, Metric};

/// The merges open at a table's next row, rows taken top down.
#[derive(Default)]
pub(super) struct Merges<'m> {
    /// The next row's top, from the first's.
    top: f64,
    /// By grid column.
    open: BTreeMap<usize, Merge<'m>>,
    /// How far down each aligned merge's content goes, by its first row
    /// and column: as given, and as these rows leave room for.
    shifts: BTreeMap<(usize, usize), f64>,
    found: BTreeMap<(usize, usize), f64>,
    /// These rows are laid out for their heights only, so tables nested
    /// in them are not measured in turn.
    pub(super) measuring: bool,
    /// What measuring the shifts took.
    pub(super) work: u64,
}

/// How a row stands among the aligned merges of its table and of the
/// tables nested in it.
#[derive(Default)]
pub(super) struct Aligned {
    /// One has a part in the row.
    pub(super) within: bool,
    /// One runs into the row from above.
    pub(super) from_above: bool,
}

/// What is left of a merge's content, its offsets from the content's top.
struct Merge<'m> {
    first_row: usize,
    /// The share of the room left that goes above the content.
    share: f64,
    /// The content, or a table in it, is aligned within a merged box.
    aligned: bool,
    /// The content's top from the table's first row, its height, and the
    /// bottom its last row must reach.
    at: f64,
    content: f64,
    bottom: f64,
    lines: VecDeque<CellLine>,
    paras: VecDeque<ParaOffset>,
    drawn: VecDeque<Drawn<'m>>,
}

fn cell_at(table: &Table, row: usize, column: usize) -> Option<&Cell> {
    let cells = &table.rows.get(row)?.cells;
    let index = cells.binary_search_by_key(&column, |cell| cell.column);
    Some(&cells[index.ok()?])
}

fn continues(table: &Table, row: usize, column: usize) -> bool {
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
    pub(super) fn of(table: &'m Table, metrics: &[Metric], default_tab: f64) -> Merges<'m> {
        let aligns = table.rows.iter().enumerate().any(|(row, cells)| {
            cells.cells.iter().any(|cell| {
                cell.vmerge == 1 && cell.valign.share() > 0.0 && continues(table, row, cell.column)
            })
        });
        if !aligns {
            return Merges::default();
        }
        let mut measured = Merges::measuring();
        let work = (0..table.rows.len())
            .map(|row| row_layout(table, row, metrics, default_tab, &mut measured).work)
            .sum();
        Merges {
            shifts: measured.found,
            work,
            ..Merges::default()
        }
    }

    /// The same table's merges, from its first row again.
    pub(super) fn again(&self) -> Merges<'m> {
        Merges {
            shifts: self.shifts.clone(),
            ..Merges::default()
        }
    }

    /// The layout `cell` keeps in `row`: a merge it starts takes all of it,
    /// leaving the height of its first line.
    pub(super) fn start(
        &mut self,
        table: &Table,
        row: usize,
        cell: &Cell,
        mut layout: CellLayout<'m>,
    ) -> CellLayout<'m> {
        if cell.vmerge != 1 || !continues(table, row, cell.column) {
            return layout;
        }
        let at = self.top + table.rows[row].border_top + cell.margins[0];
        let first = layout.lines.first();
        let first_bottom = first.map_or(0.0, |line| line.offset + line.height);
        let shift = self.shifts.get(&(row, cell.column)).copied();
        let shift = shift.unwrap_or(0.0);
        layout.paras.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        let merge = Merge {
            first_row: row,
            share: cell.valign.share(),
            aligned: layout.aligned || shift > EPSILON,
            at: at + shift,
            content: layout.content,
            bottom: at + layout.content + cell.margins[1],
            lines: std::mem::take(&mut layout.lines).into(),
            paras: std::mem::take(&mut layout.paras).into(),
            drawn: std::mem::take(&mut layout.drawn).into(),
        };
        self.open.insert(cell.column, merge);
        layout.content = first_bottom;
        layout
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

    fn standing(&self, row: usize, cells: &[CellPart<'m>]) -> Aligned {
        let mut open = self.open.values().filter(|merge| merge.aligned).peekable();
        let within = open.peek().is_some() || cells.iter().any(|part| part.layout.aligned);
        Aligned {
            within,
            from_above: open.any(|merge| merge.first_row < row),
        }
    }

    /// Give `row`'s cells the merged content starting above the next row's,
    /// all of it in a merge's last row; and how far its lines and nested
    /// rows reach below the row, and how it stands among aligned merges.
    pub(super) fn share(
        &mut self,
        table: &Table,
        row: usize,
        height: f64,
        cells: &mut [CellPart<'m>],
    ) -> (f64, Aligned) {
        let aligned = self.standing(row, cells);
        let next_top = self.top + height;
        let mut overhang = 0.0f64;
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
                layout.drawn.push(Drawn { offset, ..drawn });
            }
            // The last row holds the content's end too: the space below its
            // last line.
            if last {
                layout.content = layout.content.max(by + merge.content);
            }
            layout.paras.extend(
                take(&mut merge.paras, limit, |para| para.offset)
                    .into_iter()
                    .map(|para| para.shifted(by)),
            );
            layout.lines.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            layout.drawn.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            if last {
                let room = next_top - table.rows[row].border_bottom - merge.bottom;
                let shift = merge.share * room.max(0.0);
                self.found.insert((merge.first_row, cell.column), shift);
                self.open.remove(&cell.column);
            }
        }
        self.top = next_top;
        (overhang, aligned)
    }
}
