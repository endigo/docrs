//! Header and footer objects the body's lines wrap beside: square, tight
//! and through wrapping that leaves a side of the column. Word for Mac
//! narrows each body line whose box crosses the object and its distance
//! from text to the column beside it, in any compatibility mode
//! (`bw01` to `bw23`).

use super::anchor::{Contour, Keeps};
use super::flow::EPSILON;
use super::furniture::Floating;

/// Which sides of an object text takes: `wrapText`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Both,
    Left,
    Right,
    Largest,
}

impl Side {
    fn of(wrap_text: Option<&str>) -> Side {
        match wrap_text {
            Some("left") => Side::Left,
            Some("right") => Side::Right,
            Some("largest") => Side::Largest,
            _ => Side::Both,
        }
    }
}

/// An object the body's lines wrap beside, in points from the page's
/// top-left corner.
#[derive(Debug, Clone)]
pub(crate) struct Obstacle {
    top: f64,
    bottom: f64,
    /// Its extent across the page with its distance from text.
    left: f64,
    right: f64,
    /// Its wrap polygon, which gives the extent across each line.
    contour: Option<Contour>,
    side: Side,
}

impl Obstacle {
    /// The obstacle `floating` makes, when the body wraps beside it:
    /// `contour` is its polygon when it leaves a side of the column.
    pub(crate) fn of(floating: &Floating, contour: Option<&Contour>) -> Option<Self> {
        let side = Side::of(floating.anchor.wrap_text);
        match (floating.keeps, contour) {
            (Keeps::Beside, _) => {
                let (top, bottom) = floating.reach();
                let [_, _, before, after] = floating.anchor.distance;
                let bounds = floating.bounds;
                Some(Obstacle {
                    top,
                    bottom,
                    left: bounds.x - before,
                    right: bounds.x + bounds.width + after,
                    contour: None,
                    side,
                })
            }
            (Keeps::Contour, Some(contour)) => Some(Obstacle {
                top: contour.top(),
                bottom: contour.bottom(),
                left: f64::NEG_INFINITY,
                right: f64::INFINITY,
                contour: Some(contour.clone()),
                side,
            }),
            _ => None,
        }
    }

    /// The work of testing a line against it.
    fn cost(&self) -> u64 {
        self.contour.as_ref().map_or(1, Contour::points)
    }

    /// Its extent across a line from `top`, `height` tall; `None` when it
    /// does not reach the line.
    pub(crate) fn across(&self, top: f64, height: f64) -> Option<(f64, f64)> {
        if top >= self.bottom - EPSILON || top + height <= self.top + EPSILON {
            return None;
        }
        match &self.contour {
            Some(contour) => contour.across(top + EPSILON, top + height - EPSILON),
            None => Some((self.left, self.right)),
        }
    }

    pub(crate) fn bottom(&self) -> f64 {
        self.bottom
    }
}

/// The room a page's obstacles leave the body's lines from `top` down.
pub(crate) struct Lanes<'a> {
    obstacles: &'a [Obstacle],
    /// The column, across the page.
    column: (f64, f64),
    top: f64,
    /// The body's bottom: lines below it are on the next page.
    bottom: f64,
    /// The first line's height across the column.
    pub height: f64,
    pub work: u64,
    /// A line was narrowed or moved down.
    pub touched: bool,
}

impl<'a> Lanes<'a> {
    /// Lanes for lines from `top` to `bottom`, the first `height` tall
    /// across the column.
    pub(crate) fn new(
        obstacles: &'a [Obstacle],
        column: (f64, f64),
        (top, bottom): (f64, f64),
        height: f64,
    ) -> Self {
        Lanes {
            obstacles,
            column,
            top,
            bottom,
            height,
            work: 0,
            touched: false,
        }
    }

