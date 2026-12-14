mod build;
mod cascade;
mod colour;
mod edges;
mod equation;
mod formatting;
mod ligate;
mod look;
#[cfg(feature = "pdf")]
mod marks;
mod math;
mod notes;
mod numbering;
mod object;
mod props;
mod styles;
mod table;
mod text_box;
mod theme;

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use super::fields::{
    Context, FieldSpan, LayoutWarning, NumberFormat, Properties, Unmeasured, Values,
};
use super::fonts::{Face, FaceSource, FontBook, FontKind};
use super::variation::Style;
use crate::authoring::SectionStart;
use crate::package::rels::{Relationship, rt};
use crate::txn::Txn;
use crate::wml::{Compat, R, W, on_off, w_attr, w_child};
use crate::xml::{NodeId, XmlTree};
use crate::{Error, Result};
pub(crate) use build::Measurer;
#[cfg(feature = "pdf")]
pub(crate) use build::field_link;
#[cfg(feature = "pdf")]
pub(crate) use cascade::Parts;
pub use colour::{Colour, Rgb};
pub use edges::Edges;
#[cfg(feature = "pdf")]
pub(crate) use edges::rank;
pub(crate) use formatting::Formatting;
#[cfg(feature = "pdf")]
pub(crate) use formatting::ParaFormat;
pub use look::{Appearance, Border, BorderStyle, Caps, Link, Strike, Underline, UnderlineStyle};
pub(crate) use look::{ParaBorders, VAlign};
#[cfg(feature = "pdf")]
pub(crate) use marks::{approximated, diagonal, patterned};
pub(crate) use math::MathScripts;
#[cfg(feature = "pdf")]
pub(crate) use math::{CAMBRIA_MATH, linear_text, linearize};
#[cfg(feature = "pdf")]
pub(crate) use notes::custom_mark_follows;
pub use notes::{NoteCounter, NoteId, NoteKind, NoteSettings, NoteStory, Notes, SeparatorSpacing};
#[cfg(feature = "pdf")]
pub(crate) use notes::{NoteNumbering, NotePosition, Restart};
#[cfg(test)]
pub(crate) use object::Position;
pub use object::{Anchor, Object, ObjectKind, Wrap};
#[cfg(feature = "pdf")]
pub(crate) use object::{Picture, is_watermark, wrap_of};
pub(crate) use object::{Place, Relative};
use props::{FontRef, twips};
#[cfg(feature = "pdf")]
pub(crate) use props::{Frame, RPr, horizontal};
#[cfg(feature = "markdown")]
pub(crate) use table::ColumnMinimum;
#[cfg(feature = "pdf")]
pub(crate) use table::{TableCtx, cell_deleted, header_rows, row_deleted, unmeasured_join};
pub use text_box::{BoxAlign, BoxFrame, TextBox};
pub use theme::FontTable;

#[derive(Debug, Clone, Copy)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub exact_top: bool,
    pub exact_bottom: bool,
    pub header: f64,
    pub footer: f64,
    pub left: f64,
    pub right: f64,
    pub even: (f64, f64),
    pub text_width: f64,
    pub column: f64,
}

impl Page {
    pub(crate) fn on(&self, odd: bool) -> Page {
        if odd {
            *self
        } else {
            Page {
                left: self.even.0,
                right: self.even.1,
                ..*self
            }
        }
    }

    pub(crate) fn body_top(&self, header: Option<f64>) -> f64 {
        match header {
            Some(height) if !self.exact_top => self.top.max(self.header + height),
            _ => self.top,
        }
    }

