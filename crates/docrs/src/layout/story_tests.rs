//! Headers, footers and their fields per page, and the settled layout.

use super::*;
use crate::layout::fonts::FontKind;
use crate::package::ct;
use crate::txn::RelTarget;
use crate::xml::parse_str;
use crate::{Document, Limits};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Arial 10 pt, single exact 12 pt lines and no spacing.
const PPR: &str = r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="exact"/>"#;
const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="20"/></w:rPr>"#;

pub(super) fn run(text: &str) -> String {
    format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

pub(super) fn field(code: &str, cached: &str) -> String {
    let char = |kind: &str| format!(r#"<w:r>{RPR}<w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    format!(
        r#"{}<w:r>{RPR}<w:instrText xml:space="preserve"> {code} </w:instrText></w:r>{}{}{}"#,
        char("begin"),
        char("separate"),
        run(cached),
        char("end"),
    )
}

pub(super) fn para(content: &str) -> String {
    para_with("", content)
}

pub(super) fn para_with(ppr: &str, content: &str) -> String {
    format!("<w:p><w:pPr>{PPR}{ppr}</w:pPr>{content}</w:p>")
}

pub(super) fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| para(&run(&format!("Line {n}"))))
        .collect()
}

/// Letter paper, 1-inch margins, headers and footers half an inch from
/// the edge: 54 body lines a page.
pub(super) const PAGE: &str = r#"<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#;
pub(super) const LINES_PER_PAGE: usize = 54;

