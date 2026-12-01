//! `layout --stories`'s bound on what it lists.

use crate::commands::write_stories;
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

/// `pages` pages, each repeating the header's anchored object, whose wrap
/// polygon has `points` points.
fn document(pages: usize, points: usize) -> docrs::Document {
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
    let parts = [
        (
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/></Types>"#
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
                r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/header" Target="header1.xml"/></Relationships>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body><w:p/>{page_break}<w:sectPr><w:headerReference w:type="default" r:id="rId1"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            "word/header1.xml",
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
    let mut out = Vec::new();
    write_stories(&mut out, &txn, &main, &fonts, None, json_mode, budget)?;
    Ok(String::from_utf8(out).unwrap())
}

/// Each page lists the header's object with all its points again, so the
/// report grows with pages times points; past `budget` it is refused.
#[test]
fn a_header_polygon_repeated_on_every_page_is_charged_on_each() {
    let document = document(5, 100);
    let report: serde_json::Value =
        serde_json::from_str(&stories(&document, true, 10_000).unwrap()).unwrap();
    let pages = report["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 5);
    let per_page: Vec<u64> = pages
        .iter()
        .map(|page| {
            let objects = page["objects"].as_array().unwrap();
            let points: usize = objects
                .iter()
                .map(|o| o["polygon"].as_array().unwrap().len())
                .sum();
            (page["lines"].as_array().unwrap().len() + objects.len() + points) as u64
        })
        .collect();
    assert!(per_page.iter().all(|&items| items > 100), "{per_page:?}");
    let total: u64 = per_page.iter().sum();
    assert!(stories(&document, true, total).is_ok());
    let error = stories(&document, true, total - 1).unwrap_err();
    assert_eq!(error.reason(), "max_stories_items");
    assert_eq!(error.code(), "resource_limit");
    let limit = error.limit_exceeded().unwrap();
    assert_eq!((limit.allowed, limit.observed), (total - 1, total));
    assert!(
        error.message().contains("page 5 passes it"),
        "{}",
        error.message()
    );
    let early = stories(&document, false, per_page[0]).unwrap_err();
    assert!(
        early.message().contains("page 2 passes it"),
        "{}",
        early.message()
    );
}

/// Pages kept as text print as the whole report does at once: compact
/// with `schema_version` under `--json`, pretty without.
#[test]
fn the_report_prints_as_one_value_would() {
    for pages in [1, 3] {
        let document = document(pages, 4);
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
