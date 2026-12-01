//! `max_xml_units` weighs what a part's tree holds and is charged across
//! the package, so many parts each under `max_xml_nodes` are still bounded.

mod support;

use docrs::layout::{FontSet, layout_with};
use docrs::txn::Txn;
use docrs::{Document, ErrorKind, Limits};
use support::*;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn units(max_xml_units: u64) -> Limits {
    Limits {
        max_xml_units,
        ..Limits::trusted()
    }
}

fn parses_within(xml: &str, exactly: u64) {
    docrs::xml::parse(xml.as_bytes(), &units(exactly)).unwrap();
    let err = docrs::xml::parse(xml.as_bytes(), &units(exactly - 1)).unwrap_err();
    assert!(err.to_string().contains("max_xml_units"), "{err}");
}

#[test]
fn a_node_eight_attributes_and_sixteen_bytes_of_text_are_a_unit_each() {
    parses_within(&format!("<r>{}</r>", "<e/>".repeat(9)), 10);
    let attributes: String = (0..16).map(|i| format!(" a{i}=\"\"")).collect();
    parses_within(&format!("<r{attributes}/>"), 1 + 2);
    parses_within(&format!("<r a=\"{}\"/>", "v".repeat(32)), 1 + 2);
    parses_within(&format!("<r>{}</r>", "t".repeat(48)), 2 + 3);
    parses_within(&format!("<r><!--{}--></r>", "c".repeat(16)), 2 + 1);
}

/// A document of `sections` sections, each with its own header part of
/// `paragraphs` empty paragraphs.
fn headers(sections: usize, paragraphs: usize) -> Vec<u8> {
    let overrides: String = (0..sections)
        .map(|i| format!("<Override PartName=\"/word/header{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>"))
        .collect();
    let rels: String = (0..sections)
        .map(|i| format!("<Relationship Id=\"h{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header{i}.xml\"/>"))
        .collect();
    let sect = |i: usize| {
        format!("<w:sectPr><w:headerReference w:type=\"default\" r:id=\"h{i}\"/></w:sectPr>")
    };
    let body: String = (0..sections - 1)
        .map(|i| format!("<w:p><w:pPr>{}</w:pPr></w:p>", sect(i)))
        .collect();
    let document = format!(
        "<w:document xmlns:w=\"{W}\" xmlns:r=\"{R}\"><w:body>{body}<w:p/>{}</w:body></w:document>",
        sect(sections - 1)
    );
    let header = format!(
        "<w:hdr xmlns:w=\"{W}\">{}</w:hdr>",
        "<w:p/>".repeat(paragraphs)
    );
    let types = CT_XML.replace("</Types>", &format!("{overrides}</Types>"));
    let rels = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>"
    );
    let mut members = vec![
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
    ];
    for i in 0..sections {
        members.push(RawMember::new(
            &format!("word/header{i}.xml"),
            header.as_bytes(),
        ));
    }
    build_zip(&members)
}

fn lay_out(bytes: &[u8], limits: &Limits) -> docrs::Result<()> {
    let document = Document::open_bytes(bytes, limits)?;
    let txn = Txn::new(&document);
    let main = document.package().main_part_name().to_string();
    layout_with(&txn, &main, &FontSet::default()).map(|_| ())
}

#[test]
fn header_parts_each_under_the_node_cap_are_bounded_together() {
    let bytes = headers(6, 300);
    let limits = Limits {
        max_xml_nodes: 400,
        ..units(1_200)
    };
    let err = lay_out(&bytes, &limits).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ResourceLimit, "{err}");
    assert!(err.to_string().contains("max_xml_units"), "{err}");
    assert!(err.to_string().contains("word/header"), "{err}");
    lay_out(&bytes, &units(2_000)).unwrap();
}

#[test]
fn a_part_read_again_from_new_bytes_is_charged_once() {
    let bytes = minimal_package_with(&format!(
        "<w:document xmlns:w=\"{W}\"><w:body>{}</w:body></w:document>",
        "<w:p/>".repeat(100)
    ));
    let mut document = Document::open_bytes(&bytes, &units(150)).unwrap();
    for _ in 0..3 {
        let package = document.package_mut_for_tests();
        package.xml("word/document.xml").unwrap();
        let xml = package
            .part("word/document.xml")
            .unwrap()
            .current_bytes()
            .into_owned();
        package.commit_bytes("word/document.xml", xml).unwrap();
    }
    document.package().xml("word/document.xml").unwrap();
}

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// A one-paragraph document whose theme part holds `filler` extra elements.
fn with_theme(filler: usize) -> Vec<u8> {
    let theme = format!(
        "<a:theme xmlns:a=\"{A}\" name=\"T\"><a:themeElements><a:fontScheme name=\"F\"><a:majorFont><a:latin typeface=\"Major\"/></a:majorFont><a:minorFont><a:latin typeface=\"Minor\"/></a:minorFont></a:fontScheme></a:themeElements><a:extLst>{}</a:extLst></a:theme>",
        "<a:ext/>".repeat(filler)
    );
    let types = CT_XML.replace(
        "</Types>",
        "<Override PartName=\"/word/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>",
    );
    let rels = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"/></Relationships>";
    build_zip(&[
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", DOCUMENT_XML.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/theme/theme1.xml", theme.as_bytes()),
    ])
}

/// The theme is parsed when layout first reads it; past the budget layout
/// refuses rather than measure in other fonts.
#[test]
fn a_theme_over_the_budget_refuses_the_layout() {
    let bytes = with_theme(5_000);
    let err = lay_out(&bytes, &units(1_000)).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ResourceLimit, "{err}");
    assert!(err.to_string().contains("max_xml_units"), "{err}");
    assert!(err.to_string().contains("word/theme/theme1.xml"), "{err}");
    lay_out(&bytes, &units(10_000)).unwrap();
}

/// Relationship and content-type parts are read under the caller's limits.
#[test]
fn relationship_and_content_type_parts_take_the_callers_limits() {
    let hyperlinks: String = (0..200)
        .map(|i| format!("<Relationship Id=\"h{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"https://example.com/{i}\" TargetMode=\"External\"/>"))
        .collect();
    let rels = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{hyperlinks}</Relationships>"
    );
    let defaults: String = (0..200)
        .map(|i| format!("<Default Extension=\"x{i}\" ContentType=\"application/x-{i}\"/>"))
        .collect();
    let types = CT_XML.replace("</Types>", &format!("{defaults}</Types>"));
    for (members, part) in [
        (
            vec![
                RawMember::new("[Content_Types].xml", CT_XML.as_bytes()),
                RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
                RawMember::new("word/document.xml", DOCUMENT_XML.as_bytes()),
                RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
            ],
            "relationships",
        ),
        (
            vec![
                RawMember::new("[Content_Types].xml", types.as_bytes()),
                RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
                RawMember::new("word/document.xml", DOCUMENT_XML.as_bytes()),
            ],
            "[Content_Types].xml",
        ),
    ] {
        let bytes = build_zip(&members);
        let tight = Limits {
            max_xml_nodes: 150,
            ..Limits::trusted()
        };
        let err = Document::open_bytes(&bytes, &tight).unwrap_err();
        assert_eq!(err.reason(), "max_xml_nodes", "{part}: {err}");
        assert!(err.to_string().contains(part), "{err}");
        Document::open_bytes(&bytes, &Limits::trusted()).unwrap();
    }
}
