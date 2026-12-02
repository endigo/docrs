//! Drawings and VML shapes: an inline one takes its place in a line, an
//! anchored (absolutely positioned) one is placed by its position; only a
//! header's or footer's wrapping one takes room from the body.

use std::collections::HashMap;
use std::sync::Arc;

use super::TextBox;
use super::props::{length, number};
use crate::units::{EMU_PER_PT, EMU_PER_PX, PT_PER_INCH};
use crate::wml::{A, PIC, R, WP, first_choice_children};
use crate::xml::{NodeId, XmlTree};

const PICTURE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const WP14: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing";
const W10: &str = "urn:schemas-microsoft-com:office:word";
/// Word names its watermark shapes with these prefixes.
pub(crate) const WATERMARK_PREFIXES: &[&str] =
    &["PowerPlusWaterMarkObject", "WordPictureWatermark"];

/// `a:srcRect` and `wp14:pctPos*Offset` count in thousandths of a percent.
const PERCENT_UNIT: f64 = 100_000.0;
/// `wp:wrapPolygon` counts in 21,600ths of the extent.
const POLYGON_UNIT: f64 = 21_600.0;
/// `a:xfrm rot` counts in 60,000ths of a degree.
const ROTATION_UNIT: f64 = 60_000.0;

/// What a drawing draws, at its `wp:extent` in points.
#[derive(Debug, Clone)]
pub struct Object {
    pub width: f64,
    pub height: f64,
    /// `wp:effectExtent` (left, top, right, bottom): the room past the
    /// extent for effects and rotation, which an inline box takes and a
    /// header's or footer's wrapping object keeps text out of.
    pub effect: [f64; 4],
    pub kind: ObjectKind,
}

#[derive(Debug, Clone)]
pub enum ObjectKind {
    #[cfg_attr(
        not(feature = "pdf"),
        expect(dead_code, reason = "only the PDF painter draws a picture")
    )]
    Picture(Picture),
    /// A header's or footer's text box with no wrapping.
    TextBox(TextBox),
    /// A VML horizontal rule.
    Rule,
    /// A chart, SmartArt, shape, text box layout does not draw, or
    /// watermark, which preflight reports: blank space.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The media part; `None` when the blip's relationship names none in
    /// the package (a linked picture).
    pub part: Option<Arc<str>>,
    /// `a:srcRect` (left, top, right, bottom): the share of the image cut
    /// off each side; negative adds space.
    pub crop: [f64; 4],
    /// Degrees clockwise about the centre.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// An anchored drawing (`wp:anchor`).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    /// Into `Model.objects`.
    pub object: u32,
    /// `wp:docPr id`.
    pub id: Option<u32>,
    /// The pieces before it in its paragraph.
    pub piece: u32,
    pub x: Position,
    pub y: Position,
    /// `behindDoc`: under the text.
    pub behind: bool,
    /// `relativeHeight`: a higher one is drawn over a lower one.
    pub order: u32,
    pub wrap: Wrap,
    /// `wrapText`: `bothSides`, `left`, `right` or `largest`.
    pub wrap_text: Option<&'static str>,
    /// `wp:wrapPolygon`'s points, as shares of the object's extent.
    pub polygon: Vec<(f64, f64)>,
    /// `distT`, `distB`, `distL` and `distR`.
    pub distance: [f64; 4],
}

/// How text wraps around an anchored object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrap {
    /// `wp:wrapNone`, or no wrap given.
    None,
    TopAndBottom,
    Square,
    /// `wp:wrapTight` or `wp:wrapThrough`: around its wrap polygon.
    Contour,
}

impl Wrap {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Wrap::None => "none",
            Wrap::TopAndBottom => "top_and_bottom",
            Wrap::Square => "square",
            Wrap::Contour => "contour",
        }
    }
}

/// `wp:positionH` or `wp:positionV`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub from: Relative,
    pub place: Place,
}

