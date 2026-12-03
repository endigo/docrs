//! Layout estimation contracts: fonts embedded in the document take
//! precedence over the bundled metrics table; Word for Mac's pagination
//! rules measured against Word (tools/layout/README.md).

mod support;

use docrs::layout::{LineRecord, Record, RowRecord, fonts::deobfuscate, layout};
use docrs::txn::Txn;
use docrs::{Document, Limits};
use support::*;

/// A TrueType font with only the tables layout reads: 1000 units per em,
/// the given hhea ascender and descender, and every printable ASCII
/// character 500 units wide.
fn tiny_font(ascender: i16, descender: i16) -> Vec<u8> {
    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[4..6].copy_from_slice(&ascender.to_be_bytes());
    hhea[6..8].copy_from_slice(&(-descender).to_be_bytes());
    hhea[34..36].copy_from_slice(&2u16.to_be_bytes());
    let hmtx: Vec<u8> = [0u16, 0, 500, 0]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    // cmap format 4: U+0020-007E to glyph 1, then the closing segment.
    let mut sub = Vec::new();
    for v in [4u16, 32, 0, 4, 4, 1, 0, 0x7E, 0xFFFF, 0, 0x20, 0xFFFF] {
        sub.extend(v.to_be_bytes());
    }
    for v in [1u16.wrapping_sub(0x20), 1, 0, 0] {
        sub.extend(v.to_be_bytes());
    }
    let mut cmap = Vec::new();
    for v in [0u16, 1, 3, 1] {
        cmap.extend(v.to_be_bytes());
    }
    cmap.extend(12u32.to_be_bytes());
    cmap.extend(sub);
    let tables: [(&[u8; 4], Vec<u8>); 4] = [
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
    ];
    let mut out = vec![0, 1, 0, 0];
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0u8; 6]);
    let mut offset = 12 + 16 * tables.len();
    let mut data: Vec<u8> = Vec::new();
    for (tag, table) in &tables {
        out.extend(*tag);
        out.extend(0u32.to_be_bytes());
        out.extend((offset as u32).to_be_bytes());
        out.extend((table.len() as u32).to_be_bytes());
        offset += table.len();
        data.extend(table);
    }
    out.extend(data);
    out
}

const KEY: &str = "{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0}";

/// Two Arial 10-point paragraphs, with `font` embedded as Arial.
/// Single spacing for packages with no styles part, which Word spaces out.
const SINGLE: &str = "<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>";

fn package(font: &[u8]) -> Vec<u8> {
    package_as(font, "Arial")
}

fn package_as(font: &[u8], family: &str) -> Vec<u8> {
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let run = format!(
        "<w:r><w:rPr><w:rFonts w:ascii=\"{family}\" w:hAnsi=\"{family}\"/><w:sz w:val=\"20\"/></w:rPr><w:t>Text</w:t></w:r>"
    );
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{w}\"><w:body><w:p>{SINGLE}{run}</w:p><w:p>{SINGLE}{run}</w:p></w:body></w:document>"
    );
    let font_table = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:fonts xmlns:w=\"{w}\" xmlns:r=\"{r}\"><w:font w:name=\"{family}\"><w:family w:val=\"swiss\"/><w:embedRegular r:id=\"rId1\" w:fontKey=\"{KEY}\"/></w:font></w:fonts>"
    );
    let ct = CT_XML.replace(
        "</Types>",
        "<Default Extension=\"odttf\" ContentType=\"application/vnd.openxmlformats-officedocument.obfuscatedFont\"/><Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/></Types>",
    );
    let rels = |ty: &str, target: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{r}/{ty}\" Target=\"{target}\"/></Relationships>"
        )
    };
    let obfuscated = deobfuscate(font, KEY).unwrap();
    build_zip(&[
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new(
            "word/_rels/document.xml.rels",
            rels("fontTable", "fontTable.xml").as_bytes(),
        ),
        RawMember::new("word/fontTable.xml", font_table.as_bytes()),
        RawMember::new(
            "word/_rels/fontTable.xml.rels",
            rels("font", "fonts/font1.odttf").as_bytes(),
        ),
        RawMember::new("word/fonts/font1.odttf", &obfuscated),
    ])
}

#[test]
fn an_embedded_font_is_measured_before_the_bundled_table() {
    // Ascender 2 em + descender 1 em: 30-point lines at 10 points, where
    // the bundled Arial gives 11.5.
    let doc = Document::open_bytes(&package(&tiny_font(2000, 1000)), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let estimate = layout(&txn, &main, Vec::new()).unwrap();
    assert_eq!(estimate.embedded_fonts, ["Arial"]);
    assert!(estimate.missing_fonts.is_empty());
    let pitch = estimate.placed[1].y - estimate.placed[0].y;
    assert!((pitch - 30.0).abs() < 1e-6, "{pitch}");

    let doc = Document::open_bytes(&package(b"not a font"), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let estimate = layout(&txn, &main, Vec::new()).unwrap();
    assert!(estimate.embedded_fonts.is_empty());
    let pitch = estimate.placed[1].y - estimate.placed[0].y;
    assert!((pitch - 11.499).abs() < 0.01, "{pitch}");
}

#[cfg(feature = "pdf")]
#[test]
fn an_embedded_font_list_is_drawn_as_itself() {
    let name = "Brand-SemiBold;Calibri";
    let doc = Document::open_bytes(
        &package_as(&tiny_font(2000, 1000), name),
        &Limits::default(),
    )
    .unwrap();
    let used = docrs::pdf::used_fonts(&doc).unwrap();
    let face = used.iter().find(|u| u.family == name).unwrap();
    assert!(face.embedded);
    assert_eq!(face.resolved, name);
}

fn sfnt(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 1, 0, 0];
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0u8; 6]);
    let mut offset = 12 + 16 * tables.len();
    for (tag, table) in tables {
        out.extend(*tag);
        out.extend(0u32.to_be_bytes());
        out.extend((offset as u32).to_be_bytes());
        out.extend((table.len() as u32).to_be_bytes());
        offset += table.len();
    }
    for (_, table) in tables {
        out.extend(table);
    }
    out
}

/// A font mapping every code point, U+0000-10FFFF, in format 12 groups.
fn full_unicode_font() -> Vec<u8> {
    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[34..36].copy_from_slice(&1u16.to_be_bytes());
    let starts: Vec<u32> = (0..0x11_0000).step_by(0xFFFF).collect();
    let mut cmap = Vec::new();
    for v in [0u16, 1, 3, 10] {
        cmap.extend(v.to_be_bytes());
    }
    cmap.extend(12u32.to_be_bytes());
    cmap.extend([0, 12, 0, 0]);
    cmap.extend((16 + 12 * starts.len() as u32).to_be_bytes());
    cmap.extend([0u8; 4]);
    cmap.extend((starts.len() as u32).to_be_bytes());
    for start in starts {
        for v in [start, (start + 0xFFFE).min(0x10_FFFF), 0] {
            cmap.extend(v.to_be_bytes());
        }
    }
    sfnt(&[
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![1, 244, 0, 0]),
        (b"maxp", vec![0, 0, 0x50, 0, 0xFF, 0xFF]),
    ])
}

/// `fonts` font table entries, each embedding `font` from one of `parts`
/// parts; with `keyed`, each under a different font key.
fn embedding_package(font: &[u8], fonts: usize, parts: usize, keyed: bool) -> Vec<u8> {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\"><w:body><w:p><w:r><w:t>Text</w:t></w:r></w:p></w:body></w:document>"
    );
    let entries: String = (0..fonts)
        .map(|i| {
            let key = if keyed {
                format!(" w:fontKey=\"{{{i:08X}-0000-0000-0000-000000000000}}\"")
            } else {
                String::new()
            };
            format!(
                "<w:font w:name=\"F{i}\"><w:embedRegular r:id=\"rId{}\"{key}/></w:font>",
                i % parts
            )
        })
        .collect();
    let font_table = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:fonts xmlns:w=\"{W}\" xmlns:r=\"{r}\">{entries}</w:fonts>"
    );
    let font_rels: String = (0..parts)
        .map(|j| {
            format!(
                "<Relationship Id=\"rId{j}\" Type=\"{r}/font\" Target=\"fonts/font{j}.odttf\"/>"
            )
        })
        .collect();
    let relationships = |inner: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{inner}</Relationships>"
        )
    };
    let ct = CT_XML.replace(
        "</Types>",
        "<Default Extension=\"odttf\" ContentType=\"application/vnd.openxmlformats-officedocument.obfuscatedFont\"/><Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/></Types>",
    );
    let document_rels = relationships(&format!(
        "<Relationship Id=\"rId1\" Type=\"{r}/fontTable\" Target=\"fontTable.xml\"/>"
    ));
    let font_rels = relationships(&font_rels);
    let names: Vec<String> = (0..parts)
        .map(|j| format!("word/fonts/font{j}.odttf"))
        .collect();
    let mut members = vec![
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", document_rels.as_bytes()),
        RawMember::new("word/fontTable.xml", font_table.as_bytes()),
        RawMember::new("word/_rels/fontTable.xml.rels", font_rels.as_bytes()),
    ];
    members.extend(names.iter().map(|name| RawMember::new(name, font)));
    build_zip(&members)
}

fn layout_of(package: &[u8]) -> docrs::layout::Layout {
    let doc = Document::open_bytes(package, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    layout(&txn, &main, Vec::new()).unwrap()
}

#[test]
fn one_font_embedded_a_thousand_times_is_read_once() {
    let package = embedding_package(&full_unicode_font(), 1000, 1, false);
    assert!(package.len() < 8 * 1024, "{}", package.len());
    let started = std::time::Instant::now();
    assert_eq!(layout_of(&package).embedded_fonts.len(), 1000);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn a_large_part_under_many_font_keys_is_copied_once() {
    let package = embedding_package(&vec![0; 64 << 20], 2000, 1, true);
    let started = std::time::Instant::now();
    assert!(layout_of(&package).embedded_fonts.is_empty());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn embedded_fonts_share_one_budget_and_report_what_it_leaves_unread() {
    let estimate = layout_of(&embedding_package(&full_unicode_font(), 8, 8, false));
    assert_eq!(estimate.embedded_fonts, ["F0", "F1", "F2", "F3"]);
    assert_eq!(estimate.missing_fonts, ["F4", "F5", "F6", "F7"]);
}

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[test]
fn missing_fonts_name_the_families_word_tries_for_them() {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let runs: String = [
        "w:ascii=\"Brand-SemiBold;Calibri\"",
        "w:ascii=\"Brand;Calibri\"",
        "w:ascii=\"Brand\"",
        "w:asciiTheme=\"majorHAnsi\"",
    ]
    .iter()
    .map(|font| format!("<w:p><w:r><w:rPr><w:rFonts {font}/></w:rPr><w:t>Text</w:t></w:r></w:p>"))
    .collect();
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\"><w:body>{runs}</w:body></w:document>"
    );
    let font_table = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:fonts xmlns:w=\"{W}\"><w:font w:name=\"Brand-SemiBold;Calibri\"><w:altName w:val=\"Cambria\"/><w:family w:val=\"roman\"/></w:font><w:font w:name=\"Brand;Calibri\"><w:altName w:val=\"Brand Text\"/><w:family w:val=\"swiss\"/></w:font><w:font w:name=\"Brand\"><w:altName w:val=\"Brand Text\"/></w:font><w:font w:name=\"Brand Theme\"><w:altName w:val=\"Brand Text\"/></w:font></w:fonts>"
    );
    let theme = "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:themeElements><a:fontScheme name=\"t\"><a:majorFont><a:latin typeface=\"Brand Theme\"/></a:majorFont><a:minorFont><a:latin typeface=\"Arial\"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>";
    let ct = CT_XML.replace(
        "</Types>",
        "<Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/><Override PartName=\"/word/theme.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>",
    );
    let document_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{r}/fontTable\" Target=\"fontTable.xml\"/><Relationship Id=\"rId2\" Type=\"{r}/theme\" Target=\"theme.xml\"/></Relationships>"
    );
    let package = build_zip(&[
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", document_rels.as_bytes()),
        RawMember::new("word/fontTable.xml", font_table.as_bytes()),
        RawMember::new("word/theme.xml", theme.as_bytes()),
    ]);
    let estimate = layout_of(&package);
    assert_eq!(
        estimate.missing_fonts,
        ["Brand;Calibri", "Brand", "Brand Theme"]
    );
    let candidates: Vec<(&str, Vec<&str>)> = estimate
        .missing_font_candidates
        .iter()
        .map(|font| {
            let families = font.candidates.iter().map(String::as_str).collect();
            (font.name.as_str(), families)
        })
        .collect();
    assert_eq!(
        candidates,
        [
            (
                "Brand;Calibri",
                vec!["Brand;Calibri", "Brand Text", "Calibri"]
            ),
            ("Brand", vec!["Brand", "Brand Text"]),
            ("Brand Theme", vec!["Brand Theme", "Brand Text"]),
        ]
    );
}

const SECT_PR: &str = "<w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"0\" w:footer=\"0\" w:gutter=\"0\"/>";

/// A package with `body` and `styles` (inner XML of `w:styles`).
fn styled_package(body: &str, styles: &str) -> Vec<u8> {
    package_with(
        &format!("{body}<w:sectPr>{SECT_PR}</w:sectPr>"),
        styles,
        None,
    )
}

fn package_with(body: &str, styles: &str, settings: Option<&str>) -> Vec<u8> {
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\"><w:body>{body}</w:body></w:document>"
    );
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles xmlns:w=\"{W}\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>{styles}</w:styles>"
    );
    let override_for = |part: &str, kind: &str| {
        format!(
            "<Override PartName=\"/word/{part}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml\"/>"
        )
    };
    let rel = |id: &str, kind: &str| {
        format!(
            "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" Target=\"{kind}.xml\"/>"
        )
    };
    let mut overrides = override_for("styles", "styles");
    let mut rels = rel("rId1", "styles");
    let settings = settings.map(|inner| {
        overrides += &override_for("settings", "settings");
        rels += &rel("rId2", "settings");
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"{W}\">{inner}</w:settings>"
        )
    });
    let ct = CT_XML.replace("</Types>", &format!("{overrides}</Types>"));
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>"
    );
    let mut members = vec![
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/styles.xml", styles.as_bytes()),
    ];
    if let Some(settings) = &settings {
        members.push(RawMember::new("word/settings.xml", settings.as_bytes()));
    }
    build_zip(&members)
}

fn estimate(body: &str, styles: &str) -> docrs::layout::Layout {
    estimate_with(body, styles, None)
}

fn estimate_with(body: &str, styles: &str, settings: Option<&str>) -> docrs::layout::Layout {
    let package = package_with(
        &format!("{body}<w:sectPr>{SECT_PR}</w:sectPr>"),
        styles,
        settings,
    );
    let doc = Document::open_bytes(&package, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    layout(&txn, &main, Vec::new()).unwrap()
}

fn para(text: &str, ppr: &str) -> String {
    format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

#[test]
fn widow_control_applies_unless_turned_off() {
    // 50 one-line paragraphs (Arial 11: 12.65 points) fill 632 of the
    // 648-point body, room for one line; a three-line paragraph then moves
    // whole with widow control (absent counts as on) and leaves one line
    // behind without.
    let fill: String = (0..50).map(|i| para(&format!("line {i}"), "")).collect();
    let long = "word ".repeat(40);
    for (ppr, next_page) in [("", 2), ("<w:widowControl w:val=\"0\"/>", 1)] {
        let body = format!("{fill}{}", para(&long, ppr));
        let estimate = estimate(&body, "");
        assert_eq!(estimate.placed[50].page, next_page, "{ppr:?}");
    }
}

/// `bl01`-`bl15` (Word for Mac 16.115): space in lines is hundredths of a
/// 12 pt line whatever the font size, over the points unless zero, below
/// automatic spacing, and collapses with the space after above.
#[test]
fn space_in_lines_is_hundredths_of_twelve_points() {
    let gap = |spacing: &str, size: u32, after_above: &str| {
        let exact = "w:line=\"240\" w:lineRule=\"exact\"";
        let above = para(
            "above",
            &format!("<w:spacing w:after=\"{after_above}\" {exact}/>"),
        );
        let below = format!(
            "<w:p><w:pPr><w:spacing {spacing} {exact}/></w:pPr><w:r><w:rPr><w:sz w:val=\"{size}\"/></w:rPr><w:t>below</w:t></w:r></w:p>"
        );
        let placed = estimate(&format!("{above}{below}"), "").placed;
        placed[1].y - placed[0].y - 12.0
    };
    for (spacing, size, after_above, expected) in [
        ("w:beforeLines=\"100\"", 24, "0", 12.0),
        ("w:beforeLines=\"100\"", 40, "0", 12.0),
        ("w:before=\"60\" w:beforeLines=\"60\"", 20, "0", 7.2),
        ("w:before=\"240\" w:beforeLines=\"0\"", 24, "0", 12.0),
        ("w:before=\"60\" w:beforeLines=\"60\"", 24, "60", 7.2),
        ("w:before=\"60\" w:beforeLines=\"60\"", 24, "180", 9.0),
        (
            "w:beforeLines=\"60\" w:beforeAutospacing=\"1\"",
            24,
            "0",
            14.0,
        ),
    ] {
        let found = gap(spacing, size, after_above);
        assert!((found - expected).abs() < 0.01, "{spacing} {size}: {found}");
    }
    let after = |spacing: &str| {
        let first = para(
            "one",
            &format!("<w:spacing {spacing} w:line=\"240\" w:lineRule=\"exact\"/>"),
        );
        let placed = estimate(&format!("{first}{}", para("two", "")), "").placed;
        placed[1].y - placed[0].y - 12.0
    };
    assert!((after("w:after=\"60\" w:afterLines=\"60\"") - 7.2).abs() < 0.01);
}

/// `rv178-lines-m12`, `-m15` (Word for Mac 16.115): space in lines cascades
/// through styles and the paragraph apart from the points, and the lines,
/// unless they resolve to zero, replace the points whichever level set
/// each.
#[test]
fn space_in_lines_cascades_apart_from_the_points() {
    let style = |id: &str, based: &str, spacing: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/><w:basedOn w:val=\"{based}\"/><w:pPr><w:spacing {spacing}/></w:pPr></w:style>"
        )
    };
    let exact = "w:line=\"240\" w:lineRule=\"exact\"";
    let gap = |parent: &str, child: &str, own: &str, above: bool| {
        let styles = style("Parent", "Normal", parent) + &style("Child", "Parent", child);
        let case = para(
            "case",
            &format!("<w:pStyle w:val=\"Child\"/><w:spacing {own} {exact}/>"),
        );
        let plain = para("plain", &format!("<w:spacing {exact}/>"));
        let body = if above {
            format!("{plain}{case}")
        } else {
            format!("{case}{plain}")
        };
        let placed = estimate(&body, &styles).placed;
        placed[1].y - placed[0].y - 12.0
    };
    for (case, parent, child, own, above, expected) in [
        (
            "L1",
            "w:beforeLines=\"100\"",
            "",
            "w:before=\"60\"",
            true,
            12.0,
        ),
        (
            "L2",
            "w:beforeLines=\"100\"",
            "",
            "w:before=\"0\"",
            true,
            12.0,
        ),
        (
            "L3",
            "w:beforeLines=\"100\"",
            "",
            "w:beforeLines=\"0\"",
            true,
            0.0,
        ),
        (
            "L4",
            "w:before=\"480\"",
            "",
            "w:beforeLines=\"50\"",
            true,
            6.0,
        ),
        (
            "L5",
            "w:beforeLines=\"100\"",
            "w:before=\"480\"",
            "",
            true,
            12.0,
        ),
        (
            "L6",
            "w:before=\"480\" w:beforeLines=\"100\"",
            "w:beforeLines=\"0\"",
            "",
            true,
            24.0,
        ),
        (
            "L7",
            "w:afterLines=\"100\"",
            "",
            "w:after=\"60\"",
            false,
            12.0,
        ),
        (
            "L8",
            "w:afterLines=\"100\"",
            "",
            "w:after=\"0\"",
            false,
            12.0,
        ),
    ] {
        let found = gap(parent, child, own, above);
        assert!((found - expected).abs() < 0.01, "{case}: {found}");
    }
}

