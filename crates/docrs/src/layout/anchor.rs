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
    /// The width of the story's column: the body's column, or the margins'
    /// in a header or footer (Word for Mac 16.115, `rv178-col-objects`).
    pub column_width: f64,
    /// The page shows an odd number: its inside margin is on the left.
    pub odd: bool,
    pub para_top: f64,
    pub line_top: f64,
    pub line_height: f64,
    /// The x of the anchor's character.
    pub character: f64,
    /// The story is laid out in compatibility mode 15 or later.
    pub mode_15: bool,
    /// Where the margin an object is placed from starts: see
    /// [`Placer::margin_from`].
    pub margin_top: f64,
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
    margin_top: Option<f64>,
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
    /// Its last line's bottom.
    bottom: f64,
}

impl Placer {
    pub(crate) fn new_page(&mut self) {
        self.para_top = None;
        self.margin_top = None;
    }

    /// Word for Mac places an object from the margin from where the header
    /// leaves the body, below the top margin when the header runs past it,
    /// and ends the top margin there (`t2p01` to `t2p05`, `mp01` to `mp07`).
    pub(crate) fn margin_from(&mut self, top: f64) {
        self.margin_top = Some(top);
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
                    mode_15: para.mode_15,
                    margin_top: self.margin_top.unwrap_or(page.top),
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
    /// Text outside its wrap polygon, which crosses the column: stepping
    /// past it when it spans the column, else beside it.
    Contour,
    /// Text that wraps beside it.
    Beside,
}

impl Keeps {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Keeps::Nothing => "nothing",
            Keeps::Band => "band",
            Keeps::Contour => "contour",
            Keeps::Beside => "beside",
        }
    }
}

/// Where a header's or footer's anchor puts its extent and what it keeps
/// text out of. Word for Mac moves an object that keeps a band onto the
/// page, one taller than the page to its top (`hw12`, `hw16`, `e02`,
/// `e08`, `yq01`), but from compatibility mode 15 leaves one above the
/// page's top, whatever it is placed from (`tq01`, `tq04`, `yq02`, `yq03`);
/// it leaves others where they are (`e04`).
/// Also gives the extent grown by its effect extent ([`with_effect`]).
pub(crate) fn furniture(anchor: &Anchor, object: &Object, spot: &Spot<'_>) -> (Rect, Rect, Keeps) {
    let rect = place(anchor, object, spot);
    let bounds = with_effect(rect, object);
    let keeps = keeps(anchor, rect, bounds, spot);
    if keeps != Keeps::Band {
        return (rect, bounds, keeps);
    }
    let above_kept = spot.mode_15 && rect.height <= spot.page.height && rect.y < -EPSILON;
    let y = rect.y.min(spot.page.height - rect.height);
    let y = if above_kept { y } else { y.max(0.0) };
    let moved = |r: Rect| Rect {
        y: r.y + y - rect.y,
        ..r
    };
    (moved(rect), moved(bounds), keeps)
}

/// `rect` grown by the object's effect extent, which Word for Mac keeps
/// text out of as it does the extent, on each side and in compatibility
/// mode 14 too (`hm02`, `hm04`, `xe02`, `xe04`, `xe06`).
fn with_effect(rect: Rect, object: &Object) -> Rect {
    let [left, top, right, bottom] = object.effect;
    Rect {
        x: rect.x - left,
        y: rect.y - top,
        width: rect.width + left + right,
        height: rect.height + top + bottom,
    }
}

/// A top-and-bottom object keeps a band when it or its distance from text
/// overlaps the column (`e06`, `ee06`), a square one when they span it, a
/// contour one when its polygon crosses it. `bounds` is `rect` with its
/// effect extent.
fn keeps(anchor: &Anchor, rect: Rect, bounds: Rect, spot: &Spot<'_>) -> Keeps {
    let left = spot.page.left;
    let right = left + spot.column_width;
    let [_, _, before, after] = anchor.distance;
    let overlaps =
        bounds.x - before < right - EPSILON && bounds.x + bounds.width + after > left + EPSILON;
    let spans = anchor.x.from != Relative::Character
        && bounds.x - before <= left + EPSILON
        && bounds.x + bounds.width + after >= right - EPSILON;
    match anchor.wrap {
        Wrap::None => Keeps::Nothing,
        Wrap::Contour => {
            let contour = Contour::new(anchor, rect);
            match contour.across(contour.top(), contour.bottom()) {
                Some((start, end)) if start < right - EPSILON && end > left + EPSILON => {
                    Keeps::Contour
                }
                _ => Keeps::Nothing,
            }
        }
        Wrap::TopAndBottom if overlaps => Keeps::Band,
        Wrap::Square if spans => Keeps::Band,
        Wrap::Square if overlaps => Keeps::Beside,
        Wrap::TopAndBottom | Wrap::Square => Keeps::Nothing,
    }
}

/// A contour-wrapped object's wrap polygon on the page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Contour {
    points: Vec<(f64, f64)>,
    /// `distL` and `distR`.
    beside: [f64; 2],
}

impl Contour {
    /// Without a polygon, the extent.
    pub(crate) fn new(anchor: &Anchor, rect: Rect) -> Contour {
        const EXTENT: [(f64, f64); 4] = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
        let shares = if anchor.polygon.len() < 3 {
            &EXTENT[..]
        } else {
            &anchor.polygon[..]
        };
        let [_, _, left, right] = anchor.distance;
        Contour {
            points: shares
                .iter()
                .map(|(x, y)| (rect.x + x * rect.width, rect.y + y * rect.height))
                .collect(),
            beside: [left, right],
        }
    }

    #[cfg(test)]
    pub(crate) fn from_points(points: Vec<(f64, f64)>, beside: [f64; 2]) -> Contour {
        Contour { points, beside }
    }

    pub(crate) fn points(&self) -> u64 {
        self.points.len() as u64
    }

    pub(crate) fn top(&self) -> f64 {
        self.points
            .iter()
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min)
    }

    pub(crate) fn bottom(&self) -> f64 {
        self.points
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Where the polygon and its distance from text run across the page
    /// between `top` and `bottom`; `None` when it does not reach there.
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

/// The top of a paragraph whose first line starts at `line_top`, above
/// the space before it keeps there, which Word places objects from
/// (`hcp04`); `previous` is the bottom of its story's line before.
pub(crate) fn para_top(para: &Para, line_top: f64, previous: Option<f64>) -> f64 {
    let before = match previous {
        Some(bottom) => para.before_spacing().min(line_top - bottom).max(0.0),
        None => para.opening_spacing(),
    };
    line_top - before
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
        Relative::Column => (spot.column, spot.column_width),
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
    let top_margin = (0.0, spot.margin_top);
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
        _ => (spot.margin_top, height - spot.margin_top - page.bottom),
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

#[cfg(test)]
mod tests {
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
}