/// `relativeFrom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relative {
    Page,
    Margin,
    Column,
    Character,
    Paragraph,
    Line,
    LeftMargin,
    RightMargin,
    TopMargin,
    BottomMargin,
    InsideMargin,
    OutsideMargin,
}

impl Relative {
    /// Its `relativeFrom` value.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Relative::Page => "page",
            Relative::Margin => "margin",
            Relative::Column => "column",
            Relative::Character => "character",
            Relative::Paragraph => "paragraph",
            Relative::Line => "line",
            Relative::LeftMargin => "leftMargin",
            Relative::RightMargin => "rightMargin",
            Relative::TopMargin => "topMargin",
            Relative::BottomMargin => "bottomMargin",
            Relative::InsideMargin => "insideMargin",
            Relative::OutsideMargin => "outsideMargin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// Points from the frame's start.
    Offset(f64),
    /// A share of the frame's size from its start.
    Share(f64),
    /// Left or top.
    Start,
    Center,
    /// Right or bottom.
    End,
    Inside,
    Outside,
}

/// A `w:drawing`'s object, and where it is placed when it is anchored.
pub(super) struct Drawing {
    pub object: Object,
    pub anchor: Option<Placement>,
}

pub(super) struct Placement {
    pub id: Option<u32>,
    pub x: Position,
    pub y: Position,
    pub behind: bool,
    pub order: u32,
    pub wrap: Wrap,
    pub wrap_text: Option<&'static str>,
    pub polygon: Vec<(f64, f64)>,
    pub distance: [f64; 4],
}

/// Reads `drawing` (`w:drawing`); `parts` maps its story's relationship
/// ids to the parts they name.
pub(super) fn read(
    tree: &XmlTree,
    drawing: NodeId,
    parts: &HashMap<String, Arc<str>>,
) -> Option<Drawing> {
    let frame = tree
        .child_elements(drawing)
        .find(|&n| tree.is(n, WP, "inline") || tree.is(n, WP, "anchor"))?;
    let child = |name: &str| tree.first_child_named(frame, WP, name);
    let extent = child("extent")?;
    let emu = |node: NodeId, name: &str| {
        tree.attr(node, None, name)
            .and_then(number)
            .map_or(0.0, |emu| length(emu / EMU_PER_PT as f64))
    };
    let effect =
        child("effectExtent").map_or([0.0; 4], |e| ["l", "t", "r", "b"].map(|side| emu(e, side)));
    let watermark = child("docPr")
        .and_then(|d| tree.attr(d, None, "name"))
        .is_some_and(is_watermark);
    let kind = match picture(tree, frame, parts) {
        Some(picture) if !watermark => ObjectKind::Picture(picture),
        _ => ObjectKind::Unsupported,
    };
    let object = Object {
        width: emu(extent, "cx"),
        height: emu(extent, "cy"),
        effect,
        kind,
    };
    let anchor = tree.is(frame, WP, "anchor").then(|| placement(tree, frame));
    Some(Drawing { object, anchor })
}

pub(crate) fn is_watermark(name: &str) -> bool {
    WATERMARK_PREFIXES.iter().any(|p| name.starts_with(p))
}