/// `cw00`-`cw05`, `rv178-col-two-listed` (Word for Mac 16.115): a
/// section's one column, listed with `w:equalWidth` off, sets the body's
/// width from the left margin, past the right margin or short of it, and a
/// right-aligned table follows it; with `w:num` 1 the first listed counts.
/// Listed otherwise, or without a width, it is ignored.
#[test]
fn a_lone_unequal_column_sets_the_body_width() {
    let ends = |cols: &str, left: u32| {
        let table = format!(
            r#"<w:tbl><w:tblPr><w:jc w:val="right"/><w:tblW w:w="2000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
            para("cell", "")
        );
        let sect = SECT_PR.replace("w:left=\"1440\"", &format!("w:left=\"{left}\""));
        let body = format!(
            "{}{table}<w:sectPr>{sect}{cols}</w:sectPr>",
            para("right", "<w:jc w:val=\"right\"/>")
        );
        let doc = Document::open_bytes(&package_with(&body, "", None), &Limits::default()).unwrap();
        let records = records_of(&doc);
        let line = text_lines(&records).find(|l| l.text == "right").unwrap();
        let row = row_parts(&records).next().unwrap();
        (line.x + line.width, row.x + row.width)
    };
    let (_, control_row) = ends("", 1440);
    for (cols, left, expected) in [
        ("", 1440, 540.0),
        (
            r#"<w:cols w:equalWidth="0"><w:col w:w="10080"/></w:cols>"#,
            1440,
            576.0,
        ),
        (
            r#"<w:cols w:equalWidth="0"><w:col w:w="7200"/></w:cols>"#,
            1440,
            432.0,
        ),
        (
            r#"<w:cols w:equalWidth="0"><w:col w:w="10080"/></w:cols>"#,
            2160,
            612.0,
        ),
        (
            r#"<w:cols w:num="1" w:equalWidth="0"><w:col w:w="10080"/><w:col w:w="2000"/></w:cols>"#,
            1440,
            576.0,
        ),
        (r#"<w:cols><w:col w:w="10080"/></w:cols>"#, 1440, 540.0),
        (
            r#"<w:cols w:equalWidth="1"><w:col w:w="10080"/></w:cols>"#,
            1440,
            540.0,
        ),
        (
            r#"<w:cols w:equalWidth="0"><w:col w:w="0"/></w:cols>"#,
            1440,
            540.0,
        ),
    ] {
        let (line, row) = ends(cols, left);
        assert!((line - expected).abs() < 0.01, "{cols} {left}: {line}");
        let shift = expected - (612.0 - 72.0);
        assert!(
            (row - control_row - shift).abs() < 0.01,
            "{cols} {left}: row {row}"
        );
    }
}

/// Twelve one-line rows in table style `style`, the cells in paragraph
/// style `pstyle`; the row pitch.
fn row_pitch(styles: &str, style: &str, pstyle: &str) -> f64 {
    let cell = |t: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"4000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
            para(t, &format!("<w:pStyle w:val=\"{pstyle}\"/>"))
        )
    };
    let rows: String = (0..12)
        .map(|i| format!("<w:tr>{}{}</w:tr>", cell(&format!("a{i}")), cell("b")))
        .collect();
    let body = format!(
        "<w:tbl><w:tblPr><w:tblStyle w:val=\"{style}\"/><w:tblW w:w=\"8000\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4000\"/><w:gridCol w:w=\"4000\"/></w:tblGrid>{rows}</w:tbl>{}",
        para("after", "")
    );
    let placed = estimate(&body, styles).placed;
    // Each row: two cell paragraphs and the row end.
    (placed[3].y - placed[0].y).abs()
}

#[test]
fn table_rows_add_their_borders_and_cells_drop_contextual_space_after() {
    let base = "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>";
    let lined = "<w:style w:type=\"table\" w:styleId=\"Lined\"><w:name w:val=\"Lined\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/><w:insideH w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/></w:tblBorders></w:tblPr></w:style>";
    let spaced = "<w:style w:type=\"paragraph\" w:styleId=\"Spaced\"><w:name w:val=\"Spaced\"/><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Context\"><w:name w:val=\"Context\"/><w:basedOn w:val=\"Spaced\"/><w:pPr><w:contextualSpacing/></w:pPr></w:style>";
    let styles = format!("{base}{lined}{spaced}");
    let arial = 2355.0 / 2048.0 * 11.0;
    // A 1.5-point inside border adds 1.5 points to every row.
    assert!((row_pitch(&styles, "Lined", "Normal") - (arial + 1.5)).abs() < 0.01);
    // 2 points before and after; between cells of one style contextual
    // spacing leaves one of them.
    assert!((row_pitch(&styles, "TableNormal", "Spaced") - (arial + 4.0)).abs() < 0.01);
    assert!((row_pitch(&styles, "TableNormal", "Context") - (arial + 2.0)).abs() < 0.01);
}

/// `p1-cell-mark-contextual` and `p5-corpus-code-cell` (Word for Mac
/// 16.115): rows of small text under 11 pt marks are as tall as the text,
/// and a lone contextual paragraph in a cell keeps both its spacings.
#[test]
fn a_cell_paragraph_s_mark_takes_no_room_and_a_lone_one_keeps_its_spacing() {
    let arial = 2355.0 / 2048.0 * 8.0;
    for (ppr, spacing) in [
        ("", 0.0),
        ("<w:contextualSpacing/>", 0.0),
        (
            "<w:spacing w:before=\"40\" w:after=\"40\"/><w:contextualSpacing/>",
            4.0,
        ),
    ] {
        let small = format!(
            "<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr><w:sz w:val=\"16\"/></w:rPr><w:t>code</w:t></w:r></w:p>"
        );
        let cell =
            format!("<w:tc><w:tcPr><w:tcW w:w=\"4000\" w:type=\"dxa\"/></w:tcPr>{small}</w:tc>");
        let row = format!("<w:tr>{cell}</w:tr>");
        let body = format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"4000\" w:type=\"dxa\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4000\"/></w:tblGrid>{row}{row}</w:tbl>"
        );
        let placed = estimate(&body, "").placed;
        let pitch = placed[2].y - placed[0].y;
        assert!((pitch - arial - spacing).abs() < 0.01, "{ppr}: {pitch}");
    }
}

/// `q1-cell-contextual-columns` (Word for Mac 16.115) and the corpus's row
/// of inline code beside text: a cell drops its space after before its
/// style to its right, whatever that paragraph's contextual spacing, and a
/// row's last cell keeps its own, so the neighbour holds the code row.
#[test]
fn a_cell_drops_its_contextual_space_after_only_before_its_style_to_its_right() {
    let arial = 2355.0 / 2048.0 * 11.0;
    let pitch_of = |styles: [&str; 2], lines: [usize; 2], right: &str| {
        let cell = |style: &str, lines: usize, ppr: &str| {
            let text = vec!["<w:t>x</w:t>"; lines].join("<w:br/>");
            format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"4000\" w:type=\"dxa\"/></w:tcPr><w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{ppr}</w:pPr><w:r>{text}</w:r></w:p></w:tc>"
            )
        };
        let row = format!(
            "<w:tr>{}{}</w:tr>",
            cell(styles[0], lines[0], ""),
            cell(styles[1], lines[1], right)
        );
        let body = format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"8000\" w:type=\"dxa\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4000\"/><w:gridCol w:w=\"4000\"/></w:tblGrid>{row}{row}</w:tbl>"
        );
        let placed = estimate(&body, SPACING_STYLES).placed;
        placed[3].y - placed[0].y
    };
    let pitch = |styles, right_lines| pitch_of(styles, [1, right_lines], "");
    // The right cell's contextual spacing off: the left still drops its
    // after, and the right keeps both.
    let off = "<w:contextualSpacing w:val=\"0\"/>";
    assert!((pitch_of(["Context"; 2], [3, 1], off) - 3.0 * arial - 2.0).abs() < 0.01);
    assert!((pitch_of(["Context"; 2], [1, 1], off) - arial - 4.0).abs() < 0.01);
    // Same style: the right cell drops the before and keeps the after.
    assert!((pitch(["Context"; 2], 1) - arial - 2.0).abs() < 0.01);
    assert!((pitch(["Context"; 2], 3) - 3.0 * arial - 2.0).abs() < 0.01);
    // Another style to the right: neither drops.
    assert!((pitch(["Context", "Spaced"], 1) - arial - 4.0).abs() < 0.01);
}

/// The lines of `word` in bold, in a cell `twips` wide with `margin` twips
/// left and right, between 0.5-point side borders when `bordered`.
fn broken_in_a_cell(
    word: &str,
    font: &str,
    half_points: u32,
    cell: (u32, u32, bool),
) -> Vec<String> {
    let (twips, margin, bordered) = cell;
    let borders = if bordered {
        "<w:tblBorders><w:left w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/></w:tblBorders>"
    } else {
        ""
    };
    let run = format!(
        "<w:r><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\"/><w:b/><w:sz w:val=\"{half_points}\"/></w:rPr><w:t>{word}</w:t></w:r>"
    );
    let body = format!(
        "<w:tbl><w:tblPr>{borders}<w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"{margin}\" w:type=\"dxa\"/><w:right w:w=\"{margin}\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w=\"{twips}\"/></w:tblGrid><w:tr><w:tc><w:p>{run}</w:p></w:tc></w:tr></w:tbl>"
    );
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    text_lines(&records_of(&doc))
        .map(|line| line.text.clone())
        .filter(|text| !text.is_empty())
        .collect()
}

#[test]
fn a_word_wider_than_its_cell_breaks_where_words_does() {
    // Word for Mac 16.115's lines in the corpus's `nested-json` tables.
    // "nlan" is 0.003 points wider than paragraph-style's cell, "To" 0.008
    // wider than reference's.
    let broken = |word, font, size, cell| broken_in_a_cell(word, font, size, cell).join("|");
    assert_eq!(
        broken("Mainland", "Garamond", 23, (640, 108, false)),
        "Mai|nla|nd"
    );
    assert_eq!(broken("Total", "Georgia", 21, (493, 108, false)), "T|ot|al");
    // builtin-table-style-only: "Mainla", 31.78 points, does not fit a
    // 32-point cell with no margins between borders.
    assert_eq!(
        broken("Mainland", "Calibri", 22, (640, 0, true)),
        "Mainl|and"
    );
    assert_eq!(
        broken("Mainland", "Calibri", 22, (640, 0, false)),
        "Mainla|nd"
    );
}

#[test]
fn a_table_style_takes_a_later_base_s_margins_only_with_a_colour_scheme_mapping() {
    // Word for Mac: without w:clrSchemeMapping in settings.xml, a table style
    // with table properties takes no cell margins from a base defined after
    // it, at any link of its chain. 4000-twip cells hold 200 points; "W" in
    // Arial 11 is 10.38 points wide, so 19 of them fit only without the
    // base's 5.4-point margins.
    let base = "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>";
    let style = |id: &str, based_on: &str| {
        format!(
            "<w:style w:type=\"table\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/><w:basedOn w:val=\"{based_on}\"/><w:tblPr><w:tblStyleRowBandSize w:val=\"1\"/></w:tblPr></w:style>"
        )
    };
    let styles = [
        style("Early", "TableNormal"),
        style("Mid", "TableNormal"),
        style("Outer", "Mid"),
        base.to_string(),
        style("Late", "TableNormal"),
    ]
    .concat();
    let text = "W".repeat(19);
    let cell = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"4000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        para(&text, "")
    );
    let mapping = "<w:clrSchemeMapping w:bg1=\"light1\" w:t1=\"dark1\"/>";
    for (settings, id, lines) in [
        (None, "Early", 1.0),
        (Some(""), "Early", 1.0),
        (Some(""), "Outer", 1.0),
        (Some(""), "Late", 2.0),
        (Some(mapping), "Early", 2.0),
        (Some(mapping), "Outer", 2.0),
        (Some(mapping), "Late", 2.0),
    ] {
        let body = format!(
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"{id}\"/><w:tblW w:w=\"4000\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4000\"/></w:tblGrid><w:tr>{cell}</w:tr></w:tbl>{}",
            para("after", "")
        );
        let placed = estimate_with(&body, &styles, settings).placed;
        let height = placed[2].y - placed[0].y;
        assert!(
            (height - lines * 2355.0 / 2048.0 * 11.0).abs() < 0.01,
            "{settings:?} {id}: {height}"
        );
    }
}

#[test]
fn paragraph_and_character_styles_inherit_from_bases_defined_later() {
    // Word for Mac draws both with their later bases' indent, spacing and size.
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Early\"><w:name w:val=\"Early\"/><w:basedOn w:val=\"Base\"/></w:style><w:style w:type=\"character\" w:styleId=\"EarlyChar\"><w:name w:val=\"Early Char\"/><w:basedOn w:val=\"BaseChar\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Base\"><w:name w:val=\"Base\"/><w:pPr><w:spacing w:before=\"720\"/><w:ind w:left=\"1440\"/></w:pPr></w:style><w:style w:type=\"character\" w:styleId=\"BaseChar\"><w:name w:val=\"Base Char\"/><w:rPr><w:sz w:val=\"44\"/></w:rPr></w:style>";
    let body = format!(
        "{}<w:p><w:r><w:rPr><w:rStyle w:val=\"EarlyChar\"/></w:rPr><w:t>big</w:t></w:r></w:p>",
        para("styled", "<w:pStyle w:val=\"Early\"/>")
    );
    let doc = Document::open_bytes(&styled_package(&body, styles), &Limits::default()).unwrap();
    let records = records_of(&doc);
    let lines: Vec<_> = text_lines(&records).collect();
    assert_eq!((lines[0].x, lines[0].y), (144.0, 108.0));
    assert!((lines[1].height - 22.0 * 2355.0 / 2048.0).abs() < 0.01);
}

#[test]
fn a_tab_character_in_text_moves_to_the_next_stop() {
    // Word for Mac draws a literal U+0009 in `w:t` as a tab: "b" ends at
    // the right stop.
    let tabs = "<w:tabs><w:tab w:val=\"right\" w:pos=\"7200\"/></w:tabs>";
    for run in [
        "<w:r><w:t xml:space=\"preserve\">a\tb</w:t></w:r>",
        "<w:r><w:t>a</w:t></w:r><w:r><w:tab/><w:t>b</w:t></w:r>",
    ] {
        let body = format!("<w:p><w:pPr>{tabs}</w:pPr>{run}</w:p>");
        let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
        let records = records_of(&doc);
        let line = text_lines(&records).next().unwrap();
        assert_eq!(line.tabs.len(), 1, "{run}");
        assert!(
            (line.x + line.width - 72.0 - 360.0).abs() < 0.01,
            "{run}: {}",
            line.x + line.width
        );
    }
}

#[test]
fn a_field_nested_in_field_code_measures_nothing_of_its_result() {
    let fld = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let instr =
        |code: &str| format!("<w:r><w:instrText xml:space=\"preserve\">{code}</w:instrText></w:r>");
    let text = |t: &str| format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let nested = format!(
        "<w:p>{}{}{}{}{}{}{}{}{}{}{}</w:p>",
        fld("begin"),
        instr("IF "),
        fld("begin"),
        instr(" MERGEFIELD Name "),
        fld("separate"),
        text(&"word ".repeat(40)),
        fld("end"),
        instr(" = \"\" \"a\" \"b\" "),
        fld("separate"),
        text("a"),
        fld("end"),
    );
    let plain = para("a", "");
    let after = para("after", "");
    let y = |first: &str| estimate(&format!("{first}{after}"), "").placed[1].y;
    assert!((y(&nested) - y(&plain)).abs() < 0.01);
}

fn page_ref(bookmark: &str, switches: &str, result: &str) -> String {
    format!(
        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGEREF {bookmark} {switches} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>{result}<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
    )
}

/// As Word writes an entry: a web-hidden PAGEREF result.
fn word_entry(bookmark: &str, label: &str, shown: &str, switches: &str) -> String {
    let field = page_ref(
        bookmark,
        switches,
        &format!("<w:r><w:rPr><w:webHidden/></w:rPr><w:t>{shown}</w:t></w:r>"),
    );
    entry(bookmark, label, &field)
}

fn entry(bookmark: &str, label: &str, field: &str) -> String {
    format!(
        "<w:hyperlink w:anchor=\"{bookmark}\" w:history=\"1\"><w:r><w:t>{label}</w:t></w:r><w:r><w:tab/></w:r>{field}</w:hyperlink>"
    )
}

fn word_toc(entries: &[String]) -> String {
    let paragraphs: String = entries.iter().map(|e| format!("<w:p>{e}</w:p>")).collect();
    format!(
        "<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"Table of Contents\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>\
         <w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r></w:p>\
         {paragraphs}<w:p><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:sdtContent></w:sdt>"
    )
}

fn heading(bookmark: &str, text: &str, ppr: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pageBreakBefore/>{ppr}</w:pPr><w:bookmarkStart w:id=\"0\" w:name=\"{bookmark}\"/><w:r><w:t>{text}</w:t></w:r><w:bookmarkEnd w:id=\"0\"/></w:p>"
    )
}

fn entry_numbers(doc: &Document) -> Vec<String> {
    let xml = document_xml(doc);
    xml.split("<w:hyperlink ")
        .skip(1)
        .map(|chunk| {
            let entry = &chunk[..chunk.find("</w:hyperlink>").unwrap()];
            let mut chunk = &entry[entry.find("<w:tab/>").unwrap()..];
            let mut text = String::new();
            while let Some(open) = chunk.find("<w:t>") {
                chunk = &chunk[open + 5..];
                text.push_str(&chunk[..chunk.find('<').unwrap()]);
            }
            text
        })
        .collect()
}

fn refresh(doc: &mut Document) -> usize {
    docrs::layout::refresh_toc_page_numbers(doc, false)
        .unwrap()
        .changed
}

fn open(bytes: &[u8]) -> Document {
    Document::open_bytes(bytes, &Limits::default()).unwrap()
}

#[test]
fn refresh_rewrites_the_page_numbers_of_a_contents_word_wrote() {
    let toc = word_toc(&[
        word_entry("_Toc1", "One", "7", "\\h"),
        word_entry("_Toc2", "Two", "1", "\\h \\* MERGEFORMAT"),
        word_entry("_Toc2", "Two", "1", "\\p"),
        entry(
            "_Toc2",
            "Two",
            "<w:fldSimple w:instr=\" PAGEREF _Toc2 \\h \"><w:r><w:t>8</w:t></w:r></w:fldSimple>",
        ),
    ]);
    let outside = format!(
        "<w:p>{}</w:p>",
        page_ref("_Toc2", "\\h", "<w:r><w:t>9</w:t></w:r>")
    );
    let body = format!(
        "{toc}{outside}{}{}",
        heading("_Toc1", "One", ""),
        heading("_Toc2", "Two", "")
    );
    let mut doc = open(&styled_package(&body, ""));
    assert_eq!(refresh(&mut doc), 3);
    assert_eq!(entry_numbers(&doc), ["2", "3", "1", "3"]);
    assert!(document_xml(&doc).contains("<w:t>9</w:t>"));
    assert_eq!(refresh(&mut doc), 0);
}

#[test]
fn refresh_leaves_page_numbers_it_cannot_read_whole() {
    let split = page_ref(
        "_Toc1",
        "\\h",
        "<w:r><w:t>1</w:t></w:r><w:r><w:t>2</w:t></w:r>",
    );
    let deleted_begin = format!(
        "<w:del w:id=\"1\" w:author=\"A\"><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r></w:del>{}",
        &page_ref("_Toc1", "\\h", "<w:r><w:t>5</w:t></w:r>")
            ["<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>".len()..]
    );
    let unclosed = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGEREF _Toc1 \\h </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>6</w:t></w:r>";
    let toc = word_toc(&[
        entry("_Toc1", "Split", &split),
        entry("_Toc1", "Deleted", &deleted_begin),
        word_entry("_Toc1", "Whole", "7", "\\h"),
        entry("_Toc1", "Unclosed", unclosed),
    ]);
    let body = format!("{toc}{}", heading("_Toc1", "One", ""));
    let mut doc = open(&styled_package(&body, ""));
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(entry_numbers(&doc), ["12", "5", "2", "6"]);
}

#[test]
fn refresh_writes_roman_and_restarted_page_numbers() {
    let toc = word_toc(&[
        word_entry("_Toc1", "One", "7", "\\h"),
        word_entry("_Toc2", "Two", "9", "\\h"),
    ]);
    let roman = format!(
        "{toc}{}{}<w:sectPr>{SECT_PR}<w:pgNumType w:fmt=\"lowerRoman\"/></w:sectPr>",
        heading("_Toc1", "One", ""),
        heading("_Toc2", "Two", "")
    );
    let mut doc = open(&package_with(&roman, "", None));
    assert_eq!(refresh(&mut doc), 2);
    assert_eq!(entry_numbers(&doc), ["ii", "iii"]);
    assert_eq!(refresh(&mut doc), 0);

    let restarted = format!(
        "{toc}{}{}<w:sectPr>{SECT_PR}<w:pgNumType w:start=\"1\"/></w:sectPr>",
        heading("_Toc1", "One", &format!("<w:sectPr>{SECT_PR}</w:sectPr>")),
        heading("_Toc2", "Two", "")
    );
    let mut doc = open(&package_with(&restarted, "", None));
    assert_eq!(refresh(&mut doc), 2);
    assert_eq!(entry_numbers(&doc), ["2", "1"]);

    let break_in_sdt = format!(
        "{toc}{}<w:sdt><w:sdtContent><w:p><w:pPr><w:sectPr>{SECT_PR}</w:sectPr></w:pPr></w:p></w:sdtContent></w:sdt>{}<w:sectPr>{SECT_PR}<w:pgNumType w:start=\"1\"/></w:sectPr>",
        heading("_Toc1", "One", ""),
        heading("_Toc2", "Two", "")
    );
    let mut doc = open(&package_with(&break_in_sdt, "", None));
    assert_eq!(refresh(&mut doc), 2);
    assert_eq!(entry_numbers(&doc), ["2", "1"]);

    let decimal_zero = roman.replace("lowerRoman", "decimalZero");
    let mut doc = open(&package_with(&decimal_zero, "", None));
    assert_eq!(refresh(&mut doc), 2);
    assert_eq!(entry_numbers(&doc), ["02", "03"]);

    let words = roman.replace("lowerRoman", "cardinalText");
    let mut doc = open(&package_with(&words, "", None));
    assert_eq!(refresh(&mut doc), 0);
    assert_eq!(entry_numbers(&doc), ["7", "9"]);
}

