//! The document as layout sees it: paragraphs with resolved formatting and
//! measured text, tables with their grids, and the page geometry.
//!
//! Formatting is resolved as Word does: document defaults, then the table
//! style (in tables), the paragraph style chain, the numbering level's
//! paragraph properties and direct formatting; run properties likewise
//! through the character style. Within one style chain the nearest value
//! wins; the toggle properties (bold, italic, caps, small caps, strike,
//! hidden) XOR across the document defaults and the table, paragraph and
//! character styles, and direct formatting is absolute.

mod build;
mod cascade;
mod colour;
mod edges;
mod equation;
mod formatting;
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
use std::sync::Arc;

use super::fields::{
    Context, FieldSpan, LayoutWarning, NumberFormat, Properties, Unmeasured, Values,
};
use super::fonts::{Face, FaceSource, FontBook, FontKind};
use super::variation::Style;
use crate::authoring::SectionStart;
use crate::package::rels::{Relationship, rt};
use crate::txn::Txn;
use crate::wml::{R, W, w_attr, w_child};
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
pub use object::{Anchor, Object, ObjectKind, Wrap};
#[cfg(feature = "pdf")]
pub(crate) use object::{Picture, is_watermark};
pub(crate) use object::{Place, Position, Relative};
pub(crate) use props::on_off;
use props::twips;
#[cfg(feature = "pdf")]
pub(crate) use props::{Frame, RPr, horizontal};
#[cfg(feature = "pdf")]
pub(crate) use table::{TableCtx, cell_deleted, header_rows, row_deleted, unmeasured_join};
pub use text_box::{BoxAlign, BoxFrame, TextBox};
pub use theme::FontTable;

/// Page geometry in points, the gutter in its margins: the left and right
/// as on a page showing an odd number.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code, reason = "the PDF painter reads them")]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    /// `w:top` (`w:bottom`) is negative: the margin is its absolute value
    /// and the header (footer) never moves the body.
    pub exact_top: bool,
    pub exact_bottom: bool,
    pub header: f64,
    pub footer: f64,
    pub left: f64,
    pub right: f64,
    /// The left and right margins of a page showing an even number.
    pub even: (f64, f64),
    /// Text width between the margins.
    pub text_width: f64,
    /// The body's column width: `text_width`, or the one column's own
    /// width when the section lists it with `w:equalWidth` off.
    pub column: f64,
}

impl Page {
    /// The geometry of a page showing an odd, else an even, number.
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

    /// Where the body starts below a header whose lines take `height` from
    /// the header distance, or with no header.
    pub(crate) fn body_top(&self, header: Option<f64>) -> f64 {
        match header {
            Some(height) if !self.exact_top => self.top.max(self.header + height),
            _ => self.top,
        }
    }

    /// How far above the paper's bottom edge the body ends above a footer
    /// whose lines take `height` from the footer distance, or with no
    /// footer.
    pub(crate) fn body_bottom(&self, footer: Option<f64>) -> f64 {
        match footer {
            Some(height) if !self.exact_bottom => self.bottom.max(self.footer + height),
            _ => self.bottom,
        }
    }
}

/// The document's settings that place the margins and the gutter.
#[derive(Debug, Clone, Copy)]
struct Binding {
    mirror: bool,
    gutter_at_top: bool,
    even_and_odd: bool,
}

impl Binding {
    fn read(settings: Option<&XmlTree>) -> Binding {
        let set = |name: &str| {
            settings.is_some_and(|s| w_child(s, s.root(), name).is_some_and(|n| on_off(s, n)))
        };
        Binding {
            mirror: set("mirrorMargins"),
            gutter_at_top: set("gutterAtTop"),
            even_and_odd: set("evenAndOddHeaders"),
        }
    }
}

/// Node ids are local to a part's tree. Headers and footers count from 1.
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
    /// `body`, `header`, `footer`, `footnotes` or `endnotes`.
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

/// Paragraph alignment (`w:jc`). Right-to-left paragraphs are not read.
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

    /// Word lets the spaces of a justified line shrink to fit it.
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
    /// `line` is 240ths of the single line height.
    #[default]
    Auto,
    /// Exactly `line` twips.
    Exact,
    /// At least `line` twips.
    AtLeast,
}

