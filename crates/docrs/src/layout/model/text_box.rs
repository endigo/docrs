//! A header's or footer's text box that layout draws: its frame read from
//! `wps:wsp`, shared by the model and the PDF preflight.

use super::colour::{Palette, Rgb};
use super::props::{length, number};
use super::{Block, Formatting};
use crate::units::EMU_PER_PT;
use crate::wml::{A, W, WP};
use crate::xml::{NodeId, XmlTree};

const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";

/// `bodyPr`'s inset defaults: 0.1 inch beside the text, 0.05 inch above
/// and below.
const DEFAULT_INSETS: [f64; 4] = [7.2, 3.6, 7.2, 3.6];

/// A DrawingML line without `w` is 0.75 pt wide.
const DEFAULT_LINE_WIDTH: f64 = 0.75;

/// A text box's text and the frame it is drawn in.
#[derive(Debug, Clone)]
pub struct TextBox {
    pub frame: BoxFrame,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxFrame {
    /// `lIns`, `tIns`, `rIns` and `bIns`.
    pub insets: [f64; 4],
    pub align: BoxAlign,
    /// `a:spAutoFit`: the height fits the text.
    pub fits: bool,
    pub fill: Option<Rgb>,
    pub outline: Option<Outline>,
}

/// `bodyPr anchor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub colour: Rgb,
    pub width: f64,
}

impl BoxFrame {
    /// The edges of the text area inside a box: Word for Mac keeps the text
    /// half the outline's width further in than the insets (`tb1-frame`).
    pub fn text_insets(&self) -> [f64; 4] {
        let half = self.outline.map_or(0.0, |o| o.width / 2.0);
        self.insets.map(|inset| inset + half)
    }
}

impl Formatting {
    /// The text box `wsp` holds, when layout draws it: its `w:txbxContent`
    /// and frame.
    pub(crate) fn drawn_text_box(&self, tree: &XmlTree, wsp: NodeId) -> Option<(NodeId, BoxFrame)> {
        drawn_text_box(tree, wsp, &self.theme.palette)
    }
}

/// An anchored text box with no wrapping: an unrotated, unflipped
/// rectangle with a plain fill and outline and no effects, one column of
/// horizontal text, not linked to another box, holding no table nor
/// floating object, and no style text colour but the one automatic text
/// takes on its fill.
pub(super) fn drawn_text_box(
    tree: &XmlTree,
    wsp: NodeId,
    palette: &Palette,
) -> Option<(NodeId, BoxFrame)> {
    let in_graphic = tree
        .parent(wsp)
        .is_some_and(|p| tree.is(p, A, "graphicData"));
    if !tree.is(wsp, WPS, "wsp") || !in_graphic || !unwrapped_anchor(tree, wsp) {
        return None;
    }
    let child = |name: &str| tree.first_child_named(wsp, WPS, name);
    let txbx = child("txbx").filter(|&t| tree.attr(t, None, "id").is_none())?;
    let content = tree.first_child_named(txbx, W, "txbxContent")?;
    let nested = tree
        .descendants(content)
        .any(|n| tree.is(n, W, "tbl") || tree.is(n, WP, "anchor") || tree.is(n, WPS, "txbx"));
    if nested {
        return None;
    }
    let shape = child("spPr")?;
    let style = child("style");
    if !plain_shape(tree, shape) || style.is_some_and(|s| styled(tree, s, "effectRef")) {
        return None;
    }
    let styled_part = |name: &str| style.is_some_and(|s| styled(tree, s, name));
    let fill = match fill_of(tree, shape, palette)? {
        Paint::Unset if styled_part("fillRef") => return None,
        Paint::Unset | Paint::None => None,
        Paint::Solid(rgb) => Some(rgb),
    };
    if style.is_some_and(|s| !auto_text(tree, s, fill, palette)) {
        return None;
    }
    let outline = match tree.first_child_named(shape, A, "ln") {
        Some(ln) => outline(tree, ln, palette)?,
        None if styled_part("lnRef") => return None,
        None => None,
    };
    let (insets, align, fits) = body(tree, child("bodyPr")?)?;
    let frame = BoxFrame {
        insets,
        align,
        fits,
        fill,
        outline,
    };
    Some((content, frame))
}

fn unwrapped_anchor(tree: &XmlTree, wsp: NodeId) -> bool {
    let Some(anchor) = tree
        .ancestors(wsp)
        .find(|&n| tree.is(n, WP, "anchor") || tree.is(n, WP, "inline"))
    else {
        return false;
    };
    tree.is(anchor, WP, "anchor")
        && ["wrapSquare", "wrapTight", "wrapThrough", "wrapTopAndBottom"]
            .iter()
            .all(|wrap| tree.first_child_named(anchor, WP, wrap).is_none())
}

fn plain_shape(tree: &XmlTree, shape: NodeId) -> bool {
    let rectangle = tree
        .first_child_named(shape, A, "prstGeom")
        .is_some_and(|g| tree.attr(g, None, "prst") == Some("rect"));
    let xfrm = tree.first_child_named(shape, A, "xfrm");
    let unrotated = xfrm
        .and_then(|x| tree.attr(x, None, "rot"))
        .is_none_or(|rot| number(rot) == Some(0.0));
    let unflipped = xfrm
        .and_then(|x| tree.attr(x, None, "flipV"))
        .is_none_or(|flip| matches!(flip, "0" | "false"));
    let effects = ["effectLst", "effectDag", "scene3d", "sp3d"]
        .iter()
        .any(|name| {
            tree.first_child_named(shape, A, name)
                .is_some_and(|e| tree.child_elements(e).next().is_some())
        });
    rectangle && unrotated && unflipped && !effects
}