#[test]
fn refresh_leaves_entries_that_do_not_show_a_page_number() {
    let toc = word_toc(&[
        word_entry("_Toc1", "One", "above", "\\h"),
        word_entry("_Toc2", "Two", "Ab", "\\h"),
        word_entry("_Toc3", "Three", "cc", "\\h"),
    ]);
    let body = format!(
        "{toc}{}{}{}<w:sectPr>{SECT_PR}</w:sectPr>",
        heading("_Toc1", "One", ""),
        heading("_Toc2", "Two", ""),
        heading("_Toc3", "Three", "")
    );
    let mut doc = open(&package_with(&body, "", None));
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(entry_numbers(&doc), ["above", "Ab", "4"]);
}

#[test]
fn an_unclosed_entry_field_does_not_keep_the_contents_open() {
    let unclosed = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGEREF _Toc1 \\h </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>6</w:t></w:r>";
    let toc = word_toc(&[
        entry("_Toc1", "Unclosed", unclosed),
        word_entry("_Toc1", "Whole", "7", "\\h"),
    ]);
    let outside = format!(
        "<w:p>{}</w:p>",
        page_ref("_Toc1", "\\h", "<w:r><w:t>9</w:t></w:r>")
    );
    let body = format!("{toc}{outside}{}", heading("_Toc1", "One", ""));
    let mut doc = open(&styled_package(&body, ""));
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(entry_numbers(&doc), ["6", "2"]);
    assert!(document_xml(&doc).contains("<w:t>9</w:t>"));
}

fn stale_contents() -> String {
    format!(
        "{}{}<w:sectPr>{SECT_PR}</w:sectPr>",
        word_toc(&[word_entry("_Toc1", "One", "7", "\\h")]),
        heading("_Toc1", "One", "")
    )
}

#[test]
fn a_protected_document_is_refused_and_left_byte_for_byte() {
    let settings = "<w:documentProtection w:edit=\"readOnly\" w:enforcement=\"1\"/>";
    let mut doc = open(&package_with(&stale_contents(), "", Some(settings)));
    let (before, _) = doc.patch_bytes().unwrap();
    let err = docrs::layout::refresh_toc_page_numbers(&mut doc, false).unwrap_err();
    assert_eq!(err.code(), "document_protected", "{err}");
    let (after, _) = doc.patch_bytes().unwrap();
    assert!(before == after);
}

#[test]
fn tracked_changes_refresh_the_cached_result_untracked() {
    let settings =
        "<w:trackRevisions/><w:documentProtection w:edit=\"trackedChanges\" w:enforcement=\"1\"/>";
    let mut doc = open(&package_with(&stale_contents(), "", Some(settings)));
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(entry_numbers(&doc), ["2"]);
    let xml = document_xml(&doc);
    assert!(
        !xml.contains("<w:ins ") && !xml.contains("<w:del "),
        "{xml}"
    );
}

#[test]
fn a_conversion_refreshes_its_own_contents_only() {
    let mut doc = open(&package_with(&stale_contents(), "", None));
    let options = docrs::markdown::MarkdownOptions {
        placement: docrs::markdown::Placement::Append,
        ..Default::default()
    };
    docrs::markdown::insert_markdown(&mut doc, "[TOC]\n\n# New\n\nDear {{Client}}.\n", &options)
        .unwrap();
    doc.replace_all("{{Client}}", "Jo", &Default::default())
        .unwrap();
    let own = docrs::layout::refresh_toc_page_numbers(&mut doc, true).unwrap();
    assert_eq!(own.changed, 0);
    assert_eq!(entry_numbers(&doc), ["7", "2"]);
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(entry_numbers(&doc), ["2", "2"]);
}

#[test]
fn placed_paragraphs_are_the_body_s_only() {
    // Node ids are per part: header paragraphs must not show.
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let header = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:hdr xmlns:w=\"{W}\"><w:p><w:bookmarkStart w:id=\"1\" w:name=\"inHeader\"/><w:r><w:t>Header</w:t></w:r></w:p><w:p/><w:p/></w:hdr>"
    );
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\" xmlns:r=\"{r}\"><w:body><w:p><w:r><w:t>One</w:t></w:r></w:p><w:p><w:bookmarkStart w:id=\"2\" w:name=\"inBody\"/><w:r><w:t>Two</w:t></w:r></w:p><w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId1\"/></w:sectPr></w:body></w:document>"
    );
    let ct = CT_XML.replace(
        "</Types>",
        "<Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/></Types>",
    );
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{r}/header\" Target=\"header1.xml\"/></Relationships>"
    );
    let bytes = build_zip(&[
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/header1.xml", header.as_bytes()),
    ]);
    let doc = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let estimate = layout(&txn, &main, Vec::new()).unwrap();
    let tree = txn.tree(&main).unwrap();
    let texts: Vec<String> = estimate
        .placed
        .iter()
        .map(|p| tree.text_content(p.node.unwrap()))
        .collect();
    assert_eq!(texts, ["One", "Two"]);
    assert_eq!(estimate.bookmark_page("inBody"), Some(1));
    assert_eq!(estimate.bookmark_page("inHeader"), None);
}

#[test]
fn tables_nested_past_32_levels_keep_their_paragraphs() {
    // Sixty tables, each in the one cell of the one before; each cell's
    // paragraph is bookmarked with its table's level.
    let mut body = String::new();
    for level in (1..=60).rev() {
        body = format!(
            "<w:tbl><w:tr><w:tc><w:p><w:bookmarkStart w:id=\"{level}\" w:name=\"level{level}\"/><w:r><w:t>{level}</w:t></w:r></w:p>{body}<w:p/></w:tc></w:tr></w:tbl>"
        );
    }
    // 51 lines of 12.65 points fill the first page; the row splits there.
    let estimate = estimate(&format!("{body}{}", para("after", "")), "");
    for (level, page) in [(32, 1), (33, 1), (51, 1), (52, 2), (60, 2)] {
        assert_eq!(
            estimate.bookmark_page(&format!("level{level}")),
            Some(page),
            "{level}"
        );
    }
}

/// `first` (a paragraph) and a paragraph after it: the second one's top.
fn after(first: &str) -> f64 {
    estimate(&format!("{first}{}", para("after", "")), "").placed[1].y
}

#[test]
fn non_finite_numbers_count_as_absent() {
    let long = "word ".repeat(40);
    let plain = after(&para(&long, ""));
    for (ppr, rpr) in [
        ("<w:ind w:left=\"NaN\" w:right=\"inf\"/>", ""),
        ("<w:spacing w:after=\"inf\" w:line=\"NaN\"/>", ""),
        ("", "<w:sz w:val=\"NaN\"/><w:spacing w:val=\"inf\"/>"),
        ("", "<w:sz w:val=\"1e400\"/><w:w w:val=\"-inf\"/>"),
    ] {
        let first = format!(
            "<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{long}</w:t></w:r></w:p>"
        );
        assert_eq!(after(&first), plain, "{ppr}{rpr}");
    }
}

#[test]
fn out_of_range_numbers_are_clamped_to_word_s_bounds() {
    // Each pair lays out alike: the value past Word's bound, and the bound.
    let long = "word ".repeat(40);
    let run = |ppr: &str, rpr: &str| {
        after(&format!(
            "<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{long}</w:t></w:r></w:p>"
        ))
    };
    for (beyond, bound) in [
        ("<w:sz w:val=\"4000\"/>", "<w:sz w:val=\"3276\"/>"),
        ("<w:sz w:val=\"1\"/>", "<w:sz w:val=\"2\"/>"),
    ] {
        assert_eq!(run("", beyond), run("", bound), "{beyond}");
    }
    for (beyond, bound) in [
        (
            "<w:ind w:firstLine=\"-40000\"/>",
            "<w:ind w:firstLine=\"-31680\"/>",
        ),
        (
            "<w:spacing w:before=\"40000\"/>",
            "<w:spacing w:before=\"31680\"/>",
        ),
        (
            "<w:spacing w:line=\"40000\" w:lineRule=\"exact\"/>",
            "<w:spacing w:line=\"31680\" w:lineRule=\"exact\"/>",
        ),
    ] {
        assert_eq!(run(beyond, ""), run(bound, ""), "{beyond}");
    }
}

#[test]
fn a_page_past_22_inches_keeps_its_size() {
    // A 30-inch page is laid out as Word's largest, 22 inches: 80 lines
    // fit on one page, as on a 30-inch one.
    let single = r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#;
    let body: String = (0..80)
        .map(|i| para(&format!("line {i}"), single))
        .collect();
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"43200\" w:h=\"43200\"/></w:sectPr></w:body></w:document>"
    );
    let bytes = build_zip(&[
        RawMember::new("[Content_Types].xml", CT_XML.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
    ]);
    let doc = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    assert_eq!(layout(&txn, &main, Vec::new()).unwrap().pages, 1);
}

/// A package of `body`, its last section's properties `sect` after a
/// default header of `header`.
fn with_header(body: &str, sect: &str, header: &str) -> Vec<u8> {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let header = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:hdr xmlns:w=\"{W}\">{header}</w:hdr>"
    );
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{W}\" xmlns:r=\"{r}\"><w:body>{body}<w:sectPr>{HEADER}{sect}</w:sectPr></w:body></w:document>"
    );
    let ct = CT_XML.replace(
        "</Types>",
        "<Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/></Types>",
    );
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{r}/header\" Target=\"header1.xml\"/></Relationships>"
    );
    build_zip(&[
        RawMember::new("[Content_Types].xml", ct.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/header1.xml", header.as_bytes()),
    ])
}

const HEADER: &str = "<w:headerReference w:type=\"default\" r:id=\"rId1\"/>";

#[test]
fn a_header_shared_by_many_sections_is_measured_once() {
    // 3,000 sections share one 3,000-paragraph header.
    let header = "<w:p><w:r><w:t>Header</w:t></w:r></w:p>".repeat(3000);
    let body: String = (0..3000)
        .map(|_| format!("<w:p><w:pPr><w:sectPr>{HEADER}</w:sectPr></w:pPr></w:p>"))
        .collect();
    let bytes = with_header(&body, "", &header);
    let doc = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    // Each page looks at the header's 3,000 paragraphs and items, 18
    // million together, and draws the lines that fit, about 26; laying it
    // out once per section would add 3,000 times its 21,000.
    docrs::layout::set_test_layout_work(Some(30_000_000));
    let estimate = layout(&txn, &main, Vec::new());
    docrs::layout::set_test_layout_work(Some(15_000_000));
    let looked_at = layout(&txn, &main, Vec::new());
    docrs::layout::set_test_layout_work(None);
    assert_eq!(estimate.unwrap().pages, 3001);
    assert_eq!(looked_at.unwrap_err().reason(), "max_layout_work");
}

/// Text, then a table: a header row of `header` one-line paragraphs, then
/// `rows` two-cell rows. Each line on each page.
fn header_table_lines(header: usize, rows: usize) -> (u32, Vec<docrs::layout::LineRecord>) {
    let cell = |paras: String| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"4680\" w:type=\"dxa\"/></w:tcPr>{paras}</w:tc>")
    };
    let heading: String = (1..=header)
        .map(|i| para(&format!("Head {i}"), ""))
        .collect();
    let body: String = (1..=rows)
        .map(|i| {
            format!(
                "<w:tr>{}{}</w:tr>",
                cell(para(&format!("Row {i}"), "")),
                cell(para("x", ""))
            )
        })
        .collect();
    let body = format!(
        "{}<w:tbl><w:tblGrid><w:gridCol w:w=\"4680\"/><w:gridCol w:w=\"4680\"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr>{body}</w:tbl>{}",
        para("Before the table.", ""),
        cell(heading),
        cell(para("", "")),
        para("", "")
    );
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let pages = layout(&txn, &main, Vec::new()).unwrap().pages;
    let mut lines = Vec::new();
    docrs::layout::line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            lines.push(line);
            Ok(())
        },
    )
    .unwrap();
    (pages, lines)
}

#[test]
fn a_header_row_taller_than_the_page_is_cut_and_not_repeated() {
    // Word for Mac 16.115: 3 pages. The 70-line header moves whole to
    // page 2, is drawn down to the paper's edge and not repeated; page 3
    // starts with Row 1.
    let (pages, lines) = header_table_lines(70, 40);
    assert_eq!(pages, 3);
    let heads: Vec<_> = lines
        .iter()
        .filter(|l| l.text.starts_with("Head"))
        .collect();
    assert!(heads.iter().all(|l| l.page == 2 && l.baseline <= 792.0));
    assert!(heads.len() < 70 && heads.len() > 50, "{}", heads.len());
    let row = lines.iter().find(|l| l.text == "Row 1").unwrap();
    assert_eq!(row.page, 3);
}

#[test]
fn a_header_row_that_fits_repeats_on_every_page() {
    let (pages, lines) = header_table_lines(3, 120);
    assert_eq!(pages, 3);
    for page in 1..=3 {
        let heads = lines
            .iter()
            .filter(|l| l.page == page && l.text.starts_with("Head"))
            .count();
        assert_eq!(heads, 3, "page {page}");
    }
}

#[test]
fn a_body_row_taller_than_the_page_keeps_all_its_lines() {
    let lines: String = (1..=150).map(|i| para(&format!("Line {i}"), "")).collect();
    let body = format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"9360\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w=\"9360\" w:type=\"dxa\"/></w:tcPr>{lines}</w:tc></w:tr></w:tbl>{}",
        para("", "")
    );
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut drawn = 0;
    docrs::layout::line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            drawn += usize::from(line.text.starts_with("Line"));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(drawn, 150);
}

fn records_of(doc: &Document) -> Vec<Record> {
    let txn = Txn::new(doc);
    let main = doc.package().main_part_name().to_string();
    let mut records = Vec::new();
    docrs::layout::records_with(
        &txn,
        &main,
        &docrs::layout::FontSet::default(),
        |_, _| Ok(()),
        |record| {
            records.push(record);
            Ok(())
        },
    )
    .unwrap();
    records
}

/// Each line and row part of `tests/fixtures/layout/geometry/<name>`.
fn geometry(name: &str) -> Vec<Record> {
    let path = repo_root()
        .join("tests/fixtures/layout/geometry")
        .join(name);
    records_of(&Document::open_path(path, &Limits::default()).unwrap())
}

fn text_lines(records: &[Record]) -> impl Iterator<Item = &LineRecord> {
    records.iter().filter_map(|record| match record {
        Record::Line(line) => Some(line),
        _ => None,
    })
}

fn row_parts(records: &[Record]) -> impl Iterator<Item = &RowRecord> {
    records.iter().filter_map(|record| match record {
        Record::Row(row) => Some(row),
        _ => None,
    })
}

fn page_of(records: &[Record], text: &str) -> u32 {
    text_lines(records)
        .find(|line| line.text == text)
        .unwrap_or_else(|| panic!("{text}"))
        .page
}

/// Each part's cells start where the part before ended.
fn assert_continued(parts: &[&RowRecord]) {
    for pair in parts.windows(2) {
        for (before, after) in pair[0].cells.iter().zip(&pair[1].cells) {
            assert_eq!(before.to, after.from, "{parts:?}");
        }
    }
}

#[test]
fn a_row_over_three_pages_splits_on_each_its_cells_apart() {
    let records = geometry("row-three-pages.docx");
    let parts: Vec<&RowRecord> = row_parts(&records).filter(|row| row.row == 1).collect();
    let flags: Vec<_> = parts.iter().map(|p| (p.page, p.first, p.last)).collect();
    assert_eq!(
        flags,
        [(1, true, false), (2, false, false), (3, false, true)]
    );
    assert_continued(&parts);
    assert!(text_lines(&records).all(|line| line.baseline <= 720.0));
    // 80 lines beside 40: the short cell ends on page 2, empty on page 3.
    for (text, page) in [
        ("Line 30", 1),
        ("Line 31", 2),
        ("Line 62", 2),
        ("Line 63", 3),
        ("Note 30", 1),
        ("Note 31", 2),
        ("Note 40", 2),
        ("End of table.", 3),
    ] {
        assert_eq!(page_of(&records, text), page, "{text}");
    }
    let note = &parts[2].cells[1];
    assert_eq!(note.from, note.to);
}

#[test]
fn two_header_rows_repeat_on_every_page_of_a_200_row_table() {
    let records = geometry("header-rows.docx");
    for page in 1..=7 {
        let heads: Vec<_> = row_parts(&records)
            .filter(|row| row.page == page && row.row < 2)
            .map(|row| (row.row, row.repeat))
            .collect();
        let repeat = page > 1;
        assert_eq!(heads, [(0, repeat), (1, repeat)], "page {page}");
        let names = text_lines(&records).filter(|line| line.page == page && line.text == "Name");
        assert_eq!(names.count(), 1, "page {page}");
    }
    let body: Vec<_> = row_parts(&records).filter(|row| row.row >= 2).collect();
    assert_eq!(body.len(), 200);
    assert!(body.iter().all(|row| row.first && row.last && !row.repeat));
    // Word for Mac 16.115: Row 28 ends 0.4 points above the bottom margin
    // and Row 29's space after does not fit, so Row 29 moves whole.
    for (row, page) in [(28, 1), (29, 2), (57, 2), (58, 3), (145, 6), (200, 7)] {
        assert_eq!(page_of(&records, &format!("Row {row}")), page, "Row {row}");
    }
    // Repeated headers are drawn, not placed: each paragraph is placed once.
    let doc = Document::open_path(
        repo_root().join("tests/fixtures/layout/geometry/header-rows.docx"),
        &Limits::default(),
    )
    .unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let estimate = layout(&txn, &main, Vec::new()).unwrap();
    assert_eq!(estimate.pages, 7);
    let tree = txn.tree(&main).unwrap();
    let names = estimate
        .placed
        .iter()
        .filter(|p| !p.row_end && p.node.is_some_and(|n| tree.text_content(n) == "Name"));
    assert_eq!(names.count(), 1);
}

#[test]
fn cant_split_rows_move_whole_and_one_taller_than_the_page_is_cut() {
    let records = geometry("cant-split.docx");
    let parts = |row: usize| -> Vec<(u32, bool, bool)> {
        row_parts(&records)
            .filter(|part| part.row == row)
            .map(|part| (part.page, part.first, part.last))
            .collect()
    };
    assert_eq!(parts(0), [(1, true, false), (2, false, true)]);
    assert_eq!(parts(2), [(3, true, true)]);
    assert_eq!(parts(3), [(4, true, true)]);
    assert_eq!(
        (page_of(&records, "Split 6"), page_of(&records, "Split 7")),
        (1, 2)
    );
    assert_eq!(
        (page_of(&records, "Kept 1"), page_of(&records, "Kept 8")),
        (3, 3)
    );
    let tall: Vec<_> = text_lines(&records)
        .filter(|line| line.text.starts_with("Tall "))
        .collect();
    // Word for Mac 16.115 draws 37 of the 60 lines: line 37's top is
    // 789.69, above the paper's edge, and its baseline below it.
    assert!(tall.iter().all(|line| line.page == 4 && line.y < 792.0));
    assert_eq!(tall.len(), 37);
    let cut = row_parts(&records).find(|part| part.row == 3).unwrap();
    assert!(cut.y + cut.height <= 792.0 + 0.01);
    assert_eq!(page_of(&records, "After the tall row"), 5);
}

#[test]
fn a_nested_table_splits_with_the_cell_holding_it() {
    let records = geometry("nested-split.docx");
    // The nested table is 4,400 twips wide.
    let nested: Vec<&RowRecord> = row_parts(&records)
        .filter(|row| (row.width - 220.0).abs() < 0.01)
        .collect();
    let flags: Vec<_> = nested.iter().map(|p| (p.page, p.first, p.last)).collect();
    assert_eq!(flags, [(1, true, false), (2, false, true)]);
    assert_continued(&nested);
    let outer: Vec<&RowRecord> = row_parts(&records)
        .filter(|row| (row.width - 468.0).abs() < 0.01)
        .collect();
    assert_eq!(outer.len(), 2);
    assert_continued(&outer);
    for (text, page) in [
        ("Inner 1", 1),
        ("Inner 7", 1),
        ("Inner 8", 2),
        ("Side 4", 1),
        ("After the nested table", 2),
    ] {
        assert_eq!(page_of(&records, text), page, "{text}");
    }
    // The nested row's second part starts below the outer cell's top border,
    // and its text below its own (Word for Mac 16.115: baseline 83.28).
    assert_eq!((nested[1].y, outer[1].y), (72.5, 72.0));
    let line = text_lines(&records).find(|l| l.text == "Inner 8").unwrap();
    assert_eq!(line.y, 73.0);
    // No style sets cell margins: the text starts clear of half its
    // 0.5-point border, itself half a border past the line we draw (Word for
    // Mac 16.115, on its 0.24-point grid: 73.2, 183.36 and 306.48).
    let x = |text: &str| text_lines(&records).find(|l| l.text == text).unwrap().x;
    assert_eq!(
        (x("Inner 8"), x("Side 1"), x("Outer cell")),
        (72.75, 182.75, 306.25)
    );
}

