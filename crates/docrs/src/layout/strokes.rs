//! The border lines a table row part draws.

use super::flow::{EPSILON, Point, RowSlice, TopEdge};
use super::model::{Border, BorderStyle, Table};

/// A border line on a grid line, from `from` to `to` (left to right or top
/// down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stroke {
    pub from: Point,
    pub to: Point,
    pub border: Border,
    /// Inside the row above the line: the table's bottom, and the one a
    /// page ends with.
    pub up: bool,
}

impl Stroke {
    /// On the horizontal (else vertical) grid line at `at`, from `from` to
    /// `to` along it.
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

/// The borders of row `row`'s part `slice` with its top-left at `origin`,
/// on their grid lines: the edge above it and below it (the table's top and
/// bottom where a page break falls), and the vertical edges beside its
/// cells.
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

/// [`row_strokes`] where Word draws them: each vertical line centred half
/// the left border right of its grid line, and the horizontal ones from the
/// first's left side to the last's right side.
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

/// Where row `row`'s side border at `x` from the table's left, on its grid,
/// starts and ends; both the same where there is none.
#[cfg(feature = "pdf")]
pub(crate) fn drawn_side(table: &Table, row: usize, x: f64) -> (f64, f64) {
    // Columns of no width put several grid lines on one place.
    let half = table
        .grid
        .iter()
        .enumerate()
        .filter(|(_, at)| (*at - x).abs() <= EPSILON)
        .filter_map(|(line, _)| table.edges.vertical(row, line))
        .map(|border| border.thickness() / 2.0)
        .fold(0.0, f64::max);
    let at = x + table.shift;
    (at - half, at + half)
}

/// `x`: where a vertical grid line's border starts and ends.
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
    // The table's top and bottom, and those a page break draws, cover the
    // corners; a line between rows stops at the outer sides unless it is a
    // double, which opens into them.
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
    // A part with no height has no sides; nor would they read as vertical.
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
