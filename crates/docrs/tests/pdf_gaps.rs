//! Several sections, document property fields and the two special hyphens,
//! each drawn under `strict`.

#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
mod support;
#[allow(dead_code)]
#[path = "support/glyphs.rs"]
mod text;

use std::path::PathBuf;

use docrs::layout::FontSet;
use docrs::pdf::{PdfOptions, PdfReport, render, used_fonts};
use docrs::{Document, Limits};
use reader::Pdf;
use support::{RawMember, build_zip};
use text::{assert_same_places, expected, glyphs, qpdf_check, records};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

fn fonts() -> FontSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fonts");
    let mut builder = FontSet::builder();
    for path in [
        "liberation/LiberationSerif-Regular.ttf",
        "inter/Inter[opsz,wght].ttf",
        "source-sans/SourceSans3-Regular.otf",
    ] {
        builder.add(std::fs::read(dir.join(path)).unwrap()).unwrap();
    }
    builder.build()
}

/// What a test document holds beside its body.
#[derive(Default)]
struct Parts {
    /// `(relationship id, kind, content)` of each header and footer.
    stories: Vec<(&'static str, &'static str, String)>,
    footnote: Option<String>,
    /// `dc:` and `cp:` elements of the core properties.
    core: String,
    /// `(name, value)` custom text properties.
    custom: Vec<(&'static str, &'static str)>,
}

fn document(body: &str, parts: &Parts) -> Document {
    let mut types = format!(
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{WML}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{WML}.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/custom.xml" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/>"#
    );
    let mut rels =
        format!(r#"<Relationship Id="styles" Type="{RELS}/styles" Target="styles.xml"/>"#);
    let mut members = Vec::new();
    let mut part = |id: &str, kind: &str, root: &str, content: &str| {
        let name = format!("{id}.xml");
        types.push_str(&format!(
            r#"<Override PartName="/word/{name}" ContentType="{WML}.{kind}+xml"/>"#
        ));
        rels.push_str(&format!(
            r#"<Relationship Id="{id}" Type="{RELS}/{kind}" Target="{name}"/>"#
        ));
        members.push((
            format!("word/{name}"),
            format!("<{root} {NS}>{content}</{root}>"),
        ));
    };
    for (id, kind, content) in &parts.stories {
        let root = if *kind == "header" { "w:hdr" } else { "w:ftr" };
        part(id, kind, root, content);
    }
    if let Some(note) = &parts.footnote {
        let content = format!(
            r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id="1">{note}</w:footnote>"#
        );
        part("footnotes", "footnotes", "w:footnotes", &content);
    }
    members.push((
        "word/styles.xml".to_string(),
        format!(
            r#"<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/><w:sz w:val="24"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
    ));
    members.push((
        "word/document.xml".to_string(),
        format!("<w:document {NS}><w:body>{body}</w:body></w:document>"),
    ));
    members.push((
        "word/_rels/document.xml.rels".to_string(),
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
        ),
    ));
    members.push((
        "docProps/core.xml".to_string(),
        format!(
            r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">{}</cp:coreProperties>"#,
            parts.core
        ),
    ));
    let custom: String = parts
        .custom
        .iter()
        .zip(2..)
        .map(|((name, value), pid)| {
            format!(
                r#"<property fmtid="{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}" pid="{pid}" name="{name}"><vt:lpwstr>{value}</vt:lpwstr></property>"#
            )
        })
        .collect();
    members.push((
        "docProps/custom.xml".to_string(),
        format!(
            r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes">{custom}</Properties>"#
        ),
    ));
    members.push((
        "_rels/.rels".to_string(),
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELS}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{RELS}/custom-properties" Target="docProps/custom.xml"/></Relationships>"#
        ),
    ));
    members.push((
        "[Content_Types].xml".to_string(),
        format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{types}</Types>"#
        ),
    ));
    let members: Vec<RawMember> = members
        .iter()
        .map(|(name, content)| RawMember::new(name, content.as_bytes()))
        .collect();
    Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
}

fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn field(instruction: &str) -> String {
    format!(
        r#"<w:fldSimple w:instr=" {instruction} ">{}</w:fldSimple>"#,
        run("saved")
    )
}

/// A section of a page `width` by `height` twips with 50 pt margins;
/// `extra` holds its references, type and numbering.
fn section(width: u32, height: u32, extra: &str) -> String {
    format!(
        r#"<w:sectPr>{extra}<w:pgSz w:w="{width}" w:h="{height}"/><w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000" w:header="400" w:footer="400" w:gutter="0"/></w:sectPr>"#
    )
}

