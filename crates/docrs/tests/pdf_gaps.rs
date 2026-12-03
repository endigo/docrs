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

use docrs::layout::{FontKind, FontSet, FontSetBuilder};
use docrs::pdf::{PdfOptions, PdfReport, preflight, render, used_fonts};
use docrs::{Document, Limits};
use reader::{Pdf, Value};
use support::{RawMember, build_zip};
use text::{assert_same_places, expected, glyphs, qpdf_check, records};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

fn fonts() -> FontSet {
    fonts_with(|_| {})
}

fn fonts_with(with: impl FnOnce(&mut FontSetBuilder)) -> FontSet {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fonts");
    let mut builder = FontSet::builder();
    for path in [
        "liberation/LiberationSerif-Regular.ttf",
        "inter/Inter[opsz,wght].ttf",
        "source-sans/SourceSans3-Regular.otf",
    ] {
        builder.add(std::fs::read(dir.join(path)).unwrap()).unwrap();
    }
    with(&mut builder);
    builder.build()
}

/// What a test document holds beside its body.
#[derive(Default)]
struct Parts {
    /// `(relationship id, kind, content)` of each header and footer.
    stories: Vec<(&'static str, &'static str, String)>,
    footnote: Option<String>,
    /// The footnote separator's paragraphs, for a footnote; else Word's line.
    separator: Option<String>,
    endnote: Option<String>,
    /// `dc:` and `cp:` elements of the core properties.
    core: String,
    /// `(name, value)` custom text properties.
    custom: Vec<(&'static str, &'static str)>,
    /// The content of the numbering part.
    numbering: Option<String>,
    /// The content of the settings part.
    settings: Option<String>,
    /// The content of the font table.
    font_table: Option<String>,
    /// The theme's minor font.
    minor_font: Option<&'static str>,
    /// The theme's major font, with a minor font.
    major_font: Option<&'static str>,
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
        let line = r#"<w:p><w:r><w:separator/></w:r></w:p>"#;
        let separator = parts.separator.as_deref().unwrap_or(line);
        let content = format!(
            r#"<w:footnote w:type="separator" w:id="-1">{separator}</w:footnote><w:footnote w:id="1">{note}</w:footnote>"#
        );
        part("footnotes", "footnotes", "w:footnotes", &content);
    }
    if let Some(note) = &parts.endnote {
        let content = format!(
            r#"<w:endnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:endnote><w:endnote w:id="1">{note}</w:endnote>"#
        );
        part("endnotes", "endnotes", "w:endnotes", &content);
    }
    if let Some(numbering) = &parts.numbering {
        part("numbering", "numbering", "w:numbering", numbering);
    }
    if let Some(settings) = &parts.settings {
        part("settings", "settings", "w:settings", settings);
    }
    if let Some(table) = &parts.font_table {
        part("fontTable", "fontTable", "w:fonts", table);
    }
    if let Some(font) = parts.minor_font {
        let major = parts.major_font.map_or_else(String::new, |major| {
            format!(r#"<a:majorFont><a:latin typeface="{major}"/></a:majorFont>"#)
        });
        types.push_str(r#"<Override PartName="/word/theme.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#);
        rels.push_str(&format!(
            r#"<Relationship Id="theme" Type="{RELS}/theme" Target="theme.xml"/>"#
        ));
        members.push((
            "word/theme.xml".to_string(),
            format!(
                r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:fontScheme name="t">{major}<a:minorFont><a:latin typeface="{font}"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#
            ),
        ));
    }
    members.push((
        "word/styles.xml".to_string(),
        format!(
            r#"<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/><w:sz w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults></w:styles>"#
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

const PAST: &str = "Error! Number cannot be represented in specified format.";

/// One section of `pages` pages, each holding `|`, numbered from `start` in
/// `fmt`, with a footer showing `instruction`.
fn numbered(fmt: &str, start: u32, instruction: &str, pages: usize) -> Document {
    let numbering = format!(
        r#"<w:footerReference w:type="default" r:id="number"/><w:pgNumType w:fmt="{fmt}" w:start="{start}"/>"#
    );
    let page_break = r#"<w:r><w:br w:type="page"/></w:r>"#;
    let body = vec![paragraph(&run("|")); pages].join(&paragraph(page_break))
        + &section(16000, 8000, &numbering);
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&field(instruction)))],
        ..Parts::default()
    };
    document(&body, &parts)
}

/// The numbers drawn between the `|` of each page.
fn numbers_drawn(drawn: &str) -> Vec<String> {
    drawn
        .split('|')
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn a_page_number_past_its_letters_or_numerals_is_written_as_word_writes_it() {
    const START: (&str, &str) = ("pdf_field_format_approximated", "page number start");
    const UNMEASURED: (&str, &str) = (
        "pdf_field_format_approximated",
        "page number past its format",
    );
    let shown = |document: &Document| {
        let (drawn, warnings) = rendered(document);
        (
            numbers_drawn(&drawn),
            warnings,
            refused_under_strict(document),
        )
    };
    let past = PAST.to_string();
    let ms = |count| "M".repeat(count);
    let cases = [
        (
            numbered("upperLetter", 780, "PAGE", 1),
            vec!["Z".repeat(30)],
            vec![],
        ),
        (
            numbered("lowerLetter", 780, "PAGE", 2),
            vec!["z".repeat(30), past.clone()],
            vec![UNMEASURED],
        ),
        (
            numbered("decimal", 780, "PAGE \\* ALPHABETIC", 2),
            vec!["Z".repeat(30), past.clone()],
            vec![UNMEASURED],
        ),
        (
            numbered("lowerLetter", 780, "PAGE \\* Upper", 2),
            vec!["Z".repeat(30), past.clone()],
            vec![UNMEASURED],
        ),
        (
            numbered("upperRoman", 3999, "PAGE", 1),
            vec!["MMMCMXCIX".to_string()],
            vec![START],
        ),
        (
            numbered("upperRoman", 3999, "PAGE", 2),
            vec!["MMMCMXCIX".to_string(), ms(4)],
            vec![START, UNMEASURED],
        ),
        (
            numbered("decimal", 4999, "PAGE \\* roman", 2),
            vec!["mmmmcmxcix".to_string(), "mmmmm".to_string()],
            vec![START, UNMEASURED],
        ),
        (
            numbered("upperRoman", 32767, "PAGE", 2),
            vec![ms(32) + "DCCLXVII", past.clone()],
            vec![START, UNMEASURED],
        ),
    ];
    for (document, numbers, warnings) in cases {
        let refused = !warnings.is_empty();
        assert_eq!(shown(&document), (numbers, warnings, refused));
    }
}

/// `font` (TrueType) mapping only the characters of `keep`.
fn keeping(font: &[u8], keep: &str) -> Vec<u8> {
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let face = docrs::layout::Face::parse_file(font).remove(0);
    let mut chars: Vec<char> = keep.chars().collect();
    chars.sort_unstable();
    chars.dedup();
    let mut segments: Vec<(u16, u16)> = chars
        .iter()
        .map(|&ch| (ch as u16, face.glyph(ch).unwrap().wrapping_sub(ch as u16)))
        .collect();
    segments.push((0xFFFF, 1));
    let count = segments.len() as u16;
    let mut words = vec![0, 1, 3, 1, 0, 12, 4, 16 + 8 * count, 0, 2 * count, 0, 0, 0];
    words.extend(segments.iter().map(|(ch, _)| ch));
    words.push(0);
    words.extend(segments.iter().map(|(ch, _)| ch));
    words.extend(segments.iter().map(|(_, delta)| delta));
    words.extend(vec![0; segments.len()]);
    let cmap: Vec<u8> = words.into_iter().flat_map(u16::to_be_bytes).collect();
    let record = (0..be(4, 2))
        .map(|index| 12 + 16 * index)
        .find(|record| &font[*record..record + 4] == b"cmap")
        .unwrap();
    let mut out = font.to_vec();
    out.resize(out.len().next_multiple_of(4), 0);
    let at = out.len() as u32;
    out[record + 8..record + 12].copy_from_slice(&at.to_be_bytes());
    out[record + 12..record + 16].copy_from_slice(&(cmap.len() as u32).to_be_bytes());
    out.extend(cmap);
    out
}

#[test]
fn word_s_error_text_needs_its_characters_only_where_it_is_shown() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fonts");
    let serif = std::fs::read(dir.join("liberation/LiberationSerif-Regular.ttf")).unwrap();
    let inter = std::fs::read(dir.join("inter/Inter[opsz,wght].ttf")).unwrap();
    let ascii_but = |lacking: char| -> String { (' '..='~').filter(|&c| c != lacking).collect() };
    let fonts = |keep: &str, fallback: bool| {
        let mut builder = FontSet::builder();
        builder.add(keeping(&serif, keep)).unwrap();
        builder.add(inter.clone()).unwrap();
        if fallback {
            builder.fallback(FontKind::Serif, "Inter");
        }
        builder.build()
    };
    let drawn = |document: &Document, keep: &str, fallback: bool| {
        let mut options = PdfOptions::default();
        options.fonts = fonts(keep, fallback);
        render(document, &options).map(|(bytes, report)| {
            let glyphs = glyphs(&Pdf::parse(&bytes).unwrap());
            let text: String = glyphs.concat().iter().map(|g| g.text.as_str()).collect();
            let faces: Vec<_> = report
                .fonts
                .iter()
                .map(|f| (f.selected_family.clone().unwrap(), f.source))
                .collect();
            (numbers_drawn(&text), faces)
        })
    };
    let own = || ("Liberation Serif".to_string(), "supplied");
    let roman = numbered("lowerRoman", 3, "PAGE", 1);
    assert_eq!(
        drawn(&roman, "0123456789 |ivxlcdmsaved", false).unwrap(),
        (vec!["iii".to_string()], vec![own()])
    );
    let past = numbered("lowerLetter", 780, "PAGE", 2);
    for (lacking, code) in [('!', "U+0021"), ('E', "U+0045")] {
        let keep = ascii_but(lacking);
        let refused = drawn(&past, &keep, false).unwrap_err();
        assert_eq!(refused.reason(), "pdf_glyph_missing", "{lacking}");
        assert!(refused.message().contains(code), "{}", refused.message());
        assert_eq!(
            drawn(&past, &keep, true).unwrap(),
            (
                vec!["z".repeat(30), PAST.to_string()],
                vec![own(), ("Inter".to_string(), "glyph_fallback")]
            ),
            "{lacking}"
        );
    }
}

#[test]
fn a_page_reference_to_page_zero_in_numerals_is_refused_under_strict() {
    let roman = r#"<w:pgNumType w:fmt="lowerRoman" w:start="0"/>"#;
    let target = format!(
        r#"<w:p><w:bookmarkStart w:id="1" w:name="z"/>{}<w:bookmarkEnd w:id="1"/></w:p>"#,
        run("a")
    );
    let reference = paragraph(&field("PAGEREF z"));
    let body = target + &reference + &section(6000, 8000, roman);
    let document = document(&body, &Parts::default());
    let (_, warnings) = rendered(&document);
    assert_eq!(
        warnings,
        [("pdf_field_format_approximated", "page reference to page 0")]
    );
    assert!(refused_under_strict(&document));
}

#[test]
fn a_computed_field_with_charformat_is_refused_under_strict() {
    let document = with_properties("DOCPROPERTY Amount \\* CHARFORMAT");
    let (drawn, warnings) = rendered(&document);
    assert_eq!(drawn, "1234.5");
    assert_eq!(
        warnings,
        [("pdf_field_format_approximated", "field CHARFORMAT")]
    );
    assert!(refused_under_strict(&document));
}

#[test]
fn a_picture_beside_text_under_balanced_byte_widths_is_warned_of() {
    let picture = r#"<w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="127000" cy="127000"/><wp:docPr id="1" name="p"/></wp:inline></w:drawing></w:r>"#;
    let noted = |compat: &str| {
        let parts = Parts {
            settings: Some(format!("<w:compat>{compat}</w:compat>")),
            ..Parts::default()
        };
        let body = paragraph(&(picture.to_string() + &run("sits"))) + &section(6000, 8000, "");
        let report = preflight(&document(&body, &parts)).unwrap();
        report
            .warnings
            .iter()
            .any(|w| w.subject == "spacing beside a picture under balanced byte widths")
    };
    assert!(noted("<w:balanceSingleByteDoubleByteWidth/>"));
    assert!(!noted("<w:useFELayout/>"));
}

#[test]
fn a_start_out_of_range_is_refused_under_strict() {
    let listed = |start: &str| {
        let numbering = format!(
            r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="{start}"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#
        );
        let item = r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr></w:p>"#;
        let parts = Parts {
            numbering: Some(numbering),
            ..Parts::default()
        };
        document(&(item.to_string() + &section(6000, 8000, "")), &parts)
    };
    let numbered = |start: &str| {
        let start = format!(r#"<w:pgNumType w:start="{start}"/>"#);
        let body = paragraph(&run("a")) + &section(6000, 8000, &start);
        document(&body, &Parts::default())
    };
    let warned = |document: &Document| rendered(document).1;
    for start in ["-5", "4294967295", "99999999999999999999999"] {
        assert_eq!(
            warned(&listed(start)),
            [("pdf_field_format_approximated", "list number start")],
            "{start}"
        );
    }
    for start in ["-1", "781", "9223372036854775807"] {
        assert_eq!(
            warned(&numbered(start)),
            [("pdf_field_format_approximated", "page number start")],
            "{start}"
        );
    }
    assert!(refused_under_strict(&numbered("781")));
    assert_eq!(warned(&listed("2147483647")), []);
    assert_eq!(warned(&numbered("780")), []);
}

#[test]
fn an_empty_paragraph_measured_by_a_fallback_is_reported() {
    let mark = r#"<w:p><w:pPr><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/></w:rPr></w:pPr></w:p>"#;
    let body = paragraph(&run("text")) + mark + &section(6000, 8000, "");
    let document = document(&body, &Parts::default());
    let mut options = PdfOptions::default();
    options.fonts = fonts_with(|builder| {
        builder.fallback(FontKind::Serif, "Inter");
    });
    let (_, report) = render(&document, &options).unwrap();
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert_eq!(report.warnings[0].code, "pdf_font_substituted");
    assert!(
        report.warnings[0]
            .message
            .contains("Calibri Regular (drawn in Inter")
    );
    options.strict = true;
    assert!(render(&document, &options).is_err());
}

/// A page field with no saved result: only painting finds what it draws.
#[test]
fn a_font_only_a_footer_s_page_field_uses_is_warned_of() {
    let footer = r#"<w:footerReference w:type="default" r:id="number"/>"#;
    let calibri = |content: &str| {
        format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/></w:rPr>{content}</w:r>"#
        )
    };
    let page = [
        calibri(r#"<w:fldChar w:fldCharType="begin"/>"#),
        calibri("<w:instrText> PAGE </w:instrText>"),
        calibri(r#"<w:fldChar w:fldCharType="separate"/>"#),
        calibri(r#"<w:fldChar w:fldCharType="end"/>"#),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&page))],
        ..Parts::default()
    };
    let body = paragraph(&run("a")) + &section(6000, 8000, footer);
    let document = document(&body, &parts);
    let mut options = PdfOptions::default();
    options.fonts = fonts_with(|fonts| {
        fonts.alias("Calibri", "Inter");
    });
    let (_, report) = render(&document, &options).unwrap();
    assert!(
        report.warnings.iter().any(|w| {
            w.code == "pdf_font_substituted" && w.message.contains("Calibri") && w.count == 1
        }),
        "{:?}",
        report.warnings
    );
    options.strict = true;
    assert_eq!(
        render(&document, &options).unwrap_err().reason(),
        "pdf_not_faithful"
    );
}

/// A page field may show any digit; the message of a warning only painting
/// earned quotes those drawn.
#[test]
fn a_warning_only_painting_earned_quotes_what_was_painted() {
    let footer = r#"<w:footerReference w:type="default" r:id="number"/>"#;
    let wingdings = |content: &str| {
        format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/></w:rPr>{content}</w:r>"#
        )
    };
    let page = [
        wingdings(r#"<w:fldChar w:fldCharType="begin"/>"#),
        wingdings("<w:instrText> PAGE </w:instrText>"),
        wingdings(r#"<w:fldChar w:fldCharType="separate"/>"#),
        wingdings(r#"<w:fldChar w:fldCharType="end"/>"#),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&page))],
        ..Parts::default()
    };
    let body = paragraph(&run("a")) + &section(6000, 8000, footer);
    let document = document(&body, &parts);
    let mut options = PdfOptions::default();
    options.fonts = fonts_with(|_| {});
    let (_, report) = render(&document, &options).unwrap();
    let warning = report
        .warnings
        .iter()
        .find(|w| w.code == "pdf_symbol_substituted")
        .unwrap();
    assert!(
        warning.message.ends_with(": U+0031 in Wingdings"),
        "{}",
        warning.message
    );
}

/// A page number's character drawn twice running is counted twice.
#[test]
fn a_warning_only_painting_earned_counts_each_character_painted() {
    let footer =
        r#"<w:footerReference w:type="default" r:id="number"/><w:pgNumType w:start="11"/>"#;
    let wingdings = |content: &str| {
        format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/></w:rPr>{content}</w:r>"#
        )
    };
    let page = [
        wingdings(r#"<w:fldChar w:fldCharType="begin"/>"#),
        wingdings("<w:instrText> PAGE </w:instrText>"),
        wingdings(r#"<w:fldChar w:fldCharType="separate"/>"#),
        wingdings(r#"<w:fldChar w:fldCharType="end"/>"#),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&page))],
        ..Parts::default()
    };
    let body = paragraph(&run("a")) + &section(6000, 8000, footer);
    let document = document(&body, &parts);
    let mut options = PdfOptions::default();
    options.fonts = fonts_with(|_| {});
    let (_, report) = render(&document, &options).unwrap();
    let warning = report
        .warnings
        .iter()
        .find(|w| w.code == "pdf_symbol_substituted")
        .unwrap();
    assert_eq!(warning.count, 2, "{warning:?}");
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

/// A one-page section whose header holds `content`.
fn in_header(content: &str, mut parts: Parts) -> Document {
    let reference = r#"<w:headerReference w:type="default" r:id="head"/>"#;
    let body = paragraph("") + &section(12000, 8000, reference);
    parts.stories = vec![("head", "header", paragraph(content))];
    document(&body, &parts)
}

fn named_properties() -> Parts {
    Parts {
        core: "<dc:title>Plan</dc:title><dc:creator>Jo</dc:creator><dc:subject>roof</dc:subject><cp:keywords>a, b</cp:keywords>".to_string(),
        custom: vec![("Client", "Acme")],
        ..Parts::default()
    }
}

const PROPERTY_FIELDS: [&str; 5] = [
    "TITLE",
    "AUTHOR",
    "SUBJECT \\* Upper",
    "KEYWORDS",
    "DOCPROPERTY Client",
];

#[test]
fn header_property_fields_show_the_current_properties_and_footnotes_the_saved() {
    let header = in_header(&PROPERTY_FIELDS.map(field).concat(), named_properties());
    assert_eq!(pages(&header), ["PlanJoROOFa, bAcme"]);
    let note =
        paragraph(r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#) + &section(12000, 8000, "");
    let parts = Parts {
        footnote: Some(paragraph(&field("DOCPROPERTY &quot;Client&quot;"))),
        ..named_properties()
    };
    let (drawn, warnings) = rendered(&document(&note, &parts));
    assert!(drawn.ends_with("saved"), "{drawn}");
    assert_eq!(warnings, []);
}

#[test]
fn a_custom_property_name_matches_in_any_case_past_ascii() {
    let parts = Parts {
        custom: vec![("Übersicht", "Acme")],
        ..Parts::default()
    };
    let header = in_header(&field("DOCPROPERTY ÜBERSICHT"), parts);
    assert_eq!(pages(&header), ["Acme"]);
}

/// A field with a fldChar run each side of its saved result, if it has one.
fn complex_field(instruction: &str, result: Option<&str>) -> String {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let result = result.map_or_else(String::new, |text| mark("separate") + &run(text));
    format!(
        "{}<w:r><w:instrText> {instruction} </w:instrText></w:r>{result}{}",
        mark("begin"),
        mark("end")
    )
}

/// Word for Mac's PDF export updates these in headers, not in the body.
#[test]
fn body_property_fields_keep_their_saved_results() {
    let saved = [
        field("TITLE"),
        field("AUTHOR \\* Caps"),
        field("SUBJECT \\* Upper"),
        field("DOCPROPERTY Client \\# &quot;0&quot;"),
        complex_field("DOCPROPERTY Title", Some("saved")),
    ]
    .concat();
    let body = paragraph(&saved) + &section(12000, 8000, "");
    let saved = document(&body, &named_properties());
    let drawn = glyphs(&Pdf::parse(&strict(&saved).0).unwrap());
    let text: String = drawn[0].iter().map(|g| g.text.as_str()).collect();
    assert_eq!(text, "saved".repeat(5));
    assert_eq!(strict(&saved).1.warnings, []);
    // `KEYWORDS` keeps its result too, and with none a field shows nothing.
    let rest = run("[") + &field("KEYWORDS") + &complex_field("TITLE", None) + &run("]");
    let body = paragraph(&rest) + &section(12000, 8000, "");
    let (drawn, warnings) = rendered(&document(&body, &named_properties()));
    assert_eq!(drawn, "[saved]");
    assert_eq!(warnings, []);
}

/// Each preflight warning's count, and whether it is of an unmeasured field.
fn preflighted(document: &Document) -> Vec<(usize, bool)> {
    let report = preflight(document).unwrap();
    report
        .warnings
        .iter()
        .map(|w| {
            (
                w.count,
                w.code == "pdf_field_cached" && w.subject == "unmeasured document property",
            )
        })
        .collect()
}

/// Word was not measured on these: the PDF shows the current property, as
/// before, and `strict` refuses.
#[test]
fn an_unmeasured_body_property_field_shows_the_current_property_and_warns() {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let begin = |extra: &str, result: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"{extra}/></w:r><w:r><w:instrText> TITLE </w:instrText></w:r>{}{result}{}"#,
            mark("separate"),
            mark("end")
        )
    };
    let simple = |extra: &str, result: &str| {
        format!(r#"<w:fldSimple w:instr=" TITLE "{extra}>{result}</w:fldSimple>"#)
    };
    let update = |value: &str| Parts {
        settings: Some(format!("<w:updateFields{value}/>")),
        ..named_properties()
    };
    let dirty = r#" w:dirty="true""#;
    let warning = vec![("pdf_field_cached", "unmeasured document property")];
    let cases = [
        (begin(dirty, &run("saved")), named_properties()),
        (simple(dirty, &run("saved")), named_properties()),
        (field("TITLE"), update(r#" w:val="true""#)),
        (complex_field("TITLE", Some("saved")), update("")),
        (simple("", ""), named_properties()),
        (simple("", &run("")), named_properties()),
        (begin("", ""), named_properties()),
        (begin("", "<w:r/>"), named_properties()),
        (
            begin("", &run("saved")).replace(
                r#"w:fldCharType="separate""#,
                r#"w:fldCharType="separate" w:dirty="1""#,
            ),
            named_properties(),
        ),
        (
            begin("", &run("saved")).replace(
                r#"w:fldCharType="end""#,
                r#"w:fldCharType="end" w:dirty="1""#,
            ),
            named_properties(),
        ),
        (
            complex_field("TITLE", None).replace(
                r#"w:fldCharType="begin""#,
                r#"w:fldCharType="begin" w:dirty="1""#,
            ),
            named_properties(),
        ),
    ];
    for (content, parts) in cases {
        let body = paragraph(&content) + &section(12000, 8000, "");
        let unmeasured = document(&body, &parts);
        assert_eq!(
            rendered(&unmeasured),
            ("Plan".to_string(), warning.clone()),
            "{content}"
        );
        assert!(refused_under_strict(&unmeasured), "{content}");
        assert_eq!(preflighted(&unmeasured), [(1, true)], "{content}");
    }
    // Each field counts.
    let two = paragraph(&(simple("", "") + &simple("", ""))) + &section(12000, 8000, "");
    let two = document(&two, &named_properties());
    assert_eq!(preflighted(&two), [(2, true)]);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let report = render(&two, &options).unwrap().1;
    let counts: Vec<usize> = report.warnings.iter().map(|w| w.count).collect();
    assert_eq!(counts, [2]);
    // Measured: neither mark is set, and a nested field is a result.
    let page = complex_field("PAGE", None);
    for (content, parts, shown) in [
        (
            begin(r#" w:dirty="false""#, &run("saved")),
            named_properties(),
            "saved",
        ),
        (field("TITLE"), update(r#" w:val="false""#), "saved"),
        (begin("", &page), named_properties(), "1"),
    ] {
        let body = paragraph(&content) + &section(12000, 8000, "");
        let measured = document(&body, &parts);
        assert_eq!(
            rendered(&measured),
            (shown.to_string(), vec![]),
            "{content}"
        );
    }
    // A locked field keeps its result, dirty or not.
    let locked = simple(r#" w:dirty="true" w:fldLock="true""#, &run("saved"));
    let body = paragraph(&locked) + &section(12000, 8000, "");
    let locked = document(&body, &named_properties());
    assert_eq!(rendered(&locked), ("saved".to_string(), vec![]));
    // The current property, shown, is checked for what the PDF draws.
    let parts = Parts {
        core: "<dc:title>\u{8a08}\u{753b}</dc:title>".to_string(),
        ..Parts::default()
    };
    let body = paragraph(&simple("", "")) + &section(6000, 8000, "");
    let report = preflight(&document(&body, &parts)).unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "pdf_text_unsupported")
    );
}

#[test]
fn a_property_the_body_does_not_show_is_not_checked_or_measured() {
    let parts = || Parts {
        core: "<dc:title>\u{8a08}\u{753b}</dc:title>".to_string(),
        ..Parts::default()
    };
    let body = paragraph(&field("TITLE")) + &section(6000, 8000, "");
    let saved = document(&body, &parts());
    assert_eq!(strict(&saved).1.warnings, []);
    assert_eq!(used_fonts(&saved).unwrap().len(), 1);
    // Layout's estimate of the .docx, which numbers contents, is unchanged.
    let estimated: String = expected(&records(&saved, &fonts()))
        .concat()
        .iter()
        .map(|g| g.text.as_str())
        .collect();
    assert_eq!(estimated, "\u{8a08}\u{753b}");
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    let error = render(&in_header(&field("TITLE"), parts()), &options).unwrap_err();
    assert!(
        error.message().contains("pdf_text_unsupported"),
        "{}",
        error.message()
    );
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

/// A run of `text` with a `w:softHyphen` for each `~`.
fn hyphenated(text: &str) -> String {
    let text = text.replace('~', "</w:t><w:softHyphen/><w:t>");
    run(&text)
}

#[test]
fn a_soft_hyphen_shows_only_where_its_line_breaks_at_it() {
    assert_eq!(
        lines(&hyphenated("nnnnnn~mmmmm~oooooo")),
        ["nnnnnnmmmmm-", "oooooo"]
    );
    assert_eq!(lines(&hyphenated("co~op~ end~")), ["coop end"]);
}

#[test]
fn a_literal_u00ad_is_a_hyphen_drawn_everywhere() {
    assert_eq!(lines(&run("co\u{AD}op\u{AD} end\u{AD}")), ["co-op- end-"]);
}

/// Word for Mac gives no line break after a literal U+00AD: the word moves
/// whole, and one longer than its line breaks by width.
#[test]
fn a_line_never_breaks_after_a_literal_u00ad() {
    assert_eq!(
        lines(&run("nnnn nnnnnnnn\u{AD}mmmmm")),
        ["nnnn ", "nnnnnnnn-mmmmm"]
    );
    let n = "n".repeat(12);
    let broken = lines(&run(&format!("{n}\u{AD}nnnnnnnn")));
    assert_eq!(broken.concat(), format!("{n}-nnnnnnnn"));
    assert!(broken[0].starts_with(&format!("{n}-n")), "{broken:?}");
}

#[test]
fn a_soft_hyphen_whose_hyphen_does_not_fit_is_no_break() {
    // Of the 100 pt: 15 n and an i are 93.3, a second i is 3.3 more and the
    // hyphen 4.
    let n = "n".repeat(15);
    assert_eq!(
        lines(&hyphenated(&format!("{n}i~nnnn"))),
        [format!("{n}i-"), "nnnn".to_string()]
    );
    let broken = lines(&hyphenated(&format!("{n}ii~nnnn")));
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

/// The text a PDF that may warn draws, and its warnings.
fn rendered(document: &Document) -> (String, Vec<(&'static str, &'static str)>) {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(document, &options).unwrap();
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
    let text = drawn.concat().iter().map(|g| g.text.as_str()).collect();
    let warnings = report.warnings.iter().map(|w| (w.code, w.subject));
    (text, warnings.collect())
}

fn refused_under_strict(document: &Document) -> bool {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    render(document, &options).is_err_and(|error| error.reason() == "pdf_not_faithful")
}

fn with_properties(instruction: &str) -> Document {
    let parts = Parts {
        core: "<dc:title>annual plan report</dc:title>".to_string(),
        custom: vec![
            ("Amount", "1234.5"),
            ("Maker", "ACME Co"),
            ("Shout", "JOHN SMITH"),
            ("Greeting", "Hello World"),
            ("Kind", "well-known (draft)"),
            ("Street", "straße"),
            ("Company", "custom"),
        ],
        ..Parts::default()
    };
    in_header(&field(instruction), parts)
}

#[test]
fn a_property_field_takes_its_case_switches() {
    for (instruction, drawn) in [
        ("TITLE \\* Caps", "Annual Plan Report"),
        ("TITLE \\* FirstCap", "Annual plan report"),
        ("TITLE \\* Upper", "ANNUAL PLAN REPORT"),
        ("DOCPROPERTY Maker \\* Lower", "acme co"),
        ("DOCPROPERTY Kind \\* FirstCap", "Well-known (draft)"),
        ("DOCPROPERTY Greeting \\* Caps", "Hello World"),
        ("DOCPROPERTY Greeting \\* FirstCap", "Hello World"),
        ("DOCPROPERTY Shout \\* Caps", "John Smith"),
        ("DOCPROPERTY Shout \\* FirstCap", "JOHN SMITH"),
        ("DOCPROPERTY Maker \\* Caps", "ACME Co"),
        ("TITLE \\* MERGEFORMAT", "annual plan report"),
    ] {
        let document = with_properties(instruction);
        assert_eq!(pages(&document), [drawn], "{instruction}");
    }
}

#[test]
fn a_property_field_s_format_it_is_not_written_in_warns() {
    const FORMAT: &str = "pdf_field_format_approximated";
    for (instruction, code) in [
        ("DOCPROPERTY Amount \\# &quot;0.00&quot;", FORMAT),
        ("DOCPROPERTY Amount \\#0.00", FORMAT),
        ("DOCPROPERTY Amount \\* Roman", FORMAT),
        ("DOCPROPERTY Amount \\* CardText", FORMAT),
        ("DOCPROPERTY Amount \\* Arabic", FORMAT),
        ("DOCPROPERTY Amount \\@ &quot;yyyy&quot;", FORMAT),
        ("TITLE \\* Lower \\* FirstCap", FORMAT),
        ("DOCPROPERTY Kind \\* Caps", FORMAT),
        ("DOCPROPERTY Street \\* Upper", FORMAT),
        ("TITLE \\x", "pdf_field_switch_ignored"),
    ] {
        let document = with_properties(instruction);
        let (drawn, warnings) = rendered(&document);
        assert!(!drawn.contains("saved"), "{instruction}: {drawn}");
        assert_eq!(warnings, [(code, "document property")], "{instruction}");
        assert!(refused_under_strict(&document), "{instruction}");
    }
}

#[test]
fn docproperty_reads_a_built_in_name_never_a_custom_property() {
    // `Company` is a built-in property the PDF does not read.
    let (drawn, warnings) = rendered(&with_properties("DOCPROPERTY Company"));
    assert_eq!(drawn, "saved");
    assert_eq!(warnings, [("pdf_field_cached", "document property")]);
}

#[test]
fn a_soft_hyphen_in_a_list_label_draws_nothing() {
    let numbering = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1&#xAD;."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#;
    let item = format!(
        r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>{}"#,
        run("x")
    );
    let body = paragraph(&item) + &section(6000, 8000, "");
    let parts = Parts {
        numbering: Some(numbering.to_string()),
        ..Parts::default()
    };
    assert_eq!(pages(&document(&body, &parts)), ["1.x"]);
}

#[test]
fn used_fonts_lists_every_face_a_pdf_asks_for() {
    let in_fonts = |fonts: &str, content: &str| {
        format!(r#"<w:r><w:rPr><w:rFonts {fonts}/></w:rPr>{content}</w:r>"#)
    };
    let latin = |family: &str| format!(r#"w:ascii="{family}" w:hAnsi="{family}""#);
    let complex = |fonts: &str, instruction: &str, result: &str| {
        let part = |content: &str| in_fonts(fonts, content);
        [
            part(r#"<w:fldChar w:fldCharType="begin"/>"#),
            part(&format!("<w:instrText> {instruction} </w:instrText>")),
            part(r#"<w:fldChar w:fldCharType="separate"/>"#),
            result.to_string(),
            part(r#"<w:fldChar w:fldCharType="end"/>"#),
        ]
        .concat()
    };
    let accented = r#"w:hAnsi="MS Mincho""#;
    let body = [
        paragraph(&complex(&latin("Inter"), "KEYWORDS", "")),
        // The saved result is ASCII; the property takes the other font slot.
        paragraph(
            &complex(
                accented,
                "KEYWORDS",
                &in_fonts(accented, "<w:t>saved</w:t>"),
            )
            .replace(r#""begin""#, r#""begin" w:dirty="1""#),
        ),
        section(
            6000,
            8000,
            r#"<w:footerReference w:type="default" r:id="number"/>"#,
        ),
    ]
    .concat();
    let parts = Parts {
        stories: vec![(
            "number",
            "footer",
            paragraph(&complex(&latin("Source Sans 3"), "PAGE", "")),
        )],
        core: "<cp:keywords>été</cp:keywords>".to_string(),
        ..Parts::default()
    };
    let document = document(&body, &parts);
    let mut used: Vec<(String, bool, bool)> = used_fonts(&document)
        .unwrap()
        .into_iter()
        .filter(|u| !u.embedded && !u.optional)
        .map(|u| (u.family, u.bold, u.italic))
        .collect();
    used.sort();
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
    let missing: Vec<(String, bool, bool)> = error.to_json()["error"]["details"]["missing_fonts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|font| {
            (
                font["family"].as_str().unwrap().to_string(),
                font["bold"].as_bool().unwrap(),
                font["italic"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(used, missing);
    let families: Vec<&str> = used.iter().map(|(family, ..)| family.as_str()).collect();
    for family in ["Inter", "MS Mincho", "Source Sans 3"] {
        assert!(families.contains(&family), "{family}: {families:?}");
    }
}

fn in_font(fonts: &str, text: &str) -> String {
    format!(
        r#"<w:r><w:rPr><w:rFonts {fonts}/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
    )
}

fn needed(document: &Document) -> Vec<(String, bool)> {
    let mut needed: Vec<(String, bool)> = used_fonts(document)
        .unwrap()
        .into_iter()
        .filter(|u| !u.embedded && !u.optional)
        .map(|u| (u.family, u.bold))
        .collect();
    needed.sort();
    needed
}

#[test]
fn a_face_that_draws_only_blanks_or_no_slot_is_not_needed() {
    let body = paragraph(
        &[
            run("Latin"),
            in_font(r#"w:ascii="Meiryo" w:hAnsi="Meiryo""#, " \u{a0}"),
            in_font(r#"w:eastAsia="Meiryo" w:hint="eastAsia""#, "text"),
        ]
        .concat(),
    ) + &section(6000, 8000, "");
    let document = document(&body, &Parts::default());
    assert_eq!(needed(&document), [("Liberation Serif".to_string(), false)]);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&document, &options).unwrap();
    let warnings: Vec<_> = report
        .warnings
        .iter()
        .map(|w| {
            (
                w.code,
                w.message.contains("Meiryo Regular (drawn in Cambria)"),
            )
        })
        .collect();
    assert_eq!(
        warnings,
        [("pdf_font_substituted", true)],
        "Word sets Meiryo's own space"
    );
    options.strict = true;
    assert_eq!(
        render(&document, &options).unwrap_err().reason(),
        "pdf_not_faithful"
    );
}

#[test]
fn list_and_converted_font_names_need_the_family_word_draws() {
    let body = [
        paragraph(&in_font(
            r#"w:ascii="*Arial-Bold-Identity-H" w:hAnsi="*Arial-Bold-Identity-H""#,
            "converted",
        )),
        paragraph(&in_font(
            r#"w:ascii="Eurostile;Arial" w:hAnsi="Eurostile;Arial""#,
            "list",
        )),
        paragraph(&in_font(
            r#"w:ascii="Arial-BoldMT" w:hAnsi="Arial-BoldMT""#,
            "PostScript",
        )),
        section(6000, 8000, ""),
    ]
    .concat();
    let document = document(&body, &Parts::default());
    let resolved: Vec<(String, String)> = used_fonts(&document)
        .unwrap()
        .into_iter()
        .filter(|u| u.family != "Liberation Serif")
        .map(|u| (u.family, u.resolved))
        .collect();
    let expected = [
        ("*Arial-Bold-Identity-H", "Cambria"),
        ("Eurostile;Arial", "Cambria"),
        ("Arial-BoldMT", "Arial"),
    ]
    .map(|(name, family)| (name.to_string(), family.to_string()));
    assert_eq!(resolved, expected);
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
    assert!(error.to_string().contains("Cambria Regular;"), "{error}");
}

fn font_entry(name: &str, alt: Option<&str>, family: &str) -> String {
    let alt = alt.map(|alt| format!(r#"<w:altName w:val="{alt}"/>"#));
    format!(
        r#"<w:font w:name="{name}">{}<w:panose1 w:val="00000000000000000000"/><w:charset w:val="00"/><w:family w:val="{family}"/><w:notTrueType/><w:pitch w:val="default"/></w:font>"#,
        alt.unwrap_or_default()
    )
}

/// Each name's resolved family and candidates, in the order used.
fn candidates_of(document: &Document) -> Vec<(String, String, Vec<String>)> {
    used_fonts(document)
        .unwrap()
        .into_iter()
        .filter(|u| u.family != "Liberation Serif")
        .map(|u| (u.family, u.resolved, u.candidates))
        .collect()
}

#[test]
fn used_fonts_name_the_families_word_tries_for_a_name_in_its_order() {
    // Measured in Word for Mac 16.115, none supplied, but for the Inter cases.
    let cases = [
        (
            "Brand-SemiBold;Calibri",
            Some("Cambria"),
            "roman",
            "Cambria",
            &["Brand-SemiBold;Calibri", "Cambria"][..],
        ),
        (
            "Brand;Calibri",
            Some("Courier New"),
            "swiss",
            "Courier New",
            &["Brand;Calibri", "Courier New"],
        ),
        (
            "Brand;Calibri",
            None,
            "roman",
            "Cambria",
            &["Brand;Calibri", "Cambria"],
        ),
        (
            "Brand;Calibri",
            None,
            "swiss",
            "Calibri",
            &["Brand;Calibri", "Calibri"],
        ),
        (
            "Brand;Georgia",
            None,
            "swiss",
            "Calibri",
            &["Brand;Georgia", "Calibri"],
        ),
        (
            "Brand",
            Some("Courier New"),
            "roman",
            "Courier New",
            &["Brand", "Courier New"],
        ),
        (
            "Arial;Zqxi",
            Some("Courier New"),
            "roman",
            "Courier New",
            &["Arial;Zqxi", "Courier New"],
        ),
        (
            "Arial;Zqxi",
            None,
            "roman",
            "Arial",
            &["Arial;Zqxi", "Arial"],
        ),
        (
            "Brand",
            Some("Inter"),
            "swiss",
            "Brand",
            &["Brand", "Inter"],
        ),
        ("Georgia", Some("Inter"), "roman", "Georgia", &["Georgia"]),
    ];
    for (name, alt, kind, family, candidates) in cases {
        let body = paragraph(&in_font(
            &format!(r#"w:ascii="{name}" w:hAnsi="{name}""#),
            "x",
        )) + &section(6000, 8000, "");
        let parts = Parts {
            font_table: Some(font_entry(name, alt, kind)),
            ..Parts::default()
        };
        let candidates = candidates.iter().map(|c| c.to_string()).collect();
        assert_eq!(
            candidates_of(&document(&body, &parts)),
            [(name.to_string(), family.to_string(), candidates)],
            "{name} {alt:?} {kind}"
        );
    }
}

#[test]
fn a_font_list_draws_in_its_alt_name_and_refuses_naming_what_to_supply() {
    let name = "Brand-SemiBold;Calibri";
    let body = paragraph(&in_font(
        &format!(r#"w:ascii="{name}" w:hAnsi="{name}""#),
        "Brand",
    )) + &section(6000, 8000, "");
    let parts = Parts {
        font_table: Some(font_entry(name, Some("Inter"), "roman")),
        ..Parts::default()
    };
    let document = document(&body, &parts);
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
    let missing = &error.to_json()["error"]["details"]["missing_fonts"];
    let list = missing
        .as_array()
        .unwrap()
        .iter()
        .find(|font| font["family"] == name)
        .unwrap();
    assert_eq!(list["resolved"], "Cambria");
    assert_eq!(
        list["candidates"],
        serde_json::json!([name, "Inter", "Cambria"])
    );

    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&document, &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let drawn: Vec<_> = report
        .fonts
        .iter()
        .map(|f| (f.requested_family.as_str(), f.source))
        .collect();
    assert!(drawn.contains(&("Inter", "supplied")), "{drawn:?}");
}

#[test]
fn a_supplied_font_of_the_documents_own_name_comes_before_its_alt_name() {
    let body = paragraph(&in_font(r#"w:ascii="Inter" w:hAnsi="Inter""#, "Brand"))
        + &section(6000, 8000, "");
    let parts = Parts {
        font_table: Some(font_entry("Inter", Some("Courier New"), "roman")),
        ..Parts::default()
    };
    let document = document(&body, &parts);
    let courier = ["Inter", "Courier New"].map(String::from).to_vec();
    assert_eq!(
        candidates_of(&document),
        [("Inter".to_string(), "Courier New".to_string(), courier)]
    );
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    let missing = &error.to_json()["error"]["details"]["missing_fonts"][0];
    assert_eq!(
        (&missing["family"], &missing["resolved"]),
        (&"Inter".into(), &"Courier New".into())
    );

    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&document, &options).unwrap();
    let drawn: Vec<_> = report
        .fonts
        .iter()
        .map(|f| (f.requested_family.as_str(), f.source))
        .collect();
    assert_eq!(drawn, [("Inter", "supplied")]);
}

#[test]
fn a_continuous_section_takes_its_margins_on_the_same_page() {
    let wide = section(6000, 8000, r#"<w:type w:val="continuous"/>"#)
        .replace(r#"w:left="1000""#, r#"w:left="2000""#);
    let body = [
        paragraph(&run("a")),
        ending(&section(6000, 8000, "")),
        paragraph(&run("b")),
        wide,
    ]
    .concat();
    let document = document(&body, &Parts::default());
    let drawn = glyphs(&Pdf::parse(&strict(&document).0).unwrap());
    assert_same_places(
        "continuous",
        &drawn,
        &expected(&records(&document, &fonts())),
    );
    assert_eq!(drawn.len(), 1);
    let x: Vec<f64> = drawn[0].iter().map(|g| g.x).collect();
    assert_eq!(x, [50.0, 100.0]);
}

#[test]
fn an_even_page_section_leaves_a_blank_odd_page() {
    let footer = r#"<w:footerReference w:type="default" r:id="number"/>"#;
    let even = format!(r#"{footer}<w:type w:val="evenPage"/>"#);
    let broken = r#"<w:r><w:br w:type="page"/></w:r>"#;
    let body = [
        paragraph(&format!("{}{broken}{}", run("a"), run("b"))),
        ending(&section(6000, 8000, footer)),
        paragraph(&run("c")),
        section(6000, 8000, &even),
    ]
    .concat();
    let parts = Parts {
        stories: vec![("number", "footer", paragraph(&field("PAGE")))],
        ..Parts::default()
    };
    assert_eq!(pages(&document(&body, &parts)), ["1a", "2b", "", "4c"]);
}

#[test]
fn title_and_even_headers_carry_into_the_next_section() {
    let headers = r#"<w:headerReference w:type="default" r:id="odd"/><w:headerReference w:type="even" r:id="even"/><w:headerReference w:type="first" r:id="first"/><w:titlePg/>"#;
    let broken = r#"<w:r><w:br w:type="page"/></w:r>"#;
    let paged = |texts: &[&str]| {
        let runs: Vec<String> = texts.iter().map(|text| run(text)).collect();
        paragraph(&runs.join(broken))
    };
    let body = [
        paged(&["a", "b", "c"]),
        ending(&section(6000, 8000, headers)),
        paged(&["d", "e"]),
        section(6000, 8000, "<w:titlePg/>"),
    ]
    .concat();
    let parts = Parts {
        stories: vec![
            ("odd", "header", paragraph(&run("O"))),
            ("even", "header", paragraph(&run("E"))),
            ("first", "header", paragraph(&run("F"))),
        ],
        settings: Some("<w:evenAndOddHeaders/>".to_string()),
        ..Parts::default()
    };
    assert_eq!(
        pages(&document(&body, &parts)),
        ["Fa", "Eb", "Oc", "Fd", "Oe"]
    );
}

#[test]
fn links_and_the_outline_use_each_page_s_own_height() {
    let link = format!(
        r#"<w:hyperlink w:anchor="there">{}</w:hyperlink>"#,
        run("go")
    );
    let heading = format!(
        r#"<w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:bookmarkStart w:id="0" w:name="there"/><w:bookmarkEnd w:id="0"/>{}"#,
        run("Head")
    );
    let body = [
        paragraph(&link),
        ending(&section(6000, 8000, "")),
        paragraph(&heading),
        section(8000, 6000, ""),
    ]
    .concat();
    let document = document(&body, &Parts::default());
    let pdf = Pdf::parse(&strict(&document).0).unwrap();
    let heading_y = glyphs(&pdf)[1][0].y;
    let root = pdf.resolve(&pdf.catalog().unwrap()["Outlines"]);
    let first = pdf.resolve(&root.dict().unwrap()["First"]);
    let Value::Array(dest) = pdf.get(first.dict().unwrap(), "Dest") else {
        panic!("no destination");
    };
    assert_eq!(pdf.page_index(&dest[0]).unwrap(), 1);
    // From the bottom of the second page, 300 pt high: just above the
    // heading's baseline, 50 pt down.
    let top = dest[3].number().unwrap();
    assert!((top - 250.0).abs() < 1.0, "{top}, baseline {heading_y}");
    let Value::Array(links) = pdf.get(pdf.pages().unwrap()[0], "Annots") else {
        panic!("no link");
    };
    let rect = pdf.resolve(&links[0]).dict().unwrap();
    let Value::Array(rect) = pdf.get(rect, "Rect") else {
        panic!("no rect");
    };
    // The first page is 400 pt high and the link on its first line.
    let bottom = rect[1].number().unwrap();
    assert!(bottom > 330.0 && bottom < 350.0, "{bottom}");
}

#[test]
fn a_soft_hyphen_breaks_justified_underlined_and_linked_lines() {
    let justified = format!(
        r#"<w:pPr><w:jc w:val="both"/></w:pPr>{}"#,
        hyphenated("nn nn nnnnn~nnnnnnnn")
    );
    assert_eq!(lines(&justified), ["nn nn nnnnn-", "nnnnnnnn"]);
    let text = "nnnnnnmmmmm</w:t><w:softHyphen/><w:t>oooooo";
    let broken = ["nnnnnnmmmmm-", "oooooo"];
    let underlined = format!(r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>{text}</w:t></w:r>"#);
    assert_eq!(lines(&underlined), broken);
    let linked = format!(
        r#"<w:hyperlink w:anchor="here"><w:bookmarkStart w:id="0" w:name="here"/><w:bookmarkEnd w:id="0"/>{}</w:hyperlink>"#,
        run(text)
    );
    assert_eq!(lines(&linked), broken);
}

#[test]
fn a_soft_hyphen_in_a_field_value_breaks_its_line() {
    let reference = r#"<w:headerReference w:type="default" r:id="head"/>"#;
    let body = paragraph("") + &section(4000, 8000, reference);
    let parts = Parts {
        stories: vec![("head", "header", paragraph(&field("DOCPROPERTY Long")))],
        custom: vec![("Long", "nnnnnnmmmmm&#xAD;oooooo")],
        ..Parts::default()
    };
    assert_eq!(pages(&document(&body, &parts)), ["nnnnnnmmmmm-oooooo"]);
    let (_, report) = strict(&document(&body, &parts));
    assert_eq!(report.warnings, []);
}

/// `references` fields showing a custom property of `bytes` letters.
fn repeated_property(bytes: usize, references: usize) -> Document {
    let parts = Parts {
        custom: vec![("Big", "a".repeat(bytes).leak())],
        ..Parts::default()
    };
    // A page tall enough that a 4 KB header stays above its middle.
    let reference = r#"<w:headerReference w:type="default" r:id="head"/>"#;
    let body = paragraph("") + &section(12000, 31000, reference);
    let header = paragraph(&field("DOCPROPERTY Big").repeat(references));
    let parts = Parts {
        stories: vec![("head", "header", header)],
        ..parts
    };
    document(&body, &parts)
}

#[test]
fn the_property_text_one_document_shows_is_bounded() {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    // 1,200,000 bytes from one property of 4,000.
    let error = render(&repeated_property(4_000, 300), &options).unwrap_err();
    assert_eq!(error.reason(), "max_property_text");
    let limit = error.limit_exceeded().unwrap();
    assert_eq!((limit.allowed, limit.observed), (1_000_000, 1_004_000));
    render(&repeated_property(4_000, 200), &options).unwrap();
}

#[test]
fn a_property_longer_than_4096_bytes_keeps_its_saved_result() {
    let drawn = pages(&repeated_property(4_096, 1));
    assert_eq!(drawn[0].matches('a').count(), 4_096);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(&repeated_property(4_097, 1), &options).unwrap();
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
    let text: String = drawn[0].iter().map(|g| g.text.as_str()).collect();
    assert!(text.ends_with("saved"), "{text}");
    let codes: Vec<_> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["pdf_field_cached"]);
}

/// Word was not measured on an endnote's property field, nor on one inside
/// another field's result.
#[test]
fn an_endnote_s_or_a_nested_property_field_is_warned_of() {
    let note =
        paragraph(r#"<w:r><w:endnoteReference w:id="1"/></w:r>"#) + &section(12000, 8000, "");
    let parts = Parts {
        endnote: Some(paragraph(&field("DOCPROPERTY Client"))),
        ..named_properties()
    };
    assert_eq!(preflighted(&document(&note, &parts)), [(1, true)]);
    let inner = field("DOCPROPERTY Client");
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    let outer = format!(
        r#"{}<w:r><w:instrText> HYPERLINK "https://example.com" </w:instrText></w:r>{}{inner}{}"#,
        mark("begin"),
        mark("separate"),
        mark("end")
    );
    let body = paragraph(&outer) + &section(12000, 8000, "");
    assert_eq!(
        preflighted(&document(&body, &named_properties())),
        [(1, true)]
    );
}

/// Word was not measured on a title page or a vertical alignment of a
/// section starting on a page another opened.
#[test]
fn a_title_page_or_alignment_starting_mid_page_is_warned_of() {
    let warned = |extra: &str| {
        let body = paragraph(&run("one"))
            + &ending(&section(6000, 8000, ""))
            + &paragraph(&run("two"))
            + &section(
                6000,
                8000,
                &format!(r#"<w:type w:val="continuous"/>{extra}"#),
            );
        let parts = Parts {
            stories: vec![("first", "header", paragraph(&run("title")))],
            ..Parts::default()
        };
        let (_, warnings) = rendered(&document(&body, &parts));
        warnings
            .iter()
            .any(|w| w.1 == "title page or vertical alignment of a section starting mid-page")
    };
    let first = r#"<w:headerReference xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" w:type="first" r:id="first"/>"#;
    assert!(warned(r#"<w:vAlign w:val="center"/>"#));
    assert!(warned(&format!("{first}<w:titlePg/>")));
    assert!(!warned(first));
    assert!(!warned("<w:titlePg/>"));
}

#[test]
fn a_theme_font_is_read_through_its_alt_name_as_a_direct_one() {
    // word-evidence/font-report-faces/theme-altname-m12 and -m15 (Word for
    // Mac 16.115): the theme and direct runs of each name draw its altName.
    let minor = "BrandT-SemiBold;Calibri";
    let major = "BrandU";
    let theme = |slot: &str| {
        in_font(
            &format!(r#"w:asciiTheme="{slot}HAnsi" w:hAnsiTheme="{slot}HAnsi""#),
            "theme",
        )
    };
    let direct = |name: &str| in_font(&format!(r#"w:ascii="{name}" w:hAnsi="{name}""#), "direct");
    let body = [
        paragraph(&theme("minor")),
        paragraph(&direct(minor)),
        paragraph(&theme("major")),
        paragraph(&direct(major)),
        section(6000, 8000, ""),
    ]
    .concat();
    let font_table = font_entry(minor, Some("Georgia"), "swiss")
        + &font_entry(major, Some("Courier New"), "roman");
    let parts = Parts {
        font_table: Some(font_table),
        minor_font: Some(minor),
        major_font: Some(major),
        ..Parts::default()
    };
    let document = document(&body, &parts);
    let named = |name: &str, alt: &str| {
        let candidates = vec![name.to_string(), alt.to_string()];
        (name.to_string(), alt.to_string(), candidates)
    };
    assert_eq!(
        candidates_of(&document),
        [named(minor, "Georgia"), named(major, "Courier New")]
    );
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("Courier New Regular, Georgia Regular;"),
        "{message}"
    );
}

#[test]
fn a_supplied_alt_name_draws_a_theme_font() {
    let body = paragraph(&in_font(
        r#"w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi""#,
        "theme",
    )) + &section(6000, 8000, "");
    let parts = Parts {
        font_table: Some(font_entry("Brand", Some("Inter"), "roman")),
        minor_font: Some("Brand"),
        ..Parts::default()
    };
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&document(&body, &parts), &options).unwrap();
    let drawn: Vec<_> = report
        .fonts
        .iter()
        .map(|f| (f.requested_family.as_str(), f.source))
        .collect();
    assert_eq!(drawn, [("Inter", "supplied")]);
}

#[test]
fn a_theme_run_of_only_spaces_leaves_a_direct_run_s_candidates() {
    let spaces = in_font(
        r#"w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi""#,
        "  ",
    );
    let named = in_font(r#"w:ascii="Brand" w:hAnsi="Brand""#, "named");
    for runs in [[&spaces, &named], [&named, &spaces]] {
        let body = paragraph(&format!("{}{}", runs[0], runs[1])) + &section(6000, 8000, "");
        let parts = Parts {
            font_table: Some(font_entry("Brand", Some("Courier New"), "roman")),
            minor_font: Some("Brand"),
            ..Parts::default()
        };
        let document = document(&body, &parts);
        let courier = ["Brand", "Courier New"].map(String::from).to_vec();
        assert_eq!(
            candidates_of(&document),
            [("Brand".to_string(), "Courier New".to_string(), courier)]
        );
        let error = render(&document, &PdfOptions::default()).unwrap_err();
        let missing = &error.to_json()["error"]["details"]["missing_fonts"];
        assert_eq!(
            (&missing[0]["resolved"], &missing[0]["candidates"]),
            (&"Courier New".into(), &vec!["Brand", "Courier New"].into())
        );
    }
}

#[test]
fn an_alias_on_the_documents_own_name_comes_before_what_word_reads_it_as() {
    for name in ["Brand-SemiBold;Calibri", "Arial-BoldMT"] {
        let body = paragraph(&in_font(
            &format!(r#"w:ascii="{name}" w:hAnsi="{name}""#),
            "Brand",
        )) + &section(6000, 8000, "");
        let parts = Parts {
            font_table: Some(font_entry(name, Some("Courier New"), "roman")),
            ..Parts::default()
        };
        let document = document(&body, &parts);
        let used = candidates_of(&document);
        assert_eq!(used[0].2, [name, "Courier New"], "{name}");

        let mut options = PdfOptions::default();
        options.fonts = fonts_with(|fonts| {
            fonts.alias(name, "Inter");
        });
        let (_, report) = render(&document, &options).unwrap();
        let drawn: Vec<_> = report
            .fonts
            .iter()
            .map(|f| (f.selected_family.as_deref(), f.source))
            .collect();
        assert_eq!(drawn, [(Some("Inter"), "alias")], "{name}");
    }
}

#[test]
fn a_theme_font_list_with_no_alt_name_names_the_substitute_it_is_drawn_in() {
    let name = "Brand-SemiBold;Calibri";
    for (kind, substitute) in [("roman", "Cambria"), ("swiss", "Calibri")] {
        let body = paragraph(&in_font(
            r#"w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi""#,
            "theme",
        )) + &section(6000, 8000, "");
        let parts = Parts {
            font_table: Some(font_entry(name, None, kind)),
            minor_font: Some(name),
            ..Parts::default()
        };
        let document = document(&body, &parts);
        let candidates = vec![name.to_string(), substitute.to_string()];
        assert_eq!(
            candidates_of(&document),
            [(name.to_string(), substitute.to_string(), candidates)],
            "{kind}"
        );
        let error = render(&document, &PdfOptions::default()).unwrap_err();
        let message = format!("no font program for {substitute} Regular;");
        assert!(error.to_string().contains(&message), "{error}");
        let missing = &error.to_json()["error"]["details"]["missing_fonts"];
        assert_eq!(
            missing,
            &serde_json::json!([{
                "family": name, "bold": false, "italic": false,
                "resolved": substitute, "candidates": [name, substitute],
            }])
        );
    }
}

/// Each listed face's family with whether it is optional and possible.
fn certainty(document: &Document) -> Vec<(String, bool, bool)> {
    used_fonts(document)
        .unwrap()
        .into_iter()
        .filter(|u| u.family != "Liberation Serif")
        .map(|u| (u.family, u.optional, u.possible))
        .collect()
}

fn flags(family: &str, optional: bool, possible: bool) -> (String, bool, bool) {
    (family.to_string(), optional, possible)
}

#[test]
fn spaces_in_a_bundled_face_need_no_program() {
    let body = paragraph(&format!(
        "{}{}",
        run("text"),
        in_font(r#"w:ascii="Arial" w:hAnsi="Arial""#, " \u{a0} ")
    )) + &section(6000, 8000, "");
    let document = document(&body, &Parts::default());
    assert_eq!(certainty(&document), [flags("Arial", true, false)]);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&document, &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn a_note_separator_counts_only_with_notes() {
    let courier = in_font(
        r#"w:ascii="Courier New" w:hAnsi="Courier New""#,
        "continued",
    );
    let note = format!(
        r#"{}</w:footnote><w:footnote w:type="continuationSeparator" w:id="0">{}"#,
        paragraph(&run("note")),
        paragraph(&courier)
    );
    let parts = Parts {
        footnote: Some(note),
        ..Parts::default()
    };
    let reference = paragraph(r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#);
    let none = paragraph(&run("text")) + &section(6000, 8000, "");
    assert_eq!(certainty(&document(&none, &parts)), []);
    let one = reference + &section(6000, 8000, "");
    assert_eq!(
        certainty(&document(&one, &parts)),
        [flags("Courier New", false, true)]
    );
}

#[test]
fn a_tab_leader_and_a_soft_hyphen_are_possibly_drawn() {
    let tabs =
        r#"<w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="3000"/></w:tabs></w:pPr>"#;
    let courier = r#"<w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/></w:rPr><w:tab/></w:r>"#;
    let georgia = r#"<w:r><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/></w:rPr><w:softHyphen/></w:r>"#;
    let body = paragraph(&format!("{tabs}{}{courier}{}", run("a"), run("b")))
        + &paragraph(&format!("{}{georgia}{}", run("hy"), run("phen")))
        + &section(6000, 8000, "");
    assert_eq!(
        certainty(&document(&body, &Parts::default())),
        [
            flags("Courier New", false, true),
            flags("Georgia", false, true)
        ]
    );
}

#[test]
fn only_the_first_page_s_header_is_surely_shown() {
    let named = |family: &str| {
        paragraph(&in_font(
            &format!(r#"w:ascii="{family}" w:hAnsi="{family}""#),
            "h",
        ))
    };
    let headers = r#"<w:headerReference w:type="default" r:id="odd"/><w:headerReference w:type="even" r:id="even"/><w:headerReference w:type="first" r:id="first"/><w:titlePg/>"#;
    let body = paragraph(&run("one page")) + &section(6000, 8000, headers);
    let parts = Parts {
        stories: vec![
            ("odd", "header", named("Courier New")),
            ("even", "header", named("Georgia")),
            ("first", "header", named("Arial")),
        ],
        settings: Some("<w:evenAndOddHeaders/>".to_string()),
        ..Parts::default()
    };
    let mut found = certainty(&document(&body, &parts));
    found.sort();
    assert_eq!(
        found,
        [
            flags("Arial", false, false),
            flags("Courier New", false, true),
            flags("Georgia", false, true),
        ]
    );
}

#[test]
fn a_page_field_in_one_face_is_surely_drawn() {
    let page = r#"<w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/></w:rPr><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let body = paragraph(page) + &section(6000, 8000, "");
    assert_eq!(
        certainty(&document(&body, &Parts::default())),
        [flags("Courier New", false, false)]
    );
}

#[test]
fn a_symbol_word_s_cascade_draws_needs_no_program() {
    let body = paragraph(&format!(
        "{}{}",
        run("done"),
        in_font(r#"w:ascii="Arial" w:hAnsi="Arial""#, "\u{2713}")
    )) + &section(6000, 8000, "");
    let document = document(&body, &Parts::default());
    assert_eq!(certainty(&document), [flags("Arial", true, false)]);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    render(&document, &options).unwrap();
}

fn named(family: &str, text: &str) -> String {
    in_font(&format!(r#"w:ascii="{family}" w:hAnsi="{family}""#), text)
}

fn sorted_certainty(document: &Document) -> Vec<(String, bool, bool)> {
    let mut found = certainty(document);
    found.sort();
    found
}

#[test]
fn a_referenced_note_and_its_separator_are_surely_drawn_and_another_note_is_not() {
    let notes = format!(
        r#"{}</w:footnote><w:footnote w:id="2">{}"#,
        paragraph(&named("Georgia", "note")),
        paragraph(&named("Arial", "unreferenced"))
    );
    let parts = Parts {
        footnote: Some(notes),
        separator: Some(paragraph(&named("Courier New", "-"))),
        ..Parts::default()
    };
    let body =
        paragraph(r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#) + &section(6000, 8000, "");
    assert_eq!(
        sorted_certainty(&document(&body, &parts)),
        [
            flags("Courier New", false, false),
            flags("Georgia", false, false)
        ]
    );
}

#[test]
fn an_even_first_page_surely_shows_the_even_header() {
    let header = |family: &str| paragraph(&named(family, "h"));
    let headers = r#"<w:headerReference w:type="default" r:id="odd"/><w:headerReference w:type="even" r:id="even"/><w:pgNumType w:start="2"/>"#;
    let parts = Parts {
        stories: vec![
            ("odd", "header", header("Courier New")),
            ("even", "header", header("Georgia")),
        ],
        settings: Some("<w:evenAndOddHeaders/>".to_string()),
        ..Parts::default()
    };
    let body = paragraph(&run("one page")) + &section(6000, 8000, headers);
    assert_eq!(
        sorted_certainty(&document(&body, &parts)),
        [
            flags("Courier New", false, true),
            flags("Georgia", false, false)
        ]
    );
}

#[test]
fn a_note_mark_written_by_two_faces_is_possibly_drawn_in_each() {
    // Chicago marks: `*` takes the ascii font, `†`, `‡` and `§` the hAnsi.
    let mark = r#"<w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Georgia"/></w:rPr><w:footnoteReference w:id="1"/></w:r>"#;
    let numbering = r#"<w:footnotePr><w:numFmt w:val="chicago"/></w:footnotePr>"#;
    let body = paragraph(mark) + &section(6000, 8000, numbering);
    let parts = Parts {
        footnote: Some(paragraph(&run("note"))),
        ..Parts::default()
    };
    assert_eq!(
        sorted_certainty(&document(&body, &parts)),
        [
            flags("Courier New", false, true),
            flags("Georgia", false, true)
        ]
    );
}

#[test]
fn a_face_with_any_surely_drawn_character_is_surely_needed() {
    let tabs =
        r#"<w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="3000"/></w:tabs></w:pPr>"#;
    let leader = r#"<w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/></w:rPr><w:tab/></w:r>"#;
    let body = paragraph(&format!(
        "{tabs}{}{leader}{}",
        run("a"),
        named("Courier New", "b")
    )) + &section(6000, 8000, "");
    assert_eq!(
        certainty(&document(&body, &Parts::default())),
        [flags("Courier New", false, false)]
    );
}

#[test]
fn a_theme_font_with_no_alt_name_is_read_as_a_direct_one() {
    // word-evidence/font-report-faces/theme-readas-m12 and -m15 (Word for
    // Mac 16.115): the theme and direct runs of `Arial;X` draw Arial, of
    // `Calibri;X` Word's substitute for a roman font, Cambria.
    let (minor, major) = ("Arial;X", "Calibri;X");
    let theme = |slot: &str| {
        in_font(
            &format!(r#"w:asciiTheme="{slot}HAnsi" w:hAnsiTheme="{slot}HAnsi""#),
            "theme",
        )
    };
    let body = paragraph(&theme("minor")) + &paragraph(&theme("major")) + &section(6000, 8000, "");
    let parts = Parts {
        font_table: Some(font_entry(minor, None, "roman") + &font_entry(major, None, "roman")),
        minor_font: Some(minor),
        major_font: Some(major),
        ..Parts::default()
    };
    let document = document(&body, &parts);
    let read = |name: &str, family: &str| {
        let candidates = vec![name.to_string(), family.to_string()];
        (name.to_string(), family.to_string(), candidates)
    };
    assert_eq!(
        candidates_of(&document),
        [read(minor, "Arial"), read(major, "Cambria")]
    );
    let error = render(&document, &PdfOptions::default()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Arial Regular, Cambria Regular;"),
        "{error}"
    );
}