#[test]
fn a_nested_row_whose_line_moves_has_no_part_on_the_page_before() {
    // 80 bordered one-line rows nested in one cell: each row's 0.5-point
    // top border sits above its line, so a cut before a row's line falls
    // just below the row's top.
    let borders: String = ["top", "bottom", "insideH"]
        .iter()
        .map(|side| format!("<w:{side} w:val=\"single\" w:sz=\"4\"/>"))
        .collect();
    let rows: String = (1..=80)
        .map(|i| {
            format!(
                "<w:tr><w:tc>{}</w:tc></w:tr>",
                para(&format!("Nested {i}"), "")
            )
        })
        .collect();
    let body = format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"9360\"/></w:tblGrid><w:tr><w:tc><w:tbl><w:tblPr><w:tblBorders>{borders}</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w=\"4400\"/></w:tblGrid>{rows}</w:tbl>{}</w:tc></w:tr></w:tbl>{}",
        para("", ""),
        para("", "")
    );
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    let records = records_of(&doc);
    let nested: Vec<&RowRecord> = row_parts(&records)
        .filter(|row| (row.width - 220.0).abs() < 0.01)
        .collect();
    assert_eq!(nested.len(), 80);
    for part in nested {
        let line = page_of(&records, &format!("Nested {}", part.row + 1));
        assert_eq!(
            (part.page, part.first, part.last),
            (line, true, true),
            "{part:?}"
        );
        assert!(
            part.y >= 72.0 && part.y + part.height <= 720.0 + 0.01,
            "{part:?}"
        );
    }
}

/// Where a one-cell table's row and text start, with `styles` and the
/// table's own style `own`, in compatibility mode `mode` (no settings part
/// when `None`).
fn table_x(styles: &str, own: &str, mode: Option<u32>) -> (f64, f64) {
    let tbl_pr = if own.is_empty() {
        String::new()
    } else {
        format!("<w:tblPr><w:tblStyle w:val=\"{own}\"/></w:tblPr>")
    };
    let body = format!(
        "<w:tbl>{tbl_pr}<w:tblGrid><w:gridCol w:w=\"4680\"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>{}<w:sectPr>{SECT_PR}</w:sectPr>",
        para("Cell", ""),
        para("", "")
    );
    let settings = mode.map(|mode| {
        format!("<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{mode}\"/></w:compat>")
    });
    let doc = Document::open_bytes(
        &package_with(&body, styles, settings.as_deref()),
        &Limits::default(),
    )
    .unwrap();
    let records = records_of(&doc);
    let row = row_parts(&records).next().unwrap().x;
    let text = text_lines(&records).find(|l| l.text == "Cell").unwrap().x;
    (round(row), round(text))
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[test]
fn cell_side_margins_and_the_table_edge_follow_word() {
    // Word for Mac 16.115 (cell edge, text x): the text x includes the
    // first glyph's side bearing, about 0.25 to 0.5 points.
    let style = |id: &str, extra: &str| {
        format!("<w:style w:type=\"table\" {extra} w:styleId=\"{id}\"><w:name w:val=\"{id}\"/>")
    };
    let margins = "<w:tblPr><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>";
    let bare_normal = format!("{}</w:style>", style("TableNormal", "w:default=\"1\""));
    let normal = format!("{}{margins}", style("TableNormal", "w:default=\"1\""));
    let plain = format!("{}<w:tblPr/></w:style>", style("Plain", ""));
    let plain_based = format!(
        "{}<w:basedOn w:val=\"TableNormal\"/><w:tblPr/></w:style>",
        style("PlainBased", "")
    );
    let styles = format!("{normal}{plain}{plain_based}");
    // No default table style: no margins (72.0, 72.48).
    assert_eq!(table_x("", "", None), (72.0, 72.0));
    // A default table style without margins: Word's 5.4, and before Word
    // 2013 the table moves left by them (67.0, 72.0).
    assert_eq!(table_x(&bare_normal, "", None), (66.6, 72.0));
    // A style of the table's own not based on Table Normal: none (72.0, 72.24).
    assert_eq!(table_x(&styles, "Plain", None), (72.0, 72.0));
    // One based on it inherits its 5.4 (67.0, 72.0).
    assert_eq!(table_x(&styles, "PlainBased", None), (66.6, 72.0));
    // Word's 5.4 reaches it where Table Normal sets none (67.0, 72.0).
    let styles = format!("{bare_normal}{plain_based}");
    assert_eq!(table_x(&styles, "PlainBased", None), (66.6, 72.0));
    // Table Normal's 108 twips: no settings and mode 14 move the table
    // left (67.0, 72.0); mode 15 keeps its edge at the margin (72.0, 77.76).
    assert_eq!(table_x(&normal, "", None), (66.6, 72.0));
    assert_eq!(table_x(&normal, "", Some(14)), (66.6, 72.0));
    assert_eq!(table_x(&normal, "", Some(15)), (72.0, 77.4));
    // A nested table is not moved again: its text is 5.4 points inside the
    // outer cell's content (Word: 95.28 where that content starts at 90.0).
    let nested = format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"9360\"/></w:tblGrid><w:tr><w:tc><w:tbl><w:tblGrid><w:gridCol w:w=\"4680\"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>{}</w:tc></w:tr></w:tbl>{}<w:sectPr>{SECT_PR}</w:sectPr>",
        para("Inner", ""),
        para("", ""),
        para("", "")
    );
    let doc =
        Document::open_bytes(&package_with(&nested, &normal, None), &Limits::default()).unwrap();
    let records = records_of(&doc);
    let inner = text_lines(&records).find(|l| l.text == "Inner").unwrap().x;
    assert_eq!(round(inner), 77.4);
}

#[test]
fn a_nested_table_of_automatic_width_shrinks_to_its_cells_content() {
    // Two 72 point columns in a 144 point cell with 5.4 point margins. Word
    // for Mac 16.115 draws their text at 95.28 and 162.0.
    let path = repo_root()
        .join("tests/fixtures/upstream/generated/feature-isolated/table-merged-nested.docx");
    let doc = Document::open_bytes(&std::fs::read(path).unwrap(), &Limits::default()).unwrap();
    let records = records_of(&doc);
    for (text, x) in [("N00", 95.4), ("N01", 162.0), ("N10", 95.4), ("N11", 162.0)] {
        let line = text_lines(&records).find(|l| l.text == text).unwrap();
        assert_eq!(round(line.x), x, "{text}");
    }
}

#[test]
fn a_merge_and_a_nested_table_s_closing_paragraph_add_no_height() {
    let path = repo_root()
        .join("tests/fixtures/upstream/generated/feature-isolated/table-merged-nested.docx");
    let doc = Document::open_bytes(&std::fs::read(path).unwrap(), &Limits::default()).unwrap();
    let records = records_of(&doc);
    // Word for Mac 16.115's line tops, 0.07 below ours on the first line.
    for (text, y) in [
        ("R1C2", 146.47),
        ("R2C0", 171.43),
        ("R2C2", 171.43),
        ("N00", 196.15),
        ("N10", 221.11),
        ("Paragraph after the tables.", 245.83),
    ] {
        let line = text_lines(&records).find(|l| l.text == text).unwrap();
        assert!((line.y - y + 0.07).abs() < 0.1, "{text}: {}", line.y);
    }
}

/// `filler` lines, then a table whose first column merges `merged` down
/// `rows + 1` rows beside one-line cells with `ppr`, and a row after it.
fn merge_at_page_bottom(filler: usize, merged: &str, rows: usize, ppr: &str) -> Vec<Record> {
    aligned_merge(filler, "top", merged, rows, ppr)
}

/// [`merge_at_page_bottom`], the merged cell's content aligned `valign`.
fn aligned_merge(filler: usize, valign: &str, merged: &str, rows: usize, ppr: &str) -> Vec<Record> {
    let cell = |merge: &str, content: String| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/>{merge}</w:tcPr>{content}</w:tc>"
        )
    };
    let row = |first: String, second: String| format!("<w:tr>{first}{second}</w:tr>");
    let mut table = row(
        cell(
            &format!("<w:vMerge w:val=\"restart\"/><w:vAlign w:val=\"{valign}\"/>"),
            merged.to_string(),
        ),
        cell("", para("A", ppr)),
    );
    for i in 0..rows {
        table += &row(
            cell("<w:vMerge/>", para("", "")),
            cell("", para(&format!("B{i}"), ppr)),
        );
    }
    table += &row(cell("", para("Left", "")), cell("", para("Right", "")));
    let filler: String = (0..filler).map(|i| para(&format!("F{i}"), "")).collect();
    let body = format!(
        "{filler}<w:tbl><w:tblPr><w:tblBorders><w:insideH w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{table}</w:tbl>{}",
        para("End", "")
    );
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    records_of(&doc)
}

/// Nothing is below the page body (to 720 points), no line is drawn over
/// another, and no row part is shorter than a line.
fn assert_pages_hold(records: &[Record], filler: usize) {
    let lines: Vec<&LineRecord> = text_lines(records).filter(|l| !l.text.is_empty()).collect();
    for (index, a) in lines.iter().enumerate() {
        assert!(a.y + a.height < 720.05, "{filler}: {} at {}", a.text, a.y);
        for b in &lines[index + 1..] {
            let apart = a.page != b.page
                || (a.x - b.x).abs() > 1.0
                || a.y + a.height < b.y + 0.05
                || b.y + b.height < a.y + 0.05;
            assert!(apart, "{filler}: {} over {}", a.text, b.text);
        }
    }
    for row in row_parts(records) {
        assert!(
            row.y + row.height < 720.05 && row.height > 5.0,
            "{filler}: row {} on page {}, {} high at {}",
            row.row,
            row.page,
            row.height,
            row.y
        );
    }
}

fn merged_lines(count: usize) -> String {
    (1..=count).map(|i| para(&format!("M{i}"), "")).collect()
}

#[test]
fn a_merge_s_last_row_split_over_a_page_holds_its_last_line() {
    for filler in 36..57 {
        let records = merge_at_page_bottom(filler, &merged_lines(12), 1, "");
        assert_pages_hold(&records, filler);
    }
}

#[test]
fn a_merged_line_hanging_over_a_row_at_the_page_bottom_keeps_its_height() {
    let spaced = "<w:spacing w:after=\"100\"/>";
    for filler in 36..57 {
        let records = merge_at_page_bottom(filler, &merged_lines(12), 8, spaced);
        assert_pages_hold(&records, filler);
    }
}

fn line_at<'r>(records: &'r [Record], text: &str) -> &'r LineRecord {
    text_lines(records).find(|l| l.text == text).unwrap()
}

#[test]
fn a_merged_cell_aligns_its_content_in_the_whole_merged_box() {
    let [top, centre, bottom] =
        ["top", "center", "bottom"].map(|valign| aligned_merge(0, valign, &merged_lines(2), 4, ""));
    let last = row_parts(&top).find(|r| r.row == 4).unwrap();
    let ends = line_at(&top, "M2");
    let room = last.y + last.height - (ends.y + ends.height);
    assert!(room > 30.0, "{room}");
    for (records, share) in [(&centre, 0.5), (&bottom, 1.0)] {
        for text in ["M1", "M2"] {
            let down = line_at(records, text).y - line_at(&top, text).y;
            assert!((down - share * room).abs() < 0.01, "{text}: {down}");
        }
        // The rows keep their places.
        assert!(
            row_parts(records)
                .map(|r| (r.y, r.height))
                .eq(row_parts(&top).map(|r| (r.y, r.height)))
        );
    }
}

#[test]
fn an_aligned_merge_taller_than_its_rows_starts_at_their_top() {
    for valign in ["center", "bottom"] {
        let records = aligned_merge(0, valign, &merged_lines(12), 4, "");
        assert_eq!(line_at(&records, "M1").y, line_at(&records, "A").y);
    }
}

/// Where every row part and line breaks.
fn breaks(records: &[Record]) -> (Vec<String>, Vec<(String, u32)>) {
    let rows = row_parts(records)
        .map(|r| {
            format!(
                "{} {} {} {} {} {}",
                r.row, r.page, r.y, r.height, r.first, r.last
            )
        })
        .collect();
    let mut lines: Vec<(String, u32)> = text_lines(records)
        .map(|l| (l.text.clone(), l.page))
        .collect();
    lines.sort();
    (rows, lines)
}

#[test]
fn an_aligned_merge_across_a_page_is_aligned_in_its_first_page_s_part() {
    let spaced = "<w:spacing w:after=\"100\"/>";
    let (mut aligned, mut at_top) = (0, 0);
    // A merge of 9 rows beside one-line or spaced cells, its rows met by
    // the page break at every place.
    for (lines, ppr) in [(1, ""), (3, ""), (3, spaced), (12, spaced)] {
        for filler in 36..57 {
            let make = |valign: &str| aligned_merge(filler, valign, &merged_lines(lines), 8, ppr);
            let top = make("top");
            let first = row_parts(&top).find(|r| r.row == 0).unwrap().page;
            let crosses = row_parts(&top).any(|r| r.row < 9 && r.page != first);
            // The last part of the merge on its first page, and the content.
            let part = row_parts(&top)
                .filter(|r| r.row < 9 && r.page == first)
                .last()
                .unwrap();
            let content: Vec<&LineRecord> = text_lines(&top)
                .filter(|l| l.text.starts_with('M'))
                .collect();
            let end = content.iter().map(|l| l.y + l.height).fold(0.0, f64::max);
            let fits = part.last && content.iter().all(|l| l.page == first);
            let room = (part.y + part.height - end).max(0.0);
            for (valign, share) in [("center", 0.5), ("bottom", 1.0)] {
                let records = make(valign);
                assert_pages_hold(&records, filler);
                assert_eq!(breaks(&records), breaks(&top), "{valign} {filler} {lines}");
                if !crosses {
                    continue;
                }
                for line in &content {
                    let down = line_at(&records, &line.text).y - line.y;
                    let expected = if fits { share * room } else { 0.0 };
                    assert!(
                        (down - expected).abs() < 0.01,
                        "{valign} {filler} {lines} {}: {down}, not {expected}",
                        line.text
                    );
                }
                if fits && room > 1.0 {
                    aligned += 1;
                } else if !fits {
                    at_top += 1;
                }
            }
        }
    }
    assert!(aligned > 20 && at_top > 20, "{aligned} {at_top}");
}

#[test]
fn a_merge_from_a_header_row_into_the_body_keeps_its_content_in_repeats() {
    let make = |valign: &str| {
        let restart = format!("<w:vMerge w:val=\"restart\"/><w:vAlign w:val=\"{valign}\"/>");
        let cell = |pr: &str, text: &str| {
            format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/>{pr}</w:tcPr>{}</w:tc>",
                para(text, "")
            )
        };
        let header = "<w:trPr><w:tblHeader/></w:trPr>";
        // `H` stays in the header rows; `HM` goes on into the body.
        let mut rows = format!(
            "<w:tr>{header}{}{}{}</w:tr><w:tr>{header}{}{}{}</w:tr>",
            cell(&restart, "H"),
            cell("", "Head"),
            cell("", "Head"),
            cell("<w:vMerge/>", ""),
            cell(&restart, "HM"),
            cell("", "Head"),
        );
        for i in 0..80 {
            let merged = if i < 3 { "<w:vMerge/>" } else { "" };
            rows += &format!(
                "<w:tr>{}{}{}</w:tr>",
                cell("", "a"),
                cell(merged, ""),
                cell("", &format!("B{i}"))
            );
        }
        let body = format!(
            "<w:tbl><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{rows}</w:tbl>{}",
            para("End", "")
        );
        let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
        records_of(&doc)
    };
    let top = make("top");
    let places = |records: &[Record], text: &str| -> Vec<(u32, f64)> {
        text_lines(records)
            .filter(|l| l.text == text)
            .map(|l| (l.page, l.y))
            .collect()
    };
    let pages = places(&top, "HM").len();
    assert!(pages > 1, "{pages}");
    for valign in ["center", "bottom"] {
        let records = make(valign);
        assert_eq!(breaks(&records), breaks(&top), "{valign}");
        let (repeated, drawn) = (places(&records, "HM"), places(&top, "HM"));
        assert!(repeated[0].1 > drawn[0].1 + 5.0, "{valign}: {repeated:?}");
        assert_eq!(repeated[1..], drawn[1..], "{valign}");
        // A merge within the header rows is aligned on every page.
        let (within, at_top) = (places(&records, "H"), places(&top, "H"));
        assert_eq!(within.len(), pages);
        for (aligned, top) in within.iter().zip(&at_top) {
            assert!(aligned.1 > top.1 + 2.0, "{valign}: {within:?}");
        }
    }
}

#[test]
fn merges_aligned_in_nested_tables_are_measured_once_a_level() {
    let merge = |content: String| {
        format!(
            "<w:tbl><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:vMerge w:val=\"restart\"/><w:vAlign w:val=\"bottom\"/></w:tcPr>{}</w:tc><w:tc>{content}</w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc><w:tc>{}</w:tc></w:tr></w:tbl><w:p/>",
            para("Low", ""),
            para("Second", "")
        )
    };
    // Measured anew at every level above it, the innermost table would be
    // laid out 2^24 times, past the layout budget.
    let body = (0..24).fold(para("Deep", ""), |inner, _| merge(inner));
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    let records = records_of(&doc);
    let innermost = text_lines(&records)
        .filter(|l| l.text == "Low")
        .last()
        .unwrap();
    assert!(innermost.y > line_at(&records, "Deep").y, "{}", innermost.y);
}

#[test]
fn a_nested_table_in_a_merge_s_first_cell_breaks_with_its_lines() {
    let cell = |content: String| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"1200\" w:type=\"dxa\"/></w:tcPr>{content}</w:tc>")
    };
    let nested: String = (0..2)
        .map(|row| {
            let tall: String = (0..3).map(|i| para(&format!("N{row}.{i}"), "")).collect();
            let short = para(&format!("S{row}"), "");
            format!("<w:tr>{}{}</w:tr>", cell(tall), cell(short))
        })
        .collect();
    let merged = format!(
        "{}<w:tbl><w:tblGrid><w:gridCol w:w=\"1200\"/><w:gridCol w:w=\"1200\"/></w:tblGrid>{nested}</w:tbl>{}",
        para("M1", ""),
        para("Mend", "")
    );
    for filler in 36..57 {
        let records = merge_at_page_bottom(filler, &merged, 2, "");
        assert_pages_hold(&records, filler);
        // Each nested line is inside a part of a nested row on its page.
        for line in text_lines(&records).filter(|l| l.text.starts_with(['N', 'S'])) {
            let held = row_parts(&records).any(|row| {
                row.width < 130.0
                    && row.page == line.page
                    && row.y < line.y + 0.05
                    && line.y + line.height < row.y + row.height + 0.05
            });
            assert!(held, "{filler}: {} on page {}", line.text, line.page);
        }
    }
}

/// A one-row table: a cell of `tall` paragraphs with exactly 800-point
/// lines beside a cell of `lines` one-line paragraphs.
fn tall_lines_table(tall: usize, lines: usize) -> String {
    let cell = |paras: String| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"4680\" w:type=\"dxa\"/></w:tcPr>{paras}</w:tc>")
    };
    let exact = "<w:spacing w:line=\"16000\" w:lineRule=\"exact\"/>";
    let tall: String = (1..=tall)
        .map(|i| para(&format!("Tall {i}"), exact))
        .collect();
    let short: String = (1..=lines)
        .map(|i| para(&format!("Short {i}"), ""))
        .collect();
    format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"4680\"/><w:gridCol w:w=\"4680\"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>{}",
        cell(tall),
        cell(short),
        para("After", "")
    )
}

#[test]
fn a_line_taller_than_the_page_takes_a_page_of_its_own_in_a_row() {
    // Each page places at least one line of the row, so the split ends.
    let doc = Document::open_bytes(
        &styled_package(&tall_lines_table(3, 60), ""),
        &Limits::default(),
    )
    .unwrap();
    let records = records_of(&doc);
    for (text, page) in [
        ("Tall 1", 1),
        ("Short 51", 1),
        ("Tall 2", 2),
        ("Short 52", 2),
        ("Short 60", 2),
        ("Tall 3", 3),
        ("After", 4),
    ] {
        assert_eq!(page_of(&records, text), page, "{text}");
    }
}