fn ending(section: &str) -> String {
    paragraph(&format!("<w:pPr>{section}</w:pPr>"))
}

fn strict(document: &Document) -> (Vec<u8>, PdfReport) {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    let (bytes, report) = render(document, &options).unwrap();
    qpdf_check("gaps.pdf", &bytes);
    (bytes, report)
}

/// The text each page of the strict PDF draws, its glyphs where layout
/// placed them.
fn pages(document: &Document) -> Vec<String> {
    let drawn = glyphs(&Pdf::parse(&strict(document).0).unwrap());
    assert_same_places("strict", &drawn, &expected(&records(document, &fonts())));
    drawn
        .iter()
        .map(|page| page.iter().map(|g| g.text.as_str()).collect())
        .collect()
}

fn media_boxes(document: &Document) -> Vec<(f64, f64)> {
    let pdf = Pdf::parse(&strict(document).0).unwrap();
    pdf.media_boxes()
        .unwrap()
        .iter()
        .map(|b| (b[2], b[3]))
        .collect()
}

#[test]
fn each_section_s_pages_take_its_paper_and_its_stories() {
    let landscape = r#"<w:headerReference w:type="default" r:id="wide"/>"#;
    let portrait = r#"<w:headerReference w:type="default" r:id="tall"/>"#;
    let body = [
        paragraph(&run("one")),
        ending(&section(6000, 8000, portrait)),
        paragraph(&run("two")),
        ending(&section(8000, 6000, landscape)),
        paragraph(&run("three")),
        section(6000, 8000, portrait),
    ]
    .concat();
    let parts = Parts {
        stories: vec![
            ("tall", "header", paragraph(&run("Tall "))),
            ("wide", "header", paragraph(&run("Wide "))),
        ],
        ..Parts::default()
    };
    let document = document(&body, &parts);
    assert_eq!(pages(&document), ["Tall one", "Wide two", "Tall three"]);
    assert_eq!(
        media_boxes(&document),
        [(300.0, 400.0), (400.0, 300.0), (300.0, 400.0)]
    );
}

#[test]
fn roman_front_matter_then_arabic_from_one() {
    let footer = r#"<w:footerReference w:type="default" r:id="number"/>"#;
    let roman = format!(r#"{footer}<w:pgNumType w:fmt="lowerRoman"/>"#);
    let arabic = format!(r#"{footer}<w:pgNumType w:fmt="decimal" w:start="1"/>"#);
    let broken = r#"<w:r><w:br w:type="page"/></w:r>"#;
    let body = [
        paragraph(&format!("{}{broken}{}", run("a"), run("b"))),
        ending(&section(6000, 8000, &roman)),
        paragraph(&run("c")),
        section(6000, 8000, &arabic),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&field("PAGE")))],
        ..Parts::default()
    };
    assert_eq!(pages(&document(&body, &parts)), ["ia", "iib", "1c"]);
}

#[test]
fn an_odd_page_section_leaves_a_blank_page_with_its_paper() {
    let footer = r#"<w:footerReference w:type="default" r:id="number"/>"#;
    let odd = format!(r#"{footer}<w:type w:val="oddPage"/>"#);
    let body = [
        paragraph(&run("a")),
        ending(&section(6000, 8000, footer)),
        paragraph(&run("b")),
        section(8000, 6000, &odd),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&field("PAGE")))],
        ..Parts::default()
    };
    let document = document(&body, &parts);
    assert_eq!(pages(&document), ["1a", "", "3b"]);
    assert_eq!(
        media_boxes(&document),
        [(300.0, 400.0), (400.0, 300.0), (400.0, 300.0)]
    );
}

#[test]
fn property_fields_show_the_document_s_current_properties() {
    let body = [
        paragraph(&field("TITLE")),
        paragraph(&field("AUTHOR")),
        paragraph(&field("SUBJECT \\* Upper")),
        paragraph(&field("KEYWORDS")),
        paragraph(&field("DOCPROPERTY Client")),
        paragraph(r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#),
        section(
            12000,
            8000,
            r#"<w:headerReference w:type="default" r:id="head"/>"#,
        ),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("head", "header", paragraph(&field("DOCPROPERTY Title")))],
        footnote: Some(paragraph(&field("DOCPROPERTY &quot;Client&quot;"))),
        core: "<dc:title>Plan</dc:title><dc:creator>Jo</dc:creator><dc:subject>roof</dc:subject><cp:keywords>a, b</cp:keywords>".to_string(),
        custom: vec![("Client", "Acme")],
    };
    let drawn = pages(&document(&body, &parts)).concat();
    assert!(!drawn.contains("saved"), "{drawn}");
    assert!(drawn.starts_with("PlanPlanJoROOFa, bAcme1"), "{drawn}");
    assert!(drawn.ends_with("Acme"), "{drawn}");
}

