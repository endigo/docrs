//! Where an anchored object's position puts it on the page, for the
//! painter and for the room a header's or footer's object takes.

use super::flow::Line;
use super::model::{Anchor, Object, Page, Para, Place, Position, Relative};

/// A rectangle in points from the page's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What an anchor on a line is placed against.
pub(crate) struct Spot<'a> {
    pub page: &'a Page,
    /// The left of the line's column: in a table cell, of its text.
    pub column: f64,
    /// The page shows an odd number: its inside margin is on the left.
    pub odd: bool,
    pub para_top: f64,
    pub line_top: f64,
    pub line_height: f64,
    /// The x of the anchor's character.
    pub character: f64,
}

/// The paragraph's anchors whose piece is on `line`: the last line also
/// holds those after its pieces.
pub(crate) fn on_line<'p>(para: &'p Para, line: &Line) -> impl Iterator<Item = &'p Anchor> {
    let (start, end) = (line.pieces.start, line.pieces.end);
    let last = end as usize >= para.pieces.len();
    para.anchors
        .iter()
        .filter(move |anchor| anchor.piece >= start && (anchor.piece < end || last))
}

/// Where an anchor's position puts its extent.
pub(crate) fn place(anchor: &Anchor, object: &Object, spot: &Spot<'_>) -> Rect {
    let odd = spot.odd;
    let (x, width) = horizontal(anchor.x.from, odd, spot);
    let (y, height) = vertical(anchor.y.from, odd, spot);
    Rect {
        x: offset(anchor.x, x, width, object.width, odd),
        y: offset(anchor.y, y, height, object.height, odd),
        width: object.width,
        height: object.height,
    }
}

/// Word for Mac moves a header's or footer's object up or down onto the
/// page (`hw12`, `hw16`); one taller than the page stays where it is.
pub(crate) fn kept_on_page(rect: Rect, page: &Page) -> Rect {
    if rect.height > page.height {
        return rect;
    }
    Rect {
        y: rect.y.clamp(0.0, page.height - rect.height),
        ..rect
    }
}

/// The frame's start and size across the page.
fn horizontal(from: Relative, odd: bool, spot: &Spot<'_>) -> (f64, f64) {
    let page = spot.page;
    let width = page.width;
    let left = page.left + page.gutter;
    let right = width - page.right;
    let left_margin = (0.0, left);
    let right_margin = (right, width - right);
    match from {
        Relative::Page => (0.0, width),
        Relative::Character => (spot.character, 0.0),
        Relative::Column => (spot.column, page.text_width),
        Relative::LeftMargin => left_margin,
        Relative::RightMargin => right_margin,
        Relative::InsideMargin if odd => left_margin,
        Relative::OutsideMargin if !odd => left_margin,
        Relative::InsideMargin | Relative::OutsideMargin => right_margin,
        _ => (left, page.text_width),
    }
}

/// The frame's start and size down the page.
fn vertical(from: Relative, odd: bool, spot: &Spot<'_>) -> (f64, f64) {
    let page = spot.page;
    let height = page.height;
    let top_margin = (0.0, page.top);
    let bottom_margin = (height - page.bottom, page.bottom);
    match from {
        Relative::Page => (0.0, height),
        Relative::Paragraph => (spot.para_top, 0.0),
        Relative::Line => (spot.line_top, spot.line_height),
        Relative::TopMargin => top_margin,
        Relative::BottomMargin => bottom_margin,
        Relative::InsideMargin if odd => top_margin,
        Relative::OutsideMargin if !odd => top_margin,
        Relative::InsideMargin | Relative::OutsideMargin => bottom_margin,
        _ => (page.top, height - page.top - page.bottom),
    }
}

/// The object's start in a frame from `start`, `size` long.
fn offset(position: Position, start: f64, size: f64, extent: f64, odd: bool) -> f64 {
    let end = start + size - extent;
    match position.place {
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
