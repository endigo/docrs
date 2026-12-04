use super::flow::{EPSILON, Line, Point};
use super::model::{Anchor, BoxFrame, Model, Object, Page, Para, Place, Relative, StoryId, Wrap};
use crate::Result;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Framed {
    pub rect: Rect,
    pub frame: BoxFrame,
    pub behind: bool,
    pub order: u32,
}

pub(crate) struct Spot<'a> {
    pub page: &'a Page,
    pub column: f64,
    pub column_width: f64,
    pub odd: bool,
    pub para_top: f64,
    pub line_top: f64,
    pub line_height: f64,
    pub character: f64,
    pub margin_top: f64,
}

pub(crate) fn on_line<'p>(para: &'p Para, line: &Line) -> impl Iterator<Item = &'p Anchor> {
    let (start, end) = (line.pieces.start, line.pieces.end);
    let last = line.ends(para);
    para.anchors
        .iter()
        .filter(move |anchor| anchor.piece >= start && (anchor.piece < end || last))
}

pub(crate) fn is_furniture(story: StoryId) -> bool {
    matches!(story, StoryId::Header(_) | StoryId::Footer(_))
}

pub(crate) struct Placed<'p> {
    pub anchor: &'p Anchor,
    pub rect: Rect,
    pub furniture: bool,
}

#[derive(Default)]
pub(crate) struct Placer {
    para_top: Option<ParaTop>,
    moved: f64,
    margin_top: Option<f64>,
}

#[derive(Clone, Copy)]
struct ParaTop {
    story: StoryId,
    para: usize,
    end: u32,
    top: f64,
    bottom: f64,
}

impl Placer {
    pub(crate) fn new_page(&mut self) {
        self.para_top = None;
        self.margin_top = None;
    }

    pub(crate) fn margin_from(&mut self, top: f64) {
        self.margin_top = Some(top);
    }

    pub(crate) fn lines_moved(&mut self, by: f64) {
        self.moved = by;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line<'p>(
        &mut self,
        page: &Page,
        odd: bool,
        model: &Model,
        at: Point,
        para: &'p Para,
        line: &Line,
        origins: &[f64],
    ) -> Vec<Placed<'p>> {
        let (start, end) = (line.pieces.start, line.pieces.end);
        let key = (para.story, std::ptr::from_ref(para) as usize);
        let line_top = at.y - self.moved;
        let para_top = match self.para_top {
            Some(top) if start > 0 && (top.story, top.para) == key && top.end == start => top.top,
            _ if start == 0 && is_furniture(para.story) => {
                let previous = self.para_top.filter(|top| top.story == para.story);
                self::para_top(para, line_top, previous.map(|top| top.bottom))
            }
            _ => line_top,
        };
        self.para_top = Some(ParaTop {
            story: para.story,
            para: key.1,
            end,
            top: para_top,
            bottom: line_top + line.height,
        });
        let furniture = is_furniture(para.story);
        on_line(para, line)
            .map(|anchor| {
                let character = origins
                    .get((anchor.piece - start) as usize)
                    .map_or(line.start + line.width, |x| *x);
                let spot = Spot {
                    page,
                    column: at.x,
                    column_width: if furniture {
                        page.text_width
                    } else {
                        page.column
                    },
                    odd,
                    para_top,
                    line_top,
                    line_height: line.height,
                    character: at.x + character,
                    margin_top: self.margin_top.unwrap_or(page.top),
                };
                let object = &model.objects[anchor.object as usize];
                let rect = if furniture {
                    self::furniture(anchor, object, &spot, model.compat.mode_15()).0
                } else {
                    place(anchor, object, &spot)
                };
                Placed {
                    anchor,
                    rect,
                    furniture,
                }
            })
            .collect()
    }
}

pub(crate) fn place(anchor: &Anchor, object: &Object, spot: &Spot<'_>) -> Rect {
    let (x, width) = horizontal(anchor.x.from, spot);
    let (y, height) = vertical(anchor.y.from, spot);
    Rect {
        x: offset(anchor.x.place, x, width, object.width, spot.odd),
        y: offset(anchor.y.place, y, height, object.height, spot.odd),
        width: object.width,
        height: object.height,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keeps {
    Nothing,
    Band,
    ContourSpan,
    ContourSide,
    Beside,
}

impl Keeps {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Keeps::Nothing => "nothing",
            Keeps::Band => "band",
            Keeps::ContourSpan | Keeps::ContourSide => "contour",
            Keeps::Beside => "beside",
        }
    }
}