#[test]
fn the_work_budget_bounds_a_row_split_over_many_pages() {
    // A row of 40 cells, each of 400 lines, under a header row of 40
    // cells, splits over eight pages. It takes 150,428 units: each part
    // looks at its own lines only, where looking at every line on each
    // page would add over 128,000.
    let cell = |paras: String| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"234\" w:type=\"dxa\"/></w:tcPr>{paras}</w:tc>")
    };
    let header: String = (0..40).map(|_| cell(para("H", ""))).collect();
    let body: String = (0..40)
        .map(|_| cell((0..400).map(|_| para("x", "")).collect()))
        .collect();
    let table = format!(
        "<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr>{header}</w:tr><w:tr>{body}</w:tr></w:tbl>{}",
        para("", "")
    );
    let doc = Document::open_bytes(&styled_package(&table, ""), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    assert_eq!(layout(&txn, &main, Vec::new()).unwrap().pages, 9);
    docrs::layout::set_test_layout_work(Some(140_000));
    let error = layout(&txn, &main, Vec::new()).unwrap_err();
    docrs::layout::set_test_layout_work(Some(160_000));
    let within = layout(&txn, &main, Vec::new());
    docrs::layout::set_test_layout_work(None);
    assert_eq!(error.reason(), "max_layout_work");
    assert_eq!(within.unwrap().pages, 9);
}

fn inter() -> docrs::layout::FontSet {
    let path = repo_root().join("tests/fixtures/fonts/inter/Inter[opsz,wght].ttf");
    let mut builder = docrs::layout::FontSet::builder();
    builder.add(std::fs::read(path).unwrap()).unwrap();
    builder.build()
}

/// `tests/fixtures/pdf/sources/toc.md` converted into the Inter reference.
fn inter_contents(fonts: &docrs::layout::FontSet) -> Document {
    use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
    let root = repo_root();
    let source = std::fs::read_to_string(root.join("tests/fixtures/pdf/sources/toc.md")).unwrap();
    let reference = root.join("tests/fixtures/pdf/references/inter.docx");
    let mut doc = Document::open_path(reference, &Limits::default()).unwrap();
    let options = MarkdownOptions::default();
    insert_source_with(&mut doc, &source, InputFormat::Markdown, &options, fonts).unwrap();
    doc
}

#[test]
fn the_inter_fixture_is_one_variable_face() {
    let fonts = inter();
    let [face] = fonts.faces() else {
        panic!("{:?}", fonts.faces());
    };
    assert_eq!(
        (face.family.as_str(), face.bold, face.italic),
        ("Inter", false, false)
    );
    assert!(face.variable && face.embeddable);
}

#[test]
fn layout_with_an_empty_font_set_is_layout() {
    let doc = inter_contents(&docrs::layout::FontSet::default());
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let plain = layout(&txn, &main, Vec::new()).unwrap();
    let with = docrs::layout::layout_with(&txn, &main, &docrs::layout::FontSet::default()).unwrap();
    assert_eq!(format!("{:?}", plain.placed), format!("{:?}", with.placed));
    assert_eq!(
        (plain.pages, &plain.missing_fonts, &plain.embedded_fonts),
        (with.pages, &with.missing_fonts, &with.embedded_fonts)
    );
    for heading in [
        "introduction",
        "background",
        "method",
        "results",
        "discussion",
    ] {
        for part in ["", "_part_1", "_part_2"] {
            let bookmark = format!("{heading}{part}");
            assert_eq!(
                plain.bookmark_page(&bookmark),
                with.bookmark_page(&bookmark)
            );
            assert!(plain.bookmark_page(&bookmark).is_some(), "{bookmark}");
        }
    }
    assert_eq!(plain.missing_fonts, ["Inter"]);
    let measured = docrs::layout::layout_with(&txn, &main, &inter()).unwrap();
    assert!(measured.missing_fonts.is_empty());
}

#[test]
fn a_supplied_font_numbers_the_contents() {
    let fonts = inter();
    let mut estimated = inter_contents(&docrs::layout::FontSet::default());
    let refreshed =
        docrs::layout::refresh_toc_page_numbers_with(&mut estimated, true, &fonts).unwrap();
    assert!(refreshed.changed > 0);
    let mut measured = inter_contents(&fonts);
    let refreshed =
        docrs::layout::refresh_toc_page_numbers_with(&mut measured, true, &fonts).unwrap();
    assert_eq!(refreshed.changed, 0);
    assert!(refreshed.layout.missing_fonts.is_empty());
}

fn line_widths(body: &str, styles: &str) -> Vec<f64> {
    let doc = Document::open_bytes(&styled_package(body, styles), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut widths = Vec::new();
    docrs::layout::line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            widths.push(line.width);
            Ok(())
        },
    )
    .unwrap();
    widths
}

fn style(kind: &str, id: &str, based_on: &str, rpr: &str) -> String {
    let based_on = if based_on.is_empty() {
        String::new()
    } else {
        format!("<w:basedOn w:val=\"{based_on}\"/>")
    };
    format!(
        "<w:style w:type=\"{kind}\" w:styleId=\"{id}\">{based_on}<w:rPr>{rpr}</w:rPr></w:style>"
    )
}

/// In Times New Roman, whose italic is narrower than its roman.
fn styled_run(pstyle: &str, rpr: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{pstyle}\"/></w:pPr><w:r><w:rPr>{rpr}<w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\"/></w:rPr><w:t>Toggle</w:t></w:r></w:p>"
    )
}

#[test]
fn toggles_take_the_nearest_style_in_a_chain_and_xor_across_levels() {
    let styles = [
        style("paragraph", "Plain", "", ""),
        style("paragraph", "Bold", "", "<w:b/>"),
        style("paragraph", "Again", "Bold", "<w:b/>"),
        style("paragraph", "Off", "Bold", "<w:b w:val=\"0\"/>"),
        style("paragraph", "Italic", "", "<w:i/>"),
        style("character", "ItalicChar", "", "<w:i/>"),
        style("character", "BoldChar", "", "<w:b/>"),
        style("character", "BoldCharOff", "BoldChar", "<w:b w:val=\"0\"/>"),
        style("paragraph", "Hidden", "", "<w:vanish/>"),
        style(
            "paragraph",
            "HiddenOff",
            "Hidden",
            "<w:vanish w:val=\"0\"/>",
        ),
    ]
    .concat();
    let body = [
        styled_run("Plain", ""),
        styled_run("Plain", "<w:b/>"),
        styled_run("Again", ""),
        styled_run("Off", ""),
        styled_run("Bold", "<w:b w:val=\"0\"/>"),
        styled_run("Plain", "<w:i/>"),
        styled_run("Italic", "<w:rStyle w:val=\"ItalicChar\"/>"),
        styled_run("Plain", "<w:rStyle w:val=\"BoldCharOff\"/>"),
        styled_run("HiddenOff", ""),
    ]
    .concat();
    let widths = line_widths(&body, &styles);
    let [
        plain,
        bold,
        again,
        off,
        direct_off,
        italic,
        italic_xor,
        char_off,
        shown,
    ] = widths[..]
    else {
        panic!("{widths:?}");
    };
    assert!(bold > plain, "{widths:?}");
    // MS-OI29500 §2.1.258: a style's own value resets the toggle.
    assert_eq!(again, bold, "bold based on bold is bold");
    assert_eq!(off, plain, "bold off based on bold is regular");
    assert_eq!(direct_off, plain, "direct formatting is absolute");
    assert_ne!(italic, plain);
    assert_eq!(italic_xor, plain, "paragraph and character italic cancel");
    assert_eq!(char_off, plain);
    assert_eq!(shown, plain, "hidden off based on hidden is shown");
}

#[test]
fn each_line_rule_puts_the_baseline_where_word_does() {
    // Word for Mac 16.115.2, Arial 11 (PR #60's spacing.docx and
    // spacing2.docx): each paragraph's first baseline below its line top,
    // and its line pitch. Word places lines on a 0.24-point grid.
    let rules = [
        ("w:line=\"276\" w:lineRule=\"auto\"", 10.32, 14.64),
        ("w:line=\"360\" w:lineRule=\"exact\"", 14.34, 18.00),
        ("w:line=\"360\" w:lineRule=\"atLeast\"", 15.54, 18.00),
        ("w:line=\"200\" w:lineRule=\"exact\"", 8.10, 10.08),
        ("w:line=\"240\" w:lineRule=\"auto\"", 10.18, 12.72),
        // spacing2.docx: multiples below 1.
        ("w:line=\"216\" w:lineRule=\"auto\"", 9.02, 11.52),
        ("w:line=\"192\" w:lineRule=\"auto\"", 8.09, 10.08),
        ("w:line=\"120\" w:lineRule=\"auto\"", 5.13, 6.24),
    ];
    let text = "The quick brown fox jumps over the lazy dog while the five boxing wizards \
                jump quickly and a wary jackal watches them from the hill.";
    let body: String = rules
        .iter()
        .map(|(spacing, ..)| {
            para(
                text,
                &format!("<w:spacing w:before=\"0\" w:after=\"0\" {spacing}/>"),
            )
        })
        .collect();
    let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut lines = Vec::new();
    docrs::layout::line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            lines.push(line);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(lines.len(), 2 * rules.len());
    for ((spacing, below_top, pitch), pair) in rules.iter().zip(lines.chunks(2)) {
        let ours = (
            pair[0].baseline - pair[0].y,
            pair[1].baseline - pair[0].baseline,
        );
        assert!(
            (ours.0 - below_top).abs() <= 0.15 && (ours.1 - pitch).abs() <= 0.15,
            "{spacing}: baseline {:.2} below the top and pitch {:.2}; Word {below_top} and {pitch}",
            ours.0,
            ours.1
        );
    }
}

/// The page number at the end of each contents line, as the settled
/// layout draws it: the text after the last tab of the body's first lines
/// with a tab.
fn drawn_contents_numbers(
    doc: &Document,
    fonts: &docrs::layout::FontSet,
    count: usize,
) -> Vec<String> {
    let txn = Txn::new(doc);
    let main = doc.package().main_part_name().to_string();
    let mut out = Vec::new();
    docrs::layout::records_with(
        &txn,
        &main,
        fonts,
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record
                && line.story == "body"
                && !line.tabs.is_empty()
                && out.len() < count
            {
                out.push(line.text.rsplit('\t').next().unwrap_or("").to_string());
            }
            Ok(())
        },
    )
    .unwrap();
    out
}

/// `reference` with its last section numbered in `format`.
fn numbered_in(reference: &std::path::Path, format: &str) -> Document {
    let mut doc = Document::open_path(reference, &Limits::default()).unwrap();
    let xml = document_xml(&doc).replacen(
        "<w:docGrid ",
        &format!("<w:pgNumType w:fmt=\"{format}\"/><w:docGrid "),
        1,
    );
    let tree = docrs::xml::parse_str(&xml).unwrap();
    doc.package_mut_for_tests()
        .commit_tree("word/document.xml", tree)
        .unwrap();
    doc
}

#[test]
fn contents_page_numbers_are_the_layout_s_on_every_contents_fixture() {
    use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
    let root = repo_root();
    let tsv = |path: &str| {
        let text = std::fs::read_to_string(root.join(path)).unwrap();
        text.lines()
            .skip(1)
            .map(|l| l.split('\t').map(str::to_string).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    // Reference, source, font, the last section's number format.
    let mut cases: Vec<(String, String, Option<String>, Option<&str>)> =
        tsv("tools/pdf/corpus.tsv")
            .into_iter()
            .map(|row| (row[1].clone(), row[3].clone(), None, None))
            .collect();
    cases.extend(
        tsv("tests/fixtures/pdf/cases.tsv")
            .into_iter()
            .filter(|row| row[1].ends_with("toc.md"))
            .map(|row| {
                let font = Some(row[3].clone()).filter(|font| font != "-");
                (row[2].clone(), row[1].clone(), font, None)
            }),
    );
    cases.push((
        "tests/fixtures/pdf/references/arial.docx".to_string(),
        "tests/fixtures/pdf/sources/toc.md".to_string(),
        None,
        Some("lowerRoman"),
    ));
    let mut checked = 0;
    for (reference, input, font, format) in &cases {
        let fonts = match font {
            Some(font) => {
                let mut builder = docrs::layout::FontSet::builder();
                builder
                    .add(std::fs::read(root.join(font)).unwrap())
                    .unwrap();
                builder.build()
            }
            None => docrs::layout::FontSet::default(),
        };
        let input_format = match input.rsplit('.').next() {
            Some("html") => InputFormat::Html,
            Some("json") => InputFormat::Tiptap,
            _ => InputFormat::Markdown,
        };
        let source = std::fs::read_to_string(root.join(input)).unwrap();
        let mut doc = match format {
            Some(format) => numbered_in(&root.join(reference), format),
            None => Document::open_path(root.join(reference), &Limits::default()).unwrap(),
        };
        let options = MarkdownOptions {
            toc: Some(true),
            ..MarkdownOptions::default()
        };
        insert_source_with(&mut doc, &source, input_format, &options, &fonts).unwrap();
        let entries = toc_entries(&doc);
        let shown: Vec<String> = entries.iter().map(|(_, shown)| shown.clone()).collect();
        let drawn = drawn_contents_numbers(&doc, &fonts, entries.len());
        assert_eq!(shown, drawn, "{reference} {input}");
        let txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let estimate = docrs::layout::layout_with(&txn, &main, &fonts).unwrap();
        for (bookmark, shown) in entries {
            let page = estimate.bookmark_page(&bookmark).unwrap();
            let arabic = estimate.page_number(page).to_string();
            if format.is_some() {
                assert!(
                    !shown.is_empty() && shown.chars().all(|c| "ivxlc".contains(c)),
                    "{shown}"
                );
            } else {
                assert_eq!(shown, arabic, "{reference} {input} {bookmark}");
            }
            checked += 1;
        }
    }
    assert!(checked >= 300, "{checked}");
}

/// Each line and row part of `tests/fixtures/layout/tables/<name>`.
fn table_fixture(name: &str) -> Vec<Record> {
    let path = repo_root().join("tests/fixtures/layout/tables").join(name);
    records_of(&Document::open_path(path, &Limits::default()).unwrap())
}

/// The vertical edge at `x` of a row part, if any.
fn vertical_at(row: &RowRecord, x: f64) -> Option<&docrs::layout::EdgeRecord> {
    row.edges
        .iter()
        .find(|e| e.from.0 == e.to.0 && (e.from.0 - x).abs() < 0.01)
}

/// The horizontal edges of a row part at `y`, as (from x, to x, colour).
fn horizontal_at(row: &RowRecord, y: f64) -> Vec<(f64, f64, String)> {
    row.edges
        .iter()
        .filter(|e| e.from.1 == e.to.1 && (e.from.1 - y).abs() < 0.01)
        .map(|e| (e.from.0, e.to.0, e.border.colour.to_string()))
        .collect()
}

fn hex(fill: Option<docrs::layout::Rgb>) -> Option<String> {
    fill.map(|rgb| rgb.to_string())
}

#[test]
fn each_border_conflict_goes_to_word_s_ranking() {
    use docrs::layout::BorderStyle::*;
    let records = table_fixture("conflicts.docx");
    let rows: Vec<&RowRecord> = row_parts(&records).collect();
    // The shared edge is 150 points from the table's left.
    let shared: Vec<_> = rows
        .iter()
        .map(|row| {
            vertical_at(row, row.x + 150.0)
                .map(|e| (e.border.style, e.border.width, e.border.colour.to_string()))
        })
        .collect();
    let line = |style, width: f64, colour: &str| Some((style, width, colour.to_string()));
    // Word for Mac 16.115's PDF of the fixture, case by case.
    assert_eq!(
        shared,
        [
            line(Single, 1.5, "0070C0"),
            line(Double, 0.5, "C00000"),
            // The double's two lines and gap weigh 36 against the single's 12.
            line(Double, 0.5, "C00000"),
            line(Single, 0.25, "0070C0"),
            line(Single, 3.0, "FF0000"),
            line(Single, 3.0, "FF00FF"),
            line(Thick, 3.0, "0070C0"),
            // nil yields: the right cell's line is drawn.
            line(Thick, 3.0, "0070C0"),
            line(Single, 3.0, "00B050"),
        ]
    );
}

#[test]
fn spans_and_merges_draw_no_inner_edges_and_tables_sit_where_aligned() {
    let records = table_fixture("spans.docx");
    let rows: Vec<&RowRecord> = row_parts(&records).collect();
    let left = rows[0].x;
    assert_eq!(left, 72.0, "compatibility mode 15: no outdent");
    assert!(
        vertical_at(rows[0], left + 100.0).is_none(),
        "inside the span"
    );
    assert!(vertical_at(rows[0], left + 200.0).is_some());
    // Rows 3 and 4 continue the merge in column 1: no edge above them there.
    for row in &rows[2..4] {
        assert_eq!(
            horizontal_at(row, row.y).first().map(|e| e.0),
            Some(left + 100.0)
        );
    }
    assert!(
        vertical_at(rows[3], left + 200.0).is_none(),
        "row 4 spans columns 2-3"
    );
    let fills: Vec<_> = rows[1..4]
        .iter()
        .map(|row| hex(row.cells[0].fill))
        .collect();
    assert_eq!(fills, vec![Some("FFC000".to_string()); 3]);
    // Word centres the table's 1-point border on 206 and draws it from 205.44.
    assert_eq!(rows[5].x, 72.0 + (468.0 - 200.0) / 2.0 - 0.5, "centred");
    assert_eq!(rows[6].x, 144.0, "indented an inch");
    let text = text_lines(&records).find(|l| l.text == "Indented").unwrap();
    assert_eq!(text.x, 144.0 + 0.5 + 5.4);
}

#[test]
fn a_cut_row_closes_on_its_page_and_opens_on_the_next_and_its_merge_keeps_its_fill() {
    let records = table_fixture("seams.docx");
    let parts: Vec<&RowRecord> = row_parts(&records).filter(|r| r.row == 1).collect();
    let [first, second] = parts[..2] else {
        panic!("{parts:?}")
    };
    assert_eq!((first.page, first.first, first.last), (1, true, false));
    assert_eq!((second.page, second.first, second.last), (2, false, true));
    let line = |from: f64, to: f64, colour: &str| (from, to, colour.to_string());
    // As Word draws the cut: the table's bottom border (green) on page 1,
    // across the merge too, and its top border (red) on page 2.
    assert_eq!(
        horizontal_at(first, first.y + first.height),
        [line(72.0, 372.0, "00B050")]
    );
    assert_eq!(
        horizontal_at(second, second.y),
        [line(72.0, 372.0, "C00000")]
    );
    let blue = |from: f64, to: f64| line(from, to, "0070C0");
    // Below the part that ends the row the merge goes on: column 2 only.
    assert_eq!(
        horizontal_at(second, second.y + second.height),
        [blue(222.0, 372.0)]
    );
    let merged = row_parts(&records).find(|r| r.row == 2).unwrap();
    for part in [first, second, merged] {
        assert_eq!(
            hex(part.cells[0].fill).as_deref(),
            Some("FFC000"),
            "{part:?}"
        );
    }
    let top = row_parts(&records).find(|r| r.row == 0).unwrap();
    assert_eq!(horizontal_at(top, top.y)[0].2, "C00000", "the table's top");
}

#[test]
fn a_cut_rows_top_border_takes_its_height_on_the_next_page() {
    let records = table_fixture("seams.docx");
    let part = row_parts(&records)
        .find(|r| r.row == 1 && r.page == 2)
        .unwrap();
    let line = text_lines(&records).find(|l| l.text == "Line 9").unwrap();
    // Word's PDF puts this baseline at 85.44: below the 3-point red border.
    assert_eq!(line.y, part.y + 3.0);
    assert!((line.baseline - 85.44).abs() < 0.2, "{}", line.baseline);
    let next = row_parts(&records).find(|r| r.row == 2).unwrap();
    assert!((next.y - (part.y + part.height)).abs() < 0.01);
}

#[test]
fn a_merge_runs_on_across_the_page_break_into_its_last_row() {
    let records = table_fixture("seams.docx");
    let at = |text: &str| {
        let line = text_lines(&records).find(|l| l.text == text).unwrap();
        (line.page, line.y)
    };
    let top = at("Line 9").1;
    // Word for Mac 16.115's line tops on page 2, from "Line 9".
    for (text, below) in [
        ("Line 13", 79.5),
        ("Line 14", 99.4),
        ("Line 16", 139.2),
        ("Last row", 160.1),
    ] {
        let (page, y) = at(text);
        assert_eq!(page, 2, "{text}");
        assert!((y - top - below).abs() < 0.35, "{text}: {}", y - top);
    }
}

#[test]
fn cells_align_their_content_vertically_in_the_row() {
    let records = table_fixture("seams.docx");
    let row = row_parts(&records).last().unwrap();
    let y = |text: &str| text_lines(&records).find(|l| l.text == text).unwrap().y;
    let (top, centre, bottom) = (y("Top"), y("Centre"), y("Bottom"));
    assert_eq!(top, row.y + 1.0, "below the 1-point top border");
    // Centred content sits half the spare room down, bottom content all of it.
    let spare = (centre - top) * 2.0;
    assert!(spare > 40.0, "{top} {centre}");
    assert!(
        (bottom - top - spare).abs() < 0.01,
        "{top} {centre} {bottom}"
    );
}

#[test]
fn the_cascade_follows_the_look_and_not_cnf_style() {
    let records = table_fixture("cascade.docx");
    let rows: Vec<&RowRecord> = row_parts(&records).collect();
    let fills = |table: usize| -> Vec<Vec<Option<String>>> {
        rows[table * 6..table * 6 + 6]
            .iter()
            .map(|row| row.cells.iter().map(|c| hex(c.fill)).collect())
            .collect()
    };
    let f = |s: &str| Some(s.to_string());
    let all = fills(0);
    assert_eq!(
        all[0],
        [
            f("7030A0"),
            f("2F5496"),
            f("2F5496"),
            f("2F5496"),
            f("2F5496"),
            f("C00000")
        ],
        "corners over the first row"
    );
    // Word: column bands over row bands.
    assert_eq!(
        all[1],
        [
            f("A9D08E"),
            f("E2EFD9"),
            f("FBE4D5"),
            f("E2EFD9"),
            f("FBE4D5"),
            f("F4B084")
        ],
        "column bands over the row bands"
    );
    assert_eq!(all[2], all[1]);
    assert_eq!(
        all[5],
        [
            f("00B0F0"),
            f("8EA9DB"),
            f("8EA9DB"),
            f("8EA9DB"),
            f("8EA9DB"),
            f("FFC000")
        ]
    );
    assert_eq!(fills(1), all, "the bitmask reads as the attributes");
    // w:val="04A0" w:firstColumn="0": the bitmask is ignored and the
    // attributes left out are on, so the header, the last row and column
    // with their corners show, with no first column and no bands.
    let header_only = fills(2);
    let body = [None, None, None, None, None, f("F4B084")];
    assert_eq!(
        header_only,
        [
            vec![
                f("2F5496"),
                f("2F5496"),
                f("2F5496"),
                f("2F5496"),
                f("2F5496"),
                f("C00000")
            ],
            body.to_vec(),
            body.to_vec(),
            body.to_vec(),
            body.to_vec(),
            vec![
                f("8EA9DB"),
                f("8EA9DB"),
                f("8EA9DB"),
                f("8EA9DB"),
                f("8EA9DB"),
                f("FFC000")
            ],
        ]
    );
    // Row 3's cnfStyle claims the first row in vain, and row 5's exception
    // draws no fill.
    assert_eq!(fills(3), header_only);
    let exception = rows[3 * 6 + 4];
    let inside = vertical_at(exception, exception.x + 78.0).unwrap();
    assert_eq!(
        (inside.border.width, inside.border.colour.to_string()),
        (3.0, "00B050".to_string())
    );
}

/// A Markdown table converted into a v2 template's table style.
fn converted_table(template: &str) -> Vec<Record> {
    let root = repo_root();
    let reference = root
        .join("tests/fixtures/markdown/templates/v2")
        .join(template);
    let reference = Document::open_path(reference, &Limits::default()).unwrap();
    let markdown = "| Region | Q1 | Q2 |\n| -- | --: | --: |\n| North | 1 | 2 |\n| South | 3 | 4 |\n| East | 5 | 6 |\n";
    let options = docrs::markdown::MarkdownOptions::default();
    let (doc, _) = docrs::markdown::convert(markdown, Some(reference), &options).unwrap();
    records_of(&doc)
}

#[test]
fn converted_tables_take_the_banded_template_s_header_fill_and_bands() {
    let records = converted_table("banded-table-style.docx");
    let rows: Vec<&RowRecord> = row_parts(&records).collect();
    let fills: Vec<_> = rows.iter().map(|row| hex(row.cells[1].fill)).collect();
    let f = |s: &str| Some(s.to_string());
    assert_eq!(fills, [f("2F5496"), f("DEEAF6"), None, f("DEEAF6")]);
    // Top, bottom and inside lines only, all BFBFBF.
    for row in &rows {
        assert!(row.edges.iter().all(|e| e.from.1 == e.to.1), "{row:?}");
        assert!(
            row.edges
                .iter()
                .all(|e| e.border.colour.to_string() == "BFBFBF")
        );
    }
    let header = text_lines(&records).find(|l| l.text == "Region").unwrap();
    assert_eq!(header.x, rows[0].x + 5.65, "the style's 113-twip margin");
}

#[test]
fn converted_tables_take_the_builtin_grid_style_s_borders_and_fills() {
    let records = converted_table("builtin-table-style-only.docx");
    let rows: Vec<&RowRecord> = row_parts(&records).collect();
    let fills: Vec<_> = rows.iter().map(|row| hex(row.cells[0].fill)).collect();
    let f = |s: &str| Some(s.to_string());
    assert_eq!(fills, [f("4472C4"), f("D9E2F3"), None, f("D9E2F3")]);
    let row = rows[1];
    let verticals = row.edges.iter().filter(|e| e.from.0 == e.to.0).count();
    assert_eq!(
        verticals,
        row.cells.len() + 1,
        "outer and inside vertical lines"
    );
    assert!(
        row.edges
            .iter()
            .all(|e| e.border.colour.to_string() == "8EAADB")
    );
}

/// Word for Mac 16.115.2's first baseline on page 2 of each document in
/// `tests/fixtures/pdf/page-top` (Save As PDF, PR #62): 82.32 with no space
/// above, 101.28 with 24 pt before less the previous paragraph's 5 pt after.
/// `m14`/`m15` is the compatibility mode (none in the numbered cases),
/// `fe` adds `useFELayout`.
const PAGE_TOP_WORD: [(&str, f64); 14] = [
    ("0-control-pbb-0-before", 82.32),
    ("1-pbb-after-exceeds-before", 82.32),
    ("2-pbb-contextual", 82.32),
    ("3-br-page-then-24-before", 82.32),
    ("4-section-next-page", 101.28),
    ("5-pbb-before-exceeds-after", 101.28),
    ("pbb-m14-fe", 101.28),
    ("pbb-m14-nofe", 101.28),
    ("pbb-m15-fe", 82.32),
    ("pbb-m15-nofe", 82.32),
    ("section-m14-fe", 101.28),
    ("section-m14-nofe", 101.28),
    ("section-m15-fe", 101.28),
    ("section-m15-nofe", 101.28),
];

#[test]
fn the_space_kept_at_the_top_of_page_2_is_word_s() {
    for (name, word) in PAGE_TOP_WORD {
        let path = repo_root().join(format!("tests/fixtures/pdf/page-top/{name}.docx"));
        let doc = Document::open_path(path, &Limits::default()).unwrap();
        let txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let mut baseline = None;
        docrs::layout::line_records(
            &txn,
            &main,
            Vec::new(),
            |_, _| Ok(()),
            |line| {
                if line.page == 2 && line.story == "body" && baseline.is_none() {
                    baseline = Some(line.baseline);
                }
                Ok(())
            },
        )
        .unwrap();
        let baseline = baseline.unwrap();
        assert!(
            (baseline - word).abs() <= 0.1,
            "{name}: {baseline} against Word's {word}"
        );
    }
}

/// Word for Mac 16.115's baselines in two corpus documents, from the item
/// above a task list's two ballot boxes to the paragraph below them.
const TASK_LIST_WORD: [(&str, f64); 2] = [("normal-only", 75.12), ("numbered-headings", 58.32)];

#[test]
fn a_task_list_line_is_as_tall_as_words() {
    for (name, word) in TASK_LIST_WORD {
        let path = repo_root().join(format!("tests/fixtures/layout/taskbox/{name}.docx"));
        let doc = Document::open_path(path, &Limits::default()).unwrap();
        let txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let mut body = Vec::new();
        docrs::layout::line_records(
            &txn,
            &main,
            Vec::new(),
            |_, _| Ok(()),
            |line| {
                body.push((line.text.clone(), line.baseline));
                Ok(())
            },
        )
        .unwrap();
        let first = body
            .iter()
            .position(|(text, _)| text.contains('☒'))
            .unwrap();
        let span = body[first + 2].1 - body[first - 1].1;
        assert!(
            (span - word).abs() <= 0.25,
            "{name}: {span} against Word's {word}"
        );
    }
}

/// Layout measures variable fonts with `skrifa` and the PDF writer embeds
/// them with subsetter's: the advances agree only while both link the same
/// copy.
#[test]
fn one_skrifa_measures_and_embeds() {
    let lock =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).unwrap();
    let copies = lock
        .lines()
        .filter(|line| *line == "name = \"skrifa\"")
        .count();
    assert_eq!(copies, 1, "Cargo.lock holds {copies} skrifa versions");
}

#[test]
fn converted_math_is_laid_out_as_its_linear_text() {
    use docrs::markdown::{MarkdownOptions, insert_markdown};
    let mut doc = Document::new();
    let markdown = "Inline $a^2 + b^2 = c^2$ and $\\frac{1}{2}$.\n\n$$\n\\sum_{i=1}^n i = \\frac{n(n+1)}{2}\n$$\n\nAfter.\n";
    insert_markdown(&mut doc, markdown, &MarkdownOptions::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut lines = Vec::new();
    docrs::layout::line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            lines.push(line);
            Ok(())
        },
    )
    .unwrap();
    let texts: Vec<_> = lines
        .iter()
        .map(|line| (line.text.as_str(), line.align))
        .collect();
    assert_eq!(
        texts,
        [
            ("Inline a2  + b2  = c2  and 1/2.", "left"),
            ("∑_(i=1)^n i = (n(n + 1))/2", "center"),
            ("After.", "left"),
        ]
    );
    let [inline, display, after] = &lines[..] else {
        panic!()
    };
    assert!(
        (display.x - (inline.x + display.slack / 2.0)).abs() < 0.01,
        "{} {}",
        display.x,
        display.slack
    );
    assert!(
        inline.height > after.height,
        "raised scripts make the line taller"
    );
    assert!(
        display.height > 2.0 * after.height,
        "the sum's limits and the fraction stack: {} against {}",
        display.height,
        after.height
    );
    let layout = layout(&txn, &main, Vec::new()).unwrap();
    assert!(
        layout.missing_fonts.is_empty(),
        "{:?}",
        layout.missing_fonts
    );
}