/// A paragraph's line spacing, resolved to points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSpacing {
    /// A multiple of the single line height.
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
    /// Not a stop: a vertical rule on every line.
    Bar,
    Clear,
}

/// What fills the space a tab moves over (`w:leader`).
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

    /// The character repeated: a heavy leader is the plain underscore, as in
    /// Word for Mac.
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

/// A positional tab's stop (`w:ptab`): its alignment's place between the
/// margins, or between the indents.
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

    /// The stop in `para`'s column `width` points wide. Word centres one
    /// relative to the indents between the left indent and the right
    /// margin (`probe1-ptab` P3).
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

/// A tab stop (`w:tab`), points from the text area's left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabStop {
    pub pos: f64,
    pub kind: TabKind,
    pub leader: Leader,
}

/// Positions are finite.
impl Eq for TabStop {}

impl Hash for TabStop {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Adding zero makes -0.0, equal to 0.0, hash alike.
        (self.pos + 0.0).to_bits().hash(state);
        (self.kind, self.leader).hash(state);
    }
}

/// Font metrics of a text piece, shared by index.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metric {
    /// Single line height in points.
    pub height: f64,
    /// Ascent plus line gap in points.
    pub ascent: f64,
}

/// `metric` indexes `Model.metrics`, `look` `Model.looks`.
#[derive(Debug, Clone)]
pub enum Piece {
    Char {
        ch: char,
        width: f64,
        metric: u32,
        look: u32,
    },
    Tab {
        metric: u32,
        look: u32,
        positional: Option<Positional>,
    },
    LineBreak {
        metric: u32,
        #[allow(dead_code, reason = "the PDF painter reads it")]
        look: u32,
    },
    PageBreak,
    /// A soft hyphen: `width` is its hyphen's, taken only where a line
    /// breaks at it.
    SoftHyphen {
        width: f64,
        metric: u32,
        look: u32,
    },
    /// A note's reference, or its mark in its own text.
    NoteRef {
        note: NoteId,
        width: f64,
        metric: u32,
        look: u32,
    },
    /// The rule above the notes (`w:separator`), or above a note continued
    /// from the page before (`w:continuationSeparator`).
    Separator {
        /// The continuation separator below compatibility mode 15, which
        /// spans the column wherever it stands.
        full: bool,
        metric: u32,
        #[cfg_attr(
            not(feature = "pdf"),
            allow(dead_code, reason = "the PDF painter reads it")
        )]
        look: u32,
    },
    /// An inline drawing's box: its extent and effect extent.
    Object {
        width: f64,
        height: f64,
        /// Into `Model.objects`.
        #[cfg_attr(
            not(feature = "pdf"),
            allow(dead_code, reason = "the PDF painter reads it")
        )]
        object: u32,
    },
}

pub(crate) const SOFT_HYPHEN: char = '\u{AD}';

/// What the text of a PDF or of `layout --lines` reads for a drawn `ch`: a
/// literal U+00AD is a hyphen-minus, as in Word for Mac's PDFs.
pub(crate) fn read_as(ch: char) -> char {
    if ch == SOFT_HYPHEN { '-' } else { ch }
}

impl Piece {
    /// The soft hyphen of a hyphen's character piece.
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
    /// The label's characters (`Piece::Char`), as the paragraph's are.
    pub pieces: Vec<Piece>,
    pub width: f64,
    /// `None`: hidden (`w:vanish`), so it takes no height either.
    pub metric: Option<u32>,
    /// What follows the label: a tab (true) or a space/nothing.
    pub tab: bool,
    pub space: f64,
    /// `w:lvlJc`: the label and its suffix space start at, are centred on,
    /// or end at the first-line indent.
    pub align: Align,
}

impl Label {
    /// How far the label starts before the first-line indent. Word for Mac
    /// centres the label with its suffix space, measured at the label's size.
    pub(crate) fn lead(&self) -> f64 {
        let extent = self.width + self.space;
        match self.align {
            Align::Center => extent / 2.0,
            Align::Right => extent,
            _ => 0.0,
        }
    }
}

