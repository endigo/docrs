//! Pictures painted from the layout, read back by the test reader: inline
//! ones on their line's baseline, anchored ones where their position puts
//! them, in their layer, each part written once.

#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
mod support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use docrs::clock::Timestamp;
use docrs::layout::{FontSet, LineRecord, Record, records_with};
use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
use docrs::pdf::{PdfLimits, PdfOptions, paint_for_tests, preflight, render};
use docrs::txn::Txn;
use docrs::{Document, Limits, Tolerance};
use reader::{Pdf, Value, tokenize_content};
use support::{ROOT_RELS, RawMember, build_zip};

const LIBERATION: &str = "liberation/LiberationSerif-Regular.ttf";
const EMU: f64 = 12_700.0;
const NAMESPACES: &str = concat!(
    r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
    r#"xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" "#,
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" "#,
    r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
);
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PICTURE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
/// Letter, with margins that differ on every side.
const SECTION: &str = r#"<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1080" w:left="1800" w:header="720" w:footer="720" w:gutter="0"/>"#;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(fixtures().join(path)).unwrap()
}

fn liberation() -> Vec<u8> {
    read(&format!("fonts/{LIBERATION}"))
}

fn fonts() -> FontSet {
    let mut builder = FontSet::builder();
    builder.add(liberation()).unwrap();
    builder.build()
}

fn logo() -> Vec<u8> {
    read("pdf/images/logo.png")
}

/// A package: the body (its `w:sectPr` included), headers, footers and
/// footnotes `(name, root, content)`, and media `(name, bytes)`. Every
/// story relates to every media part as `rIdM<n>` from 1 (footnotes as
/// `rIdF<n>`, so a picture there reads its own part's relationships) and
/// the main part to each story as `rIdS<n>`.
struct Package<'a> {
    body: String,
    stories: Vec<(&'a str, &'a str, String)>,
    media: Vec<(&'a str, Vec<u8>)>,
}

impl Package<'_> {
    fn document(&self) -> Document {
        let mut types = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
        );
        let media_rels: String = self
            .media
            .iter()
            .enumerate()
            .map(|(at, (name, _))| {
                format!(
                    r#"<Relationship Id="rIdM{}" Type="{REL}/image" Target="media/{name}"/>"#,
                    at + 1
                )
            })
            .collect();
        let rels = |media: &str, extra: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{media}{extra}</Relationships>"#
            )
        };
        let mut story_rels = String::new();
        let mut members = Vec::new();
        for (at, (name, root, content)) in self.stories.iter().enumerate() {
            let kind = match *root {
                "hdr" => "header",
                "ftr" => "footer",
                "settings" => "settings",
                _ => "footnotes",
            };
            types.push_str(&format!(
                r#"<Override PartName="/word/{name}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
            ));
            story_rels.push_str(&format!(
                r#"<Relationship Id="rIdS{}" Type="{REL}/{kind}" Target="{name}"/>"#,
                at + 1
            ));
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><w:{root} {NAMESPACES}>{content}</w:{root}>"#
            );
            members.push(RawMember::new(&format!("word/{name}"), xml.as_bytes()));
            members.push(RawMember::new(
                &format!("word/_rels/{name}.rels"),
                if kind == "footnotes" {
                    rels(&media_rels.replace("rIdM", "rIdF"), "")
                } else {
                    rels(&media_rels, "")
                }
                .as_bytes(),
            ));
        }
        for (name, bytes) in &self.media {
            let extension = name.rsplit('.').next().unwrap();
            let content_type = match extension {
                "jpg" => "image/jpeg".to_string(),
                "tif" => "image/tiff".to_string(),
                other => format!("image/{other}"),
            };
            types.push_str(&format!(
                r#"<Override PartName="/word/media/{name}" ContentType="{content_type}"/>"#
            ));
            members.push(RawMember::new(&format!("word/media/{name}"), bytes));
        }
        types.push_str("</Types>");
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><w:document {NAMESPACES}><w:body>{}</w:body></w:document>"#,
            self.body
        );
        members.splice(
            0..0,
            [
                RawMember::new("[Content_Types].xml", types.as_bytes()),
                RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
                RawMember::new("word/document.xml", document.as_bytes()),
                RawMember::new(
                    "word/_rels/document.xml.rels",
                    rels(&media_rels, &story_rels).as_bytes(),
                ),
            ],
        );
        Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
    }
}

fn body(content: &str) -> Package<'static> {
    Package {
        body: format!("{content}<w:sectPr>{SECTION}</w:sectPr>"),
        stories: Vec::new(),
        media: vec![("logo.png", logo())],
    }
}

fn para(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// A run of Liberation Serif.
fn text(text: &str) -> String {
    format!(
        r#"<w:r><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
    )
}

/// `pic:pic` for `rel`, `width` × `height` points, with `fill` in its
/// `pic:blipFill` after the blip and `xfrm` attributes.
fn pic(rel: &str, width: f64, height: f64, fill: &str, xfrm: &str) -> String {
    let (cx, cy) = (width * EMU, height * EMU);
    format!(
        r#"<a:graphic><a:graphicData uri="{PICTURE_URI}"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="p"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rel}"/>{fill}<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm {xfrm}><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"#
    )
}

fn inline(width: f64, height: f64, fill: &str, xfrm: &str) -> String {
    inline_of("rIdM1", width, height, fill, xfrm)
}

fn inline_of(rel: &str, width: f64, height: f64, fill: &str, xfrm: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="Picture 1"/>{}</wp:inline></w:drawing></w:r>"#,
        width * EMU,
        height * EMU,
        pic(rel, width, height, fill, xfrm)
    )
}

/// An anchored picture: `attributes` on `wp:anchor` (behindDoc,
/// relativeHeight, …) and its `wp:positionH`/`wp:positionV`.
fn anchor(width: f64, height: f64, attributes: &str, h: &str, v: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1" {attributes}><wp:simplePos x="0" y="0"/>{h}{v}<wp:extent cx="{}" cy="{}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="2" name="Picture 2"/>{}</wp:anchor></w:drawing></w:r>"#,
        width * EMU,
        height * EMU,
        pic("rIdM1", width, height, "", "")
    )
}

fn offset(axis: &str, from: &str, points: f64) -> String {
    format!(
        r#"<wp:position{axis} relativeFrom="{from}"><wp:posOffset>{}</wp:posOffset></wp:position{axis}>"#,
        points * EMU
    )
}

fn aligned(axis: &str, from: &str, align: &str) -> String {
    format!(
        r#"<wp:position{axis} relativeFrom="{from}"><wp:align>{align}</wp:align></wp:position{axis}>"#
    )
}

/// What a page draws, in content order: each image with the matrix that
/// maps its unit square and whether a clip was set, each placeholder box
/// and each text object.
#[derive(Debug, Clone, PartialEq)]
enum Mark {
    Image {
        name: String,
        ctm: [f64; 6],
        clipped: bool,
    },
    Placeholder([f64; 6]),
    /// A filled path: a paragraph box's shading or border.
    Fill,
    Text,
}

fn multiply(m: [f64; 6], n: [f64; 6]) -> [f64; 6] {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

fn marks(pdf: &Pdf) -> Vec<Vec<Mark>> {
    pdf.pages()
        .unwrap()
        .into_iter()
        .map(|page| {
            let content = pdf.stream_data(pdf.get(page, "Contents")).unwrap();
            let mut stack = Vec::new();
            let (mut ctm, mut clipped) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], false);
            let mut out = Vec::new();
            for op in tokenize_content(&content).unwrap() {
                let numbers: Vec<f64> = op.operands.iter().filter_map(Value::number).collect();
                match op.operator.as_str() {
                    "q" => stack.push((ctm, clipped)),
                    "Q" => (ctm, clipped) = stack.pop().unwrap(),
                    "cm" => ctm = multiply(numbers.clone().try_into().unwrap(), ctm),
                    "W" => clipped = true,
                    "B" => out.push(Mark::Placeholder(ctm)),
                    "f" => out.push(Mark::Fill),
                    "BT" => out.push(Mark::Text),
                    "Do" => {
                        let Value::Name(name) = &op.operands[0] else {
                            panic!("Do without a name");
                        };
                        out.push(Mark::Image {
                            name: name.clone(),
                            ctm,
                            clipped,
                        });
                    }
                    _ => {}
                }
            }
            out
        })
        .collect()
}

fn images(marks: &[Mark]) -> Vec<(String, [f64; 6], bool)> {
    marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Image { name, ctm, clipped } => Some((name.clone(), *ctm, *clipped)),
            _ => None,
        })
        .collect()
}

/// Where `ctm` takes unit-square point `(u, v)` (`v` up), in points from
/// the top-left corner of a page `height` tall.
fn point(ctm: [f64; 6], (u, v): (f64, f64), height: f64) -> (f64, f64) {
    (
        u * ctm[0] + v * ctm[2] + ctm[4],
        height - (u * ctm[1] + v * ctm[3] + ctm[5]),
    )
}