    /// The column's stretches, from its left edge, that a line `offset`
    /// below the first, `height` tall, may hold; `None` when no obstacle
    /// reaches it.
    pub(crate) fn room(&mut self, offset: f64, height: f64) -> Option<Vec<(f64, f64)>> {
        let (left, right) = self.column;
        let top = self.top + offset;
        if top >= self.bottom {
            return None;
        }
        let mut stretches = vec![(left, right)];
        let mut reached = false;
        for obstacle in self.obstacles {
            self.work += obstacle.cost();
            let Some((start, end)) = obstacle.across(top, height) else {
                continue;
            };
            reached = true;
            let (takes_left, takes_right) = match obstacle.side {
                Side::Both => (true, true),
                Side::Left => (true, false),
                Side::Right => (false, true),
                Side::Largest => {
                    let left_room = start - left;
                    (left_room >= right - end, left_room < right - end)
                }
            };
            let open = |(a, b): (f64, f64), kept: bool| (kept && b - a > EPSILON).then_some((a, b));
            stretches = stretches
                .into_iter()
                .flat_map(|(a, b)| {
                    let before = open((a, b.min(start)), takes_left);
                    let after = open((a.max(end), b), takes_right);
                    before.into_iter().chain(after)
                })
                .collect();
        }
        if !reached {
            return None;
        }
        self.touched = true;
        Some(
            stretches
                .into_iter()
                .map(|(a, b)| (a - left, b - left))
                .collect(),
        )
    }
}

/// The stretches a row of text from `start` to `limit` (from the column's
/// left) holds, left to right, within the indents (`bw13`): from the first
/// that holds its first word, `word` wide (`bw09`, `bw24`); none when no
/// stretch does. Word fills each in turn (`bw05`).
pub(crate) fn row(
    stretches: &[(f64, f64)],
    (start, limit): (f64, f64),
    word: f64,
) -> Vec<(f64, f64)> {
    let mut row: Vec<_> = stretches
        .iter()
        .map(|&(a, b)| (a.max(start), b.min(limit)))
        .filter(|(a, b)| b - a > EPSILON)
        .collect();
    let first = row.iter().position(|(a, b)| holds(*a, *b, word));
    row.drain(..first.unwrap_or(row.len()));
    row
}

/// Whether the stretch from `a` to `b` holds a word `word` wide.
pub(crate) fn holds(a: f64, b: f64, word: f64) -> bool {
    b - a >= word - EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(left: f64, right: f64, side: Side) -> Obstacle {
        Obstacle {
            top: 40.0,
            bottom: 120.0,
            left,
            right,
            contour: None,
            side,
        }
    }

    fn room(obstacle: Obstacle, top: f64) -> Option<Vec<(f64, f64)>> {
        let obstacles = [obstacle];
        Lanes::new(&obstacles, (72.0, 524.0), (top, 769.9), 12.65).room(0.0, 12.65)
    }

    #[test]
    fn a_line_crossing_the_object_keeps_the_column_beside_it() {
        // `bw01`, `bw02`: the picture from 380 (371 with distL) to 530.
        assert_eq!(
            room(square(371.0, 539.0, Side::Both), 72.0),
            Some(vec![(0.0, 299.0)])
        );
        assert_eq!(
            room(square(11.0, 179.0, Side::Both), 72.0),
            Some(vec![(107.0, 452.0)])
        );
        // `bw11`, `bw12`: half a point of overlap narrows a line, none does not.
        assert!(room(square(371.0, 539.0, Side::Both), 119.5).is_some());
        assert_eq!(room(square(371.0, 539.0, Side::Both), 120.0), None);
        assert!(room(square(371.0, 539.0, Side::Both), 27.85).is_some());
    }

    #[test]
    fn wrap_text_names_the_sides_text_takes() {
        // `bw05` to `bw08`: the picture from 241 to 359.
        let sides = |side| room(square(241.0, 359.0, side), 72.0).unwrap();
        assert_eq!(sides(Side::Both), vec![(0.0, 169.0), (287.0, 452.0)]);
        assert_eq!(sides(Side::Left), vec![(0.0, 169.0)]);
        assert_eq!(sides(Side::Right), vec![(287.0, 452.0)]);
        assert_eq!(sides(Side::Largest), vec![(0.0, 169.0)]);
    }

    #[test]
    fn a_row_starts_in_the_first_stretch_its_first_word_fits() {
        let both = [(0.0, 169.0), (426.3, 451.3)];
        assert_eq!(row(&both, (0.0, 451.3), 30.0), both.to_vec());
        assert_eq!(row(&both, (0.0, 451.3), 170.0), Vec::new());
        // `bw09`: a 25 pt stretch holds a 22.6 pt word, not a 26 pt one.
        assert_eq!(row(&both[1..], (0.0, 451.3), 22.64), vec![(426.3, 451.3)]);
        assert_eq!(row(&both[1..], (0.0, 451.3), 26.0), Vec::new());
        // `bw13`: the indents hold within the stretch.
        assert_eq!(
            row(&[(107.0, 451.3)], (30.0, 431.3), 10.0),
            vec![(107.0, 431.3)]
        );
    }
}