/// An equation's pieces and its linear text, which a PDF gives them as
/// `ActualText` so that the equation copies as `a^2+b^2=c^2`.
#[derive(Debug, Clone)]
#[allow(dead_code, reason = "the PDF painter reads them")]
pub struct Equation {
    pub pieces: std::ops::Range<usize>,
    pub text: String,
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
    /// First-line indent (negative: hanging).
    pub first: f64,
    /// `w:framePr`'s placement, but for a drop cap.
    pub frame: Option<FramePlace>,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub contextual: bool,
    pub align: Align,
    /// A justified line ending in a line break is spread too, unless the
    /// document sets `w:doNotExpandShiftReturn`.
    pub spread_breaks: bool,
    /// The space after above it and its space before add up, under
    /// `w:doNotUseHTMLParagraphAutoSpacing` (Word for Mac, `an19`, `an23`).
    pub adds_spacing: bool,
    /// Compatibility mode 15 or later: a justified line may shrink its
    /// spaces to fit a word, and a space hangs beside a picture wider than
    /// its line.
    pub mode_15: bool,
    pub style: Arc<str>,
    pub tabs: Arc<[TabStop]>,
    pub label: Option<Label>,
    /// The paragraph mark's metric (empty paragraphs, the last line).
    pub mark: u32,
    /// Its face, into `Model.faces`.
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub mark_face: u32,
    pub bookmarks: Vec<Bookmark>,
    /// `w:outlineLvl` through the style chain, 0 the top; body text is
    /// `None`.
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF painter reads it")
    )]
    pub outline: Option<u8>,
    /// Fields layout computes, in order, none inside another.
    pub fields: Vec<FieldSpan>,
    pub equations: Vec<Equation>,
    /// Ends a section (`w:sectPr` in its properties): the next section's
    /// index.
    pub section_break: Option<usize>,
    pub shade: Option<Rgb>,
    /// `None` when it has none.
    pub borders: Option<Box<ParaBorders>>,
    pub anchors: Vec<Anchor>,
}

/// A `w:bookmarkStart` in a paragraph, before its piece `piece`.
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
    /// 0: none, 1: restart, 2: continue.
    pub vmerge: u8,
    /// The first grid column it covers.
    pub column: usize,
    /// A merge's continuation takes the fill and alignment of its first cell.
    pub fill: Option<Rgb>,
    pub valign: VAlign,
    /// How far down a merge's content is drawn, where a page break falls
    /// inside it; else its whole box says.
    pub merge_shift: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub height: Option<(f64, bool)>,
    /// Width of the border above the row (the table's top border, else
    /// the inside one), and below it for the last row: Word adds both to
    /// the row's height.
    pub border_top: f64,
    pub border_bottom: f64,
    /// The border above the row's part on a page it continues on, and
    /// below its part where a page break ends the table's share of a page.
    pub border_cut: f64,
    pub border_close: f64,
    pub cant_split: bool,
    pub header: bool,
    pub node: Option<NodeId>,
}

/// Where a frame (`w:framePr`) or a floating table (`w:tblpPr`) is placed,
/// as written; docrs lays both out in the text's flow, but for a footer's
/// frame [`Beside`] its lines.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FramePlace {
    /// `text`, `margin` or `page`.
    pub from_y: Option<&'static str>,
    /// Points.
    pub y: Option<f64>,
    /// `inline`, `top`, `center`, `bottom`, `inside` or `outside`.
    pub y_align: Option<&'static str>,
    pub from_x: Option<&'static str>,
    pub x: Option<f64>,
    /// `left`, `center`, `right`, `inside` or `outside`.
    pub x_align: Option<&'static str>,
    /// A frame's `w:wrap`: `auto`, `notBeside`, `around`, `tight`,
    /// `through` or `none`.
    pub wrap: Option<&'static str>,
    /// A frame's `w:w` or `w:h` is written.
    pub sized: bool,
}