/// The box `ctm` takes the unit square to: left, top, right, bottom.
fn bounds(ctm: [f64; 6], height: f64) -> [f64; 4] {
    let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|c| point(ctm, c, height));
    let xs = corners.map(|c| c.0);
    let ys = corners.map(|c| c.1);
    [
        xs.iter().copied().fold(f64::INFINITY, f64::min),
        ys.iter().copied().fold(f64::INFINITY, f64::min),
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ]
}

fn assert_near(found: [f64; 4], want: [f64; 4], what: &str) {
    let close = found.iter().zip(want).all(|(f, w)| (f - w).abs() < 0.01);
    assert!(close, "{what}: drawn at {found:?}, expected {want:?}");
}

fn painted(document: &Document) -> Pdf {
    Pdf::parse(&paint_for_tests(document, &FontSet::default(), &liberation()).unwrap()).unwrap()
}

fn rendered(document: &Document) -> (Pdf, docrs::pdf::PdfReport) {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(document, &options).unwrap();
    (Pdf::parse(&bytes).unwrap(), report)
}

/// The body's lines, as layout records them.
fn lines(document: &Document) -> Vec<LineRecord> {
    let txn = Txn::new(document);
    let main = document.package().main_part_name().to_string();
    let mut out = Vec::new();
    records_with(
        &txn,
        &main,
        &fonts(),
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record {
                out.push(line);
            }
            Ok(())
        },
    )
    .unwrap();
    out
}

const PAGE_HEIGHT: f64 = 792.0;

