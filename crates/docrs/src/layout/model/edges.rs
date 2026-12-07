use std::cmp::Ordering;

use super::colour::{Colour, Rgb};
use super::look::{Border, BorderStyle, Edge};

#[derive(Debug, Clone, Copy)]
pub(super) struct GridCell {
    pub(super) column: usize,
    pub(super) span: usize,
    pub(super) merged_up: bool,
    pub(super) edges: [Edge; 4],
    pub(super) cut: [Edge; 2],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edges {
    columns: usize,
    horizontal: Vec<Option<Border>>,
    cut: Vec<[Option<Border>; 2]>,
    vertical: Vec<Option<Border>>,
}

impl Edges {
    pub fn horizontal(&self, line: usize, column: usize) -> Option<Border> {
        self.horizontal
            .get(line * self.columns + column)
            .copied()
            .flatten()
    }

    pub fn cut(&self, row: usize, column: usize, top: bool) -> Option<Border> {
        self.cut
            .get(row * self.columns + column)
            .and_then(|edges| edges[usize::from(!top)])
    }

    pub fn vertical(&self, row: usize, line: usize) -> Option<Border> {
        self.vertical
            .get(row * (self.columns + 1) + line)
            .copied()
            .flatten()
    }

    pub(super) fn unmeasured_join(&self, rows: usize) -> bool {
        (0..=rows).any(|line| {
            (0..=self.columns).any(|column| {
                let horizontal = [column.checked_sub(1), Some(column)]
                    .map(|c| c.filter(|c| *c < self.columns))
                    .map(|c| c.and_then(|c| self.horizontal(line, c)));
                let vertical = [line.checked_sub(1), Some(line)]
                    .map(|row| row.and_then(|row| self.vertical(row, column)));
                unlike_compound(&horizontal, &vertical)
            })
        })
    }