const ANCHORS: &[&str] = &["text", "margin", "page"];
const Y_ALIGNS: &[&str] = &["inline", "top", "center", "bottom", "inside", "outside"];
const X_ALIGNS: &[&str] = &["left", "center", "right", "inside", "outside"];
const FRAME_WRAPS: &[&str] = &["auto", "notBeside", "around", "tight", "through", "none"];

impl FramePlace {
    /// A frame from the text with no wrap, which a footer places beside
    /// its lines ([`Beside`]).
    /// One with a written size or a vertical alignment is not: unmeasured
    /// (`fr08`).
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

/// `node`'s `name` when one of `known`, `other` when another value.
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

/// A table's horizontal alignment (`w:jc` in `w:tblPr`).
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
    /// Grid line x positions from the table's left edge: one more than
    /// its columns.
    pub grid: Vec<f64>,
    /// `w:tblInd`; before Word 2013 less the first cell's left margin and
    /// `shift`, so that its text lines up with the body's.
    pub indent: f64,
    /// Half the left border. Word centres a vertical border on its grid
    /// line, drawn here to the right of ours, so cell text sits this far in.
    pub shift: f64,
    pub align: TableAlign,
    /// Neither a fixed layout nor a preferred width.
    pub auto_width: bool,
    pub edges: Edges,
    /// `w:tblpPr`'s placement down the page.
    pub floating: Option<FramePlace>,
}

impl Table {
    pub fn width(&self) -> f64 {
        self.grid.last().copied().unwrap_or(0.0)
    }

    /// Its left edge from the left of a column `room` wide.
    pub fn left(&self, room: f64) -> f64 {
        match self.align {
            TableAlign::Left => self.indent,
            TableAlign::Center => (room - self.width()) / 2.0 - self.shift,
            // The right line's outer edge is on the column's.
            TableAlign::Right => room - self.width() - self.shift - self.right_half(),
        }
    }

    fn right_half(&self) -> f64 {
        let right = self.grid.len().saturating_sub(1);
        self.edges
            .vertical(0, right)
            .map_or(0.0, |border| border.thickness() / 2.0)
    }

    /// Each cell's left edge in `row`, from the table's: its grid line, or
    /// the previous cell's right edge past the grid's last column.
    pub fn cell_lefts(&self, row: usize) -> impl Iterator<Item = f64> + '_ {
        self.rows[row].cells.iter().scan(0.0, |x, cell| {
            let left = self.grid.get(cell.column).copied().unwrap_or(*x);
            *x = left + cell.width;
            Some(left)
        })
    }
}

/// What writes a field's value: its result's font and look.
#[derive(Debug, Clone)]
pub struct FieldPen {
    pub measurer: Measurer,
    pub look: u32,
    /// Each character the value can show that the face lacks, with the
    /// measurer and look of the face of the chain that draws it.
    pub glyphs: Vec<(char, Measurer, u32)>,
}

impl FieldPen {
    /// `ch` of the value, in the face of the chain that draws it.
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

/// `w:pgNumType w:start` is kept within 0 and the largest 32-bit integer,
/// so page numbers stay small to write.
const MAX_PAGE_START: i64 = i32::MAX as i64;
/// Word for Mac saves no PDF of a document numbering pages from further on.
const MAX_PAGE_START_WORD_EXPORTS: i64 = 780;

/// A section's headers or footers: indices into `Model.stories`, each
/// inherited from the previous section when the section names none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Slots {
    pub default: Option<usize>,
    pub first: Option<usize>,
    pub even: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Story {
    pub id: StoryId,
    /// Its part (`word/header1.xml`, …).
    pub part: String,
    pub blocks: Vec<Block>,
    /// A footer's frames placed beside its lines, out of `blocks`.
    pub beside: Vec<Beside>,
    /// A footer frame that would be placed beside its lines is laid out in
    /// them, as where Word places it is unmeasured.
    pub frames_flowed: bool,
    /// Holds a field whose value depends on the page, so it is laid out
    /// for each page; its property fields are shown already.
    pub fields: bool,
}

/// A footer's frame (`w:framePr`) from the text with no wrap, of one
/// paragraph or several in a row with the same `w:framePr`: Word for Mac
/// places it `w:y` below where the paragraph before it ends with its space
/// after, or where the block after it starts, and it takes no room (`ff01`
/// to `ff03`, `fp04`, `fr01` to `fr03`, `fr05` to `fr07`, `fr09`).
#[derive(Debug, Clone)]
pub struct Beside {
    /// Its paragraphs.
    pub blocks: Vec<Block>,
    pub place: FramePlace,
    pub from: BesideFrom,
}

/// What a [`Beside`] frame is placed from, into the story's blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BesideFrom {
    /// The end of this paragraph and its space after.
    After(usize),
    /// The top of this block with no space before, or the story's end
    /// when it is the blocks' count.
    Before(usize),
}

