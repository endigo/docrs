//! Headers and footers per page: which story each page shows, laid out at
//! the section's text width with the page's field values, and the body
//! area they leave.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use super::anchor::{self, Contour, Framed, Keeps, Rect, Spot};
use super::beside::Obstacle;
use super::fields::{self, Context, LayoutWarning, Number, Values};
use super::flow::{
    CellLayout, Drawn, EPSILON, Item, Line, MergeKey, Placement, Point, Sink, Work, story_layout,
};
use super::model::{
    Anchor, Beside, BesideFrom, Block, BoxAlign, FramePlace, Model, ObjectKind, Page, Para, Piece,
    Relative, Section, Slots, StoryId, Wrap,
};
use super::{FEATURE_IGNORED, WRAP_IGNORED};
use crate::Result;

/// A story overflows its half of the page.
pub(crate) const STORY_OVERFLOW: &str = "pdf_story_overflow";

/// The body keeps at least this much of the page's height.
const MIN_BODY: f64 = 36.0;

/// A story's lines start less than half the page less this from its edge.
const STORY_CAP_MARGIN: f64 = 10.0;

/// A mode 15 footer under an object placed from the margin keeps its layout
/// from s1 when the one from s2 moves its lines less than this (`fp02`: 0.17
/// pt); the bound is unmeasured.
const SLIGHT_MOVE: f64 = 1.0;

/// The page being opened.
#[derive(Debug, Clone, Copy)]
pub(super) struct PageAt {
    pub page: u32,
    pub section: usize,
    /// The section's first page.
    pub first: bool,
    /// The page shows an odd number.
    pub odd: bool,
    /// Added before an odd or even section start: Word draws nothing on it.
    pub blank: bool,
}

/// The page's body area, from the page top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Body {
    pub top: f64,
    pub bottom: f64,
    pub contour: Option<Across>,
}

/// The contour-wrapped objects across the body's top, which its first line
/// steps past.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Across {
    pub top: f64,
    pub bottom: f64,
    pub story: StoryId,
}

impl Body {
    /// Moves the top below the bands across it and the bottom above
    /// those across it that start below the top; gives the bands that
    /// moved them. A contour is stepped past instead.
    fn clear(mut self, bands: &[Band]) -> (Body, Vec<usize>) {
        let mut order: Vec<usize> = (0..bands.len())
            .filter(|&index| bands[index].contour.is_none())
            .collect();
        order.sort_by(|&a, &b| bands[a].top.total_cmp(&bands[b].top));
        let mut moved = Vec::new();
        for &index in &order {
            let band = &bands[index];
            if band.top <= self.top + EPSILON && band.bottom > self.top {
                self.top = band.bottom;
                moved.push(index);
            }
        }
        for &index in order.iter().rev() {
            let band = &bands[index];
            if band.bottom >= self.bottom - EPSILON
                && band.top < self.bottom
                && band.top >= self.top
            {
                self.bottom = band.top;
                moved.push(index);
            }
        }
        (self, moved)
    }

    fn crosses(&self, band: &Band) -> bool {
        band.bottom > self.top + EPSILON && band.top < self.bottom - EPSILON
    }

    /// Word for Mac moves the body's first line down by its own height
    /// and space above until it clears a contour across the body's top
    /// and the column, in any compatibility mode (`hcp01` to `hcp09`).
    fn step_past(mut self, bands: &[Band], column: (f64, f64)) -> Body {
        let across = bands
            .iter()
            .filter(|band| band.spans(column) && self.steps_past(band));
        self.contour = across.fold(None, |span: Option<Across>, band| {
            let span = span.unwrap_or(Across {
                top: band.top,
                bottom: band.bottom,
                story: band.story,
            });
            Some(Across {
                top: span.top.min(band.top),
                bottom: span.bottom.max(band.bottom),
                ..span
            })
        });
        self
    }

    fn steps_past(&self, band: &Band) -> bool {
        band.top <= self.top + EPSILON && band.bottom > self.top + EPSILON
    }
}

/// The height a header's or footer's wrapping object keeps text out of,
/// its distance from text included.
#[derive(Debug, Clone)]
struct Band {
    top: f64,
    bottom: f64,
    story: StoryId,
    /// From compatibility mode 15, its story's lines it crosses move below it.
    moves_lines: bool,
    /// Into the page's floating objects.
    floating: usize,
    /// Text keeps out of this polygon only.
    contour: Option<Contour>,
}

impl Band {
    fn crosses(&self, top: f64, height: f64) -> bool {
        top < self.bottom - EPSILON && top + height > self.top + EPSILON
    }

    /// Whether a contour leaves no side of the column beside it, where the
    /// body's text could run.
    fn spans(&self, column: (f64, f64)) -> bool {
        self.contour
            .as_ref()
            .is_some_and(|contour| spans(contour, column))
    }

    /// Whether the band keeps out a line `width` wide from `top`, `height`
    /// tall, in the column from `left` to `right`: a contour leaves it a
    /// side as wide as it needs, an empty line any (`hcp10`).
    fn keeps_out(&self, top: f64, height: f64, (left, right): (f64, f64), width: f64) -> bool {
        if !self.crosses(top, height) {
            return false;
        }
        let Some(contour) = &self.contour else {
            return true;
        };
        contour
            .across(top + EPSILON, top + height - EPSILON)
            .is_some_and(|(start, end)| (start - left).max(right - end) < width.max(EPSILON))
    }
}