#[test]
fn an_inline_picture_sits_on_its_line_baseline_at_its_extent() {
    let package = body(
        &(para(&inline(120.0, 40.0, "", ""))
            + &para(&(text("Before ") + &inline(30.0, 20.0, "", "") + &text(" after")))),
    );
    let document = package.document();
    let (pdf, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let lines = lines(&document);
    let drawn = images(&marks(&pdf)[0]);
    assert_eq!(drawn.len(), 2);
    let first = &lines[0];
    assert_near(
        bounds(drawn[0].1, PAGE_HEIGHT),
        [
            first.x,
            first.baseline - 40.0,
            first.x + 120.0,
            first.baseline,
        ],
        "alone on its line",
    );
    let second = &lines[1];
    let origins = &second.runs[0].origins;
    // "Before " then the picture: the space after it starts 30 pt on.
    let x = origins[6] + (origins[8] - origins[7]);
    assert!((origins[7] - x - 30.0).abs() < 0.01, "{second:?}");
    assert_near(
        bounds(drawn[1].1, PAGE_HEIGHT),
        [x, second.baseline - 20.0, x + 30.0, second.baseline],
        "in the text",
    );
    assert!(
        drawn
            .iter()
            .all(|(name, _, clipped)| name == "Im1" && !clipped)
    );
}

#[test]
fn an_inline_box_holds_the_effect_extent_around_the_picture() {
    let drawing = r#"<w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:effectExtent l="127000" t="254000" r="381000" b="508000"/><wp:docPr id="1" name="p"/>PIC</wp:inline></w:drawing></w:r>"#
        .replace("PIC", &pic("rIdM1", 100.0, 50.0, "", ""));
    let single = r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#;
    let document = body(&para(&format!("{single}{drawing}"))).document();
    let line = &lines(&document)[0];
    assert!(
        (line.height - (50.0 + 20.0 + 40.0)).abs() < 0.01,
        "{line:?}"
    );
    let drawn = images(&marks(&painted(&document))[0]);
    assert_near(
        bounds(drawn[0].1, PAGE_HEIGHT),
        [
            line.x + 10.0,
            line.baseline - 40.0 - 50.0,
            line.x + 110.0,
            line.baseline - 40.0,
        ],
        "inside its effect extent",
    );
}

#[test]
fn crop_rotation_and_flips_follow_the_picture_properties() {
    let crop = r#"<a:srcRect l="25000" t="10000" r="25000" b="30000"/>"#;
    let document = body(
        &(para(&inline(100.0, 60.0, crop, ""))
            + &para(&inline(100.0, 50.0, "", r#"rot="5400000""#))
            + &para(&inline(100.0, 50.0, "", r#"flipH="1""#))
            + &para(&inline(100.0, 50.0, "", r#"flipV="1" rot="10800000""#))),
    )
    .document();
    let lines = lines(&document);
    let drawn = images(&marks(&painted(&document))[0]);
    let boxes: Vec<[f64; 4]> = lines
        .iter()
        .map(|l| [l.x, l.baseline - 50.0, l.x + 100.0, l.baseline])
        .collect();

    let (_, cropped, clipped) = &drawn[0];
    assert!(clipped, "a crop clips to the extent");
    let line = &lines[0];
    // The visible half of the width and 60% of the height fill 100 × 60.
    assert_near(
        bounds(*cropped, PAGE_HEIGHT),
        [
            line.x - 50.0,
            line.baseline - 60.0 - 10.0,
            line.x + 150.0,
            line.baseline + 30.0,
        ],
        "cropped",
    );

    let [left, top, right, bottom] = boxes[1];
    let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
    let (_, rotated, clipped) = &drawn[1];
    assert!(!clipped);
    assert_near(
        bounds(*rotated, PAGE_HEIGHT),
        [cx - 25.0, cy - 50.0, cx + 25.0, cy + 50.0],
        "rotated a quarter turn",
    );
    let top_left = point(*rotated, (0.0, 1.0), PAGE_HEIGHT);
    assert_near(
        [top_left.0, top_left.1, 0.0, 0.0],
        [cx + 25.0, cy - 50.0, 0.0, 0.0],
        "clockwise: the image's top-left corner goes to the top right",
    );

    let flipped = point(drawn[2].1, (0.0, 1.0), PAGE_HEIGHT);
    assert_near(
        [flipped.0, flipped.1, 0.0, 0.0],
        [boxes[2][2], boxes[2][1], 0.0, 0.0],
        "flipped horizontally",
    );
    // A vertical flip turned half round is a horizontal flip.
    let turned = point(drawn[3].1, (0.0, 1.0), PAGE_HEIGHT);
    assert_near(
        [turned.0, turned.1, 0.0, 0.0],
        [boxes[3][2], boxes[3][1], 0.0, 0.0],
        "flipped vertically and turned half round",
    );
}

#[test]
fn anchored_pictures_are_placed_against_each_frame() {
    // Letter 612 × 792; margins left 90, right 72, top 72, bottom 54.
    let (w, h) = (100.0, 50.0);
    let cases: Vec<(&str, String, String, [f64; 2])> = vec![
        (
            "page offsets",
            offset("H", "page", 36.0),
            offset("V", "page", 100.0),
            [36.0, 100.0],
        ),
        (
            "margin right, bottom",
            aligned("H", "margin", "right"),
            aligned("V", "margin", "bottom"),
            [440.0, 688.0],
        ),
        (
            "column centre, top margin centre",
            aligned("H", "column", "center"),
            aligned("V", "topMargin", "center"),
            [265.0, 11.0],
        ),
        (
            "left margin centre, bottom margin top",
            aligned("H", "leftMargin", "center"),
            aligned("V", "bottomMargin", "top"),
            [-5.0, 738.0],
        ),
        (
            "right margin left, page bottom",
            aligned("H", "rightMargin", "left"),
            aligned("V", "page", "bottom"),
            [540.0, 742.0],
        ),
        (
            "inside and outside margins on an odd page",
            aligned("H", "insideMargin", "left"),
            offset("V", "outsideMargin", 2.0),
            [0.0, 740.0],
        ),
        (
            "outside margin, inside alignment on the page",
            offset("H", "outsideMargin", 10.0),
            aligned("V", "page", "inside"),
            [550.0, 0.0],
        ),
        (
            "half the page across",
            r#"<wp:positionH relativeFrom="page"><mc:AlternateContent><mc:Choice Requires="wp14"><wp14:pctPosHOffset>50000</wp14:pctPosHOffset></mc:Choice><mc:Fallback><wp:posOffset>0</wp:posOffset></mc:Fallback></mc:AlternateContent></wp:positionH>"#.to_string(),
            aligned("V", "page", "outside"),
            [306.0, 742.0],
        ),
    ];
    for (what, x, y, [left, top]) in cases {
        let document = body(&para(&anchor(w, h, r#"relativeHeight="1""#, &x, &y))).document();
        let drawn = images(&marks(&painted(&document))[0]);
        assert_eq!(drawn.len(), 1, "{what}");
        assert_near(
            bounds(drawn[0].1, PAGE_HEIGHT),
            [left, top, left + w, top + h],
            what,
        );
    }
}

#[test]
fn anchored_pictures_follow_their_paragraph_line_and_character() {
    let document = body(
        &(para(&text("First paragraph."))
            + &para(
                &(text("Second, ")
                    + &anchor(
                        40.0,
                        20.0,
                        r#"relativeHeight="1""#,
                        &offset("H", "character", 0.0),
                        &offset("V", "paragraph", 30.0),
                    )
                    + &text("anchored.")
                    + &anchor(
                        40.0,
                        20.0,
                        r#"relativeHeight="2""#,
                        &offset("H", "margin", 0.0),
                        &aligned("V", "line", "bottom"),
                    )),
            )),
    )
    .document();
    let lines = lines(&document);
    let second = &lines[1];
    let drawn = images(&marks(&painted(&document))[0]);
    let comma = &second.runs[0];
    let character = comma.origins[comma.text.chars().count() - 1] + 3.0;
    let at = drawn[0].1[4];
    assert!(
        at > comma.origins[0] && at < character + 5.0,
        "{at} {second:?}"
    );
    assert_near(
        bounds(drawn[0].1, PAGE_HEIGHT),
        [at, second.y + 30.0, at + 40.0, second.y + 50.0],
        "the anchor's character, below its paragraph's top",
    );
    let bottom = second.y + second.height;
    assert_near(
        bounds(drawn[1].1, PAGE_HEIGHT),
        [90.0, bottom - 20.0, 130.0, bottom],
        "the margin, on its line's bottom",
    );
}

#[test]
fn an_anchor_is_drawn_with_the_line_that_holds_it() {
    let words = "Many words fill the lines of this paragraph. ".repeat(160);
    let document = body(
        &(para(
            &(text(&words)
                + &anchor(
                    40.0,
                    20.0,
                    r#"relativeHeight="1""#,
                    &offset("H", "margin", 0.0),
                    &offset("V", "line", 0.0),
                )),
        )),
    )
    .document();
    let lines = lines(&document);
    let last = lines.last().unwrap();
    assert!(last.page > 1, "the paragraph crosses a page");
    let marks = marks(&painted(&document));
    let pages: Vec<usize> = marks.iter().map(|page| images(page).len()).collect();
    assert_eq!(pages.iter().sum::<usize>(), 1, "{pages:?}");
    let page = last.page as usize - 1;
    assert_near(
        bounds(images(&marks[page])[0].1, PAGE_HEIGHT),
        [90.0, last.y, 130.0, last.y + 20.0],
        "on the last line",
    );
}

/// `t2p05`, `mp04` (Word for Mac 16.115): the painter draws an object
/// placed from the margin from where the header leaves the body. Eight
/// exact 12 pt header lines from 36 pt end at 132 pt, below the 72 pt
/// margin, so a picture 200 pt below the margin is drawn at 332 pt.
#[test]
fn a_picture_from_the_margin_is_drawn_below_a_long_header() {
    let line = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr><w:r><w:t>Header</w:t></w:r></w:p>"#;
    let picture = anchor(
        20.0,
        20.0,
        r#"relativeHeight="1""#,
        &offset("H", "page", 300.0),
        &offset("V", "margin", 200.0),
    );
    let package = Package {
        body: format!(
            r#"{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&(text("Body") + &picture))
        ),
        stories: vec![("header1.xml", "hdr", line.repeat(8))],
        media: vec![("logo.png", logo())],
    };
    let drawn = images(&marks(&painted(&package.document()))[0]);
    let [(_, ctm, _)] = &drawn[..] else {
        panic!("{drawn:?}")
    };
    assert_near(
        bounds(*ctm, PAGE_HEIGHT),
        [300.0, 332.0, 320.0, 352.0],
        "the body picture",
    );
}

#[test]
fn layers_put_behind_text_under_it_and_order_by_relative_height() {
    let place = |points: f64| (offset("H", "page", points), offset("V", "page", points));
    let picture = |points: f64, attributes: &str| {
        let (x, y) = place(points);
        anchor(20.0, 20.0, attributes, &x, &y)
    };
    let header = para(
        &(picture(1.0, r#"behindDoc="1" relativeHeight="9""#)
            + &text("Header")
            + &picture(2.0, r#"relativeHeight="8""#)),
    );
    let body_content = para(
        &(picture(3.0, r#"relativeHeight="5""#)
            + &picture(4.0, r#"behindDoc="1" relativeHeight="7""#)
            + &text("Body")
            + &picture(5.0, r#"relativeHeight="3""#)
            + &picture(6.0, r#"behindDoc="1" relativeHeight="6""#)),
    );
    let package = Package {
        body: format!(
            r#"{body_content}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#
        ),
        stories: vec![("header1.xml", "hdr", header)],
        media: vec![("logo.png", logo())],
    };
    let marks = &marks(&painted(&package.document()))[0];
    let order: Vec<String> = marks
        .iter()
        .map(|mark| match mark {
            Mark::Image { ctm, .. } => format!("{}", ctm[4]),
            Mark::Text => "text".to_string(),
            Mark::Placeholder(_) => "placeholder".to_string(),
            Mark::Fill => "fill".to_string(),
        })
        .collect();
    assert_eq!(
        order,
        ["1", "text", "2", "6", "4", "text", "5", "3"],
        "the header's layer, then the body's, each behind, text, in front"
    );
}

#[test]
fn a_footnote_picture_reads_its_own_part_s_relationships() {
    let reference = r#"<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="1"/></w:r>"#;
    let note = format!(
        r#"<w:footnote w:id="1"><w:p>{}{}</w:p></w:footnote>"#,
        text("Note "),
        inline_of("rIdF1", 30.0, 15.0, "", "")
    );
    let package = Package {
        body: format!(
            r#"{}<w:sectPr><w:footnoteReference w:type="separator" w:id="-1"/>{SECTION}</w:sectPr>"#,
            para(&(text("Body") + reference))
        ),
        stories: vec![("footnotes.xml", "footnotes", note)],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let txn = Txn::new(&document);
    let main = document.package().main_part_name().to_string();
    let mut notes = Vec::new();
    records_with(
        &txn,
        &main,
        &fonts(),
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record
                && line.story == "footnotes"
            {
                notes.push(line);
            }
            Ok(())
        },
    )
    .unwrap();
    let line = notes.last().expect("the note's line");
    let marks = &marks(&painted(&document))[0];
    let drawn = images(marks);
    assert_eq!(drawn.len(), 1, "{marks:?}");
    assert!(!marks.iter().any(|m| matches!(m, Mark::Placeholder(_))));
    let found = bounds(drawn[0].1, PAGE_HEIGHT);
    let baseline = line.baseline;
    assert_near(
        [found[1], found[3], 0.0, 0.0],
        [baseline - 15.0, baseline, 0.0, 0.0],
        "on the note's baseline",
    );
}

#[test]
fn a_picture_in_a_centred_cell_sits_on_its_line_there() {
    let cell = |props: &str, content: &str| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>{props}</w:tcPr>{content}</w:tc>"#)
    };
    let tall: String = (0..6).map(|i| para(&text(&format!("Line {i}")))).collect();
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#,
        cell("", &tall),
        cell(
            r#"<w:vAlign w:val="center"/>"#,
            &para(&inline(30.0, 15.0, "", ""))
        ),
    );
    let document = body(&(table + &para(&text("After")))).document();
    let lines = lines(&document);
    let picture = lines
        .iter()
        .find(|l| l.text.is_empty() && l.height >= 15.0)
        .expect("the picture's line");
    let first = &lines[0];
    assert!(
        picture.y > first.y + 20.0,
        "centred in its row: {} vs {}",
        picture.y,
        first.y
    );
    let drawn = images(&marks(&painted(&document))[0]);
    assert_eq!(drawn.len(), 1);
    let found = bounds(drawn[0].1, PAGE_HEIGHT);
    let baseline = picture.baseline;
    assert_near(
        found,
        [picture.x, baseline - 15.0, picture.x + 30.0, baseline],
        "on its cell line's baseline",
    );
}

#[test]
fn a_shaded_box_covers_a_behind_text_picture_and_text_covers_the_box() {
    let shaded = r#"<w:pPr><w:pBdr><w:top w:val="single" w:sz="8" w:space="1" w:color="000000"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="DDDDDD"/></w:pPr>"#;
    let behind = anchor(
        20.0,
        20.0,
        r#"behindDoc="1" relativeHeight="1""#,
        &offset("H", "margin", 0.0),
        &offset("V", "paragraph", 0.0),
    );
    let front = anchor(
        20.0,
        20.0,
        r#"relativeHeight="2""#,
        &offset("H", "margin", 40.0),
        &offset("V", "paragraph", 0.0),
    );
    let document = body(&para(&format!("{shaded}{}{behind}{front}", text("Boxed")))).document();
    let order: Vec<&str> = marks(&painted(&document))[0]
        .iter()
        .map(|mark| match mark {
            Mark::Image { .. } => "image",
            Mark::Text => "text",
            Mark::Fill => "fill",
            Mark::Placeholder(_) => "placeholder",
        })
        .collect();
    let first_fill = order.iter().position(|m| *m == "fill").unwrap();
    let text_at = order.iter().position(|m| *m == "text").unwrap();
    assert_eq!(order[0], "image", "behind the box: {order:?}");
    assert!(
        first_fill < text_at,
        "the shading under the text: {order:?}"
    );
    assert_eq!(order.last(), Some(&"image"), "in front of all: {order:?}");
}

#[test]
fn a_paragraph_anchor_follows_its_paragraph_down_a_centred_page() {
    let picture = anchor(
        20.0,
        20.0,
        r#"relativeHeight="1""#,
        &offset("H", "margin", 0.0),
        &offset("V", "paragraph", 10.0),
    );
    let page_picture = anchor(
        20.0,
        20.0,
        r#"relativeHeight="2""#,
        &offset("H", "page", 36.0),
        &offset("V", "page", 36.0),
    );
    let document = Package {
        body: format!(
            r#"{}<w:sectPr>{SECTION}<w:vAlign w:val="center"/></w:sectPr>"#,
            para(&(text("Centred") + &picture + &page_picture))
        ),
        stories: Vec::new(),
        media: vec![("logo.png", logo())],
    }
    .document();
    let line = &lines(&document)[0];
    assert!(line.y > 300.0, "the section centres its text: {}", line.y);
    let drawn = images(&marks(&painted(&document))[0]);
    assert_near(
        bounds(drawn[0].1, PAGE_HEIGHT),
        [90.0, line.y + 10.0, 110.0, line.y + 30.0],
        "below the centred paragraph's top",
    );
    assert_near(
        bounds(drawn[1].1, PAGE_HEIGHT),
        [36.0, 36.0, 56.0, 56.0],
        "the page's own frame",
    );
}

#[test]
fn a_repeated_logo_is_one_xobject() {
    let header = para(
        &(inline(72.0, 24.0, "", "")
            + &anchor(
                144.0,
                48.0,
                r#"relativeHeight="2""#,
                &offset("H", "page", 36.0),
                &offset("V", "page", 18.0),
            )),
    );
    let words = para(&text(&"Words that fill pages. ".repeat(600)));
    let package = Package {
        body: format!(
            r#"{words}{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&inline(50.0, 50.0, "", ""))
        ),
        stories: vec![("header1.xml", "hdr", header)],
        media: vec![("logo.png", logo())],
    };
    let bytes = paint_for_tests(&package.document(), &FontSet::default(), &liberation()).unwrap();
    let pdf = Pdf::parse(&bytes).unwrap();
    let marks = marks(&pdf);
    assert!(marks.len() >= 3, "{} pages", marks.len());
    for page in &marks {
        let names: Vec<String> = images(page).into_iter().map(|(name, ..)| name).collect();
        assert!(
            names.len() >= 2 && names.iter().all(|n| n == "Im1"),
            "{names:?}"
        );
    }
    let images = pdf
        .objects
        .values()
        .filter(|value| {
            matches!(value, Value::Stream(dict, _) if dict.get("Subtype") == Some(&Value::Name("Image".into())))
        })
        .count();
    assert_eq!(images, 2, "the logo and its soft mask, once");
}

#[test]
fn pictures_are_held_to_the_pixel_budgets() {
    let document = body(&(para(&inline(40.0, 20.0, "", "")))).document();
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.limits = PdfLimits::default();
    options.limits.max_image_pixels = 100;
    let err = render(&document, &options).unwrap_err();
    assert_eq!(err.reason(), "max_image_pixels", "{err}");
    assert!(
        err.message().starts_with(
            "the picture word/media/logo.png is 48 × 32 pixels, more than 4 times the 100 a \
             picture may have; shrink it to at most 12 × 8"
        ),
        "{err}"
    );
    assert_eq!(err.details().unwrap().shrink_to, Some([12, 8]));
    options.limits = PdfLimits::default();
    options.limits.max_document_pixels = 100;
    let err = render(&document, &options).unwrap_err();
    assert_eq!(err.reason(), "max_document_pixels", "{err}");
}

#[test]
fn a_picture_over_the_budget_is_reduced_with_a_note_strict_allows() {
    let document = body(&(para(&inline(40.0, 20.0, "", "")))).document();
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    options.limits.max_image_pixels = 400;
    let (bytes, report) = render(&document, &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let [note] = &report.notes[..] else {
        panic!("{:?}", report.notes);
    };
    assert_eq!(note.code, "pdf_image_downsampled");
    assert_eq!(
        note.message,
        "image (1): a picture over the per-image pixel budget is drawn with fewer pixels, the \
         most at its shape the budget allows, at the size and place Word draws it \
         (\"word/media/logo.png: 48 × 32 drawn as 24 × 16\")"
    );
    let pdf = Pdf::parse(&bytes).unwrap();
    let sizes: Vec<(f64, f64)> = pdf
        .objects
        .values()
        .filter_map(|v| v.dict())
        .filter(|d| matches!(pdf.get(d, "Subtype"), Value::Name(n) if n == "Image"))
        .map(|d| {
            let side = |key| pdf.get(d, key).number().unwrap();
            (side("Width"), side("Height"))
        })
        .collect();
    assert_eq!(sizes, [(24.0, 16.0), (24.0, 16.0)], "the logo and its mask");
    let mut redacted = report.clone();
    redacted.redact();
    assert!(!redacted.notes[0].message.contains("logo"));
}

#[test]
fn what_a_picture_cannot_draw_is_a_placeholder_with_a_warning() {
    let mut package = body(
        &(para(&inline_of("rIdM2", 40.0, 20.0, "", ""))
            + &para(&inline_of("rIdM3", 40.0, 20.0, "", ""))
            + &para(&inline_of("rIdM4", 40.0, 20.0, "", ""))
            + &para(&inline_of("rIdM5", 40.0, 20.0, "", ""))
            + &para(&inline_of("rIdMissing", 40.0, 20.0, "", ""))),
    );
    package.media.extend([
        ("scan.tif", b"II*\0rest of a TIFF".to_vec()),
        ("broken.png", b"\x89PNG\r\n\x1A\ntruncated".to_vec()),
        ("animated.gif", read("pdf/images/animated.gif")),
        (
            "drawing.svg",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
        ),
    ]);
    let document = package.document();
    let (pdf, report) = rendered(&document);
    let marks = &marks(&pdf)[0];
    let placeholders = marks
        .iter()
        .filter(|m| matches!(m, Mark::Placeholder(_)))
        .count();
    assert_eq!(placeholders, 4, "{marks:?}");
    assert_eq!(images(marks).len(), 1, "the GIF's first frame");
    let mut warnings: Vec<(&str, &str, usize)> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject, w.count))
        .collect();
    warnings.sort();
    assert_eq!(
        warnings,
        [
            ("pdf_image_animated", "image", 1),
            ("pdf_image_unsupported", "TIFF image", 1),
            ("pdf_image_unsupported", "image", 1),
            ("pdf_image_unsupported", "missing image", 1),
            ("pdf_image_unsupported", "unreadable image", 1),
        ]
    );
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    let only_drawing_finds = body(&para(&inline_of("rIdM2", 40.0, 20.0, "", "")));
    let mut only_drawing_finds = only_drawing_finds;
    only_drawing_finds
        .media
        .push(("animated.gif", read("pdf/images/animated.gif")));
    let document = only_drawing_finds.document();
    assert!(preflight(&document).unwrap().warnings.is_empty());
    let err = render(&document, &options).unwrap_err();
    assert_eq!(err.reason(), "pdf_not_faithful", "{err}");
}

#[test]
fn a_chart_is_drawn_from_its_picture_fallback() {
    let chart = format!(
        r#"<w:r><mc:AlternateContent><mc:Choice xmlns:cx1="http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" Requires="cx1"><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:docPr id="1" name="Chart"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chart xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"/></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:docPr id="2" name="Chart picture"/>{}</wp:inline></w:drawing></mc:Fallback></mc:AlternateContent></w:r>"#,
        pic("rIdM1", 100.0, 50.0, "", "")
    );
    let document = body(&para(&chart)).document();
    let (pdf, report) = rendered(&document);
    let codes: Vec<(&str, &str)> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject))
        .collect();
    assert_eq!(codes, [("pdf_drawing_fallback_used", "chart")]);
    let line = &lines(&document)[0];
    assert_near(
        bounds(images(&marks(&pdf)[0])[0].1, PAGE_HEIGHT),
        [line.x, line.baseline - 50.0, line.x + 100.0, line.baseline],
        "the fallback picture",
    );
}

/// `source` converted into the bundled blank document, its images from
/// `examples/markdown`.
fn convert(source: &str, format: InputFormat) -> Document {
    let mut document = Document::new();
    let images: BTreeMap<String, Vec<u8>> = ["images/chart.png", "images/banner.jpg"]
        .into_iter()
        .map(|name| {
            let path = fixtures().join("../../examples/markdown").join(name);
            (name.to_string(), std::fs::read(path).unwrap())
        })
        .collect();
    let options = MarkdownOptions {
        now: Some(Timestamp::from_utc(2026, 11, 28, 9, 0, 0).unwrap()),
        images,
        ..MarkdownOptions::default()
    };
    insert_source_with(&mut document, source, format, &options, &fonts()).unwrap();
    document
}

#[test]
fn converted_markdown_and_html_pictures_are_drawn_on_their_lines() {
    let markdown = convert(
        "![Revenue](images/chart.png)\n\nA line with ![tiny](images/chart.png) inline.\n\n![Banner](images/banner.jpg)\n",
        InputFormat::Markdown,
    );
    let html = convert(
        r#"<p><img src="images/banner.jpg" alt="Banner"></p><p>Text then <img src="images/chart.png" alt="Chart"></p>"#,
        InputFormat::Html,
    );
    for (name, document, count) in [("markdown", markdown, 3), ("html", html, 2)] {
        let pdf = painted(&document);
        let heights: Vec<f64> = pdf.media_boxes().unwrap().iter().map(|b| b[3]).collect();
        let drawn: Vec<(usize, [f64; 4])> = marks(&pdf)
            .iter()
            .enumerate()
            .flat_map(|(page, marks)| {
                images(marks)
                    .into_iter()
                    .map(move |(_, ctm, _)| (page, ctm))
                    .collect::<Vec<_>>()
            })
            .map(|(page, ctm)| (page, bounds(ctm, heights[page])))
            .collect();
        assert_eq!(drawn.len(), count, "{name}");
        let lines = lines(&document);
        for (page, [left, top, right, bottom]) in drawn {
            let line = lines
                .iter()
                .find(|l| {
                    l.page as usize == page + 1
                        && (l.baseline - bottom).abs() < 0.01
                        && left >= l.x - 0.01
                        && right <= l.x + l.width + 0.01
                })
                .unwrap_or_else(|| panic!("{name}: no line holds {left} {top} {right} {bottom}"));
            assert!(top >= line.y - 0.01, "{name}: {top} above {line:?}");
        }
    }
}

fn open(path: &str) -> Document {
    Document::open_path_with(fixtures().join(path), &Limits::default(), Tolerance::word())
        .unwrap()
        .0
}

/// `source` converted into the template at `path`.
fn into_template(path: &str, source: &str) -> Document {
    let mut document = open(path);
    let options = MarkdownOptions {
        now: Some(Timestamp::from_utc(2026, 11, 28, 9, 0, 0).unwrap()),
        ..MarkdownOptions::default()
    };
    insert_source_with(
        &mut document,
        source,
        InputFormat::Markdown,
        &options,
        &fonts(),
    )
    .unwrap();
    document
}

/// Each page's images, as boxes from the top-left corner.
fn page_images(pdf: &Pdf) -> Vec<Vec<(String, [f64; 4])>> {
    let heights: Vec<f64> = pdf.media_boxes().unwrap().iter().map(|b| b[3]).collect();
    marks(pdf)
        .iter()
        .zip(heights)
        .map(|(marks, height)| {
            images(marks)
                .into_iter()
                .map(|(name, ctm, _)| (name, bounds(ctm, height)))
                .collect()
        })
        .collect()
}

#[test]
fn the_letterhead_draws_its_first_page_logo_where_anchored_and_later_ones_in_the_header() {
    let memo = std::fs::read_to_string(fixtures().join("pdf/sources/memo.md")).unwrap();
    let document = into_template("markdown/templates/v2/letterhead-header-footer.docx", &memo);
    let pdf = painted(&document);
    let pages = page_images(&pdf);
    assert!(pages.len() >= 2, "{} pages", pages.len());
    // The first-page header anchors a 6 × 2 cm logo 1.5 cm from the
    // page's left edge and 1 cm from its top.
    let [(name, first)] = &pages[0][..] else {
        panic!("{:?}", pages[0]);
    };
    assert_near(
        *first,
        [42.52, 28.35, 42.52 + 170.08, 28.35 + 56.69],
        "first page",
    );
    let header = lines_of(&document, "header1");
    for page in &pages[1..] {
        let [(other, at)] = &page[..] else {
            panic!("{page:?}");
        };
        assert_eq!(other, name, "one XObject for both headers' logo");
        let line = header
            .iter()
            .find(|l| (l.baseline - at[3]).abs() < 0.01)
            .unwrap_or_else(|| panic!("no header line under {at:?}"));
        assert_near(
            *at,
            [line.x, line.baseline - 37.8, line.x + 113.39, line.baseline],
            "the header cell's inline logo",
        );
    }
}

/// The lines of story `story` on page 2, as layout records them.
fn lines_of(document: &Document, story: &str) -> Vec<LineRecord> {
    let txn = Txn::new(document);
    let main = document.package().main_part_name().to_string();
    let mut out = Vec::new();
    records_with(
        &txn,
        &main,
        &fonts(),
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record
                && line.story == story
                && line.page == 2
            {
                out.push(line);
            }
            Ok(())
        },
    )
    .unwrap();
    out
}

#[test]
fn the_cover_page_draws_its_logo_centred_on_its_line() {
    let document = open("markdown/templates/v2/cover-page-sections.docx");
    let pages = page_images(&painted(&document));
    let [(_, logo)] = &pages[0][..] else {
        panic!("{pages:?}");
    };
    let line = lines(&document)
        .into_iter()
        .find(|l| l.page == 1 && (l.baseline - logo[3]).abs() < 0.01)
        .unwrap();
    // 8 × 2.67 cm, centred between A4's 2.54 cm margins.
    let left = (595.3 - 226.77) / 2.0;
    assert_near(
        *logo,
        [left, line.baseline - 75.59, left + 226.77, line.baseline],
        "centred on the cover",
    );
    assert!(pages[1..].iter().all(Vec::is_empty), "{pages:?}");
}

#[test]
fn a_title_page_background_covers_the_first_page_behind_its_text() {
    let background = para(&anchor(
        632.0,
        812.0,
        r#"behindDoc="1" relativeHeight="1""#,
        &offset("H", "page", -10.0),
        &offset("V", "page", -10.0),
    ));
    let words = para(&text(&"Words that fill pages. ".repeat(300)));
    let package = Package {
        body: format!(
            r#"{words}<w:sectPr><w:headerReference w:type="first" r:id="rIdS1"/><w:titlePg/>{SECTION}</w:sectPr>"#
        ),
        stories: vec![("header1.xml", "hdr", background)],
        media: vec![("logo.png", logo())],
    };
    let pdf = painted(&package.document());
    let marks = marks(&pdf);
    assert!(marks.len() >= 2);
    assert!(matches!(marks[0][0], Mark::Image { .. }), "{:?}", marks[0]);
    assert_near(
        bounds(images(&marks[0])[0].1, PAGE_HEIGHT),
        [-10.0, -10.0, 622.0, 802.0],
        "past the MediaBox, which clips it",
    );
    assert!(marks[1..].iter().all(|page| images(page).is_empty()));
}

#[test]
fn an_oversized_footer_picture_is_left_out_in_compatibility_mode() {
    // As Word for Mac 16.115 does (`leftovers-f1` i): the logo alone.
    let document = open("markdown/templates/oversized-footer-picture.docx");
    let pages = page_images(&painted(&document));
    let [(_, logo)] = &pages[0][..] else {
        panic!("{:?}", pages[0]);
    };
    assert!(logo[2] < 595.3);
}

#[test]
fn a_header_s_anchors_count_toward_the_content_cap() {
    // 4,000 anchors in one header paragraph, about 200 KB of content a
    // page that compresses to little: ten pages are past 16 times a
    // 100 KB output cap, though the output stays under it.
    let place = (offset("H", "page", 36.0), offset("V", "page", 18.0));
    let one = anchor(10.0, 10.0, r#"relativeHeight="1""#, &place.0, &place.1);
    let header = para(&one.repeat(4_000));
    let words = para(&text(&"Words that fill pages. ".repeat(2_400)));
    let package = Package {
        body: format!(
            r#"{words}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#
        ),
        stories: vec![("header1.xml", "hdr", header)],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.limits.max_output_bytes = 100_000;
    let err = render(&document, &options).unwrap_err();
    assert_eq!(err.reason(), "max_pdf_content_bytes", "{err}");
}

#[test]
fn a_footer_paragraph_anchor_takes_the_footer_paragraph_s_top() {
    // Header and footer both hold a field, so each page lays them out from
    // a copy; the footer's picture must not take the header line's top.
    let field = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let header = para(&(text("Header ") + field));
    let footer = para(
        &(text("Footer ")
            + field
            + &anchor(
                40.0,
                20.0,
                r#"relativeHeight="1""#,
                &offset("H", "page", 300.0),
                &offset("V", "paragraph", 0.0),
            )),
    );
    let words = para(&text(&"Words that fill pages. ".repeat(300)));
    let package = Package {
        body: format!(
            r#"{words}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/><w:footerReference w:type="default" r:id="rIdS2"/>{SECTION}</w:sectPr>"#
        ),
        stories: vec![
            ("header1.xml", "hdr", header),
            ("footer1.xml", "ftr", footer),
        ],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let txn = Txn::new(&document);
    let main = document.package().main_part_name().to_string();
    let mut footers = Vec::new();
    records_with(
        &txn,
        &main,
        &fonts(),
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record
                && line.story.starts_with("footer")
            {
                footers.push(line);
            }
            Ok(())
        },
    )
    .unwrap();
    let marks = marks(&painted(&document));
    assert!(marks.len() >= 2, "{} pages", marks.len());
    for (page, marks) in marks.iter().enumerate() {
        let footer = footers
            .iter()
            .find(|line| line.page as usize == page + 1)
            .unwrap_or_else(|| panic!("no footer line on page {}", page + 1));
        let drawn = images(marks);
        assert_eq!(drawn.len(), 1, "page {}", page + 1);
        assert_near(
            bounds(drawn[0].1, PAGE_HEIGHT),
            [300.0, footer.y, 340.0, footer.y + 20.0],
            "the footer paragraph's top",
        );
    }
}

#[test]
fn a_crop_showing_almost_nothing_draws_nothing_and_fails_nothing() {
    // A share of 1e-12 would stretch the image some 1e14 points wide.
    for crop in [
        r#"<a:srcRect l="99999.9999999"/>"#,
        r#"<a:srcRect l="99999999" r="-99999950"/>"#,
        r#"<a:srcRect t="-1e300"/>"#,
    ] {
        let document = body(&para(&inline(100.0, 60.0, crop, ""))).document();
        let (pdf, _) = rendered(&document);
        let drawn = images(&marks(&pdf)[0]);
        assert!(drawn.len() <= 1, "{crop}: {drawn:?}");
        for (_, ctm, _) in drawn {
            assert!(ctm.iter().all(|v| v.abs() < 1e9), "{crop}: {ctm:?}");
        }
    }
}

#[test]
fn inside_and_outside_follow_the_number_the_page_shows() {
    // The first page shows 2, an even page: its inside is on the right.
    let picture = anchor(
        40.0,
        20.0,
        r#"relativeHeight="1""#,
        &aligned("H", "margin", "inside"),
        &offset("V", "page", 100.0),
    );
    let package = Package {
        body: format!(
            r#"{}<w:sectPr>{SECTION}<w:pgNumType w:start="2"/></w:sectPr>"#,
            para(&(text("Inside.") + &picture))
        ),
        stories: Vec::new(),
        media: vec![("logo.png", logo())],
    };
    let drawn = images(&marks(&painted(&package.document()))[0]);
    // Letter 612 wide, margins left 90 and right 72.
    assert_near(
        bounds(drawn[0].1, PAGE_HEIGHT),
        [500.0, 100.0, 540.0, 120.0],
        "the right margin's edge",
    );
}

#[test]
fn a_package_with_no_styles_part_is_kerned_as_word_kerns_it() {
    let width = |rpr: &str| {
        let run = format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/>{rpr}</w:rPr><w:t>AVAVAVAV</w:t></w:r>"#
        );
        lines(&body(&para(&run)).document())[0].width
    };
    let (default, unkerned) = (width(""), width(r#"<w:kern w:val="0"/>"#));
    assert!(default < unkerned - 1.0, "{default} {unkerned}");
}

/// `w1-tables` and `w8-lines` (Word for Mac 16.115): a picture anchored by
/// its column in a table cell starts at the cell's text, and one taller
/// than a line of exact height is clipped to it.
#[test]
fn pictures_follow_their_cell_and_are_clipped_to_an_exact_line() {
    let anchored = anchor(
        40.0,
        20.0,
        r#"behindDoc="0" relativeHeight="1""#,
        &offset("H", "column", 0.0),
        &offset("V", "paragraph", 0.0),
    );
    let cell = |content: &str| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
    };
    let table = format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#,
        cell(&para(&text("left"))),
        cell(&para(&(anchored + &text("right"))))
    );
    let exact = format!(
        r#"<w:p><w:pPr><w:spacing w:line="280" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
        inline(40.0, 60.0, "", "")
    );
    let document = body(&(table + &exact)).document();
    let (pdf, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let drawn = images(&marks(&pdf)[0]);
    let right = lines(&document)
        .into_iter()
        .find(|line| line.text == "right")
        .unwrap();
    let starts = |x: f64| {
        drawn
            .iter()
            .any(|(_, ctm, _)| (bounds(*ctm, PAGE_HEIGHT)[0] - x).abs() < 0.01)
    };
    assert!(starts(right.x), "{drawn:?}");
    assert!(drawn.iter().any(|(.., clipped)| *clipped), "{drawn:?}");
}

/// Placements and settings Word was measured to treat otherwise.
#[test]
fn unmeasured_cell_placements_and_balanced_widths_are_warned_of() {
    let page = anchor(
        40.0,
        20.0,
        r#"behindDoc="0" relativeHeight="1""#,
        &offset("H", "page", 0.0),
        &offset("V", "paragraph", 0.0),
    );
    let table = format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        para(&(page + &text("cell")))
    );
    let (_, report) = rendered(&body(&table).document());
    let codes: Vec<_> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["pdf_layout_feature_ignored"]);
}

#[test]
fn a_header_s_and_footer_s_wrapping_logos_take_room_from_the_body() {
    // `hw12` and `hw22` (Word for Mac 16.115): the footer's logo, which
    // would reach past the paper's edge, is moved up onto it.
    let wrapped = |height: f64| {
        anchor(
            100.0,
            height,
            r#"relativeHeight="1""#,
            &offset("H", "column", 300.0),
            &offset("V", "paragraph", 0.0),
        )
        .replace("<wp:wrapNone/>", "<wp:wrapTopAndBottom/>")
    };
    let words = para(&text(&"Words that fill pages. ".repeat(300)));
    let package = Package {
        body: format!(
            r#"{words}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/><w:footerReference w:type="default" r:id="rIdS2"/>{SECTION}</w:sectPr>"#
        ),
        stories: vec![
            ("header1.xml", "hdr", para(&wrapped(72.0))),
            (
                "footer1.xml",
                "ftr",
                para(&(text("Footer") + &wrapped(72.0))),
            ),
        ],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let (pdf, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let pages = page_images(&pdf);
    let [(_, header), (_, footer)] = &pages[0][..] else {
        panic!("{:?}", pages[0]);
    };
    assert_near(*header, [390.0, 36.0, 490.0, 108.0], "header");
    assert_near(*footer, [390.0, 720.0, 490.0, 792.0], "footer");
    let body: Vec<f64> = lines(&document)
        .iter()
        .filter(|l| l.page == 1 && l.story == "body")
        .map(|l| l.y)
        .collect();
    assert!((body[0] - 108.0).abs() < 0.01, "{body:?}");
    let last = body.last().unwrap();
    assert!(*last < 720.0 && *last > 690.0, "{body:?}");
}

#[test]
fn a_mode_15_footer_s_line_starts_below_its_logo_which_grows_it_up() {
    // `yq04` (Word for Mac 16.115): the logo stays at its paragraph's top,
    // the footer's line starts below it and its 6 pt distance, and the
    // footer grows up from the footer distance.
    let wrapped = anchor(
        100.0,
        72.0,
        r#"relativeHeight="1""#,
        &offset("H", "column", 300.0),
        &offset("V", "paragraph", 0.0),
    )
    .replace(r#"distT="0" distB="0""#, r#"distT="76200" distB="76200""#)
    .replace("<wp:wrapNone/>", "<wp:wrapTopAndBottom/>");
    let mode_15 = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;
    let package = Package {
        body: format!(
            r#"{}<w:sectPr><w:footerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&text("Words."))
        ),
        stories: vec![
            ("footer1.xml", "ftr", para(&(text("Footer") + &wrapped))),
            ("settings.xml", "settings", mode_15.to_string()),
        ],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let (pdf, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let pages = page_images(&pdf);
    let [(_, footer)] = &pages[0][..] else {
        panic!("{:?}", pages[0]);
    };
    let footer_lines: Vec<(f64, f64)> = lines(&document)
        .iter()
        .filter(|l| l.page == 1 && l.story == "footer1")
        .map(|l| (l.y, l.height))
        .collect();
    let [(line, height)] = footer_lines[..] else {
        panic!("{footer_lines:?}");
    };
    // The line and its 8 pt space after end at the footer distance.
    assert!(
        (line + height + 8.0 - 756.0).abs() < 0.01,
        "{footer_lines:?}"
    );
    assert_near(*footer, [390.0, line - 78.0, 490.0, line - 6.0], "logo");
}

#[test]
fn a_mode_15_header_s_line_starts_below_its_logo_which_stays() {
    // `ha01` (Word for Mac 16.115): the logo stays at its paragraph's top
    // and the header's line starts below it and its 6 pt distance.
    let wrapped = anchor(
        100.0,
        72.0,
        r#"relativeHeight="1""#,
        &offset("H", "column", 300.0),
        &offset("V", "paragraph", 0.0),
    )
    .replace(r#"distT="0" distB="0""#, r#"distT="76200" distB="76200""#)
    .replace("<wp:wrapNone/>", "<wp:wrapTopAndBottom/>");
    let mode_15 = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;
    let package = Package {
        body: format!(
            r#"{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&text("Words."))
        ),
        stories: vec![
            ("header1.xml", "hdr", para(&(text("Header") + &wrapped))),
            ("settings.xml", "settings", mode_15.to_string()),
        ],
        media: vec![("logo.png", logo())],
    };
    let document = package.document();
    let (pdf, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let pages = page_images(&pdf);
    let [(_, header)] = &pages[0][..] else {
        panic!("{:?}", pages[0]);
    };
    assert_near(*header, [390.0, 36.0, 490.0, 108.0], "logo");
    let tops = |story: &str| -> Vec<f64> {
        lines(&document)
            .iter()
            .filter(|l| l.page == 1 && l.story == story)
            .map(|l| l.y)
            .collect()
    };
    assert_eq!(tops("header1"), [114.0]);
    assert!(tops("body")[0] > 114.0, "{:?}", tops("body"));
}

#[test]
fn a_header_s_object_is_moved_onto_the_page_only_when_it_takes_room() {
    // `e02` and `e04` (Word for Mac 16.115): a top-and-bottom object taller
    // than the page is moved to its top; one that does not wrap stays above.
    let drawn = |wrap: &str, height: f64, top: f64| {
        let object = anchor(
            100.0,
            height,
            r#"relativeHeight="1""#,
            &offset("H", "column", 300.0),
            &offset("V", "page", top),
        )
        .replace("<wp:wrapNone/>", wrap);
        let package = Package {
            body: format!(
                r#"{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
                para(&text("Words."))
            ),
            stories: vec![("header1.xml", "hdr", para(&object))],
            media: vec![("logo.png", logo())],
        };
        let (pdf, report) = rendered(&package.document());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        page_images(&pdf)[0][0].1
    };
    let none = drawn("<wp:wrapNone/>", 72.0, -20.0);
    assert_near(none, [390.0, -20.0, 490.0, 52.0], "not wrapped");
    let tall = drawn("<wp:wrapTopAndBottom/>", 900.0, -10.0);
    assert_near(tall, [390.0, 0.0, 490.0, 900.0], "taller than the page");
}

/// A text box anchored on the page at `x`, `y`, `width` × `height` points,
/// with `shape` in its `wps:spPr` and `body` its `wps:bodyPr` attributes
/// and children.
fn text_box(
    x: f64,
    y: f64,
    size: (f64, f64),
    shape: &str,
    body: (&str, &str),
    paras: &str,
) -> String {
    let (cx, cy) = (size.0 * EMU, size.1 * EMU);
    format!(
        r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="2" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>{}{}<wp:extent cx="{cx}" cy="{cy}"/><wp:wrapNone/><wp:docPr id="3" name="Text Box 3"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{shape}</wps:spPr><wps:txbx><w:txbxContent>{paras}</w:txbxContent></wps:txbx><wps:bodyPr {}>{}</wps:bodyPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
        offset("H", "page", x),
        offset("V", "page", y),
        body.0,
        body.1
    )
}

#[test]
fn a_header_s_text_box_is_laid_out_in_its_frame() {
    // `tb1-frame` and `tb2-autofit-layers` (Word for Mac 16.115): the text
    // starts inside the insets and half the outline, a bottom or centre
    // anchor counts the last space after, and `a:spAutoFit` fits the box.
    let outlined = r#"<a:solidFill><a:srgbClr val="D9E2F3"/></a:solidFill><a:ln w="12700"><a:solidFill><a:srgbClr val="1F4E79"/></a:solidFill></a:ln>"#;
    let zero = r#"lIns="0" tIns="0" rIns="0" bIns="0""#;
    let header = para(
        &(text("Header")
            + &text_box(
                300.0,
                20.0,
                (180.0, 60.0),
                outlined,
                ("", ""),
                &(para(&text("Alpha"))
                    + &para(&format!(
                        r#"<w:pPr><w:shd w:val="clear" w:fill="FFFF00"/></w:pPr>{}"#,
                        text("Beta")
                    ))),
            )
            + &text_box(
                300.0,
                120.0,
                (180.0, 10.0),
                "<a:noFill/>",
                (&format!(r#"{zero} anchor="b""#), "<a:spAutoFit/>"),
                &(para(&text("Grows")) + &para(&text("Down"))),
            )
            + &text_box(
                72.0,
                200.0,
                (100.0, 60.0),
                "<a:noFill/>",
                (&format!(r#"{zero} anchor="ctr""#), "<a:noAutofit/>"),
                &para(&text("Centred")),
            )),
    );
    let package = Package {
        body: format!(
            r#"{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&text("Body"))
        ),
        stories: vec![("header1.xml", "hdr", header)],
        media: Vec::new(),
    };
    let document = package.document();
    let found: Vec<(String, f64, f64)> = lines(&document)
        .into_iter()
        .filter(|l| l.story != "body")
        .map(|l| (l.text, l.x, l.y))
        .collect();
    let height = found[2].2 - found[1].2;
    let want = [
        ("Header", 90.0, 36.0),
        ("Alpha", 307.7, 24.1),
        ("Beta", 307.7, 24.1 + height),
        ("Grows", 300.0, 120.0),
        ("Down", 300.0, 120.0 + height),
        ("Centred", 72.0, 230.0 - height / 2.0),
    ];
    assert_eq!(found.len(), want.len(), "{found:?}");
    for ((text, x, y), (want_text, want_x, want_y)) in found.iter().zip(want) {
        assert_eq!(text, want_text);
        assert!(
            (x - want_x).abs() < 0.01 && (y - want_y).abs() < 0.01,
            "{found:?}"
        );
    }
    let (_, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let order: Vec<Mark> = marks(&painted(&document))[0]
        .iter()
        .filter(|m| matches!(m, Mark::Text | Mark::Fill))
        .cloned()
        .collect();
    let mut want = vec![Mark::Text, Mark::Fill, Mark::Fill];
    want.extend(std::iter::repeat_n(Mark::Text, 6));
    assert_eq!(
        order, want,
        "the header's text, then each box over it, its fills under its text"
    );
}

#[test]
fn a_header_s_text_box_shows_each_page_s_number() {
    let page = r#"<w:fldSimple w:instr="PAGE"><w:r><w:t>9</w:t></w:r></w:fldSimple>"#;
    let numbered = text_box(
        300.0,
        20.0,
        (100.0, 30.0),
        "<a:noFill/>",
        ("", ""),
        &para(page),
    );
    let package = Package {
        body: format!(
            r#"{}{}<w:sectPr><w:headerReference w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&text("One")),
            para(r#"<w:r><w:br w:type="page"/></w:r>"#)
        ),
        stories: vec![("header1.xml", "hdr", para(&numbered))],
        media: Vec::new(),
    };
    let shown: Vec<(u32, String)> = lines(&package.document())
        .into_iter()
        .filter(|l| l.story != "body" && !l.text.is_empty())
        .map(|l| (l.page, l.text))
        .collect();
    assert_eq!(shown, [(1, "1".to_string()), (2, "2".to_string())]);
}

/// A document `pages` pages long whose header (`hdr`) or footer (`ftr`)
/// is `content`.
fn furnished(root: &'static str, content: String, pages: usize) -> Document {
    let (name, reference) = match root {
        "hdr" => ("header1.xml", "headerReference"),
        _ => ("footer1.xml", "footerReference"),
    };
    let breaks = para(r#"<w:r><w:br w:type="page"/></w:r>"#).repeat(pages - 1);
    Package {
        body: format!(
            r#"{}{breaks}<w:sectPr><w:{reference} w:type="default" r:id="rIdS1"/>{SECTION}</w:sectPr>"#,
            para(&text("Body"))
        ),
        stories: vec![(name, root, content)],
        media: vec![("logo.png", logo())],
    }
    .document()
}

/// A box with no fill nor insets at the page's `x`, `y`, `width` ×
/// `height` points, holding `paras`.
fn bare_box(x: f64, y: f64, size: (f64, f64), anchor: &str, paras: &str) -> String {
    let zero = format!(r#"lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}""#);
    text_box(x, y, size, "<a:noFill/>", (&zero, "<a:noAutofit/>"), paras)
}

fn strict(document: &Document) -> docrs::Error {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    render(document, &options).unwrap_err()
}

#[test]
fn a_header_s_text_box_counts_the_pages_and_warns_of_an_unplaced_reference() {
    let field = |code: &str, stored: &str| {
        let boxed = format!(
            r#"<w:fldSimple w:instr="{code}">{}</w:fldSimple>"#,
            text(stored)
        );
        para(&bare_box(300.0, 20.0, (100.0, 30.0), "t", &para(&boxed)))
    };
    let counted = furnished("hdr", field("NUMPAGES", "9"), 3);
    let shown: Vec<(u32, String)> = lines(&counted)
        .into_iter()
        .filter(|l| l.story != "body" && !l.text.is_empty())
        .map(|l| (l.page, l.text))
        .collect();
    let want: Vec<(u32, String)> = (1..=3).map(|page| (page, "3".to_string())).collect();
    assert_eq!(shown, want);
    let (_, report) = rendered(&counted);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    let unplaced = furnished("ftr", field("PAGEREF nowhere", "7"), 1);
    let (_, report) = rendered(&unplaced);
    let warnings: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject))
        .collect();
    assert_eq!(warnings, [("pdf_field_cached", "PAGEREF")]);
    assert_eq!(strict(&unplaced).reason(), "pdf_not_faithful");
}

#[test]
fn a_font_only_a_header_s_text_box_uses_must_be_given() {
    let brand = r#"<w:r><w:rPr><w:rFonts w:ascii="Brand Serif" w:hAnsi="Brand Serif"/></w:rPr><w:t>Brand</w:t></w:r>"#;
    let document = furnished(
        "hdr",
        para(&(text("Header") + &bare_box(300.0, 20.0, (100.0, 30.0), "t", &para(brand)))),
        1,
    );
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let refused = render(&document, &options).unwrap_err();
    assert_eq!(refused.reason(), "pdf_font_program_missing");
    assert!(refused.to_string().contains("Brand Serif"), "{refused}");
    let used = docrs::pdf::used_fonts(&document).unwrap();
    assert!(used.iter().any(|f| f.family == "Brand Serif"), "{used:?}");
}

#[test]
fn an_over_full_box_starts_at_its_top_as_word_draws_it() {
    // `tb3-overfull-colour` (Word for Mac 16.115): a centre- or
    // bottom-anchored box whose text, its last space after counted, does
    // not fit starts it at the top inset.
    let six: String = (1..=6).map(|n| para(&text(&format!("Line {n}")))).collect();
    let spaced = para(&format!(
        r#"<w:pPr><w:spacing w:after="200"/></w:pPr>{}"#,
        text("One")
    )) + &para(&format!(
        r#"<w:pPr><w:spacing w:after="200"/></w:pPr>{}"#,
        text("Two")
    ));
    let header = para(
        &(bare_box(72.0, 100.0, (150.0, 30.0), "ctr", &six)
            + &bare_box(300.0, 100.0, (150.0, 30.0), "b", &six)
            + &bare_box(72.0, 250.0, (150.0, 38.0), "ctr", &spaced)
            + &bare_box(300.0, 250.0, (150.0, 38.0), "b", &spaced)),
    );
    let found = lines(&furnished("hdr", header, 1));
    let first = |word: &str, x: f64| {
        found
            .iter()
            .find(|l| l.text == word && (l.x - x).abs() < 0.01)
            .map(|l| l.y)
    };
    assert_eq!(first("Line 1", 72.0), Some(100.0));
    assert_eq!(first("Line 1", 300.0), Some(100.0));
    assert_eq!(first("One", 72.0), Some(250.0));
    assert_eq!(first("One", 300.0), Some(250.0));
}

/// Whether each text object on page 1 draws white, and whether it is
/// clipped.
fn texts(pdf: &Pdf) -> Vec<(bool, bool)> {
    let page = pdf.pages().unwrap()[0];
    let content = pdf.stream_data(pdf.get(page, "Contents")).unwrap();
    let (mut stack, mut clipped, mut white) = (Vec::new(), false, false);
    let mut out = Vec::new();
    for op in tokenize_content(&content).unwrap() {
        let numbers: Vec<f64> = op.operands.iter().filter_map(Value::number).collect();
        match op.operator.as_str() {
            "q" => stack.push((clipped, white)),
            "Q" => (clipped, white) = stack.pop().unwrap(),
            "W" => clipped = true,
            "rg" => white = numbers == [1.0, 1.0, 1.0],
            "Tj" | "TJ" => out.push((white, clipped)),
            _ => {}
        }
    }
    out
}

#[test]
fn automatic_text_on_a_dark_box_fill_is_white_as_word_draws_it() {
    // `tb3-overfull-colour` (Word for Mac 16.115): fill 1F3864.
    let filled = |fill: &str| {
        text_box(
            300.0,
            20.0,
            (150.0, 30.0),
            &format!(r#"<a:solidFill><a:srgbClr val="{fill}"/></a:solidFill>"#),
            ("", ""),
            &para(&text("Boxed")),
        )
    };
    let header = para(&(text("Header") + &filled("1F3864")));
    let (pdf, report) = rendered(&furnished("hdr", header, 1));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(texts(&pdf)[..2], [(false, false), (true, true)]);
    let (pdf, _) = rendered(&furnished("hdr", para(&filled("D9E2F3")), 1));
    assert_eq!(texts(&pdf)[0], (false, true));
}

#[test]
fn a_flipped_text_box_is_skipped() {
    // `tb3-overfull-colour` (Word for Mac 16.115): `flipV` turns the text
    // upside down, which layout does not draw.
    let flipped = bare_box(300.0, 20.0, (100.0, 30.0), "t", &para(&text("Flipped")))
        .replace("<a:xfrm>", r#"<a:xfrm flipV="1">"#);
    let document = furnished("hdr", para(&flipped), 1);
    assert!(!lines(&document).iter().any(|l| l.text == "Flipped"));
    let (_, report) = rendered(&document);
    let codes: Vec<_> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["pdf_text_box_skipped"]);
    assert_eq!(strict(&document).reason(), "pdf_not_faithful");
}

#[test]
fn a_footer_s_text_box_is_drawn_in_its_frame() {
    let footer = para(
        &(text("Footer") + &bare_box(300.0, 740.0, (150.0, 30.0), "t", &para(&text("Boxed")))),
    );
    let document = furnished("ftr", footer, 1);
    let boxed = lines(&document).into_iter().find(|l| l.text == "Boxed");
    assert_eq!(boxed.map(|l| (l.x, l.y)), Some((300.0, 740.0)));
    let (_, report) = rendered(&document);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn a_text_box_clips_its_text_and_picture_and_sits_in_its_layer() {
    // `tb1-frame` and `tb2-autofit-layers` (Word for Mac 16.115): lines
    // past the box's bottom are hidden; a box behind the text is drawn
    // under the header's text, one in front over it.
    let long: String = (1..=4).map(|n| para(&text(&format!("Line {n}")))).collect();
    let pictured = para(&inline(20.0, 10.0, "", ""));
    let behind = bare_box(300.0, 20.0, (150.0, 20.0), "t", &long)
        .replace(r#"behindDoc="0""#, r#"behindDoc="1""#);
    let front = bare_box(72.0, 60.0, (100.0, 40.0), "t", &pictured);
    let header = para(&(text("Header") + &behind + &front));
    let (pdf, report) = rendered(&furnished("hdr", header, 1));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let clips: Vec<bool> = texts(&pdf)
        .into_iter()
        .map(|(_, clipped)| clipped)
        .collect();
    assert_eq!(
        clips,
        [true, true, true, true, false, false],
        "the box's four lines under the header's text, then the body's"
    );
    let drawn = images(&marks(&pdf)[0]);
    let [(_, ctm, clipped)] = &drawn[..] else {
        panic!("{drawn:?}");
    };
    assert!(clipped, "the picture is in the box's clip");
    let [left, top, ..] = bounds(*ctm, PAGE_HEIGHT);
    assert!(
        (left - 72.0).abs() < 0.01 && top > 60.0 && top < 100.0,
        "{ctm:?}"
    );
    let order: String = marks(&pdf)[0]
        .iter()
        .filter_map(|mark| match mark {
            Mark::Text => Some('T'),
            Mark::Image { .. } => Some('I'),
            _ => None,
        })
        .collect();
    assert_eq!(order, "TTTTTIT", "behind box, header, front box, body");
}
