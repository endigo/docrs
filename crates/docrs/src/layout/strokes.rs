use super::flow::{EPSILON, Point, RowSlice, TopEdge};
use super::model::{Border, BorderStyle, Table};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stroke {
    pub from: Point,
    pub to: Point,
    pub border: Border,
    pub up: bool,
}

impl Stroke {
    pub(crate) fn on(
        horizontal: bool,
        at: f64,
        (from, to): (f64, f64),
        border: Border,
        up: bool,
    ) -> Stroke {
        let point = |along: f64| {
            if horizontal {
                Point { x: along, y: at }
            } else {
                Point { x: at, y: along }
            }
        };
        Stroke {
            from: point(from),
            to: point(to),
            border,
            up,
        }
    }
}

pub(crate) fn row_strokes(
    origin: Point,
    table: &Table,
    row: usize,
    slice: &RowSlice,
) -> Vec<Stroke> {
    strokes(origin, table, row, slice, |line| {
        let x = origin.x + table.grid[line];
        (x, x)
    })
}

#[cfg(feature = "pdf")]
pub(crate) fn drawn_strokes(
    origin: Point,
    table: &Table,
    row: usize,
    slice: &RowSlice,
) -> Vec<Stroke> {
    strokes(origin, table, row, slice, |line| {
        let (left, right) = drawn_side(table, row, table.grid[line]);
        (origin.x + left, origin.x + right)
    })
}

#[cfg(feature = "pdf")]
pub(crate) fn drawn_side(table: &Table, row: usize, x: f64) -> (f64, f64) {
    let half = table
        .grid
        .iter()
        .enumerate()
        .filter(|(_, at)| (*at - x).abs() <= EPSILON)
        .filter_map(|(line, _)| table.edges.vertical(row, line))
        .map(|border| border.drawn_thickness() / 2.0)
        .fold(0.0, f64::max);
    let at = x + table.shift;
    (at - half, at + half)
}

fn strokes(
    origin: Point,
    table: &Table,
    row: usize,
    slice: &RowSlice,
    x: impl Fn(usize) -> (f64, f64),
) -> Vec<Stroke> {
    let columns = table.grid.len().saturating_sub(1);
    let mut out = Vec::new();
    let bottom = origin.y + slice.height;
    let mut across = |y: f64, up: bool, outer: bool, edge: &dyn Fn(usize) -> Option<Border>| {
        let mut column = 0;
        while column < columns {
            let Some(border) = edge(column) else {
                column += 1;
                continue;
            };
            let start = column;
            while column < columns && edge(column) == Some(border) {
                column += 1;
            }
            let inner = !outer && border.style != BorderStyle::Double;
            let from = x(start);
            let to = x(column);
            let span = (
                if inner && start == 0 { from.1 } else { from.0 },
                if inner && column == columns {
                    to.0
                } else {
                    to.1
                },
            );
            out.push(Stroke::on(true, y, span, border, up));
        }
    };
    match slice.top {
        TopEdge::Row => across(origin.y, false, row == 0, &|c| {
            table.edges.horizontal(row, c)
        }),
        TopEdge::Table => across(origin.y, false, true, &|c| table.edges.cut(row, c, true)),
        TopEdge::Header => {}
    }
    if slice.ends_page {
        across(bottom, true, true, &|c| table.edges.cut(row, c, false));
    } else {
        let last = row + 1 == table.rows.len();
        across(bottom, last, last, &|c| table.edges.horizontal(row + 1, c));
    }
    for line in (0..=columns).filter(|_| slice.height > EPSILON) {
        if let Some(border) = table.edges.vertical(row, line) {
            out.push(Stroke::on(
                false,
                x(line).0,
                (origin.y, bottom),
                border,
                false,
            ));
        }
    }
    out
}
