mod support;

use std::collections::BTreeMap;

use docrs::anchor::BlockTarget;
use docrs::composition::{
    AppendOptions, CompositionReport, HeadersFrom, InsertBlocksOptions, SectionStart, StylesMode,
};
use docrs::{Document, ErrorKind, FindOptions, Limits, RefusalKind, View};
use support::*;

const TINY_PNG: &str = "89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de\
0000000c4944415408d763f8cfc000000301010018dd8db00000000049454e44ae426082";
const RT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

struct Pkg(Vec<(String, Vec<u8>)>);

impl Pkg {
    fn base() -> Pkg {
        let (bytes, _) = Document::new().patch_bytes().unwrap();
        let contents = docrs::package::zip_read::read_archive(&bytes, &Limits::default()).unwrap();
        Pkg(contents
            .members
            .into_iter()
            .map(|m| (m.name, m.data))
            .collect())
    }

    fn text(&self, name: &str) -> String {
        let (_, data) = self.0.iter().find(|(n, _)| n == name).unwrap();
        String::from_utf8(data.clone()).unwrap()
    }

    fn put(mut self, name: &str, data: impl Into<Vec<u8>>) -> Pkg {
        let data = data.into();
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = data,
            None => self.0.push((name.to_string(), data)),
        }
        self
    }

    fn replace(self, name: &str, from: &str, to: &str) -> Pkg {
        let text = self.text(name);
        assert!(text.contains(from), "{name} lacks {from}");
        self.put(name, text.replacen(from, to, 1))
    }

    fn body(self, content: &str) -> Pkg {
        self.replace(
            "word/document.xml",
            "<w:sectPr ",
            &format!("{content}<w:sectPr "),
        )
    }

    fn style(self, xml: &str) -> Pkg {
        self.replace(
            "word/styles.xml",
            "</w:styles>",
            &format!("{xml}</w:styles>"),
        )
    }

    fn header(self, kind: &str, content: &str) -> Pkg {
        let xml = format!(
            "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"{RT}\">{content}</w:hdr>"
        );
        self.put("word/header1.xml", xml)
            .replace(
                "[Content_Types].xml",
                "</Types>",
                "<Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/></Types>",
            )
            .replace(
                "word/_rels/document.xml.rels",
                "</Relationships>",
                &format!("<Relationship Id=\"rId20\" Type=\"{RT}/header\" Target=\"header1.xml\"/></Relationships>"),
            )
            .replace(
                "word/document.xml",
                "w:rsidSect=\"00034616\">",
                &format!("w:rsidSect=\"00034616\"><w:headerReference w:type=\"{kind}\" r:id=\"rId20\"/>"),
            )
    }

    fn open(self) -> Document {
        let members: Vec<RawMember> = self.0.iter().map(|(n, d)| RawMember::new(n, d)).collect();
        Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
    }
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

fn minimal() -> Document {
    open_fixture("generated/minimal-clean/minimal.docx")
}

fn destination() -> Document {
    Pkg::base().body(&p("Destination anchor")).open()
}

fn changed_parts(doc: &Document) -> (Vec<String>, Vec<String>) {
    let (_, report) = doc.patch_bytes().unwrap();
    let json = report.to_json();
    let list = |key: &str| -> Vec<String> {
        let mut out: Vec<String> = json[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        out.sort();
        out
    };
    (list("changed_parts"), list("added_parts"))
}

fn texts(doc: &Document) -> Vec<String> {
    doc.blocks(View::Current)
        .unwrap()
        .into_iter()
        .filter(|b| b.story == "word/document.xml")
        .map(|b| b.text)
        .collect()
}

fn insert(
    doc: &mut Document,
    source: &Document,
    start: &str,
    anchor: &str,
    options: InsertBlocksOptions<'_>,
) -> docrs::Result<CompositionReport> {
    doc.insert_blocks_from(
        source,
        BlockTarget::Text(start),
        BlockTarget::Text(anchor),
        &options,
    )
}

fn count(n: i64) -> InsertBlocksOptions<'static> {
    InsertBlocksOptions {
        count: n,
        ..InsertBlocksOptions::default()
    }
}