/// Each page of `template` with `memo.md` appended to its sections: its
/// label, its body's right edge, its header and footer text, and the
/// baseline of its first body line with text.
fn appended_pages(template: &str) -> Vec<(String, f64, String, f64)> {
    use docrs::markdown::{InputFormat, MarkdownOptions, Placement, insert_source_with};
    let root = repo_root();
    let mut doc = Document::open_path(root.join(template), &Limits::default()).unwrap();
    let source = std::fs::read_to_string(root.join("examples/markdown/memo.md")).unwrap();
    let options = MarkdownOptions {
        placement: Placement::Append,
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let fonts = docrs::layout::FontSet::default();
    insert_source_with(&mut doc, &source, InputFormat::Markdown, &options, &fonts).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let layout = docrs::layout::layout_with(&txn, &main, &fonts).unwrap();
    let mut pages: Vec<(String, f64, String, f64)> = (1..=layout.pages)
        .map(|page| (layout.page_label(page).unwrap(), 0.0, String::new(), 0.0))
        .collect();
    docrs::layout::records_with(
        &txn,
        &main,
        &fonts,
        |_, _| Ok(()),
        |record| {
            let Record::Line(line) = record else {
                return Ok(());
            };
            let page = &mut pages[line.page as usize - 1];
            if line.story == "body" {
                page.1 = page.1.max(line.x + line.width);
                if page.3 == 0.0 && !line.text.is_empty() {
                    page.3 = line.baseline;
                }
            } else if line.story.starts_with("header") || line.story.starts_with("footer") {
                page.2 += &line.text;
            }
            Ok(())
        },
    )
    .unwrap();
    pages
}

#[test]
fn conversions_appended_to_a_template_keep_its_sections() {
    let landscape = appended_pages(
        "tests/fixtures/markdown/templates/v2/multi-section-portrait-then-landscape.docx",
    );
    assert_eq!(landscape.len(), 3);
    // A4 with 72 pt margins: the text ends at 523.3 pt portrait, 769.9 landscape.
    assert!(landscape[0].1 <= 523.3, "{landscape:?}");
    assert!(
        landscape[1..].iter().all(|p| p.1 > 523.3 && p.1 < 770.0),
        "{landscape:?}"
    );

    let cover = appended_pages("tests/fixtures/markdown/templates/v2/cover-page-sections.docx");
    let shown: Vec<_> = cover.iter().map(|p| (p.0.as_str(), p.2.as_str())).collect();
    assert_eq!(
        shown,
        [
            ("1", ""),
            ("1", "Statement of Advice1"),
            ("2", "Statement of Advice2")
        ]
    );
    // The cover section is centred (`w:vAlign`): Word puts its title's
    // baseline at 504.72.
    assert!((cover[0].3 - 504.72).abs() < 1.0, "{}", cover[0].3);

    let title =
        appended_pages("tests/fixtures/markdown/templates/title-page-only-in-last-section.docx");
    let stories: Vec<_> = title.iter().map(|p| p.2.as_str()).collect();
    assert_eq!(
        stories,
        [
            "PAGE 1 BANNERBody footer",
            "Section 2 first footer",
            "PAGE 1 BANNERBody footer"
        ]
    );
}

const SPACING_STYLES: &str = concat!(
    "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Spaced\"><w:name w:val=\"Spaced\"/><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Context\"><w:name w:val=\"Context\"/><w:basedOn w:val=\"Spaced\"/><w:pPr><w:contextualSpacing/></w:pPr></w:style>",
);

fn styled_cell(tc_pr: &str, pstyle: &str, text: &str) -> String {
    format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/>{tc_pr}</w:tcPr>{}</w:tc>",
        para(text, &format!("<w:pStyle w:val=\"{pstyle}\"/>"))
    )
}

fn grid_table(tbl_pr: &str, columns: usize, rows: &[String]) -> String {
    format!(
        "<w:tbl><w:tblPr>{tbl_pr}<w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>{}</w:tbl>{}",
        "<w:gridCol w:w=\"3000\"/>".repeat(columns),
        rows.concat(),
        para("after", "")
    )
}

#[test]
fn a_cell_drops_its_contextual_space_before_after_its_style_in_the_cell_to_its_left() {
    let row = |styles: [&str; 3]| {
        let cells: String = styles
            .iter()
            .map(|style| styled_cell("", style, "text"))
            .collect();
        grid_table("", 3, &[format!("<w:tr>{cells}</w:tr>")])
    };
    let tops = |styles| {
        let placed = estimate(&row(styles), SPACING_STYLES).placed;
        [placed[0].y, placed[1].y, placed[2].y]
    };
    let [first, second, third] = tops(["Context"; 3]);
    assert!((first - second - 2.0).abs() < 0.01, "{first} {second}");
    assert!((second - third).abs() < 0.01);
    let [first, second, third] = tops(["Spaced", "Context", "Spaced"]);
    assert!((first - second).abs() < 0.01, "another style keeps it");
    assert!(
        (first - third).abs() < 0.01,
        "so does no contextual spacing"
    );
}

#[test]
fn a_merged_up_cell_s_own_paragraph_holds_its_row_open() {
    let rows = [
        format!(
            "<w:tr>{}{}</w:tr>",
            styled_cell("<w:vMerge w:val=\"restart\"/>", "Context", "merged"),
            styled_cell("", "Context", "one")
        ),
        format!(
            "<w:tr>{}{}</w:tr>",
            styled_cell("<w:vMerge/>", "Context", ""),
            styled_cell("", "Context", "two")
        ),
    ];
    let placed = estimate(&grid_table("", 2, &rows), SPACING_STYLES).placed;
    // "two" drops its space before; row 1 is as tall as the merged-up
    // cell's paragraph, 2 points before and its line.
    let row_height = placed[6].y - placed[4].y;
    let arial = 2355.0 / 2048.0 * 11.0;
    assert!((row_height - (arial + 2.0)).abs() < 0.01, "{row_height}");
}

#[test]
fn header_rows_share_the_first_row_s_edges_only_when_grouped() {
    let styles = concat!(
        "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/></w:style>",
        "<w:style w:type=\"table\" w:styleId=\"Ruled\"><w:name w:val=\"Ruled\"/><w:tblPr><w:tblBorders><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/></w:tblBorders></w:tblPr>",
        "<w:tblStylePr w:type=\"firstRow\"><w:tcPr><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>",
    );
    let rows: Vec<String> = (0..4)
        .map(|i| {
            let header = if i < 3 {
                "<w:trPr><w:tblHeader/></w:trPr>"
            } else {
                ""
            };
            format!("<w:tr>{header}{}</w:tr>", styled_cell("", "Normal", "row"))
        })
        .collect();
    let body = grid_table(
        "<w:tblStyle w:val=\"Ruled\"/><w:tblLook w:val=\"04A0\"/>",
        1,
        &rows,
    );
    let pitches = |settings: &str| {
        let package = package_with(
            &format!("{body}<w:sectPr>{SECT_PR}</w:sectPr>"),
            styles,
            Some(settings),
        );
        let doc = Document::open_bytes(&package, &Limits::default()).unwrap();
        let txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let placed = layout(&txn, &main, Vec::new()).unwrap().placed;
        [placed[2].y - placed[0].y, placed[4].y - placed[2].y]
    };
    let arial = 2355.0 / 2048.0 * 11.0;
    let grouped = pitches(
        "<w:compat><w:compatSetting w:name=\"differentiateMultirowTableHeaders\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"1\"/></w:compat>",
    );
    for pitch in grouped {
        assert!((pitch - (arial + 0.5)).abs() < 0.01, "grouped: {grouped:?}");
    }
    let own = pitches("");
    for pitch in own {
        assert!(
            (pitch - (arial + 1.5)).abs() < 0.01,
            "each its own: {own:?}"
        );
    }
}

/// The first page's paragraph pitches of a package of `members`.
fn pitches(members: &[RawMember]) -> Vec<f64> {
    let doc = Document::open_bytes(&build_zip(members), &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let placed = layout(&txn, &main, Vec::new()).unwrap().placed;
    placed.windows(2).map(|two| two[1].y - two[0].y).collect()
}

#[test]
fn a_package_with_no_styles_part_gets_words_built_in_spacing() {
    // Measured in Word for Mac: 12 pt Arial lines 16 pt apart and
    // paragraphs 24 pt apart; a run with no font or size is Aptos 12 pt.
    let arial = r#"<w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="24"/></w:rPr>"#;
    let body = format!(
        "<w:p><w:r>{arial}<w:t>one</w:t></w:r></w:p><w:p><w:r>{arial}<w:t>two</w:t><w:br/><w:t>lines</w:t></w:r></w:p><w:p><w:r><w:t>plain</w:t></w:r></w:p><w:p/>"
    );
    let document = format!("<w:document xmlns:w=\"{W}\"><w:body>{body}</w:body></w:document>");
    let found = pitches(&[
        RawMember::new("[Content_Types].xml", CT_XML.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
    ]);
    let line = |single: f64| single * 278.0 / 240.0;
    let expected = [
        line(13.799) + 8.0,
        2.0 * line(13.799) + 8.0,
        line(14.65) + 8.0,
    ];
    assert_eq!(found.len(), expected.len());
    for (found, expected) in found.iter().zip(expected) {
        assert!((found - expected).abs() < 0.05, "{found} {expected}");
    }
}

/// `w1-tables` (Word for Mac 16.115): a table style's indent and the cell
/// margins of its conditional formats apply.
#[test]
fn a_table_style_s_indent_and_conditional_margins_apply() {
    let style = r#"<w:style w:type="table" w:styleId="Ind"><w:name w:val="Ind"/><w:tblPr><w:tblInd w:w="720" w:type="dxa"/></w:tblPr><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:top w:w="400" w:type="dxa"/></w:tcMar></w:tcPr></w:tblStylePr></w:style>"#;
    let row = "<w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr>";
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Ind"/><w:tblLook w:firstRow="1"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{row}{row}</w:tbl>"#
    );
    let doc = Document::open_bytes(&styled_package(&body, style), &Limits::default()).unwrap();
    let records = records_of(&doc);
    let lines: Vec<&LineRecord> = text_lines(&records).filter(|l| l.text == "cell").collect();
    let plain = styled_package(&body.replace(r#"<w:tblStyle w:val="Ind"/>"#, ""), style);
    let plain = records_of(&Document::open_bytes(&plain, &Limits::default()).unwrap());
    let plain: Vec<&LineRecord> = text_lines(&plain).filter(|l| l.text == "cell").collect();
    assert!((lines[0].x - plain[0].x - 36.0).abs() < 0.01);
    assert!((lines[0].y - plain[0].y - 20.0).abs() < 0.01);
    let pitch = |l: &[&LineRecord]| l[1].y - l[0].y;
    assert!((pitch(&lines) - pitch(&plain)).abs() < 0.01);
}

/// `w1-tables` T8: a merge-start cell's line taller than its neighbours,
/// space before and all, holds none of the first row.
#[test]
fn a_merged_cell_s_taller_first_line_does_not_hold_its_first_row() {
    let cell = |merge: &str, content: &str| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>{merge}</w:tcPr>{content}</w:tc>"#)
    };
    let tall = r#"<w:p><w:pPr><w:spacing w:before="240"/></w:pPr><w:r><w:rPr><w:sz w:val="60"/></w:rPr><w:t>tall</w:t></w:r></w:p>"#;
    let rows = format!(
        "<w:tr>{}{}</w:tr><w:tr>{}{}</w:tr>",
        cell(r#"<w:vMerge w:val="restart"/>"#, tall),
        cell("", &para("a", "")),
        cell("<w:vMerge/>", "<w:p/>"),
        cell("", &para("b", "")),
    );
    let body = format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>{rows}</w:tbl>"#
    );
    let records =
        records_of(&Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap());
    let y = |text: &str| text_lines(&records).find(|l| l.text == text).unwrap().y;
    assert!((y("b") - y("a") - 2355.0 / 2048.0 * 11.0).abs() < 0.01);
}

/// `w2-cut-height`, `v2-set-short`: a row whose set height does not fit
/// moves; one split keeps the set height on its continued part.
#[test]
fn a_row_s_set_height_moves_it_or_holds_its_continued_part() {
    let pages = |height: u32, content: usize| {
        let cell: String = (0..content).map(|n| para(&format!("c{n}"), "")).collect();
        let filler: String = (0..44).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            r#"{filler}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:trPr><w:trHeight w:val="{height}"/></w:trPr><w:tc>{cell}</w:tc></w:tr></w:tbl>{}"#,
            para("after", "")
        );
        let doc = Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap();
        let records = records_of(&doc);
        let found = |text: &str| {
            let line = text_lines(&records).find(|l| l.text == text).unwrap();
            (line.page, line.y)
        };
        (
            found("c0"),
            found(&format!("c{}", content - 1)),
            found("after"),
        )
    };
    // The page has room for some 7 lines below the filler.
    let (first, last, _) = pages(4000, 8);
    assert_eq!((first.0, last.0), (2, 2));
    let (first, last, after) = pages(800, 10);
    assert_eq!((first.0, last.0, after.0), (1, 2, 2));
    assert!(after.1 - 72.0 >= 40.0 - 0.01, "{after:?}");
}

/// `w8-lines` (Word for Mac 16.115): characters of an East Asian `w:hAnsi`
/// font take its line beside another `w:ascii` one.
#[test]
fn an_east_asian_h_ansi_font_heightens_its_characters_lines() {
    let pitch = |text: &str| {
        let run = format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="MS Gothic"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
        );
        let placed = estimate(&format!("{run}{run}"), "").placed;
        placed[1].y - placed[0].y
    };
    assert!((pitch("plain") - 2355.0 / 2048.0 * 11.0).abs() < 0.01);
    assert!(pitch("caf\u{e9}") > 1.25 * 11.0);
}