fn picture(tree: &XmlTree, frame: NodeId, parts: &HashMap<String, Arc<str>>) -> Option<Picture> {
    let data = tree
        .descendants(frame)
        .find(|&n| tree.is(n, A, "graphicData"))
        .filter(|&n| tree.attr(n, None, "uri") == Some(PICTURE_URI))?;
    let pic = tree.first_child_named(data, PIC, "pic")?;
    let find = |within: NodeId, ns: &str, name: &str| {
        tree.descendants(within).find(|&n| tree.is(n, ns, name))
    };
    let fill = tree.first_child_named(pic, PIC, "blipFill");
    let part = fill
        .and_then(|f| tree.first_child_named(f, A, "blip"))
        .and_then(|blip| tree.attr(blip, Some(R), "embed"))
        .and_then(|id| parts.get(id))
        .cloned();
    let crop = fill
        .and_then(|f| tree.first_child_named(f, A, "srcRect"))
        .map_or([0.0; 4], |rect| {
            ["l", "t", "r", "b"].map(|side| {
                tree.attr(rect, None, side)
                    .and_then(number)
                    .map_or(0.0, |v| v / PERCENT_UNIT)
            })
        });
    let xfrm = tree
        .first_child_named(pic, PIC, "spPr")
        .and_then(|sp| find(sp, A, "xfrm"));
    let flag = |name: &str| {
        xfrm.and_then(|x| tree.attr(x, None, name))
            .is_some_and(|v| matches!(v, "1" | "true"))
    };
    let rotation = xfrm
        .and_then(|x| tree.attr(x, None, "rot"))
        .and_then(number)
        .map_or(0.0, |rot| (rot / ROTATION_UNIT).rem_euclid(360.0));
    Some(Picture {
        part,
        crop,
        rotation,
        flip_h: flag("flipH"),
        flip_v: flag("flipV"),
    })
}

fn placement(tree: &XmlTree, anchor: NodeId) -> Placement {
    let attr = |name: &str| tree.attr(anchor, None, name);
    let on = |name: &str| attr(name).is_some_and(|v| matches!(v, "1" | "true"));
    let (x, y) = match tree.first_child_named(anchor, WP, "simplePos") {
        Some(simple) if on("simplePos") => {
            let at = |name: &str| Position {
                from: Relative::Page,
                place: Place::Offset(
                    tree.attr(simple, None, name)
                        .and_then(number)
                        .map_or(0.0, |emu| length(emu / EMU_PER_PT as f64)),
                ),
            };
            (at("x"), at("y"))
        }
        _ => (
            position(tree, anchor, "positionH", Relative::Column),
            position(tree, anchor, "positionV", Relative::Paragraph),
        ),
    };
    let (wrap, wrapping) = [
        ("wrapTopAndBottom", Wrap::TopAndBottom),
        ("wrapSquare", Wrap::Square),
        ("wrapTight", Wrap::Contour),
        ("wrapThrough", Wrap::Contour),
    ]
    .into_iter()
    .find_map(|(name, wrap)| Some((wrap, tree.first_child_named(anchor, WP, name)?)))
    .map_or((Wrap::None, None), |(wrap, node)| (wrap, Some(node)));
    Placement {
        id: tree
            .first_child_named(anchor, WP, "docPr")
            .and_then(|d| tree.attr(d, None, "id"))
            .and_then(|id| id.parse().ok()),
        x,
        y,
        behind: on("behindDoc"),
        order: attr("relativeHeight")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        wrap,
        wrap_text: wrapping.and_then(|node| {
            let value = tree.attr(node, None, "wrapText")?;
            Some(
                ["bothSides", "left", "right", "largest"]
                    .into_iter()
                    .find(|known| *known == value)
                    .unwrap_or("other"),
            )
        }),
        polygon: wrapping.map_or_else(Vec::new, |node| wrap_polygon(tree, node)),
        distance: ["distT", "distB", "distL", "distR"].map(|name| {
            attr(name)
                .and_then(number)
                .map_or(0.0, |emu| length(emu / EMU_PER_PT as f64))
        }),
    }
}

/// `wrap`'s `wp:wrapPolygon` points, as shares of the extent.
fn wrap_polygon(tree: &XmlTree, wrap: NodeId) -> Vec<(f64, f64)> {
    let Some(polygon) = tree.first_child_named(wrap, WP, "wrapPolygon") else {
        return Vec::new();
    };
    let share = |node: NodeId, name: &str| {
        tree.attr(node, None, name)
            .and_then(number)
            .map_or(0.0, |v| v / POLYGON_UNIT)
    };
    tree.child_elements(polygon)
        .filter(|&point| tree.is(point, WP, "start") || tree.is(point, WP, "lineTo"))
        .map(|point| (share(point, "x"), share(point, "y")))
        .collect()
}