fn refusal_kind(err: &docrs::Error) -> Option<RefusalKind> {
    err.refusal_kind()
}

fn styles_source() -> Document {
    let mut source = Document::new();
    source.add_heading("Clause Library", 1).unwrap();
    source
        .add_paragraph("Indemnity: the supplier shall hold harmless.", None)
        .unwrap();
    source.add_heading("Payment Terms", 2).unwrap();
    source
        .add_paragraph("Payment falls due after thirty days.", None)
        .unwrap();
    source
}

fn blocks_source(names: &[&str]) -> Document {
    let mut source = Document::new();
    for name in names {
        source.add_paragraph(name, None).unwrap();
    }
    source
}

#[test]
fn copies_a_styled_range_adopting_the_house_look() {
    let source = styles_source();
    let source_before = snapshot(&source);
    let mut doc = minimal();
    let report = insert(
        &mut doc,
        &source,
        "Payment Terms",
        "Second body paragraph",
        count(2),
    )
    .unwrap();
    assert_eq!(report.inserted_blocks, 2);
    assert_eq!(
        report.style_map.get("Heading2").map(String::as_str),
        Some("Heading2")
    );
    assert!(report.imported_styles.is_empty());
    let json = report.to_json();
    assert_eq!(json["schema"], "paper_composition");
    assert_eq!(json["version"], 1);
    assert_eq!(
        json["declared_parts"],
        serde_json::json!([
            "[Content_Types].xml",
            "word/_rels/document.xml.rels",
            "word/document.xml",
            "word/numbering.xml",
            "word/styles.xml"
        ])
    );
    assert_eq!(
        texts(&doc),
        [
            "Minimal Clean Document",
            "First body paragraph with perfectly ordinary text.",
            "Second body paragraph, equally unremarkable.",
            "Payment Terms",
            "Payment falls due after thirty days."
        ]
    );
    assert_eq!(
        changed_parts(&doc),
        (vec!["word/document.xml".to_string()], vec![])
    );
    assert_eq!(
        snapshot(&source),
        source_before,
        "the source is never modified"
    );
}

#[test]
fn controls_endpoint_inclusion_and_ignores_count_with_an_end_anchor() {
    let source = blocks_source(&["Block A", "Block B", "Block C", "Block D"]);
    for (include_start, include_end, expected) in [
        (true, true, vec!["Block A", "Block B", "Block C", "Block D"]),
        (false, true, vec!["Block B", "Block C", "Block D"]),
        (true, false, vec!["Block A", "Block B", "Block C"]),
        (false, false, vec!["Block B", "Block C"]),
    ] {
        let mut doc = destination();
        let end = BlockTarget::Text("Block D");
        let options = InsertBlocksOptions {
            end_anchor: Some(end),
            count: 99,
            include_start,
            include_end,
            ..InsertBlocksOptions::default()
        };
        let report = insert(&mut doc, &source, "Block A", "Destination anchor", options).unwrap();
        assert_eq!(report.inserted_blocks, expected.len());
        let copied: Vec<String> = texts(&doc)
            .into_iter()
            .filter(|t| t.starts_with("Block"))
            .collect();
        assert_eq!(copied, expected);
    }
    let mut doc = destination();
    let options = InsertBlocksOptions {
        count: 2,
        include_start: false,
        ..InsertBlocksOptions::default()
    };
    insert(&mut doc, &source, "Block A", "Destination anchor", options).unwrap();
    let copied: Vec<String> = texts(&doc)
        .into_iter()
        .filter(|t| t.starts_with("Block"))
        .collect();
    assert_eq!(copied, ["Block B", "Block C"]);
}