/// `p4-hansi-line-height` (Word for Mac 16.115): any other font of the
/// `w:hAnsi` slot gives its characters its line too.
#[test]
fn an_h_ansi_font_gives_its_characters_its_line() {
    let pitch = |text: &str| {
        let run = format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Verdana"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
        );
        let placed = estimate(&format!("{run}{run}"), "").placed;
        placed[1].y - placed[0].y
    };
    assert!((pitch("plain") - 2355.0 / 2048.0 * 11.0).abs() < 0.01);
    // Verdana's line is 1.215 em, Arial's 1.150.
    assert!(pitch("caf\u{e9}") > 1.2 * 11.0);
}

/// `p2-keep-next-page-break` (Word for Mac 16.115): a manual page break
/// ends what keep-with-next has to fit.
#[test]
fn keep_with_next_needs_no_more_than_the_lines_up_to_a_page_break() {
    let broken = r#"<w:r><w:t>before</w:t><w:br w:type="page"/><w:t>after</w:t></w:r>"#;
    let heading_page = |head: &str, next: &str| {
        // 51 lines fit the page; the heading is the 50th.
        let filler: String = (0..49).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!("{filler}{head}{next}");
        let placed = estimate(&body, "").placed;
        placed[49].page
    };
    let head = para("HEAD", "<w:keepNext/>");
    for ppr in ["", "<w:keepLines/>", "<w:widowControl w:val=\"0\"/>"] {
        let next = format!("<w:p><w:pPr>{ppr}</w:pPr>{broken}</w:p>");
        assert_eq!(heading_page(&head, &next), 1, "{ppr}");
    }
    let head = format!("<w:p><w:pPr><w:keepNext/></w:pPr>{broken}</w:p>");
    assert_eq!(heading_page(&head, &para("end", "")), 1);
}

/// `r1-row-split-cells` (Word for Mac 16.115): a row splits at a page's
/// foot only where every cell with a line places one, and no cell places a
/// paragraph's first line alone; else the row moves whole. In mode 15.
#[test]
fn a_row_splits_only_where_every_cell_with_a_line_places_one() {
    let lines = |name: &str, count: usize| -> String {
        (0..count)
            .map(|n| para(&format!("{name}{n}"), ""))
            .collect()
    };
    let wrapped = |count: usize| {
        let text: String = (0..count)
            .map(|n| format!("<w:r><w:t>w{n}</w:t><w:br/></w:r>"))
            .collect();
        format!("<w:p>{text}<w:r><w:t>end</w:t></w:r></w:p>")
    };
    // The page the row's first cell starts on, with room for some lines
    // below `filler` ones.
    let starts = |filler: usize, other: &str| {
        let body = format!(
            r#"{}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{}</w:tc><w:tc>{other}</w:tc></w:tr></w:tbl>"#,
            lines("f", filler),
            lines("c", 6),
        );
        let body = format!("{body}<w:sectPr>{SECT_PR}</w:sectPr>");
        let mode = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;
        let doc = open(&package_with(&body, "", Some(mode)));
        let records = records_of(&doc);
        text_lines(&records).find(|l| l.text == "c0").unwrap().page
    };
    // 51 lines fit the page: two below the filler.
    let filler = 49;
    assert_eq!(starts(filler, &lines("o", 1)), 1);
    assert_eq!(starts(filler, &para("", "")), 1);
    let tall = para("tall", r#"<w:spacing w:before="720"/>"#);
    assert_eq!(starts(filler, &tall), 2);
    // Three lines under widow control: none goes with room for two.
    assert_eq!(starts(filler, &wrapped(2)), 2);
    assert_eq!(starts(filler - 1, &wrapped(2)), 1);
}

/// `r2`-`r4`, `r7c`-`r7e` and `p1-docdefaults-ppr-only` (Word for Mac
/// 16.115): each half of `w:docDefaults` left out takes Word's defaults, as
/// a package with no styles part takes both.
#[test]
fn absent_or_empty_document_defaults_take_word_s() {
    let package = |body: &str, styles: Option<&str>| {
        let document = format!(r#"<w:document xmlns:w="{W}"><w:body>{body}</w:body></w:document>"#);
        let styles = styles.map(|inner| format!(r#"<w:styles xmlns:w="{W}">{inner}</w:styles>"#));
        let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";
        let part =
            format!(r#"<Override PartName="/word/styles.xml" ContentType="{kind}"/></Types>"#);
        let ct = CT_XML.replace("</Types>", &part);
        let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
        let mut members = vec![
            RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
            RawMember::new("word/document.xml", document.as_bytes()),
        ];
        match &styles {
            Some(styles) => members.extend([
                RawMember::new("[Content_Types].xml", ct.as_bytes()),
                RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
                RawMember::new("word/styles.xml", styles.as_bytes()),
            ]),
            None => members.push(RawMember::new("[Content_Types].xml", CT_XML.as_bytes())),
        }
        build_zip(&members)
    };
    let body = format!("{}{}", para("one", ""), para("two", ""));
    let pitch = |styles: Option<&str>| {
        let doc = Document::open_bytes(&package(&body, styles), &Limits::default()).unwrap();
        let records = records_of(&doc);
        let y = |text: &str| text_lines(&records).find(|l| l.text == text).unwrap().y;
        y("two") - y("one")
    };
    let none = pitch(None);
    assert!(none > 20.0, "{none}");
    for styles in ["", "<w:docDefaults/>"] {
        assert!((pitch(Some(styles)) - none).abs() < 0.01, "{styles}");
    }
    let halves = |inner: &str| pitch(Some(&format!("<w:docDefaults>{inner}</w:docDefaults>")));
    // Neither: Times New Roman 10, single.
    let neither = halves("<w:rPrDefault/><w:pPrDefault/>");
    assert!(neither < 13.0, "{neither}");
    // No paragraph half: 8 points after and 278/240 lines.
    let run = halves("<w:rPrDefault/>");
    assert!((run - neither * 278.0 / 240.0 - 8.0).abs() < 0.1, "{run}");
    // No run half: 12 points, single, nothing after.
    let paragraph = halves("<w:pPrDefault/>");
    assert!(paragraph > 13.0 && paragraph < 18.0, "{paragraph}");
}

/// `s5-cellafter` (Word for Mac 16.115): a cell's last line also needs room
/// for its space after. It moves on when that does not fit, under widow
/// control with a line before it in mode 15, and alone below.
#[test]
fn a_cell_s_last_line_needs_room_for_its_space_after() {
    let pages = |filler: usize, mode: &str| {
        let lines: String = (1..4)
            .map(|n| format!("<w:r><w:t>w{n}</w:t><w:br/></w:r>"))
            .collect();
        let cell = format!(
            r#"<w:p><w:pPr><w:spacing w:after="400"/></w:pPr>{lines}<w:r><w:t>w4</w:t></w:r></w:p>"#
        );
        let filler: String = (0..filler).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            r#"{filler}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{cell}</w:tc></w:tr></w:tbl><w:sectPr>{SECT_PR}</w:sectPr>"#
        );
        let settings = format!(
            r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat>"#
        );
        let doc = open(&package_with(&body, "", Some(&settings)));
        let records = records_of(&doc);
        ["w2", "w3", "w4"].map(|text| text_lines(&records).find(|l| l.text == text).unwrap().page)
    };
    // 51 lines fit the page: the four below the filler, not the 20 points.
    assert_eq!(pages(47, "15"), [1, 2, 2]);
    assert_eq!(pages(47, "14"), [1, 1, 2]);
    assert_eq!(pages(45, "15"), [1, 1, 1]);
}

/// A continued part keeps the row's set height no further than the page's
/// bottom.
#[test]
fn a_continued_part_of_a_set_height_row_stays_above_the_bottom_margin() {
    let lines: String = (0..60).map(|n| para(&format!("c{n}"), "")).collect();
    let body = format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc>{}</w:tc></w:tr><w:tr><w:trPr><w:trHeight w:val="14000"/></w:trPr><w:tc>{lines}</w:tc></w:tr></w:tbl>{}"#,
        para("header", ""),
        para("after", "")
    );
    let records =
        records_of(&Document::open_bytes(&styled_package(&body, ""), &Limits::default()).unwrap());
    let parts: Vec<_> = row_parts(&records).collect();
    assert!(parts.iter().any(|part| part.row == 1 && !part.first));
    for part in parts {
        assert!(part.y + part.height <= 720.0 + 0.01, "{part:?}");
    }
}

/// `q1`-`q3` (Word for Mac 16.115): a line kept at a page's foot needs the
/// row's widest bottom margin below it, and widow control applies in mode
/// 15 only.
#[test]
fn a_split_row_keeps_room_for_its_widest_bottom_margin() {
    let pages = |filler: usize, mode: &str, margin: u32| {
        let lines: String = (1..6)
            .map(|n| format!("<w:r><w:t>w{n}</w:t><w:br/></w:r>"))
            .collect();
        let long = format!("<w:tc><w:p>{lines}<w:r><w:t>w6</w:t></w:r></w:p></w:tc>");
        let short = format!(
            r#"<w:tc><w:tcPr><w:tcMar><w:bottom w:w="{margin}" w:type="dxa"/></w:tcMar></w:tcPr>{}</w:tc>"#,
            para("n", "")
        );
        let filler: String = (0..filler).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            r#"{filler}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr>{long}{short}</w:tr></w:tbl><w:sectPr>{SECT_PR}</w:sectPr>"#
        );
        let settings = format!(
            r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat>"#
        );
        let doc = open(&package_with(&body, "", Some(&settings)));
        let records = records_of(&doc);
        ["w1", "w3", "w4", "w5"]
            .map(|text| text_lines(&records).find(|l| l.text == text).unwrap().page)
    };
    // 51 lines fit the page: four of the six below the filler, three with
    // the short cell's 6 points below them.
    assert_eq!(pages(47, "15", 0), [1, 1, 1, 2]);
    assert_eq!(pages(47, "15", 120), [1, 1, 2, 2]);
    // Room for one line: widow control moves the row whole in mode 15.
    assert_eq!(pages(50, "15", 0), [2, 2, 2, 2]);
    assert_eq!(pages(50, "14", 0), [1, 2, 2, 2]);
}

/// `q6-spaceafter` (Word for Mac 16.115): in a splitting row, a kept line
/// ending a paragraph needs its space after too.
#[test]
fn a_split_row_keeps_room_for_a_paragraph_s_space_after() {
    let pages = |after: u32| {
        let lines = |names: [&str; 3]| {
            let [a, b, c] = names;
            format!("<w:r><w:t>{a}</w:t><w:br/><w:t>{b}</w:t><w:br/><w:t>{c}</w:t></w:r>")
        };
        let cell = format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr>{}</w:p><w:p>{}</w:p>"#,
            lines(["w1", "w2", "w3"]),
            lines(["w4", "w5", "w6"])
        );
        let filler: String = (0..48).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            r#"{filler}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{cell}</w:tc></w:tr></w:tbl><w:sectPr>{SECT_PR}</w:sectPr>"#
        );
        let mode = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="14"/></w:compat>"#;
        let doc = open(&package_with(&body, "", Some(mode)));
        let records = records_of(&doc);
        ["w2", "w3"].map(|text| text_lines(&records).find(|l| l.text == text).unwrap().page)
    };
    // 51 lines fit the page: three of the cell's below the filler.
    assert_eq!(pages(0), [1, 1]);
    assert_eq!(pages(400), [1, 2]);
}

/// `row-move/q6` group D and `q7` group S (Word for Mac 16.115): a part
/// continuing a row and starting with a paragraph keeps its space before
/// less the space after above it; one starting inside a paragraph, none.
#[test]
fn a_continued_part_keeps_its_first_paragraph_s_space_before() {
    let top = |filler: usize, first: &str, after: u32| {
        let lines = |names: [&str; 3]| {
            let [a, b, c] = names;
            format!("<w:r><w:t>{a}</w:t><w:br/><w:t>{b}</w:t><w:br/><w:t>{c}</w:t></w:r>")
        };
        let cell = format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr>{}</w:p><w:p><w:pPr><w:spacing w:before="200"/></w:pPr>{}</w:p>"#,
            lines(["w1", "w2", "w3"]),
            lines(["w4", "w5", "w6"])
        );
        let filler: String = (0..filler).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            r#"{filler}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{cell}</w:tc></w:tr></w:tbl><w:sectPr>{SECT_PR}</w:sectPr>"#
        );
        let mode = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="14"/></w:compat>"#;
        let doc = open(&package_with(&body, "", Some(mode)));
        let records = records_of(&doc);
        let line = text_lines(&records).find(|l| l.text == first).unwrap();
        assert_eq!(line.page, 2, "{first}");
        line.y
    };
    // 51 lines fit the page: three, then two, of the cell's below the filler.
    let inside = top(49, "w3", 0);
    for (after, kept) in [(0, 10.0), (80, 6.0), (300, 0.0)] {
        let first = top(47, "w4", after);
        assert!((first - inside - kept).abs() < 0.01, "{after}: {first}");
    }
}

/// `row-move/q1` to `q3` (Word for Mac 16.115): before 2013, a margin
/// written on a table does not hang out in a package with no table style.
#[test]
fn a_package_with_no_table_style_hangs_no_margin_out() {
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblCellMar><w:left w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="4680"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>{}<w:sectPr>{SECT_PR}</w:sectPr>"#,
        para("Cell", ""),
        para("", "")
    );
    let left = |styles: &str| {
        let doc = open(&package_with(&body, styles, None));
        let records = records_of(&doc);
        round(row_parts(&records).next().unwrap().x)
    };
    assert_eq!(left(""), 72.0);
    let normal = r#"<w:style w:type="table" w:default="1" w:styleId="N"><w:name w:val="Normal Table"/></w:style>"#;
    assert_eq!(left(normal), 66.6);
}

/// The page each of `texts` is on in a document of `filler` lines and
/// `table`, in compatibility mode 14.
fn pages_after<const N: usize>(filler: usize, table: &str, texts: [&str; N]) -> [u32; N] {
    let filler: String = (0..filler).map(|n| para(&format!("f{n}"), "")).collect();
    let body = format!("{filler}{table}<w:sectPr>{SECT_PR}</w:sectPr>");
    let mode = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="14"/></w:compat>"#;
    let doc = open(&package_with(&body, "", Some(mode)));
    let records = records_of(&doc);
    texts.map(|text| text_lines(&records).find(|l| l.text == text).unwrap().page)
}

fn equal_columns(columns: usize, rows: &str) -> String {
    let grid = r#"<w:gridCol w:w="4000"/>"#.repeat(columns);
    format!("<w:tbl><w:tblPr/><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>")
}

fn numbered_lines(name: &str, count: usize) -> String {
    (1..=count)
        .map(|n| para(&format!("{name}{n}"), ""))
        .collect()
}

/// `leftovers-t1` E and F, `row-move/q4-6` and `q7` (Word for Mac 16.115):
/// where a row splits, a merge going on below it keeps no line below what
/// the other cells keep; one ending in the row keeps what fits.
#[test]
fn a_running_merge_keeps_no_line_below_the_other_cells() {
    let tall = r#"<w:p><w:pPr><w:spacing w:before="2000"/></w:pPr></w:p>"#;
    let pages = |rows: usize| {
        let cell = |properties: &str, content: &str| {
            format!("<w:tc><w:tcPr>{properties}</w:tcPr>{content}</w:tc>")
        };
        let mut table = format!(
            "<w:tr>{}{}</w:tr>",
            cell(r#"<w:vMerge w:val="restart"/>"#, &numbered_lines("m", 8)),
            cell("", &(para("o1", "") + tall)),
        );
        for _ in 1..rows {
            table += &format!(
                "<w:tr>{}{}</w:tr>",
                cell("<w:vMerge/>", &para("", "")),
                cell("", &para("next", "")),
            );
        }
        pages_after(47, &equal_columns(2, &table), ["o1", "m1", "m2", "m4"])
    };
    // 51 lines fit the page: four of the merge's below the filler.
    assert_eq!(pages(2), [1, 1, 2, 2]);
    assert_eq!(pages(1), [1, 1, 1, 1]);
}

/// `leftovers-t1` H, I and K (Word for Mac 16.115): a nested line needs its
/// own cell's bottom margin below it too, and a paragraph before a nested
/// table its space after.
/// `beta-docs/probe-nested-565` (Word for Mac 16.115): a row split inside a
/// nested row goes on below the nested cell's top margin as well as the
/// outer cell's.
#[test]
fn a_split_nested_row_goes_on_below_its_own_top_margin() {
    let first_on_page_two = |margin: u32| {
        let inner = format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcMar><w:top w:w="{margin}" w:type="dxa"/></w:tcMar></w:tcPr>{}</w:tc></w:tr>"#,
            numbered_lines("n", 12)
        );
        let outer = format!(
            "<w:tr><w:tc>{}<w:p/></w:tc></w:tr>",
            equal_columns(1, &inner)
        );
        let filler: String = (0..44).map(|n| para(&format!("f{n}"), "")).collect();
        let body = format!(
            "{filler}{}<w:sectPr>{SECT_PR}</w:sectPr>",
            equal_columns(1, &outer)
        );
        let records = records_of(&open(&package_with(&body, "", None)));
        let line = text_lines(&records)
            .find(|l| l.page == 2 && l.text.starts_with('n'))
            .unwrap();
        (line.text.clone(), line.y)
    };
    let (none, with) = (first_on_page_two(0), first_on_page_two(57));
    assert!((with.1 - none.1 - 2.85).abs() < 0.01, "{none:?} {with:?}");
}

#[test]
fn a_split_row_keeps_room_below_nested_lines_and_before_nested_tables() {
    let nested = |margin: u32| {
        let inner = format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcMar><w:bottom w:w="{margin}" w:type="dxa"/></w:tcMar></w:tcPr>{}</w:tc></w:tr>"#,
            numbered_lines("n", 6)
        );
        let outer = format!(
            "<w:tr><w:tc>{}<w:p/></w:tc></w:tr>",
            equal_columns(1, &inner)
        );
        equal_columns(1, &outer)
    };
    // 51 lines fit the page: three of the cell's below the filler.
    assert_eq!(pages_after(48, &nested(0), ["n3", "n4"]), [1, 2]);
    assert_eq!(pages_after(48, &nested(120), ["n2", "n3"]), [1, 2]);
    let after = |twips: u32| {
        let inner = format!("<w:tr><w:tc>{}</w:tc></w:tr>", numbered_lines("n", 3));
        let content = format!(
            r#"{}<w:p><w:pPr><w:spacing w:after="{twips}"/></w:pPr><w:r><w:t>p3</w:t></w:r></w:p>{}<w:p/>"#,
            numbered_lines("p", 2),
            equal_columns(1, &inner)
        );
        let table = equal_columns(1, &format!("<w:tr><w:tc>{content}</w:tc></w:tr>"));
        pages_after(48, &table, ["p2", "p3"])
    };
    assert_eq!(after(0), [1, 1]);
    assert_eq!(after(200), [1, 2]);
}