fn spans(contour: &Contour, (left, right): (f64, f64)) -> bool {
    contour
        .across(contour.top(), contour.bottom())
        .is_some_and(|(start, end)| start <= left + EPSILON && end >= right - EPSILON)
}

/// The objects of `story`'s `floating` the body wraps beside.
fn obstacles<'a>(
    story: StoryId,
    floating: &'a [Floating],
    column: (f64, f64),
) -> impl Iterator<Item = Obstacle> + 'a {
    floating.iter().filter_map(move |floating| {
        let contour = (floating.keeps == Keeps::Contour)
            .then(|| Contour::new(&floating.anchor, floating.rect))
            .filter(|contour| !spans(contour, column));
        Obstacle::of(floating, contour.as_ref(), story)
    })
}

/// A story's top and height on the page and the bands its objects keep
/// clear.
struct Room {
    top: f64,
    height: f64,
    /// The height it keeps the body out of from its edge.
    keeps: f64,
    bands: Vec<Band>,
    floating: Vec<Floating>,
}

impl Room {
    fn none() -> Self {
        Room {
            top: 0.0,
            height: 0.0,
            keeps: 0.0,
            bands: Vec::new(),
            floating: Vec::new(),
        }
    }
}

/// A header's or footer's anchored object where it is placed, and what it
/// keeps text out of.
#[derive(Debug, Clone)]
pub(crate) struct Floating {
    pub anchor: Anchor,
    pub rect: Rect,
    /// `rect` with its effect extent.
    pub bounds: Rect,
    pub keeps: Keeps,
    /// Its band moved the body's top or bottom.
    pub took_room: bool,
}

impl Floating {
    /// Its extent and effect extent with its distance from text, top and
    /// bottom.
    pub(crate) fn reach(&self) -> (f64, f64) {
        let [above, below, ..] = self.anchor.distance;
        let bounds = self.bounds;
        (bounds.y - above, bounds.y + bounds.height + below)
    }
}

/// The height a header's or footer's lines take on the page, from the
/// page top: their content height with paragraph spacing, or the shown
/// lines' when it is cut short.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Extent {
    pub story: StoryId,
    pub top: f64,
    pub bottom: f64,
}

/// What a page's header and footer leave the body.
pub(crate) struct Frame<'a> {
    pub header: Option<Extent>,
    pub footer: Option<Extent>,
    /// The body area the stories' lines leave, before their objects' bands.
    pub open: Body,
    pub body: Body,
    pub floating: &'a [(StoryId, Floating)],
}

/// What a pass gives the next: every page's number and the warnings.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pages {
    pub count: u32,
    pub numbers: Vec<Number>,
    /// Blank pages added before odd and even starts, which no section counts.
    pub blank: Vec<u32>,
    pub warnings: Vec<LayoutWarning>,
    /// The aligned merges a page break falls inside.
    pub merges: HashMap<MergeKey, Placement>,
}

pub(super) struct Furniture<'m> {
    model: &'m Model,
    values: &'m Values,
    /// Stories without live fields, laid out once per text width.
    laid_out: HashMap<(usize, u64), CellLayout<'m>>,
    numbers: Vec<Number>,
    blank: Vec<u32>,
    warnings: Vec<LayoutWarning>,
    /// The start of a continuous section on the open page.
    restarted: Option<i64>,
    /// The open page's header and footer objects the body wraps beside,
    /// and the lowest of their bottoms.
    obstacles: Vec<Obstacle>,
    obstacles_bottom: f64,
}

impl<'m> Furniture<'m> {
    pub(super) fn new(model: &'m Model, values: &'m Values) -> Self {
        Furniture {
            model,
            values,
            laid_out: HashMap::new(),
            numbers: Vec::new(),
            blank: Vec::new(),
            warnings: model.warnings.clone(),
            restarted: None,
            obstacles: Vec::new(),
            obstacles_bottom: f64::NEG_INFINITY,
        }
    }

    pub(super) fn obstacles(&self) -> &[Obstacle] {
        &self.obstacles
    }

    pub(super) fn obstacles_bottom(&self) -> f64 {
        self.obstacles_bottom
    }

    pub(super) fn warn(&mut self, warning: LayoutWarning) {
        self.warnings.push(warning);
    }

    pub(super) fn finish(self) -> Pages {
        Pages {
            count: self.numbers.len() as u32,
            numbers: self.numbers,
            blank: self.blank,
            warnings: self.warnings,
            merges: HashMap::new(),
        }
    }