#[test]
fn range_refusals_leave_the_destination_unchanged() {
    let source = blocks_source(&["Block A", "Block B", "Block C"]);
    let mut doc = destination();
    let before = snapshot(&doc);
    let cases: Vec<(InsertBlocksOptions<'_>, &str, Option<RefusalKind>)> = vec![
        (
            InsertBlocksOptions {
                include_end: false,
                ..InsertBlocksOptions::default()
            },
            "Block A",
            None,
        ),
        (count(0), "Block A", None),
        (
            InsertBlocksOptions {
                end_anchor: Some(BlockTarget::Text("Block A")),
                include_start: false,
                ..InsertBlocksOptions::default()
            },
            "Block A",
            Some(RefusalKind::TargetNotFound),
        ),
        (
            InsertBlocksOptions {
                end_anchor: Some(BlockTarget::Text("Block A")),
                ..InsertBlocksOptions::default()
            },
            "Block B",
            Some(RefusalKind::TargetNotFound),
        ),
        (
            InsertBlocksOptions {
                include_start: false,
                ..InsertBlocksOptions::default()
            },
            "Block C",
            Some(RefusalKind::TargetNotFound),
        ),
    ];
    for (options, start, kind) in cases {
        let err = insert(&mut doc, &source, start, "Destination anchor", options).unwrap_err();
        match kind {
            None => assert_eq!(err.kind(), ErrorKind::InvalidArgument, "{err}"),
            Some(kind) => assert_eq!(refusal_kind(&err), Some(kind), "{err}"),
        }
        assert_eq!(snapshot(&doc), before);
    }
}

#[test]
fn remaps_numbering_to_fresh_restarted_definitions() {
    let mut source = Document::new();
    let source_num = source.ensure_decimal_definition().unwrap();
    for text in ["First imported item", "Second imported item"] {
        source.add_paragraph(text, None).unwrap();
        source
            .apply_numbering(BlockTarget::Text(text), source_num, 0)
            .unwrap();
    }
    let mut doc = minimal();
    let destination_num = doc.ensure_decimal_definition().unwrap();
    let report = insert(
        &mut doc,
        &source,
        "First imported item",
        "Second body paragraph",
        count(2),
    )
    .unwrap();
    assert_eq!(source_num, 10);
    let new_id = report.numbering_map[&source_num];
    assert_eq!(new_id, 11);
    assert_ne!(new_id, destination_num);
    let numbered = doc.list_numbering().unwrap().numbered_paragraphs;
    let copied: Vec<i64> = numbered
        .iter()
        .filter(|p| p.text.contains("imported item"))
        .map(|p| p.num_id)
        .collect();
    assert_eq!(copied, [11, 11]);
}

#[test]
fn appends_ten_thousand_separate_lists_in_linear_time() {
    const LISTS: i64 = 10_000;
    let mut definitions = String::new();
    let mut body = String::new();
    for i in 0..LISTS {
        let id = 100 + i;
        definitions += &format!(
            "<w:abstractNum w:abstractNumId=\"{id}\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/>\
             <w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum>\
             <w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{id}\"/></w:num>"
        );
        body += &format!(
            "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{id}\"/></w:numPr></w:pPr>\
             <w:r><w:t>item</w:t></w:r></w:p>"
        );
    }
    let source = Pkg::base()
        .replace(
            "word/numbering.xml",
            "</w:numbering>",
            &format!("{definitions}</w:numbering>"),
        )
        .body(&body)
        .open();
    let mut doc = destination();
    let started = std::time::Instant::now();
    let report = doc
        .append_document(&source, &AppendOptions::default())
        .unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 20, "{LISTS} lists took {elapsed:?}");
    assert_eq!(report.numbering_map.len(), LISTS as usize);
    assert!(
        report
            .numbering_map
            .iter()
            .all(|(from, to)| *to == from - 90)
    );
}

fn numbering_part(inner: &str) -> String {
    format!(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n\
         <w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{inner}</w:numbering>"
    )
}

fn decimal_abstract(id: i64) -> String {
    format!(
        "<w:abstractNum w:abstractNumId=\"{id}\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/>\
         <w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/></w:lvl></w:abstractNum>"
    )
}

fn num(id: i64, abstract_id: i64) -> String {
    format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{abstract_id}\"/></w:num>")
}

fn numbered(text: &str, num_id: i64) -> String {
    format!(
        "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{num_id}\"/></w:numPr></w:pPr>\
         <w:r><w:t>{text}</w:t></w:r></w:p>"
    )
}

