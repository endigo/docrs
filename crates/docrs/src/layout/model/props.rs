use std::rc::Rc;

use super::colour::{Colour, Palette, Rgb, highlight};
use super::look::{Border, ParaBorders, Underline, VertAlign, read_border, read_underline};
use super::numbering::list_id;
use super::{Align, FramePlace, Leader, LineRule, TabKind, TabStop};
use crate::units::TWIPS_PER_PT;
use crate::wml::{W, w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

const TWIP: f64 = 1.0 / TWIPS_PER_PT as f64;

/// Word clamps lengths to ±22 inches.
const MAX_LENGTH: f64 = 22.0 * 72.0;
/// Word clamps font sizes to 1–1,638 points.
const FONT_SIZES: (f64, f64) = (1.0, 1638.0);
/// Line spacing in 240ths of a line or twips: 132 lines, or 22 inches.
const MAX_LINE: f64 = 31680.0;
/// Tab stops one paragraph sets, and clears: `cTabs` in [MS-DOC] 2.9.179.
const MAX_TABS: usize = 64;
/// Bytes of a font name read: Word's own are at most 31 characters, and
/// every style based on one shares it.
pub(super) const MAX_FONT_NAME: usize = 255;

/// A paragraph frame (`w:framePr`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Frame {
    Frame(FramePlace),
    DropCap,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PPr {
    pub(super) before: Option<f64>,
    pub(super) after: Option<f64>,
    /// `w:beforeLines` and `w:afterLines` in points, cascaded apart from
    /// the points.
    pub(super) before_lines: Option<f64>,
    pub(super) after_lines: Option<f64>,
    pub(super) before_auto: Option<bool>,
    pub(super) after_auto: Option<bool>,
    pub(super) line: Option<(f64, LineRule)>,
    pub(super) left: Option<f64>,
    pub(super) right: Option<f64>,
    /// `w:startChars` and `w:endChars` (or `w:leftChars`, `w:rightChars`):
    /// hundredths of a character unit.
    pub(super) left_chars: Option<f64>,
    pub(super) right_chars: Option<f64>,
    pub(super) first: Option<f64>,
    pub(super) keep_next: Option<bool>,
    pub(super) keep_lines: Option<bool>,
    pub(crate) page_break_before: Option<bool>,
    pub(super) widow_control: Option<bool>,
    pub(super) contextual: Option<bool>,
    pub(super) align: Option<Align>,
    /// Shared with the styles that inherit them.
    pub(super) tabs: Rc<[TabStop]>,
    pub(crate) num: Option<(Rc<str>, Option<u8>)>,
    pub(super) ilvl: Option<u8>,
    /// `Some(None)`: no fill.
    pub(super) shd: Option<Option<Rgb>>,
    /// `ParaBorders::SIDES`; `Some(None)`: `none` or `nil`.
    pub(super) borders: [Option<Option<Border>>; 5],
    /// The bar beside facing pages (`w:bar`), read for the PDF preflight
    /// only.
    pub(super) bar: Option<Option<Border>>,
    pub(crate) frame: Option<Frame>,
    pub(crate) bidi: Option<bool>,
    /// Text not laid out left to right, top to bottom (`w:textDirection`).
    pub(crate) rotated: Option<bool>,
    /// `w:mirrorIndents`, read for the PDF preflight only.
    pub(crate) mirror: Option<bool>,
    /// `w:outlineLvl`: 0 to 8, or [`BODY_TEXT`].
    pub(super) outline: Option<u8>,
}

/// The outline level of body text.
pub(super) const BODY_TEXT: u8 = 9;

impl PPr {
    /// It opens a story with space before: written, or automatic only
    /// when `html_spacing` is off (`w:doNotUseHTMLParagraphAutoSpacing`),
    /// as [`Para::opening_spacing`](super::Para::opening_spacing) gives it.
    #[cfg_attr(
        not(feature = "pdf"),
        expect(dead_code, reason = "only PDF preflight reads it")
    )]
    pub(crate) fn opens_with_space(&self, html_spacing: bool) -> bool {
        !(html_spacing && self.before_auto.unwrap_or(false)) && self.space_before() > 0.0
    }

    /// The space before: the resolved lines unless zero, else the resolved
    /// points, whichever level set each (Word for Mac 16.115, `rv178-lines`).
    pub(super) fn space_before(&self) -> f64 {
        in_lines_or(self.before_lines, self.before)
    }

    pub(super) fn space_after(&self) -> f64 {
        in_lines_or(self.after_lines, self.after)
    }

    pub(super) fn merge(&mut self, other: &PPr) {
        macro_rules! take {
            ($($f:ident),*) => { $( if other.$f.is_some() { self.$f = other.$f.clone(); } )* };
        }
        take!(
            before,
            after,
            before_lines,
            after_lines,
            before_auto,
            after_auto,
            line,
            left,
            right,
            left_chars,
            right_chars,
            first,
            keep_next,
            keep_lines,
            page_break_before,
            widow_control,
            contextual,
            align,
            num,
            ilvl,
            shd,
            bar,
            frame,
            bidi,
            rotated,
            mirror,
            outline
        );
        merge_sides(&mut self.borders, &other.borders);
        if self.tabs.is_empty() && settled(&other.tabs) {
            self.tabs = other.tabs.clone();
        } else if !other.tabs.is_empty() {
            let mut tabs = self.tabs.to_vec();
            for tab in other.tabs.iter() {
                tabs.retain(|t| !t.at(tab));
                if tab.kind != TabKind::Clear && tabs.len() < MAX_TABS {
                    tabs.push(*tab);
                }
            }
            self.tabs = tabs.into();
        }
    }
}

