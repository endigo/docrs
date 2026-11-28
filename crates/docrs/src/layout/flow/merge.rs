//! Vertical merges: the first cell's content runs on through the rows it
//! covers. The first of them holds at least its first line, and only the
//! last grows to hold the rest (Word for Mac 16.115, `table-merged-nested`
//! and `banded-table-style`).

use std::collections::{BTreeMap, VecDeque};

use super::{CellLayout, CellLine, CellPart, Drawn, EPSILON, ParaOffset, Table};
use crate::layout::model::Cell;

/// The merges open at a table's next row, rows taken top down.
#[derive(Default)]
pub(super) struct Merges<'m> {
    /// The next row's top, from the first's.
    top: f64,
    /// By grid column.
    open: BTreeMap<usize, Merge<'m>>,
}

/// What is left of a merge's content, its offsets from the content's top.
struct Merge<'m> {
    /// The content's top from the table's first row, and the bottom its
    /// last row must reach.
    at: f64,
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

/// Move out the items above `limit`.
fn take<T>(items: &mut VecDeque<T>, limit: f64, offset: impl Fn(&T) -> f64) -> Vec<T> {
    let count = items
        .iter()
        .take_while(|item| offset(item) < limit - EPSILON)
        .count();
    items.drain(..count).collect()
}

impl<'m> Merges<'m> {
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
        layout.paras.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        let merge = Merge {
            at,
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

    /// Give `row`'s cells the merged content starting above the next row's,
    /// all of it in a merge's last row; and how far it reaches below the
    /// row.
    pub(super) fn share(
        &mut self,
        table: &Table,
        row: usize,
        height: f64,
        cells: &mut [CellPart<'m>],
    ) -> f64 {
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
            let by = merge.at - self.top - part.top;
            let layout = &mut part.layout;
            for line in take(&mut merge.lines, limit, |line| line.offset) {
                let line = line.shifted(by);
                // A line may hang into the next row: the content only
                // has to hold its top, so a split row does not grow by it.
                layout.content = layout.content.max(line.offset + 2.0 * EPSILON);
                overhang = overhang.max(part.top + line.offset + line.height - height);
                layout.lines.push(line);
            }
            layout.paras.extend(
                take(&mut merge.paras, limit, |para| para.offset)
                    .into_iter()
                    .map(|para| para.shifted(by)),
            );
            layout.drawn.extend(
                take(&mut merge.drawn, limit, |drawn| drawn.offset)
                    .into_iter()
                    .map(|drawn| Drawn {
                        offset: drawn.offset + by,
                        ..drawn
                    }),
            );
            layout.lines.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            layout.drawn.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            if last {
                self.open.remove(&cell.column);
            }
        }
        self.top = next_top;
        overhang
    }
}