/// Whether the style's `fontRef` colour, if any, is the one Word for Mac
/// gives automatic text on `fill`: white on a dark fill, else black
/// (`tb3-overfull-colour`). Which wins where they differ is unprobed.
fn auto_text(tree: &XmlTree, style: NodeId, fill: Option<Rgb>, palette: &Palette) -> bool {
    let Some(font) = tree.first_child_named(style, A, "fontRef") else {
        return true;
    };
    if tree.child_elements(font).next().is_none() {
        return true;
    }
    let auto = if fill.is_some_and(Rgb::dark) {
        Rgb::WHITE
    } else {
        Rgb::BLACK
    };
    solid(tree, font, palette) == Some(auto)
}

/// A `wps:style` reference that gives the shape a theme fill, line or effect.
fn styled(tree: &XmlTree, style: NodeId, name: &str) -> bool {
    tree.first_child_named(style, A, name)
        .and_then(|r| tree.attr(r, None, "idx"))
        .is_some_and(|idx| idx != "0")
}

enum Paint {
    Unset,
    None,
    Solid(Rgb),
}

/// `None` when the fill is not one colour.
fn fill_of(tree: &XmlTree, node: NodeId, palette: &Palette) -> Option<Paint> {
    for child in tree.child_elements(node) {
        if tree.ns_uri(child) != Some(A) {
            continue;
        }
        match tree.local_name(child)? {
            "noFill" => return Some(Paint::None),
            "solidFill" => return solid(tree, child, palette).map(Paint::Solid),
            "gradFill" | "blipFill" | "pattFill" | "grpFill" => return None,
            _ => {}
        }
    }
    Some(Paint::Unset)
}

/// A colour without transforms: RGB, a scheme slot, black or white.
fn solid(tree: &XmlTree, fill: NodeId, palette: &Palette) -> Option<Rgb> {
    let colour = tree.child_elements(fill).next()?;
    if tree.child_elements(colour).next().is_some() || tree.ns_uri(colour) != Some(A) {
        return None;
    }
    let val = tree.attr(colour, None, "val")?;
    match tree.local_name(colour)? {
        "srgbClr" => Rgb::hex(val),
        "schemeClr" => palette.scheme(val),
        "sysClr" => tree.attr(colour, None, "lastClr").and_then(Rgb::hex),
        "prstClr" if val == "black" => Some(Rgb { r: 0, g: 0, b: 0 }),
        "prstClr" if val == "white" => Some(Rgb {
            r: 255,
            g: 255,
            b: 255,
        }),
        _ => None,
    }
}

/// `a:ln` as a solid single line, `Some(None)` for none.
fn outline(tree: &XmlTree, ln: NodeId, palette: &Palette) -> Option<Option<Outline>> {
    let single = tree.attr(ln, None, "cmpd").is_none_or(|c| c == "sng");
    let plain = tree
        .child_elements(ln)
        .all(|child| match tree.local_name(child) {
            Some("noFill" | "solidFill" | "round" | "bevel" | "miter" | "headEnd" | "tailEnd") => {
                true
            }
            Some("prstDash") => tree.attr(child, None, "val") == Some("solid"),
            _ => false,
        });
    if !single || !plain {
        return None;
    }
    let colour = match fill_of(tree, ln, palette)? {
        Paint::Solid(rgb) => rgb,
        Paint::None | Paint::Unset => return Some(None),
    };
    let width = tree
        .attr(ln, None, "w")
        .and_then(number)
        .map_or(DEFAULT_LINE_WIDTH, |emu| length(emu / EMU_PER_PT as f64));
    Some(Some(Outline { colour, width }))
}

fn body(tree: &XmlTree, body: NodeId) -> Option<([f64; 4], BoxAlign, bool)> {
    let attr = |name: &str| tree.attr(body, None, name);
    let horizontal = attr("vert").is_none_or(|v| v == "horz");
    let unrotated = attr("rot").is_none_or(|rot| number(rot) == Some(0.0));
    let one_column = attr("numCol").is_none_or(|n| n == "1");
    let wraps = attr("wrap").is_none_or(|w| w == "square");
    let centred = attr("anchorCtr").is_some_and(|v| matches!(v, "1" | "true"));
    if !horizontal || !unrotated || !one_column || !wraps || centred {
        return None;
    }
    let align = match attr("anchor").unwrap_or("t") {
        "t" => BoxAlign::Top,
        "ctr" => BoxAlign::Center,
        "b" => BoxAlign::Bottom,
        _ => return None,
    };
    let fit = |name: &str| tree.first_child_named(body, A, name).is_some();
    if fit("normAutofit") {
        return None;
    }
    let names = ["lIns", "tIns", "rIns", "bIns"];
    let insets = std::array::from_fn(|side| {
        attr(names[side])
            .and_then(number)
            .map_or(DEFAULT_INSETS[side], |emu| length(emu / EMU_PER_PT as f64))
    });
    Some((insets, align, fit("spAutoFit")))
}
