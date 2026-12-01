//! Where an anchored object's position puts it on the page, for the
//! painter and for the room a header's or footer's object takes.

use super::flow::{EPSILON, Line, Point};
use super::model::{
    Anchor, BoxFrame, Object, Page, Para, Place, Position, Relative, StoryId, Wrap,
};

/// A rectangle in points from the page's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A text box where its anchor puts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Framed {
    /// Its height fitted to the text with `a:spAutoFit`.
    pub rect: Rect,
    pub frame: BoxFrame,
    pub behind: bool,
    pub order: u32,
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

/// A header or footer, whose objects [`furniture`] places.
pub(crate) fn is_furniture(story: StoryId) -> bool {
    matches!(story, StoryId::Header(_) | StoryId::Footer(_))
}

/// An anchor on a line where its position puts it on the page.
pub(crate) struct Placed<'p> {
    pub anchor: &'p Anchor,
    pub rect: Rect,
    /// A header's or footer's, placed as [`furniture`] places it.
    pub furniture: bool,
}

/// Places the anchors of a page's lines in the order they are emitted,
/// keeping the top of the paragraph a line continues.
#[derive(Default)]
pub(crate) struct Placer {
    para_top: Option<ParaTop>,
    /// How far the story's lines are drawn below where their objects are
    /// placed from.
    moved: f64,
}

/// The paragraph whose lines are being placed on the page.
#[derive(Clone, Copy)]
struct ParaTop {
    story: StoryId,
    /// Its address, told apart from another paragraph's only together with
    /// the rest: a header or footer may be laid out from a per-page copy
    /// freed before the next one is made.
    para: usize,
    /// The end of its last line placed: the next line must start there.
    end: u32,
    top: f64,
}

impl Placer {
    pub(crate) fn new_page(&mut self) {
        self.para_top = None;
    }

    pub(crate) fn lines_moved(&mut self, by: f64) {
        self.moved = by;
    }

    /// Each anchor on `line` at `at` with the frame its position gives it
    /// on `page`; `origins` are the line's piece origins.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line<'p>(
        &mut self,
        page: &Page,
        odd: bool,
        objects: &[Object],
        at: Point,
        para: &'p Para,
        line: &Line,
        origins: &[f64],
    ) -> Vec<Placed<'p>> {
        let (start, end) = (line.pieces.start, line.pieces.end);
        // A paragraph's first line starts it again; a later one continues
        // the paragraph only straight after its line before.
        let key = (para.story, std::ptr::from_ref(para) as usize);
        let line_top = at.y - self.moved;
        let para_top = match self.para_top {
            Some(top) if start > 0 && (top.story, top.para) == key && top.end == start => top.top,
            _ => line_top,
        };
        self.para_top = Some(ParaTop {
            story: para.story,
            para: key.1,
            end,
            top: para_top,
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
                    odd,
                    para_top,
                    line_top,
                    line_height: line.height,
                    character: at.x + character,
                };
                let object = &objects[anchor.object as usize];
                let rect = if furniture {
                    self::furniture(anchor, object, &spot).0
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

/// What a header's or footer's anchored object keeps text out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keeps {
    Nothing,
    /// The height it and its distance from text cover, across the column.
    Band,
    /// Text that wraps beside it, which is not modelled.
    Beside,
}

impl Keeps {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Keeps::Nothing => "nothing",
            Keeps::Band => "band",
            Keeps::Beside => "beside",
        }
    }
}

/// Where a header's or footer's anchor puts its extent and what it keeps
/// text out of. Word for Mac moves an object that keeps a band onto the
/// page, one taller than the page to its top (`hw12`, `hw16`, `e02`), and
/// leaves others where they are (`e04`).
pub(crate) fn furniture(anchor: &Anchor, object: &Object, spot: &Spot<'_>) -> (Rect, Keeps) {
    let rect = place(anchor, object, spot);
    let keeps = keeps(anchor, rect, spot.page);
    if keeps != Keeps::Band {
        return (rect, keeps);
    }
    let y = rect.y.min(spot.page.height - rect.height).max(0.0);
    (Rect { y, ..rect }, keeps)
}

/// A top-and-bottom object keeps a band when it overlaps the column, a
/// square one when it and its distance from text span it; one wholly in a
/// side margin keeps nothing (`e06`).
fn keeps(anchor: &Anchor, rect: Rect, page: &Page) -> Keeps {
    let left = page.left;
    let right = left + page.text_width;
    let [_, _, before, after] = anchor.distance;
    let overlaps = |before: f64, after: f64| {
        rect.x - before < right - EPSILON && rect.x + rect.width + after > left + EPSILON
    };
    let spans = anchor.x.from != Relative::Character
        && rect.x - before <= left + EPSILON
        && rect.x + rect.width + after >= right - EPSILON;
    match anchor.wrap {
        Wrap::None | Wrap::Contour => Keeps::Nothing,
        Wrap::TopAndBottom if overlaps(0.0, 0.0) => Keeps::Band,
        Wrap::Square if spans => Keeps::Band,
        Wrap::TopAndBottom | Wrap::Square if overlaps(before, after) => Keeps::Beside,
        Wrap::TopAndBottom | Wrap::Square => Keeps::Nothing,
    }
}

/// The frame's start and size across the page.
fn horizontal(from: Relative, odd: bool, spot: &Spot<'_>) -> (f64, f64) {
    let page = spot.page;
    let width = page.width;
    let left = page.left;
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