fn numbering_order(doc: &Document) -> Vec<String> {
    let xml = part_xml(doc, "word/numbering.xml");
    xml.split("<w:")
        .skip(1)
        .filter_map(|element| {
            let id = |attr: &str| {
                let value = element.split(&format!("{attr}=\"")).nth(1)?;
                Some(value[..value.find('"')?].to_string())
            };
            if element.starts_with("abstractNum ") {
                Some(format!("A{}", id("w:abstractNumId")?))
            } else if element.starts_with("num ") {
                Some(format!("n{}", id("w:numId")?))
            } else if element.starts_with("numIdMacAtCleanup") {
                Some("cleanup".to_string())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn imported_lists_keep_the_order_when_the_cleanup_marker_precedes_the_nums() {
    let destination = numbering_part(&format!(
        "{}<w:numIdMacAtCleanup w:val=\"0\"/>{}",
        decimal_abstract(0),
        num(1, 0)
    ));
    let source = numbering_part(&format!(
        "{}{}{}{}",
        decimal_abstract(5),
        decimal_abstract(6),
        num(7, 5),
        num(8, 6)
    ));
    let mut doc = Pkg::base()
        .put("word/numbering.xml", destination)
        .body(&p("Destination anchor"))
        .open();
    let source = Pkg::base()
        .put("word/numbering.xml", source)
        .body(&format!(
            "<w:tbl><w:tr><w:tc>{}{}</w:tc></w:tr></w:tbl>{}",
            numbered("first", 7),
            numbered("second", 8),
            p("after")
        ))
        .open();
    doc.append_document(&source, &AppendOptions::default())
        .unwrap();
    assert_eq!(
        numbering_order(&doc),
        ["A0", "A2", "n2", "n3", "cleanup", "A1", "n1"]
    );
}

#[test]
fn imports_and_renames_styles() {
    let style = |size: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"HouseTerm\"><w:name w:val=\"HouseTerm\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:sz w:val=\"{size}\"/></w:rPr></w:style>"
        )
    };
    let source = Pkg::base()
        .body("<w:p><w:pPr><w:pStyle w:val=\"HouseTerm\"/></w:pPr><w:r><w:t>Large-type clause.</w:t></w:r></w:p>")
        .style(&style("32"))
        .open();
    let mut doc = destination();
    let report = insert(
        &mut doc,
        &source,
        "Large-type clause.",
        "Destination anchor",
        count(1),
    )
    .unwrap();
    assert_eq!(report.imported_styles, ["HouseTerm"]);
    let mut doc = Pkg::base()
        .body(&p("Destination anchor"))
        .style(&style("18"))
        .open();
    let options = InsertBlocksOptions {
        styles: StylesMode::ImportRenamed,
        ..InsertBlocksOptions::default()
    };
    let report = insert(
        &mut doc,
        &source,
        "Large-type clause.",
        "Destination anchor",
        options,
    )
    .unwrap();
    let expected: BTreeMap<String, String> =
        [("HouseTerm".to_string(), "HouseTerm (imported)".to_string())].into();
    assert_eq!(report.renamed_styles, expected);
    assert_eq!(report.imported_styles, ["HouseTermImported"]);
    let styles = part_xml(&doc, "word/styles.xml");
    assert!(styles.contains("w:styleId=\"HouseTermImported\""));
    assert!(styles.contains("<w:name w:val=\"HouseTerm (imported)\"/>"));
    assert!(
        part_xml(&doc, "word/document.xml").contains("<w:pStyle w:val=\"HouseTermImported\"/>")
    );
    let mut doc = Pkg::base()
        .body(&p("Destination anchor"))
        .style(&style("18"))
        .open();
    let report = insert(
        &mut doc,
        &source,
        "Large-type clause.",
        "Destination anchor",
        count(1),
    )
    .unwrap();
    assert!(report.imported_styles.is_empty());
    assert_eq!(report.style_map["HouseTerm"], "HouseTerm");
}

#[test]
fn renames_colliding_bookmarks_and_remaps_refs() {
    let source = Pkg::base()
        .body(
            "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"Term\"/><w:r><w:t>the definition body</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>\
             <w:p><w:fldSimple w:instr=\" REF Term \\h \"><w:r><w:t>(cross-reference)</w:t></w:r></w:fldSimple></w:p>",
        )
        .open();
    let mut doc = minimal();
    let mut span = doc
        .find_one("perfectly ordinary", &FindOptions::default())
        .unwrap();
    doc.create_bookmark(&mut span, "Term").unwrap();
    let report = insert(
        &mut doc,
        &source,
        "the definition body",
        "Second body paragraph",
        count(2),
    )
    .unwrap();
    let expected: BTreeMap<String, String> =
        [("Term".to_string(), "Term_imported".to_string())].into();
    assert_eq!(report.bookmarks_renamed, expected);
    let xml = part_xml(&doc, "word/document.xml");
    assert!(xml.contains("w:name=\"Term_imported\""));
    assert!(xml.contains(" REF Term_imported \\h "));
    let names: Vec<String> = doc
        .bookmarks()
        .unwrap()
        .into_iter()
        .map(|b| b.name)
        .collect();
    assert_eq!(names, ["Term", "Term_imported"]);
}

#[test]
fn refuses_content_composition_cannot_carry_atomically() {
    let bodies = [
        "<w:p><w:r><w:t xml:space=\"preserve\">Embedded thing: </w:t></w:r><w:r><w:object/></w:r></w:p>",
        "<w:p><w:r><w:t>Embedded thing</w:t></w:r><w:ins w:id=\"1\" w:author=\"A\"><w:r><w:t>x</w:t></w:r></w:ins></w:p>",
        "<w:p><w:r><w:t>Embedded thing</w:t></w:r><w:r><w:footnoteReference w:id=\"1\"/></w:r></w:p>",
        "<w:p><w:r><w:t>Embedded thing</w:t></w:r><w:r><w:commentReference w:id=\"0\"/></w:r></w:p>",
        "<w:p><w:r><w:t>Embedded thing</w:t></w:r></w:p><w:customXml><w:p/></w:customXml><w:p><w:r><w:t>after</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"Undefined\"/></w:pPr><w:r><w:t>Embedded thing</w:t></w:r></w:p>",
        "<w:p><w:bookmarkStart w:id=\"x\" w:name=\"Bad\"/><w:r><w:t>Embedded thing</w:t></w:r><w:bookmarkEnd w:id=\"x\"/></w:p>",
        "<w:p><w:r><w:t>Embedded thing</w:t></w:r><w:fldSimple w:instr=\" REF Elsewhere \"/></w:p>",
    ];
    for body in bodies {
        let source = Pkg::base().body(body).open();
        let mut doc = destination();
        let before = snapshot(&doc);
        let options = InsertBlocksOptions {
            count: if body.contains("customXml") { 2 } else { 1 },
            ..InsertBlocksOptions::default()
        };
        let err = insert(
            &mut doc,
            &source,
            "Embedded thing",
            "Destination anchor",
            options,
        )
        .unwrap_err();
        assert_eq!(
            refusal_kind(&err),
            Some(RefusalKind::UnsupportedStructure),
            "{body}: {err}"
        );
        assert_eq!(snapshot(&doc), before, "{body}");
    }
}

#[test]
fn copies_images_as_new_deduplicated_parts() {
    let mut source = Document::new();
    source.add_paragraph("Before the picture.", None).unwrap();
    source.add_picture(&hex(TINY_PNG), None, None).unwrap();
    let mut doc = minimal();
    let report = insert(
        &mut doc,
        &source,
        "Before the picture.",
        "Second body paragraph",
        count(2),
    )
    .unwrap();
    assert_eq!(report.media_copied, ["word/media/image1.png"]);
    assert!(doc.package().part("word/media/image1.png").is_some());
    let (changed, added) = changed_parts(&doc);
    assert_eq!(
        changed,
        [
            "[Content_Types].xml",
            "word/_rels/document.xml.rels",
            "word/document.xml"
        ]
    );
    assert_eq!(added, ["word/media/image1.png"]);
    let report = insert(
        &mut doc,
        &source,
        "Before the picture.",
        "First body paragraph",
        count(2),
    )
    .unwrap();
    assert_eq!(report.media_copied, ["word/media/image1.png"]);
    assert!(doc.package().part("word/media/image2.png").is_none());
}

#[test]
fn recreates_external_hyperlinks() {
    let mut source = Document::new();
    source.add_paragraph("Visit the terms page", None).unwrap();
    let span = source
        .find_one("the terms page", &FindOptions::default())
        .unwrap();
    source
        .add_hyperlink(&span, "https://paper.example/terms")
        .unwrap();
    let mut doc = minimal();
    insert(
        &mut doc,
        &source,
        "the terms page",
        "Second body paragraph",
        count(1),
    )
    .unwrap();
    let rels = doc
        .package()
        .relationships_at("/word/document.xml")
        .unwrap();
    assert!(
        rels.iter()
            .any(|rel| rel.external && rel.target == "https://paper.example/terms")
    );
}

#[test]
fn appends_with_a_page_break_and_optionally_the_source_letterhead() {
    let source = Pkg::base()
        .body(&p("Appended body"))
        .header(
            "default",
            "<w:p><w:pPr><w:pStyle w:val=\"Header\"/></w:pPr><w:r><w:t>Source letterhead</w:t></w:r></w:p>",
        )
        .open();
    let mut doc = minimal();
    let report = doc
        .append_document(&source, &AppendOptions::default())
        .unwrap();
    assert_eq!(report.inserted_blocks, 1);
    let xml = part_xml(&doc, "word/document.xml");
    assert!(xml.contains("<w:br w:type=\"page\"/>"));
    assert!(doc.package().part("word/header1.xml").is_none());

    let mut doc = minimal();
    let options = AppendOptions {
        section: SectionStart::Continuous,
        headers: HeadersFrom::Source,
        ..AppendOptions::default()
    };
    doc.append_document(&source, &options).unwrap();
    let xml = part_xml(&doc, "word/document.xml");
    assert!(!xml.contains("w:type=\"page\""));
    assert!(xml.contains("<w:headerReference w:type=\"default\" r:id=\"rId9\"/>"));
    assert!(part_xml(&doc, "word/header1.xml").contains("Source letterhead"));
    let (changed, added) = changed_parts(&doc);
    assert_eq!(
        changed,
        [
            "[Content_Types].xml",
            "word/_rels/document.xml.rels",
            "word/document.xml"
        ]
    );
    assert_eq!(added, ["word/header1.xml"]);
}

#[test]
fn letterhead_refusal_after_the_body_compose_is_atomic() {
    let source = Pkg::base()
        .body(&p("Appended body"))
        .header("even", "<w:p><w:r><w:t>Even letterhead</w:t></w:r></w:p>")
        .replace(
            "word/settings.xml",
            "<w:characterSpacingControl",
            "<w:evenAndOddHeaders/><w:characterSpacingControl",
        )
        .open();
    let mut doc = Pkg::base()
        .body(&format!(
            "{}<w:p><w:pPr><w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr></w:pPr></w:p>",
            p("Destination anchor")
        ))
        .open();
    let before = snapshot(&doc);
    let options = AppendOptions {
        headers: HeadersFrom::Source,
        ..AppendOptions::default()
    };
    let err = doc.append_document(&source, &options).unwrap_err();
    assert_eq!(refusal_kind(&err), Some(RefusalKind::UnsupportedStructure));
    assert_eq!(err.reason(), "even_odd_document_wide");
    assert_eq!(snapshot(&doc), before);
}

#[test]
fn destination_handles_stay_fresh_and_foreign_handles_refuse() {
    let source = blocks_source(&["Source block"]);
    let mut doc = destination();
    let span = doc
        .find_one("Destination anchor", &FindOptions::default())
        .unwrap();
    let block = doc
        .blocks(View::Current)
        .unwrap()
        .into_iter()
        .find(|b| b.text == "Destination anchor")
        .unwrap();
    let options = InsertBlocksOptions::default();
    doc.insert_blocks_from(
        &source,
        BlockTarget::Text("Source block"),
        BlockTarget::Span(&span),
        &options,
    )
    .unwrap();
    doc.insert_blocks_from(
        &source,
        BlockTarget::Text("Source block"),
        BlockTarget::Block(&block),
        &options,
    )
    .unwrap();
    assert_eq!(
        texts(&doc),
        ["Destination anchor", "Source block", "Source block"]
    );
    let source_span = source
        .find_one("Source block", &FindOptions::default())
        .unwrap();
    let before = snapshot(&doc);
    let err = doc
        .insert_blocks_from(
            &source,
            BlockTarget::Text("Source block"),
            BlockTarget::Span(&source_span),
            &options,
        )
        .unwrap_err();
    assert_eq!(refusal_kind(&err), Some(RefusalKind::BoundaryViolation));
    let err = doc
        .insert_blocks_from(
            &source,
            BlockTarget::Span(&span),
            BlockTarget::Span(&span),
            &options,
        )
        .unwrap_err();
    assert_eq!(refusal_kind(&err), Some(RefusalKind::BoundaryViolation));
    assert_eq!(snapshot(&doc), before);
    let historical = doc
        .find_one(
            "Destination anchor",
            &FindOptions {
                view: View::Original,
                ..FindOptions::default()
            },
        )
        .unwrap();
    let err = doc
        .insert_blocks_from(
            &source,
            BlockTarget::Text("Source block"),
            BlockTarget::Span(&historical),
            &options,
        )
        .unwrap_err();
    assert_eq!(err.reason(), "historical_view_target");
    let source_historical = source
        .find_one(
            "Source block",
            &FindOptions {
                view: View::All,
                ..FindOptions::default()
            },
        )
        .unwrap();
    doc.insert_blocks_from(
        &source,
        BlockTarget::Span(&source_historical),
        BlockTarget::Text("Destination anchor"),
        &options,
    )
    .unwrap();
}

#[test]
fn arms_fields_and_reallocates_control_ids() {
    let source = Pkg::base()
        .body(
            "<w:sdt><w:sdtPr><w:id w:val=\"2\"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>First imported control</w:t></w:r></w:p></w:sdtContent></w:sdt>\
             <w:sdt><w:sdtPr><w:id w:val=\"1\"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Second imported control</w:t></w:r><w:fldSimple w:instr=\" PAGE \"/></w:p></w:sdtContent></w:sdt>",
        )
        .open();
    let mut doc = Pkg::base()
        .body("<w:sdt><w:sdtPr><w:id w:val=\"1\"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Existing control</w:t></w:r></w:p></w:sdtContent></w:sdt>")
        .open();
    let options = AppendOptions {
        section: SectionStart::Continuous,
        ..AppendOptions::default()
    };
    let report = doc.append_document(&source, &options).unwrap();
    assert_eq!(report.inserted_blocks, 2);
    let xml = part_xml(&doc, "word/document.xml");
    let ids: Vec<&str> = xml
        .match_indices("<w:id w:val=\"")
        .map(|(i, m)| &xml[i + m.len()..i + m.len() + 1])
        .collect();
    assert_eq!(ids, ["1", "2", "3"]);
    assert!(part_xml(&doc, "word/settings.xml").contains("<w:updateFields w:val=\"true\"/>"));
}

#[test]
fn a_source_without_styles_is_read_but_never_modified() {
    let source = Document::open_bytes(
        &minimal_package_with(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>Plain source</w:t></w:r></w:p></w:body></w:document>",
        ),
        &Limits::default(),
    )
    .unwrap();
    let source_before = snapshot(&source);
    let mut doc = destination();
    let report = doc
        .append_document(
            &source,
            &AppendOptions {
                section: SectionStart::Continuous,
                ..AppendOptions::default()
            },
        )
        .unwrap();
    assert_eq!(report.inserted_blocks, 1);
    assert_eq!(snapshot(&source), source_before);
    assert!(source.package().part("word/styles.xml").is_none());
}

#[test]
fn modes_parse_upstream_tokens() {
    assert_eq!(
        StylesMode::parse("import_renamed").unwrap(),
        StylesMode::ImportRenamed
    );
    assert_eq!(
        SectionStart::parse("continuous").unwrap(),
        SectionStart::Continuous
    );
    assert_eq!(HeadersFrom::parse("source").unwrap(), HeadersFrom::Source);
    for err in [
        StylesMode::parse("steal").unwrap_err(),
        SectionStart::parse("fancy").unwrap_err(),
        HeadersFrom::parse("both").unwrap_err(),
    ] {
        assert_eq!(err.kind(), ErrorKind::InvalidArgument);
    }
}