    pub(crate) fn body_bottom(&self, footer: Option<f64>) -> f64 {
        match footer {
            Some(height) if !self.exact_bottom => self.bottom.max(self.footer + height),
            _ => self.bottom,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Binding {
    mirror: bool,
    gutter_at_top: bool,
    even_and_odd: bool,
}

impl Binding {
    fn read(settings: Option<&XmlTree>) -> Binding {
        let set = |name: &str| crate::wml::setting_on(settings, name);
        Binding {
            mirror: set("mirrorMargins"),
            gutter_at_top: set("gutterAtTop"),
            even_and_odd: set("evenAndOddHeaders"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StoryId {
    #[default]
    Body,
    Header(u32),
    Footer(u32),
    Footnotes,
    Endnotes,
}

impl StoryId {
    pub(crate) fn kind(self) -> &'static str {
        match self {
            StoryId::Body => "body",
            StoryId::Header(_) => "header",
            StoryId::Footer(_) => "footer",
            StoryId::Footnotes => "footnotes",
            StoryId::Endnotes => "endnotes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum StoryKind {
    Header,
    Footer,
}

impl StoryKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            StoryKind::Header => "header",
            StoryKind::Footer => "footer",
        }
    }

    fn next_story(self, stories: &[Story]) -> StoryId {
        let header = self == StoryKind::Header;
        let n = stories.iter().filter(|s| s.is_header() == header).count() as u32 + 1;
        if header {
            StoryId::Header(n)
        } else {
            StoryId::Footer(n)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Both,
    Distribute,
    LowKashida,
    MediumKashida,
    HighKashida,
    ThaiDistribute,
}

impl Align {
    fn read(value: Option<&str>) -> Align {
        match value {
            Some("center") => Align::Center,
            Some("right" | "end") => Align::Right,
            Some("both") => Align::Both,
            Some("distribute") => Align::Distribute,
            Some("lowKashida") => Align::LowKashida,
            Some("mediumKashida") => Align::MediumKashida,
            Some("highKashida") => Align::HighKashida,
            Some("thaiDistribute") => Align::ThaiDistribute,
            _ => Align::Left,
        }
    }

    pub fn justified(self) -> bool {
        !matches!(self, Align::Left | Align::Center | Align::Right)
    }

    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Both => "both",
            Align::Distribute => "distribute",
            Align::LowKashida => "lowKashida",
            Align::MediumKashida => "mediumKashida",
            Align::HighKashida => "highKashida",
            Align::ThaiDistribute => "thaiDistribute",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineRule {
    #[default]
    Auto,
    Exact,
    AtLeast,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSpacing {
    Multiple(f64),
    Exact(f64),
    AtLeast(f64),
}

impl Default for LineSpacing {
    fn default() -> Self {
        LineSpacing::Multiple(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TabKind {
    Left,
    Right,
    Center,
    Decimal,
    Bar,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Leader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    Heavy,
    MiddleDot,
}

impl Leader {
    fn read(value: Option<&str>) -> Leader {
        match value {
            Some("dot") => Leader::Dot,
            Some("hyphen") => Leader::Hyphen,
            Some("underscore") => Leader::Underscore,
            Some("heavy") => Leader::Heavy,
            Some("middleDot") => Leader::MiddleDot,
            _ => Leader::None,
        }
    }

    pub fn char(self) -> Option<char> {
        match self {
            Leader::None => None,
            Leader::Dot => Some('.'),
            Leader::Hyphen => Some('-'),
            Leader::Underscore | Leader::Heavy => Some('_'),
            Leader::MiddleDot => Some('\u{B7}'),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Positional {
    pub kind: TabKind,
    pub indent: bool,
    pub leader: Leader,
}

impl Positional {
    pub(super) fn read(tree: &XmlTree, node: NodeId) -> Positional {
        let kind = match w_attr(tree, node, "alignment") {
            Some("center") => TabKind::Center,
            Some("right") => TabKind::Right,
            _ => TabKind::Left,
        };
        Positional {
            kind,
            indent: w_attr(tree, node, "relativeTo") == Some("indent"),
            leader: Leader::read(w_attr(tree, node, "leader")),
        }
    }

    pub(crate) fn stop(self, para: &Para, width: f64) -> TabStop {
        let (from, to) = if self.indent {
            (para.left, width - para.right)
        } else {
            (0.0, width)
        };
        let pos = match self.kind {
            TabKind::Center => (from + width) / 2.0,
            TabKind::Right => to,
            _ => from,
        };
        TabStop {
            pos,
            kind: self.kind,
            leader: self.leader,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabStop {
    pub pos: f64,
    pub kind: TabKind,
    pub leader: Leader,
}

impl Eq for TabStop {}

impl Hash for TabStop {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.pos + 0.0).to_bits().hash(state);
        (self.kind, self.leader).hash(state);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metric {
    pub height: f64,
    pub ascent: f64,
}

#[derive(Debug, Clone)]
pub enum Piece {
    Char {
        ch: char,
        width: f64,
        metric: u32,
        look: u32,
        hangs: bool,
        ligature: Ligature,
    },
    Tab {
        metric: u32,
        look: u32,
        positional: Option<Positional>,
    },
    LineBreak {
        metric: u32,
        #[cfg_attr(
            not(feature = "pdf"),
            allow(dead_code, reason = "the PDF painter reads it")
        )]
        look: u32,
    },
    PageBreak,
    SoftHyphen {
        width: f64,
        metric: u32,
        look: u32,
    },
    NoteRef {
        note: NoteId,
        width: f64,
        metric: u32,
        look: u32,
    },
    Separator {
        full: bool,
        metric: u32,
        #[cfg_attr(
            not(feature = "pdf"),
            allow(dead_code, reason = "the PDF painter reads it")
        )]
        look: u32,
    },
    Object {
        width: f64,
        height: f64,
        #[cfg_attr(
            not(feature = "pdf"),
            allow(dead_code, reason = "the PDF painter reads it")
        )]
        object: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Ligature {
    #[default]
    None,
    Head(u16),
    Joined(u16),
    Tail,
}

pub(crate) const SOFT_HYPHEN: char = '\u{AD}';

pub(crate) fn read_as(ch: char) -> char {
    if ch == SOFT_HYPHEN { '-' } else { ch }
}

impl Piece {
    fn into_soft_hyphen(self) -> Piece {
        match self {
            Piece::Char {
                width,
                metric,
                look,
                ..
            } => Piece::SoftHyphen {
                width,
                metric,
                look,
            },
            piece => piece,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Label {
    pub pieces: Vec<Piece>,
    pub width: f64,
    pub metric: Option<u32>,
    pub tab: bool,
    pub space: f64,
    pub align: Align,
}

impl Label {
    pub(crate) fn lead(&self) -> f64 {
        let extent = self.width + self.space;
        match self.align {
            Align::Center => extent / 2.0,
            Align::Right => extent,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Equation {
    pub pieces: std::ops::Range<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Para {
    pub story: StoryId,
    pub node: Option<NodeId>,
    pub pieces: Vec<Piece>,
    pub before: f64,
    pub after: f64,
    pub before_auto: bool,
    pub after_auto: bool,
    pub line: LineSpacing,
    pub left: f64,
    pub right: f64,
    pub first: f64,
    pub frame: Option<FramePlace>,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub contextual: bool,
    pub in_normal: bool,
    pub align: Align,
    pub overflow_punct: bool,
    pub style: Arc<str>,
    pub tabs: Arc<[TabStop]>,
    pub label: Option<Label>,
    pub mark: u32,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub mark_face: u32,
    pub bookmarks: Vec<Bookmark>,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub outline: Option<u8>,
    pub fields: Vec<FieldSpan>,
    pub equations: Vec<Equation>,
    pub section_break: Option<usize>,
    pub shade: Option<Rgb>,
    pub borders: Option<Box<ParaBorders>>,
    pub anchors: Vec<Anchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub piece: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub width: f64,
    pub margins: [f64; 4],
    pub blocks: Vec<Block>,
    pub vmerge: u8,
    pub column: usize,
    pub fill: Option<Rgb>,
    pub valign: VAlign,
    pub merge_shift: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub height: Option<(f64, bool)>,
    pub border_top: f64,
    pub border_bottom: f64,
    pub border_cut: f64,
    pub border_close: f64,
    pub cant_split: bool,
    pub header: bool,
    pub keep_next: bool,
    pub node: Option<NodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FramePlace {
    pub from_y: Option<&'static str>,
    pub y: Option<f64>,
    pub y_align: Option<&'static str>,
    pub from_x: Option<&'static str>,
    pub x: Option<f64>,
    pub x_align: Option<&'static str>,
    pub wrap: Option<&'static str>,
    pub sized: bool,
}

const ANCHORS: &[&str] = &["text", "margin", "page"];
const Y_ALIGNS: &[&str] = &["inline", "top", "center", "bottom", "inside", "outside"];
const X_ALIGNS: &[&str] = &["left", "center", "right", "inside", "outside"];
const FRAME_WRAPS: &[&str] = &["auto", "notBeside", "around", "tight", "through", "none"];

impl FramePlace {
    pub(crate) fn beside_footer_lines(&self) -> bool {
        self.from_y == Some("text")
            && self.wrap == Some("none")
            && !self.sized
            && self.y_align.is_none()
    }

    pub(crate) fn frame(tree: &XmlTree, node: NodeId) -> FramePlace {
        FramePlace {
            wrap: written(tree, node, "wrap", FRAME_WRAPS),
            sized: ["w", "h"]
                .iter()
                .any(|name| w_attr(tree, node, name).is_some()),
            ..FramePlace::read(
                tree,
                node,
                ["vAnchor", "y", "yAlign", "hAnchor", "x", "xAlign"],
            )
        }
    }

    pub(crate) fn table(tree: &XmlTree, node: NodeId) -> FramePlace {
        let names = [
            "vertAnchor",
            "tblpY",
            "tblpYSpec",
            "horzAnchor",
            "tblpX",
            "tblpXSpec",
        ];
        FramePlace::read(tree, node, names)
    }

    fn read(tree: &XmlTree, node: NodeId, names: [&str; 6]) -> FramePlace {
        let [from_y, y, y_align, from_x, x, x_align] = names;
        FramePlace {
            from_y: written(tree, node, from_y, ANCHORS),
            y: props::twips(tree, node, y),
            y_align: written(tree, node, y_align, Y_ALIGNS),
            from_x: written(tree, node, from_x, ANCHORS),
            x: props::twips(tree, node, x),
            x_align: written(tree, node, x_align, X_ALIGNS),
            wrap: None,
            sized: false,
        }
    }
}

fn written(
    tree: &XmlTree,
    node: NodeId,
    name: &str,
    known: &[&'static str],
) -> Option<&'static str> {
    w_attr(tree, node, name).map(|value| {
        known
            .iter()
            .copied()
            .find(|k| *k == value)
            .unwrap_or("other")
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub story: StoryId,
    pub rows: Vec<Row>,
    pub headers: usize,
    pub grid: Vec<f64>,
    pub indent: f64,
    pub shift: f64,
    pub align: TableAlign,
    pub auto_width: bool,
    pub edges: Edges,
    pub floating: Option<FramePlace>,
    pub above: Option<Arc<str>>,
}

impl Table {
    pub fn held_with_next(&self, row: usize) -> bool {
        let kept = |row: usize| self.rows.get(row).is_some_and(|row| row.keep_next);
        kept(row) || row < self.headers && kept(self.headers)
    }

    pub fn chain_next(&self, from: usize) -> Option<usize> {
        (from..self.rows.len()).find(|&row| !self.held_with_next(row))
    }

    pub fn width(&self) -> f64 {
        self.grid.last().copied().unwrap_or(0.0)
    }

    pub(crate) fn first_para(&self) -> Option<&Para> {
        match self.rows.first()?.cells.first()?.blocks.first()? {
            Block::Para(para) => Some(para),
            Block::Table(_) => None,
        }
    }

    pub fn left(&self, room: f64) -> f64 {
        match self.align {
            TableAlign::Left => self.indent,
            TableAlign::Center => (room - self.width()) / 2.0 - self.shift,
            TableAlign::Right => room - self.width() - self.shift - self.right_half(),
        }
    }

    fn right_half(&self) -> f64 {
        let right = self.grid.len().saturating_sub(1);
        self.edges
            .vertical(0, right)
            .map_or(0.0, |border| border.thickness() / 2.0)
    }

    pub fn cell_lefts(&self, row: usize) -> impl Iterator<Item = f64> + '_ {
        self.rows[row].cells.iter().scan(0.0, |x, cell| {
            let left = self.grid.get(cell.column).copied().unwrap_or(*x);
            *x = left + cell.width;
            Some(left)
        })
    }
}

#[derive(Debug, Clone)]
pub struct FieldPen {
    pub measurer: Measurer,
    pub look: u32,
    pub glyphs: Vec<(char, Measurer, u32)>,
    shape: Option<u32>,
    edges: [Vec<ligate::Ligating>; 2],
}

impl FieldPen {
    pub(crate) fn ligate(&self, pieces: &mut [Piece], shown: std::ops::Range<usize>) {
        if self.measurer.ligatures() != 0 {
            ligate::ligate_edges(pieces, shown, &self.edges, &self.measurer, self.look);
        }
    }

    pub(crate) fn piece(&self, ch: char) -> Piece {
        if ch == SOFT_HYPHEN {
            return self.piece('-').into_soft_hyphen();
        }
        let (measurer, look) = self
            .glyphs
            .iter()
            .find(|(c, ..)| *c == ch)
            .map_or((&self.measurer, self.look), |(_, m, look)| (m, *look));
        Piece::Char {
            ch,
            width: measurer.width(ch),
            metric: measurer.metric,
            look,
            hangs: false,
            ligature: Ligature::None,
        }
    }
}

#[derive(Debug, Clone)]
#[allow(
    clippy::large_enum_variant,
    reason = "most blocks are paragraphs: boxing them only adds an allocation each"
)]
pub enum Block {
    Para(Para),
    Table(Table),
}

const MAX_PAGE_START: i64 = i32::MAX as i64;
const MAX_PAGE_START_WORD_EXPORTS: i64 = 780;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Slots {
    pub default: Option<usize>,
    pub first: Option<usize>,
    pub even: Option<usize>,
}

impl Slots {
    pub(crate) fn pick(self, title_first: bool, even: bool) -> Option<usize> {
        if title_first {
            self.first
        } else if even {
            self.even
        } else {
            self.default
        }
    }
}

#[derive(Debug, Clone)]
pub struct Story {
    pub id: StoryId,
    pub part: String,
    pub blocks: Vec<Block>,
    pub beside: Vec<Beside>,
    pub frames_flowed: bool,
    pub fields: bool,
}

#[derive(Debug, Clone)]
pub struct Beside {
    pub blocks: Vec<Block>,
    pub place: FramePlace,
    pub from: BesideFrom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BesideFrom {
    After(usize),
    Before(usize),
}

impl BesideFrom {
    pub(crate) fn index(self) -> usize {
        match self {
            BesideFrom::After(index) | BesideFrom::Before(index) => index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FooterBlock {
    Para {
        frame: Option<FramePlace>,
        spaced: bool,
    },
    Table,
}

impl FooterBlock {
    fn beside(self) -> Option<FramePlace> {
        match self {
            FooterBlock::Para { frame, .. } => frame.filter(FramePlace::beside_footer_lines),
            FooterBlock::Table => None,
        }
    }
}

pub(crate) fn beside_runs(
    blocks: &[FooterBlock],
) -> Vec<(Range<usize>, FramePlace, Option<BesideFrom>)> {
    let mut runs = Vec::new();
    let (mut last, mut flowed) = (None, 0);
    let mut index = 0;
    while index < blocks.len() {
        let Some(place) = blocks[index].beside() else {
            last = Some(blocks[index]);
            flowed += 1;
            index += 1;
            continue;
        };
        let start = index;
        while index < blocks.len() && blocks[index].beside() == Some(place) {
            index += 1;
        }
        let next = blocks.get(index);
        let next_framed = matches!(next, Some(FooterBlock::Para { frame: Some(_), .. }));
        let from = match last {
            _ if next_framed => None,
            Some(FooterBlock::Para { frame: None, .. }) => Some(BesideFrom::After(flowed - 1)),
            Some(_) => None,
            None if matches!(next, Some(FooterBlock::Para { spaced: true, .. })) => None,
            None => Some(BesideFrom::Before(0)),
        };
        if from.is_none() {
            last = Some(blocks[index - 1]);
            flowed += index - start;
        }
        runs.push((start..index, place, from));
    }
    runs
}

fn take_beside(blocks: &mut Vec<Block>) -> (Vec<Beside>, bool) {
    let kinds: Vec<FooterBlock> = blocks
        .iter()
        .map(|block| match block {
            Block::Para(para) => FooterBlock::Para {
                frame: para.frame,
                spaced: para.opening_spacing() > 0.0,
            },
            Block::Table(_) => FooterBlock::Table,
        })
        .collect();
    let runs = beside_runs(&kinds);
    let unplaced = runs.iter().any(|(_, _, from)| from.is_none());
    let mut runs = runs
        .into_iter()
        .filter_map(|(range, place, from)| Some((range, place, from?)))
        .peekable();
    let mut beside = Vec::new();
    let mut flowed = Vec::with_capacity(blocks.len());
    let mut group = Vec::new();
    for (index, block) in std::mem::take(blocks).into_iter().enumerate() {
        match runs.peek() {
            Some((range, ..)) if range.contains(&index) => group.push(block),
            _ => flowed.push(block),
        }
        if let Some((_, place, from)) = runs.next_if(|(range, ..)| range.end == index + 1) {
            beside.push(Beside {
                blocks: std::mem::take(&mut group),
                place,
                from,
            });
        }
    }
    *blocks = flowed;
    (beside, unplaced)
}

#[derive(Debug, Clone)]
pub struct Section {
    pub page: Page,
    pub headers: Slots,
    pub footers: Slots,
    pub title_page: bool,
    pub page_start: Option<i64>,
    pub number_format: NumberFormat,
    pub notes: NoteSettings,
    pub start: SectionStart,
    pub valign: VAlign,
    pub number_approximated: bool,
    pub chapter_numbers: bool,
}

#[derive(Debug, Clone)]
#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter reads it")
)]
pub struct RunFace {
    pub family: Rc<str>,
    pub name: Rc<str>,
    pub theme: bool,
    pub bold: bool,
    pub italic: bool,
    pub face: Arc<Face>,
    pub source: FaceSource,
    pub style_missing: bool,
    pub restricted: bool,
}

impl RunFace {
    pub(crate) fn upright_from_italic(&self) -> bool {
        matches!(
            self.source,
            FaceSource::Document | FaceSource::Supplied | FaceSource::Alias { .. }
        ) && !self.italic
            && self.face.italic
    }
}

pub struct Model {
    pub sections: Vec<Section>,
    pub blocks: Vec<Block>,
    pub stories: Vec<Story>,
    pub even_and_odd: bool,
    pub metrics: Vec<Metric>,
    pub looks: Vec<Appearance>,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub faces: Vec<RunFace>,
    pub links: Vec<Link>,
    pub objects: Vec<Object>,
    pub default_tab: f64,
    pub warnings: Vec<LayoutWarning>,
    pub compat: Compat,
    pub notes: Notes,
    pub font_table: FontTable,
    pub background_header: Option<usize>,
    pub background_footer: Option<usize>,
    pub max_lines: u64,
}

const MAX_PROPERTY_TEXT: u64 = 1_000_000;

const MAX_LABEL_TEXT: u64 = 1_000_000;

const MAX_LINK_TEXT: u64 = 4_000_000;

struct TextBudget {
    used: u64,
    max: u64,
    name: &'static str,
}

impl TextBudget {
    fn new(name: &'static str, max: u64) -> TextBudget {
        TextBudget { used: 0, max, name }
    }

    fn exceeded(&self) -> bool {
        self.used > self.max
    }

    fn charge(&mut self, amount: u64) -> bool {
        if !self.exceeded() {
            self.used += amount;
        }
        !self.exceeded()
    }

    fn check(&self) -> Result<()> {
        if self.exceeded() {
            return Err(Error::work_bound(self.name, self.max, self.used));
        }
        Ok(())
    }
}

pub(super) struct Builder<'a> {
    fmt: Formatting,
    table: FontTable,
    pub fonts: &'a mut FontBook,
    pub metrics: Vec<Metric>,
    metric_index: HashMap<(u64, u64), u32>,
    looks: Vec<Appearance>,
    look_index: HashMap<Appearance, u32>,
    faces: Vec<RunFace>,
    font_names: HashMap<Option<FontRef>, build::FontName>,
    face_index: HashMap<(build::FontName, Style, usize), u32>,
    faces_with_text: HashSet<u32>,
    glyph_pens: HashMap<(u32, usize), (build::Measurer, u32)>,
    lacking_pens: HashMap<(u32, char), Option<(build::Measurer, u32)>>,
    shapes: ligate::Shapes,
    ligating: Vec<ligate::Ligating>,
    tabs: HashSet<Arc<[TabStop]>>,
    links: Vec<Link>,
    link_index: HashMap<Link, u32>,
    hyperlinks: Hyperlinks,
    parts: HashMap<String, Arc<str>>,
    objects: Vec<Object>,
    link: Option<u32>,
    simple_field: Option<u32>,
    loose: Vec<String>,
    sections_seen: usize,
    story: StoryId,
    notes: notes::NoteState<'a>,
    depth: usize,
    properties: Properties,
    unmeasured: Unmeasured,
    property_text: TextBudget,
    label_text: TextBudget,
    link_text: TextBudget,
    grid_slots: u64,
    max_grid_slots: u64,
    warnings: Vec<LayoutWarning>,
    compat: Compat,
    display: Option<equation::Display>,
}

pub(crate) fn part<'t>(txn: &'t Txn<'_>, from: &str, rel: &str) -> Result<Option<&'t XmlTree>> {
    Ok(named_part(txn, from, rel)?.map(|(_, tree)| tree))
}

fn named_part<'t>(
    txn: &'t Txn<'_>,
    from: &str,
    rel: &str,
) -> Result<Option<(String, &'t XmlTree)>> {
    let Some(name) = readable(txn.part_related_by(from, rel))?.flatten() else {
        return Ok(None);
    };
    Ok(readable(txn.tree(&name))?.map(|tree| (name, tree)))
}

pub(crate) fn readable<T>(read: Result<T>) -> Result<Option<T>> {
    match read {
        Ok(found) => Ok(Some(found)),
        Err(err) if err.kind() == crate::ErrorKind::ResourceLimit => Err(err),
        Err(_) => Ok(None),
    }
}

fn show_properties(blocks: &mut [Block]) {
    let values = Values::default();
    let context = Context {
        values: &values,
        page: None,
    };
    super::fields::show(blocks, &context);
}

fn builder<'a>(
    txn: &'a Txn<'_>,
    main: &str,
    fonts: &'a mut FontBook,
    section_notes: &[NoteSettings],
) -> Result<Builder<'a>> {
    let tree = txn.tree(main)?;
    let settings = part(txn, main, rt::SETTINGS)?;
    let compat = Compat::read(settings);
    let styles = part(txn, main, rt::STYLES)?;
    let mut table = FontTable::read(part(txn, main, rt::FONT_TABLE)?);
    if styles.is_none() {
        table.kind_unless_listed("Aptos", FontKind::Sans);
    }
    let trusted = *txn.document().package().limits() == crate::Limits::trusted();
    let text_limit = |max| if trusted { u64::MAX } else { max };
    Ok(Builder {
        fmt: Formatting::read(
            styles,
            part(txn, main, rt::NUMBERING)?,
            part(txn, main, rt::THEME)?,
            settings,
            &compat,
        ),
        table,
        fonts,
        metrics: Vec::new(),
        metric_index: HashMap::new(),
        looks: Vec::new(),
        look_index: HashMap::new(),
        faces: Vec::new(),
        font_names: HashMap::new(),
        face_index: HashMap::new(),
        faces_with_text: HashSet::new(),
        glyph_pens: HashMap::new(),
        lacking_pens: HashMap::new(),
        shapes: ligate::Shapes::default(),
        ligating: Vec::new(),
        tabs: HashSet::new(),
        links: Vec::new(),
        link_index: HashMap::new(),
        hyperlinks: Hyperlinks::default(),
        parts: HashMap::new(),
        objects: Vec::new(),
        link: None,
        simple_field: None,
        sections_seen: 0,
        story: StoryId::Body,
        notes: notes::NoteState::read(txn, main, settings, section_notes.to_vec())?,
        loose: Vec::new(),
        depth: 0,
        properties: super::fields::properties(txn)?,
        unmeasured: Unmeasured::read(tree, settings),
        property_text: TextBudget::new("max_property_text", MAX_PROPERTY_TEXT),
        label_text: TextBudget::new("max_label_text", text_limit(MAX_LABEL_TEXT)),
        link_text: TextBudget::new("max_link_text", text_limit(MAX_LINK_TEXT)),
        grid_slots: 0,
        max_grid_slots: txn.document().package().limits().max_xml_nodes,
        warnings: Vec::new(),
        compat,
        display: None,
    })
}

fn section_notes(
    tree: &XmlTree,
    sects: &[NodeId],
    settings: Option<&XmlTree>,
) -> Vec<NoteSettings> {
    let note_settings = NoteSettings::document(settings);
    let mut section_notes: Vec<NoteSettings> = sects
        .iter()
        .map(|sect| note_settings.section(tree, *sect))
        .collect();
    if section_notes.is_empty() {
        section_notes.push(note_settings);
    }
    section_notes
}

#[cfg(feature = "markdown")]
pub(super) fn column_minimums(
    txn: &Txn<'_>,
    main: &str,
    fonts: &mut FontBook,
    tables: &[(&str, NodeId)],
) -> Result<Vec<Vec<ColumnMinimum>>> {
    let tree = txn.tree(main)?;
    let sects = w_child(tree, tree.root(), "body")
        .map_or_else(Vec::new, |body| section_properties(tree, body));
    let notes = section_notes(tree, &sects, part(txn, main, rt::SETTINGS)?);
    let mut builder = builder(txn, main, fonts, &notes)?;
    let mut minimums = Vec::with_capacity(tables.len());
    for &(name, tbl) in tables {
        builder.hyperlinks = hyperlinks(txn, name)?;
        builder.parts = related_parts(txn, name)?;
        minimums.push(builder.column_minimums(txn.tree(name)?, tbl));
    }
    Ok(minimums)
}

pub(super) fn build(txn: &Txn<'_>, main: &str, fonts: &mut FontBook) -> Result<Model> {
    let tree = txn.tree(main)?;
    let body = w_child(tree, tree.root(), "body");
    let sects = body.map_or_else(Vec::new, |body| section_properties(tree, body));
    let settings = part(txn, main, rt::SETTINGS)?;
    let section_notes = section_notes(tree, &sects, settings);
    let mut builder = builder(txn, main, fonts, &section_notes)?;
    let compat = builder.compat;
    let styles = part(txn, main, rt::STYLES)?;
    let default_tab = settings
        .and_then(|s| w_child(s, s.root(), "defaultTabStop").and_then(|d| twips(s, d, "val")))
        .unwrap_or(36.0);
    let binding = Binding::read(settings);
    let rels = txn.resolved_relationships(main)?;
    let mut sections = Vec::new();
    let mut stories: Vec<Story> = Vec::new();
    let mut by_part: HashMap<&str, usize> = HashMap::new();
    let background = w_child(tree, tree.root(), "background").is_some();
    let (mut headers, mut footers) = (Slots::default(), Slots::default());
    for (number, (sect, notes)) in sects.iter().zip(&section_notes).enumerate() {
        for StoryRef {
            kind,
            which,
            part: name,
        } in story_references(tree, *sect, &rels)
        {
            let Some(story) = readable(txn.tree(name))? else {
                continue;
            };
            if !by_part.contains_key(name) {
                builder.hyperlinks = hyperlinks(txn, name)?;
                builder.parts = related_parts(txn, name)?;
            }
            let index = *by_part.entry(name).or_insert_with(|| {
                builder.story = kind.next_story(&stories);
                builder.loose.clear();
                let mut blocks = Vec::new();
                builder.blocks(story, story.root(), None, &mut blocks);
                if background && kind == StoryKind::Header && number == 0 {
                    blocks.extend(builder.background_paragraphs(None));
                }
                show_properties(&mut blocks);
                let (beside, frames_flowed) = if kind == StoryKind::Footer {
                    take_beside(&mut blocks)
                } else {
                    (Vec::new(), false)
                };
                stories.push(Story {
                    id: builder.story,
                    part: name.to_string(),
                    fields: super::fields::per_page(&blocks),
                    blocks,
                    beside,
                    frames_flowed,
                });
                stories.len() - 1
            });
            let slots = match kind {
                StoryKind::Header => &mut headers,
                StoryKind::Footer => &mut footers,
            };
            match which.as_str() {
                "first" => slots.first = Some(index),
                "even" => slots.even = Some(index),
                _ => slots.default = Some(index),
            }
        }
        let numbering = w_child(tree, *sect, "pgNumType");
        let format = NumberFormat::of_section(numbering.and_then(|n| w_attr(tree, n, "fmt")));
        let chapters = numbering.is_some_and(|n| w_attr(tree, n, "chapStyle").is_some());
        let start = numbering.and_then(|n| w_attr(tree, n, "start"));
        if start.is_some_and(|v| {
            !v.parse()
                .is_ok_and(|n| (0..=MAX_PAGE_START_WORD_EXPORTS).contains(&n))
        }) {
            builder.warn_document("page number start");
        }
        sections.push(Section {
            page: page_of(tree, Some(*sect), binding),
            headers,
            footers,
            title_page: w_child(tree, *sect, "titlePg").is_some_and(|t| on_off(tree, t)),
            page_start: start
                .and_then(|v| v.parse::<i64>().ok())
                .map(|start| start.clamp(0, MAX_PAGE_START)),
            number_format: format.unwrap_or(NumberFormat::Arabic),
            number_approximated: format.is_none() || chapters,
            chapter_numbers: chapters,
            start: section_start(tree, *sect),
            notes: notes.clone(),
            valign: w_child(tree, *sect, "vAlign")
                .and_then(|v| VAlign::read(w_attr(tree, v, "val")))
                .unwrap_or_default(),
        });
    }
    if sections.is_empty() {
        sections.push(Section {
            page: page_of(tree, None, binding),
            headers,
            footers,
            title_page: false,
            page_start: None,
            number_format: NumberFormat::Arabic,
            start: SectionStart::NewPage,
            notes: section_notes[0].clone(),
            valign: VAlign::Top,
            number_approximated: false,
            chapter_numbers: false,
        });
    }
    let mut background_story = |kind: StoryKind| {
        builder.story = kind.next_story(&stories);
        builder.parts = HashMap::new();
        let style = styles.and_then(|tree| paragraph_style_named(tree, kind.name()));
        let mut blocks = builder.background_paragraphs(style);
        if kind == StoryKind::Header {
            blocks.extend(builder.background_paragraphs(None));
        }
        stories.push(Story {
            id: builder.story,
            part: main.to_string(),
            blocks,
            beside: Vec::new(),
            frames_flowed: false,
            fields: false,
        });
        stories.len() - 1
    };
    let background_header = background.then(|| background_story(StoryKind::Header));
    let background_footer = background.then(|| background_story(StoryKind::Footer));
    builder.story = StoryId::Body;
    builder.hyperlinks = hyperlinks(txn, main)?;
    builder.loose.clear();
    builder.parts = related_parts(txn, main)?;
    let mut blocks = Vec::new();
    if let Some(body) = body {
        builder.blocks(tree, body, None, &mut blocks);
    }
    let notes = builder.note_stories();
    for budget in [
        &builder.property_text,
        &builder.label_text,
        &builder.link_text,
    ] {
        budget.check()?;
    }
    if builder.grid_slots > builder.max_grid_slots {
        return Err(Error::grid_slots(
            builder.max_grid_slots,
            builder.grid_slots,
        ));
    }
    if builder.fmt.numbering.start_changed {
        builder.warn_document("list number start");
    }
    let mut model = Model {
        sections,
        blocks,
        stories,
        even_and_odd: binding.even_and_odd,
        metrics: builder.metrics,
        looks: builder.looks,
        faces: builder.faces,
        links: builder.links,
        objects: builder.objects,
        default_tab,
        warnings: builder.warnings,
        compat,
        notes,
        font_table: builder.table,
        background_header,
        background_footer,
        max_lines: txn.document().package().limits().max_xml_units,
    };
    model.warn_number_format();
    Ok(model)
}

impl Model {
    fn warn_number_format(&mut self) {
        if !self.sections.iter().any(|s| s.number_approximated) {
            return;
        }
        let chapters = self.sections.iter().any(|s| s.chapter_numbers);
        let mut warnings: Vec<_> = self
            .texts()
            .filter(|(_, blocks)| {
                super::fields::takes_section_format(blocks)
                    || chapters && super::fields::takes_page_number(blocks)
            })
            .map(|(story, _)| LayoutWarning {
                code: super::fields::FIELD_FORMAT_APPROXIMATED,
                subject: "page number",
                story,
                page: None,
            })
            .collect();
        warnings.dedup();
        self.warnings.extend(warnings);
    }

    pub(crate) fn texts(&self) -> impl Iterator<Item = (StoryId, &[Block])> {
        let furniture = self.stories.iter().flat_map(|story| {
            let boxes = story
                .blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Para(para) => Some(para),
                    Block::Table(_) => None,
                })
                .flat_map(|para| &para.anchors)
                .filter_map(|anchor| match &self.objects[anchor.object as usize].kind {
                    ObjectKind::TextBox(text_box) => Some(text_box.blocks.as_slice()),
                    _ => None,
                });
            let beside = story.beside.iter().map(|b| b.blocks.as_slice());
            std::iter::once(story.blocks.as_slice())
                .chain(beside)
                .chain(boxes)
                .map(|blocks| (story.id, blocks))
        });
        std::iter::once((StoryId::Body, self.blocks.as_slice())).chain(furniture)
    }

    pub(crate) fn shows(&self, story: StoryId) -> bool {
        let Some(index) = self.stories.iter().position(|s| s.id == story) else {
            return matches!(
                story,
                StoryId::Body | StoryId::Footnotes | StoryId::Endnotes
            );
        };
        self.sections.iter().any(|section| {
            [section.headers, section.footers].iter().any(|slots| {
                slots.default == Some(index)
                    || (section.title_page && slots.first == Some(index))
                    || (self.even_and_odd && slots.even == Some(index))
            })
        })
    }

    #[cfg(feature = "pdf")]
    pub(crate) fn shows_first(&self, story: StoryId) -> bool {
        let Some(index) = self.stories.iter().position(|s| s.id == story) else {
            return self.shows(story);
        };
        let Some(section) = self.sections.first() else {
            return false;
        };
        let even = self.even_and_odd && section.page_start.unwrap_or(1) % 2 == 0;
        [section.headers, section.footers]
            .iter()
            .any(|slots| slots.pick(section.title_page, even) == Some(index))
    }
}

impl Builder<'_> {
    fn background_paragraphs(&mut self, style: Option<&str>) -> Vec<Block> {
        let mut tree = crate::xml::parse_str(&format!(
            r#"<w:hdr xmlns:w="{W}"><w:p><w:pPr><w:pStyle w:val=""/></w:pPr></w:p></w:hdr>"#
        ))
        .expect("fixed markup");
        let p_style = tree
            .descendants(tree.root())
            .find(|&node| tree.is(node, W, "pStyle"))
            .expect("fixed markup");
        match style {
            Some(id) => tree
                .set_attr(p_style, Some(W), "val", id)
                .expect("an element"),
            None => tree.detach(p_style).expect("an element"),
        }
        let mut blocks = Vec::new();
        self.blocks(&tree, tree.root(), None, &mut blocks);
        blocks
    }
}

fn paragraph_style_named<'t>(tree: &'t XmlTree, name: &str) -> Option<&'t str> {
    crate::wml::w_children(tree, tree.root(), "style")
        .filter(|&style| w_attr(tree, style, "type").is_none_or(|kind| kind == "paragraph"))
        .find(|&style| {
            w_child(tree, style, "name")
                .and_then(|n| w_attr(tree, n, "val"))
                .is_some_and(|val| val.eq_ignore_ascii_case(name))
        })
        .and_then(|style| w_attr(tree, style, "styleId"))
}

impl Story {
    fn is_header(&self) -> bool {
        matches!(self.id, StoryId::Header(_))
    }
}

#[derive(Default)]
struct Hyperlinks {
    targets: HashMap<String, String>,
    made: HashMap<(String, Option<String>), Option<u32>>,
}

fn hyperlinks(txn: &Txn<'_>, part: &str) -> Result<Hyperlinks> {
    let targets = readable(txn.relationships(part))?
        .unwrap_or_default()
        .into_iter()
        .filter(|rel| rel.rel_type == rt::HYPERLINK)
        .map(|rel| (rel.id, rel.target))
        .collect();
    Ok(Hyperlinks {
        targets,
        made: HashMap::new(),
    })
}

fn section_start(tree: &XmlTree, sect: NodeId) -> SectionStart {
    let token = w_child(tree, sect, "type").and_then(|t| w_attr(tree, t, "val"));
    match token.and_then(|t| SectionStart::parse(t).ok()) {
        Some(SectionStart::NewColumn) | None => SectionStart::NewPage,
        Some(start) => start,
    }
}

fn related_parts(txn: &Txn<'_>, part: &str) -> Result<HashMap<String, Arc<str>>> {
    Ok(readable(txn.resolved_relationships(part))?
        .unwrap_or_default()
        .into_iter()
        .map(|(rel, member)| (rel.id, member.into()))
        .collect())
}

pub(crate) fn section_properties(tree: &XmlTree, body: NodeId) -> Vec<NodeId> {
    tree.descendants(body)
        .filter(|&node| {
            tree.is(node, W, "sectPr")
                && tree
                    .parent(node)
                    .is_some_and(|p| p == body || tree.is(p, W, "pPr"))
        })
        .collect()
}

pub(crate) struct StoryRef<'r> {
    pub kind: StoryKind,
    pub which: String,
    pub part: &'r str,
}

pub(crate) fn story_references<'r>(
    tree: &XmlTree,
    sect: NodeId,
    rels: &'r [(Relationship, String)],
) -> Vec<StoryRef<'r>> {
    tree.child_elements(sect)
        .filter_map(|reference| {
            let kind = match tree.local_name(reference) {
                Some("headerReference") => StoryKind::Header,
                Some("footerReference") => StoryKind::Footer,
                _ => return None,
            };
            let id = tree.attr(reference, Some(R), "id")?;
            let (_, part) = rels.iter().find(|(rel, _)| rel.id == id)?;
            Some(StoryRef {
                kind,
                which: w_attr(tree, reference, "type")
                    .unwrap_or("default")
                    .to_string(),
                part,
            })
        })
        .collect()
}

fn page_of(tree: &XmlTree, sect: Option<NodeId>, binding: Binding) -> Page {
    let size = sect.and_then(|s| w_child(tree, s, "pgSz"));
    let mar = sect.and_then(|s| w_child(tree, s, "pgMar"));
    let get = |node: Option<NodeId>, name: &str, default: f64| {
        node.and_then(|n| twips(tree, n, name)).unwrap_or(default)
    };
    let width = get(size, "w", 612.0);
    let height = get(size, "h", 792.0);
    let top = get(mar, "top", 72.0);
    let bottom = get(mar, "bottom", 72.0);
    let (left, right) = (get(mar, "left", 72.0), get(mar, "right", 72.0));
    let gutter = get(mar, "gutter", 0.0);
    let rtl = sect
        .and_then(|s| w_child(tree, s, "rtlGutter"))
        .is_some_and(|r| on_off(tree, r));
    let beside = |rtl: bool| {
        if rtl {
            (left, right + gutter)
        } else {
            (left + gutter, right)
        }
    };
    let (exact_top, exact_bottom) = (top < 0.0, bottom < 0.0);
    let top = top.abs();
    let (top, odd, even) = if binding.gutter_at_top {
        (top + gutter, (left, right), (left, right))
    } else if binding.mirror {
        let odd = beside(rtl);
        (top, odd, (odd.1, odd.0))
    } else {
        (top, beside(rtl), beside(rtl != binding.even_and_odd))
    };
    let text_width = (width - odd.0 - odd.1).max(36.0);
    Page {
        width,
        height,
        top,
        bottom: bottom.abs(),
        exact_top,
        exact_bottom,
        header: get(mar, "header", 36.0),
        footer: get(mar, "footer", 36.0),
        left: odd.0,
        right: odd.1,
        even,
        text_width,
        column: sect
            .and_then(|s| unequal_column(tree, s))
            .unwrap_or(text_width),
    }
}

fn unequal_column(tree: &XmlTree, sect: NodeId) -> Option<f64> {
    let cols = w_child(tree, sect, "cols")?;
    if !w_attr(tree, cols, "equalWidth").is_some_and(|v| matches!(v, "0" | "false" | "off")) {
        return None;
    }
    let mut listed = tree.child_elements(cols).filter(|&c| tree.is(c, W, "col"));
    let first = listed.next()?;
    let one = match w_attr(tree, cols, "num") {
        Some(num) => num.trim() == "1",
        None => listed.next().is_none(),
    };
    twips(tree, first, "w")
        .filter(|w| one && *w > 0.0)
        .map(|w| w.max(36.0))
}

#[cfg(test)]
mod tests;