const KEEP: &str = "<w:keepNext/>";

/// A bordered three-column table: `cells(row)` gives each row's trPr and
/// its first, second and third cells' content.
fn kept_table(rows: usize, cells: impl Fn(usize) -> (String, [String; 3])) -> String {
    let border = |side: &str| format!("<w:{side} w:val=\"single\" w:sz=\"4\"/>");
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .iter()
        .map(|side| border(side))
        .collect();
    let rows: String = (0..rows)
        .map(|row| {
            let (tr_pr, cells) = cells(row);
            let cells: String = cells
                .iter()
                .map(|content| format!("<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{content}</w:tc>"))
                .collect();
            format!("<w:tr><w:trPr>{tr_pr}</w:trPr>{cells}</w:tr>")
        })
        .collect();
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"9000\" w:type=\"dxa\"/><w:tblBorders>{borders}</w:tblBorders><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{rows}</w:tbl>"
    )
}

/// One-line rows `R00`, `R01`, ..., each cell's paragraph kept with the
/// next where `kept(row, column)`.
fn kept_rows(rows: usize, kept: impl Fn(usize, usize) -> bool) -> String {
    kept_table(rows, |row| {
        let cell = |column: usize| {
            let ppr = if kept(row, column) { KEEP } else { "" };
            para(&format!("R{row:02}C{}", column + 1), ppr)
        };
        (String::new(), [cell(0), cell(1), cell(2)])
    })
}

/// `filler` lines, `table` and a closing paragraph, laid out in Word mode
/// `mode`. Letter, 1-inch margins, Arial 11: 51 lines a page.
fn keep_records(filler: usize, table: &str, mode: u8) -> Vec<Record> {
    let lines: String = (1..=filler)
        .map(|i| para(&format!("Body {i}"), ""))
        .collect();
    let settings = format!(
        "<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{mode}\"/></w:compat>"
    );
    let body = format!(
        "{lines}{table}{}<w:sectPr>{SECT_PR}</w:sectPr>",
        para("After the table", "")
    );
    records_of(&open_bytes(&package_with(&body, "", Some(&settings))))
}

fn pages_of(records: &[Record], texts: &[&str]) -> Vec<u32> {
    texts.iter().map(|text| page_of(records, text)).collect()
}

// Word for Mac 16.115 (probes kn01-kn24): a row whose first paragraph is
// kept with the next stays with the next row; a chain of such rows that does
// not fit below other content starts a page, even one taller than the page.
#[test]
fn rows_kept_with_the_next_move_the_table_to_the_next_page() {
    for mode in [12, 14, 15] {
        let records = keep_records(43, &kept_rows(20, |_, _| true), mode);
        assert_eq!(
            pages_of(&records, &["Body 43", "R00C1", "R19C1"]),
            [1, 2, 2],
            "mode {mode}"
        );
    }
    let records = keep_records(43, &kept_rows(80, |_, _| true), 15);
    assert_eq!(pages_of(&records, &["R00C1", "R48C1", "R49C1"]), [2, 2, 3]);
    let records = keep_records(0, &kept_rows(80, |_, _| true), 15);
    assert_eq!(pages_of(&records, &["R00C1", "R48C1", "R49C1"]), [1, 1, 2]);
}

#[test]
fn a_chain_of_kept_rows_breaks_before_its_first_row() {
    let records = keep_records(43, &kept_rows(20, |row, _| (6..=11).contains(&row)), 15);
    assert_eq!(pages_of(&records, &["R05C1", "R06C1"]), [1, 2]);
    // Only the row's first paragraph counts.
    let first_cell = keep_records(
        43,
        &kept_rows(20, |row, column| (6..=11).contains(&row) && column == 0),
        15,
    );
    assert_eq!(pages_of(&first_cell, &["R05C1", "R06C1"]), [1, 2]);
    let last_cell = keep_records(
        43,
        &kept_rows(20, |row, column| (6..=11).contains(&row) && column == 2),
        15,
    );
    assert_eq!(pages_of(&last_cell, &["R06C1", "R07C1"]), [1, 2]);
    // kn06, kn07: two paragraphs a cell, the first or the last kept.
    let two = |kept: usize| {
        kept_table(20, |row| {
            let cell = |column: usize| {
                (0..2)
                    .map(|k| {
                        let ppr = if (6..=11).contains(&row) && k == kept {
                            KEEP
                        } else {
                            ""
                        };
                        para(&format!("R{row:02}C{}p{}", column + 1, k + 1), ppr)
                    })
                    .collect::<String>()
            };
            (String::new(), [cell(0), cell(1), cell(2)])
        })
    };
    let first = keep_records(36, &two(0), 15);
    assert_eq!(pages_of(&first, &["R05C1p1", "R06C1p1"]), [1, 2]);
    let last = keep_records(36, &two(1), 15);
    assert_eq!(pages_of(&last, &["R06C1p1"]), [1]);
}

#[test]
fn a_nested_table_s_first_paragraph_keeps_the_row_holding_it() {
    let nested = |row: usize| {
        let inner = format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"1400\" w:type=\"dxa\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"1400\"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
            para(&format!("N{row:02}"), KEEP)
        );
        format!("{inner}{}", para(&format!("R{row:02}C1"), ""))
    };
    let table = kept_table(20, |row| {
        let first = if (6..=11).contains(&row) {
            nested(row)
        } else {
            para(&format!("R{row:02}C1"), "")
        };
        (String::new(), [first, para("", ""), para("", "")])
    });
    let records = keep_records(40, &table, 15);
    assert_eq!(pages_of(&records, &["R05C1", "N06"]), [1, 2]);
}

#[test]
fn a_kept_chain_needs_a_cant_split_next_row_whole() {
    // Rows 6 to 8 keep with row 9, eight lines tall.
    let table = |tr_pr: &str| {
        kept_table(14, |row| {
            let text = if row == 9 {
                (1..=8)
                    .map(|line| format!("R09L{line}"))
                    .collect::<Vec<_>>()
                    .join("<w:br/>")
            } else {
                format!("R{row:02}C1")
            };
            let ppr = if (6..=8).contains(&row) { KEEP } else { "" };
            let first = format!(
                "<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{}</w:t></w:r></w:p>",
                text.replace("<w:br/>", "</w:t><w:br/><w:t>")
            );
            let tr_pr = if row == 9 { tr_pr } else { "" };
            (tr_pr.to_string(), [first, para("", ""), para("", "")])
        })
    };
    let splits = keep_records(38, &table(""), 15);
    assert_eq!(pages_of(&splits, &["R08C1", "R09L1", "R09L4"]), [1, 1, 2]);
    let whole = keep_records(38, &table("<w:cantSplit/>"), 15);
    assert_eq!(pages_of(&whole, &["R05C1", "R06C1", "R09L1"]), [1, 2, 2]);
}

#[test]
fn a_kept_last_row_stays_with_the_paragraph_after_the_table() {
    // Ten rows end just above the bottom margin; the paragraph after does not fit.
    let last = keep_records(40, &kept_rows(10, |row, _| row == 9), 15);
    assert_eq!(
        pages_of(&last, &["R08C1", "R09C1", "After the table"]),
        [1, 2, 2]
    );
    let none = keep_records(40, &kept_rows(10, |_, _| false), 15);
    assert_eq!(pages_of(&none, &["R09C1", "After the table"]), [1, 2]);
}

#[test]
fn header_rows_go_with_a_kept_first_row() {
    let table = |kept: &dyn Fn(usize) -> bool| {
        kept_table(21, |row| {
            let (tr_pr, text) = if row == 0 {
                ("<w:tblHeader/>".to_string(), "Head".to_string())
            } else {
                (String::new(), format!("R{:02}C1", row - 1))
            };
            let ppr = if kept(row) { KEEP } else { "" };
            (tr_pr, [para(&text, ppr), para("", ""), para("", "")])
        })
    };
    let all = keep_records(43, &table(&|row| row > 0), 15);
    assert_eq!(pages_of(&all, &["Head", "R00C1"]), [2, 2]);
    let some = keep_records(43, &table(&|row| (7..=12).contains(&row)), 15);
    assert_eq!(pages_of(&some, &["Head", "R05C1", "R06C1"]), [1, 1, 2]);
    let repeats = text_lines(&some).filter(|line| line.text == "Head").count();
    assert_eq!(repeats, 2);
}

#[test]
fn a_kept_heading_goes_with_kept_rows_that_fit_on_a_page() {
    let heading = para("Heading", KEEP);
    let fits = keep_records(42, &format!("{heading}{}", kept_rows(20, |_, _| true)), 15);
    assert_eq!(pages_of(&fits, &["Body 42", "Heading", "R00C1"]), [1, 2, 2]);
}

// Word for Mac 16.115 (kn10, kn25, review-pr169-b): a chain reaching kept
// rows moves when it does not fit, even taller than a page; then, at the top
// of the page, its table moves on alone in mode 15 and follows by room below.
#[test]
fn a_kept_heading_before_rows_taller_than_a_page() {
    let chain = format!("{}{}", para("Heading", KEEP), kept_rows(80, |_, _| true));
    for (filler, mode, pages) in [
        (0, 15, [1, 2]),
        (0, 12, [1, 1]),
        (42, 15, [2, 3]),
        (42, 12, [2, 2]),
    ] {
        let records = keep_records(filler, &chain, mode);
        assert_eq!(
            pages_of(&records, &["Heading", "R00C1"]),
            pages,
            "{filler} {mode}"
        );
    }
}

/// A keepNext heading before each table, kept rows `R<table><row>`,
/// `rows[table]` of them.
fn headed_tables(rows: &[usize]) -> String {
    rows.iter()
        .enumerate()
        .map(|(pair, &rows)| {
            let table = kept_table(rows, |row| {
                let cell = para(&format!("R{pair}{row}"), KEEP);
                (String::new(), [cell, para("", KEEP), para("", KEEP)])
            });
            format!("{}{table}", para(&format!("Heading {pair}"), KEEP))
        })
        .collect()
}

// Word for Mac 16.115 (kn27): the chain moves once; on the next page a
// table that does not fit splits by room in mode 12 and moves with its kept
// rows alone in mode 15, its heading staying.
#[test]
fn a_chain_of_kept_tables_moves_once() {
    let rows = [11, 6, 6, 6, 6, 6, 6, 6, 6];
    for (mode, r60) in [(12, 2), (14, 2), (15, 3)] {
        let records = keep_records(10, &headed_tables(&rows), mode);
        let pages = text_lines(&records).map(|line| line.page).max();
        assert_eq!(pages, Some(3), "mode {mode}");
        let expected = [2, 2, r60, 3];
        let found = pages_of(&records, &["Heading 0", "Heading 6", "R60", "R61"]);
        assert_eq!(found, expected, "mode {mode}");
    }
}

// Word for Mac 16.115 (kn32, kn33): a table inside a chain needs its kept
// rows and the start of the row after them, not the paragraph after it.
#[test]
fn a_table_inside_a_chain_needs_its_kept_rows_only() {
    let unkept_after = kept_table(8, |row| {
        let ppr = if row <= 2 { KEEP } else { "" };
        (
            String::new(),
            [para(&format!("T{row}"), ppr), para("", ""), para("", "")],
        )
    });
    let body = format!(
        "{}{}{}{unkept_after}",
        para("Heading 0", KEEP),
        kept_rows(44, |_, _| true),
        para("Heading 1", KEEP)
    );
    let records = keep_records(0, &body, 15);
    assert_eq!(pages_of(&records, &["Heading 1", "T0", "T3"]), [1, 2, 2]);
    let body = format!("{}{}", para("Heading 0", KEEP), kept_rows(48, |_, _| true));
    let records = keep_records(0, &body, 15);
    assert_eq!(pages_of(&records, &["R47C1", "After the table"]), [1, 2]);
}

#[test]
fn a_row_that_moves_with_its_chain_starts_under_the_table_s_border() {
    // A 3-point top border over 0.5-point inside borders: row 6 starts
    // page 2 under the top border, as row 0 starts the table.
    let table = kept_rows(20, |row, _| (6..=11).contains(&row)).replacen(
        "<w:top w:val=\"single\" w:sz=\"4\"/>",
        "<w:top w:val=\"single\" w:sz=\"24\"/>",
        1,
    );
    let records = keep_records(43, &table, 15);
    let inset = |row: usize, page: u32| {
        let part = row_parts(&records)
            .find(|part| part.row == row && part.page == page)
            .unwrap();
        let line = text_lines(&records)
            .find(|l| l.text == format!("R{row:02}C1"))
            .unwrap();
        (part.y, line.y - part.y)
    };
    let (_, first) = inset(0, 1);
    assert_eq!(inset(6, 2), (72.0, first));
}

// Word for Mac 16.115 (kn34): a chain of paragraphs taller than a page moves
// when it reaches kept rows, in modes 12 and 15. Without them it stays, as
// before.
#[test]
fn a_paragraph_chain_taller_than_a_page_moves_when_it_reaches_kept_rows() {
    let chain: String = (1..=65).map(|i| para(&format!("Kept {i}"), KEEP)).collect();
    for mode in [12, 15] {
        let rows = format!("{chain}{}", kept_rows(5, |_, _| true));
        let records = keep_records(10, &rows, mode);
        assert_eq!(
            pages_of(&records, &["Body 10", "Kept 1"]),
            [1, 2],
            "mode {mode}"
        );
    }
    let plain = format!("{chain}{}", kept_rows(5, |_, _| false));
    let records = keep_records(10, &plain, 15);
    assert_eq!(pages_of(&records, &["Body 10", "Kept 1"]), [1, 1]);
}

#[test]
fn a_table_keeps_with_what_follows_by_its_last_row() {
    // The first table's first row is kept, its last is not: the heading after
    // it starts its own chain, which moves with its table in mode 12.
    let first = kept_rows(3, |row, _| row == 0).replace("R0", "F0");
    let body = format!(
        "{first}{}{}",
        para("Heading", KEEP),
        kept_rows(20, |_, _| true)
    );
    let records = keep_records(30, &body, 12);
    assert_eq!(
        pages_of(&records, &["F02C1", "Heading", "R00C1"]),
        [1, 2, 2]
    );
}

#[test]
fn a_kept_heading_needs_a_cant_split_row_after_kept_rows_whole() {
    let chain = |tr_pr: &str| {
        let table = kept_table(6, |row| {
            let text = if row == 3 {
                (1..=8)
                    .map(|line| format!("T3L{line}"))
                    .collect::<Vec<_>>()
                    .join("</w:t><w:br/><w:t>")
            } else {
                format!("T{row}")
            };
            let ppr = if row <= 2 { KEEP } else { "" };
            let first = format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>");
            let tr_pr = if row == 3 { tr_pr } else { "" };
            (tr_pr.to_string(), [first, para("", ""), para("", "")])
        });
        format!("{}{table}", para("Heading", KEEP))
    };
    let splits = keep_records(43, &chain(""), 15);
    assert_eq!(pages_of(&splits, &["Heading", "T3L1", "T3L8"]), [1, 1, 2]);
    let whole = keep_records(43, &chain("<w:cantSplit/>"), 15);
    assert_eq!(pages_of(&whole, &["Body 43", "Heading", "T3L1"]), [1, 2, 2]);
}

/// No width for text: a line a character.
const NO_WIDTH: &str = "<w:ind w:left=\"12000\"/>";

/// `content` in a one-cell table 200 twips wide.
fn in_cell(content: &str) -> String {
    format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"200\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w=\"200\" w:type=\"dxa\"/></w:tcPr>{content}</w:tc></w:tr></w:tbl>{}",
        para("", "")
    )
}

fn layout_within(package: &[u8], max_xml_units: u64) -> docrs::Result<docrs::layout::Layout> {
    let limits = Limits {
        max_xml_units,
        ..Limits::default()
    };
    let doc = Document::open_bytes(package, &limits)?;
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    layout(&txn, &main, Vec::new())
}

#[test]
fn text_broken_a_character_a_line_takes_at_most_a_line_a_unit() {
    // 4,000 hyphens: about 250 units of text, 2,000 lines and more.
    let text = "-".repeat(4_000);
    for body in [para(&text, NO_WIDTH), in_cell(&para(&text, ""))] {
        let package = styled_package(&body, "");
        let error = layout_within(&package, 1_500).unwrap_err();
        assert_eq!(error.reason(), "max_layout_lines");
        assert!(error.to_string().contains("max_xml_units"), "{error}");
        assert!(layout_within(&package, 5_000).is_ok());
    }
}

/// The least work budget `package` lays out within.
fn least_work(package: &[u8]) -> u64 {
    let doc = Document::open_bytes(package, &Limits::default()).unwrap();
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let (mut low, mut high) = (0, 1 << 26);
    while low + 1 < high {
        let mid = (low + high) / 2;
        docrs::layout::set_test_layout_work(Some(mid));
        let fits = layout(&txn, &main, Vec::new()).is_ok();
        docrs::layout::set_test_layout_work(None);
        if fits { high = mid } else { low = mid }
    }
    high
}

#[test]
fn a_cell_split_over_many_pages_takes_work_by_its_lines() {
    // Bordered paragraphs, alternating so that each draws a box of its own.
    let split = |lines: usize| {
        let paras: String = (0..lines)
            .map(|line| {
                let kind = if line % 2 == 0 { "single" } else { "double" };
                para("x", &format!("<w:pBdr><w:top w:val=\"{kind}\" w:sz=\"4\" w:space=\"1\" w:color=\"000000\"/></w:pBdr>"))
            })
            .collect();
        let package = styled_package(&in_cell(&paras), "");
        assert!(layout_within(&package, 2_000_000).unwrap().pages as usize > lines / 60);
        least_work(&package)
    };
    let (once, twice) = (split(1_000), split(2_000));
    assert!(twice < once * 21 / 10, "{once} {twice}");
    // Each part's boxes are charged too: a box a paragraph, about 12 steps
    // a paragraph in all, 11 without them.
    assert!(twice - once > 11_600, "{once} {twice}");
}

#[test]
fn leader_characters_count_as_layout_work() {
    // A dot leader across a 22-inch page in 1-point text: about 5,400 dots
    // a paragraph.
    let leader = |paragraphs: usize| {
        let ppr = "<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"31000\"/></w:tabs>";
        let run = "<w:r><w:rPr><w:sz w:val=\"2\"/></w:rPr><w:tab/><w:t>x</w:t></w:r>";
        let body: String = (0..paragraphs)
            .map(|_| format!("<w:p><w:pPr>{ppr}</w:pPr>{run}</w:p>"))
            .collect();
        let sect = "<w:sectPr><w:pgSz w:w=\"31680\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"0\" w:bottom=\"1440\" w:left=\"0\" w:header=\"0\" w:footer=\"0\" w:gutter=\"0\"/></w:sectPr>";
        least_work(&package_with(&format!("{body}{sect}"), "", None))
    };
    let (one, ten) = (leader(1), leader(10));
    assert!(ten - one > 9 * 5_000, "{one} {ten}");
}

#[test]
fn a_header_s_leader_characters_count_as_layout_work() {
    // A dot leader across a 1-point line on each of ten pages: about
    // 1,600 dots a page.
    let leader = |leader: &str| {
        let header = format!(
            "<w:p><w:pPr><w:tabs><w:tab w:val=\"right\"{leader} w:pos=\"9000\"/></w:tabs></w:pPr><w:r><w:rPr><w:sz w:val=\"2\"/></w:rPr><w:tab/><w:t>x</w:t></w:r></w:p>"
        );
        let body = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".repeat(9);
        least_work(&with_header(&body, "", &header))
    };
    let (dots, none) = (leader(" w:leader=\"dot\""), leader(""));
    assert!(dots - none > 10 * 1_000, "{dots} {none}");
}

#[test]
fn a_row_split_over_pages_takes_work_for_each_cell_on_each_page() {
    // A cell of 400 lines splits its row over eight pages; each page
    // looks at and draws every other cell of the row.
    let split = |cells: usize| {
        let cell = |paras: String| {
            format!("<w:tc><w:tcPr><w:tcW w:w=\"100\" w:type=\"dxa\"/></w:tcPr>{paras}</w:tc>")
        };
        let row: String = std::iter::once(cell((0..400).map(|_| para("x", "")).collect()))
            .chain((0..cells).map(|_| cell(para("", ""))))
            .collect();
        let table = format!("<w:tbl><w:tr>{row}</w:tr></w:tbl>{}", para("", ""));
        let package = styled_package(&table, "");
        assert_eq!(layout_within(&package, 2_000_000).unwrap().pages, 8);
        least_work(&package)
    };
    let (alone, beside) = (split(0), split(200));
    assert!(beside - alone > 200 * 8 * 2, "{alone} {beside}");
}
