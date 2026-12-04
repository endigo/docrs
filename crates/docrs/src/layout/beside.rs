use super::anchor::{Contour, Keeps};
use super::flow::EPSILON;
use super::furniture::Floating;
use super::model::StoryId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Both,
    Left,
    Right,
    Largest,
    Other,
}

impl Side {
    pub(crate) fn read(wrap_text: &str) -> Side {
        match wrap_text {
            "bothSides" => Side::Both,
            "left" => Side::Left,
            "right" => Side::Right,
            "largest" => Side::Largest,
            _ => Side::Other,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Side::Both => "bothSides",
            Side::Left => "left",
            Side::Right => "right",
            Side::Largest => "largest",
            Side::Other => "other",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Obstacle {
    top: f64,
    bottom: f64,
    shape: Shape,
    side: Side,
    pub story: StoryId,
}

#[derive(Debug, Clone)]
enum Shape {
    Box(f64, f64),
    Contour(Contour),
}

impl Obstacle {
    pub(crate) fn of(
        floating: &Floating,
        contour: Option<&Contour>,
        story: StoryId,
    ) -> Option<Self> {
        let side = floating.anchor.wrap_text.unwrap_or(Side::Both);
        match (floating.keeps, contour) {
            (Keeps::Beside, _) => {
                let (top, bottom) = floating.reach();
                let [_, _, before, after] = floating.anchor.distance;
                let bounds = floating.bounds;
                let extent = (bounds.x - before, bounds.x + bounds.width + after);
                Some(Obstacle {
                    top,
                    bottom,
                    shape: Shape::Box(extent.0, extent.1),
                    side,
                    story,
                })
            }
            (Keeps::ContourSide, Some(contour)) => Some(Obstacle {
                top: contour.top(),
                bottom: contour.bottom(),
                shape: Shape::Contour(contour.clone()),
                side,
                story,
            }),
            _ => None,
        }
    }

    pub(crate) fn cost(&self) -> u64 {
        match &self.shape {
            Shape::Box(..) => 1,
            Shape::Contour(contour) => contour.points(),
        }
    }

    pub(crate) fn across(&self, top: f64, height: f64) -> Option<(f64, f64)> {
        if top >= self.bottom - EPSILON || top + height <= self.top + EPSILON {
            return None;
        }
        match &self.shape {
            Shape::Contour(contour) => contour.across(top + EPSILON, top + height - EPSILON),
            Shape::Box(left, right) => Some((*left, *right)),
        }
    }

    pub(crate) fn bottom(&self) -> f64 {
        self.bottom
    }

    #[cfg(test)]
    pub(crate) fn boxed((top, bottom): (f64, f64), (left, right): (f64, f64)) -> Obstacle {
        Obstacle {
            top,
            bottom,
            shape: Shape::Box(left, right),
            side: Side::Both,
            story: StoryId::Body,
        }
    }

    fn is_box(&self) -> bool {
        matches!(self.shape, Shape::Box(..))
    }
}

pub(crate) struct Lanes<'a> {
    obstacles: &'a [Obstacle],
    column: (f64, f64),
    top: f64,
    bottom: f64,
    pub above: f64,
    pub height: f64,
    pub work: u64,
    budget: u64,
    pub touched: bool,
    pub unplaced: bool,
}

impl<'a> Lanes<'a> {
    pub(crate) fn new(
        obstacles: &'a [Obstacle],
        column: (f64, f64),
        (top, bottom): (f64, f64),
        (above, height): (f64, f64),
        budget: u64,
    ) -> Self {
        Lanes {
            obstacles,
            column,
            top,
            bottom,
            above,
            height,
            work: 0,
            budget,
            touched: false,
            unplaced: false,
        }
    }

    pub(crate) fn room(&mut self, offset: f64, height: f64) -> Option<Vec<(f64, f64)>> {
        let (left, right) = self.column;
        let top = self.top + offset;
        if top >= self.bottom || self.work > self.budget {
            return None;
        }
        let mut stretches = vec![(left, right)];
        let mut reached = false;
        for obstacle in self.obstacles {
            self.work += obstacle.cost() + stretches.len() as u64;
            let Some((start, end)) = obstacle.across(top, height) else {
                continue;
            };
            reached = true;
            let (takes_left, takes_right) = match obstacle.side {
                Side::Both | Side::Other => (true, true),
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

    pub(crate) fn next_offset(&mut self, offset: f64, height: f64, first: bool) -> Option<f64> {
        let top = self.top + offset;
        let above = if first { self.above } else { 0.0 };
        let below_box = self
            .obstacles
            .iter()
            .filter(|obstacle| obstacle.is_box() && obstacle.across(top, height).is_some())
            .map(|obstacle| obstacle.bottom - self.top + above)
            .fold(None, |lowest: Option<f64>, bottom| {
                Some(lowest.map_or(bottom, |l| l.max(bottom)))
            });
        self.work += self.obstacles.len() as u64;
        let next = below_box.unwrap_or(offset + height + above);
        (self.top + next < self.bottom).then_some(next)
    }
}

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
            shape: Shape::Box(left, right),
            side,
            story: StoryId::Body,
        }
    }

    fn lanes(obstacles: &[Obstacle], top: f64) -> Lanes<'_> {
        Lanes::new(
            obstacles,
            (72.0, 524.0),
            (top, 769.9),
            (12.0, 12.65),
            u64::MAX,
        )
    }

    fn room(obstacle: Obstacle, top: f64) -> Option<Vec<(f64, f64)>> {
        lanes(&[obstacle], top).room(0.0, 12.65)
    }

    #[test]
    fn a_line_crossing_the_object_keeps_the_column_beside_it() {
        assert_eq!(
            room(square(371.0, 539.0, Side::Both), 72.0),
            Some(vec![(0.0, 299.0)])
        );
        assert_eq!(
            room(square(11.0, 179.0, Side::Both), 72.0),
            Some(vec![(107.0, 452.0)])
        );
        assert!(room(square(371.0, 539.0, Side::Both), 119.5).is_some());
        assert_eq!(room(square(371.0, 539.0, Side::Both), 120.0), None);
        assert!(room(square(371.0, 539.0, Side::Both), 27.85).is_some());
    }

    #[test]
    fn wrap_text_names_the_sides_text_takes() {
        let sides = |side| room(square(241.0, 359.0, side), 72.0).unwrap();
        assert_eq!(sides(Side::Both), vec![(0.0, 169.0), (287.0, 452.0)]);
        assert_eq!(sides(Side::Left), vec![(0.0, 169.0)]);
        assert_eq!(sides(Side::Right), vec![(287.0, 452.0)]);
        assert_eq!(sides(Side::Largest), vec![(0.0, 169.0)]);
        let right_larger = room(square(171.0, 289.0, Side::Largest), 72.0).unwrap();
        assert_eq!(right_larger, vec![(217.0, 452.0)]);
    }

    #[test]
    fn a_contour_narrows_each_line_by_its_polygon_across_it() {
        let triangle = Contour::from_points(
            vec![(400.0, 40.0), (300.0, 140.0), (500.0, 140.0)],
            [9.0, 9.0],
        );
        let obstacle = Obstacle {
            top: 40.0,
            bottom: 140.0,
            shape: Shape::Contour(triangle),
            side: Side::Both,
            story: StoryId::Body,
        };
        let obstacles = [obstacle];
        let mut lanes = lanes(&obstacles, 72.0);
        let high = lanes.room(0.0, 12.65).unwrap();
        assert!((high[0].1 - (355.35 - 9.0 - 72.0)).abs() < 0.05, "{high:?}");
        let low = lanes.room(50.6, 12.65).unwrap();
        assert!(low[0].1 < high[0].1 - 40.0, "{low:?}");
    }

    #[test]
    fn a_line_with_no_room_goes_below_a_box_or_steps_past_a_contour() {
        let gap = |shape| Obstacle {
            top: 40.0,
            bottom: 120.0,
            shape,
            side: Side::Both,
            story: StoryId::Body,
        };
        let boxed = [gap(Shape::Box(112.0, 523.3))];
        assert_eq!(
            lanes(&boxed, 84.0).next_offset(0.0, 12.65, true),
            Some(48.0)
        );
        assert_eq!(
            lanes(&boxed, 84.0).next_offset(0.0, 12.65, false),
            Some(36.0)
        );
        let polygon = Contour::from_points(
            vec![(121.0, 40.0), (121.0, 120.0), (514.3, 120.0), (514.3, 40.0)],
            [9.0, 9.0],
        );
        let contour = [gap(Shape::Contour(polygon))];
        assert_eq!(
            lanes(&contour, 84.0).next_offset(0.0, 12.65, true),
            Some(24.65)
        );
        let tall = [Obstacle {
            bottom: 800.0,
            ..gap(Shape::Box(112.0, 523.3))
        }];
        assert_eq!(lanes(&tall, 84.0).next_offset(0.0, 12.65, true), None);
    }

    #[test]
    fn a_row_starts_in_the_first_stretch_its_first_word_fits() {
        let both = [(0.0, 169.0), (426.3, 451.3)];
        assert_eq!(row(&both, (0.0, 451.3), 30.0), both.to_vec());
        assert_eq!(row(&both, (0.0, 451.3), 170.0), Vec::new());
        assert_eq!(row(&both[1..], (0.0, 451.3), 22.64), vec![(426.3, 451.3)]);
        assert_eq!(row(&both[1..], (0.0, 451.3), 26.0), Vec::new());
        assert_eq!(
            row(&[(107.0, 451.3)], (30.0, 431.3), 10.0),
            vec![(107.0, 431.3)]
        );
    }
}