impl BesideFrom {
    pub(crate) fn index(self) -> usize {
        match self {
            BesideFrom::After(index) | BesideFrom::Before(index) => index,
        }
    }
}

/// A footer's top-level block, as far as placing its frames goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FooterBlock {
    Para {
        frame: Option<FramePlace>,
        /// It opens with space before.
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

/// Each run of blocks framed alike that a footer places beside its lines,
/// with its place and what it is placed from (into the blocks left in the flow), or
/// `None` where Word's place is unmeasured and it stays in the flow: after
/// a table or a framed paragraph, before a framed paragraph, or first with
/// space before the paragraph after it (`fr04`).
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

/// Takes the frames placed beside a footer's lines out of `blocks`; gives
/// them, and whether one is left in them ([`beside_runs`]).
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
    /// A distinct first page (`w:titlePg`).
    pub title_page: bool,
    /// `w:pgNumType w:start`.
    pub page_start: Option<i64>,
    /// `w:pgNumType w:fmt`.
    pub number_format: NumberFormat,
    pub notes: NoteSettings,
    /// `w:type`; a column break starts a page, as one column is laid out.
    pub start: SectionStart,
    /// `w:vAlign`: where the body sits between the margins; `both` is top.
    pub valign: VAlign,
    /// Page numbers are written otherwise than Word writes them: a
    /// format layout does not write, or chapter numbers (`w:chapStyle`).
    pub number_approximated: bool,
    /// `w:chapStyle`: Word prefixes a chapter number to every page number,
    /// whatever its format.
    pub chapter_numbers: bool,
}

/// A face a run asks for, and the face that measures it.
#[derive(Debug, Clone)]
#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF painter reads it")
)]
pub struct RunFace {
    pub family: String,
    /// The font as the document names it, which [`Self::family`] is read
    /// as.
    pub name: String,
    /// Named by the theme or the default: read as a direct name is, but a
    /// face of its own beside a direct run of the same name.
    pub theme: bool,
    pub bold: bool,
    pub italic: bool,
    pub face: Arc<Face>,
    pub source: FaceSource,
    /// The family has this style in Word's fonts, but `face` is another.
    pub style_missing: bool,
    /// The family's own face was passed over: its licence forbids
    /// embedding it in a PDF.
    pub restricted: bool,
}

pub struct Model {
    pub sections: Vec<Section>,
    pub blocks: Vec<Block>,
    /// Headers and footers, each once however many sections show it.
    pub stories: Vec<Story>,
    /// Even pages show the even headers and footers
    /// (`w:evenAndOddHeaders`).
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
    /// Before Word 2013 (compatibility mode under 15, or none), a paragraph
    /// `pageBreakBefore` moves to a new page keeps some space before.
    pub page_break_keeps_space: bool,
    /// The settings' `w:compatSetting compatibilityMode`.
    pub compatibility_mode: Option<i64>,
    pub notes: Notes,
    pub font_table: FontTable,
    /// With a page background (`w:background`), the header and footer a
    /// page with none of its own shows.
    pub background_header: Option<usize>,
    pub background_footer: Option<usize>,
    /// Lines one pagination may build: the package's `max_xml_units`, as
    /// text broken a character a line makes many lines of few units.
    pub max_lines: u64,
}

/// Bytes of property text one document's fields show.
const MAX_PROPERTY_TEXT: u64 = 1_000_000;

