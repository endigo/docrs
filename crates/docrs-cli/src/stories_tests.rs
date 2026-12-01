//! `layout --stories`'s bound on what it lists.

use crate::commands::{stories_report, write_pretty, write_stories};
use crate::fonts::Loaded;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// A ZIP of `parts`, stored.
fn zip(parts: &[(&str, String)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in parts {
        let crc = crc32fast::hash(data.as_bytes());
        let header = |sig: u32, central: bool| {
            let mut h = sig.to_le_bytes().to_vec();
            if central {
                h.extend(20u16.to_le_bytes());
            }
            h.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            h.extend(crc.to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            h
        };
        let mut entry = header(0x0201_4b50, true);
        entry.extend([0; 10]);
        entry.extend((out.len() as u32).to_le_bytes());
        entry.extend(name.as_bytes());
        central.extend(entry);
        out.extend(header(0x0403_4b50, false));
        out.extend(name.as_bytes());
        out.extend(data.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]);
    out.extend((parts.len() as u16).to_le_bytes());
    out.extend((parts.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    out
}

/// `pages` pages, each repeating the header `header` (a part name under
/// `word/`) and its anchored object, whose wrap polygon has `points` points.
fn document(pages: usize, points: usize, header: &str) -> docrs::Document {
    let polygon: String = (0..points)
        .map(|i| {
            format!(
                r#"<wp:lineTo x="{}" y="{}"/>"#,
                21600 - i % 2,
                i * 21600 / points
            )
        })
        .collect();
    let anchor = format!(
        r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="762000" cy="762000"/><wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="1"><wp:start x="0" y="0"/>{polygon}</wp:wrapPolygon></wp:wrapTight><wp:docPr id="1" name="Shape"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"/></a:graphic></wp:anchor></w:drawing></w:r>"#
    );
    let page_break = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#.repeat(pages - 1);
    let header_part = format!("word/{header}");
    let parts = [
        (
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/{header}" ContentType="{CT}.header+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            format!(
                r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/header" Target="{header}"/></Relationships>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body><w:p/>{page_break}<w:sectPr><w:headerReference w:type="default" r:id="rId1"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            header_part.as_str(),
            format!(
                r#"<w:hdr xmlns:w="{W}" xmlns:wp="{WP}" xmlns:a="{A}"><w:p>{anchor}</w:p></w:hdr>"#
            ),
        ),
    ];
    docrs::Document::open_bytes(&zip(&parts), &docrs::Limits::default()).unwrap()
}

fn stories(document: &docrs::Document, json_mode: bool, budget: u64) -> docrs::Result<String> {
    let fonts = Loaded {
        set: Default::default(),
        files: Vec::new(),
        skipped: Vec::new(),
    };
    let txn = docrs::txn::Txn::new(document);
    let main = document.package().main_part_name().to_string();
    let report = stories_report(&txn, &main, &fonts, None, budget)?;
    let mut out = Vec::new();
    write_stories(&mut out, &report, json_mode).unwrap();
    Ok(String::from_utf8(out).unwrap())
}

/// Each page's compact text, as the report keeps it.
fn page_bytes(document: &docrs::Document) -> Vec<u64> {
    let report: serde_json::Value =
        serde_json::from_str(&stories(document, true, u64::MAX).unwrap()).unwrap();
    let pages = report["pages"].as_array().unwrap();
    pages
        .iter()
        .map(|page| page.to_string().len() as u64)
        .collect()
}

fn refused_on(document: &docrs::Document, budget: u64) -> (u32, u64) {
    let error = stories(document, true, budget).unwrap_err();
    assert_eq!(
        (error.reason(), error.code()),
        ("max_stories_bytes", "resource_limit")
    );
    let limit = error.limit_exceeded().unwrap();
    assert_eq!(limit.allowed, budget);
    let page = error.message().split("page ").nth(1).unwrap();
    let page = page.split(' ').next().unwrap().parse().unwrap();
    (page, limit.observed)
}

/// Each page lists the header's object with all its points again; the
/// report keeps the pages' text up to the budget and refuses past it.
#[test]
fn a_header_polygon_repeated_on_every_page_is_charged_on_each() {
    let document = document(5, 100, "header1.xml");
    let bytes = page_bytes(&document);
    assert_eq!(bytes.len(), 5);
    assert!(bytes.iter().all(|&b| b > 100 * 10), "{bytes:?}");
    let total: u64 = bytes.iter().sum();
    assert!(stories(&document, true, total).is_ok());
    assert_eq!(refused_on(&document, total - 1), (5, total));
    assert_eq!(refused_on(&document, bytes[0]).0, 2);
}

/// Objects and their points are written without a value each, in the key
/// order and format a whole value prints in.
#[test]
fn a_page_prints_as_a_whole_value_would() {
    let text = stories(&document(2, 50, "header1.xml"), true, u64::MAX).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(text.contains(r#""polygon":[[0.0,0.0],"#), "{text}");
    assert_eq!(text, format!("{value}\n"));
}

/// A page whose points alone pass the budget is refused before it is built.
#[test]
fn a_page_is_refused_by_its_least_size_first() {
    let document = document(1, 1000, "header1.xml");
    let (page, observed) = refused_on(&document, 5000);
    assert_eq!(page, 1);
    assert!(
        observed > 5000 && observed < page_bytes(&document)[0],
        "{observed}"
    );
}

/// A long header part name is printed again on every page, and charged.
#[test]
fn a_long_header_part_name_is_charged_on_every_page() {
    let name = format!("{}.xml", "h".repeat(2000));
    let document = document(4, 0, &name);
    let bytes = page_bytes(&document);
    assert!(bytes.iter().all(|&b| b > 2000), "{bytes:?}");
    let three: u64 = bytes[..3].iter().sum();
    assert_eq!(refused_on(&document, three).0, 4);
}

/// Pages kept as text print as the whole report does at once: compact
/// with `schema_version` under `--json`, pretty without.
#[test]
fn the_report_prints_as_one_value_would() {
    for pages in [1, 3] {
        let document = document(pages, 4, "header1.xml");
        let compact = stories(&document, true, u64::MAX).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&compact).unwrap();
        assert_eq!(compact, format!("{value}\n"));
        assert_eq!(value["schema_version"], 1);
        value.as_object_mut().unwrap().remove("schema_version");
        let pretty = stories(&document, false, u64::MAX).unwrap();
        assert_eq!(
            pretty,
            format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
        );
    }
}

/// A page prints as `serde_json`'s pretty printer would, strings with
/// brackets, commas, colons and escapes included.
#[test]
fn a_page_prints_pretty_without_being_parsed() {
    let page = serde_json::json!({
        "part": "word/a\"{[,:]}\\\"\u{1}é.xml",
        "empty": {"list": [], "map": {}},
        "lines": [{"top": 1.5, "x": null, "in_table": false}, [1, [2, []]]],
    });
    let mut out = Vec::new();
    write_pretty(&mut out, &page.to_string()).unwrap();
    let expected: Vec<String> = serde_json::to_string_pretty(&page)
        .unwrap()
        .lines()
        .map(|line| format!("    {line}"))
        .collect();
    assert_eq!(String::from_utf8(out).unwrap(), expected.join("\n"));
}