    pub(super) fn resolve(rows: &[Vec<GridCell>], columns: usize) -> Edges {
        let covering = covering(rows, columns + 1);
        let at = |row: usize, column: usize| {
            covering
                .get(row * (columns + 1) + column)
                .copied()
                .flatten()
        };
        let mut horizontal = Vec::with_capacity((rows.len() + 1) * columns);
        for line in 0..=rows.len() {
            for column in 0..columns {
                let above = line.checked_sub(1).and_then(|row| at(row, column));
                let below = at(line, column);
                horizontal.push(match (above, below) {
                    (Some(_), Some(below)) if below.merged_up => None,
                    (above, below) => {
                        conflict(above.map(|c| c.edges[2]), below.map(|c| c.edges[0]))
                    }
                });
            }
        }
        let cut = (0..rows.len())
            .flat_map(|row| (0..columns).map(move |column| (row, column)))
            .map(|(row, column)| {
                at(row, column).map_or([None, None], |cell| {
                    cell.cut.map(|edge| conflict(Some(edge), None))
                })
            })
            .collect();
        let mut vertical = Vec::with_capacity(rows.len() * (columns + 1));
        for row in 0..rows.len() {
            for line in 0..=columns {
                let left = line.checked_sub(1).and_then(|column| at(row, column));
                let right = at(row, line);
                vertical.push(match (left, right) {
                    (Some(left), Some(right)) if left.column == right.column => None,
                    (left, right) => conflict(left.map(|c| c.edges[3]), right.map(|c| c.edges[1])),
                });
            }
        }
        Edges {
            columns,
            horizontal,
            cut,
            vertical,
        }
    }
}

fn unlike_compound(horizontal: &[Option<Border>], vertical: &[Option<Border>]) -> bool {
    let present = || horizontal.iter().chain(vertical).flatten();
    let crossing = horizontal.iter().any(Option::is_some) && vertical.iter().any(Option::is_some);
    let compound = present().find(|b| matches!(b.style, BorderStyle::Double | BorderStyle::Triple));
    crossing
        && compound.is_some_and(|first| {
            first.style == BorderStyle::Triple
                || present().any(|b| (b.style, b.width) != (first.style, first.width))
        })
}

fn covering(rows: &[Vec<GridCell>], width: usize) -> Vec<Option<&GridCell>> {
    let mut out = vec![None; rows.len() * width];
    for (row, cells) in out.chunks_mut(width).zip(rows) {
        for cell in cells {
            let end = (cell.column + cell.span).min(width);
            for slot in &mut row[cell.column.min(end)..end] {
                slot.get_or_insert(cell);
            }
        }
    }
    out
}

fn conflict(first: Option<Edge>, second: Option<Edge>) -> Option<Border> {
    let line = |edge: Option<Edge>| match edge {
        Some(Edge::Line(border)) => Some(border),
        _ => None,
    };
    match (line(first), line(second)) {
        (Some(a), Some(b)) => Some(if rank(&b, &a).is_gt() { b } else { a }),
        (a, b) => a.or(b),
    }
}

pub(crate) fn rank(a: &Border, b: &Border) -> Ordering {
    let precedence = |style: BorderStyle| match style {
        BorderStyle::Double => 0,
        other => other.precedence() + 1,
    };
    weight(a)
        .cmp(&weight(b))
        .then(precedence(b.style).cmp(&precedence(a.style)))
        .then(brightness(b.colour).cmp(&brightness(a.colour)))
}

fn weight(border: &Border) -> u32 {
    if border.hairline {
        return 0;
    }
    border
        .style
        .number()
        .map_or(1, |number| (border.width * 8.0).round() as u32 * number)
}

fn brightness(colour: Colour) -> (u32, u32, u32) {
    let Rgb { r, g, b } = match colour {
        Colour::Rgb(rgb) => rgb,
        _ => Rgb::BLACK,
    };
    let (r, g, b) = (u32::from(r), u32::from(g), u32::from(b));
    (r + b + 2 * g, b + 2 * g, g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(style: BorderStyle, eighths: f64, colour: &str) -> Edge {
        Edge::Line(Border {
            style,
            width: eighths / 8.0,
            space: 0.0,
            colour: Rgb::hex(colour).map_or(Colour::Auto, Colour::Rgb),
            hairline: false,
        })
    }

    fn winner(a: Edge, b: Edge) -> Option<(BorderStyle, f64, Colour)> {
        let both = [conflict(Some(a), Some(b)), conflict(Some(b), Some(a))];
        assert_eq!(both[0], both[1], "the order does not matter");
        both[0].map(|border| (border.style, border.width * 8.0, border.colour))
    }

    #[test]
    fn the_heavier_drawn_border_wins_then_the_earlier_style_then_the_darker_colour() {
        use BorderStyle::*;
        let red = Colour::Rgb(Rgb::hex("FF0000").unwrap());
        let cases = [
            (
                line(Single, 4.0, "000000"),
                line(Single, 12.0, "000000"),
                (Single, 12.0),
            ),
            (
                line(Double, 4.0, "000000"),
                line(Single, 8.0, "000000"),
                (Double, 4.0),
            ),
            (
                line(Double, 4.0, "000000"),
                line(Single, 12.0, "000000"),
                (Double, 4.0),
            ),
            (
                line(Double, 4.0, "000000"),
                line(Single, 18.0, "000000"),
                (Single, 18.0),
            ),
            (
                line(Dotted, 24.0, "000000"),
                line(Single, 2.0, "000000"),
                (Single, 2.0),
            ),
            (
                line(Thick, 4.0, "000000"),
                line(Single, 8.0, "000000"),
                (Single, 8.0),
            ),
        ];
        for (a, b, (style, eighths)) in cases {
            let (got_style, got_eighths, _) = winner(a, b).unwrap();
            assert_eq!((got_style, got_eighths), (style, eighths), "{a:?} {b:?}");
        }
        assert_eq!(
            winner(line(Single, 8.0, "0000FF"), line(Single, 8.0, "FF0000")).map(|w| w.2),
            Some(red)
        );
        assert_eq!(
            winner(line(Single, 8.0, "00FF00"), line(Single, 8.0, "FF00FF")).map(|w| w.2),
            Some(Colour::Rgb(Rgb::hex("FF00FF").unwrap())),
            "green counts twice"
        );
        assert_eq!(
            winner(
                line(Single, 8.0, "FFFFFF"),
                Edge::Line(Border {
                    colour: Colour::Auto,
                    ..match line(Single, 8.0, "000000") {
                        Edge::Line(border) => border,
                        _ => unreachable!(),
                    }
                })
            )
            .map(|w| w.2),
            Some(Colour::Auto),
            "automatic is black"
        );
    }

    #[test]
    fn a_hairline_loses_to_a_sized_border_and_beats_none() {
        let hairline = Edge::Line(Border {
            hairline: true,
            ..match line(BorderStyle::Single, 2.0, "000000") {
                Edge::Line(border) => border,
                _ => unreachable!(),
            }
        });
        let thin = line(BorderStyle::Single, 2.0, "FF0000");
        assert_eq!(
            winner(hairline, thin).map(|w| w.2),
            Some(Colour::Rgb(Rgb::hex("FF0000").unwrap()))
        );
        assert!(winner(hairline, Edge::None).is_some());
    }

    #[test]
    fn none_and_nil_yield() {
        let single = line(BorderStyle::Single, 4.0, "000000");
        assert!(winner(Edge::None, single).is_some());
        assert!(winner(Edge::Nil, single).is_some());
        assert_eq!(winner(Edge::Nil, Edge::Nil), None);
        assert_eq!(winner(Edge::None, Edge::None), None);
        assert_eq!(conflict(None, Some(single)), conflict(Some(single), None));
    }

    #[test]
    fn spans_and_merges_remove_inner_edges() {
        let single = line(BorderStyle::Single, 4.0, "000000");
        let cell = |column, span, merged_up| GridCell {
            column,
            span,
            merged_up,
            edges: [single; 4],
            cut: [single, Edge::None],
        };
        let rows = [
            vec![cell(0, 2, false), cell(2, 1, false)],
            vec![cell(0, 2, false), cell(2, 1, true)],
        ];
        let edges = Edges::resolve(&rows, 3);
        assert!(edges.vertical(0, 1).is_none(), "inside the span");
        assert!(edges.vertical(0, 2).is_some());
        assert!(
            edges.horizontal(1, 2).is_none(),
            "inside the vertical merge"
        );
        assert!(edges.cut(1, 2, true).is_some() && edges.cut(1, 2, false).is_none());
        assert!(edges.horizontal(1, 0).is_some());
        assert!(
            (0..3).all(|c| edges.horizontal(0, c).is_some() && edges.horizontal(2, c).is_some())
        );
        assert!(edges.vertical(1, 0).is_some() && edges.vertical(1, 3).is_some());
    }
}
