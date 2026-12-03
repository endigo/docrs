use std::collections::{BTreeMap, VecDeque};

use super::{
    CellLayout, CellLine, CellPart, Drawn, EPSILON, Item, ParaOffset, Table, Work, row_layout,
};
use crate::layout::model::{Cell, Metric};

#[derive(Debug, Clone, Copy)]
pub(super) struct FirstLine {
    above: f64,
    height: f64,
}

impl FirstLine {
    pub(super) fn holds(self, others: Option<f64>) -> f64 {
        match others {
            Some(others) if self.height > others + EPSILON => others,
            _ => self.above + self.height,
        }
    }
}

#[derive(Default)]
pub(super) struct Merges<'m> {
    top: f64,
    open: BTreeMap<usize, Merge<'m>>,
    shifts: BTreeMap<MergeAt, f64>,
    found: BTreeMap<MergeAt, f64>,
    headers: Option<usize>,
    pub(super) measuring: bool,
    pub(super) work: Work,
}

pub(crate) type MergeAt = (usize, usize);

pub(crate) type MergeKey = (*const Table, MergeAt);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MergeRoom {
    pub at: MergeAt,
    pub room: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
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

    pub(crate) fn first_page_room(&self) -> Option<f64> {
        (self.ends_row && self.room >= -EPSILON).then(|| self.room.max(0.0))
    }
}

struct Merge<'m> {
    first_row: usize,
    share: f64,
    aligned: bool,
    down: f64,
    at: f64,
    content: f64,
    bottom: f64,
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

pub(super) struct Shared {
    pub overhang: f64,
    pub aligned: Vec<MergeRoom>,
    pub below: bool,
}

pub(super) fn continues(table: &Table, row: usize, column: usize) -> bool {
    cell_at(table, row + 1, column).is_some_and(|cell| cell.vmerge == 2)
}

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

fn take<T>(items: &mut VecDeque<T>, limit: f64, offset: impl Fn(&T) -> f64) -> Vec<T> {
    let count = items
        .iter()
        .take_while(|item| offset(item) < limit - EPSILON)
        .count();
    items.drain(..count).collect()
}

impl<'m> Merges<'m> {
    pub(super) fn measuring() -> Merges<'m> {
        Merges {
            measuring: true,
            ..Merges::default()
        }
    }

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

    pub(super) fn repeated(&self, headers: usize) -> Merges<'m> {
        Merges {
            shifts: self.shifts.clone(),
            headers: Some(headers),
            ..Merges::default()
        }
    }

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

    pub(super) fn needed(&self, table: &Table, row: usize) -> f64 {
        let top = self.top + table.rows[row].border_top;
        self.open
            .iter()
            .filter(|(column, _)| !continues(table, row, **column))
            .map(|(_, merge)| merge.bottom - top)
            .fold(0.0, f64::max)
    }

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
            let end = height - part.top - cell.margins[1] - table.rows[row].border_bottom;
            for line in take(&mut merge.lines, limit, |line| line.offset) {
                let line = line.shifted(by);
                let held = (line.offset + line.height).min(end);
                layout.content = layout.content.max(held).max(line.offset + 2.0 * EPSILON);
                overhang = overhang.max(part.top + line.offset + line.height - height);
                layout.lines.push(line);
            }
            for drawn in take(&mut merge.drawn, limit, |drawn| drawn.offset) {
                let offset = drawn.offset + by;
                if let Item::Row(.., slice) = &drawn.item {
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