    /// Number the page, lay out and emit its header and footer, and give
    /// the body area they leave. `charge` counts work and gives the lines
    /// the line budget has left.
    pub(super) fn page<S: Sink>(
        &mut self,
        at: PageAt,
        sink: &mut S,
        charge: &mut dyn FnMut(Work) -> Result<u64>,
    ) -> Result<Body> {
        let section = &self.model.sections[at.section];
        let number = self.number(at, section);
        self.numbers.push(number);
        self.restarted = None;
        if at.blank {
            self.blank.push(at.page);
        }
        let page = section.page.on(at.odd);
        let context = Context {
            values: self.values,
            page: Some(number),
        };
        let header_story = self
            .pick(section.headers, at, number)
            .or(self.model.background_header.filter(|_| !at.blank));
        let footer_story = self
            .pick(section.footers, at, number)
            .or(self.model.background_footer.filter(|_| !at.blank));
        let header = self.place(header_story, Side::Header, at, &context, sink, charge)?;
        // Word pushes the body down (up) when the header (footer) runs past
        // the top (bottom) margin, unless that margin is exact; with no
        // header (footer) the body starts at the margin (`hm01` to `hm15`).
        // A footer leaves the body at least its least height below the
        // header. The bands of their wrapping objects at its edge move it
        // further (`hw01` to `hw14`), to at most its bottom, where one line
        // goes on each page (`e01`, `e07`).
        let top = page.body_top(header_story.map(|_| header.keeps));
        sink.margin_from(top)?;
        let room = page.height - page.footer - top - MIN_BODY;
        let side = Side::Footer { room, top };
        let footer = self.place(footer_story, side, at, &context, sink, charge)?;
        let bottom = page.height - page.body_bottom(footer_story.map(|_| footer.keeps));
        let shift = header.floating.len();
        let footer_bands = footer.bands.iter().map(|band| Band {
            floating: band.floating + shift,
            ..band.clone()
        });
        let bands: Vec<Band> = header.bands.iter().cloned().chain(footer_bands).collect();
        let open = Body {
            top,
            bottom: bottom.max(top + MIN_BODY),
            contour: None,
        };
        let column = (page.left, page.left + page.text_width);
        let (body, mut moved) = open.clear(&bands);
        let body = body.step_past(&bands, column);
        moved.extend(
            (0..bands.len()).filter(|&i| bands[i].spans(column) && body.steps_past(&bands[i])),
        );
        // How far Word moves text past a contour reaching the body's
        // bottom, or a header's lines past one, is unmeasured.
        let no_room = top + MIN_BODY > bottom;
        for band in &bands {
            let unmodelled = match &band.contour {
                Some(contour) => {
                    charge(Work::steps(contour.points()))?;
                    no_room
                        || band.spans(column)
                            && (band.bottom >= bottom - EPSILON
                                || body.crosses(band) && !body.steps_past(band))
                }
                None => body.crosses(band),
            };
            if unmodelled {
                self.warn_wrap(band.story, at.page);
            }
        }
        let body = Body {
            top: body.top.min(body.bottom),
            ..body
        };
        let extent = |index: Option<usize>, room: &Room| {
            index.map(|index| Extent {
                story: self.model.stories[index].id,
                top: room.top,
                bottom: room.top + room.height,
            })
        };
        let (header_extent, footer_extent) =
            (extent(header_story, &header), extent(footer_story, &footer));
        let story = |index: Option<usize>| index.map(|index| self.model.stories[index].id);
        self.obstacles = [
            (story(header_story), &header),
            (story(footer_story), &footer),
        ]
        .into_iter()
        .filter_map(|(story, room)| Some(obstacles(story?, &room.floating, column)))
        .flatten()
        .collect();
        self.obstacles_bottom = self
            .obstacles
            .iter()
            .map(Obstacle::bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let stories = [
            (header_story, header.floating),
            (footer_story, footer.floating),
        ];
        let mut floating: Vec<_> = stories
            .into_iter()
            .filter_map(|(index, floating)| Some((self.model.stories[index?].id, floating)))
            .flat_map(|(story, floating)| floating.into_iter().map(move |f| (story, f)))
            .collect();
        for index in moved {
            floating[bands[index].floating].1.took_room = true;
        }
        sink.frame(&Frame {
            header: header_extent,
            footer: footer_extent,
            open,
            body,
            floating: &floating,
        })?;
        Ok(body)
    }

    pub(super) fn warn_wrap(&mut self, story: StoryId, page: u32) {
        let warning = LayoutWarning {
            code: WRAP_IGNORED,
            subject: "floating object",
            story,
            page: Some(page),
        };
        let on_page = self.warnings.iter().rev();
        if !on_page
            .take_while(|w| w.page == warning.page)
            .any(|w| *w == warning)
        {
            self.warnings.push(warning);
        }
    }

    fn number(&self, at: PageAt, section: &Section) -> Number {
        Number {
            shown: self.next_number(at.first, section),
            format: section.number_format,
            section: at.section,
        }
    }

    /// A continuous section starting at `start` begins on the open page,
    /// which keeps its number; Word for Mac numbers the next one as if it
    /// had shown `start`.
    pub(super) fn restart_after(&mut self, start: i64) {
        self.restarted = Some(start);
    }

    /// The number the next page shows: its section's start on the
    /// section's `first` page, else one more than the page before.
    pub(super) fn next_number(&self, first: bool, section: &Section) -> i64 {
        match (self.numbers.last(), first, section.page_start) {
            (_, true, Some(start)) | (None, _, Some(start)) => start,
            (Some(previous), ..) => self.restarted.unwrap_or(previous.shown).saturating_add(1),
            (None, ..) => 1,
        }
    }

    /// The first page's story with a distinct first page, an even page's
    /// with distinct even pages, else the default; none when the section
    /// and those before it name none of that type.
    fn pick(&self, slots: Slots, at: PageAt, number: Number) -> Option<usize> {
        let section = &self.model.sections[at.section];
        if at.blank {
            None
        } else if at.first && section.title_page {
            slots.first
        } else if self.model.even_and_odd && number.shown % 2 == 0 {
            slots.even
        } else {
            slots.default
        }
    }

    /// Emit a story's lines and give its height, at most a footer's room,
    /// and its wrapping objects' bands. Lines from half the page less 10 pt
    /// past the story's edge on are not drawn: a header's below the header
    /// distance, a footer's above its bottom (measured from its top, as for
    /// a header); nor are a footer's lines past its room.
    fn place<S: Sink>(
        &mut self,
        story: Option<usize>,
        side: Side,
        at: PageAt,
        context: &Context<'_>,
        sink: &mut S,
        charge: &mut dyn FnMut(Work) -> Result<u64>,
    ) -> Result<Room> {
        let Some(index) = story else {
            return Ok(Room::none());
        };
        let model = self.model;
        let page = model.sections[at.section].page.on(at.odd);
        let story = &model.stories[index];
        let mut shown = Vec::new();
        let owned;
        let layout: &CellLayout<'_> = if story.fields {
            let mut blocks = story.blocks.clone();
            let doubts = fields::show(&mut blocks, context);
            self.warnings
                .extend(doubts.warnings(story.id, Some(at.page)));
            shown = blocks;
            owned = story_layout(&shown, model, page.text_width, charge(Work::default())?);
            charge(owned.work)?;
            &owned
        } else {
            match self.laid_out.entry((index, page.text_width.to_bits())) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let most = charge(Work::default())?;
                    let layout = story_layout(&story.blocks, model, page.text_width, most);
                    charge(layout.work)?;
                    entry.insert(layout)
                }
            }
        };
        // Word for Mac draws a header's lines while their top is less than
        // half the page less 10 pt below the header distance, whatever the
        // margins; the body then starts below the last one's space after.
        let half = page.height / 2.0;
        let cap = half - STORY_CAP_MARGIN;
        let room = match side {
            Side::Header => f64::INFINITY,
            Side::Footer { room, .. } => room.max(0.0),
        };
        let bottom = |drawn: &Drawn<'_>, after: bool| {
            drawn.offset
                + drawn.down
                + match &drawn.item {
                    Item::Line(para, line) if after && line.last => {
                        line.height + para.after_spacing()
                    }
                    Item::Line(_, line) => line.height,
                    Item::Row(_, _, slice) => slice.height,
                    Item::Box(_) => 0.0,
                }
        };
        // Below compatibility mode 15, Word for Mac 16.115 ends a story
        // before a line whose inline object reaches past half the page, and
        // the rest takes no room (`leftovers-f1` to `f3`, `pr124`).
        let blocks = if story.fields { &shown } else { &story.blocks };
        // What this page looks at: the story's paragraphs and items.
        charge(Work::steps(
            u64::try_from(blocks.len() + layout.drawn.len()).unwrap_or(u64::MAX),
        ))?;
        let paras: HashSet<*const Para> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Para(para) => Some(std::ptr::from_ref(para)),
                Block::Table(_) => None,
            })
            .collect();
        let in_table = |drawn: &&Drawn<'_>| match drawn.item {
            Item::Line(para, _) => !paras.contains(&std::ptr::from_ref(para)),
            Item::Row(..) | Item::Box(_) => false,
        };
        let past_half = |drawn: &&Drawn<'_>| {
            model.page_break_keeps_space && holds_object(drawn) && bottom(drawn, false) > half
        };
        let end = layout
            .drawn
            .iter()
            .filter(|drawn| !in_table(drawn))
            .find(past_half)
            .map_or(f64::INFINITY, |drawn| drawn.offset);
        let shown = |drawn: &&Drawn<'_>| {
            drawn.offset < end
                && drawn.offset + drawn.down < cap
                && bottom(drawn, false) <= room + EPSILON
        };
        let clipped = layout.drawn.iter().any(|d| !shown(&d));
        let height = if clipped {
            layout
                .drawn
                .iter()
                .filter(shown)
                .map(|drawn| bottom(drawn, true))
                .fold(0.0, f64::max)
        } else {
            layout.content
        }
        .min(room);
        let items: Vec<&Drawn<'_>> = layout
            .drawn
            .iter()
            .filter(shown)
            .filter(|drawn| !in_table(drawn))
            .collect();
        let margin_top = match side {
            Side::Header => page.body_top(Some(height)),
            Side::Footer { top, .. } => top,
        };
        sink.margin_from(margin_top)?;
        let column = (page.left, page.left + page.text_width);
        let wrap = |top: f64, charge: &mut dyn FnMut(Work) -> Result<u64>| {
            lay_out_at(
                model, &page, at.odd, story.id, &items, top, margin_top, column, charge,
            )
        };
        let below = |height: f64| page.height - page.footer - height.min(room);
        let long_header = margin_top > page.top + EPSILON;
        let (wrapped, keeps, unmeasured) = match side {
            Side::Header => {
                let wrapped = wrap(page.header, charge)?;
                let height = height + wrapped.moves.total();
                (wrapped, height, false)
            }
            Side::Footer { .. } => {
                let plain = wrap(below(height), charge)?;
                if !plain.has_line_moving_band() {
                    (plain, height, false)
                } else {
                    // Word for Mac lays a mode 15 footer out from the bottom
                    // margin: that height (s1) ends the body. Laid out again
                    // from s1, its height places it at s2, unless the layout
                    // from s2 moves no line where the one from s1 did: then
                    // it keeps that one (`yq04`, `fb01` to `fb05`, `rq01`,
                    // `mq01` to `mq03`). Below an object from the margin it
                    // also keeps it when the layout from s2 moves a line
                    // under 1 pt (`fp02`, `fp05`); under a header past the
                    // top margin it draws it, and the body keeps the
                    // footer's own height (`mp01`, `mp07`).
                    let first = wrap(page.height - page.bottom, charge)?;
                    let grown = (height + first.moves.total()).min(room);
                    let second = if grown == height {
                        plain
                    } else {
                        wrap(below(grown), charge)?
                    };
                    let margin = second.has_margin_band();
                    if margin && long_header {
                        (second, height, false)
                    } else {
                        let third = wrap(below(height + second.moves.total()), charge)?;
                        let settled = third.moves.is_empty() && !second.moves.is_empty();
                        let slight = margin && third.moves.total() < SLIGHT_MOVE;
                        // Under a header past the top margin Word draws
                        // the layout from s2 even then (`mq04`).
                        let unmeasured = settled && long_header;
                        let drawn = if settled || slight { second } else { third };
                        (drawn, grown, unmeasured)
                    }
                }
            }
        };
        let Wrapped {
            top,
            lines,
            anchored,
            floating,
            bands,
            moves,
        } = wrapped;
        let point = |drawn: &Drawn<'_>| Point {
            x: page.left + drawn.x,
            y: top + drawn.offset + drawn.down,
        };
        let height = height + moves.total();
        let mut moved = 0.0;
        for drawn in layout.drawn.iter().filter(shown) {
            let at = point(drawn);
            let by = moves.at(at.y);
            if by != moved {
                sink.lines_moved(by)?;
                moved = by;
            }
            charge(emit_work(model, drawn, at.x))?;
            emit(sink, at.moved_down(by), drawn, top + height)?;
        }
        if moved != 0.0 {
            sink.lines_moved(0.0)?;
        }
        let froms: Vec<f64> = story
            .beside
            .iter()
            .map(|beside| {
                let from = match (beside.from, blocks.get(beside.from.index())) {
                    (BesideFrom::After(_), Some(Block::Para(para))) => lines
                        .iter()
                        .rev()
                        .find(|l| std::ptr::eq(l.para, para))
                        .map(|l| l.at.y + moves.at(l.at.y) + l.line.height + para.after_spacing()),
                    (BesideFrom::Before(_), Some(Block::Para(para))) => lines
                        .iter()
                        .find(|l| std::ptr::eq(l.para, para) && l.line.pieces.start == 0)
                        .map(|l| l.at.y),
                    (BesideFrom::Before(_), Some(Block::Table(table))) => layout
                        .drawn
                        .iter()
                        .find(|d| matches!(d.item, Item::Row(t, ..) if std::ptr::eq(t, table)))
                        .map(|d| point(d).y + moves.at(point(d).y)),
                    _ => None,
                };
                from.unwrap_or(top + height)
            })
            .collect();
        if story.frames_flowed {
            self.warnings.push(LayoutWarning {
                code: FEATURE_IGNORED,
                subject: "frames",
                story: story.id,
                page: Some(at.page),
            });
        }
        if layout.overrun {
            self.warnings.push(LayoutWarning {
                code: FEATURE_IGNORED,
                subject: "text below an exact-height row",
                story: story.id,
                page: Some(at.page),
            });
        }
        // Leaving out what follows such a picture is Word's layout; what
        // it does with one in a story's table is unmeasured.
        let unfaithful = layout
            .drawn
            .iter()
            .any(|d| d.offset < end && (!shown(&d) || in_table(&d) && past_half(&d)));
        if unfaithful {
            self.warnings.push(LayoutWarning {
                code: STORY_OVERFLOW,
                subject: story.id.kind(),
                story: story.id,
                page: Some(at.page),
            });
        }
        let unmodelled = unmeasured
            || text_beside(story.id, &floating, &lines, &moves, charge)?
            || wraps_over(&lines, &bands, &moves);
        let text_boxes: Vec<_> = anchored
            .iter()
            .filter_map(|(anchor, spot, _)| {
                let object = &model.objects[anchor.object as usize];
                let ObjectKind::TextBox(text_box) = &object.kind else {
                    return None;
                };
                let framed = Framed {
                    rect: anchor::place(anchor, object, spot),
                    frame: text_box.frame,
                    behind: anchor.behind,
                    order: anchor.order,
                };
                Some((&text_box.blocks, framed))
            })
            .collect();
        if unmodelled {
            self.warn_wrap(story.id, at.page);
        }
        for (blocks, framed) in text_boxes {
            self.text_box(blocks, framed, story.id, at, context, sink, charge)?;
        }
        for (beside, from) in story.beside.iter().zip(froms) {
            self.beside(beside, story.id, from, &page, at, context, sink, charge)?;
        }
        Ok(Room {
            top,
            height,
            keeps,
            bands,
            floating,
        })
    }

    /// A frame's lines `place.y` below `from`, across the page as its
    /// `w:framePr` puts a frame as wide as its widest line.
    #[allow(clippy::too_many_arguments)]
    fn beside<S: Sink>(
        &mut self,
        beside: &Beside,
        story: StoryId,
        from: f64,
        page: &Page,
        at: PageAt,
        context: &Context<'_>,
        sink: &mut S,
        charge: &mut dyn FnMut(Work) -> Result<u64>,
    ) -> Result<()> {
        let model = self.model;
        let mut blocks = beside.blocks.clone();
        let doubts = fields::show(&mut blocks, context);
        self.warnings.extend(doubts.warnings(story, Some(at.page)));
        let wide = story_layout(&blocks, model, page.text_width, charge(Work::default())?);
        charge(wide.work)?;
        let width = wide
            .drawn
            .iter()
            .filter_map(|drawn| match &drawn.item {
                Item::Line(para, line) => Some(line.right - line.slack + para.right),
                Item::Row(..) | Item::Box(_) => None,
            })
            .fold(0.0, f64::max);
        drop(wide);
        let layout = story_layout(&blocks, model, width, charge(Work::default())?);
        charge(layout.work)?;
        let place = beside.place;
        let x = frame_x(&place, page, at.odd, width);
        let y = from + place.y.unwrap_or(0.0);
        for drawn in &layout.drawn {
            let point = Point {
                x: x + drawn.x,
                y: y + drawn.offset + drawn.down,
            };
            charge(emit_work(model, drawn, point.x))?;
            emit(sink, point, drawn, y + layout.content)?;
        }
        Ok(())
    }

    /// A text box's lines inside its insets, with its fields' values on
    /// the page. Word for Mac aligns the text with its last paragraph's
    /// space after and fits an `a:spAutoFit` box's height to it
    /// (`tb1-frame`, `tb2-autofit-layers`).
    #[allow(clippy::too_many_arguments)]
    fn text_box<S: Sink>(
        &mut self,
        blocks: &[Block],
        mut framed: Framed,
        story: StoryId,
        at: PageAt,
        context: &Context<'_>,
        sink: &mut S,
        charge: &mut dyn FnMut(Work) -> Result<u64>,
    ) -> Result<()> {
        let shown;
        let blocks = if fields::per_page(blocks) {
            let mut copy = blocks.to_vec();
            let doubts = fields::show(&mut copy, context);
            self.warnings.extend(doubts.warnings(story, Some(at.page)));
            shown = copy;
            &shown
        } else {
            blocks
        };
        let model = self.model;
        let [left, top, right, bottom] = framed.frame.text_insets();
        let width = (framed.rect.width - left - right).max(0.0);
        let layout = story_layout(blocks, model, width, charge(Work::default())?);
        charge(layout.work)?;
        if framed.frame.fits {
            framed.rect.height = layout.content + top + bottom;
        }
        let room = (framed.rect.height - top - bottom - layout.content).max(0.0);
        let down = match framed.frame.align {
            BoxAlign::Top => 0.0,
            BoxAlign::Center => room / 2.0,
            BoxAlign::Bottom => room,
        };
        sink.text_box(&framed)?;
        for drawn in &layout.drawn {
            let point = Point {
                x: framed.rect.x + left + drawn.x,
                y: framed.rect.y + top + down + drawn.offset + drawn.down,
            };
            charge(emit_work(model, drawn, point.x))?;
            emit(sink, point, drawn, framed.rect.y + framed.rect.height)?;
        }
        sink.text_box_end()
    }
}