#[test]
fn a_property_the_document_lacks_keeps_the_saved_result_and_warns() {
    let body = paragraph(&field("DOCPROPERTY Missing")) + &section(6000, 8000, "");
    let document = document(&body, &Parts::default());
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(&document, &options).unwrap();
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
    let drawn: String = drawn[0].iter().map(|g| g.text.as_str()).collect();
    assert_eq!(drawn, "saved");
    let warnings: Vec<(&str, &str)> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject))
        .collect();
    assert_eq!(warnings, [("pdf_field_cached", "document property")]);
}

/// The text of each line of a text column 100 pt wide, as the PDF draws it.
fn lines(content: &str) -> Vec<String> {
    let body = paragraph(content) + &section(4000, 8000, "");
    let document = document(&body, &Parts::default());
    let drawn = glyphs(&Pdf::parse(&strict(&document).0).unwrap());
    assert_same_places("lines", &drawn, &expected(&records(&document, &fonts())));
    let mut lines: Vec<(f64, String)> = Vec::new();
    for glyph in &drawn[0] {
        match lines.last_mut() {
            Some((y, text)) if *y == glyph.y => text.push_str(&glyph.text),
            _ => lines.push((glyph.y, glyph.text.clone())),
        }
    }
    lines.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_soft_hyphen_shows_only_where_its_line_breaks_at_it() {
    let element = r#"<w:r><w:t>nnnnnn</w:t><w:softHyphen/><w:t>mmmmm</w:t><w:softHyphen/><w:t>oooooo</w:t></w:r>"#;
    assert_eq!(lines(element), ["nnnnnnmmmmm-", "oooooo"]);
    assert_eq!(
        lines(&run("nnnnnn\u{AD}mmmmm\u{AD}oooooo")),
        ["nnnnnnmmmmm-", "oooooo"]
    );
    assert_eq!(lines(&run("co\u{AD}op\u{AD} end\u{AD}")), ["coop end"]);
}

#[test]
fn a_soft_hyphen_whose_hyphen_does_not_fit_is_no_break() {
    // Of the 100 pt: 15 n and an i are 93.3, a second i is 3.3 more and the
    // hyphen 4.
    let n = "n".repeat(15);
    assert_eq!(
        lines(&run(&format!("{n}i\u{AD}nnnn"))),
        [format!("{n}i-"), "nnnn".to_string()]
    );
    let broken = lines(&run(&format!("{n}ii\u{AD}nnnn")));
    assert_eq!(broken, [format!("{n}ii"), "nnnn".to_string()]);
}

#[test]
fn a_no_break_hyphen_is_a_hyphen_its_line_never_breaks_at() {
    let element = r#"<w:r><w:t xml:space="preserve">nnnnnnnnnn nnnn</w:t><w:noBreakHyphen/><w:t>nnnn</w:t></w:r>"#;
    assert_eq!(lines(element), ["nnnnnnnnnn ", "nnnn\u{2011}nnnn"]);
    assert_eq!(
        lines(&run("nnnnnnnnnn nnnn-nnnn")),
        ["nnnnnnnnnn nnnn-", "nnnn"]
    );
}

#[test]
fn every_fixture_font_draws_a_no_break_hyphen() {
    for family in ["Liberation Serif", "Inter", "Source Sans 3"] {
        let content = format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/></w:rPr><w:t>a</w:t><w:noBreakHyphen/><w:t>b</w:t></w:r>"#
        );
        assert_eq!(lines(&content), ["a\u{2011}b"], "{family}");
    }
}

#[test]
fn used_fonts_lists_the_stories_and_notes_too() {
    let named = |family: &str, text: &str| {
        paragraph(&format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/></w:rPr><w:t>{text}</w:t></w:r>"#
        ))
    };
    let body = paragraph(r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#)
        + &section(
            6000,
            8000,
            r#"<w:headerReference w:type="default" r:id="head"/>"#,
        );
    let parts = Parts {
        stories: vec![("head", "header", named("Inter", "h"))],
        footnote: Some(named("Source Sans 3", "f")),
        ..Parts::default()
    };
    let families: Vec<String> = used_fonts(&document(&body, &parts))
        .unwrap()
        .into_iter()
        .map(|used| used.family)
        .collect();
    assert_eq!(families, ["Liberation Serif", "Inter", "Source Sans 3"]);
}