fn position(tree: &XmlTree, anchor: NodeId, name: &str, default: Relative) -> Position {
    let Some(node) = tree.first_child_named(anchor, WP, name) else {
        return Position {
            from: default,
            place: Place::Offset(0.0),
        };
    };
    let from = tree
        .attr(node, None, "relativeFrom")
        .map_or(default, |value| relative(value, default));
    let place = first_choice_children(tree, node)
        .into_iter()
        .find_map(|child| {
            let text = tree.text_content(child);
            let text = text.trim();
            match (tree.ns_uri(child), tree.local_name(child)) {
                (Some(WP), Some("posOffset")) => {
                    number(text).map(|emu| Place::Offset(length(emu / EMU_PER_PT as f64)))
                }
                (Some(WP), Some("align")) => Some(align(text)),
                (Some(WP14), Some("pctPosHOffset" | "pctPosVOffset")) => {
                    number(text).map(|share| Place::Share(share / PERCENT_UNIT))
                }
                _ => None,
            }
        })
        .unwrap_or(Place::Offset(0.0));
    Position { from, place }
}

fn relative(value: &str, default: Relative) -> Relative {
    match value {
        "page" => Relative::Page,
        "margin" => Relative::Margin,
        "column" => Relative::Column,
        "character" => Relative::Character,
        "paragraph" => Relative::Paragraph,
        "line" => Relative::Line,
        "leftMargin" => Relative::LeftMargin,
        "rightMargin" => Relative::RightMargin,
        "topMargin" => Relative::TopMargin,
        "bottomMargin" => Relative::BottomMargin,
        "insideMargin" => Relative::InsideMargin,
        "outsideMargin" => Relative::OutsideMargin,
        _ => default,
    }
}

fn align(value: &str) -> Place {
    match value {
        "center" => Place::Center,
        "right" | "bottom" => Place::End,
        "inside" => Place::Inside,
        "outside" => Place::Outside,
        _ => Place::Start,
    }
}

/// A VML shape's `style` declarations (`key:value;...`).
fn vml_declarations(style: &str) -> impl Iterator<Item = (&str, &str)> {
    style.split(';').filter_map(|decl| {
        let (key, value) = decl.split_once(':')?;
        Some((key.trim(), value.trim()))
    })
}

/// A VML shape's `width` and `height` in points.
pub(super) fn vml_size(style: &str) -> (f64, f64) {
    let mut size = (0.0, 0.0);
    for (key, value) in vml_declarations(style) {
        match key {
            "width" => size.0 = vml_length(value),
            "height" => size.1 = vml_length(value),
            _ => {}
        }
    }
    size
}

/// A VML length in points: `pt`, `in`, `cm`, `mm` or `px`; a bare number is points.
fn vml_length(value: &str) -> f64 {
    let number = number(value.trim_end_matches(|c: char| c.is_ascii_alphabetic())).unwrap_or(0.0);
    let points = match value.get(value.len().saturating_sub(2)..) {
        Some("in") => number * PT_PER_INCH as f64,
        Some("px") => number * (EMU_PER_PX as f64 / EMU_PER_PT as f64),
        Some("cm") => number * PT_PER_INCH as f64 / 2.54,
        Some("mm") => number * PT_PER_INCH as f64 / 25.4,
        _ => number,
    };
    length(points)
}