/// Where a frame `width` wide starts across the page: from the page, or
/// else the margins, by `w:x` or `w:xAlign`.
fn frame_x(place: &FramePlace, page: &Page, odd: bool, width: f64) -> f64 {
    let (start, size) = match place.from_x {
        Some("page") => (0.0, page.width),
        _ => (page.left, page.text_width),
    };
    let end = start + size - width;
    match place.x_align {
        Some("center") => start + (size - width) / 2.0,
        Some("right") => end,
        Some("inside") if !odd => end,
        Some("outside") if odd => end,
        Some(_) => start,
        None => start + place.x.unwrap_or(0.0),
    }
}

/// What drawing `drawn` at `x` costs: a step, and one a leader character.
fn emit_work(model: &Model, drawn: &Drawn<'_>, x: f64) -> Work {
    let leaders = match &drawn.item {
        Item::Line(para, line) => line.leader_count(para, model, x),
        Item::Row(..) | Item::Box(_) => 0,
    };
    Work::steps(1 + leaders)
}

/// A story's line, row or paragraph box at `point`; a box is cut off at `bottom`.
fn emit<S: Sink>(sink: &mut S, point: Point, drawn: &Drawn<'_>, bottom: f64) -> Result<()> {
    match &drawn.item {
        Item::Line(para, line) => sink.line(point, para, line),
        Item::Row(table, row, slice) => sink.row(point, table, *row, slice),
        Item::Box(boxed) => match boxed.moved(point).within(f64::NEG_INFINITY, bottom) {
            Some(boxed) => sink.para_box(&boxed),
            None => Ok(()),
        },
    }
}