pub(crate) fn furniture(
    anchor: &Anchor,
    object: &Object,
    spot: &Spot<'_>,
    mode_15: bool,
) -> (Rect, Rect, Keeps, Option<Rc<Contour>>) {
    let rect = place(anchor, object, spot);
    let bounds = with_effect(rect, object);
    let (keeps, contour) = keeps(anchor, rect, bounds, spot);
    if keeps != Keeps::Band {
        return (rect, bounds, keeps, contour);
    }
    let above_kept = mode_15 && rect.height <= spot.page.height && rect.y < -EPSILON;
    let y = rect.y.min(spot.page.height - rect.height);
    let y = if above_kept { y } else { y.max(0.0) };
    let moved = |r: Rect| Rect {
        y: r.y + y - rect.y,
        ..r
    };
    (moved(rect), moved(bounds), keeps, None)
}

fn with_effect(rect: Rect, object: &Object) -> Rect {
    let [left, top, right, bottom] = object.effect;
    Rect {
        x: rect.x - left,
        y: rect.y - top,
        width: rect.width + left + right,
        height: rect.height + top + bottom,
    }
}

fn keeps(
    anchor: &Anchor,
    rect: Rect,
    bounds: Rect,
    spot: &Spot<'_>,
) -> (Keeps, Option<Rc<Contour>>) {
    let left = spot.page.left;
    let right = left + spot.column_width;
    let [_, _, before, after] = anchor.distance;
    let overlaps =
        bounds.x - before < right - EPSILON && bounds.x + bounds.width + after > left + EPSILON;
    let spans = anchor.x.from != Relative::Character
        && bounds.x - before <= left + EPSILON
        && bounds.x + bounds.width + after >= right - EPSILON;
    let kept = |keeps| (keeps, None);
    match anchor.wrap {
        Wrap::Contour => {
            let contour = Contour::new(anchor, rect);
            match contour.across(contour.top(), contour.bottom()) {
                Some((start, end)) if start < right - EPSILON && end > left + EPSILON => {
                    let keeps = if start <= left + EPSILON && end >= right - EPSILON {
                        Keeps::ContourSpan
                    } else {
                        Keeps::ContourSide
                    };
                    (keeps, Some(Rc::new(contour)))
                }
                _ => kept(Keeps::Nothing),
            }
        }
        Wrap::TopAndBottom if overlaps => kept(Keeps::Band),
        Wrap::Square if spans => kept(Keeps::Band),
        Wrap::Square if overlaps => kept(Keeps::Beside),
        Wrap::None | Wrap::TopAndBottom | Wrap::Square => kept(Keeps::Nothing),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Contour {
    points: Vec<(f64, f64)>,
    beside: [f64; 2],
    top: f64,
    bottom: f64,
}

impl Contour {
    pub(crate) fn new(anchor: &Anchor, rect: Rect) -> Contour {
        const EXTENT: [(f64, f64); 4] = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
        let shares = if anchor.polygon.len() < 3 {
            &EXTENT[..]
        } else {
            &anchor.polygon[..]
        };
        let [_, _, left, right] = anchor.distance;
        let points = shares
            .iter()
            .map(|(x, y)| (rect.x + x * rect.width, rect.y + y * rect.height))
            .collect();
        Contour::from_points(points, [left, right])
    }

    pub(crate) fn from_points(points: Vec<(f64, f64)>, beside: [f64; 2]) -> Contour {
        let ys = || points.iter().map(|p| p.1);
        let top = ys().fold(f64::INFINITY, f64::min);
        let bottom = ys().fold(f64::NEG_INFINITY, f64::max);
        Contour {
            points,
            beside,
            top,
            bottom,
        }
    }

    pub(crate) fn points(&self) -> u64 {
        self.points.len() as u64
    }

    pub(crate) fn top(&self) -> f64 {
        self.top
    }

    pub(crate) fn bottom(&self) -> f64 {
        self.bottom
    }

    pub(crate) fn across(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let mut xs = Vec::new();
        for (i, &(x0, y0)) in self.points.iter().enumerate() {
            let (x1, y1) = self.points[(i + 1) % self.points.len()];
            if (top..=bottom).contains(&y0) {
                xs.push(x0);
            }
            for y in [top, bottom] {
                if (y0 - y) * (y1 - y) < 0.0 {
                    xs.push(x0 + (x1 - x0) * (y - y0) / (y1 - y0));
                }
            }
        }
        let start = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let end = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let [left, right] = self.beside;
        (start <= end).then_some((start - left, end + right))
    }
}

pub(crate) fn step_past(
    mut top: f64,
    step: f64,
    mut blocked: impl FnMut(f64) -> Result<bool>,
) -> Result<f64> {
    while step > EPSILON && blocked(top)? {
        top += step;
    }
    Ok(top)
}

pub(crate) fn para_top(para: &Para, line_top: f64, previous: Option<f64>) -> f64 {
    let before = match previous {
        Some(bottom) => para.before_spacing().min(line_top - bottom).max(0.0),
        None => para.opening_spacing(),
    };
    line_top - before
}

fn horizontal(from: Relative, spot: &Spot<'_>) -> (f64, f64) {
    let page = spot.page;
    let width = page.width;
    let left = page.left;
    let right = width - page.right;
    let left_margin = (0.0, left);
    let right_margin = (right, width - right);
    match from {
        Relative::Page => (0.0, width),
        Relative::Character => (spot.character, 0.0),
        Relative::Column => (spot.column, spot.column_width),
        Relative::LeftMargin => left_margin,
        Relative::RightMargin => right_margin,
        Relative::InsideMargin if spot.odd => left_margin,
        Relative::OutsideMargin if !spot.odd => left_margin,
        Relative::InsideMargin | Relative::OutsideMargin => right_margin,
        _ => (left, page.text_width),
    }
}

fn vertical(from: Relative, spot: &Spot<'_>) -> (f64, f64) {
    let page = spot.page;
    let height = page.height;
    let top_margin = (0.0, spot.margin_top);
    let bottom_margin = (height - page.bottom, page.bottom);
    match from {
        Relative::Page => (0.0, height),
        Relative::Paragraph => (spot.para_top, 0.0),
        Relative::Line => (spot.line_top, spot.line_height),
        Relative::TopMargin => top_margin,
        Relative::BottomMargin => bottom_margin,
        Relative::InsideMargin if spot.odd => top_margin,
        Relative::OutsideMargin if !spot.odd => top_margin,
        Relative::InsideMargin | Relative::OutsideMargin => bottom_margin,
        _ => (spot.margin_top, height - spot.margin_top - page.bottom),
    }
}

pub(crate) fn offset(place: Place, start: f64, size: f64, extent: f64, odd: bool) -> f64 {
    let end = start + size - extent;
    match place {
        Place::Offset(points) => start + points,
        Place::Share(share) => start + share * size,
        Place::Start => start,
        Place::Center => start + (size - extent) / 2.0,
        Place::End => end,
        Place::Inside if odd => start,
        Place::Outside if !odd => start,
        Place::Inside | Place::Outside => end,
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{ObjectKind, Position};
    use super::*;

    #[test]
    fn a_contour_runs_across_its_rows_slanted_edges_included() {
        let at = Position {
            from: Relative::Page,
            place: Place::Offset(0.0),
        };
        let triangle = Anchor {
            object: 0,
            id: None,
            piece: 0,
            x: at,
            y: at,
            behind: false,
            order: 0,
            wrap: Wrap::Contour,
            wrap_text: None,
            distance: [0.0, 0.0, 2.0, 3.0],
            polygon: vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
        };
        let rect = Rect {
            x: 100.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let contour = Contour::new(&triangle, rect);
        assert_eq!(contour.across(20.0, 40.0), Some((98.0, 143.0)));
        assert_eq!(contour.across(110.0, 120.0), None);
        let flat = Anchor {
            polygon: vec![(0.0, 0.0), (1.0, 0.0)],
            ..triangle
        };
        assert_eq!(
            Contour::new(&flat, rect).across(0.0, 100.0),
            Some((98.0, 203.0))
        );
    }

    #[test]
    fn a_furniture_object_is_placed_without_its_effect_extent_which_only_its_bounds_hold() {
        let at = Position {
            from: Relative::Page,
            place: Place::Offset(100.0),
        };
        let page = Page {
            width: 600.0,
            height: 800.0,
            top: 72.0,
            bottom: 72.0,
            exact_top: false,
            exact_bottom: false,
            header: 36.0,
            footer: 36.0,
            left: 72.0,
            right: 72.0,
            even: (72.0, 72.0),
            text_width: 456.0,
            column: 456.0,
        };
        let spot = Spot {
            page: &page,
            column: 72.0,
            column_width: 456.0,
            odd: true,
            para_top: 0.0,
            line_top: 0.0,
            line_height: 12.0,
            character: 72.0,
            margin_top: 72.0,
        };
        let object = Object {
            width: 50.0,
            height: 40.0,
            effect: [1.0, 2.0, 3.0, 4.0],
            kind: ObjectKind::Rule,
        };
        let rect = Rect {
            x: 100.0,
            y: 100.0,
            width: 50.0,
            height: 40.0,
        };
        let bounds = Rect {
            x: 99.0,
            y: 98.0,
            width: 54.0,
            height: 46.0,
        };
        for (wrap, keeps) in [
            (Wrap::None, Keeps::Nothing),
            (Wrap::TopAndBottom, Keeps::Band),
        ] {
            let anchor = Anchor {
                object: 0,
                id: None,
                piece: 0,
                x: at,
                y: at,
                behind: false,
                order: 0,
                wrap,
                wrap_text: None,
                distance: [0.0; 4],
                polygon: Vec::new(),
            };
            let (placed, held, kept, _) = furniture(&anchor, &object, &spot, true);
            assert_eq!((placed, held, kept), (rect, bounds, keeps));
        }
    }
}