/// Characters of list labels in one document: each is kept as a piece.
const MAX_LABEL_TEXT: u64 = 1_000_000;

/// Bytes of a document's distinct link targets: each is kept, and a
/// bookmark joined to a relationship's target makes a new one.
const MAX_LINK_TEXT: u64 = 4_000_000;

pub(super) struct Builder<'a> {
    fmt: Formatting,
    table: FontTable,
    pub fonts: &'a mut FontBook,
    pub metrics: Vec<Metric>,
    metric_index: HashMap<(u64, u64), u32>,
    /// Each look and its index.
    looks: HashMap<Appearance, u32>,
    faces: Vec<RunFace>,
    /// By the family asked for, the style, and the measuring face.
    face_index: HashMap<(build::FontName, Style, usize), u32>,
    /// A look's measurer and look in a face that draws what its own lacks.
    glyph_pens: HashMap<(u32, usize), (build::Measurer, u32)>,
    /// Each list of tab stops a paragraph has.
    tabs: HashSet<Arc<[TabStop]>>,
    links: Vec<Link>,
    link_index: HashMap<Link, u32>,
    hyperlinks: Hyperlinks,
    /// The story part's internal relationships: id to the part named.
    parts: HashMap<String, Arc<str>>,
    objects: Vec<Object>,
    /// The link of the `w:hyperlink` or `w:fldSimple` being read.
    link: Option<u32>,
    /// Where the result of the `w:fldSimple` being read starts, when layout
    /// computes it.
    simple_field: Option<u32>,
    /// Bookmarks read outside a paragraph, for the next one.
    loose: Vec<String>,
    sections_seen: usize,
    story: StoryId,
    notes: notes::NoteState<'a>,
    depth: usize,
    properties: Properties,
    /// Of the body's fields.
    unmeasured: Unmeasured,
    /// Bytes of property text the fields read so far show.
    property_text: u64,
    label_text: u64,
    link_text: u64,
    /// Rows times grid columns (and one) of the tables built.
    grid_slots: u64,
    max_grid_slots: u64,
    /// `MAX_LABEL_TEXT` and `MAX_LINK_TEXT`, unbounded for trusted input.
    max_label_text: u64,
    max_link_text: u64,
    warnings: Vec<LayoutWarning>,
    /// Compatibility mode under 15, or none: before Word 2013.
    legacy: bool,
    spread_breaks: bool,
    /// Automatic (HTML) paragraph spacing applies: without
    /// `w:doNotUseHTMLParagraphAutoSpacing`, under which Word takes the
    /// written space (`an06`, `an12`).
    html_spacing: bool,
    /// The last display equation of the paragraph being read.
    display: Option<equation::Display>,
}

fn part<'t>(txn: &'t Txn<'_>, main: &str, rel: &str) -> Result<Option<&'t XmlTree>> {
    let Some(name) = readable(txn.part_related_by(main, rel))?.flatten() else {
        return Ok(None);
    };
    readable(txn.tree(&name))
}

/// What a part layout reads gives, `None` when it cannot be read; a budget
/// it passes refuses the layout instead of leaving the part out.
pub(crate) fn readable<T>(read: Result<T>) -> Result<Option<T>> {
    match read {
        Ok(found) => Ok(Some(found)),
        Err(err) if err.kind() == crate::ErrorKind::ResourceLimit => Err(err),
        Err(_) => Ok(None),
    }
}

/// Writes the values a story has before layout: document properties.
fn show_properties(blocks: &mut [Block]) {
    let values = Values::default();
    let context = Context {
        values: &values,
        page: None,
    };
    super::fields::show(blocks, &context);
}