/// A story's line where it is drawn.
struct StoryLine<'a> {
    at: Point,
    para: &'a Para,
    line: &'a Line,
    /// The space before it that its paragraph keeps.
    above: f64,
}

/// Each anchor on a story's `lines`, what it is placed against and its
/// paragraph.
fn anchored<'a>(
    page: &'a Page,
    odd: bool,
    lines: &[StoryLine<'a>],
    margin_top: f64,
) -> Vec<(&'a Anchor, Spot<'a>, &'a Para)> {
    let mut out = Vec::new();
    let mut para_top = 0.0;
    for &StoryLine {
        at: point,
        para,
        line,
        above,
    } in lines
    {
        if line.pieces.start == 0 {
            para_top = point.y - above;
        }
        for anchor in anchor::on_line(para, line) {
            let spot = Spot {
                page,
                column: point.x,
                column_width: page.text_width,
                odd,
                para_top,
                line_top: point.y,
                line_height: line.height,
                character: point.x + line.start,
                mode_15: para.mode_15,
                margin_top,
            };
            out.push((anchor, spot, para));
        }
    }
    out
}

/// A story's lines with its top at `top`, their objects and bands, and
/// how far its lines move below the bands.
struct Wrapped<'a> {
    top: f64,
    lines: Vec<StoryLine<'a>>,
    anchored: Vec<(&'a Anchor, Spot<'a>, &'a Para)>,
    floating: Vec<Floating>,
    bands: Vec<Band>,
    moves: Moves,
}