/// A section's properties: `PAGE`, `refs` (`header:default:h1`…) and
/// `extra` (`w:titlePg`, `w:pgNumType`).
pub(super) fn sect(refs: &[&str], extra: &str) -> String {
    let refs: String = refs
        .iter()
        .map(|r| {
            let [kind, which, part] = r.split(':').collect::<Vec<_>>()[..] else {
                panic!("{r}")
            };
            format!(r#"<w:{kind}Reference w:type="{which}" r:id="{{{part}}}"/>"#)
        })
        .collect();
    format!("<w:sectPr>{refs}{PAGE}{extra}</w:sectPr>")
}

/// A section break paragraph ending a section with `sect_pr`.
pub(super) fn break_para(sect_pr: &str) -> String {
    format!("<w:p><w:pPr>{PPR}{sect_pr}</w:pPr></w:p>")
}

/// A white page background (`w:background`).
const BACKGROUND: &str = r#"<w:background w:color="FFFFFF"/>"#;

pub(super) struct Doc<'a> {
    /// The body's content; a leading `BACKGROUND` goes before the body.
    pub body: String,
    /// Part stem (`h1`, `f1`…), its paragraphs. Stems starting with `h`
    /// are headers.
    pub stories: Vec<(&'a str, String)>,
    pub even_and_odd: bool,
}

impl Doc<'_> {
    pub(super) fn with<T>(&self, f: impl FnOnce(&Txn<'_>, &str) -> T) -> T {
        self.with_settings("", f)
    }

    /// With `extra` in the settings part.
    fn with_settings<T>(&self, extra: &str, f: impl FnOnce(&Txn<'_>, &str) -> T) -> T {
        let doc = self.document_with(extra);
        let main = doc.package().main_part_name().to_string();
        f(&Txn::new(&doc), &main)
    }

    pub(super) fn document(&self) -> Document {
        self.document_with("")
    }

    /// With `extra` in the settings part too.
    pub(super) fn document_with(&self, extra: &str) -> Document {
        let mut doc = Document::new();
        let mut txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let mut body = self.body.clone();
        for (stem, paras) in &self.stories {
            let header = stem.starts_with('h');
            let (root, content_type, rel) = if header {
                ("hdr", ct::WML_HEADER, rt::HEADER)
            } else {
                ("ftr", ct::WML_FOOTER, rt::FOOTER)
            };
            let name = format!("word/{stem}.xml");
            let tree =
                parse_str(&format!("<w:{root} xmlns:w=\"{W_NS}\">{paras}</w:{root}>")).unwrap();
            txn.add_xml_part(&name, content_type, tree).unwrap();
            let id = txn.relate_to(&main, rel, RelTarget::Part(&name)).unwrap();
            body = body.replace(&format!("{{{stem}}}"), &id);
        }
        let (background, body) = match body.strip_prefix(BACKGROUND) {
            Some(rest) => (BACKGROUND, rest),
            None => ("", body.as_str()),
        };
        *txn.tree_mut(&main).unwrap() = parse_str(&format!(
            "<w:document xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\">{background}<w:body>{body}</w:body></w:document>"
        ))
        .unwrap();
        let settings = txn.part_related_by(&main, rt::SETTINGS).unwrap().unwrap();
        let even = if self.even_and_odd {
            "<w:evenAndOddHeaders/>"
        } else {
            ""
        };
        *txn.tree_mut(&settings).unwrap() = parse_str(&format!(
            "<w:settings xmlns:w=\"{W_NS}\">{extra}{even}</w:settings>"
        ))
        .unwrap();
        let staged = txn.finish().unwrap();
        doc.commit(staged).unwrap();
        doc
    }

    pub(super) fn settle(&self) -> Result<Settled> {
        self.settle_with("")
    }

    fn settle_with(&self, extra: &str) -> Result<Settled> {
        self.with_settings(extra, |txn, main| {
            settle(txn, main, &FontSet::default(), LayoutTarget::Word).map(|(settled, _)| settled)
        })
    }

    /// Each line: page, story, top, text.
    pub(super) fn lines(&self) -> Vec<(u32, String, f64, String)> {
        self.lines_with("")
    }

    fn lines_with(&self, extra: &str) -> Vec<(u32, String, f64, String)> {
        let mut out = Vec::new();
        self.with_settings(extra, |txn, main| {
            records_with(
                txn,
                main,
                &FontSet::default(),
                |_, _| Ok(()),
                |record| {
                    if let Record::Line(line) = record {
                        out.push((line.page, line.story, line.y, line.text));
                    }
                    Ok(())
                },
            )
        })
        .unwrap();
        out
    }

    /// Each page's lines of `story` (`header`, `footer`), joined.
    pub(super) fn story_text(&self, story: &str) -> Vec<String> {
        let lines = self.lines();
        let pages = lines.iter().map(|l| l.0).max().unwrap_or(0);
        (1..=pages)
            .map(|page| {
                lines
                    .iter()
                    .filter(|l| l.0 == page && l.1.starts_with(story))
                    .map(|l| l.3.as_str())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect()
    }
}

pub(super) fn body(content: String, sect_pr: String) -> String {
    content + &sect_pr
}

#[test]
fn a_footer_shows_page_3_of_12() {
    let footer = para(&format!(
        "{}{}{}{}",
        run("Page "),
        field("PAGE", "1"),
        run(" of "),
        field("NUMPAGES", "1")
    ));
    let doc = Doc {
        body: body(
            lines(11 * LINES_PER_PAGE + 1),
            sect(&["footer:default:f1"], ""),
        ),
        stories: vec![("f1", footer)],
        even_and_odd: false,
    };
    let footers = doc.story_text("footer");
    assert_eq!(footers.len(), 12);
    assert_eq!(footers[2], "Page 3 of 12");
    assert_eq!(footers[11], "Page 12 of 12");
    let settled = doc.settle().unwrap();
    assert_eq!(settled.layout.pages, 12);
    assert_eq!(settled.passes, 2);
    assert!(settled.layout.placed.iter().all(|p| p.page <= 12));
}

/// Page 2's footer lines, by top then left (rounded to 0.01 pt), with the
/// right edge of each, for a footer holding `paras`; and whether layout
/// reports a frame laid out in the flow.
fn footer_lines(paras: String) -> (Vec<(f64, f64, f64, String)>, bool) {
    let doc = Doc {
        body: body(lines(LINES_PER_PAGE + 1), sect(&["footer:default:f1"], "")),
        stories: vec![("f1", paras)],
        even_and_odd: false,
    };
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let mut lines = Vec::new();
    doc.with(|txn, main| {
        records_with(
            txn,
            main,
            &FontSet::default(),
            |_, _| Ok(()),
            |record| {
                if let Record::Line(line) = record
                    && line.page == 2
                    && line.story == "footer1"
                {
                    let right = round(line.x + line.width);
                    lines.push((round(line.y), round(line.x), right, line.text));
                }
                Ok(())
            },
        )
    })
    .unwrap();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let reported = doc
        .settle()
        .unwrap()
        .warnings
        .iter()
        .any(|w| w.code == super::FEATURE_IGNORED && w.subject == "frames");
    (lines, reported)
}

/// A footer frame's paragraph: `attrs` on its `w:framePr`, from the text
/// with no wrap, and `text` then the page number.
fn frame(attrs: &str, text: &str) -> String {
    para_with(
        &format!(r#"<w:framePr w:wrap="none" w:vAnchor="text" {attrs}/>"#),
        &(run(text) + &field("PAGE", "1")),
    )
}

/// The tops and texts of `lines`.
fn tops(lines: &[(f64, f64, f64, String)]) -> Vec<(f64, &str)> {
    lines.iter().map(|(y, _, _, t)| (*y, t.as_str())).collect()
}

/// `ff01` to `ff03`, `fp04`, `fr01` to `fr03`, `fr05` and `fr06` (Word for
/// Mac 16.115): a footer's frame from the text with no wrap takes no room.
/// It is placed its `w:y` below where the paragraph before it ends with its
/// space after, or where the block after it starts; frames in a row with
/// the same `w:framePr` are one. Across the page: `w:x` from the page
/// (ff01), or right-aligned in the margins (fp02).
#[test]
fn a_footer_frame_sits_beside_its_lines() {
    let at_x = |y: u32| {
        frame(
            &format!(r#"w:hAnchor="page" w:x="10241" w:y="{y}""#),
            "Page ",
        )
    };
    let text = para(&run("One")) + &para(&run("Two"));
    // The footer's two lines end at 756 pt.
    let (lines, reported) = footer_lines(at_x(137) + &text);
    assert_eq!(
        tops(&lines),
        [(732.0, "One"), (738.85, "Page 2"), (744.0, "Two")]
    );
    assert_eq!(lines[1].1, 512.05);
    assert!(!reported);
    let (lines, _) = footer_lines(at_x(600) + &text);
    assert_eq!(
        tops(&lines),
        [(732.0, "One"), (744.0, "Two"), (762.0, "Page 2")]
    );
    let (lines, _) = footer_lines(text.clone() + &at_x(0));
    assert_eq!(
        tops(&lines),
        [(732.0, "One"), (744.0, "Two"), (756.0, "Page 2")]
    );
    let (lines, _) = footer_lines(para(&run("One")) + &at_x(0) + &para(&run("Two")));
    assert_eq!(
        tops(&lines),
        [(732.0, "One"), (744.0, "Two"), (744.0, "Page 2")]
    );
    let right = frame(r#"w:hAnchor="margin" w:xAlign="right" w:y="0""#, "Page ");
    let (lines, _) = footer_lines(right + &text);
    let page = lines.iter().find(|l| l.3 == "Page 2").unwrap();
    assert_eq!((page.0, page.2), (732.0, 540.0));
    // Two frames in a row with the same place stack.
    let sheet = frame(r#"w:hAnchor="page" w:x="10241" w:y="137""#, "Sheet ");
    let (lines, _) = footer_lines(at_x(137) + &sheet + &text);
    assert_eq!(
        tops(&lines),
        [
            (732.0, "One"),
            (738.85, "Page 2"),
            (744.0, "Two"),
            (750.85, "Sheet 2")
        ]
    );
    // From a paragraph's last line, and as wide as its text whatever its
    // alignment.
    let two_lines = para(&(run("One") + "<w:r><w:br/></w:r>" + &run("More")));
    let right = para_with(
        r#"<w:framePr w:wrap="none" w:vAnchor="text" w:hAnchor="page" w:x="10241" w:y="0"/><w:jc w:val="right"/>"#,
        &(run("Page ") + &field("PAGE", "1")),
    );
    let (lines, _) = footer_lines(two_lines + &right + &para(&run("Two")));
    assert_eq!(
        tops(&lines),
        [
            (720.0, "One"),
            (732.0, "More"),
            (744.0, "Two"),
            (744.0, "Page 2")
        ]
    );
    assert_eq!(lines[3].1, 512.05);
}

/// `fr05`, `fr07`: a frame after a paragraph with space after is placed
/// below that space, not from the next paragraph's space before; one
/// before a table from the table's top.
#[test]
fn a_footer_frame_is_placed_from_the_paragraph_before_or_the_table_after() {
    let spaced = |before: u32, after: u32, text: &str| {
        para_with(
            &format!(r#"<w:spacing w:before="{before}" w:after="{after}"/>"#),
            &run(text),
        )
    };
    let at_x = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    let (lines, _) = footer_lines(spaced(0, 200, "One") + &at_x + &spaced(240, 0, "Two"));
    // One at 720, 12 pt between them (the larger space), Two at 744.
    assert_eq!(
        tops(&lines),
        [(720.0, "One"), (742.0, "Page 2"), (744.0, "Two")]
    );
    let cell = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        para(&run("Cell"))
    );
    let (lines, reported) = footer_lines(at_x + &cell + &para(&run("Two")));
    let cell_top = lines.iter().find(|l| l.3 == "Cell").unwrap().0;
    let page = lines.iter().find(|l| l.3 == "Page 2").unwrap().0;
    assert_eq!((page, reported), (cell_top, false));
}

/// `fr04`, `fr08`: where Word places a frame first in a footer whose next
/// paragraph has space before, or one with a written width, is not settled:
/// both stay in the flow, the first reported by layout, the second by
/// preflight.
#[test]
fn an_unsettled_footer_frame_stays_in_the_flow() {
    let at_x = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    let spaced = para_with(r#"<w:spacing w:before="240"/>"#, &run("Two"));
    let (lines, reported) = footer_lines(at_x + &spaced);
    // Two keeps the document's 10 pt space after too.
    assert_eq!(
        (tops(&lines), reported),
        (vec![(710.0, "Page 2"), (734.0, "Two")], true)
    );
    let sized = frame(
        r#"w:hAnchor="page" w:x="10241" w:y="0" w:w="2000""#,
        "Page ",
    );
    let (lines, reported) = footer_lines(sized + &para(&run("Two")));
    assert_eq!(
        (tops(&lines), reported),
        (vec![(732.0, "Page 2"), (744.0, "Two")], false)
    );
    for attrs in [r#"w:h="400""#, r#"w:yAlign="top""#] {
        let unsettled = frame(&format!(r#"w:hAnchor="page" w:x="10241" {attrs}"#), "Page ");
        let (lines, reported) = footer_lines(unsettled + &para(&run("Two")));
        assert_eq!(
            (tops(&lines), reported),
            (vec![(732.0, "Page 2"), (744.0, "Two")], false)
        );
    }
}

/// A frame after a table, or beside a frame with another place, stays in
/// the flow and is reported: where Word places it is unmeasured.
#[test]
fn a_footer_frame_after_a_table_or_beside_another_frame_stays_in_the_flow() {
    let a = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    let b = frame(r#"w:hAnchor="page" w:x="2000" w:y="0""#, "Sheet ");
    let cell = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        para(&run("Cell"))
    );
    let texts = |lines: &[(f64, f64, f64, String)]| -> Vec<String> {
        lines.iter().map(|l| l.3.clone()).collect()
    };
    for (footer, want) in [
        (cell + &a, vec!["Cell", "Page 2"]),
        (
            para(&run("One")) + &a + &b + &para(&run("Two")),
            vec!["One", "Page 2", "Sheet 2", "Two"],
        ),
        (
            a.clone() + &b + &para(&run("Two")),
            vec!["Page 2", "Sheet 2", "Two"],
        ),
    ] {
        let (lines, reported) = footer_lines(footer);
        assert_eq!(
            (texts(&lines), reported),
            (want.iter().map(|t| t.to_string()).collect(), true)
        );
        let tops: Vec<f64> = lines.iter().map(|l| l.0).collect();
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= 12.0), "{lines:?}");
    }
}

fn chosen(title_page: bool, even_and_odd: bool) -> Vec<String> {
    let extra = if title_page { "<w:titlePg/>" } else { "" };
    let doc = Doc {
        body: body(
            lines(3 * LINES_PER_PAGE + 1),
            sect(
                &["header:default:h1", "header:first:h2", "header:even:h3"],
                extra,
            ),
        ),
        stories: vec![
            ("h1", para(&run("Default"))),
            ("h2", para(&run("First"))),
            ("h3", para(&run("Even"))),
        ],
        even_and_odd,
    };
    doc.story_text("header")
}

#[test]
fn each_page_shows_its_first_even_or_default_header() {
    assert_eq!(chosen(true, true), ["First", "Even", "Default", "Even"]);
    assert_eq!(
        chosen(true, false),
        ["First", "Default", "Default", "Default"]
    );
    assert_eq!(chosen(false, true), ["Default", "Even", "Default", "Even"]);
    assert_eq!(
        chosen(false, false),
        ["Default", "Default", "Default", "Default"]
    );
}

#[test]
fn a_section_inherits_the_headers_it_does_not_name() {
    let first = sect(&["header:default:h1", "header:first:h2"], "<w:titlePg/>");
    let second = sect(&[], "<w:titlePg/>");
    let third = sect(&["header:default:h3"], "");
    let content = [
        lines(LINES_PER_PAGE + 1),
        break_para(&first),
        lines(LINES_PER_PAGE + 1),
        break_para(&second),
        lines(1),
    ]
    .concat();
    let doc = Doc {
        body: body(content, third),
        stories: vec![
            ("h1", para(&run("One"))),
            ("h2", para(&run("One first"))),
            ("h3", para(&run("Three"))),
        ],
        even_and_odd: false,
    };
    // The second section shows the first's first-page header on its first
    // page; the third, without a title page, its own default.
    assert_eq!(
        doc.story_text("header"),
        ["One first", "One", "One first", "One", "Three"]
    );
}

#[test]
fn a_header_taller_than_the_top_margin_pushes_the_body_down() {
    let top = |header_lines: usize| {
        let doc = Doc {
            body: body(lines(2), sect(&["header:default:h1"], "")),
            stories: vec![("h1", lines(header_lines))],
            even_and_odd: false,
        };
        let lines = doc.lines();
        let body = lines.iter().find(|l| l.1 == "body").unwrap();
        let header: Vec<f64> = lines
            .iter()
            .filter(|l| l.1 == "header1")
            .map(|l| l.2)
            .collect();
        (header, body.2)
    };
    // Header from 36 pt: three lines end at 72, the top margin.
    assert_eq!(top(3), (vec![36.0, 48.0, 60.0], 72.0));
    assert_eq!(top(5).1, 96.0);
}

#[test]
fn a_footer_taller_than_the_bottom_margin_pushes_the_body_up() {
    let doc = Doc {
        body: body(lines(LINES_PER_PAGE), sect(&["footer:default:f1"], "")),
        stories: vec![("f1", lines(5))],
        even_and_odd: false,
    };
    let lines = doc.lines();
    let footer: Vec<f64> = lines
        .iter()
        .filter(|l| l.1 == "footer1")
        .map(|l| l.2)
        .collect();
    // Five lines end 36 pt above the paper's edge, so the body ends at 696
    // and loses two of its 54 lines.
    assert_eq!(footer[..2], [696.0, 708.0]);
    assert_eq!(
        lines.iter().filter(|l| l.0 == 1 && l.1 == "body").count(),
        52
    );
}

/// A 60-line story on paper `height` twips tall: its lines drawn, the
/// body's first and last line tops, and the warnings.
fn oversized(kind: &str, height: &str) -> (Vec<f64>, (f64, f64), Vec<LayoutWarning>) {
    let page = PAGE.replace(r#"w:h="15840""#, &format!(r#"w:h="{height}""#));
    let sect_pr = format!(
        r#"<w:sectPr><w:{kind}Reference w:type="default" r:id="{{s1}}"/>{page}</w:sectPr>"#
    );
    let stem = if kind == "header" { "h1" } else { "f1" };
    let doc = Doc {
        body: body(
            lines(LINES_PER_PAGE),
            sect_pr.replace("{s1}", &format!("{{{stem}}}")),
        ),
        stories: vec![(stem, lines(60))],
        even_and_odd: false,
    };
    let lines = doc.lines();
    let story: Vec<f64> = lines
        .iter()
        .filter(|l| l.0 == 1 && l.1.starts_with(kind))
        .map(|l| l.2)
        .collect();
    let body: Vec<f64> = lines
        .iter()
        .filter(|l| l.0 == 1 && l.1 == "body")
        .map(|l| l.2)
        .collect();
    let warnings = doc.settle().unwrap().warnings;
    (story, (body[0], *body.last().unwrap()), warnings)
}

#[test]
fn a_story_past_half_the_page_is_clipped_and_warned() {
    // Word for Mac draws a header's lines while their top is less than half
    // the page less 10 pt below the header distance (36 pt here): on Letter
    // (792 pt) tops up to 384 of 386, 33 lines; on A4 (841.9 pt) up to 408
    // of 410.95, 35 lines. The body starts below the last.
    let (header, body, warnings) = oversized("header", "15840");
    assert_eq!(
        (header.len(), header[32], body.0),
        (33, 36.0 + 384.0, 432.0)
    );
    assert_eq!(
        warnings[0],
        LayoutWarning {
            code: furniture::STORY_OVERFLOW,
            subject: "header",
            story: StoryId::Header(1),
            page: Some(1),
        }
    );
    let (header, body, _) = oversized("header", "16838");
    assert_eq!((header.len(), body.0), (35, 456.0));
    // A footer keeps its first lines the same way, measured from its top,
    // and ends 36 pt above the paper's edge.
    let (footer, body, warnings) = oversized("footer", "15840");
    assert_eq!(
        (footer.len(), footer[0], body.1),
        (33, 792.0 - 36.0 - 396.0, 348.0)
    );
    assert_eq!(warnings[0].story, StoryId::Footer(1));
    let (footer, _, _) = oversized("footer", "16838");
    assert_eq!(footer.len(), 35);
}

/// `leftovers-f1` to `f3` and `pr124` (Word for Mac 16.115): below
/// compatibility mode 15, a story ends before a picture line reaching past
/// half the page (396 points here), and the picture takes no room.
#[test]
fn a_story_ends_before_a_picture_past_half_the_page() {
    let picture = |points: u32| {
        format!(
            r#"<w:p><w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="2540000" cy="{}"/></wp:inline></w:drawing></w:r></w:p>"#,
            points * 12700
        )
    };
    let footer = |middle: String| {
        let doc = Doc {
            body: body(lines(LINES_PER_PAGE), sect(&["footer:default:f1"], "")),
            stories: vec![("f1", para(&run("S1")) + &middle)],
            even_and_odd: false,
        };
        let lines = doc.lines();
        let drawn: Vec<(String, f64)> = lines
            .iter()
            .filter(|l| l.0 == 1 && l.1 == "footer1" && !l.3.is_empty())
            .map(|l| (l.3.clone(), l.2))
            .collect();
        let body = lines.iter().filter(|l| l.0 == 1 && l.1 == "body").count();
        (drawn, body, doc.settle().unwrap().warnings.len())
    };
    // S1 ends 36 points above the paper's edge and the body keeps its page,
    // as Word lays it out: no warning.
    let (drawn, body_lines, warnings) = footer(picture(400) + &para(&run("S3")));
    assert_eq!(drawn, [("S1".to_string(), 744.0)]);
    assert_eq!((body_lines, warnings), (LINES_PER_PAGE, 0));
    // The line ends 392 points down: kept, though past the text's 386.
    let (_, body_lines, warnings) = footer(picture(380));
    assert!(body_lines < LINES_PER_PAGE);
    assert_eq!(warnings, 0);
    // In a table it is unmeasured.
    let cell = format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", picture(400));
    assert_ne!(footer(cell).2, 0);
}

/// Each page's body lines' tops, with `margins` in place of `PAGE`'s
/// `w:pgMar` attributes and `extra` in the section's properties.
fn body_tops(
    margins: &str,
    refs: &[&str],
    extra: &str,
    stories: Vec<(&'static str, String)>,
) -> Vec<Vec<f64>> {
    let page = PAGE.replace(
        r#"w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720""#,
        &format!(r#"w:right="1440" w:left="1440" {margins}"#),
    );
    let sect_pr = sect(refs, extra).replace(PAGE, &page);
    let doc = Doc {
        body: body(lines(2 * LINES_PER_PAGE), sect_pr),
        stories,
        even_and_odd: false,
    };
    let lines = doc.lines();
    let pages = lines.iter().map(|l| l.0).max().unwrap_or(0);
    (1..=pages)
        .map(|page| {
            lines
                .iter()
                .filter(|l| l.0 == page && l.1 == "body")
                .map(|l| l.2)
                .collect()
        })
        .collect()
}

/// `hm01` to `hm10` (Word for Mac 16.115, compatibility modes 12, 14 and
/// 15): a negative top or bottom margin is exact. The body keeps its
/// absolute value however tall the header or footer, and without one.
#[test]
fn a_negative_margin_is_exact() {
    let six = || lines(6);
    let stories = || vec![("h1", six()), ("f1", six())];
    let refs = ["header:default:h1", "footer:default:f1"];
    let exact = r#"w:top="-1440" w:bottom="-1440" w:header="720" w:footer="720""#;
    let pages = body_tops(exact, &refs, "", stories());
    assert_eq!((pages[0][0], pages[0].len()), (72.0, LINES_PER_PAGE));
    let pages = body_tops(exact, &[], "", Vec::new());
    assert_eq!((pages[0][0], pages[0].len()), (72.0, LINES_PER_PAGE));
    // A positive margin gives way to the six lines: 36 + 72 down to 108,
    // and up from 792 - 36 - 72 = 684.
    let pushed = r#"w:top="1440" w:bottom="1440" w:header="720" w:footer="720""#;
    let pages = body_tops(pushed, &refs, "", stories());
    assert_eq!((pages[0][0], pages[0].len()), (108.0, 48));
}

/// `nq03` (Word for Mac 16.115): under an exact top margin an object placed
/// from the margin is placed from it, not from below a header that runs
/// past it; `layout --stories` reports the margins as `w:pgMar` gives them.
#[test]
fn an_exact_top_margin_places_objects_from_the_margin() {
    let logo = floating("wrapNone", "margin", 0.0, 300.0, 100.0);
    let record = |margins: &str| {
        let page = PAGE.replace(
            r#"w:top="1440" w:right="1440" w:bottom="1440""#,
            &format!(r#"w:right="1440" {margins}"#),
        );
        let doc = Doc {
            body: body(
                lines(10),
                sect(&["header:default:h1"], "").replace(PAGE, &page),
            ),
            stories: vec![("h1", lines(6) + &para(&logo))],
            even_and_odd: false,
        };
        page_records_of(&doc).remove(0)
    };
    let exact = record(r#"w:top="-1440" w:bottom="-1440""#);
    assert_eq!((exact.margins.top, exact.margins.bottom), (-72.0, -72.0));
    assert_eq!(exact.objects[0].y, 72.0);
    // A positive top margin: from below the header's seven lines, 36 + 84.
    let pushed = record(r#"w:top="1440" w:bottom="1440""#);
    assert_eq!((pushed.margins.top, pushed.objects[0].y), (72.0, 120.0));
}

/// `hm11` to `hm16` (Word for Mac 16.115, modes 12, 14 and 15): with no
/// header (footer) the body starts (ends) at the top (bottom) margin,
/// even where the header (footer) distance is past it. An empty header
/// still pushes it.
#[test]
fn with_no_header_or_footer_the_body_reaches_the_margins() {
    let near = r#"w:top="567" w:bottom="567" w:header="720" w:footer="720""#;
    // 28.35 down to 763.65: 61 lines, where the distances would leave 60.
    let pages = body_tops(near, &[], "", Vec::new());
    assert_eq!((pages[0][0], pages[0].len()), (28.35, 61));
    let empty = vec![("h1", para(""))];
    let pages = body_tops(near, &["header:default:h1"], "", empty);
    assert_eq!((pages[0][0], pages[0].len()), (48.0, 59));
    // A first page with no header of its own shows none.
    let header = vec![("h1", para(&run("Header")))];
    let pages = body_tops(near, &["header:default:h1"], "<w:titlePg/>", header);
    assert_eq!((pages[0][0], pages[1][0]), (28.35, 48.0));
}

/// Styles whose header and footer styles Word finds by name, not id, and
/// a style with the id `Header` (`Footer`) Word passes over (`bq07`,
/// `bq08`).
const NAMED_STYLES: &str = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Kopfzeile"><w:name w:val="header"/><w:rPr><w:sz w:val="48"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Fusszeile"><w:name w:val="footer"/><w:rPr><w:sz w:val="72"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Header"><w:name w:val="Custom header"/><w:rPr><w:sz w:val="8"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="Custom footer"/><w:rPr><w:sz w:val="8"/></w:rPr></w:style>"#;

/// Each body line's page and top, with `NAMED_STYLES` in the styles part.
fn named_style_body(doc: &Doc<'_>) -> Vec<(u32, f64)> {
    styled_body(doc, NAMED_STYLES)
}

/// Each body line's page and top, with `styles` in the styles part.
fn styled_body(doc: &Doc<'_>, styles: &str) -> Vec<(u32, f64)> {
    styled_lines(doc, styles, "")
        .into_iter()
        .map(|(page, _, y)| (page, y))
        .collect()
}

/// Each body line's page, left and top, with `styles` in the styles part
/// and `settings` in the settings part.
fn styled_lines(doc: &Doc<'_>, styles: &str, settings: &str) -> Vec<(u32, f64, f64)> {
    let document = doc.document_with(settings);
    let mut txn = Txn::new(&document);
    let main = document.package().main_part_name().to_string();
    let part = txn.part_related_by(&main, rt::STYLES).unwrap().unwrap();
    *txn.tree_mut(&part).unwrap() =
        parse_str(&format!("<w:styles xmlns:w=\"{W_NS}\">{styles}</w:styles>")).unwrap();
    let mut out = Vec::new();
    records_with(
        &txn,
        &main,
        &FontSet::default(),
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record
                && line.story == "body"
            {
                out.push((line.page, line.x, line.y));
            }
            Ok(())
        },
    )
    .unwrap();
    out
}

/// `hm45` to `hm57` and `bq01` to `bq09` (Word for Mac 16.115, modes 12 to
/// 15): with a page background, a header the first section names ends
/// with an empty paragraph more, a later section's does not; a page with no
/// header shows an empty paragraph in the style named `header` and that
/// one, and a page with no footer one in the style named `footer`. Each
/// case lays out as the same document without a background but with those
/// paragraphs written out. The footer distance is past the bottom margin
/// (28.35 pt), so the footer's height moves the body.
#[test]
fn a_page_background_adds_empty_header_and_footer_paragraphs() {
    let page = PAGE.replace(r#"w:bottom="1440""#, r#"w:bottom="567""#);
    let section = |refs: &[&str]| sect(refs, "").replace(PAGE, &page);
    let laid_out = |background: bool, content: String, stories: Vec<(&'static str, String)>| {
        let body = if background {
            BACKGROUND.to_string() + &content
        } else {
            content
        };
        named_style_body(&Doc {
            body,
            stories,
            even_and_odd: false,
        })
    };
    let one = |background: bool, refs: &[&str], stories| {
        laid_out(
            background,
            body(lines(2 * LINES_PER_PAGE), section(refs)),
            stories,
        )
    };
    let empty = |style: &str| format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr></w:p>"#);
    let both = ["header:default:h1", "footer:default:f1"];
    let blank_header = || ("h1", empty("Kopfzeile") + "<w:p/>");
    let blank_footer = || ("f1", empty("Fusszeile"));
    assert_eq!(
        one(true, &[], Vec::new()),
        one(false, &both, vec![blank_header(), blank_footer()])
    );
    assert_ne!(one(true, &[], Vec::new()), one(false, &[], Vec::new()));
    let header = para(&run("Header"));
    assert_eq!(
        one(true, &both[..1], vec![("h1", header.clone())]),
        one(
            false,
            &both,
            vec![("h1", header.clone() + "<w:p/>"), blank_footer()]
        )
    );
    // A footer of its own gains nothing.
    let footer = para(&run("Footer"));
    assert_eq!(
        one(true, &both[1..], vec![("f1", footer.clone())]),
        one(false, &both, vec![blank_header(), ("f1", footer)])
    );
    // A later section's own header gains nothing (`bq02`).
    let two = |background: bool, first: &[&str], stories| {
        let content = lines(LINES_PER_PAGE)
            + &break_para(&section(first))
            + &lines(LINES_PER_PAGE)
            + &section(&["header:default:h2", "footer:default:f1"]);
        laid_out(background, content, stories)
    };
    let later = ("h2", header);
    assert_eq!(
        two(true, &[], vec![later.clone(), blank_footer()]),
        two(false, &both, vec![blank_header(), later, blank_footer()])
    );
}

#[test]
fn an_oversized_header_and_footer_leave_the_body_its_least_height() {
    let sect_pr = format!(
        r#"<w:sectPr><w:headerReference w:type="default" r:id="{{h1}}"/><w:footerReference w:type="default" r:id="{{f1}}"/>{PAGE}</w:sectPr>"#
    );
    let doc = Doc {
        body: body(lines(10), sect_pr),
        stories: vec![("h1", lines(60)), ("f1", lines(60))],
        even_and_odd: false,
    };
    let lines = doc.lines();
    let on = |story: &str| -> Vec<f64> {
        lines
            .iter()
            .filter(|l| l.0 == 1 && l.1 == story)
            .map(|l| l.2)
            .collect()
    };
    // The header takes its 33 lines down to 432 pt. The footer, ending
    // 36 pt above the edge, keeps 36 pt of body above it: 288 pt, 24 lines.
    let (header, footer, body) = (on("header1"), on("footer1"), on("body"));
    assert_eq!(header.len(), 33);
    assert_eq!((footer.len(), footer[0]), (24, 468.0));
    assert_eq!(body, [432.0, 444.0, 456.0]);
    let warnings = doc.settle().unwrap().warnings;
    assert!(
        warnings
            .iter()
            .any(|w| w.story == StoryId::Footer(1) && w.page == Some(1))
    );
}

/// A 100 × 72 pt object anchored `v` (`wp:positionV`'s content and frame)
/// 6 pt from text, wrapped by `wrap`, `x` pt from the column's left, `width`
/// wide.
fn floating(wrap: &str, from: &str, v: f64, x: f64, width: f64) -> String {
    let emu = |points: f64| (points * 12_700.0) as i64;
    format!(
        r#"<w:r><w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="76200" distB="76200" distL="0" distR="0" simplePos="0" behindDoc="0" relativeHeight="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="{from}"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent cx="{}" cy="914400"/><wp:{wrap}/><wp:docPr id="1" name="Logo"/></wp:anchor></w:drawing></w:r>"#,
        emu(x),
        emu(v),
        emu(width),
    )
}

/// Page 1's body: its first line's top and its line count, and whether
/// text wrap is reported.
fn wrapped_body(refs: &[&str], stories: Vec<(&'static str, String)>) -> (f64, usize, bool) {
    let doc = Doc {
        body: body(lines(2 * LINES_PER_PAGE), sect(refs, "")),
        stories,
        even_and_odd: false,
    };
    let lines = doc.lines();
    let body: Vec<f64> = lines
        .iter()
        .filter(|l| l.0 == 1 && l.1 == "body")
        .map(|l| l.2)
        .collect();
    let warned = doc
        .settle()
        .unwrap()
        .warnings
        .iter()
        .any(|w| w.code == super::WRAP_IGNORED);
    (body[0], body.len(), warned)
}

/// `hw01` to `hw17` (Word for Mac 16.115, compatibility mode 14): a
/// header's top-and-bottom object keeps the body below it and its distance
/// from text, from wherever it is anchored; a square one too when it spans
/// the column, and lines run beside one that does not (`bw01`). One across
/// the body's middle is reported.
#[test]
fn a_header_s_wrapping_object_starts_the_body_below_it() {
    let header = |object: String| {
        let stories = vec![("h1", para(&run("Header")) + &para(&object))];
        wrapped_body(&["header:default:h1"], stories)
    };
    let lines = |top: f64| ((720.0 - top) / 12.0).floor() as usize;
    // The logo's paragraph starts below the header's first line, 48 pt down.
    for (object, top) in [
        (
            floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0),
            126.0,
        ),
        (
            floating("wrapTopAndBottom", "page", 40.0, 300.0, 100.0),
            118.0,
        ),
        (
            floating("wrapTopAndBottom", "margin", 0.0, 300.0, 100.0),
            150.0,
        ),
        (
            floating(
                "wrapSquare wrapText=\"bothSides\"",
                "page",
                40.0,
                -72.0,
                612.0,
            ),
            118.0,
        ),
    ] {
        assert_eq!(header(object), (top, lines(top), false));
    }
    let none = floating("wrapNone", "paragraph", 0.0, 300.0, 100.0);
    assert_eq!(header(none), (72.0, LINES_PER_PAGE, false));
    let beside = floating(
        "wrapSquare wrapText=\"bothSides\"",
        "page",
        40.0,
        300.0,
        100.0,
    );
    assert_eq!(header(beside), (72.0, LINES_PER_PAGE, false));
    let unmodelled = floating("wrapTopAndBottom", "page", 400.0, 300.0, 100.0);
    assert_eq!(header(unmodelled), (72.0, LINES_PER_PAGE, true));
}

const MODE_15: &str = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;

/// Page 1's header line tops and body top, and whether text wrap is
/// reported, in compatibility mode 15.
fn mode_15_header(header: String) -> (Vec<f64>, f64, bool) {
    header_page(header, MODE_15)
}

/// Page 1's header line tops and body top, and whether text wrap is
/// reported, with `settings`.
fn header_page(header: String, settings: &str) -> (Vec<f64>, f64, bool) {
    let doc = Doc {
        body: body(lines(2 * LINES_PER_PAGE), sect(&["header:default:h1"], "")),
        stories: vec![("h1", header)],
        even_and_odd: false,
    };
    let lines = doc.lines_with(settings);
    let on_page_1 = |story: &str| {
        lines
            .iter()
            .filter(|l| l.0 == 1 && l.1 == story)
            .map(|l| l.2)
            .collect::<Vec<_>>()
    };
    let warned = doc
        .settle_with(settings)
        .unwrap()
        .warnings
        .iter()
        .any(|w| w.code == super::WRAP_IGNORED);
    (on_page_1("header1"), on_page_1("body")[0], warned)
}

/// `ha01` to `ha21` (Word for Mac 16.115): from compatibility mode 15 a
/// header's line that a band crosses starts at its bottom, the lines after
/// it follow and the body starts below them. Below mode 15 the line stays
/// under the band (`a_header_s_wrapping_object_starts_the_body_below_it`).
#[test]
fn a_mode_15_header_s_lines_start_below_its_band() {
    let anchored = |v: f64| {
        para(&(run("Header") + &floating("wrapTopAndBottom", "paragraph", v, 300.0, 100.0)))
    };
    // The band runs from 6 pt above the logo to 6 pt below it.
    assert_eq!(mode_15_header(anchored(0.0)), (vec![114.0], 126.0, false));
    assert_eq!(mode_15_header(anchored(6.0)), (vec![120.0], 132.0, false));
    let from_page = floating("wrapTopAndBottom", "page", 30.0, 300.0, 100.0);
    let two = para(&run("One")) + &para(&(run("Two") + &from_page));
    assert_eq!(mode_15_header(two), (vec![108.0, 120.0], 132.0, false));
    let spanning = floating(
        "wrapSquare wrapText=\"bothSides\"",
        "paragraph",
        0.0,
        -72.0,
        612.0,
    );
    assert_eq!(
        mode_15_header(para(&(run("Header") + &spanning))),
        (vec![114.0], 126.0, false)
    );
}

/// `hm02`, `hm04`, `ee05` and `xe04` (Word for Mac 16.115): an object's
/// effect extent keeps header text out too. A 5 pt one below a top-and-bottom
/// or a spanning square picture moves the header line and the body 5 pt
/// down, one above it reaches the line before, and one on the right makes a
/// square picture span the column.
#[test]
fn a_header_object_s_effect_extent_widens_its_band() {
    let effect = |object: String| {
        object.replace(
            r#"cy="914400"/>"#,
            r#"cy="914400"/><wp:effectExtent l="0" t="0" r="0" b="63500"/>"#,
        )
    };
    let tb = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    assert_eq!(
        mode_15_header(para(&(run("Header") + &effect(tb)))),
        (vec![119.0], 131.0, false)
    );
    let spanning = floating(
        "wrapSquare wrapText=\"bothSides\"",
        "paragraph",
        0.0,
        -72.0,
        612.0,
    );
    assert_eq!(
        mode_15_header(para(&(run("Header") + &effect(spanning)))),
        (vec![119.0], 131.0, false)
    );
    // The band, from 6 pt above the picture at 55 pt, clears line One
    // (36 to 48 pt) but for the 5 pt effect extent above the picture.
    let from_page = floating("wrapTopAndBottom", "page", 55.0, 300.0, 100.0).replace(
        r#"cy="914400"/>"#,
        r#"cy="914400"/><wp:effectExtent l="0" t="63500" r="0" b="0"/>"#,
    );
    let two = para(&run("One")) + &para(&(run("Two") + &from_page));
    assert_eq!(mode_15_header(two), (vec![133.0, 145.0], 157.0, false));
    // `tq04`, `yq02`: from mode 15 a picture 10 pt above the page stays
    // there, from its paragraph or the page, so its band ends at 68 pt.
    // `yq01`: below mode 15 it is moved onto the page and its band ends at
    // 78 pt, where the body starts under the header line it leaves.
    let spanning_at = |from: &str, v: f64| {
        para(
            &(run("Header")
                + &floating("wrapSquare wrapText=\"bothSides\"", from, v, -72.0, 612.0)),
        )
    };
    let above = spanning_at("paragraph", -46.0);
    assert_eq!(mode_15_header(above.clone()), (vec![68.0], 80.0, false));
    assert_eq!(
        mode_15_header(spanning_at("page", -10.0)),
        (vec![68.0], 80.0, false)
    );
    assert_eq!(header_page(above, ""), (vec![36.0], 78.0, false));
    let short = floating(
        "wrapSquare wrapText=\"bothSides\"",
        "paragraph",
        0.0,
        0.0,
        460.0,
    );
    // Without it, 8 pt are left beside the picture, where no body word
    // fits: the body starts below it (`rv06`).
    assert_eq!(
        mode_15_header(para(&(run("Header") + &short))),
        (vec![36.0], 114.0, true)
    );
    let reaching = short.replace(
        r#"cy="914400"/>"#,
        r#"cy="914400"/><wp:effectExtent l="0" t="0" r="101600" b="0"/>"#,
    );
    assert_eq!(
        mode_15_header(para(&(run("Header") + &reaching))),
        (vec![114.0], 126.0, false)
    );
}

/// `ee10` (Word for Mac 16.115): a footer object's effect extent above it
/// ends the body that much higher.
#[test]
fn a_footer_object_s_effect_extent_ends_the_body_higher() {
    // The logo moved up to 720 pt as in `hw12`, its effect extent 12 pt
    // above it and its distance from text 6 pt above that.
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0).replace(
        r#"cy="914400"/>"#,
        r#"cy="914400"/><wp:effectExtent l="0" t="152400" r="0" b="0"/>"#,
    );
    let stories = vec![("f1", para(&(run("Footer") + &logo)))];
    assert_eq!(
        wrapped_body(&["footer:default:f1"], stories),
        (72.0, ((702.0 - 72.0) / 12.0) as usize, false)
    );
}

/// A 612 × 153 pt picture across the page from 36 pt above its paragraph,
/// 9 pt from text beside it, behind the text and wrapped by `wrap`
/// (`hc01`).
fn header_picture(wrap: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="114300" distR="114300" simplePos="0" behindDoc="1" relativeHeight="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>-914400</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>-457200</wp:posOffset></wp:positionV><wp:extent cx="7772400" cy="1943100"/>{wrap}<wp:docPr id="1" name="Logo"/></wp:anchor></w:drawing></w:r>"#
    )
}

/// A tight wrap around the polygon through `points`, in 21,600ths of the
/// extent.
fn tight(points: &[(u32, u32)]) -> String {
    let point = |name: &str, (x, y): (u32, u32)| format!(r#"<wp:{name} x="{x}" y="{y}"/>"#);
    let path: String = points[1..]
        .iter()
        .chain(&points[..1])
        .map(|&p| point("lineTo", p))
        .collect();
    format!(
        r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="1">{}{path}</wp:wrapPolygon></wp:wrapTight>"#,
        point("start", points[0])
    )
}

/// A band of the polygon from `top` to `bottom` across the picture.
fn rows(top: u32, bottom: u32) -> Vec<(u32, u32)> {
    vec![(0, top), (0, bottom), (21_600, bottom), (21_600, top)]
}

/// The picture's paragraph, `before` twips below the header distance, and
/// an empty one.
fn contour_header(before: u32, wrap: &str) -> String {
    let spacing =
        format!(r#"<w:spacing w:before="{before}" w:after="0" w:line="240" w:lineRule="exact"/>"#);
    format!(
        "<w:p><w:pPr>{spacing}</w:pPr>{}</w:p>",
        header_picture(wrap)
    ) + &para("")
}

/// `hc01`, `hc04`, `hcp07`, `hcp08` (Word for Mac 16.115, mode 15): a
/// header's line inside a contour moves down by its own height and space
/// before until it clears it, wherever that leaves it. The picture is
/// placed from above the paragraph's space before.
#[test]
fn a_mode_15_header_s_line_steps_past_a_contour() {
    let full = tight(&rows(0, 21_600));
    // The picture is 0-153 pt down; the 26 pt step from 36 clears it at 166.
    assert_eq!(
        mode_15_header(contour_header(280, &full)),
        (vec![180.0, 192.0], 204.0, false)
    );
    // The top 40% ends at 61.2: one step.
    let top_band = tight(&rows(0, 8_640));
    assert_eq!(
        mode_15_header(contour_header(280, &top_band)),
        (vec![76.0, 88.0], 100.0, false)
    );
    // Without space before the line steps 12 pt at a time, to 156.
    assert_eq!(
        mode_15_header(contour_header(0, &full)),
        (vec![156.0, 168.0], 180.0, false)
    );
    // Without a polygon the extent is the contour.
    let no_polygon = r#"<wp:wrapTight wrapText="bothSides"/>"#;
    assert_eq!(
        mode_15_header(contour_header(280, no_polygon)),
        (vec![180.0, 192.0], 204.0, false)
    );
}

/// `hcp11`: a later line the contour crosses (52-58 pt down) steps by its
/// own height to 60, not to the contour's bottom.
#[test]
fn a_mode_15_header_s_later_line_steps_past_a_contour() {
    let band = tight(&rows(7_341, 8_188));
    assert_eq!(
        mode_15_header(contour_header(0, &band)),
        (vec![36.0, 60.0], 72.0, false)
    );
}

/// `hcp01`, `hcp06` (mode 12): the header's lines stay inside the contour
/// and the body's first line steps down by its own height until it clears
/// it. `hcp04`: a square picture's band starts above its paragraph's space
/// before.
#[test]
fn below_mode_15_the_body_s_first_line_steps_past_a_header_s_contour() {
    let full = tight(&rows(0, 21_600));
    // The header ends at 62; 62 + 8 × 12 clears 153.
    assert_eq!(
        header_page(contour_header(280, &full), ""),
        (vec![50.0, 62.0], 158.0, false)
    );
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    assert_eq!(
        header_page(contour_header(280, square), ""),
        (vec![50.0, 62.0], 153.0, false)
    );
}

/// `tt01`, `tt07`: the body's first line steps by its single height, not
/// the extra multiple spacing adds.
#[test]
fn the_body_s_first_line_steps_by_its_single_height() {
    let doc = Doc {
        body: body(
            format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="360" w:lineRule="auto"/></w:pPr>{}</w:p>"#,
                run("Title")
            ) + &lines(10),
            sect(&["header:default:h1"], ""),
        ),
        stories: vec![("h1", contour_header(280, &tight(&rows(0, 21_600))))],
        even_and_odd: false,
    };
    let body: Vec<f64> = doc
        .lines()
        .iter()
        .filter(|l| l.0 == 1 && l.1 == "body")
        .map(|l| l.2)
        .collect();
    // From 62, eight steps of Arial 10's 11.56 clear 153; steps of 1.5
    // lines would end at 166.05.
    assert_eq!((body[0] * 100.0).round() / 100.0, 154.49);
}

/// `tr03`, `tr07`: a header's first paragraph takes no automatic (HTML)
/// space before, as at the top of the document; the next one does.
#[test]
fn a_header_opens_without_automatic_space_before() {
    let auto = |content: &str| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr>{content}</w:p>"#
        )
    };
    let header = auto(&run("One")) + &auto(&run("Two"));
    assert_eq!(header_page(header, ""), (vec![36.0, 62.0], 74.0, false));
}

/// A header picture from the page's top, `height` pt tall, tight.
fn from_page_top(height: f64) -> String {
    contour_header(0, &tight(&rows(0, 21_600)))
        .replace(
            r#"cy="1943100""#,
            &format!(r#"cy="{}""#, (height * 12_700.0) as i64),
        )
        .replace(
            r#"relativeFrom="paragraph"><wp:posOffset>-457200"#,
            r#"relativeFrom="page"><wp:posOffset>0"#,
        )
}

/// Page 1's first body line top, the last body line's page, and the pages
/// `pdf_wrap_ignored` is reported on, with `settings`.
fn contour_pages(body_xml: String, header: String, settings: &str) -> (f64, u32, Vec<u32>) {
    let doc = Doc {
        body: body(body_xml, sect(&["header:default:h1"], "")),
        stories: vec![("h1", header)],
        even_and_odd: false,
    };
    let body: Vec<_> = doc
        .lines_with(settings)
        .into_iter()
        .filter(|l| l.1 == "body")
        .collect();
    let warned = doc.settle_with(settings).unwrap().warnings;
    let pages = warned
        .iter()
        .filter(|w| w.code == super::WRAP_IGNORED)
        .filter_map(|w| w.page)
        .collect();
    (body[0].2, body.last().unwrap().0, pages)
}

/// `an06`, `an12`: with `w:doNotUseHTMLParagraphAutoSpacing` Word takes
/// the written space before (5 pt).
#[test]
fn without_html_spacing_a_header_takes_its_written_space_before() {
    let header = format!(
        r#"<w:p><w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
        run("One")
    );
    let settings = "<w:compat><w:doNotUseHTMLParagraphAutoSpacing/></w:compat>";
    assert_eq!(header_page(header, settings), (vec![41.0], 72.0, false));
}

/// `an19`, `an23`: with `w:doNotUseHTMLParagraphAutoSpacing` one
/// paragraph's written space after and the next one's space before add up.
#[test]
fn without_html_spacing_space_after_and_before_add_up() {
    let para = |text: &str| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1" w:line="240" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
            run(text)
        )
    };
    let settings = "<w:compat><w:doNotUseHTMLParagraphAutoSpacing/></w:compat>";
    let (tops, _, _) = header_page(para("One") + &para("Two"), settings);
    assert_eq!(tops, [41.0, 63.0]);
}

/// `an23` pair L: below mode 15 a paragraph that `w:pageBreakBefore` moves
/// keeps the space before its previous one's space after covered, unless
/// the two add up.
#[test]
fn without_html_spacing_a_page_break_before_keeps_its_whole_space_before() {
    let paras = format!(
        r#"<w:p><w:pPr><w:spacing w:after="200"/></w:pPr>{}</w:p><w:p><w:pPr><w:pageBreakBefore/><w:spacing w:before="400"/></w:pPr>{}</w:p>"#,
        run("One"),
        run("Two")
    );
    let doc = Doc {
        body: body(paras, sect(&[], "")),
        stories: vec![],
        even_and_odd: false,
    };
    let top = |settings: &str| {
        let lines = doc.lines_with(settings);
        let two = lines.iter().find(|l| l.3 == "Two").unwrap();
        (two.0, two.2)
    };
    assert_eq!(top(""), (2, 82.0));
    let settings = "<w:compat><w:doNotUseHTMLParagraphAutoSpacing/></w:compat>";
    assert_eq!(top(settings), (2, 92.0));
}

/// A contour reaching the body's bottom (unmeasured) stops the first line
/// there, as a band does, and is reported; so is one ending within a step
/// of it, and in mode 15 one whose header lines leave the body no room.
#[test]
fn a_contour_past_the_body_s_bottom_stops_its_first_line_there() {
    assert_eq!(
        contour_pages(lines(3), from_page_top(792.0), ""),
        (720.0, 3, vec![1, 2, 3])
    );
    assert_eq!(
        contour_pages(lines(3), from_page_top(715.0), ""),
        (720.0, 3, vec![1, 2, 3])
    );
    // 14 pt lines step from 72 to 716, whose bottom is past the body's.
    let tall = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="280" w:lineRule="exact"/></w:pPr><w:r><w:t>Line</w:t></w:r></w:p>"#;
    assert_eq!(
        contour_pages(tall.repeat(3), from_page_top(705.0), ""),
        (716.0, 3, vec![1, 2, 3])
    );
    let (_, _, pages) = contour_pages(lines(3), from_page_top(792.0), MODE_15);
    assert!(pages.contains(&1), "{pages:?}");
    let (_, _, pages) = contour_pages(lines(3), from_page_top(700.0), MODE_15);
    assert!(pages.contains(&1), "{pages:?}");
}

/// Table rows are not stepped past a contour: reported on every page a
/// row starts inside it.
#[test]
fn table_rows_under_a_contour_are_reported() {
    let row = format!("<w:tr><w:tc>{}</w:tc></w:tr>", para(&run("Cell")));
    let table = format!("<w:tbl>{}</w:tbl>", row.repeat(120));
    let header = contour_header(280, &tight(&rows(0, 21_600)));
    let (_, last, pages) = contour_pages(para(&run("Before")) + &table, header.clone(), "");
    assert!(last >= 3);
    assert_eq!(pages, (2..=last).collect::<Vec<_>>());
    let (_, last, pages) = contour_pages(table, header, "");
    assert_eq!(pages, (1..=last).collect::<Vec<_>>());
}

/// Each test of a header line against a contour is charged its points,
/// whether the line steps past it or stays beside it.
#[test]
fn testing_lines_against_a_contour_is_charged_its_points() {
    let polygon = |points: u32, right: u32| {
        let mut polygon = vec![(0, 21_600), (right, 21_600)];
        polygon.extend((0..=points).map(|i| (right - right * i / points, 0)));
        tight(&polygon)
    };
    let one_point_lines = |header: String, extra: usize| {
        let line = r#"w:line="20""#;
        header.replacen(r#"w:line="240""#, line, 1)
            + &para("").replace(r#"w:line="240""#, line).repeat(extra)
    };
    let settled = |header: String| {
        let doc = Doc {
            body: body(lines(1), sect(&["header:default:h1"], "")),
            stories: vec![("h1", header)],
            even_and_odd: false,
        };
        TEST_LAYOUT_WORK.set(Some(1_000_000));
        let settled = doc.settle_with(MODE_15);
        TEST_LAYOUT_WORK.set(None);
        settled.map(|_| ())
    };
    let header = |right: u32, extra: usize, points: u32| {
        one_point_lines(contour_header(0, &polygon(points, right)), extra)
    };
    // Lines stepping past it, 60 lines staying beside a 20 pt gap, and 60
    // beside one wholly in the left margin.
    for (right, extra) in [(21_600, 0), (18_045, 60), (1_000, 60)] {
        let header = |points| header(right, extra, points);
        assert!(settled(header(4)).is_ok());
        let Err(error) = settled(header(20_000)) else {
            panic!("not charged");
        };
        assert!(error.to_string().contains("max_layout_work"), "{error}");
    }
}

/// `hcp10` (mode 15): empty header lines stay beside a contour that leaves
/// 20 pt of the column; the body's first line steps past it unless its
/// first word fits there (`bw09`, `bw24`).
#[test]
fn empty_header_lines_stay_beside_a_contour_and_the_body_steps_past_it() {
    let narrow_gap = tight(&[(0, 0), (0, 21_600), (18_045, 21_600), (18_045, 0)]);
    let tops = |word: &str| {
        let doc = Doc {
            body: body(
                para(&run(&format!("{word} words"))).repeat(20),
                sect(&["header:default:h1"], ""),
            ),
            stories: vec![("h1", contour_header(280, &narrow_gap))],
            even_and_odd: false,
        };
        let lines = doc.lines_with(MODE_15);
        let on_page_1 = |story: &str| -> Vec<(f64, String)> {
            lines
                .iter()
                .filter(|l| l.0 == 1 && l.1 == story)
                .map(|l| (l.2, l.3.clone()))
                .take(2)
                .collect()
        };
        (on_page_1("header1"), on_page_1("body"))
    };
    let header = vec![(50.0, String::new()), (62.0, String::new())];
    assert_eq!(
        tops("Longword"),
        (
            header.clone(),
            vec![
                (158.0, "Longword words".into()),
                (170.0, "Longword words".into())
            ]
        )
    );
    assert_eq!(
        tops("Tw"),
        (header, vec![(74.0, "Tw ".into()), (158.0, "words".into())])
    );
}

/// `ha09`, `ha19`, `ha20`: Word for Mac leaves a mode 15 header's line
/// under an object placed from the margin, and puts the object elsewhere
/// than its position: reported.
#[test]
fn a_mode_15_header_s_line_under_an_object_from_the_margin_is_reported() {
    let logo = floating("wrapTopAndBottom", "margin", -36.0, 300.0, 100.0);
    assert_eq!(
        mode_15_header(para(&(run("Header") + &logo))),
        (vec![36.0], 114.0, true)
    );
}

/// `e06`, `ee06` and `xe02` (Word for Mac 16.115): a top-and-bottom object
/// wholly in a side margin takes no room; one that its distance from text
/// (`ee06`) or its effect extent (`xe02`) brings into the column keeps a
/// band.
#[test]
fn a_top_and_bottom_object_in_a_side_margin_takes_no_room() {
    let header = |object: String| {
        let stories = vec![("h1", para(&object))];
        wrapped_body(&["header:default:h1"], stories)
    };
    let in_margin = floating("wrapTopAndBottom", "page", 40.0, -60.0, 40.0);
    assert_eq!(header(in_margin.clone()), (72.0, LINES_PER_PAGE, false));
    let band = (118.0, ((720.0 - 118.0) / 12.0) as usize, false);
    let near = in_margin.replace(r#"distR="0""#, r#"distR="381000""#);
    assert_eq!(header(near), band);
    let effect = in_margin.replace(
        r#"cy="914400"/>"#,
        r#"cy="914400"/><wp:effectExtent l="0" t="0" r="381000" b="0"/>"#,
    );
    assert_eq!(header(effect), band);
}

/// `e01` and `e07`: a band reaching to or past the body's bottom leaves
/// one line on each page, at the band's bottom but at most the body's.
#[test]
fn a_band_over_the_body_leaves_one_line_a_page() {
    let header = |height: f64| {
        let tall = floating("wrapTopAndBottom", "page", 0.0, 300.0, 100.0).replace(
            r#"cy="914400""#,
            &format!(r#"cy="{}""#, (height * 12_700.0) as i64),
        );
        wrapped_body(&["header:default:h1"], vec![("h1", para(&tall))])
    };
    assert_eq!(header(700.0), (706.0, 1, false));
    assert_eq!(header(792.0), (720.0, 1, false));
}

/// `hw12`: Word moves a footer's object up onto the page, and the body
/// ends above it and its distance from text.
#[test]
fn a_footer_s_wrapping_object_ends_the_body_above_it() {
    // The footer's line starts at 744; the 72 pt logo is moved up to 720.
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    let stories = vec![("f1", para(&(run("Footer") + &logo)))];
    assert_eq!(
        wrapped_body(&["footer:default:f1"], stories),
        (72.0, ((714.0 - 72.0) / 12.0) as usize, false)
    );
}

/// `t2p01` to `t2p05` (Word for Mac 16.115): an object is placed from the
/// margin from where the header leaves the body, so a 24 pt footer picture
/// 630 pt below the margin falls below the body when the header runs 60 pt
/// past the top margin, and takes no room.
#[test]
fn an_object_from_the_margin_is_placed_below_a_long_header() {
    let picture = floating(
        "wrapSquare wrapText=\"bothSides\"",
        "margin",
        630.0,
        -72.0,
        612.0,
    )
    .replace(r#"cy="914400""#, r#"cy="304800""#);
    let footer = ("f1", para(&(run("Footer") + &picture)));
    let short = wrapped_body(&["footer:default:f1"], vec![footer.clone()]);
    // From the 72 pt margin the picture's band starts at 696 pt.
    assert_eq!(short, (72.0, ((696.0 - 72.0) / 12.0) as usize, false));
    // Eight header lines from 36 pt leave the body at 132 pt; the picture
    // then starts at 762 pt, below the body's 720 pt bottom.
    let header = ("h1", lines(8));
    let long = wrapped_body(
        &["header:default:h1", "footer:default:f1"],
        vec![header, footer],
    );
    assert_eq!(long, (132.0, ((720.0 - 132.0) / 12.0) as usize, false));
}

/// Page 1's footer line tops and body line count, and whether text wrap
/// is reported, with `settings`.
fn footer_page(footer: String, settings: &str) -> (Vec<f64>, usize, bool) {
    footer_page_under(None, footer, settings)
}

/// [`footer_page`], with `header` as the default header.
fn footer_page_under(
    header: Option<String>,
    footer: String,
    settings: &str,
) -> (Vec<f64>, usize, bool) {
    let (refs, mut stories): (&[&str], _) = match header {
        Some(header) => (
            &["header:default:h1", "footer:default:f1"],
            vec![("h1", header)],
        ),
        None => (&["footer:default:f1"], vec![]),
    };
    stories.push(("f1", footer));
    let doc = Doc {
        body: body(lines(2 * LINES_PER_PAGE), sect(refs, "")),
        stories,
        even_and_odd: false,
    };
    let lines = doc.lines_with(settings);
    let on_page_1 = |story: &str| {
        lines
            .iter()
            .filter(|l| l.0 == 1 && l.1 == story)
            .map(|l| l.2)
            .collect::<Vec<_>>()
    };
    let warned = doc
        .settle_with(settings)
        .unwrap()
        .warnings
        .iter()
        .any(|w| w.code == super::WRAP_IGNORED);
    (on_page_1("footer1"), on_page_1("body").len(), warned)
}

/// `yq04`, `fb03` (Word for Mac 16.115): from compatibility mode 15 a
/// footer's line starts below the band of its paragraph's object, and the
/// footer grows up from the footer distance by the band.
#[test]
fn a_mode_15_footer_grows_up_by_its_line_s_band() {
    // The band runs 6 pt round the 72 pt logo: the footer is 90 pt tall
    // and starts at 666, the band at 660.
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    let footer = para(&(run("Footer") + &logo));
    let body = ((660.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(footer.clone(), MODE_15),
        (vec![744.0], body, false)
    );
    // `yq05`: below mode 15 the logo is moved up onto the page (`hw12`).
    let body = ((714.0 - 72.0) / 12.0) as usize;
    assert_eq!(footer_page(footer, ""), (vec![744.0], body, false));
}

/// A footer frame after a line the band moves sits below that line.
#[test]
fn a_mode_15_footer_frame_follows_its_moved_line() {
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    let placed = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    let footer = para(&(run("Footer") + &logo)) + &placed;
    let body = ((660.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(footer, MODE_15),
        (vec![744.0, 756.0], body, false)
    );
}

/// `fp02`, `fp03`: a footer frame before a line the band moves sits where
/// that line starts before it moves.
#[test]
fn a_mode_15_footer_frame_before_a_moved_line_keeps_its_place() {
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    let placed = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    let footer = placed + &para(&(run("Footer") + &logo));
    let body = ((660.0 - 72.0) / 12.0) as usize;
    // The line, then the frame.
    assert_eq!(
        footer_page(footer, MODE_15),
        (vec![744.0, 666.0], body, false)
    );
}

/// `fb01`, `fb02`, `fb05` (Word for Mac 16.115, mode 15): Word lays the
/// footer out from the bottom margin, where its height ends the body, then
/// again from where that height puts it, and that height places it.
#[test]
fn a_mode_15_footer_is_placed_by_its_second_layout() {
    // The 36 pt logo's band is 724-772. From 720 the first line moves
    // below it: 76 pt end the body at 680. From 680 nothing moves: 24 pt
    // start the footer at 732, where its first line moves below it again.
    let logo = floating("wrapTopAndBottom", "page", 730.0, 300.0, 100.0)
        .replace(r#"cy="914400""#, r#"cy="457200""#);
    let footer = para(&(run("One") + &logo)) + &para(&run("Two"));
    let body = ((680.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(footer.clone(), MODE_15),
        (vec![772.0, 784.0], body, false)
    );
    // `fb06`: below mode 15 the lines stay under the band.
    assert_eq!(footer_page(footer, ""), (vec![732.0, 744.0], 54, false));
}

/// A `height` pt logo placed from the page `v` pt down, wrapped top and
/// bottom 6 pt from text.
fn page_logo(v: f64, height: f64) -> String {
    floating("wrapTopAndBottom", "page", v, 300.0, 100.0).replace(
        r#"cy="914400""#,
        &format!(r#"cy="{}""#, (height * 12_700.0) as i64),
    )
}

/// `rq01` (Word for Mac 16.115, mode 15): when the layout that places the
/// footer moves no line but the one before it did, Word keeps that one.
#[test]
fn a_mode_15_footer_keeps_its_last_layout_that_moved_a_line() {
    // The band is 713-727. From 720 and from 725 the first line moves to
    // 727; from 730 nothing moves, so the lines stay where 725 put them.
    let footer = para(&(run("One") + &page_logo(719.0, 2.0))) + &para(&run("Two"));
    assert_eq!(
        footer_page(footer, MODE_15),
        (vec![727.0, 739.0], 53, false)
    );
}

/// `rq06`: a band reaching the page's foot moves the footer's second line
/// off the page, as in Word.
#[test]
fn a_mode_15_footer_s_band_can_move_a_line_off_the_page() {
    // The band is 724-792: 96 pt from 720 end the body at 660.
    let footer = para(&(run("One") + &page_logo(730.0, 56.0))) + &para(&run("Two"));
    let body = ((660.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(footer, MODE_15),
        (vec![792.0, 804.0], body, false)
    );
}

/// `rq04`: the paragraph's space before moves down with its line, below a
/// logo placed from above that space.
#[test]
fn a_mode_15_footer_line_keeps_its_space_before_below_the_band() {
    // The band is 6 pt round the logo at the paragraph's top: the line,
    // 12 pt below the band, ends the 102 pt footer at the footer distance.
    let logo = floating("wrapTopAndBottom", "paragraph", 0.0, 300.0, 100.0);
    let spacing = r#"<w:spacing w:before="240" w:after="0" w:line="240" w:lineRule="exact"/>"#;
    let footer = format!(
        "<w:p><w:pPr>{spacing}</w:pPr>{}{}</w:p>",
        run("Footer"),
        logo
    );
    let body = ((648.0 - 72.0) / 12.0) as usize;
    assert_eq!(footer_page(footer, MODE_15), (vec![744.0], body, false));
}

/// A `height` pt logo placed from the margin `v` pt down, wrapped top and
/// bottom 6 pt from text.
fn margin_logo(v: f64, height: f64) -> String {
    page_logo(v, height).replace(r#"relativeFrom="page""#, r#"relativeFrom="margin""#)
}

/// `mq01` to `mq03` (Word for Mac 16.115, mode 15): under a header within
/// the top margin, a footer object placed from the margin moves the lines
/// as one placed from the page there does.
#[test]
fn a_mode_15_footer_under_an_object_from_the_margin_is_placed_as_from_the_page() {
    let two = |logo: &str| para(&(run("One") + logo)) + &para(&run("Two"));
    // `mq01`: `a_mode_15_footer_is_placed_by_its_second_layout` from the
    // margin.
    let body = ((680.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(two(&margin_logo(658.0, 36.0)), MODE_15),
        (vec![772.0, 784.0], body, false)
    );
    // `mq02`: eight lines, the band across the fourth.
    let eight = |logo: &str| para(&(run("One") + logo)) + &lines(7);
    assert_eq!(
        footer_page(eight(&margin_logo(632.0, 10.0)), MODE_15),
        footer_page(eight(&page_logo(704.0, 10.0)), MODE_15)
    );
    // `mq03`: tight, the polygon the picture's box.
    let tight_logo = |logo: String| {
        logo.replace("wrapTopAndBottom", "wrapTight")
            .replace("<wp:wrapTight/>", &tight(&rows(0, 21_600)))
    };
    assert_eq!(
        footer_page(two(&tight_logo(margin_logo(658.0, 36.0))), MODE_15),
        footer_page(two(&tight_logo(page_logo(730.0, 36.0))), MODE_15)
    );
}

/// `fp05` (Word for Mac 16.115, mode 15): a frame, then an empty paragraph
/// holding a picture placed from the margin. Laid out from s1 nothing moves,
/// nor from s2; Word keeps the layout from s1, and the frame sits there.
#[test]
fn a_mode_15_footer_frame_over_an_object_from_the_margin_keeps_its_first_layout() {
    let placed = frame(r#"w:hAnchor="page" w:x="10241" w:y="0""#, "Page ");
    // The band is 712-730. From 720 the line moves to 730: 22 pt put the
    // footer at 734, below the band; the page rule would draw it at 744.
    let footer = placed + &para(&margin_logo(646.0, 6.0));
    let body = ((712.0 - 72.0) / 12.0) as usize;
    assert_eq!(
        footer_page(footer, MODE_15),
        (vec![734.0, 734.0], body, false)
    );
}

/// `mq04` (Word for Mac 16.115, mode 15): under a header past the top
/// margin, Word draws the footer's last layout even where it moves nothing
/// and the one before did; that is reported.
#[test]
fn a_mode_15_footer_kept_under_a_long_header_is_reported() {
    let footer = para(&(run("One") + &page_logo(719.0, 2.0))) + &para(&run("Two"));
    assert!(!footer_page(footer.clone(), MODE_15).2);
    assert!(footer_page_under(Some(lines(8)), footer, MODE_15).2);
}

/// `mp01`, `mp07` (Word for Mac 16.115, mode 15): under a header past the
/// top margin, Word draws a footer under an object placed from the margin
/// from where its layout from the bottom margin puts it, and the body
/// keeps the footer's own height.
#[test]
fn a_mode_15_footer_under_an_object_from_the_margin_and_a_long_header() {
    // Eight header lines leave the body at 132, so the band is 724-772.
    // From 720 the first line moves to 772: 76 pt put the footer at 680,
    // where nothing crosses it. The page rule would draw it at 772 / 784.
    let logo = margin_logo(598.0, 36.0);
    let footer = para(&(run("One") + &logo)) + &para(&run("Two"));
    let body = ((720.0 - 132.0) / 12.0) as usize;
    assert_eq!(
        footer_page_under(Some(lines(8)), footer, MODE_15),
        (vec![680.0, 692.0], body, false)
    );
}

/// `hw11`: only the pages showing the header with the object lose room.
#[test]
fn only_pages_whose_header_holds_the_object_lose_room() {
    let logo = floating("wrapTopAndBottom", "page", 40.0, 300.0, 100.0);
    let doc = Doc {
        body: body(
            lines(2 * LINES_PER_PAGE),
            sect(&["header:first:h1", "header:default:h2"], "<w:titlePg/>"),
        ),
        stories: vec![("h1", para(&logo)), ("h2", para(&run("Header")))],
        even_and_odd: false,
    };
    let tops: Vec<f64> = (1..=2)
        .map(|page| {
            doc.lines()
                .into_iter()
                .find(|l| l.0 == page && l.1 == "body")
                .unwrap()
                .2
        })
        .collect();
    assert_eq!(tops, [118.0, 72.0]);
}

#[test]
fn page_numbers_take_their_format_switch_and_the_section_s_format() {
    let footer = para(
        &[
            field("PAGE", "1"),
            run(" "),
            field(r"PAGE \* roman", "1"),
            run(" "),
            field(r"PAGE \* ALPHABETIC \* MERGEFORMAT", "1"),
            run(" "),
            field(r"PAGE \* Arabic", "1"),
        ]
        .concat(),
    );
    let doc = Doc {
        body: body(
            lines(2 * LINES_PER_PAGE + 1),
            sect(
                &["footer:default:f1"],
                r#"<w:pgNumType w:fmt="upperRoman" w:start="4"/>"#,
            ),
        ),
        stories: vec![("f1", footer)],
        even_and_odd: false,
    };
    assert_eq!(
        doc.story_text("footer"),
        ["IV iv D 4", "V v E 5", "VI vi F 6"]
    );
}

#[test]
fn a_date_keeps_its_stored_value_and_warns() {
    let footer = para(&field(r#"DATE \@ "d MMMM yyyy""#, "1 January 2020"));
    let doc = Doc {
        body: body(lines(1), sect(&["footer:default:f1"], "")),
        stories: vec![("f1", footer)],
        even_and_odd: false,
    };
    assert_eq!(doc.story_text("footer"), ["1 January 2020"]);
    assert_eq!(
        doc.settle().unwrap().warnings,
        [LayoutWarning {
            code: fields::FIELD_CACHED,
            subject: "DATE",
            story: StoryId::Footer(1),
            page: None,
        }]
    );
}

/// Right indent (twips) leaving the footer room for `fits` on one line
/// but not `wraps`, in Arial 10 pt.
fn room_between(fits: &str, wraps: &str) -> String {
    let face = FontBook::new(Vec::new()).face("Arial", false, false, FontKind::Sans);
    let width = |text: &str| text.chars().map(|c| face.advance(c) * 10.0).sum::<f64>();
    let (fits, wraps) = (width(fits), width(wraps));
    assert!(fits < wraps);
    let room = (fits + wraps) / 2.0;
    format!(r#"<w:ind w:right="{}"/>"#, ((468.0 - room) * 20.0).round())
}

/// A body that fills 9 pages under a one-line footer and runs onto a 10th
/// under a two-line one, the footer's distance from the edge taking the
/// bottom margin's place.
fn wrapping_footer(footer: String) -> Doc<'static> {
    let page = PAGE.replace(r#"w:bottom="1440""#, r#"w:bottom="720""#);
    let sect_pr = format!(
        r#"<w:sectPr><w:footerReference w:type="default" r:id="{{f1}}"/>{page}</w:sectPr>"#
    );
    // One footer line leaves 792 - 72 - 36 - 12 = 672 pt: 56 lines.
    Doc {
        body: body(lines(9 * 56), sect_pr),
        stories: vec![("f1", footer)],
        even_and_odd: false,
    }
}

#[test]
fn a_footer_that_wraps_at_ten_pages_settles_where_its_numbers_hold() {
    let footer = |cached: &str| {
        para_with(
            &room_between("Page 9 of 9", "Page 1 of 10"),
            &[
                run("Page "),
                field("PAGE", "1"),
                run(" of "),
                field("NUMPAGES", cached),
            ]
            .concat(),
        )
    };
    // From a stored 1: nine pages, each footer on one line.
    let nine = wrapping_footer(footer("1"));
    let settled = nine.settle().unwrap();
    assert_eq!(settled.layout.pages, 9);
    assert_eq!(nine.story_text("footer")[8], "Page 9 of 9");
    // From a stored 10: "of 10" wraps, and the taller footers hold ten.
    let ten = wrapping_footer(footer("10"));
    let settled = ten.settle().unwrap();
    assert_eq!(settled.layout.pages, 10);
    let last = &ten.story_text("footer")[9];
    assert!(last.contains('|'), "{last}");
    assert_eq!(last.replace('|', ""), "Page 10 of 10");
}

/// IX wraps and gives ten pages; X does not and gives nine.
fn roman_page_count_footer() -> Doc<'static> {
    let footer = para_with(
        &room_between("Total X", "Total IX"),
        &[run("Total "), field(r"NUMPAGES \* ROMAN", "I")].concat(),
    );
    wrapping_footer(footer)
}

#[test]
fn page_numbers_that_change_their_own_layout_refuse() {
    let error = roman_page_count_footer().settle().err().unwrap();
    assert_eq!(error.reason(), NOT_CONVERGED);
    assert!(error.message().contains("repeat"), "{}", error.message());
}

#[test]
fn a_contents_refresh_keeps_numbers_that_do_not_settle_and_asks_word_to_update() {
    let doc = roman_page_count_footer();
    let mut document = doc.document();
    let error = refresh_toc_page_numbers(&mut document, false)
        .err()
        .unwrap();
    assert_eq!(error.reason(), NOT_CONVERGED);
    let main = document.package().main_part_name().to_string();
    let body = |document: &Document| crate::xml::serialize(document.package().xml(&main).unwrap());
    let before = body(&document);
    let refresh = refresh_toc_page_numbers_if_settled(&mut document, false).unwrap();
    assert!(refresh.is_none());
    assert_eq!(body(&document), before);
    let settings = document
        .package()
        .part_related_by(&main, rt::SETTINGS)
        .unwrap()
        .unwrap();
    let settings = document.package().xml(&settings).unwrap();
    assert!(w_child(settings, settings.root(), "updateFields").is_some());
}

#[test]
fn a_contents_refresh_with_supplied_fonts_also_keeps_numbers_that_do_not_settle() {
    let inter = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/fonts/inter/Inter[opsz,wght].ttf"),
    )
    .unwrap();
    let mut builder = FontSet::builder();
    builder.add(inter).unwrap();
    let fonts = builder.build();
    let mut document = roman_page_count_footer().document();
    let main = document.package().main_part_name().to_string();
    let body = |document: &Document| crate::xml::serialize(document.package().xml(&main).unwrap());
    let before = body(&document);
    let refresh = refresh_toc_page_numbers_if_settled_with(&mut document, false, &fonts).unwrap();
    assert!(refresh.is_none());
    assert_eq!(body(&document), before);
    let settings = document
        .package()
        .part_related_by(&main, rt::SETTINGS)
        .unwrap()
        .unwrap();
    let settings = document.package().xml(&settings).unwrap();
    assert!(w_child(settings, settings.root(), "updateFields").is_some());
}

#[test]
fn a_contents_refresh_past_a_layout_bound_asks_word_to_update() {
    // 2,344 empty rows of 63 columns: one row past the serverless slots.
    let table = format!(
        "<w:tbl><w:tblGrid>{}</w:tblGrid>{}</w:tbl>",
        r#"<w:gridCol w:w="100"/>"#.repeat(63),
        "<w:tr/>".repeat(2_344)
    );
    let wide = Doc {
        body: body(table, sect(&[], "")),
        stories: Vec::new(),
        even_and_odd: false,
    }
    .document();
    let bytes = wide.patch_bytes().unwrap().0;
    let mut document = Document::open_bytes(&bytes, &Limits::serverless()).unwrap();
    let error = refresh_toc_page_numbers(&mut document, false)
        .err()
        .unwrap();
    assert_eq!(error.reason(), "max_xml_nodes");
    let refresh = refresh_toc_page_numbers_if_settled(&mut document, false).unwrap();
    assert!(refresh.is_none());
    let main = document.package().main_part_name().to_string();
    let settings = document
        .package()
        .part_related_by(&main, rt::SETTINGS)
        .unwrap()
        .unwrap();
    let settings = document.package().xml(&settings).unwrap();
    assert!(w_child(settings, settings.root(), "updateFields").is_some());
}

fn footer_doc(footer: String, extra: &str) -> Doc<'static> {
    Doc {
        body: body(lines(1), sect(&["footer:default:f1"], extra)),
        stories: vec![("f1", footer)],
        even_and_odd: false,
    }
}

#[test]
fn a_field_ending_inside_an_earlier_field_keeps_its_stored_result() {
    // A complex PAGE begins inside a simple PAGE's result and ends after it.
    let char = |kind: &str| format!(r#"<w:r>{RPR}<w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let footer = para(&format!(
        r#"<w:fldSimple w:instr=" PAGE "><w:r>{RPR}<w:pgNum/></w:r>{}{}<w:r>{RPR}<w:instrText> PAGE </w:instrText></w:r>{}{}</w:fldSimple>{}{}"#,
        run("1234"),
        char("begin"),
        char("separate"),
        run("yz"),
        run("x"),
        char("end"),
    ));
    assert_eq!(footer_doc(footer, "").story_text("footer"), ["1x"]);
}

#[test]
fn fields_with_empty_results_side_by_side_each_show_their_value() {
    let pg_num = format!(r#"<w:r>{RPR}<w:pgNum/></w:r>"#);
    let shown = |content: String| {
        Doc {
            body: body(lines(LINES_PER_PAGE + 1), sect(&["footer:default:f1"], "")),
            stories: vec![("f1", para(&content))],
            even_and_odd: false,
        }
        .story_text("footer")
    };
    assert_eq!(
        shown(format!("{pg_num}{}", field("NUMPAGES", ""))),
        ["12", "22"]
    );
    assert_eq!(shown(format!("{pg_num}{pg_num}")), ["11", "22"]);
    assert_eq!(
        shown(format!("{}{}", field("PAGE", ""), field("NUMPAGES", ""))),
        ["12", "22"]
    );
}

#[test]
fn letter_page_numbers_and_huge_starts_stay_small() {
    let shown = |start: &str| {
        let extra = format!(r#"<w:pgNumType w:fmt="lowerLetter" w:start="{start}"/>"#);
        footer_doc(para(&field("PAGE", "1")), &extra).story_text("footer")
    };
    assert_eq!(shown("780"), ["z".repeat(30)]);
    assert_eq!(shown("781"), ["781"]);
    assert_eq!(shown("200000000"), ["200000000"]);
    assert_eq!(shown("9223372036854775807"), ["2147483647"]);
    assert_eq!(shown("-5"), [" "]);
}

#[test]
fn number_formats_layout_does_not_write_show_arabic_and_warn() {
    let footer = para(
        &[
            field(r"PAGE \* Ordinal", "1st"),
            run(" "),
            field(r"NUMPAGES \* CardText", "three"),
            run(" "),
            field(r#"PAGE \# "000""#, "001"),
            run(" "),
            field(r"PAGE \* Upper", "1"),
        ]
        .concat(),
    );
    let doc = footer_doc(footer, "");
    assert_eq!(doc.story_text("footer"), ["1 1 1 1"]);
    assert_eq!(
        doc.settle().unwrap().warnings,
        [LayoutWarning {
            code: fields::FIELD_FORMAT_APPROXIMATED,
            subject: "page field",
            story: StoryId::Footer(1),
            page: None,
        }]
    );
}

#[test]
fn a_page_number_past_its_letters_or_numerals_warns_wherever_it_shows() {
    let warned = |format: &str, start: u32| {
        let extra = format!(r#"<w:pgNumType w:fmt="{format}" w:start="{start}"/>"#);
        let doc = Doc {
            body: body(
                para(&field("PAGE", "1")),
                sect(&["footer:default:f1"], &extra),
            ),
            stories: vec![("f1", para(&field("PAGE", "1")))],
            even_and_odd: false,
        };
        let warnings = doc.settle().unwrap().warnings;
        warnings
            .iter()
            // A start past 780 is warned of itself, whatever the format.
            .filter(|w| w.subject != "page number start")
            .map(|w| (w.subject, w.story))
            .collect::<Vec<_>>()
    };
    let past = [
        (fields::PAGE_NUMBER_PAST_FORMAT, StoryId::Footer(1)),
        (fields::PAGE_NUMBER_PAST_FORMAT, StoryId::Body),
    ];
    assert_eq!(warned("lowerLetter", 781), past);
    assert_eq!(warned("upperRoman", 4000), past);
    for (format, start) in [
        ("lowerLetter", 780),
        ("lowerRoman", 3999),
        ("lowerRoman", 0),
        ("decimal", 100_000),
    ] {
        assert_eq!(warned(format, start), [], "{format} {start}");
    }
}

#[test]
fn page_references_and_body_page_fields_settle() {
    let content = [
        para(&[run("See page "), field(r"PAGEREF far \h", "1")].concat()),
        para(&[run("This is page "), field("PAGE", "1")].concat()),
        lines(LINES_PER_PAGE),
        para(
            &[
                r#"<w:bookmarkStart w:id="1" w:name="far"/>"#,
                &run("Far"),
                r#"<w:bookmarkEnd w:id="1"/>"#,
                &field("PAGE", "1"),
            ]
            .concat(),
        ),
    ]
    .concat();
    let doc = Doc {
        body: body(content, sect(&[], "")),
        stories: Vec::new(),
        even_and_odd: false,
    };
    let lines = doc.lines();
    let texts: Vec<&str> = lines.iter().map(|l| l.3.as_str()).collect();
    assert_eq!(texts[0], "See page 2");
    assert_eq!(texts[1], "This is page 1");
    assert_eq!(*texts.last().unwrap(), "Far2");
}

#[test]
fn placed_paragraphs_stay_the_body_s_with_stories_laid_out() {
    let doc = Doc {
        body: body(
            lines(2),
            sect(&["header:default:h1", "footer:default:f1"], ""),
        ),
        stories: vec![("h1", lines(3)), ("f1", lines(2))],
        even_and_odd: false,
    };
    let settled = doc.settle().unwrap();
    assert_eq!(settled.layout.placed.len(), 2);
    let texts = doc.with(|txn, main| {
        let tree = txn.tree(main).unwrap();
        settled
            .layout
            .placed
            .iter()
            .map(|p| tree.text_content(p.node.unwrap()))
            .collect::<Vec<_>>()
    });
    assert_eq!(texts, ["Line 1", "Line 2"]);
}

#[test]
fn a_split_row_waits_for_a_page_with_room_for_its_line() {
    // Even pages lose 144 points to a 15-line header: 504 points of body
    // against 648 on odd pages. A 560-point line fits only an odd page.
    let cell = |paras: String| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="4680" w:type="dxa"/></w:tcPr>{paras}</w:tc>"#)
    };
    let tall = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="11200" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
        run("Tall")
    );
    let short = |label: &str, count: usize| -> String {
        (1..=count)
            .map(|n| para(&run(&format!("{label} {n}"))))
            .collect()
    };
    let table = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4680"/><w:gridCol w:w="4680"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>{}"#,
        cell(short("A", LINES_PER_PAGE) + &tall),
        cell(short("B", 120)),
        para("")
    );
    let doc = Doc {
        body: body(table, sect(&["header:default:h1", "header:even:h2"], "")),
        stories: vec![("h1", para("")), ("h2", lines(15))],
        even_and_odd: true,
    };
    let lines = doc.lines();
    let at = |text: &str| {
        let line = lines.iter().find(|l| l.1 == "body" && l.3 == text).unwrap();
        (line.0, line.2)
    };
    assert_eq!(at("A 54").0, 1);
    assert_eq!(at("B 55").0, 2);
    assert_eq!(at("Tall"), (3, 72.0));
}

/// `w10-continuous` (Word for Mac 16.115): the page the section starts on
/// keeps its number, and the next one counts from the start as if it had.
#[test]
fn a_continuous_section_restarts_numbering_from_the_next_page() {
    let first = break_para(&sect(&["footer:default:f1"], ""));
    let restart = r#"<w:type w:val="continuous"/><w:pgNumType w:start="5"/>"#;
    let doc = Doc {
        body: body(first + &lines(2 * LINES_PER_PAGE), sect(&[], restart)),
        stories: vec![("f1", para(&field("PAGE", "1")))],
        even_and_odd: false,
    };
    let shown: Vec<String> = doc
        .lines()
        .into_iter()
        .filter(|(_, story, ..)| story.starts_with("footer"))
        .map(|(.., text)| text)
        .collect();
    assert_eq!(shown, ["1", "6", "7"]);
}

fn page_records_of(doc: &Doc<'_>) -> Vec<PageRecord> {
    page_records_with(doc, "")
}

/// With `settings` in the settings part.
fn page_records_with(doc: &Doc<'_>, settings: &str) -> Vec<PageRecord> {
    let mut out = Vec::new();
    doc.with_settings(settings, |txn, main| {
        page_records(
            txn,
            main,
            &FontSet::default(),
            LayoutTarget::Word,
            true,
            |r| {
                out.push(r);
                Ok(())
            },
        )
    })
    .unwrap();
    out
}

/// An object without wrap, 100 × 72 pt (24 pt tall when `short`), with
/// `id`, placed down the page from `from` by `place`: points below it, or
/// an `align` value.
fn unwrapped(id: u32, from: &str, place: &str, short: bool) -> String {
    let at = match place.parse::<f64>() {
        Ok(points) => format!(
            "<wp:posOffset>{}</wp:posOffset>",
            (points * 12_700.0) as i64
        ),
        Err(_) => format!("<wp:align>{place}</wp:align>"),
    };
    let object = floating("wrapNone", from, 0.0, 300.0, 100.0)
        .replace(
            "<wp:posOffset>0</wp:posOffset></wp:positionV>",
            &format!("{at}</wp:positionV>"),
        )
        .replace(r#"id="1""#, &format!(r#"id="{id}""#));
    if short {
        object.replace(r#"cy="914400""#, r#"cy="304800""#)
    } else {
        object
    }
}

/// The tops of a page's objects by id.
fn object_tops(record: &PageRecord) -> Vec<(u64, f64)> {
    let mut tops: Vec<_> = record
        .objects
        .iter()
        .map(|o| (o.id.unwrap_or(0) as u64, o.y))
        .collect();
    tops.sort_by_key(|t| t.0);
    tops
}

/// `t2p01` to `t2p05`, `mp01` to `mp06` (Word for Mac 16.115): as layout
/// and the painter place them, a header's, the body's and a footer's
/// objects placed from the margin start where eight header lines leave
/// the body (132 pt), aligned in it too (the margin then runs to 720 pt),
/// and the top margin ends there.
#[test]
fn objects_from_the_margin_are_placed_below_a_long_header() {
    let header = para(&(run("Header") + &unwrapped(1, "margin", "-60", false))) + &lines(7);
    let body_objects = unwrapped(2, "margin", "200", false)
        + &unwrapped(3, "margin", "top", false)
        + &unwrapped(4, "topMargin", "bottom", false)
        + &unwrapped(6, "margin", "center", false)
        + &unwrapped(7, "margin", "bottom", false);
    let doc = Doc {
        body: body(
            para(&(run("Body") + &body_objects)) + &lines(10),
            sect(&["header:default:h1", "footer:default:f1"], ""),
        ),
        stories: vec![
            ("h1", header),
            (
                "f1",
                para(&(run("Footer") + &unwrapped(5, "margin", "630", true))),
            ),
        ],
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    assert_eq!(
        object_tops(&records[0]),
        [
            (1, 72.0),
            (2, 332.0),
            (3, 132.0),
            (4, 60.0),
            (5, 762.0),
            (6, 390.0),
            (7, 648.0)
        ]
    );
}

/// `mp07` (Word for Mac 16.115): in compatibility mode 15 a header line a
/// band moves down moves the margin with it, with or without a footer.
#[test]
fn a_moved_header_line_moves_the_margin_without_a_footer() {
    // The band runs from 24 to 108 pt; line One moves to 108 and ends at 120.
    let band =
        floating("wrapTopAndBottom", "page", 30.0, 300.0, 100.0).replace(r#"id="1""#, r#"id="9""#);
    let doc = Doc {
        body: body(
            para(&(run("Body") + &unwrapped(2, "margin", "200", false))) + &lines(10),
            sect(&["header:default:h1"], ""),
        ),
        stories: vec![("h1", para(&(run("One") + &band)))],
        even_and_odd: false,
    };
    let records = page_records_with(&doc, MODE_15);
    assert_eq!(object_tops(&records[0]), [(2, 320.0), (9, 30.0)]);
}

/// `hw01`'s geometry: the header's lines end at 60 pt, its logo with its
/// distance from text reaches 34 to 118 pt, and its band starts the body
/// at 118 pt; a body object is placed and takes no room.
#[test]
fn page_records_give_the_header_s_extent_and_its_object_s_band() {
    let logo = floating("wrapTopAndBottom", "page", 40.0, 300.0, 100.0);
    let body_logo =
        floating("wrapSquare", "paragraph", 12.0, 10.0, 50.0).replace(r#"id="1""#, r#"id="7""#);
    let doc = Doc {
        body: body(
            para(&(run("Body") + &body_logo)) + &lines(LINES_PER_PAGE),
            sect(&["header:default:h1"], ""),
        ),
        stories: vec![("h1", para(&run("Header")) + &para(&logo))],
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    let first = &records[0];
    let header = first.header.as_ref().unwrap();
    assert_eq!(
        (header.part.as_str(), header.room, header.extent),
        ("word/h1.xml", (36.0, 60.0), (34.0, 118.0))
    );
    assert_eq!(first.footer, None);
    let line = &first.lines[0];
    assert_eq!(
        (line.story.as_str(), line.top, line.height, line.space_after),
        ("header1", 36.0, 12.0, Some(0.0))
    );
    assert_eq!(line.text.as_deref(), Some("Header"));
    assert_eq!(first.body_without_objects, (72.0, 720.0));
    assert_eq!(first.body, (118.0, 720.0));
    assert_eq!(first.body_used.unwrap().0, 118.0);
    let [band, placed] = &first.objects[..] else {
        panic!("{:?}", first.objects)
    };
    assert_eq!(
        (
            band.story.as_str(),
            band.id,
            band.kind,
            band.wrap,
            band.from
        ),
        (
            "header1",
            Some(1),
            "other",
            "top_and_bottom",
            ("column", "page")
        )
    );
    assert_eq!(
        (band.x, band.y, band.width, band.height),
        (372.0, 40.0, 100.0, 72.0)
    );
    assert_eq!((band.keeps, band.took_room), (Some("band"), true));
    assert_eq!(band.distance, [6.0, 6.0, 0.0, 0.0]);
    assert_eq!(
        (
            placed.story.as_str(),
            placed.id,
            placed.keeps,
            placed.took_room
        ),
        ("body", Some(7), None, false)
    );
    assert_eq!((placed.x, placed.y), (82.0, 130.0));
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].page, 2);
}

/// A paragraph continued from the page before is placed against its first
/// line on this page, as the painter places it.
#[test]
fn a_continued_paragraph_s_object_is_placed_from_its_top_on_the_page() {
    let breaks: String = (0..60)
        .map(|n| run(&format!("Part {n}")) + "<w:r><w:br/></w:r>")
        .collect();
    let logo = floating("wrapNone", "paragraph", 0.0, 10.0, 50.0);
    let content = breaks + &run("End") + &logo;
    let doc = Doc {
        body: body(lines(20) + &para(&content), sect(&[], "")),
        stories: Vec::new(),
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    assert!(records[0].objects.is_empty());
    let second = &records[1];
    let [object] = &second.objects[..] else {
        panic!("{:?}", second.objects)
    };
    assert_eq!(object.from.1, "paragraph");
    assert_eq!(object.y, second.body_used.unwrap().0);
    assert_eq!(object.y, 72.0);
    let (last, first) = (
        records[0].last_paragraph.unwrap(),
        second.first_paragraph.unwrap(),
    );
    assert_eq!((last.continued, first.continued), (true, true));
    assert_eq!(
        (first.top, first.widow_control, first.keep_next),
        (72.0, true, false)
    );
    assert_eq!(second.cause, Some("overflow"));
}

/// An object in a header's table cell is reported where it is drawn,
/// although the layout gives it no band.
#[test]
fn a_header_table_cell_s_object_is_reported_without_a_band() {
    let logo = floating("wrapTopAndBottom", "page", 40.0, 300.0, 100.0);
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="9360"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="9360" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        para(&(run("Header") + &logo))
    );
    let doc = Doc {
        body: body(lines(2), sect(&["header:default:h1"], "")),
        stories: vec![("h1", table + &para(""))],
        even_and_odd: false,
    };
    let first = &page_records_of(&doc)[0];
    let [object] = &first.objects[..] else {
        panic!("{:?}", first.objects)
    };
    assert_eq!(
        (
            object.story.as_str(),
            object.keeps,
            object.nested,
            object.took_room
        ),
        ("header1", Some("nothing"), true, false)
    );
    assert_eq!(object.y, 40.0);
    assert_eq!(first.body.0, 72.0);
}

/// Two bands that chain both move the body's top.
#[test]
fn chained_bands_both_take_room() {
    let first = floating("wrapTopAndBottom", "page", 40.0, 300.0, 100.0);
    let second =
        floating("wrapTopAndBottom", "page", 118.0, 300.0, 100.0).replace(r#"id="1""#, r#"id="2""#);
    let doc = Doc {
        body: body(lines(2), sect(&["header:default:h1"], "")),
        stories: vec![("h1", para(&(first + &second)))],
        even_and_odd: false,
    };
    let page = &page_records_of(&doc)[0];
    assert_eq!(page.body.0, 196.0);
    let took: Vec<_> = page.objects.iter().map(|o| (o.id, o.took_room)).collect();
    assert_eq!(took, [(Some(1), true), (Some(2), true)]);
}

/// What ended each page before: a page break, `w:pageBreakBefore`, a
/// section break, a full page and a paragraph kept on one page.
#[test]
fn each_page_gives_what_ended_the_page_before() {
    let page_break = run("Break") + r#"<w:r><w:br w:type="page"/></w:r>"#;
    let kept = (0..3)
        .map(|n| run(&format!("Kept {n}")) + "<w:r><w:br/></w:r>")
        .collect::<String>()
        + &run("End");
    let content = para(&page_break)
        + &para(&run("After the break"))
        + &para_with("<w:pageBreakBefore/>", &run("Before"))
        + &break_para(&sect(&[], ""))
        + &lines(LINES_PER_PAGE + 1)
        + &lines(LINES_PER_PAGE - 3)
        + &para_with("<w:keepLines/>", &kept);
    let doc = Doc {
        body: body(content, sect(&[], "")),
        stories: Vec::new(),
        even_and_odd: false,
    };
    let causes: Vec<_> = page_records_of(&doc).iter().map(|r| r.cause).collect();
    assert_eq!(
        causes,
        [
            None,
            Some("manual"),
            Some("page_break_before"),
            Some("section"),
            Some("overflow"),
            Some("keep_lines")
        ]
    );
}

/// A page's first item: a frame or a floating table with its placement
/// as written, whose lines are in a table.
#[test]
fn a_page_s_first_item_is_a_frame_or_a_floating_table() {
    let framed = para_with(
        r#"<w:framePr w:vAnchor="page" w:y="720" w:hAnchor="margin" w:xAlign="center" w:wrap="around"/>"#,
        &(run("Framed") + r#"<w:r><w:br w:type="page"/></w:r>"#),
    );
    let table = format!(
        r#"<w:tbl><w:tblPr><w:tblpPr w:vertAnchor="margin" w:tblpY="1440" w:horzAnchor="page" w:tblpX="360" w:tblpYSpec="top"/><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4680"/><w:gridCol w:w="4680"/></w:tblGrid><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        para(&run("Left")),
        para(&run("Right"))
    );
    let doc = Doc {
        body: body(framed + &table + &para(&run("Below")), sect(&[], "")),
        stories: Vec::new(),
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    let item = |page: usize| {
        let item = records[page].first_item.unwrap();
        (item.kind, item.place.unwrap())
    };
    let frame = FramePlace {
        from_y: Some("page"),
        y: Some(36.0),
        from_x: Some("margin"),
        x_align: Some("center"),
        wrap: Some("around"),
        ..FramePlace::default()
    };
    assert_eq!(item(0), ("frame", frame));
    let table = FramePlace {
        from_y: Some("margin"),
        y: Some(72.0),
        y_align: Some("top"),
        from_x: Some("page"),
        x: Some(18.0),
        ..FramePlace::default()
    };
    assert_eq!(item(1), ("floating_table", table));
    let in_table: Vec<_> = records[1].lines.iter().map(|l| l.in_table).collect();
    assert_eq!(in_table, [true, true, false]);
    assert!(records[1].first_paragraph.unwrap().in_table);
    assert!(!records[1].last_paragraph.unwrap().in_table);
}

/// A header's and a footer's first item on each page, as the body's.
#[test]
fn a_header_s_and_footer_s_first_items_are_reported() {
    let framed = para_with(
        r#"<w:framePr w:vAnchor="text" w:hAnchor="page" w:x="1440" w:yAlign="top" w:wrap="notBeside"/>"#,
        &run("Header"),
    );
    let doc = Doc {
        body: body(
            lines(LINES_PER_PAGE + 1),
            sect(&["header:default:h1", "footer:default:f1"], ""),
        ),
        stories: vec![
            ("h1", framed + &para(&run("Second"))),
            ("f1", para(&run("Footer"))),
        ],
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    for record in &records {
        let header = record.header.as_ref().unwrap().first_item.unwrap();
        let place = header.place.unwrap();
        assert_eq!(header.kind, "frame");
        assert_eq!(
            (
                place.from_y,
                place.y_align,
                place.from_x,
                place.x,
                place.wrap
            ),
            (
                Some("text"),
                Some("top"),
                Some("page"),
                Some(72.0),
                Some("notBeside")
            )
        );
        let footer = record.footer.as_ref().unwrap().first_item.unwrap();
        assert_eq!((footer.kind, footer.place), ("paragraph", None));
    }
    assert_eq!(records.len(), 2);
}

/// A line's left, the width to its text's end and the edge it may reach.
#[test]
fn a_line_reports_its_left_width_and_right_edge() {
    let doc = Doc {
        body: body(
            para(&run("Left"))
                + &para_with(
                    r#"<w:jc w:val="center"/><w:ind w:right="1440"/>"#,
                    &run("Mid"),
                ),
            sect(&[], ""),
        ),
        stories: Vec::new(),
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    let [left, centred] = &records[0].lines[..] else {
        panic!("{:?}", records[0].lines)
    };
    assert_eq!((left.x, left.right), (72.0, 540.0));
    assert!(left.width > 0.0);
    assert_eq!(centred.right, 468.0);
    assert!((centred.x - (72.0 + (396.0 - centred.width) / 2.0)).abs() < 1e-9);
}

/// A contour-wrapped object's wrap polygon, on the page.
#[test]
fn an_object_s_wrap_polygon_is_reported_on_the_page() {
    let polygon = r#"<wp:wrapTight wrapText="largest"><wp:wrapPolygon edited="0"><wp:start x="0" y="0"/><wp:lineTo x="21600" y="0"/><wp:lineTo x="10800" y="21600"/><wp:lineTo x="0" y="0"/></wp:wrapPolygon></wp:wrapTight>"#;
    let logo =
        floating("wrapTight", "page", 40.0, 300.0, 100.0).replace("<wp:wrapTight/>", polygon);
    let doc = Doc {
        body: body(lines(1), sect(&["header:default:h1"], "")),
        stories: vec![("h1", para(&(run("Header") + &logo)))],
        even_and_odd: false,
    };
    let records = page_records_of(&doc);
    let [object] = &records[0].objects[..] else {
        panic!("{:?}", records[0].objects)
    };
    assert_eq!(
        (object.wrap, object.wrap_text),
        ("contour", Some("largest"))
    );
    assert_eq!(
        object.polygon,
        [(372.0, 40.0), (472.0, 40.0), (422.0, 112.0), (372.0, 40.0)]
    );
}

/// An inline picture `height` pt tall, with no picture part.
fn inline_picture(height: f64) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="1285875" cy="{}"/><wp:docPr id="1" name="Logo"/></wp:inline></w:drawing></w:r>"#,
        (height * 12_700.0).round()
    )
}

/// `hl01` to `hl03`, `hv10`, `hv13` and the production header `rb2-P01`
/// (Word for Mac 16.115, mode 15): a picture whose line holds only tabs,
/// spaces or a line break besides it has the picture alone, without the
/// text's descent; text beside it adds the descent.
#[test]
fn a_picture_beside_only_tabs_spaces_or_a_line_break_is_alone_on_its_line() {
    let header = |content: &str| {
        let line = format!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{content}{}</w:p>"#,
            inline_picture(47.94)
        );
        mode_15_header(line).1
    };
    let alone = header("");
    let broken = format!(
        r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{}<w:r>{RPR}<w:br/></w:r></w:p>"#,
        inline_picture(47.94)
    );
    let after_break = mode_15_header(broken).0[1];
    assert_eq!(after_break, alone);
    let blank = header(&format!(
        r#"<w:r>{RPR}<w:tab/><w:tab/><w:t xml:space="preserve">      </w:t></w:r>"#
    ));
    let text = header(&run("Header "));
    assert_eq!(alone, blank);
    assert!(text > alone + 2.0, "{text} {alone}");
}

/// The production header `rb2-P20` (Word for Mac 16.115): a paragraph
/// whose `w:pStyle` names no style takes the default paragraph style, not
/// the document defaults.
#[test]
fn a_paragraph_naming_an_undefined_style_takes_the_default_one() {
    let styles = r#"<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="120" w:line="259" w:lineRule="auto"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Plain"><w:name w:val="Plain"/></w:style>"#;
    let body_top = |style: &str| {
        let header = format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{}</w:p>"#,
            run("Header")
        )
        .repeat(3);
        let doc = Doc {
            body: body(lines(4), sect(&["header:default:h1"], "")),
            stories: vec![("h1", header)],
            even_and_odd: false,
        };
        styled_body(&doc, styles)[0].1
    };
    let (missing, normal, plain) = (body_top("Missing"), body_top("Normal"), body_top("Plain"));
    assert_eq!(missing, normal);
    // The document defaults' 10 pt after, not Normal's 6 pt.
    assert!(plain > normal + 3.0, "{plain} {normal}");
}

/// A VML picture with `style`, wrapped by `wrap` (a `w10:wrap` type).
fn vml_picture(style: &str, wrap: &str) -> String {
    format!(
        r#"<w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w10="urn:schemas-microsoft-com:office:word"><v:shape style="{style}"><w10:wrap{wrap}/></v:shape></w:pict></w:r>"#
    )
}

/// `hl20` to `hl22`, `hl25`, `hl26` and the production headers `rb2-P23`
/// (Word for Mac 16.115): an absolutely placed VML picture with no wrap
/// type takes no room, behind or in front of text, in a header or in the
/// body; one with no position stays in its line.
#[test]
fn an_absolutely_placed_vml_picture_with_no_wrap_takes_no_room() {
    let first_page = "position:absolute;margin-left:-72.35pt;margin-top:-108.5pt;width:602.35pt;height:844.7pt;z-index:-251658240;mso-position-horizontal-relative:margin;mso-position-vertical-relative:margin";
    let centred = "position:absolute;margin-left:0;margin-top:0;width:612.5pt;height:858.95pt;z-index:-251657216;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin";
    let in_front = first_page.replace("z-index:-", "z-index:");
    let anchored = r#" anchorx="margin" anchory="margin""#;
    for style in [first_page, centred, &in_front] {
        let header = format!("<w:p>{}</w:p>", vml_picture(style, anchored));
        assert_eq!(
            wrapped_body(&["header:default:h1"], vec![("h1", header)]),
            (72.0, LINES_PER_PAGE, false)
        );
    }
    let inline = format!("<w:p>{}</w:p>", vml_picture("width:100pt;height:50pt", ""));
    assert!(mode_15_header(inline).1 > 36.0 + 50.0);
    let behind = "position:absolute;margin-left:0;margin-top:0;width:200pt;height:100pt;z-index:-1;mso-position-horizontal-relative:text;mso-position-vertical-relative:text";
    let tops = |picture: &str| {
        let doc = Doc {
            body: body(
                format!("<w:p>{picture}{}</w:p>", run("Anchor")) + &lines(4),
                sect(&[], ""),
            ),
            stories: Vec::new(),
            even_and_odd: false,
        };
        doc.lines().iter().map(|l| l.2).collect::<Vec<_>>()
    };
    assert_eq!(tops(&vml_picture(behind, "")), tops(""));
}

/// `hv01` and `hv04` (Word for Mac 16.115): a header's VML picture wrapped
/// top and bottom keeps the body below it, here 50 pt below the margin; a
/// tight one 200 pt wide leaves the body at the margin, as a square one does.
#[test]
fn a_header_s_wrapping_vml_picture_takes_room_as_word_wraps_it() {
    let header = |wrap: &str| {
        let style = "position:absolute;margin-left:0;margin-top:-50pt;width:200pt;height:100pt;z-index:1;mso-position-horizontal-relative:margin;mso-position-vertical-relative:margin";
        let header = format!(
            "<w:p>{}</w:p>",
            vml_picture(style, &format!(r#" type="{wrap}""#))
        );
        wrapped_body(&["header:default:h1"], vec![("h1", header)])
    };
    assert_eq!(header("topAndBottom"), (122.0, 49, false));
    assert_eq!(header("tight").0, 72.0);
    assert_eq!(header("tight"), header("square"));
}

/// `hv23` (Word for Mac 16.115): a table whose `w:tblStyle` names no style
/// takes the default table style, as a table that names none does.
#[test]
fn a_table_naming_an_undefined_style_takes_the_default_one() {
    let styles = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    let lines = |style: &str| {
        let table = format!(
            r#"<w:tbl><w:tblPr>{style}<w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
            para(&run("Cell"))
        );
        let doc = Doc {
            body: body(table + &lines(2), sect(&[], "")),
            stories: Vec::new(),
            even_and_odd: false,
        };
        styled_lines(&doc, styles, MODE_15)
    };
    let missing = lines(r#"<w:tblStyle w:val="Missing"/>"#);
    assert_eq!(missing, lines(""));
    assert_eq!(missing[0].1, 77.4);
}

/// A picture placed from the page at `x`, `y`, `width` by `height` points,
/// with `wrap` and 9 pt from text on its left and right.
fn beside_picture(wrap: &str, x: f64, y: f64, width: f64, height: f64) -> String {
    let emu = |points: f64| (points * 12_700.0) as i64;
    format!(
        r#"<w:r><w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="114300" distR="114300" simplePos="0" behindDoc="0" relativeHeight="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent cx="{}" cy="{}"/>{wrap}<wp:docPr id="1" name="Logo"/></wp:anchor></w:drawing></w:r>"#,
        emu(x),
        emu(y),
        emu(width),
        emu(height),
    )
}

const SQUARE: &str = r#"<wp:wrapSquare wrapText="bothSides"/>"#;

/// A body line's page, x, top, right end, height, baseline and text.
#[derive(Debug, Clone, PartialEq)]
struct BodyLine {
    page: u32,
    x: f64,
    y: f64,
    right: f64,
    height: f64,
    baseline: f64,
    text: String,
}

/// The body's lines, its rows' pages and tops, and whether text wrap is
/// reported, with `picture` in the header (or the footer) and `content` in
/// the body.
struct Laid {
    lines: Vec<BodyLine>,
    rows: Vec<(u32, f64)>,
    warned: bool,
}

impl Laid {
    fn page(&self, page: u32) -> Vec<BodyLine> {
        self.lines
            .iter()
            .filter(|l| l.page == page)
            .cloned()
            .collect()
    }
}

fn laid(picture: &str, footer: bool, content: String) -> Laid {
    let (part, reference) = if footer {
        ("f1", "footer:default:f1")
    } else {
        ("h1", "header:default:h1")
    };
    let doc = Doc {
        body: body(content, sect(&[reference], "")),
        stories: vec![(part, para(picture))],
        even_and_odd: false,
    };
    let (mut lines, mut rows) = (Vec::new(), Vec::new());
    doc.with(|txn, main| {
        records_with(
            txn,
            main,
            &FontSet::default(),
            |_, _| Ok(()),
            |record| {
                match record {
                    Record::Line(l) if l.story == "body" => lines.push(BodyLine {
                        page: l.page,
                        x: l.x,
                        y: l.y,
                        right: l.x + l.width,
                        height: l.height,
                        baseline: l.baseline,
                        text: l.text,
                    }),
                    Record::Row(r) if r.story == "body" => rows.push((r.page, r.y)),
                    _ => {}
                }
                Ok(())
            },
        )
    })
    .unwrap();
    let warned = doc
        .settle()
        .unwrap()
        .warnings
        .iter()
        .any(|w| w.code == super::WRAP_IGNORED);
    Laid {
        lines,
        rows,
        warned,
    }
}

fn beside(picture: &str, content: String) -> Laid {
    laid(picture, false, content)
}

fn words(paragraphs: usize) -> String {
    let text = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo ".repeat(3);
    para(&run(&text)).repeat(paragraphs)
}

/// A table `width` points wide of `rows` one-line rows.
fn table(width: u32, rows: usize) -> String {
    let twips = width * 20;
    let row = format!(
        r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{twips}" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Cell</w:t></w:r></w:p></w:tc></w:tr>"#
    );
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{twips}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="{twips}"/></w:tblGrid>{}</w:tbl>"#,
        row.repeat(rows)
    )
}

/// `bw01`, `bw02`, `bw11`, `bw12` (Word for Mac 16.115, modes 12 to 15): a
/// body line whose box crosses a header's square picture and its distance
/// from text keeps the column beside it; the lines below it are whole.
#[test]
fn body_lines_crossing_a_header_picture_run_beside_it() {
    let right = beside(&beside_picture(SQUARE, 380.0, 40.0, 150.0, 80.0), words(20)).page(1);
    let crossing = |lines: &[BodyLine]| {
        lines
            .iter()
            .filter(|l| l.y < 120.0)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(crossing(&right).len() > 1);
    assert!(
        crossing(&right)
            .iter()
            .all(|l| l.x == 72.0 && l.right <= 371.0)
    );
    assert!(right.iter().any(|l| l.y >= 120.0 && l.right > 371.0));
    let left = beside(&beside_picture(SQUARE, 20.0, 40.0, 150.0, 80.0), words(20)).page(1);
    assert!(crossing(&left).iter().all(|l| l.x == 179.0));
    assert!(left.iter().filter(|l| l.y >= 120.0).all(|l| l.x == 72.0));
}

/// `bw22`: the body's last lines run beside a footer's picture; a
/// paragraph carried to the next page is broken again across the column
/// there.
#[test]
fn body_lines_run_beside_a_footer_picture_and_whole_on_the_next_page() {
    let text = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo ".repeat(200);
    let laid = laid(
        &beside_picture(SQUARE, 380.0, 640.0, 150.0, 100.0),
        true,
        para(&run(&text)),
    );
    let page_1 = laid.page(1);
    let low: Vec<_> = page_1.iter().filter(|l| l.y + l.height > 640.0).collect();
    assert!(
        !low.is_empty() && low.iter().all(|l| l.right <= 371.0),
        "{low:?}"
    );
    assert!(page_1.iter().any(|l| l.right > 371.0));
    let top_of_2: Vec<_> = laid.page(2).into_iter().filter(|l| l.y < 200.0).collect();
    assert!(top_of_2.iter().any(|l| l.right > 371.0), "{top_of_2:?}");
}

/// Lines narrowed for a picture on the first page only are broken again
/// across the column on the page they go to.
#[test]
fn lines_narrowed_on_one_page_are_whole_on_the_next() {
    let text = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo ".repeat(6);
    let content = para(&(run("Short") + r#"<w:r><w:br w:type="page"/></w:r>"# + &run(&text)));
    let doc = Doc {
        body: body(content, sect(&["header:first:h1"], "<w:titlePg/>")),
        stories: vec![(
            "h1",
            para(&beside_picture(SQUARE, 380.0, 40.0, 150.0, 300.0)),
        )],
        even_and_odd: false,
    };
    let page_2: Vec<_> = doc
        .lines()
        .into_iter()
        .filter(|l| l.0 == 2 && l.1 == "body")
        .collect();
    assert!(page_2.len() > 1, "{page_2:?}");
    // Beside the picture it would hold 69 letters.
    let first = &page_2[0].3;
    assert!(first.len() > 100, "{first:?}");
}

/// A line with no room beside a picture near the body's bottom goes to
/// the next page rather than below the bottom.
#[test]
fn a_line_moved_below_a_picture_still_fits_the_page() {
    let long = para(&run("Longwordlongword tail")).repeat(60);
    let laid = beside(&beside_picture(SQUARE, 121.0, 690.0, 410.0, 20.0), long);
    assert!(laid.page(1).iter().all(|l| l.y + l.height <= 720.0 + 0.01));
}

/// `bw05`, `bw07`, `rv07`: with `bothSides` a line fills the room left of
/// a picture and then the room right of it, on one top, height and
/// baseline, the largest of the two; with `right`, only the right.
#[test]
fn a_line_fills_both_sides_of_a_picture_in_turn() {
    let middle = |side: &str, content: String| {
        let wrap = format!(r#"<wp:wrapSquare wrapText="{side}"/>"#);
        beside(&beside_picture(&wrap, 250.0, 40.0, 100.0, 80.0), content).page(1)
    };
    let both = middle("bothSides", words(20));
    assert_eq!(both[0].x, 72.0);
    assert!(both[0].right <= 241.0);
    assert_eq!((both[1].x, both[1].y), (359.0, both[0].y));
    let right = middle("right", words(20));
    assert!(right.iter().filter(|l| l.y < 120.0).all(|l| l.x == 359.0));
    let big = r#"<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="60"/></w:rPr><w:t>aa BIG</w:t></w:r>"#;
    let tall = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{big}{}</w:p>"#,
        run(&" alpha bravo charlie delta".repeat(6))
    );
    let row = middle("bothSides", tall);
    assert_eq!((row[1].x, row[1].y), (359.0, row[0].y));
    assert_eq!(
        (row[1].height, row[1].baseline),
        (row[0].height, row[0].baseline)
    );
    assert!(row[0].height > 20.0);
    assert_eq!(row[2].y, row[0].y + row[0].height);
}

/// A word wider than the room right of a picture goes below it, though
/// that room, left from a hanging indent's first line, is wider than the
/// later lines' own room.
#[test]
fn a_word_wider_than_the_room_beside_a_picture_goes_below_it() {
    let hanging = format!(
        r#"<w:p><w:pPr><w:ind w:left="6000" w:hanging="6000"/></w:pPr>{}</w:p>"#,
        run(&format!("P01 {} tail", "b".repeat(60)))
    );
    let lines = beside(&beside_picture(SQUARE, 250.0, 40.0, 100.0, 80.0), hanging).page(1);
    assert!(lines[0].text.starts_with("P01"), "{lines:?}");
    let word = lines.iter().find(|l| l.text.starts_with('b')).unwrap();
    assert!(word.y >= 120.0 && word.x == 372.0, "{lines:?}");
}

/// `bw15`, `rv01`, `rv02`: a table row whose extent crosses the picture
/// starts below it, on every page; a table beside it stays.
#[test]
fn a_table_row_crossing_a_header_picture_starts_below_it() {
    let picture = beside_picture(SQUARE, 380.0, 40.0, 150.0, 120.0);
    assert_eq!(
        beside(&picture, words(1) + &table(468, 1)).rows,
        vec![(1, 160.0)]
    );
    let narrow = beside(&picture, words(1) + &table(200, 3));
    assert!(narrow.rows[0].1 < 120.0, "{:?}", narrow.rows);
    let long = beside(&picture, words(1) + &table(468, 80));
    let first_on_2 = long.rows.iter().find(|r| r.0 == 2).unwrap();
    assert_eq!(first_on_2.1, 160.0);
    assert!(!long.warned);
}

/// `rv03`: a table across a picture that leaves no room below it on the
/// page stays where it is, reported (Word moves the table beside it).
#[test]
fn a_table_across_a_picture_as_tall_as_the_page_stays_and_is_reported() {
    let laid = beside(
        &beside_picture(SQUARE, 20.0, 40.0, 150.0, 740.0),
        words(1) + &table(468, 6),
    );
    assert!(laid.rows.iter().all(|r| r.0 == 1), "{:?}", laid.rows);
    assert!(laid.warned);
}

/// `rv05`, `rv06`: a paragraph whose first word fits no room beside a
/// picture goes below a square one with its space before, and steps past a
/// tight one by its height and space before.
#[test]
fn a_paragraph_with_no_room_beside_a_picture_keeps_its_space_before() {
    let spaced = format!(
        r#"<w:p><w:pPr><w:spacing w:before="240" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
        run("Longwordlongword tail")
    )
    .repeat(5);
    // The picture from 40 to 110; the first line at 84 (12 pt before).
    let square = beside(
        &beside_picture(SQUARE, 121.0, 40.0, 410.0, 70.0),
        spaced.clone(),
    );
    assert_eq!(square.page(1)[0].y, 122.0);
    let contour = tight(&rows(0, 21_600));
    let tight = beside(&beside_picture(&contour, 121.0, 40.0, 410.0, 70.0), spaced);
    assert_eq!(tight.page(1)[0].y, 132.0);
}

/// On a table's later pages its repeated header and the row after it go
/// below a picture that starts below the body's top and crosses them; a
/// split row's part goes on below it too.
#[test]
fn a_table_s_later_pages_start_below_the_picture() {
    let header_row = r#"<w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:tcW w:w="9360" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Head</w:t></w:r></w:p></w:tc></w:tr>"#;
    let headed = table(468, 80).replacen("<w:tr>", &format!("{header_row}<w:tr>"), 1);
    let picture = beside_picture(SQUARE, 380.0, 78.0, 150.0, 82.0);
    let laid = beside(&picture, words(1) + &headed);
    let on_2: Vec<_> = laid.rows.iter().filter(|r| r.0 == 2).take(2).collect();
    assert!(on_2.iter().all(|r| r.1 >= 160.0), "{on_2:?}");
    let tall_cell = para(&run(&"alpha bravo charlie delta ".repeat(400)));
    let split = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="9360" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="9360"/></w:tblGrid><w:tr><w:tc>{tall_cell}</w:tc></w:tr></w:tbl>"#
    );
    let laid = beside(
        &beside_picture(SQUARE, 380.0, 40.0, 150.0, 120.0),
        words(1) + &split,
    );
    let part_2 = laid.rows.iter().find(|r| r.0 == 2).unwrap();
    assert_eq!(part_2.1, 160.0);
}

/// A paragraph going on to the next page takes no space before there: its
/// line with no room beside the picture goes just below it.
#[test]
fn a_paragraph_going_on_below_a_picture_takes_no_space_before_again() {
    let spaced = format!(
        r#"<w:p><w:pPr><w:spacing w:before="480" w:after="0" w:line="240" w:lineRule="exact"/></w:pPr>{}</w:p>"#,
        run(&"Longwordlongword ".repeat(400))
    );
    let laid = beside(&beside_picture(SQUARE, 121.0, 40.0, 410.0, 80.0), spaced);
    assert_eq!(laid.page(1)[0].y, 144.0);
    assert_eq!(laid.page(2)[0].y, 120.0);
}

/// Widow control never leaves one piece of a row beside a picture on a
/// page without the other.
#[test]
fn widow_control_keeps_a_row_beside_a_picture_whole() {
    let picture = beside_picture(SQUARE, 250.0, 600.0, 100.0, 200.0);
    // The paragraph starts at 552 and ends somewhere across the bottom.
    for words in 320..440 {
        let content = lines(40)
            + &format!(
                r#"<w:p><w:pPr><w:widowControl/>{PPR}</w:pPr>{}</w:p>"#,
                run(&"ab ".repeat(words))
            );
        let laid = laid(&picture, true, content);
        let (page_1, page_2) = (laid.page(1), laid.page(2));
        let lone = page_1
            .iter()
            .filter(|l| l.y + l.height > 600.0)
            .find(|line| page_1.iter().filter(|l| l.y == line.y).count() == 1);
        // A row of one piece ends the paragraph.
        if let Some(line) = lone {
            assert!(page_2.is_empty(), "{words} words: {line:?}");
        }
    }
}

/// Word for Mac 16.115 (`line-heights` lh01, lh03-lh05, `review-pr175`
/// r04, r05, r07): a computed value takes the format of the run holding its
/// code's first character other than a space, or under `\* MERGEFORMAT` the
/// saved result's first run's; a field without `separate` its code's too.
#[test]
fn a_page_number_takes_its_code_runs_size() {
    let sized = |size: u32, inner: &str| {
        format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="{}"/></w:rPr>{inner}</w:r>"#,
            size * 2
        )
    };
    let mark = |size, kind: &str| sized(size, &format!(r#"<w:fldChar w:fldCharType="{kind}"/>"#));
    let code = |text: &str, size| {
        sized(
            size,
            &format!(r#"<w:instrText xml:space="preserve">{text}</w:instrText>"#),
        )
    };
    let result = || mark(11, "separate") + &sized(14, "<w:t>0</w:t>") + &sized(18, "<w:t>0</w:t>");
    let line = |field: String| {
        let auto = r#"<w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#;
        format!(
            "<w:p>{auto}{}{}{field}{}</w:p><w:p>{auto}{}</w:p>",
            sized(7, r#"<w:t xml:space="preserve">Page </w:t>"#),
            mark(9, "begin"),
            mark(16, "end"),
            sized(7, "<w:t>Two</w:t>"),
        )
    };
    let height = |field: String| {
        let (lines, _) = footer_lines(line(field));
        (lines[1].0 - lines[0].0, lines[0].3.clone())
    };
    let arial = |size: f64| (size * 1.14913 * 100.0).round() / 100.0;
    let near = |(got, text): (f64, String), shown: &str, size| {
        assert_eq!(text, format!("Page {shown}"));
        assert!((got - arial(size)).abs() < 0.02, "{got} against {size} pt");
    };
    near(height(code(" PAGE ", 10) + &result()), "2", 10.0);
    near(
        height(code(" ", 10) + &code("PAGE ", 12) + &result()),
        "2",
        12.0,
    );
    near(
        height(code(r" PAGE \* MERGEFORMAT ", 10) + &result()),
        "2",
        14.0,
    );
    near(
        height(code(r" PAGE \* mergeformat ", 10) + &result()),
        "2",
        14.0,
    );
    near(
        height(code(r" PAGE \* CHARFORMAT ", 10) + &result()),
        "2",
        10.0,
    );
    near(height(code(" NUMPAGES ", 10) + &result()), "2", 10.0);
    near(height(code(" SECTIONPAGES ", 10) + &result()), "2", 10.0);
    near(height(code(" PAGE ", 10)), "2", 10.0);
}

/// `rv178-col-objects-504` against `-control` (Word for Mac 16.115): in a
/// section whose one unequal column is 504 pt, the body's objects placed
/// from the column align in it, a header's keep the margins, and objects
/// placed from the margins keep them everywhere; header lines keep them too.
#[test]
fn a_lone_unequal_column_moves_only_the_body_s_objects_from_the_column() {
    let aligned = |id: u32, from: &str, align: &str| {
        unwrapped(id, "paragraph", "0", true).replace(
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>3810000</wp:posOffset>"#,
            &format!(r#"<wp:positionH relativeFrom="{from}"><wp:align>{align}</wp:align>"#),
        )
    };
    let header = para(
        &(run("Header")
            + &aligned(1, "column", "right")
            + &aligned(2, "column", "center")
            + &aligned(3, "margin", "right")),
    ) + &para_with(r#"<w:jc w:val="right"/>"#, &run("Right"));
    let body_objects = aligned(4, "column", "right")
        + &aligned(5, "column", "center")
        + &aligned(6, "margin", "right");
    let place = |cols: &str| {
        let doc = Doc {
            body: body(
                para(&(run("Body") + &body_objects)),
                sect(&["header:default:h1"], cols),
            ),
            stories: vec![("h1", header.clone())],
            even_and_odd: false,
        };
        let mut lefts: Vec<(u32, f64)> = page_records_of(&doc)[0]
            .objects
            .iter()
            .map(|o| (o.id.unwrap_or(0), (o.x * 100.0).round() / 100.0))
            .collect();
        lefts.sort_by_key(|l| l.0);
        let mut right = 0.0;
        doc.with_settings("", |txn, main| {
            records_with(
                txn,
                main,
                &FontSet::default(),
                |_, _| Ok(()),
                |record| {
                    if let Record::Line(line) = record
                        && line.text == "Right"
                    {
                        right = line.x + line.width;
                    }
                    Ok(())
                },
            )
        })
        .unwrap();
        (lefts, right)
    };
    let (control, control_right) = place("");
    let (column, column_right) = place(r#"<w:cols w:equalWidth="0"><w:col w:w="10080"/></w:cols>"#);
    let margins = [(1, 440.0), (2, 256.0), (3, 440.0)];
    assert_eq!(control[..3], margins);
    assert_eq!(column[..3], margins);
    assert_eq!(control[3..], [(4, 440.0), (5, 256.0), (6, 440.0)]);
    assert_eq!(column[3..], [(4, 476.0), (5, 274.0), (6, 440.0)]);
    assert!((control_right - 540.0).abs() < 0.01 && (column_right - 540.0).abs() < 0.01);
}

/// Body lines beside a header's square picture run to the edge of a lone
/// unequal column, as lines below it do (`bw01`, `cw01`).
#[test]
fn lines_beside_a_header_picture_run_to_a_lone_unequal_column_s_edge() {
    let picture = beside_picture(SQUARE, 20.0, 40.0, 150.0, 80.0);
    let crossing = |cols: &str| {
        let doc = Doc {
            body: body(words(20), sect(&["header:default:h1"], cols)),
            stories: vec![("h1", para(&picture))],
            even_and_odd: false,
        };
        let mut lines = Vec::new();
        doc.with(|txn, main| {
            records_with(
                txn,
                main,
                &FontSet::default(),
                |_, _| Ok(()),
                |record| {
                    if let Record::Line(l) = record
                        && l.story == "body"
                        && l.page == 1
                        && l.y < 120.0
                    {
                        lines.push((l.x, l.x + l.width));
                    }
                    Ok(())
                },
            )
        })
        .unwrap();
        lines
    };
    let widest = |lines: &[(f64, f64)]| lines.iter().map(|l| l.1).fold(0.0, f64::max);
    let control = crossing("");
    let column = crossing(r#"<w:cols w:equalWidth="0"><w:col w:w="10080"/></w:cols>"#);
    assert!(control.len() > 1 && control.iter().all(|l| l.0 == 179.0));
    assert!(column.len() > 1 && column.iter().all(|l| l.0 == 179.0));
    assert!(widest(&control) <= 540.0, "{control:?}");
    assert!(
        widest(&column) > 540.0 && widest(&column) <= 576.0,
        "{column:?}"
    );
}