pub(super) fn build(txn: &Txn<'_>, main: &str, fonts: &mut FontBook) -> Result<Model> {
    let tree = txn.tree(main)?;
    let body = w_child(tree, tree.root(), "body");
    let sects = body.map_or_else(Vec::new, |body| section_properties(tree, body));
    let settings = part(txn, main, rt::SETTINGS)?;
    let note_settings = NoteSettings::document(settings);
    let mut section_notes: Vec<NoteSettings> = sects
        .iter()
        .map(|sect| note_settings.section(tree, *sect))
        .collect();
    if section_notes.is_empty() {
        section_notes.push(note_settings);
    }
    let compatibility_mode = settings.and_then(crate::wml::compatibility_mode);
    let compat = |name: &str| {
        settings.is_some_and(|s| {
            w_child(s, s.root(), "compat")
                .and_then(|c| w_child(s, c, name))
                .is_some_and(|n| on_off(s, n))
        })
    };
    let styles = part(txn, main, rt::STYLES)?;
    let mut table = FontTable::read(part(txn, main, rt::FONT_TABLE)?);
    if styles.is_none() {
        // The Aptos such a package gets is a sans face, listed or not.
        table.kind_unless_listed("Aptos", FontKind::Sans);
    }
    let trusted = *txn.document().package().limits() == crate::Limits::trusted();
    let mut builder = Builder {
        fmt: Formatting::read(
            styles,
            part(txn, main, rt::NUMBERING)?,
            part(txn, main, rt::THEME)?,
            settings,
        ),
        table,
        fonts,
        metrics: Vec::new(),
        metric_index: HashMap::new(),
        looks: HashMap::new(),
        faces: Vec::new(),
        face_index: HashMap::new(),
        glyph_pens: HashMap::new(),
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
        notes: notes::NoteState::read(txn, main, settings, section_notes.clone())?,
        loose: Vec::new(),
        depth: 0,
        properties: super::fields::properties(txn)?,
        unmeasured: Unmeasured::read(tree, settings),
        property_text: 0,
        label_text: 0,
        link_text: 0,
        grid_slots: 0,
        max_grid_slots: txn.document().package().limits().max_xml_nodes,
        max_label_text: if trusted { u64::MAX } else { MAX_LABEL_TEXT },
        max_link_text: if trusted { u64::MAX } else { MAX_LINK_TEXT },
        warnings: Vec::new(),
        legacy: compatibility_mode.is_none_or(|mode| mode < 15),
        spread_breaks: !compat("doNotExpandShiftReturn"),
        html_spacing: !compat("doNotUseHTMLParagraphAutoSpacing"),
        display: None,
    };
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
                let count = stories
                    .iter()
                    .filter(|s| s.is_header() == (kind == "header"));
                let n = count.count() as u32 + 1;
                builder.story = if kind == "header" {
                    StoryId::Header(n)
                } else {
                    StoryId::Footer(n)
                };
                builder.loose.clear();
                let mut blocks = Vec::new();
                builder.blocks(story, story.root(), None, &mut blocks);
                if background && kind == "header" && number == 0 {
                    blocks.extend(builder.background_paragraphs(None));
                }
                show_properties(&mut blocks);
                let (beside, frames_flowed) = if kind == "footer" {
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
            let slots = if kind == "header" {
                &mut headers
            } else {
                &mut footers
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
    let mut background_story = |header: bool| {
        let count = stories.iter().filter(|s| s.is_header() == header).count() as u32 + 1;
        builder.story = if header {
            StoryId::Header(count)
        } else {
            StoryId::Footer(count)
        };
        builder.parts = HashMap::new();
        let name = if header { "header" } else { "footer" };
        let style = styles.and_then(|tree| paragraph_style_named(tree, name));
        let mut blocks = builder.background_paragraphs(style);
        if header {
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
    let background_header = background.then(|| background_story(true));
    let background_footer = background.then(|| background_story(false));
    builder.story = StoryId::Body;
    builder.hyperlinks = hyperlinks(txn, main)?;
    builder.loose.clear();
    builder.parts = related_parts(txn, main)?;
    let mut blocks = Vec::new();
    if let Some(body) = body {
        builder.blocks(tree, body, None, &mut blocks);
    }
    let notes = builder.note_stories();
    if builder.property_text > MAX_PROPERTY_TEXT {
        return Err(Error::work_bound(
            "max_property_text",
            MAX_PROPERTY_TEXT,
            builder.property_text,
        ));
    }
    if builder.label_text > builder.max_label_text {
        return Err(Error::work_bound(
            "max_label_text",
            builder.max_label_text,
            builder.label_text,
        ));
    }
    if builder.link_text > builder.max_link_text {
        return Err(Error::work_bound(
            "max_link_text",
            builder.max_link_text,
            builder.link_text,
        ));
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
        looks: in_order(builder.looks),
        faces: builder.faces,
        links: builder.links,
        objects: builder.objects,
        default_tab,
        warnings: builder.warnings,
        page_break_keeps_space: builder.legacy,
        compatibility_mode,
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
    /// A page number in a section's format, or with a chapter number,
    /// that layout writes in decimal.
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

    /// The body's blocks, then each header's and footer's, each followed by
    /// the text of the text boxes anchored in it.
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

    /// Whether some page shows `story`: the body, and each section's
    /// default header and footer, its first-page ones with `w:titlePg` and
    /// its even-page ones with `w:evenAndOddHeaders`.
    pub(crate) fn shows(&self, story: StoryId) -> bool {
        let Some(index) = self.stories.iter().position(|s| s.id == story) else {
            // The body and the notes it references are not section stories.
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

    /// Whether the first page shows `story`, as pagination picks its
    /// header and footer; the body and notes count as shown.
    #[cfg(feature = "pdf")]
    pub(crate) fn shows_first(&self, story: StoryId) -> bool {
        let Some(index) = self.stories.iter().position(|s| s.id == story) else {
            return self.shows(story);
        };
        let Some(section) = self.sections.first() else {
            return false;
        };
        let even = self.even_and_odd && section.page_start.unwrap_or(1) % 2 == 0;
        [section.headers, section.footers].iter().any(|slots| {
            let slot = if section.title_page {
                slots.first
            } else if even {
                slots.even
            } else {
                slots.default
            };
            slot == Some(index)
        })
    }
}

/// With a page background, Word for Mac 16.115 lays out each header the
/// first section names with an empty paragraph after its own, but not a
/// later section's (`bq02`); a page with no header shows an empty paragraph
/// in the style named `header` and that one, and a page with no footer one
/// in the style named `footer` (`hm45` to `hm57`, `bq01` to `bq09`, modes
/// 12 to 15).
impl Builder<'_> {
    /// One empty paragraph, in the style `style` (its id) when given.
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

/// The id of the paragraph style Word names `name` (any case), which Word
/// takes for its header and footer whatever the id (`bq07`, `bq08`).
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

fn in_order<T>(indexed: HashMap<T, u32>) -> Vec<T> {
    let mut items: Vec<(T, u32)> = indexed.into_iter().collect();
    items.sort_by_key(|(_, index)| *index);
    items.into_iter().map(|(item, _)| item).collect()
}

/// A story part's hyperlink relationships, and the links made from them.
#[derive(Default)]
struct Hyperlinks {
    /// Id to target.
    targets: HashMap<String, String>,
    /// By relationship id and bookmark.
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

/// A story part's relationships: id to the part named, which every picture
/// of it shares.
fn related_parts(txn: &Txn<'_>, part: &str) -> Result<HashMap<String, Arc<str>>> {
    Ok(readable(txn.resolved_relationships(part))?
        .unwrap_or_default()
        .into_iter()
        .map(|(rel, member)| (rel.id, member.into()))
        .collect())
}

/// Section properties in body order: those ending a section inside a
/// paragraph, then the body's own (the last section).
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

/// A section's header or footer reference that resolves to a part.
pub(crate) struct StoryRef<'r> {
    /// `header` or `footer`.
    pub kind: &'static str,
    /// `default`, `first` or `even`.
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
                Some("headerReference") => "header",
                Some("footerReference") => "footer",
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
    // Word for Mac 16.115 (`mm01` to `mm13`): a gutter at the top stops the
    // margins mirroring; with distinct even headers alone the gutter goes
    // to the other side on even pages.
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

/// The width of a section's one column when its `w:cols` turns
/// `w:equalWidth` off: the first `w:col` when `w:num` is 1, else the only one
/// listed. Word ignores `w:col` otherwise (Word for Mac 16.115, `cw01` to
/// `cw05`, `rv178-col-two-listed`).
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