impl Wrapped<'_> {
    /// A band of an object placed from the margin.
    fn has_margin_band(&self) -> bool {
        self.bands
            .iter()
            .any(|band| self.floating[band.floating].anchor.y.from == Relative::Margin)
    }

    /// A mode 15 line and a band or contour that moves lines below it.
    fn has_line_moving_band(&self) -> bool {
        self.bands.iter().any(|band| band.moves_lines)
            && self.lines.iter().any(|line| line.para.mode_15)
    }
}

/// Places a story's `items` from `top` and moves its lines below the bands
/// of its objects; each test against a contour is charged its points.
#[allow(clippy::too_many_arguments)]
fn lay_out_at<'a>(
    model: &'a Model,
    page: &'a Page,
    odd: bool,
    story: StoryId,
    items: &[&'a Drawn<'a>],
    top: f64,
    margin_top: f64,
    column: (f64, f64),
    charge: &mut dyn FnMut(Work) -> Result<u64>,
) -> Result<Wrapped<'a>> {
    let mut previous = None;
    let lines: Vec<_> = items
        .iter()
        .filter_map(|drawn| match &drawn.item {
            Item::Line(para, line) => {
                let at = Point {
                    x: page.left + drawn.x,
                    y: top + drawn.offset + drawn.down,
                };
                Some((at, *para, line))
            }
            Item::Row(..) | Item::Box(_) => None,
        })
        .map(|(at, para, line)| {
            let above = if line.pieces.start == 0 {
                at.y - anchor::para_top(para, at.y, previous)
            } else {
                0.0
            };
            previous = Some(at.y + line.height);
            StoryLine {
                at,
                para,
                line,
                above,
            }
        })
        .collect();
    let anchored = anchored(page, odd, &lines, margin_top);
    let floating: Vec<Floating> = anchored
        .iter()
        .map(|(anchor, spot, _)| {
            let object = &model.objects[anchor.object as usize];
            let (rect, bounds, keeps) = anchor::furniture(anchor, object, spot);
            Floating {
                anchor: (*anchor).clone(),
                rect,
                bounds,
                keeps,
                took_room: false,
            }
        })
        .collect();
    let bands = bands(story, &floating);
    // Placing a contour, kept or not, and testing each line against it,
    // walks its points.
    let walks = 3 + lines.len() as u64;
    for floating in floating.iter().filter(|f| f.anchor.wrap == Wrap::Contour) {
        charge(Work::steps(
            walks * floating.anchor.polygon.len().max(4) as u64,
        ))?;
    }
    let moves = below_bands(&lines, &bands, column, charge)?;
    Ok(Wrapped {
        top,
        lines,
        anchored,
        floating,
        bands,
        moves,
    })
}