/// Whether merging `tabs` over none keeps them as they are: no clear, and
/// no two at one place.
pub(super) fn settled(tabs: &[TabStop]) -> bool {
    tabs.iter()
        .enumerate()
        .all(|(i, tab)| tab.kind != TabKind::Clear && !tabs[..i].iter().any(|t| t.at(tab)))
}

impl TabStop {
    fn at(&self, other: &TabStop) -> bool {
        (self.pos - other.pos).abs().partial_cmp(&0.01) != Some(std::cmp::Ordering::Greater)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum FontRef {
    /// Shared with the styles and runs that inherit it.
    Name(Rc<str>),
    Theme(bool),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RPr {
    pub(super) ascii: Option<FontRef>,
    pub(super) hansi: Option<FontRef>,
    pub(super) size: Option<f64>,
    pub(super) bold: Option<bool>,
    pub(super) italic: Option<bool>,
    pub(super) caps: Option<bool>,
    pub(super) small_caps: Option<bool>,
    pub(super) vanish: Option<bool>,
    pub(super) spacing: Option<f64>,
    pub(super) scale: Option<f64>,
    pub(super) vert: Option<VertAlign>,
    /// Kerning from this size (points) up; 0 is off.
    pub(super) kern: Option<f64>,
    pub(super) colour: Option<Colour>,
    /// `Some(None)`: `none`.
    pub(super) underline: Option<Option<Underline>>,
    pub(super) strike: Option<bool>,
    pub(super) dstrike: Option<bool>,
    /// `Some(None)`: `none`.
    pub(super) highlight: Option<Option<Rgb>>,
    /// `Some(None)`: no fill.
    pub(super) shd: Option<Option<Rgb>>,
    /// Points raised (`w:position`).
    pub(super) position: Option<f64>,
    /// `w:bdr`; `Some(None)`: `none` or `nil`.
    pub(super) bdr: Option<Option<Border>>,
    pub(crate) rtl: Option<bool>,
}

impl RPr {
    pub(super) fn merge(&mut self, other: &RPr) {
        macro_rules! take {
            ($($f:ident),*) => { $( if other.$f.is_some() { self.$f = other.$f.clone(); } )* };
        }
        take!(
            ascii, hansi, size, bold, italic, caps, small_caps, vanish, spacing, scale, vert, kern,
            colour, underline, strike, dstrike, highlight, shd, position, bdr, rtl
        );
    }

    /// Style layering: toggles XOR with `other`'s (a `false` changes
    /// nothing), the rest is replaced.
    pub(super) fn layer(&mut self, other: &RPr) {
        let xor = |mine: Option<bool>, theirs: Option<bool>| match (mine, theirs) {
            (Some(a), Some(b)) => Some(a ^ b),
            (a, b) => b.or(a),
        };
        let toggles = [
            xor(self.bold, other.bold),
            xor(self.italic, other.italic),
            xor(self.caps, other.caps),
            xor(self.small_caps, other.small_caps),
            xor(self.vanish, other.vanish),
            xor(self.strike, other.strike),
        ];
        self.merge(other);
        [
            self.bold,
            self.italic,
            self.caps,
            self.small_caps,
            self.vanish,
            self.strike,
        ] = toggles;
    }
}

/// Each side `other` sets replaces `mine`'s.
pub(super) fn merge_sides<const N: usize>(
    mine: &mut [Option<Option<Border>>; N],
    other: &[Option<Option<Border>>; N],
) {
    for (slot, side) in mine.iter_mut().zip(other) {
        if side.is_some() {
            *slot = *side;
        }
    }
}

/// A border element's side by its name, or its logical name.
pub(super) fn side(tree: &XmlTree, borders: NodeId, [name, logical]: [&str; 2]) -> Option<NodeId> {
    w_child(tree, borders, name).or_else(|| w_child(tree, borders, logical))
}

#[cfg(feature = "pdf")]
impl PPr {
    /// Justified other than `both`: distributed, kashida or Thai.
    pub(crate) fn justified_otherwise(&self) -> bool {
        self.align
            .is_some_and(|align| align.justified() && align != Align::Both)
    }

    /// The bar beside facing pages draws a line.
    pub(crate) fn barred(&self) -> bool {
        matches!(self.bar, Some(Some(_)))
    }

    /// Has a border or shading.
    pub(crate) fn boxed(&self) -> bool {
        self.shd.flatten().is_some() || self.borders.iter().flatten().flatten().next().is_some()
    }

    /// Some edge, each inherited on its own, has a style the PDF draws as
    /// a single line.
    pub(crate) fn border_approximated(&self) -> bool {
        self.borders
            .iter()
            .flatten()
            .flatten()
            .any(|border| !border.style.drawn())
    }
}

#[cfg(feature = "pdf")]
impl RPr {
    pub(crate) fn bordered(&self) -> bool {
        matches!(self.bdr, Some(Some(_)))
    }
}

/// `w:textDirection` values that keep text horizontal.
pub(crate) fn horizontal(value: Option<&str>) -> bool {
    matches!(value, None | Some("lrTb" | "tb" | "lrTbV" | "tbV"))
}

pub(crate) fn on_off(tree: &XmlTree, node: NodeId) -> bool {
    !matches!(
        w_attr(tree, node, "val"),
        Some("0" | "false" | "off" | "none")
    )
}

pub(super) fn number(value: &str) -> Option<f64> {
    value.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub(super) fn length(points: f64) -> f64 {
    points.clamp(-MAX_LENGTH, MAX_LENGTH)
}

pub(super) fn twips(tree: &XmlTree, node: NodeId, name: &str) -> Option<f64> {
    w_attr(tree, node, name)
        .and_then(number)
        .map(|v| length(v * TWIP))
}

/// `w:beforeLines` or `w:afterLines` in points: hundredths of a 12 pt line
/// whatever the font and line spacing (Word for Mac 16.115, `bl01`-`bl14`).
fn lines(tree: &XmlTree, node: NodeId, name: &str) -> Option<f64> {
    w_attr(tree, node, name)
        .and_then(number)
        .map(|hundredths| length(hundredths * 0.12))
}

fn in_lines_or(lines: Option<f64>, points: Option<f64>) -> f64 {
    lines
        .filter(|&lines| lines != 0.0)
        .or(points)
        .unwrap_or(0.0)
}

fn half_points(tree: &XmlTree, node: NodeId, min: f64) -> Option<f64> {
    w_attr(tree, node, "val")
        .and_then(number)
        .map(|half| (half / 2.0).clamp(min, FONT_SIZES.1))
}

/// An indent in points: its characters of `unit` points when set and not
/// zero, over its twips at any level (`g3a-i03`, `g3a-i04` G).
pub(super) fn indent(twips: Option<f64>, chars: Option<f64>, unit: f64) -> f64 {
    match chars {
        Some(chars) if chars != 0.0 => length(chars / 100.0 * unit),
        _ => twips.unwrap_or(0.0),
    }
}

pub(super) fn read_ppr(tree: &XmlTree, ppr: Option<NodeId>, palette: &Palette) -> PPr {
    let mut out = PPr::default();
    let Some(ppr) = ppr else {
        return out;
    };
    let (mut sets, mut clears) = (0, 0);
    for child in tree.child_elements(ppr) {
        let Some(local) = tree.local_name(child) else {
            continue;
        };
        if tree.ns_uri(child) != Some(W) {
            continue;
        }
        match local {
            "spacing" => {
                out.before = twips(tree, child, "before");
                out.after = twips(tree, child, "after");
                out.before_lines = lines(tree, child, "beforeLines");
                out.after_lines = lines(tree, child, "afterLines");
                out.before_auto = w_attr(tree, child, "beforeAutospacing")
                    .map(|v| !matches!(v, "0" | "false" | "off"));
                out.after_auto = w_attr(tree, child, "afterAutospacing")
                    .map(|v| !matches!(v, "0" | "false" | "off"));
                if let Some(line) = w_attr(tree, child, "line")
                    .and_then(number)
                    .map(|line| line.clamp(-MAX_LINE, MAX_LINE))
                {
                    let rule = match w_attr(tree, child, "lineRule") {
                        Some("exact") => LineRule::Exact,
                        Some("atLeast") => LineRule::AtLeast,
                        _ => LineRule::Auto,
                    };
                    out.line = Some((line, rule));
                }
            }
            "ind" => {
                // Word for Mac 16.115 takes `w:start` and `w:end` over `w:left`
                // and `w:right` (`g3a-i01`, `g3a-i02`).
                let value = |name| w_attr(tree, child, name).and_then(number);
                let side = |logical, physical| value(logical).or_else(|| value(physical));
                out.left = side("start", "left").map(|v| length(v * TWIP));
                out.right = side("end", "right").map(|v| length(v * TWIP));
                out.left_chars = side("startChars", "leftChars");
                out.right_chars = side("endChars", "rightChars");
                if let Some(hanging) = twips(tree, child, "hanging") {
                    out.first = Some(-hanging);
                } else if let Some(first) = twips(tree, child, "firstLine") {
                    out.first = Some(first);
                }
            }
            "keepNext" => out.keep_next = Some(on_off(tree, child)),
            "outlineLvl" => {
                out.outline = w_attr(tree, child, "val")
                    .and_then(|v| v.parse::<u8>().ok())
                    .map(|level| level.min(BODY_TEXT));
            }
            "keepLines" => out.keep_lines = Some(on_off(tree, child)),
            "pageBreakBefore" => out.page_break_before = Some(on_off(tree, child)),
            "widowControl" => out.widow_control = Some(on_off(tree, child)),
            "contextualSpacing" => out.contextual = Some(on_off(tree, child)),
            "jc" => out.align = Some(Align::read(w_attr(tree, child, "val"))),
            "tabs" => {
                let mut tabs = out.tabs.to_vec();
                for tab in w_children(tree, child, "tab") {
                    let Some(pos) = twips(tree, tab, "pos") else {
                        continue;
                    };
                    let kind = match w_attr(tree, tab, "val") {
                        Some("right" | "end") => TabKind::Right,
                        Some("center") => TabKind::Center,
                        Some("decimal") => TabKind::Decimal,
                        Some("bar") => TabKind::Bar,
                        Some("clear") => TabKind::Clear,
                        _ => TabKind::Left,
                    };
                    let count = if kind == TabKind::Clear {
                        &mut clears
                    } else {
                        &mut sets
                    };
                    if *count == MAX_TABS {
                        continue;
                    }
                    *count += 1;
                    let leader = Leader::read(w_attr(tree, tab, "leader"));
                    tabs.push(TabStop { pos, kind, leader });
                }
                out.tabs = tabs.into();
            }
            "numPr" => {
                let ilvl = w_child(tree, child, "ilvl")
                    .and_then(|n| w_attr(tree, n, "val"))
                    .and_then(|v| v.parse().ok());
                if let Some(id) = w_child(tree, child, "numId")
                    .and_then(|n| w_attr(tree, n, "val"))
                    .and_then(list_id)
                {
                    out.num = Some((id.into(), ilvl));
                }
                out.ilvl = ilvl;
            }
            "shd" => out.shd = Some(palette.shading(tree, child)),
            "framePr" => {
                out.frame = Some(match w_attr(tree, child, "dropCap") {
                    Some("drop" | "margin") => Frame::DropCap,
                    _ => Frame::Frame(FramePlace::frame(tree, child)),
                })
            }
            "bidi" => out.bidi = Some(on_off(tree, child)),
            "mirrorIndents" => out.mirror = Some(on_off(tree, child)),
            "textDirection" => out.rotated = Some(!horizontal(w_attr(tree, child, "val"))),
            "pBdr" => {
                for (slot, names) in out.borders.iter_mut().zip(ParaBorders::SIDES) {
                    *slot = side(tree, child, names).map(|s| read_border(tree, s, palette));
                }
                out.bar = w_child(tree, child, "bar").map(|s| read_border(tree, s, palette));
            }
            _ => {}
        }
    }
    out
}

pub(super) fn read_rpr(tree: &XmlTree, rpr: Option<NodeId>, palette: &Palette) -> RPr {
    let mut out = RPr::default();
    let Some(rpr) = rpr else {
        return out;
    };
    for child in tree.child_elements(rpr) {
        if tree.ns_uri(child) != Some(W) {
            continue;
        }
        match tree.local_name(child).unwrap_or("") {
            "rFonts" => {
                let theme = |name: &str| {
                    w_attr(tree, child, name).map(|v| FontRef::Theme(v.starts_with("major")))
                };
                let named = |name: &str| {
                    w_attr(tree, child, name)
                        .filter(|v| v.len() <= MAX_FONT_NAME)
                        .map(|v| FontRef::Name(v.into()))
                };
                out.ascii = theme("asciiTheme").or_else(|| named("ascii"));
                out.hansi = theme("hAnsiTheme").or_else(|| named("hAnsi"));
            }
            "sz" => out.size = half_points(tree, child, FONT_SIZES.0),
            "b" => out.bold = Some(on_off(tree, child)),
            "i" => out.italic = Some(on_off(tree, child)),
            "caps" => out.caps = Some(on_off(tree, child)),
            "smallCaps" => out.small_caps = Some(on_off(tree, child)),
            "vanish" => out.vanish = Some(on_off(tree, child)),
            "spacing" => out.spacing = twips(tree, child, "val"),
            "kern" => out.kern = half_points(tree, child, 0.0),
            "w" => {
                out.scale = w_attr(tree, child, "val")
                    .and_then(|v| number(v.trim_end_matches('%')))
                    .map(|scale| scale.clamp(1.0, 600.0))
            }
            "vertAlign" => {
                out.vert = Some(match w_attr(tree, child, "val") {
                    Some("superscript") => VertAlign::Superscript,
                    Some("subscript") => VertAlign::Subscript,
                    _ => VertAlign::Baseline,
                })
            }
            "color" => {
                out.colour = palette.colour(
                    tree,
                    child,
                    ["val", "themeColor", "themeTint", "themeShade"],
                )
            }
            "u" => out.underline = Some(read_underline(tree, child, palette)),
            "strike" => out.strike = Some(on_off(tree, child)),
            "dstrike" => out.dstrike = Some(on_off(tree, child)),
            "highlight" => out.highlight = w_attr(tree, child, "val").map(highlight),
            "shd" => out.shd = Some(palette.shading(tree, child)),
            "bdr" => out.bdr = Some(read_border(tree, child, palette)),
            "rtl" => out.rtl = Some(on_off(tree, child)),
            "position" => {
                out.position = w_attr(tree, child, "val")
                    .and_then(number)
                    .map(|half| (half / 2.0).clamp(-FONT_SIZES.1, FONT_SIZES.1))
            }
            _ => {}
        }
    }
    out
}