/// Where an absolutely positioned VML shape is placed, as an anchored
/// drawing; `None` for one in the line. Without a `w10:wrap` type it takes
/// no room (`hl20` to `hl22`, `hl26`), with `topAndBottom` it does (`hv01`,
/// `hv07`); `tight` and `through` wrap as `square` (`hv04`). Its sides keep
/// 9 pt from text by default (`hl27`).
pub(super) fn vml_placement(tree: &XmlTree, shape: NodeId, style: &str) -> Option<Placement> {
    let get = |name: &str| {
        vml_declarations(style)
            .filter(|(key, _)| *key == name)
            .map(|(_, v)| v)
            .last()
    };
    if get("position") != Some("absolute") {
        return None;
    }
    let wrapping = tree
        .child_elements(shape)
        .find(|&n| tree.is(n, W10, "wrap"));
    let anchor = |name: &str| wrapping.and_then(|n| tree.attr(n, None, name));
    let offset =
        |names: [&str; 2]| Place::Offset(names.into_iter().find_map(get).map_or(0.0, vml_length));
    let place = |align: Option<&str>, offset: Place| match align {
        Some("left" | "top") => Place::Start,
        Some("center") => Place::Center,
        Some("right" | "bottom") => Place::End,
        Some("inside") => Place::Inside,
        Some("outside") => Place::Outside,
        _ => offset,
    };
    let x = Position {
        from: match get("mso-position-horizontal-relative").or_else(|| anchor("anchorx")) {
            Some("margin") => Relative::Margin,
            Some("page") => Relative::Page,
            Some("char") => Relative::Character,
            Some("left-margin-area") => Relative::LeftMargin,
            Some("right-margin-area") => Relative::RightMargin,
            Some("inner-margin-area") => Relative::InsideMargin,
            Some("outer-margin-area") => Relative::OutsideMargin,
            _ => Relative::Column,
        },
        place: place(
            get("mso-position-horizontal"),
            offset(["margin-left", "left"]),
        ),
    };
    let y = Position {
        from: match get("mso-position-vertical-relative").or_else(|| anchor("anchory")) {
            Some("margin") => Relative::Margin,
            Some("page") => Relative::Page,
            Some("line") => Relative::Line,
            Some("top-margin-area") => Relative::TopMargin,
            Some("bottom-margin-area") => Relative::BottomMargin,
            Some("inner-margin-area") => Relative::InsideMargin,
            Some("outer-margin-area") => Relative::OutsideMargin,
            _ => Relative::Paragraph,
        },
        place: place(get("mso-position-vertical"), offset(["margin-top", "top"])),
    };
    let z = get("z-index")
        .and_then(|z| z.parse::<i64>().ok())
        .unwrap_or(0)
        .clamp(i32::MIN.into(), i32::MAX.into());
    let wrap = match anchor("type") {
        Some("topAndBottom") => Wrap::TopAndBottom,
        Some("square" | "tight" | "through") => Wrap::Square,
        _ => Wrap::None,
    };
    let wrap_text = (wrap == Wrap::Square).then(|| match anchor("side") {
        Some("left") => "left",
        Some("right") => "right",
        Some("largest") => "largest",
        _ => "bothSides",
    });
    let distance =
        [("top", 0.0), ("bottom", 0.0), ("left", 9.0), ("right", 9.0)].map(|(side, default)| {
            get(&format!("mso-wrap-distance-{side}")).map_or(default, vml_length)
        });
    Some(Placement {
        id: None,
        x,
        y,
        behind: z < 0,
        // z-index shifted to unsigned, so a higher one still draws above a lower one.
        order: u32::try_from(z - i64::from(i32::MIN)).unwrap_or(u32::MAX),
        wrap,
        wrap_text,
        polygon: Vec::new(),
        distance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse_str;

    fn placement(style: &str, wrap: &str) -> Option<Placement> {
        let tree = parse_str(&format!(
            r#"<v:shape xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="{W10}"><w10:wrap{wrap}/></v:shape>"#
        ))
        .unwrap();
        vml_placement(&tree, tree.root(), style)
    }

    /// The production headers `rb2-P23` and `hl27` (Word for Mac 16.115):
    /// what VML's `style` and `w10:wrap` give an anchored picture.
    #[test]
    fn a_vml_shape_s_style_places_it() {
        let first = placement(
            "position:absolute;margin-left:-72.35pt;margin-top:-108.5pt;width:602.35pt;height:844.7pt;z-index:-251658240;mso-position-horizontal-relative:margin;mso-position-vertical-relative:margin",
            "",
        )
        .unwrap();
        assert_eq!(
            (first.x, first.y),
            (
                Position {
                    from: Relative::Margin,
                    place: Place::Offset(-72.35)
                },
                Position {
                    from: Relative::Margin,
                    place: Place::Offset(-108.5)
                },
            )
        );
        assert!(first.behind);
        assert_eq!((first.wrap, first.wrap_text), (Wrap::None, None));
        let centred = placement(
            "position:absolute;margin-left:0;margin-top:0;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin",
            "",
        )
        .unwrap();
        assert_eq!(
            (centred.x.place, centred.y.place),
            (Place::Center, Place::Center)
        );
        // hl27: 9 pt beside the picture, as Word wraps the lines at 72 + 200 + 9.
        let square = placement(
            "position:absolute;margin-left:0;margin-top:0;width:200pt;height:100pt;z-index:251658240;mso-position-horizontal-relative:text;mso-position-vertical-relative:text",
            r#" type="square""#,
        )
        .unwrap();
        assert_eq!(
            (square.x.from, square.y.from),
            (Relative::Column, Relative::Paragraph)
        );
        assert_eq!(
            (square.wrap, square.wrap_text),
            (Wrap::Square, Some("bothSides"))
        );
        assert_eq!(square.distance, [0.0, 0.0, 9.0, 9.0]);
        assert!(!square.behind);
        assert!(placement("width:100pt;height:50pt", "").is_none());
    }

    /// `hv01` to `hv07` (Word for Mac 16.115): wrap types, frames, alignment,
    /// distances and units.
    #[test]
    fn a_vml_shape_s_wrap_and_frames_are_read() {
        let absolute = "position:absolute;width:20px;height:10pt";
        let wrap = |kind: &str| {
            let p = placement(absolute, &format!(r#" type="{kind}" side="left""#)).unwrap();
            (p.wrap, p.wrap_text)
        };
        assert_eq!(wrap("topAndBottom"), (Wrap::TopAndBottom, None));
        assert_eq!(wrap("square"), (Wrap::Square, Some("left")));
        assert_eq!(wrap("tight"), (Wrap::Square, Some("left")));
        assert_eq!(wrap("through"), (Wrap::Square, Some("left")));
        assert_eq!(wrap("none"), (Wrap::None, None));
        let placed = placement(
            "position:absolute;margin-left:30px;margin-top:2in;mso-position-horizontal:right;mso-position-horizontal-relative:page;mso-position-vertical:bottom;mso-position-vertical-relative:page;mso-wrap-distance-left:1pt;mso-wrap-distance-right:2pt;mso-wrap-distance-top:3pt;mso-wrap-distance-bottom:4pt",
            "",
        )
        .unwrap();
        assert_eq!(
            (placed.x.from, placed.x.place, placed.y.from, placed.y.place),
            (Relative::Page, Place::End, Relative::Page, Place::End)
        );
        assert_eq!(placed.distance, [3.0, 4.0, 1.0, 2.0]);
        let offsets = placement("position:absolute;margin-left:30px;margin-top:2in", "").unwrap();
        assert_eq!(
            (offsets.x.place, offsets.y.place),
            (Place::Offset(22.5), Place::Offset(144.0))
        );
        // Without the style's frames, w10:wrap's anchors give them.
        let anchored =
            placement("position:absolute", r#" anchorx="page" anchory="margin""#).unwrap();
        assert_eq!(
            (anchored.x.from, anchored.y.from),
            (Relative::Page, Relative::Margin)
        );
        // A later declaration wins.
        let later = placement("position:absolute;margin-left:1pt;margin-left:2pt", "").unwrap();
        assert_eq!(later.x.place, Place::Offset(2.0));
        let order = |z: &str| {
            placement(&format!("position:absolute;z-index:{z}"), "")
                .unwrap()
                .order
        };
        assert!(order("-251658240") < order("-251657216"));
        assert!(order("-1") < order("1"));
    }
}