/// The bands of a story's wrapping objects.
fn bands(story: StoryId, floating: &[Floating]) -> Vec<Band> {
    floating
        .iter()
        .enumerate()
        .filter_map(|(index, floating)| {
            let moves_lines = moves_lines(story, &floating.anchor);
            let (top, bottom, contour) = match floating.keeps {
                Keeps::Band => {
                    let (top, bottom) = floating.reach();
                    (top, bottom, None)
                }
                Keeps::Contour => {
                    let contour = Contour::new(&floating.anchor, floating.rect);
                    (contour.top(), contour.bottom(), Some(contour))
                }
                Keeps::Nothing | Keeps::Beside => return None,
            };
            Some(Band {
                top,
                bottom,
                story,
                moves_lines,
                floating: index,
                contour,
            })
        })
        .collect()
}

/// Whether one of a story's lines holds text across an object of its own
/// that keeps text beside it, which Word wraps otherwise than modelled.
/// Each test is charged.
fn text_beside(
    story: StoryId,
    floating: &[Floating],
    lines: &[StoryLine<'_>],
    moves: &Moves,
    charge: &mut dyn FnMut(Work) -> Result<u64>,
) -> Result<bool> {
    let beside = floating.iter().filter(|f| f.keeps == Keeps::Beside);
    for obstacle in beside.filter_map(|floating| Obstacle::of(floating, None, story)) {
        charge(Work::steps(lines.len() as u64))?;
        let crosses = lines.iter().any(|StoryLine { at, line, .. }| {
            let x = at.x + line.start;
            let across = obstacle.across(at.y + moves.at(at.y), line.height);
            line.width > EPSILON
                && across.is_some_and(|(start, end)| {
                    x < end - EPSILON && x + line.width > start + EPSILON
                })
        });
        if crosses {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How far a header's or footer's lines move down: each from compatibility
/// mode 15 that a band crosses, with the space above it, starts at its
/// bottom (`hw18`, `ha01` to `ha21`, `hc05`, `fb01`); one a contour keeps
/// out moves down by its single height and space above until it clears it
/// (`hc01`, `hc04`, `hcp07` to `hcp11`; a footer's, `rq05`). Those after
/// it follow. Below mode 15 they stay.
/// Each test against a contour is charged its points.
fn below_bands(
    lines: &[StoryLine<'_>],
    bands: &[Band],
    column: (f64, f64),
    charge: &mut dyn FnMut(Work) -> Result<u64>,
) -> Result<Moves> {
    let mut bands: Vec<_> = bands.iter().filter(|band| band.moves_lines).collect();
    bands.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut moves = Moves::default();
    for StoryLine {
        at,
        para,
        line,
        above,
    } in lines
    {
        if !para.mode_15 {
            continue;
        }
        let shift = moves.at(at.y);
        let mut top = at.y + shift - above;
        for band in &bands {
            // A band counts the line's spaced height, a contour its single
            // one (`tt01`); a header line with multiple spacing is unmeasured.
            match &band.contour {
                None if band.keeps_out(top, above + line.height, column, line.width) => {
                    top = band.bottom;
                }
                None => {}
                Some(contour) => {
                    let step = above + line.fit;
                    while step > EPSILON && {
                        charge(Work::steps(contour.points()))?;
                        band.keeps_out(top, step, column, line.width)
                    } {
                        top += step;
                    }
                }
            }
        }
        let top = top + above;
        if top > at.y + shift + EPSILON {
            moves.0.push((at.y, top - at.y));
        }
    }
    Ok(moves)
}

/// Whether a story's line still lies across a band from compatibility
/// mode 15, or holds text beside a contour, where Word wraps it otherwise
/// than modelled.
fn wraps_over(lines: &[StoryLine<'_>], bands: &[Band], moves: &Moves) -> bool {
    lines.iter().any(|StoryLine { at, para, line, .. }| {
        let top = at.y + moves.at(at.y);
        bands.iter().any(|band| match &band.contour {
            None => para.mode_15 && band.crosses(top, line.height),
            Some(contour) => {
                line.width > EPSILON
                    && contour
                        .across(top + EPSILON, top + line.height - EPSILON)
                        .is_some()
            }
        })
    })
}

/// A story's moved lines: each one's top before the move and how far it
/// and everything after it move, in order down the story.
#[derive(Default)]
struct Moves(Vec<(f64, f64)>);

impl Moves {
    /// How far what starts at `y` moves.
    fn at(&self, y: f64) -> f64 {
        self.0
            .iter()
            .rev()
            .find(|(from, _)| *from <= y + EPSILON)
            .map_or(0.0, |(_, by)| *by)
    }

    fn total(&self) -> f64 {
        self.0.last().map_or(0.0, |(_, by)| *by)
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Word for Mac moves a mode 15 header's or footer's lines below an object
/// placed from the page or its paragraph (`ha10`, `ha21`, `fb01`, `fb03`),
/// and a footer's below a top-and-bottom or square one placed from the
/// margin (`fp01` to `fp05`, `mq01`, `mq02`); one placed from a margin
/// leaves a header's and lands elsewhere than its position (`ha09`, `ha19`,
/// `ha20`).
fn moves_lines(story: StoryId, anchor: &Anchor) -> bool {
    match anchor.y.from {
        Relative::Page | Relative::Paragraph => true,
        Relative::Margin => matches!(story, StoryId::Footer(_)),
        _ => false,
    }
}

fn holds_object(drawn: &Drawn<'_>) -> bool {
    let Item::Line(para, line) = &drawn.item else {
        return false;
    };
    line.drawn(para)
        .iter()
        .any(|piece| matches!(piece, Piece::Object { .. }))
}

#[derive(Clone, Copy)]
enum Side {
    Header,
    /// The most height it may take, and where the header leaves the body.
    Footer {
        room: f64,
        top: f64,
    },
}
