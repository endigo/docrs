mod support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use docrs::markdown::{
    InputFormat, MarkdownOptions, MarkdownReport, Placement, Role, StylePolicy, convert,
    insert_source, reference_document, role_styles,
};
use docrs::txn::Txn;
use docrs::{Document, ErrorKind, Limits, RefusalKind};
use support::{markdown_reference, part_xml, png_150dpi, repo_root, styled_paragraphs};

struct Export {
    doc: Document,
    report: MarkdownReport,
    bytes: Vec<u8>,
}

impl Export {
    fn part(&self, name: &str) -> String {
        part_xml(&self.doc, name)
    }

    fn body(&self) -> String {
        self.part("word/document.xml")
    }

    fn paragraphs(&self) -> Vec<(String, String)> {
        styled_paragraphs(&self.doc)
    }

    fn warning_codes(&self) -> Vec<&str> {
        self.report.warnings.iter().map(|w| w.code).collect()
    }
}

fn export_with(
    name: &str,
    markdown: &str,
    reference: Option<Document>,
    options: &MarkdownOptions,
) -> Export {
    let (doc, report) = convert(markdown, reference, options)
        .unwrap_or_else(|err| panic!("{name}: conversion failed: {err}"));
    let (bytes, _) = doc.patch_bytes().unwrap();
    if let Some(dir) = std::env::var_os("DOCRS_MARKDOWN_EXPORT") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.docx")), &bytes).unwrap();
    }
    let reopened = Document::open_bytes(&bytes, &Limits::default())
        .unwrap_or_else(|err| panic!("{name}: exported file does not reopen: {err}"));
    Export {
        doc: reopened,
        report,
        bytes,
    }
}

fn export(name: &str, markdown: &str) -> Export {
    export_with(
        name,
        markdown,
        Some(markdown_reference()),
        &MarkdownOptions::default(),
    )
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[test]
fn headings_take_heading_styles_and_bookmarks() {
    let out = export(
        "01-headings",
        "# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n\n# Custom {#my-id}\n\n# One\n",
    );
    let styles: Vec<String> = out.paragraphs().into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        styles,
        [
            "Heading 1",
            "Heading 2",
            "Heading 3",
            "Heading 4",
            "Heading 5",
            "Heading 6",
            "Heading 1",
            "Heading 1"
        ]
    );
    let body = out.body();
    for name in ["one", "two", "three", "my_id", "one_1"] {
        assert!(
            body.contains(&format!("w:name=\"{name}\"")),
            "bookmark {name}: {body}"
        );
    }
    assert_eq!(
        count(&body, "<w:bookmarkStart"),
        count(&body, "<w:bookmarkEnd")
    );
    assert_eq!(out.report.counts.headings, 8);
}

#[test]
fn heading_offset_shifts_levels() {
    let options = MarkdownOptions {
        heading_offset: 1,
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "01b-heading-offset",
        "# A\n\n###### F\n",
        Some(markdown_reference()),
        &options,
    );
    let styles: Vec<String> = out.paragraphs().into_iter().map(|(s, _)| s).collect();
    assert_eq!(styles, ["Heading 2", "Heading 7"]);
}

#[test]
fn paragraphs_use_first_paragraph_then_body_text() {
    let out = export(
        "02-paragraphs",
        "# H\n\nFirst.\n\nSecond.\n\n- item\n\nAfter list.\n",
    );
    assert_eq!(
        out.paragraphs(),
        [
            ("Heading 1".into(), "H".into()),
            ("First Paragraph".into(), "First.".into()),
            ("Body Text".into(), "Second.".into()),
            ("List Bullet".into(), "item".into()),
            ("First Paragraph".into(), "After list.".into()),
        ]
    );
}

#[test]
fn inline_formatting_maps_to_run_properties() {
    let out = export(
        "03-inline",
        "**b** *i* ~~s~~ `code` <kbd>Ctrl</kbd> H~2~O x^2^ <u>u</u> <mark>m</mark> <sup>up</sup> <sub>dn</sub>\n",
    );
    let body = out.body();
    for fragment in [
        "<w:b/><w:bCs/></w:rPr><w:t>b</w:t>",
        "<w:i/><w:iCs/></w:rPr><w:t>i</w:t>",
        "<w:strike/></w:rPr><w:t>s</w:t>",
        "<w:rStyle w:val=\"VerbatimChar\"/></w:rPr><w:t>code</w:t>",
        "<w:rStyle w:val=\"VerbatimChar\"/></w:rPr><w:t>Ctrl</w:t>",
        "<w:vertAlign w:val=\"subscript\"/></w:rPr><w:t>2</w:t>",
        "<w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>2</w:t>",
        "<w:u w:val=\"single\"/></w:rPr><w:t>u</w:t>",
        "<w:highlight w:val=\"yellow\"/></w:rPr><w:t>m</w:t>",
        "<w:vertAlign w:val=\"superscript\"/></w:rPr><w:t>up</w:t>",
        "<w:vertAlign w:val=\"subscript\"/></w:rPr><w:t>dn</w:t>",
    ] {
        assert!(body.contains(fragment), "missing {fragment}\n{body}");
    }
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
}

#[test]
fn soft_breaks_join_and_hard_breaks_break() {
    let out = export("04-breaks", "one\ntwo  \nthree\\\nfour<br>five\n");
    let (_, text) = &out.paragraphs()[0];
    assert_eq!(text, "one two\nthree\nfour\nfive");
    assert_eq!(count(&out.body(), "<w:br/>"), 3);
}

#[test]
fn external_links_are_hyperlink_relationships() {
    let out = export(
        "05-links",
        "[site](<https://example.com/a b> \"Tip\"), <https://rust-lang.org>, <me@example.com>, [rel](docs/other.md).\n",
    );
    let body = out.body();
    assert_eq!(count(&body, "<w:hyperlink "), 4);
    assert!(body.contains("w:tooltip=\"Tip\""));
    assert!(body.contains("<w:rStyle w:val=\"Hyperlink\"/>"));
    let rels = out.part("word/_rels/document.xml.rels");
    for target in [
        "https://example.com/a%20b",
        "https://rust-lang.org",
        "mailto:me@example.com",
        "docs/other.md",
    ] {
        assert!(
            rels.contains(&format!("Target=\"{target}\" TargetMode=\"External\"")),
            "{target}: {rels}"
        );
    }
    let links = out.doc.paragraphs().unwrap()[0]
        .hyperlinks(&out.doc)
        .unwrap();
    assert_eq!(links.len(), 4);
    assert_eq!(out.report.counts.links, 4);
}

#[test]
fn twenty_thousand_distinct_links_convert_in_linear_time() {
    const LINKS: usize = 20_000;
    let mut markdown: String = (0..LINKS)
        .map(|i| format!("- [link {i}](https://example.com/page/{i})\n"))
        .collect();
    markdown.push_str("\n[again](https://example.com/page/0)\n");
    let started = std::time::Instant::now();
    let (doc, report) = convert(&markdown, None, &MarkdownOptions::default()).unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 20, "{LINKS} links took {elapsed:?}");
    assert_eq!(report.counts.links, LINKS + 1);
    let rels = part_xml(&doc, "word/_rels/document.xml.rels");
    assert_eq!(count(&rels, "TargetMode=\"External\""), LINKS);
    let body = part_xml(&doc, "word/document.xml");
    let first = rels
        .split("<Relationship ")
        .find(|rel| rel.contains("Target=\"https://example.com/page/0\""))
        .and_then(|rel| rel.split("Id=\"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    assert_eq!(count(&body, &format!("r:id=\"{first}\"")), 2);
}

#[test]
fn eight_thousand_distinct_pictures_convert_in_linear_time() {
    const PICTURES: usize = 8_000;
    let picture = |i: usize| {
        let mut png = png_150dpi();
        png.extend_from_slice(&i.to_le_bytes());
        format!("![p{i}](data:image/png;base64,{})\n\n", base64(&png))
    };
    let mut markdown: String = (0..PICTURES).map(picture).collect();
    markdown.push_str(&picture(0));
    let started = std::time::Instant::now();
    let (doc, report) = convert(&markdown, None, &MarkdownOptions::default()).unwrap();
    let elapsed = started.elapsed();
    assert!(
        elapsed.as_secs() < 10,
        "{PICTURES} pictures took {elapsed:?}"
    );
    assert_eq!(report.counts.images, PICTURES + 1);
    let media = doc
        .package()
        .parts()
        .filter(|part| part.name().starts_with("word/media/"))
        .count();
    assert_eq!(media, PICTURES);
    assert!(doc.package().part("word/media/image8000.png").is_some());
}

#[test]
fn eight_thousand_pictures_in_footnotes_convert_in_linear_time() {
    const NOTES: usize = 8_000;
    let picture = format!("![p](data:image/png;base64,{})", base64(&png_150dpi()));
    let mut markdown: String = (0..NOTES).map(|i| format!("P{i}[^n{i}]\n\n")).collect();
    markdown.extend((0..NOTES).map(|i| format!("[^n{i}]: {picture}\n")));
    let started = std::time::Instant::now();
    let (doc, report) = convert(&markdown, None, &MarkdownOptions::default()).unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 10, "{NOTES} pictures took {elapsed:?}");
    assert_eq!(report.counts.images, NOTES);
    let notes = part_xml(&doc, "word/footnotes.xml");
    assert_eq!(count(&notes, "<wp:docPr "), NOTES);
    assert!(notes.contains(&format!("id=\"{NOTES}\" name=\"Picture {NOTES}\"")));
}

#[test]
fn forty_thousand_footnotes_convert_in_linear_time() {
    const NOTES: usize = 40_000;
    let mut markdown: String = (0..NOTES).map(|i| format!("P{i}[^n{i}]\n\n")).collect();
    markdown.extend((0..NOTES).map(|i| format!("[^n{i}]: Note {i}.\n")));
    let started = std::time::Instant::now();
    let (doc, report) = convert(&markdown, None, &MarkdownOptions::default()).unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 20, "{NOTES} footnotes took {elapsed:?}");
    assert_eq!(report.counts.footnotes, NOTES);
    let notes = part_xml(&doc, "word/footnotes.xml");
    assert!(notes.contains(&format!("w:id=\"{NOTES}\"")));
    assert!(!notes.contains(&format!("w:id=\"{}\"", NOTES + 1)));
}

#[test]
fn internal_links_point_to_heading_bookmarks() {
    let out = export(
        "06-internal-links",
        "See [later](#later-section) and [custom](#cid) and [gone](#nowhere).\n\n# Later Section\n\n# Other {#cid}\n",
    );
    let body = out.body();
    assert!(body.contains("w:anchor=\"later_section\""));
    assert!(body.contains("w:anchor=\"cid\""));
    assert!(body.contains("w:name=\"later_section\""));
    assert_eq!(out.warning_codes(), ["broken_internal_link"]);
    assert_eq!(out.paragraphs()[0].1, "See later and custom and gone.");
}

#[test]
fn footnotes_become_word_footnotes() {
    let out = export(
        "07-footnotes",
        "Claim.[^a] Again.[^b] Missing.[^zzz]\n\n[^a]: Note **A** with a [link](https://example.com).\n\n[^b]: First paragraph.\n\n    Second paragraph.\n",
    );
    let body = out.body();
    assert_eq!(count(&body, "<w:footnoteReference "), 2);
    assert!(body.contains("<w:rStyle w:val=\"FootnoteReference\"/>"));
    let notes = out.part("word/footnotes.xml");
    assert_eq!(count(&notes, "<w:footnoteRef/>"), 2);
    assert!(notes.contains("<w:pStyle w:val=\"FootnoteText\"/>"));
    assert!(notes.contains("<w:hyperlink "));
    assert!(notes.contains("Second paragraph."));
    let rels = out.part("word/_rels/footnotes.xml.rels");
    assert!(rels.contains("https://example.com"));
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
    assert!(out.paragraphs()[0].1.contains("[^zzz]"));
    assert_eq!(count(&notes, "<w:footnote w:id="), 2);
}

#[test]
fn bullet_lists_nest_through_levels() {
    let out = export("08-bullets", "- a\n- b\n  - c\n    - d\n- e\n");
    let numbering = out.part("word/numbering.xml");
    assert_eq!(count(&numbering, "w:val=\"PaperMarkdownBullet\""), 1);
    assert_eq!(count(&numbering, "w:val=\"PaperMarkdownDecimal\""), 1);
    assert_eq!(out.report.counts.list_items, 5);
    let styles: Vec<String> = out.paragraphs().into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        styles,
        [
            "List Bullet",
            "List Bullet",
            "List Bullet 2",
            "List Bullet 3",
            "List Bullet"
        ]
    );
    assert_eq!(out.report.styles["list_bullet"].name, "List Bullet");
    let options = MarkdownOptions {
        template_lists: false,
        ..MarkdownOptions::default()
    };
    let own = export_with(
        "08b-converter-bullets",
        "- a\n- b\n  - c\n",
        Some(markdown_reference()),
        &options,
    );
    assert!(own.paragraphs().iter().all(|(style, _)| style == "Compact"));
    for level in 0..=1 {
        assert!(own.body().contains(&format!("<w:ilvl w:val=\"{level}\"/>")));
    }
    assert!(!own.report.styles.contains_key("list_bullet"));
}

const NESTED_MARKDOWN: &str = "- 1\n  - 2\n    - 3\n      - 4\n        - 5\n          - 6\n";
const NESTED_HTML: &str = "<ul><li>1<ul><li>2<ul><li>3<ul><li>4<ul><li>5<ul><li>6</li></ul></li></ul></li></ul></li></ul></li></ul></li></ul>";
const NESTED_TIPTAP: &str = r#"{"type":"doc","content":[{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"1"}]},{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"2"}]},{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"3"}]},{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"4"}]}]}]}]}]}]}]}]}]}]}"#;

fn paragraph_bullets(doc: &Document) -> Vec<(String, String)> {
    let numbering = part_xml(doc, "word/numbering.xml");
    let body = part_xml(doc, "word/document.xml");
    let val = |xml: &str, tag: &str| -> Option<String> {
        let at = xml.find(&format!("<w:{tag} w:val=\""))? + tag.len() + 11;
        Some(xml[at..at + xml[at..].find('"')?].to_string())
    };
    let between = |xml: &str, start: &str, end: &str| -> Option<String> {
        let from = xml.find(start)?;
        let to = from + xml[from..].find(end)?;
        Some(xml[from..to].to_string())
    };
    body.split("</w:p>")
        .filter_map(|p| between(p, "<w:numPr>", "</w:numPr>"))
        .map(|num_pr| {
            let ilvl = val(&num_pr, "ilvl").unwrap_or_else(|| "0".into());
            let num = between(
                &numbering,
                &format!("<w:num w:numId=\"{}\">", val(&num_pr, "numId").unwrap()),
                "</w:num>",
            )
            .unwrap();
            let id = val(&num, "abstractNumId").unwrap();
            let definition = numbering
                .split("<w:abstractNum ")
                .find(|a| a.contains(&format!("w:abstractNumId=\"{id}\"")))
                .unwrap();
            let level =
                between(definition, &format!("<w:lvl w:ilvl=\"{ilvl}\""), "</w:lvl>").unwrap();
            let font = level.split("w:ascii=\"").nth(1).unwrap();
            let font = font[..font.find('"').unwrap()].to_string();
            (val(&level, "lvlText").unwrap(), font)
        })
        .collect()
}

fn nested_bullets(depth: usize) -> Vec<(String, String)> {
    [
        ("\u{F0B7}", "Symbol"),
        ("\u{25E6}", "Courier New"),
        ("\u{F0A7}", "Wingdings"),
    ]
    .into_iter()
    .chain([("\u{25E6}", "Courier New"), ("\u{F0A7}", "Wingdings")].repeat(4))
    .take(depth)
    .map(|(text, font)| (text.to_string(), font.to_string()))
    .collect()
}

#[test]
fn nested_bullets_are_a_disc_a_white_bullet_and_a_square_then_alternate() {
    for (format, source, depth) in [
        (InputFormat::Markdown, NESTED_MARKDOWN, 6),
        (InputFormat::Html, NESTED_HTML, 6),
        (InputFormat::Tiptap, NESTED_TIPTAP, 4),
    ] {
        let mut bundled = Document::default();
        insert_source(&mut bundled, source, format, &MarkdownOptions::default()).unwrap();
        assert_eq!(
            paragraph_bullets(&bundled),
            nested_bullets(depth),
            "{format:?}"
        );
        let mut converter_list = Document::default();
        let options = MarkdownOptions {
            template_lists: false,
            ..MarkdownOptions::default()
        };
        insert_source(&mut converter_list, source, format, &options).unwrap();
        assert_eq!(
            paragraph_bullets(&converter_list),
            nested_bullets(depth),
            "{format:?}"
        );
    }
    let nine = "- 1\n  - 2\n    - 3\n      - 4\n        - 5\n          - 6\n            - 7\n              - 8\n                - 9\n";
    let out = export_with("08c-nine-levels", nine, None, &MarkdownOptions::default());
    assert_eq!(paragraph_bullets(&out.doc), nested_bullets(9));
}

#[test]
fn a_reference_s_own_bullets_are_kept() {
    let out = export("08d-reference-bullets", NESTED_MARKDOWN);
    let disc = ("\u{F0B7}".to_string(), "Symbol".to_string());
    assert_eq!(paragraph_bullets(&out.doc), vec![disc; 6]);
}

#[test]
fn ordered_lists_start_where_written_and_restart() {
    let out = export_with(
        "09-ordered",
        "3. c\n4. d\n\ntext\n\n1. a\n2. b\n   1. nested\n",
        None,
        &MarkdownOptions::default(),
    );
    let numbering = out.part("word/numbering.xml");
    assert!(numbering.contains("<w:startOverride w:val=\"3\"/>"));
    assert_eq!(count(&numbering, "<w:startOverride w:val=\"1\"/>"), 2);
    assert_eq!(count(&numbering, "<w:startOverride "), 3);
    assert!(numbering.contains("PaperMarkdownDecimal"));
}

fn num_ids_in_order(numbering: &str) -> Vec<String> {
    numbering
        .split("<w:num")
        .skip(1)
        .filter(|num| num.starts_with([' ', '>']))
        .map(|num| {
            let id = num.split("w:numId=\"").nth(1).unwrap_or("");
            id[..id.find('"').unwrap_or(0)].to_string()
        })
        .collect()
}

fn lists_into(name: &str, numbering: &str, lists: usize) -> String {
    let template = synthetic(Synthetic {
        numbering,
        ..Synthetic::default()
    });
    let markdown: String = (0..lists)
        .map(|i| format!("{}. item\n\ntext\n\n", i + 2))
        .collect();
    export_with(name, &markdown, Some(template), &MarkdownOptions::default())
        .part("word/numbering.xml")
}

#[test]
fn new_lists_take_ids_after_the_highest_and_follow_the_last_num() {
    let abstracts = "<w:abstractNum w:abstractNumId=\"4\"/><w:abstractNum w:abstractNumId=\"1\"/>";
    let nums = "<w:num w:numId=\"7\"><w:abstractNumId w:val=\"4\"/></w:num>\
                <w:num w:numId=\"12\"><w:abstractNumId w:val=\"1\"/></w:num>\
                <w:num w:numId=\"3\"><w:abstractNumId w:val=\"4\"/></w:num>";
    let cleanup = "<w:numIdMacAtCleanup w:val=\"5\"/>";
    let numbering = lists_into("num-ids-gaps", &format!("{abstracts}{nums}{cleanup}"), 3);
    assert_eq!(
        num_ids_in_order(&numbering),
        ["7", "12", "3", "13", "14", "15"]
    );
    assert!(numbering.contains("w:abstractNumId=\"5\""), "{numbering}");
    assert!(
        numbering.ends_with(&format!("{cleanup}</w:numbering>")),
        "{numbering}"
    );
}

#[test]
fn new_lists_count_on_from_very_large_and_blank_ids() {
    let numbering = lists_into(
        "num-ids-large",
        "<w:abstractNum w:abstractNumId=\"0\"/>\
         <w:num w:numId=\"\"><w:abstractNumId w:val=\"0\"/></w:num>\
         <w:num w:numId=\"2147483647\"><w:abstractNumId w:val=\"0\"/></w:num>\
         <w:num><w:abstractNumId w:val=\"0\"/></w:num>",
        2,
    );
    assert_eq!(
        num_ids_in_order(&numbering),
        ["", "2147483647", "", "2147483648", "2147483649"]
    );
}

#[test]
fn new_lists_past_the_largest_id_are_refused_where_they_wrap() {
    let template = |highest: i64| {
        synthetic(Synthetic {
            numbering: &format!(
                "<w:abstractNum w:abstractNumId=\"0\"/>\
                 <w:num w:numId=\"{highest}\"><w:abstractNumId w:val=\"0\"/></w:num>"
            ),
            ..Synthetic::default()
        })
    };
    for (highest, lists) in [(i64::MAX, 2), (i64::MAX - 1, 3)] {
        let markdown = "1. item\n\ntext\n\n".repeat(lists);
        let err = convert(
            &markdown,
            Some(template(highest)),
            &MarkdownOptions::default(),
        )
        .err()
        .unwrap_or_else(|| panic!("{highest} with {lists} lists converted"));
        assert_eq!(
            (err.code(), err.reason(), err.message()),
            (
                "invalid_argument",
                "malformed_integer",
                "w:numId \"-9223372036854775808\" is not an integer"
            )
        );
    }
    let markdown = "1. item\n\ntext\n\n".repeat(2);
    convert(
        &markdown,
        Some(template(i64::MAX - 1)),
        &MarkdownOptions::default(),
    )
    .unwrap();
}

#[test]
fn new_lists_in_a_template_without_nums_go_before_the_cleanup_marker() {
    let numbering = lists_into("num-ids-empty", "<w:numIdMacAtCleanup w:val=\"0\"/>", 2);
    assert_eq!(num_ids_in_order(&numbering), ["1", "2"]);
    assert!(numbering.ends_with("<w:numIdMacAtCleanup w:val=\"0\"/></w:numbering>"));
}

#[test]
fn forty_thousand_separate_ordered_lists_convert_in_linear_time() {
    const LISTS: usize = 40_000;
    let markdown = ">1. a\n\n".repeat(LISTS);
    let started = std::time::Instant::now();
    let (doc, _) = convert(&markdown, None, &MarkdownOptions::default()).unwrap();
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 20, "{LISTS} lists took {elapsed:?}");
    let numbering = part_xml(&doc, "word/numbering.xml");
    assert_eq!(count(&numbering, "<w:startOverride w:val=\"1\"/>"), LISTS);
}

#[test]
fn task_lists_get_ballot_boxes() {
    let out = export("10-tasks", "- [x] done\n- [ ] open\n");
    let texts: Vec<String> = out.paragraphs().into_iter().map(|(_, t)| t).collect();
    assert_eq!(texts, ["\u{2612} done", "\u{2610} open"]);
}

#[test]
fn loose_list_items_keep_continuation_paragraphs_indented() {
    let out = export(
        "11-loose-list",
        "1. first\n\n   more\n\n2. second\n\n   ```\n   code\n   ```\n",
    );
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0].0, "List Number");
    assert_eq!(paragraphs[1], ("Body Text".into(), "more".into()));
    assert_eq!(paragraphs[3], ("Source Code".into(), "code".into()));
    let body = out.body();
    let indents: Vec<&str> = body
        .split("<w:ind w:left=\"")
        .skip(1)
        .map(|s| &s[..s.find('"').unwrap()])
        .collect();
    assert_eq!(indents.len(), 2);
    assert_eq!(indents[0], indents[1]);
}

#[test]
fn quotes_nest_and_alerts_get_labels() {
    let out = export(
        "12-quotes",
        "> quoted\n>\n> > nested\n\n> [!TIP]\n> Use the reference document.\n",
    );
    let paragraphs = out.paragraphs();
    assert!(paragraphs.iter().all(|(style, _)| style == "Block Text"));
    assert_eq!(paragraphs[2].1, "Tip");
    assert!(out.body().contains("<w:ind w:left=\"1440\"/>"));
}

#[test]
fn code_blocks_keep_whitespace_tabs_and_lines() {
    let out = export(
        "13-code",
        "```rust\nfn main() {\n    let x = 1;\n\tlet y = 2;\n}\n```\n\n    indented\n",
    );
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0].0, "Source Code");
    assert_eq!(
        paragraphs[0].1,
        "fn main() {\n    let x = 1;\n\tlet y = 2;\n}"
    );
    assert_eq!(paragraphs[1], ("Source Code".into(), "indented".into()));
    let body = out.body();
    assert!(body.contains("<w:t xml:space=\"preserve\">    let x = 1;</w:t>"));
    assert!(body.contains("<w:tab/>"));
    assert_eq!(out.report.counts.code_blocks, 2);
}

#[test]
fn tables_have_header_rows_alignment_widths_and_captions() {
    let out = export(
        "14-tables",
        "Table: Results.\n\n| Name | Value | Note |\n|:-----|------:|:----:|\n| a | 1 | *x* |\n| b | 22 | `y` |\n\n| Only |\n|------|\n| one |\n",
    );
    let tables = out.doc.tables().unwrap();
    assert_eq!(tables.len(), 2);
    let first = &tables[0];
    assert_eq!(
        first.cell(&out.doc, 0, 1).unwrap().text(&out.doc).unwrap(),
        "Value"
    );
    assert_eq!(
        first.cell(&out.doc, 2, 1).unwrap().text(&out.doc).unwrap(),
        "22"
    );
    assert_eq!(
        first
            .style(&out.doc)
            .unwrap()
            .and_then(|s| s.name)
            .as_deref(),
        Some("Table")
    );
    let body = out.body();
    assert_eq!(count(&body, "<w:tblHeader/>"), 2);
    assert!(body.contains("<w:jc w:val=\"right\"/>"));
    assert_eq!(count(&body, "<w:tblW w:type=\"dxa\" w:w=\"9412\"/>"), 2);
    assert_eq!(count(&body, "<w:tblLayout w:type=\"fixed\"/>"), 2);
    assert!(body.contains("<w:pStyle w:val=\"TableContents\"/>"));
    let styles = out.part("word/styles.xml");
    assert!(styles.contains("<w:name w:val=\"Table Contents\"/>"));
    assert!(body.contains("<w:jc w:val=\"center\"/>"));
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0], ("Table Caption".into(), "Results.".into()));
    assert_eq!(paragraphs.len(), 2);
    let between = &body[body.find("</w:tbl>").unwrap()..body.rfind("<w:tbl>").unwrap()];
    assert!(between.contains("<w:p"), "{between}");
    let grid: i64 = body[body.find("<w:tblGrid>").unwrap()..body.find("</w:tblGrid>").unwrap()]
        .split("w:w=\"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].parse::<i64>().unwrap())
        .sum();
    assert_eq!(grid, 9412);
}

#[test]
fn images_embed_scale_caption_and_fall_back() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dot.png"), png_150dpi()).unwrap();
    std::fs::copy(
        repo_root().join("examples/markdown/images/banner.jpg"),
        dir.path().join("wide photo.jpg"),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("vector.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    let markdown = format!(
        "![A dot](dot.png \"Dot\")\n\n![Wide](wide%20photo.jpg)\n\nInline ![i](data:image/png;base64,{}) here.\n\n![missing](nope.png)\n\n![svg](vector.svg)\n\n![remote](https://example.com/x.png)\n",
        base64(&png_150dpi())
    );
    let options = MarkdownOptions {
        resource_dir: Some(dir.path().to_path_buf()),
        ..MarkdownOptions::default()
    };
    let out = export_with("15-images", &markdown, Some(markdown_reference()), &options);
    assert_eq!(out.report.counts.images, 3);
    assert_eq!(
        out.warning_codes(),
        [
            "image_not_found",
            "image_unsupported",
            "remote_image_skipped"
        ]
    );
    let body = out.body();
    assert!(body.contains("descr=\"A dot\""));
    assert!(body.contains("title=\"Dot\""));
    let mut ids: Vec<&str> = body
        .split("<wp:docPr id=\"")
        .skip(1)
        .map(|s| &s[..s.find('"').unwrap()])
        .collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all);
    let widths: Vec<i64> = body
        .split("<wp:extent cx=\"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].parse().unwrap())
        .collect();
    assert!(widths.contains(&5_976_620), "{widths:?}");
    assert_eq!(
        out.doc
            .package()
            .parts()
            .filter(|p| p.name().starts_with("word/media/"))
            .count(),
        2
    );
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0].0, "Captioned Figure");
    assert_eq!(paragraphs[1], ("Image Caption".into(), "A dot".into()));
    assert!(paragraphs.iter().any(|(_, t)| t == "[missing]"));
}

#[test]
fn local_images_stay_inside_the_resource_directory() {
    let outer = tempfile::tempdir().unwrap();
    let dir = outer.path().join("docs");
    std::fs::create_dir_all(dir.join("img")).unwrap();
    std::fs::write(dir.join("img/dot.png"), png_150dpi()).unwrap();
    let secret = outer.path().join("secret.png");
    std::fs::write(&secret, png_150dpi()).unwrap();
    let markdown = format!(
        "![in](img/dot.png)\n\n![dotted](./img/../img/dot.png)\n\n\
         ![up](../secret.png)\n\n![up missing](../nope.png)\n\n\
         ![encoded](%2e%2e%2fsecret.png)\n\n![absolute](<{abs}>)\n\n\
         ![file](<file://{abs}>)\n\n![host](file://server/share/x.png)\n\n\
         ![unc](//server/share/x.png)\n\n![unc2](\\\\\\\\server\\\\share\\\\x.png)\n",
        abs = secret.display()
    );
    #[cfg(unix)]
    let markdown = {
        let mut markdown = markdown;
        std::os::unix::fs::symlink(&secret, dir.join("img/link.png")).unwrap();
        markdown.push_str("\n![link](img/link.png)\n");
        std::os::unix::fs::symlink(outer.path(), dir.join("img/out")).unwrap();
        markdown.push_str(
            "\n![via link](img/out/secret.png)\n\n![via link missing](img/out/nope.png)\n",
        );
        markdown
    };
    let options = MarkdownOptions {
        resource_dir: Some(dir.clone()),
        ..MarkdownOptions::default()
    };
    let out = export_with("15-images-confined", &markdown, None, &options);
    assert_eq!(out.report.counts.images, 2);
    let outside = out
        .warning_codes()
        .iter()
        .filter(|code| **code == "image_outside_resource_dir")
        .count();
    assert_eq!(
        outside,
        if cfg!(unix) { 11 } else { 8 },
        "{:?}",
        out.report.warnings
    );
    assert_eq!(out.warning_codes().len(), outside);
    let outer_path = std::fs::canonicalize(outer.path()).unwrap();
    for warning in &out.report.warnings {
        assert!(
            !warning.message.contains(&*outer_path.to_string_lossy())
                || warning.message.contains(&*secret.to_string_lossy()),
            "{}",
            warning.message
        );
        assert!(!warning.message.contains("os error"), "{}", warning.message);
    }
    assert!(out.report.warnings[0].message.contains("../secret.png"));
    let mut report = out.report.clone();
    report.redact();
    assert!(
        report
            .warnings
            .iter()
            .all(|w| !w.message.contains("secret"))
    );

    let html = export_html(
        "15-images-confined-html",
        "<p><img src=\"../secret.png\" alt=\"up\"><img src=\"img/dot.png\" alt=\"in\"></p>",
        &options,
    );
    assert_eq!(html.report.counts.images, 1);
    assert_eq!(html.warning_codes(), ["image_outside_resource_dir"]);
    let strict = MarkdownOptions {
        strict: true,
        ..options
    };
    let err = convert("![up](../secret.png)\n", None, &strict).unwrap_err();
    assert_eq!(err.reason(), "markdown_not_faithful");
}

#[test]
fn without_a_resource_directory_no_file_is_read() {
    let chart = repo_root().join("examples/markdown/images/chart.png");
    assert!(chart.exists());
    let markdown = format!(
        "![abs](<{}>)\n\n![rel](examples/markdown/images/chart.png)\n\n![given](./given.png)\n\n![inline](data:image/png;base64,{})\n",
        chart.display(),
        base64(&png_150dpi())
    );
    let options = MarkdownOptions {
        images: [("given.png".to_string(), png_150dpi())].into(),
        ..MarkdownOptions::default()
    };
    let out = export_with("15-images-no-dir", &markdown, None, &options);
    assert_eq!(out.report.counts.images, 2);
    assert_eq!(out.warning_codes(), ["image_not_found", "image_not_found"]);
    assert!(
        out.report.warnings[0]
            .message
            .contains("no resource directory")
    );
}

#[test]
fn supplied_image_keys_match_with_or_without_dot_slash_and_escapes() {
    let options = MarkdownOptions {
        images: [
            ("a.png".to_string(), png_150dpi()),
            ("./b.png".to_string(), png_150dpi()),
            ("c d.png".to_string(), png_150dpi()),
            ("e%20f.png".to_string(), png_150dpi()),
        ]
        .into(),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "15-images-keys",
        "![a](./a.png) ![b](b.png) ![c](c%20d.png) ![e](<./e f.png>)\n",
        None,
        &options,
    );
    assert_eq!(out.report.counts.images, 4, "{:?}", out.report.warnings);
    assert!(out.report.warnings.is_empty());
}

fn padded_png(size: usize) -> Vec<u8> {
    let png = png_150dpi();
    let mut out = png[..33].to_vec();
    out.extend_from_slice(&(size as u32).to_be_bytes());
    out.extend_from_slice(b"zPAD");
    out.extend(std::iter::repeat_n(0u8, size));
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&png[33..]);
    out
}

#[test]
fn images_larger_than_the_part_limit_are_left_out() {
    let limits = Limits {
        max_part_bytes: 600 << 10,
        ..Limits::default()
    };
    let template = || {
        let (bytes, _) = Document::new().patch_bytes().unwrap();
        Document::open_bytes(&bytes, &limits).unwrap()
    };
    let big = padded_png(700 << 10);
    docrs::image::Image::from_blob(&big).unwrap();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.png"), &big).unwrap();
    let options = MarkdownOptions {
        resource_dir: Some(dir.path().to_path_buf()),
        images: [("given.png".to_string(), big.clone())].into(),
        ..MarkdownOptions::default()
    };
    let markdown = format!(
        "![data](data:image/png;base64,{})\n\n![given](given.png)\n\n![file](big.png)\n\n![small](data:image/png;base64,{})\n",
        base64(&big),
        base64(&png_150dpi())
    );
    let (_, report) = convert(&markdown, Some(template()), &options).unwrap();
    assert_eq!(report.counts.images, 1);
    let codes: Vec<&str> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["image_too_large"; 3]);
    assert!(report.warnings[0].message.len() < 200);
    let strict = MarkdownOptions {
        strict: true,
        ..options
    };
    let mut doc = template();
    let before = doc.patch_bytes().unwrap().0;
    let err = docrs::markdown::insert_markdown(&mut doc, &markdown, &strict).unwrap_err();
    assert_eq!(err.reason(), "markdown_not_faithful");
    assert_eq!(doc.patch_bytes().unwrap().0, before);
}

fn zero_dpi_jpeg() -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
    out.extend_from_slice(b"JFIF\0");
    out.extend_from_slice(&[1, 1, 1, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 8, 0, 2, 0, 3, 1, 1, 0x11, 0]);
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 0x3F, 0, 0xFF, 0xD9]);
    out
}

#[test]
fn malformed_images_become_warnings_and_zero_dpi_counts_as_96() {
    let jpeg = zero_dpi_jpeg();
    let image = docrs::image::Image::from_blob(&jpeg).unwrap();
    assert_eq!(image.width().unwrap_err().reason(), "zero_division");
    let mut zero_width = png_150dpi();
    zero_width[16..20].copy_from_slice(&[0; 4]);
    let options = MarkdownOptions {
        images: [
            ("zero-dpi.jpg".to_string(), jpeg),
            ("truncated.png".to_string(), png_150dpi()[..20].to_vec()),
            ("zero-width.png".to_string(), zero_width),
            ("dot.png".to_string(), png_150dpi()),
        ]
        .into(),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "15-images-malformed",
        "![z](zero-dpi.jpg)\n\n![t](truncated.png)\n\n![ok](dot.png)\n",
        None,
        &options,
    );
    assert_eq!(out.report.counts.images, 2);
    assert_eq!(out.warning_codes(), ["image_unreadable"]);
    assert!(
        out.body()
            .contains("<wp:extent cx=\"28575\" cy=\"19050\"/>"),
        "{}",
        out.body()
    );
    assert!(out.paragraphs().iter().any(|(_, t)| t == "[t]"));
    let html = export_html(
        "15-images-malformed-html",
        "<p><img src=\"zero-width.png\" width=\"50\" alt=\"w\"></p>",
        &options,
    );
    assert_eq!(html.report.counts.images, 0);
    assert_eq!(html.warning_codes(), ["image_unreadable"]);
}

#[test]
fn links_keep_only_web_mail_phone_and_relative_targets() {
    let out = export_with(
        "05-links-schemes",
        "[a](javascript:alert(1)) [b](JavaScript:alert(2)) [c](vbscript:x) \
         [d](file:///etc/passwd) [e](data:text/html,x) [f](//host/share) \
         [g](https://ok.example) [h](HTTP://ok.example/up) [i](mailto:me@example.com) \
         [j](tel:+15551234) [k](docs/a.html) [l](a/b:c)\n",
        None,
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.counts.links, 6);
    assert_eq!(out.warning_codes(), ["link_scheme_skipped"; 6]);
    let rels = out.part("word/_rels/document.xml.rels");
    for gone in [
        "javascript",
        "JavaScript",
        "vbscript",
        "file:",
        "data:",
        "//host",
    ] {
        assert!(!rels.contains(gone), "{gone}: {rels}");
    }
    let text = &out.paragraphs()[0].1;
    for label in ["a", "b", "c", "d", "e", "f"] {
        assert!(text.contains(label));
    }
    let strict = MarkdownOptions {
        strict: true,
        ..MarkdownOptions::default()
    };
    let err = convert("[a](javascript:alert(1))\n", None, &strict).unwrap_err();
    assert_eq!(err.reason(), "markdown_not_faithful");

    let html = export_html(
        "05-links-schemes-html",
        "<p><a href=\"javascript:alert(1)\">a</a> <a href=\"java&#9;script:alert(2)\">b</a> \
         <a href=\"https://ok.example\">c</a></p>",
        &MarkdownOptions::default(),
    );
    assert_eq!(html.report.counts.links, 1);
    assert_eq!(html.warning_codes(), ["link_scheme_skipped"; 2]);
    let rels = html.part("word/_rels/document.xml.rels");
    assert!(!rels.contains("avascript"), "{rels}");
    assert!(rels.contains("https://ok.example"));
}

#[test]
fn deeply_nested_quotes_convert() {
    let markdown = format!("{} deep\n", ">".repeat(docrs::markdown::MAX_NESTING_DEPTH));
    let out = export_with(
        "06-deep-quotes",
        &markdown,
        None,
        &MarkdownOptions::default(),
    );
    assert!(out.paragraphs().iter().any(|(_, t)| t == "deep"));
}

#[test]
fn definition_lists_use_term_and_definition_styles() {
    let out = export(
        "16-definitions",
        "Term\n: First definition.\n: Second definition.\n\nOther\n: Its definition.\n",
    );
    let styles: Vec<String> = out.paragraphs().into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        styles,
        [
            "Definition Term",
            "Definition",
            "Definition",
            "Definition Term",
            "Definition"
        ]
    );
}

const TOC_BLOCK: &str = "<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"Table of Contents\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:pPr><w:pStyle w:val=\"TOCHeading\"/></w:pPr><w:r><w:t>";

fn reference_toc_block() -> String {
    format!("{TOC_BLOCK}Contents</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val=\"TOC1\"/>")
}

const RULE: &str = "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"auto\"/></w:pBdr><w:spacing w:before=\"120\" w:after=\"120\"/><w:rPr><w:sz w:val=\"2\"/><w:szCs w:val=\"2\"/></w:rPr></w:pPr></w:p>";

#[test]
fn rules_page_breaks_and_toc() {
    let out = export(
        "17-breaks-toc",
        "[TOC]\n\n# A\n\nx\n\n## A.1\n\n---\n\n\\newpage\n\n<!-- pagebreak -->\n\n# B\n",
    );
    let body = out.body();
    assert_eq!(count(&body, RULE), 1, "{body}");
    for shape in ["<v:rect", "o:hr=", "<w:pict>"] {
        assert!(!body.contains(shape), "{shape} in {body}");
    }
    let blank = export_with(
        "17f-rule-blank",
        "a\n\n---\n\nb\n",
        None,
        &MarkdownOptions::default(),
    );
    assert_eq!(count(&blank.body(), RULE), 1, "{}", blank.body());
    assert_eq!(count(&body, "<w:br w:type=\"page\"/>"), 2);
    assert!(body.contains(" TOC \\o \"1-3\" \\h \\z \\u </w:instrText>"));
    assert!(!body.contains("pageBreakBefore"));
    assert_eq!(count(&body, "<w:sdt>"), 1, "{body}");
    assert!(body.contains(&reference_toc_block()), "{body}");
    assert_eq!(out.report.toc_title_source.as_deref(), Some("reference"));
    let close = body
        .find("</w:sdtContent></w:sdt>")
        .expect("the block closes");
    let block = &body[..close];
    assert_eq!(count(block, "w:fldCharType=\"begin\""), 4);
    assert_eq!(count(block, "w:fldCharType=\"end\""), 4);
    for text in ["A", "A.1", "B", "1", "3"] {
        let entry = format!("<w:t>{text}</w:t>");
        assert!(block.contains(&entry), "{entry} in {block}");
    }
    assert!(block.contains("<w:pStyle w:val=\"TOC2\"/>"), "{block}");
    assert_eq!(
        out.paragraphs()[0],
        ("Heading 1".to_string(), "A".to_string())
    );
    assert!(
        body.contains("<w:hyperlink w:anchor=\"a1\" w:history=\"1\">"),
        "{body}"
    );
    assert_eq!(count(&body, "w:fldCharType=\"begin\""), 4);
    assert_eq!(count(&body, "w:fldCharType=\"end\""), 4);
    assert!(!out.part("word/settings.xml").contains("updateFields"));
}

#[test]
fn content_after_the_toc_option_starts_a_new_page() {
    let options = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let paragraph = export_with(
        "17c-toc-break",
        "# A\n\nx\n",
        Some(markdown_reference()),
        &options,
    );
    let body = paragraph.body();
    let first = body
        .find("<w:pageBreakBefore/>")
        .expect("a page break before the body");
    assert!(first > body.find("w:fldCharType=\"end\"").unwrap());
    assert_eq!(count(&body, "pageBreakBefore"), 1);
    let own = export_with(
        "17d-toc-own-break",
        "\\newpage\n\n# A\n",
        Some(markdown_reference()),
        &options,
    );
    assert!(!own.body().contains("pageBreakBefore"));
    assert_eq!(count(&own.body(), "<w:br w:type=\"page\"/>"), 1);
    let table = export_with(
        "17e-toc-table",
        "| a |\n|---|\n| b |\n",
        Some(markdown_reference()),
        &options,
    );
    let body = table.body();
    let page_break = body.find("<w:br w:type=\"page\"/>").expect("a page break");
    assert!(page_break < body.find("<w:tbl>").unwrap());
}

#[test]
fn toc_page_numbers_ask_word_to_update() {
    let options = MarkdownOptions {
        toc: Some(true),
        toc_page_numbers: true,
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "17b-toc-page-numbers",
        "# A\n\n# B\n",
        Some(markdown_reference()),
        &options,
    );
    let body = out.body();
    assert!(body.contains(" TOC \\o \"1-3\" \\h \\z \\u </w:instrText>"));
    assert!(body.contains("w:fldCharType=\"begin\" w:dirty=\"true\""));
    assert!(
        out.part("word/settings.xml")
            .contains("<w:updateFields w:val=\"true\"/>")
    );
}

#[test]
fn toc_entries_show_computed_page_numbers() {
    let options = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "17g-toc-numbers",
        "# A\n\nx\n\n\\newpage\n\n# B\n\n\\newpage\n\n\\newpage\n\n# C\n",
        Some(markdown_reference()),
        &options,
    );
    let body = out.body();
    assert!(
        body.contains("<w:tab w:val=\"right\" w:leader=\"dot\""),
        "{body}"
    );
    for (bookmark, page) in [("a", 2), ("b", 3), ("c", 5)] {
        let field = format!(" PAGEREF {bookmark} \\h </w:instrText>");
        let at = body
            .find(&field)
            .unwrap_or_else(|| panic!("{field} in {body}"));
        let result = &body[at..];
        let number = &result[result.find("<w:t>").unwrap() + 5..];
        assert_eq!(&number[..number.find('<').unwrap()], page.to_string());
    }
    let toc = out.report.toc.as_ref().expect("a contents report");
    assert_eq!((toc.entries, toc.pages), (3, 5));
    assert!(toc.missing_fonts.is_empty(), "{toc:?}");
    assert!(!out.part("word/settings.xml").contains("updateFields"));

    let plain = export_with(
        "17h-toc-no-numbers",
        "# A\n",
        Some(markdown_reference()),
        &MarkdownOptions {
            toc_numbers: false,
            ..options.clone()
        },
    );
    assert!(!plain.body().contains("PAGEREF"));
    assert!(plain.report.toc.is_none());
}

fn page_ref_numbers(body: &str, bookmark: &str) -> Vec<String> {
    let field = format!(" PAGEREF {bookmark} \\h </w:instrText>");
    body.match_indices(&field)
        .map(|(at, _)| {
            let result = &body[at..];
            let number = &result[result.find("<w:t>").unwrap() + 5..];
            number[..number.find('<').unwrap()].to_string()
        })
        .collect()
}

#[test]
fn every_contents_gets_page_numbers() {
    let out = export(
        "17k-toc-twice",
        "---\ntoc: true\n---\n\n[TOC]\n\n# A\n\n\\newpage\n\n# B\n",
    );
    let body = out.body();
    assert_eq!(count(&body, "<w:sdt>"), 2, "{body}");
    assert_eq!(page_ref_numbers(&body, "a"), ["2", "2"], "{body}");
    assert_eq!(page_ref_numbers(&body, "b"), ["3", "3"], "{body}");
    assert_eq!(out.report.toc.as_ref().map(|t| t.entries), Some(4));
}

#[test]
fn a_contents_marker_keeps_the_update_request() {
    let options = MarkdownOptions {
        toc_page_numbers: true,
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "17l-toc-marker-update",
        "[TOC]\n\n# A\n",
        Some(markdown_reference()),
        &options,
    );
    assert!(
        out.part("word/settings.xml")
            .contains("<w:updateFields w:val=\"true\"/>")
    );
}

#[test]
fn a_contents_marker_follows_the_front_matter_depth() {
    let out = export(
        "17m-toc-marker-depth",
        "---\ntoc-depth: 1\n---\n\n[TOC]\n\n# A\n\n## A.1\n",
    );
    let body = out.body();
    assert!(
        body.contains(" TOC \\o \"1-1\" \\h \\z \\u </w:instrText>"),
        "{body}"
    );
    assert_eq!(count(&body, " PAGEREF "), 1, "{body}");
}

#[test]
fn headings_without_text_get_no_contents_entry() {
    let options = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let out = export_html(
        "17j-toc-empty-heading",
        "<h2>A</h2><p>x</p><h1></h1><h1> </h1><h1><br></h1><h2>B</h2><p>y</p>",
        &options,
    );
    let body = out.body();
    assert_eq!(count(&body, " PAGEREF "), 2, "{body}");
    assert_eq!(out.report.toc.as_ref().map(|t| t.entries), Some(2));
    let block = &body[..body.find("</w:sdtContent></w:sdt>").unwrap()];
    assert_eq!(count(block, "<w:pStyle w:val=\"TOC2\"/>"), 2, "{block}");
    for text in ["A", "B", "2"] {
        let entry = format!("<w:t>{text}</w:t>");
        assert!(block.contains(&entry), "{entry} in {block}");
    }
    assert_eq!(count(block, "<w:t>2</w:t>"), 2, "{block}");
}

#[test]
fn a_font_without_metrics_is_named_in_a_warning() {
    let options = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let out = export_html(
        "17i-toc-missing-font",
        "<h1>A</h1><p><span style=\"font-family: 'Nosuch Grotesk'\">text</span></p>",
        &options,
    );
    let toc = out.report.toc.as_ref().expect("a contents report");
    assert_eq!(toc.missing_fonts, ["Nosuch Grotesk"]);
    let warning = out
        .report
        .warnings
        .iter()
        .find(|w| w.code == "font_metrics_missing")
        .expect("a font_metrics_missing warning");
    assert!(warning.message.contains("Nosuch Grotesk"), "{warning:?}");
}

fn with_alt_name(mut doc: Document, name: &str, alt: &str) -> Document {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let staged = {
        let mut txn = Txn::new(&doc);
        let table = txn.resolve("word/fontTable.xml").unwrap();
        let tree = txn.tree_mut(&table).unwrap();
        let root = tree.root();
        let font = tree.create_element(root, W, "font").unwrap();
        let alt_name = tree.create_element(root, W, "altName").unwrap();
        tree.insert(root, 0, font).unwrap();
        tree.insert(font, 0, alt_name).unwrap();
        tree.set_attr(font, Some(W), "name", name).unwrap();
        tree.set_attr(alt_name, Some(W), "val", alt).unwrap();
        txn.finish().unwrap()
    };
    doc.commit_for_tests(staged).unwrap();
    doc
}

fn strict_with_contents(name: &str, doc: Document, family: &str) -> Export {
    let options = MarkdownOptions {
        toc: Some(true),
        strict: true,
        ..MarkdownOptions::default()
    };
    let span = format!("<p><span style=\"font-family: '{family}'\">text</span></p>");
    let html = format!("<h1>A</h1>{span}<h1>B</h1>{span}");
    export_html_with(name, doc, &html, &options)
}

#[test]
fn a_font_measured_in_its_alt_name_is_noted_once_and_strict_converts() {
    let doc = with_alt_name(markdown_reference(), "Nosuch Grotesk", "Arial");
    let out = strict_with_contents("17i-toc-alt-name", doc, "Nosuch Grotesk");
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
    let notes: Vec<_> = out
        .report
        .notes
        .iter()
        .map(|n| (n.code, n.message.as_str()))
        .collect();
    assert_eq!(
        notes,
        [(
            "font_alt_name_used",
            "no font has \"Nosuch Grotesk\"; contents page numbers are estimated with its font table altName \"Arial\""
        )]
    );
    let toc = out.report.toc.as_ref().expect("a contents report");
    assert!(toc.missing_fonts.is_empty(), "{toc:?}");
    let fonts: Vec<_> = toc
        .alt_name_fonts
        .iter()
        .map(|f| (f.name.as_str(), f.stand_in.as_str(), f.candidates.clone()))
        .collect();
    let candidates = vec!["Nosuch Grotesk".to_string(), "Arial".to_string()];
    assert_eq!(fonts, [("Nosuch Grotesk", "Arial", candidates)]);
}

#[test]
fn redacting_a_report_replaces_a_notes_text_with_its_fixed_description() {
    let doc = with_alt_name(markdown_reference(), "Nosuch Grotesk", "Arial");
    let out = strict_with_contents("17i-toc-alt-name-redacted", doc, "Nosuch Grotesk");
    let mut redacted = out.report.clone();
    redacted.redact();
    let fixed = docrs::markdown::NOTE_CODES
        .iter()
        .find(|(code, _)| *code == "font_alt_name_used")
        .unwrap()
        .1;
    let notes: Vec<_> = redacted
        .notes
        .iter()
        .map(|n| (n.code, n.message.as_str()))
        .collect();
    assert_eq!(notes, [("font_alt_name_used", fixed)]);
    let json = serde_json::to_string(&redacted.notes).unwrap();
    assert!(
        !json.contains("Nosuch Grotesk") && !json.contains("Arial"),
        "{json}"
    );
    assert_eq!(redacted.toc, out.report.toc);
}

#[test]
fn a_font_with_metrics_is_not_noted_for_its_alt_name() {
    let doc = with_alt_name(markdown_reference(), "Arial", "Calibri");
    let out = strict_with_contents("17i-toc-alt-name-known", doc, "Arial");
    let toc = out.report.toc.as_ref().expect("a contents report");
    assert!(out.report.notes.is_empty(), "{:?}", out.report.notes);
    assert!(toc.alt_name_fonts.is_empty(), "{toc:?}");
}

#[test]
fn page_number_footer_only_when_the_template_has_none() {
    let options = MarkdownOptions {
        page_numbers: true,
        ..MarkdownOptions::default()
    };
    let out = export_with("17c-page-numbers", "Text.\n", None, &options);
    assert_eq!(out.report.page_numbers.as_deref(), Some("footer_added"));
    let body = out.body();
    assert!(body.contains("<w:footerReference w:type=\"default\""));
    let footer = out.part("word/footer1.xml");
    assert!(footer.contains(" PAGE "));
    assert!(footer.contains("<w:jc w:val=\"center\"/>"));
    let kept = export_with(
        "17d-page-numbers-kept",
        "Text.\n",
        Some(markdown_reference()),
        &options,
    );
    assert_eq!(
        kept.report.page_numbers.as_deref(),
        Some("template_footer_kept")
    );
    assert!(
        !kept
            .report
            .changed_parts
            .iter()
            .any(|p| p.contains("footer"))
    );
}

#[test]
fn front_matter_renders_a_title_block_and_sets_properties() {
    let out = export(
        "18-front-matter",
        "---\ntitle: The Title\nsubtitle: Sub\nauthor: [Ann, Bo]\ndate: 2026-10-19\nabstract: Short summary.\nkeywords: [a, b]\nlang: en-GB\ntoc: true\ntoc-depth: 2\n---\n\n# Body\n",
    );
    let paragraphs = out.paragraphs();
    let expected: Vec<(String, String)> = [
        ("Title", "The Title"),
        ("Subtitle", "Sub"),
        ("Author", "Ann"),
        ("Author", "Bo"),
        ("Date", "2026-10-19"),
        ("Abstract", "Short summary."),
    ]
    .iter()
    .map(|(s, t)| (s.to_string(), t.to_string()))
    .collect();
    assert_eq!(paragraphs[..6], expected[..]);
    assert!(out.body().contains("TOC \\o \"1-2\""));
    assert!(
        out.body().contains(&reference_toc_block()),
        "{}",
        out.body()
    );
    let props = out.doc.core_properties().unwrap();
    assert_eq!(props.title, "The Title");
    assert_eq!(props.author, "Ann; Bo");
    assert_eq!(props.subject, "Sub");
    assert_eq!(props.keywords, "a, b");
    assert_eq!(props.comments, "Short summary.");
    assert_eq!(props.language, "en-GB");
}

#[test]
fn front_matter_can_be_left_out() {
    let options = MarkdownOptions {
        title_block: false,
        set_properties: false,
        toc: Some(false),
        ..MarkdownOptions::default()
    };
    let before = markdown_reference().core_properties().unwrap();
    let out = export_with(
        "18b-no-front-matter",
        "---\ntitle: T\ntoc: true\n---\n\nText.\n",
        Some(markdown_reference()),
        &options,
    );
    assert_eq!(
        out.paragraphs(),
        [("First Paragraph".into(), "Text.".into())]
    );
    assert!(!before.title.is_empty());
    assert_eq!(out.doc.core_properties().unwrap().title, "");
}

#[test]
fn math_becomes_word_equations() {
    let out = export(
        "19-math",
        "Inline $a^2 + b^2 = c^2$ and $\\frac{1}{2}$.\n\n$$\n\\sum_{i=1}^n i = \\frac{n(n+1)}{2}\n$$\n\n$\\unknowncmd x$\n",
    );
    let body = out.body();
    assert_eq!(count(&body, "<m:oMath>"), 4);
    assert_eq!(count(&body, "<m:oMathPara>"), 1);
    for element in ["<m:sSup>", "<m:f>", "<m:nary>", "<m:chr m:val=\"∑\"/>"] {
        assert!(body.contains(element), "{element}");
    }
    assert_eq!(out.warning_codes(), ["math_unknown_command"]);
    assert_eq!(out.report.counts.equations, 4);
}

#[test]
fn html_blocks_convert_and_unknown_tags_are_reported() {
    let out = export(
        "20-html",
        "<div class=\"x\">\n<p>Block <b>bold</b> &amp; <a href=\"https://example.com\">link</a></p>\n</div>\n\n<p></p>\n\n<table><tr><th>Step</th><th>Checks</th></tr><tr><td><p>Rollover</p></td><td><ul><li>One</li><li>Two</li></ul></td></tr></table>\n\nText <span>kept</span> <video>v</video>.\n",
    );
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0].1, "Block bold & link");
    assert_eq!(paragraphs[1].1, "", "an empty <p></p> stays a blank line");
    assert_eq!(paragraphs[2].1, "Text kept v.");
    let table = &out.doc.tables().unwrap()[0];
    assert_eq!(
        table.cell(&out.doc, 1, 0).unwrap().text(&out.doc).unwrap(),
        "Rollover"
    );
    assert_eq!(
        table.cell(&out.doc, 1, 1).unwrap().text(&out.doc).unwrap(),
        "One\nTwo"
    );
    assert!(out.body().contains("<w:tblHeader/>"));
    assert_eq!(out.warning_codes(), ["raw_html_dropped"]);
    assert!(out.report.warnings[0].message.contains("<video>"));
}

fn export_html(name: &str, html: &str, options: &MarkdownOptions) -> Export {
    export_html_with(name, markdown_reference(), html, options)
}

fn export_html_with(
    name: &str,
    mut doc: Document,
    html: &str,
    options: &MarkdownOptions,
) -> Export {
    let report = docrs::markdown::insert_html(&mut doc, html, options)
        .unwrap_or_else(|err| panic!("{name}: conversion failed: {err}"));
    let (bytes, _) = doc.patch_bytes().unwrap();
    if let Some(dir) = std::env::var_os("DOCRS_MARKDOWN_EXPORT") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.docx")), &bytes).unwrap();
    }
    Export {
        doc: Document::open_bytes(&bytes, &Limits::default()).unwrap(),
        report,
        bytes,
    }
}

#[test]
fn editor_html_maps_every_construct() {
    let html = concat!(
        "<h2 style=\"text-align: center;\">Centred heading</h2>",
        "<p><span style=\"color: #dc2626;\">red</span> <span style=\"font-family: &quot;Courier New&quot;, monospace;\">mono</span> ",
        "<mark data-color=\"#fef08a\" style=\"background-color: #fef08a; color: inherit;\">pale</mark> ",
        "<mark data-color=\"#ffff00\" style=\"background-color: #ffff00; color: inherit;\">yellow</mark></p>",
        "<p style=\"text-align: right;\">Right</p><p style=\"text-align: justify;\">Justified</p><p></p>",
        "<ol start=\"3\"><li><p>Third</p></li></ol><hr>",
        "<table style=\"width: 600px;\"><colgroup><col style=\"width: 300px;\"><col style=\"width: 150px;\"><col style=\"width: 150px;\"></colgroup><tbody>",
        "<tr><th colspan=\"1\" rowspan=\"1\" colwidth=\"300\"><p>Product</p></th><th colspan=\"2\" rowspan=\"1\" colwidth=\"150,150\"><p>Both</p></th></tr>",
        "<tr><td colspan=\"1\" rowspan=\"2\" colwidth=\"300\"><p>Two rows</p></td><td colwidth=\"150\"><p style=\"text-align: right;\">$1</p></td><td colwidth=\"150\"><p>x</p></td></tr>",
        "<tr><td colwidth=\"150\"><p style=\"text-align: center;\">Nil</p></td><td colwidth=\"150\"><p>y</p></td></tr></tbody></table>",
        "<div data-image-align=\"center\" style=\"text-align: center;\"><img src=\"https://store.example/logo.png?token=t\" alt=\"Logo\" width=\"200\" height=\"80\"></div>",
        "<div data-image-align=\"right\" style=\"text-align: right;\"><img src=\"img-7\" alt=\"Wide\" width=\"4000\" height=\"100\"></div>",
        "<div data-page-break=\"\" class=\"rich-text-page-break not-prose\"></div><h2>After</h2>",
    );
    let options = MarkdownOptions {
        figure_captions: false,
        images: [
            (
                "https://store.example/logo.png?token=t".to_string(),
                png_150dpi(),
            ),
            ("img-7".to_string(), png_150dpi()),
        ]
        .into(),
        ..MarkdownOptions::default()
    };
    let out = export_html("21-editor-html", html, &options);
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
    let body = out.body();
    assert!(body.contains("<w:color w:val=\"DC2626\"/>"), "{body}");
    assert!(body.contains(
        "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>"
    ));
    assert!(body.contains("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"FEF08A\"/>"));
    assert!(body.contains("<w:highlight w:val=\"yellow\"/>"));
    for jc in ["center", "right", "both"] {
        assert!(body.contains(&format!("<w:jc w:val=\"{jc}\"/>")), "{jc}");
    }
    let paragraphs = out.paragraphs();
    assert!(
        paragraphs
            .iter()
            .any(|(style, text)| style == "Heading 2" && text == "Centred heading")
    );
    assert!(
        paragraphs.iter().any(|(_, text)| text.is_empty()),
        "the empty paragraph stays"
    );
    let width: i64 = {
        let start = body.find("<w:tblW w:type=\"dxa\" w:w=\"").unwrap() + 26;
        body[start..start + body[start..].find('"').unwrap()]
            .parse()
            .unwrap()
    };
    let grid: Vec<i64> = body
        .match_indices("<w:gridCol w:w=\"")
        .map(|(at, m)| {
            let rest = &body[at + m.len()..];
            rest[..rest.find('"').unwrap()].parse().unwrap()
        })
        .collect();
    assert_eq!(grid.iter().sum::<i64>(), width);
    assert_eq!(grid[0], width / 2);
    assert!((grid[1] - grid[2]).abs() <= 1, "{grid:?}");
    assert_eq!(count(&body, "<w:gridSpan w:val=\"2\"/>"), 1);
    assert_eq!(count(&body, "<w:vMerge w:val=\"restart\"/>"), 1);
    assert_eq!(count(&body, "<w:vMerge/>"), 1);
    assert_eq!(count(&body, "<w:tblHeader/>"), 1);
    assert!(body.contains("<wp:extent cx=\"1905000\" cy=\"762000\"/>"));
    let capped = width * 635;
    assert!(
        body.contains(&format!("<wp:extent cx=\"{capped}\"")),
        "capped at {capped}"
    );
    assert_eq!(count(&body, "descr=\"Logo\""), 1);
    assert!(body.contains("<w:br w:type=\"page\"/>"));
    assert_eq!(count(&body, RULE), 1, "{body}");
    assert!(!body.contains("CaptionedFigure\"/><w:jc w:val=\"center\"/></w:pPr><w:r><w:t"));
    let out = export_html(
        "21-editor-html-dropped",
        "<p style=\"line-height: 2\"><span style=\"letter-spacing: 1px\">x</span></p>",
        &MarkdownOptions::default(),
    );
    assert_eq!(
        out.warning_codes(),
        ["html_style_dropped", "html_style_dropped"]
    );
    let out = export_html(
        "21-editor-html-nested",
        "<ul><li><p>a</p><ul style=\"text-align: center\"><li><p>b</p></li></ul></li></ul>",
        &MarkdownOptions::default(),
    );
    let paragraphs = out.paragraphs();
    assert_eq!(
        paragraphs[1],
        ("List Bullet 2".to_string(), "b".to_string())
    );
    assert!(out.body().contains("<w:jc w:val=\"center\"/>"));
}

#[test]
fn inspection_reports_what_a_conversion_takes() {
    let doc = markdown_reference();
    let options = MarkdownOptions {
        page_numbers: true,
        ..MarkdownOptions::default()
    };
    let inspection = docrs::markdown::inspect(&doc, &options).unwrap();
    let section = &inspection["section"];
    assert_eq!(section["used"], "last");
    assert_eq!(section["page"]["orientation"], "portrait");
    let width = section["page"]["width"].as_i64().unwrap();
    assert!(section["text_width"].as_i64().unwrap() < width);
    assert!(
        section["headers_footers"]["header"]["default"].is_object(),
        "{section}"
    );
    assert_eq!(inspection["page_numbers"], "template_footer_kept");
    assert_eq!(inspection["toc_title"], "Contents");
    assert_eq!(inspection["roles"]["heading1"]["name"], "Heading 1");
    let before = doc.patch_bytes().unwrap().0;
    assert_eq!(before, markdown_reference().patch_bytes().unwrap().0);
    let blank = docrs::Document::new();
    let inspection = docrs::markdown::inspect(&blank, &MarkdownOptions::default()).unwrap();
    let problems = inspection["problems"].as_array().unwrap();
    assert!(
        problems.iter().any(|p| p["code"] == "style_added"),
        "{problems:?}"
    );
    let settings =
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
    let bytes = support::package_with_settings(support::DOCUMENT_XML, settings);
    let doc = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let inspection = docrs::markdown::inspect(&doc, &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["compatibility"]["mode"], 12, "{inspection}");
    let problems = inspection["problems"].as_array().unwrap();
    assert!(
        problems
            .iter()
            .any(|p| p["code"] == "old_compatibility_mode"),
        "{problems:?}"
    );
}

fn html_converted() -> Document {
    Document::open_path(
        repo_root().join("tests/fixtures/markdown/html-converted-template.docx"),
        &Limits::default(),
    )
    .expect("the HTML-converted template opens")
}

const ADVICE_HTML: &str = "<h1>Advice</h1><p>Intro.</p>\
    <ul><li><p>One</p><ul><li><p>One a</p></li></ul></li><li><p>Two</p></li></ul>\
    <p><strong>Lead-in after the list</strong></p>\
    <table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr><tr><td>3</td><td>4</td></tr></table>\
    <p>After the table.</p><h2>Part</h2><p>Text.</p>\
    <ol><li><p>First step</p></li><li><p>Second step</p></li></ol><p>After the steps.</p>";

const ADVICE_NOW: i64 = 1_760_000_000;

fn advice_export(name: &str) -> Export {
    advice_export_from(name, html_converted())
}

fn advice_export_from(name: &str, doc: Document) -> Export {
    let options = MarkdownOptions {
        toc: Some(true),
        page_numbers: true,
        now: Some(docrs::clock::Timestamp::from_unix(ADVICE_NOW)),
        ..MarkdownOptions::default()
    };
    export_html_with(name, doc, ADVICE_HTML, &options)
}

fn style_of(out: &Export, id: &str) -> String {
    style_xml(&out.part("word/styles.xml"), id).to_string()
}

#[test]
fn template_sample_media_comments_and_custom_xml_do_not_ship() {
    let out = advice_export("30-sample-parts");
    let names: Vec<&str> = out.doc.package().parts().map(|p| p.name()).collect();
    for gone in [
        "word/media/image1.png",
        "word/media/image2.png",
        "word/media/image3.png",
        "word/comments.xml",
        "customXml/item1.xml",
        "customXml/itemProps1.xml",
    ] {
        assert!(!names.contains(&gone), "{gone} shipped");
        assert!(out.report.removed_parts.iter().any(|p| p == gone), "{gone}");
    }
    assert!(names.contains(&"word/footer1.xml"));
    assert!(names.contains(&"word/media/logo.png"));
    let rels = out.part("word/_rels/document.xml.rels");
    assert!(
        !rels.contains("media/image") && !rels.contains("comments") && !rels.contains("customXml")
    );
    assert!(!out.part("[Content_Types].xml").contains("comments"));
    for name in &names {
        if name.ends_with(".xml") {
            let xml = out.part(name);
            for sample in [
                "Example Client",
                "Sample review note",
                "Unstyled sample text",
            ] {
                assert!(!xml.contains(sample), "{sample} in {name}");
            }
        }
    }
}

#[test]
fn list_items_never_take_the_sample_body_style() {
    let out = advice_export("31-list-style");
    let paragraphs = out.paragraphs();
    let items: Vec<&(String, String)> = paragraphs
        .iter()
        .filter(|(_, t)| t == "One" || t == "Two")
        .collect();
    assert_eq!(items.len(), 2);
    for (style, _) in items {
        assert_eq!(style, "List Paragraph");
    }
    assert!(
        out.paragraphs()
            .iter()
            .all(|(style, _)| style != "Normal (Web)")
    );
}

#[test]
fn table_look_comes_from_typical_body_cells_with_row_lines() {
    let out = advice_export("32-table-look");
    let table = style_of(&out, "Table");
    assert!(!table.contains("<w:rPr>"), "{table}");
    assert!(
        table.contains("<w:insideH w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"D0D0D0\"/>"),
        "{table}"
    );
    assert!(
        table.contains("<w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"D0D0D0\"/>")
    );
    let whole_tcpr =
        &table[table.find("</w:tblPr>").unwrap()..table.find("<w:tblStylePr").unwrap()];
    assert!(!whole_tcpr.contains("tcBorders"), "{table}");
    assert!(table.contains("<w:tblCellMar><w:top w:w=\"100\""));
    assert!(table.contains("w:fill=\"40C7F2\""));
    assert_eq!(out.report.styles["table_contents"].name, "Table Contents");
    let contents = style_of(&out, "TableContents");
    assert!(
        contents.contains("<w:basedOn w:val=\"NormalWeb\"/>")
            && contents.contains("w:ascii=\"Arial\"")
            && contents.contains("<w:color w:val=\"000000\"/>")
            && contents.contains("<w:sz w:val=\"20\"/>"),
        "{contents}"
    );
    assert!(
        !contents.contains("<w:b/>") && !contents.contains("FAA436"),
        "{contents}"
    );
    assert!(style_rpr(&out, "NormalWeb").contains("Times New Roman"));
    let heading = style_of(&out, "TableHeading");
    assert!(
        heading.contains("<w:basedOn w:val=\"NormalWeb\"/>")
            && heading.contains("<w:b/>")
            && heading.contains("<w:color w:val=\"FFFFFF\"/>"),
        "{heading}"
    );
    let (header, body) = header_row(&out);
    assert_eq!(
        count(&header, "<w:pStyle w:val=\"TableHeading\"/>"),
        2,
        "{header}"
    );
    assert_eq!(count(&body, "<w:pStyle w:val=\"TableContents\"/>"), 4);
    assert!(!body.contains("<w:pStyle w:val=\"NormalWeb\"/>"));
    let inspection = inspect_default(&html_converted());
    let cells = &inspection["lifted"]["table"];
    assert_eq!(cells["cell_styles"]["body"], "NormalWeb");
    assert_eq!(cells["cell_text"]["header"]["color"], "FFFFFF");
    assert_eq!(cells["cell_text"]["body"]["bold"], serde_json::Value::Null);
}

#[test]
fn headings_take_the_look_the_template_shows() {
    let out = advice_export("33-heading-look");
    let h1 = style_of(&out, "Heading1");
    assert!(
        h1.contains("w:ascii=\"Arial\"")
            && h1.contains("<w:b w:val=\"0\"/>")
            && h1.contains("<w:color w:val=\"000000\"/>"),
        "{h1}"
    );
    assert!(!h1.contains("w:ascii=\"Times New Roman\""));
    let h2 = style_of(&out, "Heading2");
    assert!(
        h2.contains("<w:color w:val=\"FAA436\"/>") && h2.contains("<w:sz w:val=\"24\"/>"),
        "{h2}"
    );
    assert!(!out.body().contains("<w:pStyle w:val=\"Heading2\"/></w:pPr><w:bookmarkStart w:id=\"2\" w:name=\"part\"/><w:r><w:rPr>"));
    let inspection =
        docrs::markdown::inspect(&html_converted(), &MarkdownOptions::default()).unwrap();
    assert_eq!(
        inspection["lifted"]["headings"]["heading_2"]["color"],
        "FAA436"
    );
    assert_eq!(inspection["lifted"]["headings"]["heading_1"]["bold"], false);
    assert_eq!(
        inspection["lifted"]["headings"]["heading_2"]["bold"],
        serde_json::Value::Null
    );
    assert_eq!(inspection["lifted"]["body"]["font"], "Arial");
}

#[test]
fn a_paragraph_after_a_table_gets_space_above() {
    let out = advice_export("34-space-after-table");
    let body = out.body();
    let after = &body[body.find("</w:tbl>").unwrap()..];
    let next = &after[..after.find("</w:p>").unwrap()];
    assert!(next.contains("<w:spacing w:before="), "{next}");
    assert!(next.contains("After the table."));
}

#[test]
fn the_space_above_a_paragraph_after_a_table_is_normal_s_without_w_default() {
    let template = synthetic(Synthetic {
        normal: Some(
            "<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/>\
             <w:pPr><w:spacing w:after=\"240\"/></w:pPr></w:style>",
        ),
        ..Synthetic::default()
    });
    let out = export_with(
        "normal-without-default",
        &format!("{TABLE_MARKDOWN}\nAfter the table.\n"),
        Some(template),
        &MarkdownOptions::default(),
    );
    let body = out.body();
    let after = &body[body.find("</w:tbl>").unwrap()..];
    let next = &after[..after.find("</w:p>").unwrap()];
    assert!(next.contains("<w:spacing w:before=\"240\""), "{next}");
}

const NORMAL_WITHOUT_DEFAULT: &str = "<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/>\
     <w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/></w:rPr></w:style>";

#[test]
fn styles_a_conversion_adds_are_based_on_normal_without_w_default() {
    let template = synthetic(Synthetic {
        normal: Some(NORMAL_WITHOUT_DEFAULT),
        ..Synthetic::default()
    });
    let out = export_with(
        "normal-without-default-base",
        "# Title\n\nText.\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    let h1 = style_of(&out, "Heading1");
    assert!(h1.contains("<w:basedOn w:val=\"Normal\"/>"), "{h1}");
}

#[test]
fn sample_text_in_normal_without_w_default_is_the_unstyled_body() {
    let template = synthetic(Synthetic {
        normal: Some(NORMAL_WITHOUT_DEFAULT),
        body: "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/></w:rPr>\
               <w:t>Sample body text in the template, long enough to count as prose.</w:t></w:r></w:p>",
        ..Synthetic::default()
    });
    assert_eq!(
        inspect_default(&template)["lifted"]["body"]["font"],
        "Arial"
    );
}

#[test]
fn a_missing_toc_heading_follows_heading_1() {
    let out = advice_export("35-toc-heading");
    let toc = style_of(&out, "TOCHeading");
    assert!(toc.contains("<w:basedOn w:val=\"Heading1\"/>"), "{toc}");
    assert!(!toc.contains("2F5496"));
    assert!(toc.contains("<w:outlineLvl w:val=\"9\"/>"));
}

fn html_converted_with_footer_field(field: &str) -> Document {
    let bytes =
        std::fs::read(repo_root().join("tests/fixtures/markdown/html-converted-template.docx"))
            .unwrap();
    let contents = docrs::package::zip_read::read_archive(&bytes, &Limits::default()).unwrap();
    let members: Vec<(String, Vec<u8>)> = contents
        .members
        .into_iter()
        .map(|member| {
            let data = if member.name == "word/footer1.xml" {
                String::from_utf8(member.data)
                    .unwrap()
                    .replace(
                        "<w:instrText xml:space=\"preserve\"> DOCPROPERTY </w:instrText></w:r><w:r>\
                         <w:instrText xml:space=\"preserve\">\"PracticeName\" \\* MERGEFORMAT </w:instrText>",
                        &format!("<w:instrText xml:space=\"preserve\">{field}</w:instrText>"),
                    )
                    .into_bytes()
            } else {
                member.data
            };
            (member.name, data)
        })
        .collect();
    let bytes = docrs::package::zip_write::write_archive(
        members.iter().map(|(n, d)| (n.as_str(), d.as_slice())),
        &Limits::default(),
    )
    .unwrap();
    Document::open_bytes(&bytes, &Limits::default()).unwrap()
}

#[test]
fn template_document_properties_do_not_ship() {
    let out = advice_export("36-doc-props");
    let core = out.part("docProps/core.xml");
    for gone in [
        "Example Adviser",
        "Example Editor",
        "Sample advice",
        "Example subject",
        "example keywords",
        "Example description",
        "Example category",
        "lastPrinted",
        "contentStatus",
    ] {
        assert!(!core.contains(gone), "{gone} in {core}");
    }
    assert!(core.contains("<dc:language>en-AU</dc:language>"));
    let now = docrs::clock::Timestamp::from_unix(ADVICE_NOW).to_xml();
    assert!(
        core.contains(&format!("W3CDTF\">{now}</dcterms:created>")),
        "{core}"
    );
    assert!(
        core.contains(&format!("W3CDTF\">{now}</dcterms:modified>")),
        "{core}"
    );
    assert!(core.contains("<cp:revision>1</cp:revision>"));
    let app = out.part("docProps/app.xml");
    for gone in [
        "<Pages>",
        "<Words>",
        "<Characters>",
        "<CharactersWithSpaces>",
        "<Lines>",
        "<Paragraphs>",
        "<TotalTime>",
        "Example Manager",
        "Sample advice",
    ] {
        assert!(!app.contains(gone), "{gone} in {app}");
    }
    for kept in [
        "<Company>Example Practice</Company>",
        "<Template>Normal.dotm</Template>",
        "<Application>Microsoft Office Word</Application>",
    ] {
        assert!(app.contains(kept), "{kept}");
    }
    let custom = out.part("docProps/custom.xml");
    assert!(custom.contains("name=\"PracticeName\""));
    assert!(!custom.contains("ContentTypeId") && !custom.contains("ClientRef"));
    for cleared in [
        "core:creator",
        "core:lastModifiedBy",
        "core:title",
        "app:Pages",
        "app:Manager",
        "app:TitlesOfParts",
        "custom:ContentTypeId",
        "custom:ClientRef",
    ] {
        assert!(
            out.report.cleared_properties.iter().any(|p| p == cleared),
            "{cleared}: {:?}",
            out.report.cleared_properties
        );
    }
    assert!(
        !out.report
            .cleared_properties
            .iter()
            .any(|p| p == "custom:PracticeName")
    );
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
}

#[test]
fn custom_properties_nothing_reads_leave_with_their_part() {
    let out = advice_export_from(
        "37-custom-props",
        html_converted_with_footer_field(" AUTHOR "),
    );
    let names: Vec<&str> = out.doc.package().parts().map(|p| p.name()).collect();
    assert!(!names.contains(&"docProps/custom.xml"));
    assert!(
        out.report
            .removed_parts
            .iter()
            .any(|p| p == "docProps/custom.xml")
    );
    assert!(!out.part("_rels/.rels").contains("custom-properties"));
    assert!(!out.part("[Content_Types].xml").contains("custom.xml"));
    let codes: Vec<&str> = out.report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["template_property_cleared"]);
}

#[test]
fn a_paragraph_after_a_list_gets_space_above() {
    let out = advice_export("38-space-after-list");
    let body = out.body();
    let paragraph = |text: &str| {
        let end = body.find(text).unwrap();
        let start = body[..end].rfind("<w:p>").unwrap();
        body[start..end].to_string()
    };
    let lead_in = paragraph("Lead-in after the list");
    assert!(lead_in.contains("<w:spacing w:before="), "{lead_in}");
    assert!(paragraph("After the steps.").contains("<w:spacing w:before="));
    assert!(!paragraph(">Two<").contains("w:before="));
}

#[test]
fn added_toc_levels_follow_toc_1() {
    let out = advice_export("39-toc-levels");
    assert!(!out.report.created_styles.iter().any(|s| s == "TOC 1"));
    let toc2 = style_of(&out, "TOC2");
    assert!(toc2.contains("<w:basedOn w:val=\"TOC1\"/>"), "{toc2}");
    assert!(toc2.contains("<w:ind w:left=\"220\"/>"), "{toc2}");
    assert!(!toc2.contains("<w:rPr>"), "{toc2}");
}

#[test]
fn unicode_text_survives() {
    let text = "Ünïcödé — 漢字かな — עברית — 🎉👩‍👩‍👧 — e\u{301}";
    let out = export("21-unicode", &format!("# {text}\n\n{text}\n"));
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0].1, text);
    assert_eq!(paragraphs[1].1, text);
}

#[test]
fn smart_punctuation_is_optional() {
    let options = MarkdownOptions {
        smart_punctuation: true,
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "22-smart",
        "\"Quotes\" -- and --- dots...\n",
        Some(markdown_reference()),
        &options,
    );
    assert_eq!(
        out.paragraphs()[0].1,
        "\u{201c}Quotes\u{201d} \u{2013} and \u{2014} dots\u{2026}"
    );
}

#[test]
fn reference_styles_and_layout_are_used_unchanged() {
    let reference_doc = markdown_reference();
    let reference_styles = String::from_utf8(docrs::xml::serialize(
        reference_doc.package().xml("word/styles.xml").unwrap(),
    ))
    .unwrap();
    let out = export(
        "23-reference",
        "# Heading\n\nText with `code` and [a link](https://example.com).\n",
    );
    assert!(out.report.created_styles.is_empty());
    assert_eq!(out.part("word/styles.xml"), reference_styles);
    let body = out.body();
    assert!(body.contains("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>"));
    assert!(body.contains("<w:headerReference "));
    assert!(body.contains("<w:footerReference "));
    assert!(!body.contains("Document Title"));
    let changed: Vec<&str> = out
        .report
        .changed_parts
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(
        changed,
        [
            "[Content_Types].xml",
            "_rels/.rels",
            "docProps/app.xml",
            "docProps/core.xml",
            "word/_rels/document.xml.rels",
            "word/document.xml",
            "word/footnotes.xml"
        ]
    );
    assert_eq!(
        out.report.removed_parts,
        [
            "customXml/_rels/item1.xml.rels",
            "customXml/item1.xml",
            "customXml/itemProps1.xml",
            "docProps/thumbnail.jpeg",
            "word/media/image1.png"
        ]
    );
    for kept in ["word/header1.xml", "word/footer1.xml"] {
        assert!(out.doc.package().part(kept).is_some(), "{kept}");
    }
    assert!(out.doc.package().part("docProps/thumbnail.jpeg").is_none());
    assert!(!out.part("_rels/.rels").contains("thumbnail"));
    assert!(!out.part("[Content_Types].xml").contains("itemProps1"));
    assert!(
        !out.part("word/_rels/document.xml.rels")
            .contains("customXml")
    );
}

#[test]
fn a_plain_word_template_gets_missing_styles_added() {
    let out = export_with(
        "24-blank-template",
        "# H\n\n> quote\n\n```\ncode\n```\n\nText[^n] `x`.\n\n[^n]: note\n",
        None,
        &MarkdownOptions::default(),
    );
    let created = &out.report.created_styles;
    for name in [
        "Source Code",
        "Verbatim Char",
        "Footnote Text",
        "Footnote Reference",
    ] {
        assert!(created.iter().any(|c| c == name), "{name} in {created:?}");
    }
    assert_eq!(out.report.styles["block_quote"].name, "Quote");
    assert!(!out.report.styles["block_quote"].created);
    let styles = out.part("word/styles.xml");
    assert!(styles.contains("w:name w:val=\"footnote text\""));
    assert_eq!(count(&styles, "w:styleId=\"SourceCode\""), 1);
}

#[test]
fn strict_style_policy_refuses_and_changes_nothing() {
    let mut doc = Document::new();
    let before = doc.patch_bytes().unwrap().0;
    let options = MarkdownOptions {
        style_policy: StylePolicy::Strict,
        ..MarkdownOptions::default()
    };
    let err = doc
        .insert_markdown("```\ncode\n```\n\n`x`\n", &options)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Refusal(RefusalKind::TargetNotFound));
    assert!(err.to_string().contains("code_block"), "{err}");
    assert!(err.to_string().contains("inline_code"), "{err}");
    assert_eq!(doc.patch_bytes().unwrap().0, before);
}

#[test]
fn style_map_sends_roles_to_named_styles() {
    let mut options = MarkdownOptions::default();
    options.style_map.insert(Role::Body, "Normal".into());
    options
        .style_map
        .insert(Role::FirstParagraph, "Normal".into());
    options
        .style_map
        .insert(Role::BlockQuote, "Intense Quote".into());
    let out = export_with("25-style-map", "Text.\n\n> q\n", None, &options);
    assert_eq!(
        out.paragraphs(),
        [
            ("Normal".into(), "Text.".into()),
            ("Intense Quote".into(), "q".into())
        ]
    );
    let mut options = MarkdownOptions::default();
    options
        .style_map
        .insert(Role::CodeBlock, "No Such Style".into());
    let err = convert("```\nx\n```\n", None, &options).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidArgument);
}

fn deep_level(role: Role) -> bool {
    matches!(
        role,
        Role::Heading7
            | Role::Heading8
            | Role::Heading9
            | Role::Toc4
            | Role::Toc5
            | Role::Toc6
            | Role::Toc7
            | Role::Toc8
            | Role::Toc9
    )
}

#[test]
fn starter_reference_has_every_role_style() {
    let doc = reference_document().unwrap();
    let roles = role_styles(&doc, &Default::default()).unwrap();
    let missing: Vec<&str> = roles
        .iter()
        .filter(|(role, style)| style.is_none() && !deep_level(*role))
        .map(|(role, _)| role.key())
        .collect();
    assert!(missing.is_empty(), "missing {missing:?}");
    for (role, style) in &roles {
        if let Some(style) = style
            && !deep_level(*role)
        {
            assert_eq!(style.name, role.candidates()[0], "{}", role.key());
        }
    }
}

#[test]
fn append_keeps_the_existing_body() {
    let mut base = Document::new();
    base.add_paragraph("Existing", None).unwrap();
    let options = MarkdownOptions {
        placement: Placement::Append,
        ..MarkdownOptions::default()
    };
    let out = export_with("26-append", "Added.\n", Some(base), &options);
    let texts: Vec<String> = out.paragraphs().into_iter().map(|(_, t)| t).collect();
    assert_eq!(texts, ["Existing", "Added."]);
}

#[test]
fn placeholder_replaces_only_the_marker_paragraph() {
    let mut base = Document::new();
    base.add_paragraph("Cover", Some("Title")).unwrap();
    base.add_paragraph("{{content}}", None).unwrap();
    base.add_paragraph("Signature", None).unwrap();
    let options = MarkdownOptions {
        placement: Placement::Placeholder("{{content}}".into()),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "27-placeholder",
        "# Middle\n\nBody.\n",
        Some(base),
        &options,
    );
    let texts: Vec<String> = out.paragraphs().into_iter().map(|(_, t)| t).collect();
    assert_eq!(texts, ["Cover", "Middle", "Body.", "Signature"]);
}

#[test]
fn placeholder_problems_refuse_without_changes() {
    for (body, expected) in [
        (vec!["no marker here"], RefusalKind::TargetNotFound),
        (
            vec!["{{content}}", "{{content}}"],
            RefusalKind::AmbiguousTarget,
        ),
    ] {
        let mut doc = Document::new();
        for text in body {
            doc.add_paragraph(text, None).unwrap();
        }
        let before = doc.patch_bytes().unwrap().0;
        let options = MarkdownOptions {
            placement: Placement::Placeholder("{{content}}".into()),
            ..MarkdownOptions::default()
        };
        let err = doc.insert_markdown("x", &options).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Refusal(expected));
        assert_eq!(doc.patch_bytes().unwrap().0, before);
    }
}

#[test]
fn strict_mode_refuses_on_any_loss_and_changes_nothing() {
    let mut doc = markdown_reference();
    let before = doc.patch_bytes().unwrap().0;
    let options = MarkdownOptions {
        strict: true,
        ..MarkdownOptions::default()
    };
    let err = doc
        .insert_markdown("Text ![x](missing.png)\n", &options)
        .unwrap_err();
    assert_eq!(
        err.kind(),
        ErrorKind::Refusal(RefusalKind::UnsupportedStructure)
    );
    assert!(err.to_string().contains("missing.png"));
    assert_eq!(doc.patch_bytes().unwrap().0, before);
}

#[test]
fn protected_references_need_acknowledgment() {
    let mut doc = Document::new();
    doc.set_protection("readOnly").unwrap();
    let before = doc.patch_bytes().unwrap().0;
    let err = doc
        .insert_markdown("x", &MarkdownOptions::default())
        .unwrap_err();
    assert_eq!(
        err.kind(),
        ErrorKind::Refusal(RefusalKind::DocumentProtected)
    );
    assert_eq!(doc.patch_bytes().unwrap().0, before);
    doc.acknowledge_protection().unwrap();
    doc.insert_markdown("x", &MarkdownOptions::default())
        .unwrap();
    assert!(doc.protection_status().unwrap().enforced);
}

#[test]
fn conversions_are_deterministic() {
    let markdown =
        std::fs::read_to_string(repo_root().join("examples/markdown/showcase.md")).unwrap();
    let options = MarkdownOptions {
        resource_dir: Some(repo_root().join("examples/markdown")),
        now: Some(docrs::clock::Timestamp::from_unix(1_700_000_000)),
        ..MarkdownOptions::default()
    };
    let first = export_with(
        "28-showcase",
        &markdown,
        Some(markdown_reference()),
        &options,
    );
    let second = export_with(
        "28-showcase-again",
        &markdown,
        Some(markdown_reference()),
        &options,
    );
    assert_eq!(first.bytes, second.bytes);
    assert!(
        first.report.warnings.is_empty(),
        "{:?}",
        first.report.warnings
    );
    let c = &first.report.counts;
    assert_eq!((c.tables, c.images, c.footnotes), (2, 3, 2));
}

#[test]
fn empty_markdown_leaves_a_valid_empty_body() {
    let out = export("29-empty", "");
    assert_eq!(out.paragraphs(), [("Normal".into(), String::new())]);
}

fn fixture(name: &str) -> PathBuf {
    repo_root()
        .join("tests/fixtures/markdown/templates")
        .join(name)
}

fn fixture_template(name: &str) -> Document {
    Document::open_path(fixture(name), &Limits::default()).unwrap()
}

#[test]
fn branded_list_templates_keep_their_numbering() {
    let markdown = std::fs::read_to_string(fixture("list-shapes.md")).unwrap();
    let out = export_with(
        "30-list-style-template",
        &markdown,
        Some(fixture_template("list-style-template.docx")),
        &MarkdownOptions::default(),
    );
    assert!(out.report.warnings.is_empty(), "{:?}", out.report.warnings);
    assert_eq!(out.report.styles["list_bullet"].name, "List Bullet");
    assert_eq!(out.report.styles["list_number"].name, "List Number");
    let body = out.body();
    assert!(body.contains("<w:numId w:val=\"6\"/>"));
    assert!(
        body.contains("<w:ind w:left=\"1136\" w:hanging=\"284\"/>"),
        "{body}"
    );
    assert!(
        !out.part("word/numbering.xml")
            .contains("<w:numId w:val=\"6\"/><w:ilvl w:val=\"3\"/>")
    );
    let table = &out.doc.tables().unwrap()[0];
    assert_eq!(
        table.cell(&out.doc, 1, 1).unwrap().text(&out.doc).unwrap(),
        "Confirm the closing balance\nConfirm the insurance cover"
    );
}

#[test]
fn messy_editor_markdown_converts_without_loss() {
    let markdown = std::fs::read_to_string(fixture("record-of-advice.md")).unwrap();
    for template in [
        "docx-template-missing-pandoc-styles.normalised.docx",
        "list-style-template.docx",
        "existing-template.docx",
    ] {
        let out = export_with(
            &format!("31-record-of-advice-{}", template.trim_end_matches(".docx")),
            &markdown,
            Some(fixture_template(template)),
            &MarkdownOptions::default(),
        );
        assert!(
            out.report.warnings.is_empty(),
            "{template}: {:?}",
            out.report.warnings
        );
        assert!(out.report.counts.tables >= 4, "{template}");
        assert!(
            out.paragraphs().iter().any(|(_, text)| text.is_empty()),
            "{template}"
        );
    }
}

#[test]
fn templates_with_stray_directory_data_are_refused_like_upstream() {
    let err = Document::open_path(
        fixture("docx-template-missing-pandoc-styles.docx"),
        &Limits::default(),
    )
    .unwrap_err();
    assert_eq!(
        err.kind(),
        ErrorKind::Refusal(RefusalKind::MalformedPackage)
    );
}

fn v2(name: &str) -> Document {
    fixture_template(&format!("v2/{name}.docx"))
}

#[test]
fn branding_shown_only_in_sample_content_is_lifted() {
    let markdown = "# Heading\n\nBody text.\n\n- one\n- two\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
    let out = export_with(
        "32-v2-outline-level-headings",
        markdown,
        Some(v2("outline-level-headings")),
        &MarkdownOptions::default(),
    );
    let styles = out.part("word/styles.xml");
    let heading = &styles[styles.find("w:styleId=\"Heading1\"").unwrap()..];
    let heading = &heading[..heading.find("</w:style>").unwrap()];
    assert!(heading.contains("<w:outlineLvl w:val=\"0\"/>"), "{heading}");
    assert!(
        !heading.contains("2F5496"),
        "lifted, not the converter's default: {heading}"
    );
    let out = export_with(
        "33-v2-direct-formatted-table",
        markdown,
        Some(v2("direct-formatted-table")),
        &MarkdownOptions::default(),
    );
    let styles = out.part("word/styles.xml");
    let table = &styles[styles.find("w:styleId=\"Table\"").unwrap()..];
    let table = &table[..table.find("</w:style>").unwrap()];
    assert!(
        table.contains("<w:tblBorders>") && table.contains("firstRow"),
        "{table}"
    );
    let out = export_with(
        "34-v2-builtin-table-style-only",
        markdown,
        Some(v2("builtin-table-style-only")),
        &MarkdownOptions::default(),
    );
    assert_ne!(out.report.styles["table"].name, "Table");
    assert!(!out.report.styles["table"].created);
    let out = export_with(
        "35-v2-direct-run-formatting",
        markdown,
        Some(v2("direct-run-formatting")),
        &MarkdownOptions::default(),
    );
    assert!(out.report.created_styles.iter().any(|s| s == "Body Text"));
    let styles = out.part("word/styles.xml");
    let body_text = &styles[styles.find("w:styleId=\"BodyText\"").unwrap()..];
    assert!(body_text[..body_text.find("</w:style>").unwrap()].contains("Arial"));
    let out = export_with(
        "36-v2-list-paragraph-bullets",
        markdown,
        Some(v2("list-paragraph-bullets")),
        &MarkdownOptions::default(),
    );
    assert!(out.report.styles.contains_key("list_bullet"));
    let out = export_with(
        "37-v2-paragraph-style",
        markdown,
        Some(v2("paragraph-style")),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.styles["heading1"].name, "Section Heading");
    assert_eq!(out.report.styles["body"].name, "Paragraph");
}

#[test]
fn every_v2_template_converts_cleanly() {
    let markdown = std::fs::read_to_string(fixture("record-of-advice.md")).unwrap();
    let dir = fixture("v2");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".docx"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 20);
    for name in names {
        let stem = name.trim_end_matches(".docx");
        let options = MarkdownOptions {
            toc: Some(true),
            page_numbers: true,
            ..MarkdownOptions::default()
        };
        let out = export_with(
            &format!("38-v2-{stem}"),
            &markdown,
            Some(v2(stem)),
            &options,
        );
        assert!(
            out.report.warnings.is_empty(),
            "{stem}: {:?}",
            out.report.warnings
        );
        let body = out.body();
        assert!(!body.contains("<w:tblW w:type=\"auto\""), "{stem}");
        assert!(
            !out.part("word/settings.xml").contains("updateFields"),
            "{stem}"
        );
        assert!(out.part("word/settings.xml").contains("compat"), "{stem}");
    }
}

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[derive(Default)]
struct Synthetic<'a> {
    ppr_default: &'a str,
    rpr_default: &'a str,
    font_scheme: Option<&'a str>,
    styles: &'a str,
    body: &'a str,
    numbering: &'a str,
    cover_height: Option<i64>,
    footer: Option<&'a str>,
    footnotes: Option<&'a str>,
    normal: Option<&'a str>,
    background: &'a str,
}

fn synthetic(template: Synthetic<'_>) -> Document {
    let ct = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Default Extension=\"png\" ContentType=\"image/png\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\
        <Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
        <Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
        <Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>\
        <Override PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\"/>\
        <Override PartName=\"/word/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>\
        </Types>";
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";
    let rel = |id: &str, kind: &str, target: &str| {
        format!(
            "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" Target=\"{target}\"/>"
        )
    };
    let mut doc_rels = rel("rId1", "styles", "styles.xml")
        + &rel("rId2", "numbering", "numbering.xml")
        + &rel("rId3", "settings", "settings.xml");
    let mut section = String::new();
    let mut members: Vec<(String, Vec<u8>)> = Vec::new();
    let story = |root: &str, inner: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:{root} xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">{inner}</w:{root}>"
        )
        .into_bytes()
    };
    let picture_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
        rel("rIdImage", "image", "media/cover.png")
    )
    .into_bytes();
    if let Some(height) = template.cover_height {
        doc_rels += &rel("rId4", "header", "header1.xml");
        section += "<w:headerReference w:type=\"first\" r:id=\"rId4\"/>";
        let cover = picture(5_000_000, height, false);
        members.push(("word/header1.xml".into(), story("hdr", &cover)));
        members.push(("word/_rels/header1.xml.rels".into(), picture_rels.clone()));
    }
    if let Some(footer) = template.footer {
        doc_rels += &rel("rId5", "footer", "footer1.xml");
        section += "<w:footerReference w:type=\"default\" r:id=\"rId5\"/>";
        members.push(("word/footer1.xml".into(), story("ftr", footer)));
        members.push(("word/_rels/footer1.xml.rels".into(), picture_rels.clone()));
    }
    if let Some(footnotes) = template.footnotes {
        doc_rels += &rel("rId7", "footnotes", "footnotes.xml");
        members.push(("word/footnotes.xml".into(), story("footnotes", footnotes)));
    }
    if template.cover_height.is_some() || template.footer.is_some() {
        members.push(("word/media/cover.png".into(), png_150dpi()));
    }
    if let Some(fonts) = template.font_scheme {
        doc_rels += &rel("rId6", "theme", "theme/theme1.xml");
        let theme = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Office Theme\">\
             <a:themeElements>{fonts}</a:themeElements></a:theme>"
        );
        members.push(("word/theme/theme1.xml".into(), theme.into_bytes()));
    }
    let rpr_default = if template.rpr_default.is_empty() {
        String::new()
    } else {
        format!(
            "<w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault>",
            template.rpr_default
        )
    };
    let title_pg = if template.cover_height.is_some() {
        "<w:titlePg/>"
    } else {
        ""
    };
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\">{}<w:body>{}\
         <w:sectPr>{section}<w:pgSz w:w=\"12240\" w:h=\"15840\"/>\
         <w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>\
         {title_pg}</w:sectPr></w:body></w:document>",
        template.background, template.body
    );
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:styles xmlns:w=\"{W_NS}\">\
         <w:docDefaults>{rpr_default}<w:pPrDefault><w:pPr>{}</w:pPr></w:pPrDefault></w:docDefaults>\
         {}\
         <w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/>\
         <w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
         {}</w:styles>",
        template.ppr_default,
        template.normal.unwrap_or(
            "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>"
        ),
        template.styles
    );
    let numbering = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:numbering xmlns:w=\"{W_NS}\">{}</w:numbering>",
        template.numbering
    );
    let settings = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"{W_NS}\"/>"
    );
    members.extend([
        ("[Content_Types].xml".to_string(), ct.as_bytes().to_vec()),
        ("_rels/.rels".to_string(), root_rels.as_bytes().to_vec()),
        ("word/document.xml".to_string(), document.into_bytes()),
        (
            "word/_rels/document.xml.rels".to_string(),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{doc_rels}</Relationships>"
            )
            .into_bytes(),
        ),
        ("word/styles.xml".to_string(), styles.into_bytes()),
        ("word/numbering.xml".to_string(), numbering.into_bytes()),
        ("word/settings.xml".to_string(), settings.into_bytes()),
    ]);
    let bytes = docrs::package::zip_write::write_archive(
        members.iter().map(|(n, d)| (n.as_str(), d.as_slice())),
        &Limits::default(),
    )
    .unwrap();
    Document::open_bytes(&bytes, &Limits::default()).expect("synthetic template opens")
}

fn picture(cx: i64, cy: i64, anchored: bool) -> String {
    let extent = format!("<wp:extent cx=\"{cx}\" cy=\"{cy}\"/>");
    let graphic = format!(
        "<wp:docPr id=\"1\" name=\"Picture\"/>\
         <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
         <pic:pic><pic:nvPicPr><pic:cNvPr id=\"1\" name=\"picture.png\"/><pic:cNvPicPr/></pic:nvPicPr>\
         <pic:blipFill><a:blip r:embed=\"rIdImage\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
         <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
         </a:graphicData></a:graphic>"
    );
    let drawing = if anchored {
        format!(
            "<wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" simplePos=\"0\" relativeHeight=\"1\" \
             behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/>\
             <wp:positionH relativeFrom=\"page\"><wp:posOffset>0</wp:posOffset></wp:positionH>\
             <wp:positionV relativeFrom=\"page\"><wp:posOffset>0</wp:posOffset></wp:positionV>\
             {extent}<wp:wrapNone/>{graphic}</wp:anchor>"
        )
    } else {
        format!(
            "<wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">{extent}{graphic}</wp:inline>"
        )
    };
    format!("<w:p><w:r><w:drawing>{drawing}</w:drawing></w:r></w:p>")
}

fn style_xml<'a>(styles: &'a str, id: &str) -> &'a str {
    let start = styles
        .find(&format!("w:styleId=\"{id}\""))
        .unwrap_or_else(|| panic!("no style {id}"));
    let rest = &styles[start..];
    &rest[..rest.find("</w:style>").unwrap()]
}

fn row(cells: &[&str], tc_pr: &str, r_pr: &str) -> String {
    let mut xml = String::from("<w:tr>");
    for cell in cells {
        xml.push_str(&format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/>{tc_pr}</w:tcPr>\
             <w:p><w:r><w:rPr>{r_pr}</w:rPr><w:t>{cell}</w:t></w:r></w:p></w:tc>"
        ));
    }
    xml.push_str("</w:tr>");
    xml
}

fn sample_table(style: Option<&str>, rows: &[String]) -> String {
    let style = style
        .map(|s| format!("<w:tblStyle w:val=\"{s}\"/>"))
        .unwrap_or_default();
    format!(
        "<w:tbl><w:tblPr>{style}<w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>{}</w:tbl>",
        rows.concat()
    )
}

const EMPTY_TABLE_STYLE: &str = "<w:style w:type=\"table\" w:customStyle=\"1\" w:styleId=\"Table\"><w:name w:val=\"Table\"/>\
    <w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/></w:tblPr>\
    <w:tblStylePr w:type=\"firstRow\"><w:tblPr/><w:tcPr><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>";

const TABLE_GRID: &str = "<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/>\
    <w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>\
    <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>\
    <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/></w:tblBorders></w:tblPr></w:style>";

const GREY_BODY_TEXT: &str = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/><w:basedOn w:val=\"Normal\"/>\
    <w:rPr><w:color w:val=\"595959\"/></w:rPr></w:style>";

const TABLE_MARKDOWN: &str = "| Client | Age |\n|---|---|\n| Jane | 57 |\n| John | 60 |\n";

const CENTRED: &str = "<w:vAlign w:val=\"center\"/>";

fn lifted_table(name: &str, rows: &[String]) -> String {
    let template = synthetic(Synthetic {
        body: &sample_table(None, rows),
        ..Synthetic::default()
    });
    let out = export_with(
        name,
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    let table = &out.report.styles["table"];
    assert!(table.created, "{}", table.name);
    style_xml(
        &out.part("word/styles.xml"),
        table.style_id.as_deref().unwrap(),
    )
    .to_string()
}

#[test]
fn header_cells_keep_their_vertical_centring() {
    let navy = "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"000080\"/>";
    let lifted = lifted_table(
        "108-header-cells-centred",
        &[
            row(&["Head", "Head"], &format!("{navy}{CENTRED}"), "<w:b/>"),
            row(&["Cell", "Cell"], "", ""),
            row(&["Cell", "Cell"], "", ""),
        ],
    );
    let (whole, first_row) = lifted.split_at(lifted.find("<w:tblStylePr").unwrap());
    assert!(!whole.contains("vAlign"), "{lifted}");
    assert!(
        first_row.contains(&format!("{navy}{CENTRED}</w:tcPr>")),
        "{lifted}"
    );
}

#[test]
fn body_cells_centred_throughout_centre_the_table() {
    let lifted = lifted_table(
        "109-body-cells-centred",
        &[
            row(&["Head", "Head"], CENTRED, ""),
            row(&["Cell", "Cell"], CENTRED, ""),
            row(&["Cell", "Cell"], CENTRED, ""),
        ],
    );
    assert!(
        lifted.contains(&format!("<w:tcPr>{CENTRED}</w:tcPr>")),
        "{lifted}"
    );
    assert!(!lifted.contains("<w:tblStylePr"), "{lifted}");
}

#[test]
fn a_hand_formatted_sample_table_beats_an_empty_table_style() {
    let rows = [
        row(
            &["Head", "Head"],
            "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"22524F\"/>",
            "<w:b/><w:color w:val=\"FFFFFF\"/>",
        ),
        row(&["Cell", "Cell"], "", ""),
    ];
    let template = synthetic(Synthetic {
        styles: &format!("{EMPTY_TABLE_STYLE}{TABLE_GRID}{GREY_BODY_TEXT}"),
        body: &sample_table(Some("TableGrid"), &rows),
        ..Synthetic::default()
    });
    let out = export_with(
        "41-synthetic-hand-formatted-table",
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    let table = &out.report.styles["table"];
    assert_eq!(table.name, "Template Table");
    assert!(table.created);
    let styles = out.part("word/styles.xml");
    let lifted = style_xml(&styles, table.style_id.as_deref().unwrap());
    assert!(
        lifted.contains("<w:basedOn w:val=\"TableGrid\"/>"),
        "{lifted}"
    );
    assert!(lifted.contains("w:fill=\"22524F\""), "{lifted}");
    assert!(!lifted.contains("<w:rPr>"), "{lifted}");
    let heading = style_of(&out, "TableHeading");
    assert!(
        heading.contains("<w:basedOn w:val=\"BodyText\"/>")
            && heading.contains("<w:b/>")
            && heading.contains("<w:color w:val=\"FFFFFF\"/>"),
        "{heading}"
    );
    let (header, body) = header_row(&out);
    assert_eq!(
        count(&header, "<w:pStyle w:val=\"TableHeading\"/>"),
        2,
        "{header}"
    );
    assert!(!header.contains("FFFFFF"), "{header}");
    let second = &body[body.find("</w:tr>").unwrap()..];
    assert!(!second[..second.find("</w:tbl>").unwrap()].contains("TableHeading"));
}

#[test]
fn the_style_most_sample_tables_use_wins_over_the_converter_default_name() {
    let table1 = "<w:style w:type=\"table\" w:customStyle=\"1\" w:styleId=\"Table1\"><w:name w:val=\"Table1\"/><w:basedOn w:val=\"TableGrid\"/>\
        <w:tblStylePr w:type=\"firstRow\"><w:rPr><w:b/></w:rPr><w:tblPr/><w:tcPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"A6A6A6\"/></w:tcPr></w:tblStylePr></w:style>";
    let plain = [row(&["A", "B"], "", ""), row(&["1", "2"], "", "")];
    let table1_sample = sample_table(Some("Table1"), &plain).replace(
        "<w:tblW w:w=\"0\" w:type=\"auto\"/>",
        "<w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblLook w:val=\"0420\"/>",
    );
    let template = synthetic(Synthetic {
        styles: &format!("{EMPTY_TABLE_STYLE}{TABLE_GRID}{table1}"),
        body: &(sample_table(Some("TableGrid"), &plain)
            + "<w:p/>"
            + &table1_sample
            + "<w:p/>"
            + &table1_sample),
        ..Synthetic::default()
    });
    let out = export_with(
        "42-synthetic-table1",
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.styles["table"].name, "Table1");
    assert!(!out.report.styles["table"].created);
    let body = out.body();
    assert!(body.contains("<w:tblStyle w:val=\"Table1\"/>"));
    let look = &body[body.find("<w:tblLook").unwrap()..];
    let look = &look[..look.find("/>").unwrap()];
    assert!(
        look.contains("w:firstRow=\"1\"") && look.contains("w:firstColumn=\"0\""),
        "{look}"
    );
    assert!(
        look.contains("w:noVBand=\"1\"") && look.contains("w:val=\"0420\""),
        "{look}"
    );
}

#[test]
fn alternating_row_fills_become_banding() {
    let rows = [
        row(
            &["Head", "Head"],
            "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"1F3864\"/>",
            "<w:color w:val=\"FFFFFF\"/>",
        ),
        row(
            &["1", "2"],
            "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"DEEAF6\"/>",
            "",
        ),
        row(&["3", "4"], "", ""),
        row(
            &["5", "6"],
            "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"DEEAF6\"/>",
            "",
        ),
    ];
    let template = synthetic(Synthetic {
        styles: TABLE_GRID,
        body: &sample_table(None, &rows),
        ..Synthetic::default()
    });
    let out = export_with(
        "43-synthetic-banding",
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.styles["table"].name, "Table");
    let styles = out.part("word/styles.xml");
    let table = style_xml(&styles, "Table");
    assert!(
        table.contains("<w:tblStyleRowBandSize w:val=\"1\"/>"),
        "{table}"
    );
    let band = &table[table.find("w:type=\"band1Horz\"").expect(table)..];
    assert!(
        band[..band.find("</w:tblStylePr>").unwrap()].contains("DEEAF6"),
        "{table}"
    );
    let first = &table[table.find("w:type=\"firstRow\"").expect(table)..];
    assert!(first.contains("1F3864"), "{table}");
    assert!(out.body().contains("w:noHBand=\"0\""));
}

#[test]
fn a_missing_longer_role_does_not_hide_its_prefix() {
    let definition = "<w:style w:type=\"paragraph\" w:styleId=\"Definition\"><w:name w:val=\"Definition\"/></w:style>";
    let template = synthetic(Synthetic {
        styles: &format!("{TABLE_GRID}{definition}"),
        ..Synthetic::default()
    });
    let roles: BTreeMap<Role, Option<String>> = role_styles(&template, &Default::default())
        .unwrap()
        .into_iter()
        .map(|(role, style)| (role, style.map(|s| s.name)))
        .collect();
    assert_eq!(roles[&Role::TableCaption], None);
    assert_eq!(roles[&Role::Table].as_deref(), Some("Table Grid"));
    assert_eq!(roles[&Role::DefinitionTerm], None);
    assert_eq!(roles[&Role::Definition].as_deref(), Some("Definition"));
}

#[test]
fn custom_bullet_styles_bound_to_numbering_are_the_lists() {
    let level = |ilvl: u8, format: &str, text: &str, left: u32| {
        format!(
            "<w:lvl w:ilvl=\"{ilvl}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{text}\"/>\
             <w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{left}\" w:hanging=\"360\"/></w:pPr></w:lvl>"
        )
    };
    let numbering = format!(
        "<w:abstractNum w:abstractNumId=\"1\">{}</w:abstractNum>\
         <w:abstractNum w:abstractNumId=\"2\">{}</w:abstractNum>\
         <w:abstractNum w:abstractNumId=\"3\">{}{}{}</w:abstractNum>\
         <w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>\
         <w:num w:numId=\"3\"><w:abstractNumId w:val=\"2\"/></w:num>\
         <w:num w:numId=\"8\"><w:abstractNumId w:val=\"3\"/></w:num>",
        level(0, "bullet", "\u{2022}", 720),
        level(0, "bullet", "\u{2013}", 1440),
        level(0, "decimal", "%1", 0),
        level(1, "decimal", "%1.%2", 0),
        level(2, "decimal", "%1.%2.%3", 0),
    );
    let styles = "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"BulletPoints\"><w:name w:val=\"Bullet Points\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:numPr><w:numId w:val=\"2\"/></w:numPr><w:spacing w:before=\"120\" w:after=\"120\"/></w:pPr></w:style>\
        <w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"SecondBulletPoint\"><w:name w:val=\"Second Bullet Point\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:numPr><w:numId w:val=\"3\"/></w:numPr></w:pPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:numPr><w:ilvl w:val=\"2\"/><w:numId w:val=\"8\"/></w:numPr><w:outlineLvl w:val=\"2\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>";
    let body = "<w:p><w:pPr><w:pStyle w:val=\"Heading3\"/></w:pPr><w:r><w:t>Numbered heading</w:t></w:r></w:p>\
        <w:p><w:pPr><w:pStyle w:val=\"BulletPoints\"/></w:pPr><w:r><w:t>Bullet</w:t></w:r></w:p>\
        <w:p><w:pPr><w:pStyle w:val=\"SecondBulletPoint\"/></w:pPr><w:r><w:t>Second bullet</w:t></w:r></w:p>";
    let template = synthetic(Synthetic {
        styles,
        body,
        numbering: &numbering,
        ..Synthetic::default()
    });
    let out = export_with(
        "44-synthetic-custom-bullets",
        "- one\n  - two\n\n1. first\n2. second\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    let paragraphs = out.paragraphs();
    assert_eq!(paragraphs[0], ("Bullet Points".into(), "one".into()));
    assert_eq!(paragraphs[1], ("Second Bullet Point".into(), "two".into()));
    assert!(
        paragraphs[2..]
            .iter()
            .all(|(style, _)| style != "heading 3"),
        "{paragraphs:?}"
    );
    let body = out.body();
    let first = &body[body.find(">first<").unwrap() - 400..body.find(">first<").unwrap()];
    assert!(!first.contains("<w:numId w:val=\"8\"/>"), "{first}");
}

#[test]
fn tables_are_sized_in_twips_and_justified_breaks_do_not_stretch() {
    let template = synthetic(Synthetic::default());
    let out = export_with(
        "45-synthetic-dxa-width",
        &format!("Line one  \nline two\n\n{TABLE_MARKDOWN}"),
        Some(template),
        &MarkdownOptions::default(),
    );
    assert!(out.body().contains("<w:tblW w:type=\"dxa\" w:w=\"9360\"/>"));
    assert!(!out.body().contains("w:type=\"pct\""));
    assert!(
        out.part("word/settings.xml")
            .contains("<w:doNotExpandShiftReturn/>")
    );
}

#[test]
fn a_cover_drawn_in_the_first_page_header_keeps_page_one() {
    let padding = "<w:p/>".repeat(10) + "<w:p><w:r><w:t>Sample</w:t></w:r></w:p>";
    let cover = || {
        synthetic(Synthetic {
            body: &padding,
            cover_height: Some(9_000_000),
            ..Synthetic::default()
        })
    };
    let starts_with_page_break = |out: &Export| {
        let body = out.body();
        let first = &body[body.find("<w:body>").unwrap()..];
        let first = &first[..first.find("</w:p>").unwrap()];
        first.contains("<w:br w:type=\"page\"/>")
    };
    let out = export_with(
        "46-synthetic-cover",
        "# Advice\n\nBody.\n",
        Some(cover()),
        &MarkdownOptions::default(),
    );
    assert_eq!(
        out.report.cover_page.as_deref(),
        Some("content_after_cover")
    );
    assert!(starts_with_page_break(&out));
    assert!(out.body().contains("<w:titlePg/>"));
    let options = MarkdownOptions {
        cover_page: Some(false),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "47-synthetic-no-cover",
        "# Advice\n\nBody.\n",
        Some(cover()),
        &options,
    );
    assert_eq!(out.report.cover_page.as_deref(), Some("cover_removed"));
    assert!(!starts_with_page_break(&out));
    assert!(!out.body().contains("titlePg"));
    for (height, body) in [
        (600_000, padding.as_str()),
        (9_000_000, "<w:p><w:r><w:t>Sample</w:t></w:r></w:p>"),
    ] {
        let template = synthetic(Synthetic {
            body,
            cover_height: Some(height),
            ..Synthetic::default()
        });
        let out = export_with(
            "48-synthetic-letterhead",
            "Body.\n",
            Some(template),
            &MarkdownOptions::default(),
        );
        assert_eq!(out.report.cover_page, None);
        assert!(!starts_with_page_break(&out));
    }
}

#[test]
fn supplied_images_without_an_extension_get_one() {
    let options = MarkdownOptions {
        images: std::collections::BTreeMap::from([("img-123".to_string(), png_150dpi())]),
        ..MarkdownOptions::default()
    };
    let out = export_with(
        "50-image-key-without-extension",
        "![Chart](img-123)\n",
        None,
        &options,
    );
    assert_eq!(out.report.counts.images, 1);
    let media: Vec<String> = out
        .doc
        .package()
        .parts()
        .map(|part| part.name().to_string())
        .filter(|name| name.starts_with("word/media/"))
        .collect();
    assert_eq!(media, ["word/media/image1.png"]);
}

#[test]
fn tolerated_reference_packages_convert() {
    let (template, set_aside) = Document::open_path_with(
        fixture("docx-template-missing-pandoc-styles.docx"),
        &Limits::default(),
        docrs::Tolerance::word(),
    )
    .unwrap();
    assert_eq!(set_aside.len(), 2, "{set_aside:?}");
    let out = export_with(
        "49-tolerated-directory-data",
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.counts.tables, 1);
}

const TOC_FIELD: &str = "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Old entry</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";

const TOC_HEADING_STYLE: &str = "<w:style w:type=\"paragraph\" w:styleId=\"TOCHeading\"><w:name w:val=\"TOC Heading\"/></w:style>";

fn word_toc(title: &str) -> String {
    format!(
        "<w:sdt><w:sdtPr><w:id w:val=\"7\"/><w:docPartObj><w:docPartGallery w:val=\"Table of Contents\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent><w:p><w:pPr><w:pStyle w:val=\"TOCHeading\"/></w:pPr><w:r><w:t>{title}</w:t></w:r></w:p>{TOC_FIELD}</w:sdtContent></w:sdt>"
    )
}

fn written_title(out: &Export, style: &str) -> String {
    let body = out.body();
    let marker = format!("<w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>");
    let start = body.rfind(&marker).expect("a contents heading") + marker.len();
    body[start..start + body[start..].find("</w:t>").unwrap()].to_string()
}

#[test]
fn the_contents_title_comes_from_the_option_the_template_or_the_default() {
    let toc = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    let source = |out: &Export| out.report.toc_title_source.clone();
    let inspect =
        |doc: &Document| docrs::markdown::inspect(doc, &MarkdownOptions::default()).unwrap();
    let block = word_toc("Index of Advice");
    let word = || {
        synthetic(Synthetic {
            styles: TOC_HEADING_STYLE,
            body: &block,
            ..Synthetic::default()
        })
    };
    assert_eq!(inspect(&word())["toc_title"], "Index of Advice");
    let out = export_with("51-toc-title-word", "# A\n", Some(word()), &toc);
    assert_eq!(written_title(&out, "TOCHeading"), "Index of Advice");
    assert_eq!(source(&out).as_deref(), Some("reference"));
    let appended = export_with(
        "51-toc-title-append",
        "# A\n",
        Some(word()),
        &MarkdownOptions {
            placement: Placement::Append,
            ..toc.clone()
        },
    );
    assert_eq!(written_title(&appended, "TOCHeading"), "Index of Advice");
    assert_eq!(count(&appended.body(), "<w:sdt>"), 2);
    let with_marker = format!("{block}<w:p><w:r><w:t>{{{{BODY}}}}</w:t></w:r></w:p>");
    let placed = export_with(
        "51-toc-title-placeholder",
        "# A\n",
        Some(synthetic(Synthetic {
            styles: TOC_HEADING_STYLE,
            body: &with_marker,
            ..Synthetic::default()
        })),
        &MarkdownOptions {
            placement: Placement::Placeholder("{{BODY}}".into()),
            ..toc.clone()
        },
    );
    assert_eq!(written_title(&placed, "TOCHeading"), "Index of Advice");
    assert_eq!(source(&placed).as_deref(), Some("reference"));
    let chosen = export_with(
        "51-toc-title-option",
        "# A\n",
        Some(word()),
        &MarkdownOptions {
            toc_title: Some("Mine".into()),
            ..toc.clone()
        },
    );
    assert_eq!(written_title(&chosen, "TOCHeading"), "Mine");
    assert_eq!(source(&chosen).as_deref(), Some("option"));
    let fronted = export_with(
        "51-toc-title-front-matter",
        "---\ntoc-title: From Front Matter\n---\n\n# A\n",
        Some(word()),
        &toc,
    );
    assert_eq!(written_title(&fronted, "TOCHeading"), "From Front Matter");
    assert_eq!(source(&fronted).as_deref(), Some("front_matter"));
    let named = "<w:style w:type=\"paragraph\" w:styleId=\"Heading0\"><w:name w:val=\"TOC Heading\"/></w:style>";
    for (styles, style) in [(TOC_HEADING_STYLE, "TOCHeading"), (named, "Heading0")] {
        let body = format!(
            "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\"> Advice Contents </w:t></w:r></w:p><w:p/>{TOC_FIELD}"
        );
        let bare = synthetic(Synthetic {
            styles,
            body: &body,
            ..Synthetic::default()
        });
        assert_eq!(inspect(&bare)["toc_title"], "Advice Contents");
        let out = export_with(
            &format!("51-toc-title-bare-{style}"),
            "# A\n",
            Some(bare),
            &toc,
        );
        assert_eq!(written_title(&out, style), "Advice Contents");
        assert_eq!(source(&out).as_deref(), Some("reference"));
    }
    let long = word_toc(&"x".repeat(81));
    let plain = format!("<w:p><w:r><w:t>Not a heading</w:t></w:r></w:p>{TOC_FIELD}");
    let blank = word_toc(" ");
    for (name, styles, body) in [
        ("51-toc-title-plain", TOC_HEADING_STYLE, plain.as_str()),
        ("51-toc-title-blank", TOC_HEADING_STYLE, blank.as_str()),
        ("51-toc-title-long", TOC_HEADING_STYLE, long.as_str()),
        ("51-toc-title-none", "", ""),
    ] {
        let template = synthetic(Synthetic {
            styles,
            body,
            ..Synthetic::default()
        });
        assert!(inspect(&template)["toc_title"].is_null(), "{name}");
        let out = export_with(name, "# A\n", Some(template), &toc);
        assert_eq!(
            written_title(&out, "TOCHeading"),
            "Table of Contents",
            "{name}"
        );
        assert_eq!(source(&out).as_deref(), Some("default"), "{name}");
    }
    let none = export("51-toc-title-no-toc", "# A\n");
    assert_eq!(none.report.toc_title_source, None);
}

fn styled_paragraph(style: &str, text: &str, rpr: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r>{rpr}<w:t>{text}</w:t></w:r></w:p>"
    )
}

fn style_rpr(out: &Export, id: &str) -> String {
    let style = style_of(out, id);
    match style.find("<w:rPr>") {
        Some(start) => style[start..].to_string(),
        None => String::new(),
    }
}

const BOOKMAN_BODY_TEXT: &str = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/><w:basedOn w:val=\"Normal\"/>\
    <w:rPr><w:rFonts w:ascii=\"Bookman Old Style\" w:hAnsi=\"Bookman Old Style\"/><w:sz w:val=\"20\"/></w:rPr></w:style>";

const CALIBRI: &str = "<w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:color w:val=\"404040\"/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/></w:rPr>";
const GEORGIA: &str =
    "<w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:sz w:val=\"24\"/></w:rPr>";
const VERDANA: &str = "<w:rPr><w:rFonts w:ascii=\"Verdana\" w:hAnsi=\"Verdana\"/></w:rPr>";

const HEADINGS_AND_BODY: &str =
    "# Heading one\n\nBody paragraph.\n\n## Heading two\n\nMore body.\n";

#[test]
fn a_heading_look_merges_into_the_style_font() {
    let out = export_with(
        "60-heading-cs-font",
        HEADINGS_AND_BODY,
        Some(fixture_template("heading-cs-font.docx")),
        &MarkdownOptions::default(),
    );
    for id in ["Heading1", "Heading2"] {
        let style = style_of(&out, id);
        let fonts = &style[style.find("<w:rFonts").unwrap()..];
        let fonts = &fonts[..fonts.find("/>").unwrap()];
        for attribute in [
            "w:ascii=\"Arial\"",
            "w:hAnsi=\"Arial\"",
            "w:eastAsiaTheme=\"majorEastAsia\"",
            "w:cs=\"Arial\"",
        ] {
            assert!(fonts.contains(attribute), "{id}: {fonts}");
        }
        assert!(!fonts.contains("cstheme"), "{id}: {fonts}");
        assert_eq!(count(&style, "<w:rFonts"), 1, "{style}");
        assert!(
            style.contains("<w:b/><w:color w:val=\"003A64\"/>"),
            "{style}"
        );
    }
    assert!(!out.body().contains("<w:rFonts"));
}

#[test]
fn the_body_style_takes_the_look_the_template_shows() {
    let out = export_with(
        "61-body-direct-formatting",
        HEADINGS_AND_BODY,
        Some(fixture_template("body-direct-formatting.docx")),
        &MarkdownOptions::default(),
    );
    let rpr = style_rpr(&out, "BodyText");
    for property in [
        "w:ascii=\"Calibri\"",
        "w:hAnsi=\"Calibri\"",
        "w:cs=\"Calibri\"",
        "<w:color w:val=\"404040\"/>",
        "<w:sz w:val=\"22\"/>",
        "<w:szCs w:val=\"22\"/>",
    ] {
        assert!(rpr.contains(property), "{rpr}");
    }
    assert!(!rpr.contains("Bookman"), "{rpr}");
    assert_eq!(out.report.styles["body"].name, "Body Text");
    assert!(!out.report.styles["body"].created);
    assert!(style_of(&out, "Heading1").contains("w:ascii=\"Arial\""));
    assert!(!style_of(&out, "Normal").contains("Calibri"));
    let body = out.body();
    assert!(
        !body.contains("Calibri") && !body.contains("404040"),
        "{body}"
    );
    let inspection = docrs::markdown::inspect(
        &fixture_template("body-direct-formatting.docx"),
        &MarkdownOptions::default(),
    )
    .unwrap();
    assert_eq!(inspection["lifted"]["body"]["font"], "Calibri");
    assert_eq!(inspection["lifted"]["body"]["size_pt"], 11.0);
    assert_eq!(inspection["lifted"]["body"]["color"], "404040");
}

#[test]
fn the_body_look_is_weighed_by_characters_outside_tables() {
    let cell = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        styled_paragraph(
            "BodyText",
            "A label in Verdana long enough to outweigh every body paragraph",
            VERDANA
        )
    );
    let table = format!(
        "<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>\
         <w:tr>{cell}{cell}</w:tr><w:tr>{cell}{cell}</w:tr></w:tbl>"
    );
    let long = "A single paragraph in Georgia that carries most of the characters.";
    let export = |name: &str, body: &str| {
        let template = synthetic(Synthetic {
            styles: &format!("{BOOKMAN_BODY_TEXT}{TABLE_GRID}"),
            body,
            ..Synthetic::default()
        });
        export_with(name, "Body.\n", Some(template), &MarkdownOptions::default())
    };
    let out = export(
        "62-body-look-by-characters",
        &format!(
            "{}{}{}{table}",
            styled_paragraph("BodyText", "Short.", CALIBRI),
            styled_paragraph("BodyText", "Short.", CALIBRI),
            styled_paragraph("BodyText", long, GEORGIA),
        ),
    );
    let rpr = style_rpr(&out, "BodyText");
    assert!(
        rpr.contains("w:ascii=\"Georgia\"") && rpr.contains("<w:sz w:val=\"24\"/>"),
        "{rpr}"
    );
    assert!(
        !rpr.contains("Verdana") && !rpr.contains("Calibri"),
        "{rpr}"
    );
    let out = export(
        "63-body-look-split",
        &format!(
            "{}{}",
            styled_paragraph("BodyText", long, CALIBRI),
            styled_paragraph("BodyText", long, GEORGIA),
        ),
    );
    assert!(style_rpr(&out, "BodyText").contains("Bookman"));
    let out = export(
        "64-body-look-mostly-plain",
        &format!(
            "{}{}",
            styled_paragraph("BodyText", "Short.", CALIBRI),
            styled_paragraph("BodyText", long, ""),
        ),
    );
    let rpr = style_rpr(&out, "BodyText");
    assert!(rpr.contains("Bookman") && !rpr.contains("Calibri"), "{rpr}");
}

const SECTIONS: &str = "# Heading one\n\nFirst paragraph after a heading.\n\nSecond paragraph.\n\n\
## Heading two\n\nAnother first paragraph.\n";

fn export_synthetic(name: &str, styles: &str, body: &str) -> Export {
    let template = synthetic(Synthetic {
        styles,
        body,
        ..Synthetic::default()
    });
    export_with(name, SECTIONS, Some(template), &MarkdownOptions::default())
}

#[test]
fn the_reference_page_background_is_kept_as_it_is() {
    let background = r#"<w:background w:color="FFF2CC" w:themeColor="accent4" w:themeTint="33"/>"#;
    let template = || {
        synthetic(Synthetic {
            background,
            ..Synthetic::default()
        })
    };
    let markdown = export_with(
        "background-md",
        SECTIONS,
        Some(template()),
        &MarkdownOptions::default(),
    );
    let html = export_html_with(
        "background-html",
        template(),
        SECTIONS_HTML,
        &MarkdownOptions::default(),
    );
    for out in [markdown, html] {
        let body = out.body();
        assert_eq!(body.matches("<w:background").count(), 1);
        assert!(body.contains(background) && body.find(background) < body.find("<w:body"));
    }
    let plain = export_with(
        "no-background",
        SECTIONS,
        Some(synthetic(Synthetic::default())),
        &MarkdownOptions::default(),
    );
    assert!(!plain.body().contains("<w:background"));
}

fn first_paragraph_style(rpr: &str) -> String {
    format!(
        "<w:style w:type=\"paragraph\" w:styleId=\"FirstParagraph\"><w:name w:val=\"First Paragraph\"/>\
         <w:basedOn w:val=\"Normal\"/><w:next w:val=\"BodyText\"/>{rpr}</w:style>"
    )
}

#[test]
fn the_body_look_is_the_plurality_by_characters() {
    let out = export_with(
        "65-normal-direct-formatting",
        SECTIONS,
        Some(fixture_template("normal-direct-formatting.docx")),
        &MarkdownOptions::default(),
    );
    let rpr = style_rpr(&out, "BodyText");
    for property in [
        "w:ascii=\"Arial\"",
        "<w:color w:val=\"333333\"/>",
        "<w:sz w:val=\"20\"/>",
    ] {
        assert!(rpr.contains(property), "{rpr}");
    }
    assert!(!rpr.contains("808080") && !rpr.contains("0070C0"), "{rpr}");
    assert!(out.report.styles["body"].created);
    assert_eq!(
        out.report.styles["first_paragraph"].style_id.as_deref(),
        Some("BodyText")
    );
    assert!(!style_of(&out, "Normal").contains("Arial"));
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"BodyText\"/>"), 3);
    let inspection = docrs::markdown::inspect(
        &fixture_template("normal-direct-formatting.docx"),
        &MarkdownOptions::default(),
    )
    .unwrap();
    assert_eq!(inspection["lifted"]["body"]["font"], "Arial");
    assert_eq!(inspection["lifted"]["body"]["size_pt"], 10.0);
    assert_eq!(inspection["lifted"]["body"]["color"], "333333");
}

#[test]
fn a_first_paragraph_style_takes_the_body_look() {
    let out = export_with(
        "66-first-paragraph-style",
        SECTIONS,
        Some(fixture_template("first-paragraph-style.docx")),
        &MarkdownOptions::default(),
    );
    for id in ["BodyText", "FirstParagraph"] {
        let rpr = style_rpr(&out, id);
        for property in [
            "w:ascii=\"Calibri\"",
            "<w:color w:val=\"404040\"/>",
            "<w:sz w:val=\"22\"/>",
        ] {
            assert!(rpr.contains(property), "{id}: {rpr}");
        }
        assert!(!rpr.contains("Bookman"), "{id}: {rpr}");
    }
    assert_eq!(out.report.styles["first_paragraph"].name, "First Paragraph");
    assert_eq!(out.report.styles["body"].name, "Body Text");
    let body = out.body();
    assert_eq!(count(&body, "<w:pStyle w:val=\"FirstParagraph\"/>"), 2);
    assert_eq!(count(&body, "<w:pStyle w:val=\"BodyText\"/>"), 1);
    assert!(!body.contains("Calibri"), "{body}");
    assert!(!style_of(&out, "Normal").contains("Calibri"));

    let long = "A body paragraph in Calibri, long enough to carry the look.";
    let prose = format!(
        "{}{}{}",
        styled_paragraph("FirstParagraph", long, ""),
        styled_paragraph("BodyText", long, CALIBRI),
        styled_paragraph("BodyText", long, CALIBRI)
    );
    let export = |name: &str, first_paragraph: &str| {
        let template = synthetic(Synthetic {
            styles: &format!(
                "{BOOKMAN_BODY_TEXT}{}",
                first_paragraph_style(first_paragraph)
            ),
            body: &prose,
            ..Synthetic::default()
        });
        export_with(name, SECTIONS, Some(template), &MarkdownOptions::default())
    };
    let out = export("67-first-paragraph-follows-the-body", "");
    let rpr = style_rpr(&out, "FirstParagraph");
    assert!(
        rpr.contains("w:ascii=\"Calibri\"") && rpr.contains("<w:sz w:val=\"22\"/>"),
        "{rpr}"
    );
    assert!(style_rpr(&out, "BodyText").contains("Calibri"));
    let out = export("68-first-paragraph-with-a-font-of-its-own", GEORGIA);
    let rpr = style_rpr(&out, "FirstParagraph");
    assert!(rpr.contains("Georgia") && !rpr.contains("Calibri"), "{rpr}");
    assert!(style_rpr(&out, "BodyText").contains("Calibri"));
}

#[test]
fn a_body_text_style_the_template_writes_no_text_in_is_not_the_body() {
    let out = export_with(
        "69-unused-body-text-style",
        SECTIONS,
        Some(fixture_template("unused-body-text-style.docx")),
        &MarkdownOptions::default(),
    );
    for role in ["body", "first_paragraph"] {
        assert_eq!(out.report.styles[role].name, "Normal", "{role}");
        assert_eq!(out.report.styles[role].style_id, None, "{role}");
    }
    let body = out.body();
    assert!(
        !body.contains("BodyText") && !body.contains("<w:rFonts"),
        "{body}"
    );
    assert!(style_rpr(&out, "BodyText").contains("<w:sz w:val=\"12\"/>"));
    assert!(
        !out.report
            .created_styles
            .iter()
            .any(|s| s.contains("Body Text"))
    );
    let inspection = docrs::markdown::inspect(
        &fixture_template("unused-body-text-style.docx"),
        &MarkdownOptions::default(),
    )
    .unwrap();
    assert_eq!(inspection["roles"]["body"]["name"], "Normal");
    assert!(inspection["lifted"]["body"].is_null());

    let spacer = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
        <w:basedOn w:val=\"Normal\"/><w:rPr><w:sz w:val=\"12\"/></w:rPr></w:style>";
    let long = "A Normal paragraph in Calibri, long enough to carry the look.";
    let template = synthetic(Synthetic {
        styles: spacer,
        body: &format!(
            "<w:p><w:pPr><w:pStyle w:val=\"BodyText\"/></w:pPr></w:p>\
             <w:p><w:r>{CALIBRI}<w:t>{long}</w:t></w:r></w:p>\
             <w:p><w:pPr><w:pStyle w:val=\"BodyText\"/></w:pPr></w:p>\
             <w:p><w:r>{CALIBRI}<w:t>{long}</w:t></w:r></w:p>"
        ),
        ..Synthetic::default()
    });
    let out = export_with(
        "70-unused-body-text-beside-a-hand-look",
        SECTIONS,
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.styles["body"].name, "Template Body Text");
    assert!(out.report.styles["body"].created);
    assert_eq!(
        out.report.styles["first_paragraph"].style_id.as_deref(),
        Some("TemplateBodyText")
    );
    assert!(style_rpr(&out, "TemplateBodyText").contains("w:ascii=\"Calibri\""));
    let spacer = style_rpr(&out, "BodyText");
    assert!(
        spacer.contains("<w:sz w:val=\"12\"/>") && !spacer.contains("Calibri"),
        "{spacer}"
    );
    assert_eq!(
        count(&out.body(), "<w:pStyle w:val=\"TemplateBodyText\"/>"),
        3
    );
}

fn style_ppr(out: &Export, id: &str) -> String {
    let style = style_of(out, id);
    match (style.find("<w:pPr>"), style.find("</w:pPr>")) {
        (Some(start), Some(end)) => style[start..end + "</w:pPr>".len()].to_string(),
        _ => String::new(),
    }
}

fn spaced_paragraph(style: Option<&str>, text: &str, spacing: &str) -> String {
    let style = style
        .map(|id| format!("<w:pStyle w:val=\"{id}\"/>"))
        .unwrap_or_default();
    format!("<w:p><w:pPr>{style}{spacing}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

const PROSE: &str = "A paragraph of the sample, long enough to read as prose.";
const TIGHT: &str = "<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>";
const LOOSE: &str =
    "<w:spacing w:before=\"0\" w:after=\"240\" w:line=\"360\" w:lineRule=\"auto\"/>";

#[test]
fn the_body_style_takes_the_spacing_the_prose_shows() {
    let template = || fixture_template("body-spacing-by-hand.docx");
    let out = export_with(
        "71-body-spacing-by-hand",
        SECTIONS,
        Some(template()),
        &MarkdownOptions::default(),
    );
    assert_eq!(
        style_ppr(&out, "BodyText"),
        format!("<w:pPr>{TIGHT}</w:pPr>")
    );
    assert_eq!(out.report.styles["body"].name, "Body Text");
    assert!(!out.report.styles["body"].created);
    assert!(!style_of(&out, "Normal").contains("<w:spacing"));
    assert!(!out.body().contains("<w:spacing"), "{}", out.body());
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["lifted"]["spacing"]["before_pt"], 0.0);
    assert_eq!(inspection["lifted"]["spacing"]["after_pt"], 0.0);
    assert_eq!(inspection["lifted"]["spacing"]["line"], 1.0);
    assert_eq!(inspection["lifted"]["spacing"]["line_rule"], "auto");
    let out = export_with(
        "72-body-spacing-by-hand-after-a-table",
        "| A | B |\n| --- | --- |\n| 1 | 2 |\n\nAfter the table.\n",
        Some(template()),
        &MarkdownOptions::default(),
    );
    let body = out.body();
    let after = &body[body.find("</w:tbl>").unwrap()..];
    assert!(after.contains("<w:spacing w:before=\"120\"/>"), "{after}");
}

#[test]
fn the_body_spacing_follows_the_prose_in_normal() {
    let template = || fixture_template("body-spacing-in-normal.docx");
    let out = export_with(
        "73-body-spacing-in-normal",
        SECTIONS,
        Some(template()),
        &MarkdownOptions::default(),
    );
    assert_eq!(
        style_ppr(&out, "BodyText"),
        "<w:pPr><w:spacing w:before=\"0\" w:after=\"200\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr>"
    );
    assert_eq!(
        style_ppr(&out, "Normal"),
        "<w:pPr><w:spacing w:after=\"200\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr>"
    );
    assert_eq!(out.report.styles["body"].name, "Body Text");
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"BodyText\"/>"), 3);
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["lifted"]["spacing"]["after_pt"], 10.0);
    assert_eq!(inspection["lifted"]["spacing"]["line"], 1.15);
    assert!(inspection["lifted"]["body"].is_null());
}

#[test]
fn body_spacing_is_added_followed_and_left_alone() {
    let long = "A body paragraph spaced by hand, long enough to carry the spacing.";
    let out = export_synthetic(
        "74-unstyled-prose-spaced-by-hand",
        "",
        &format!(
            "{}{}",
            spaced_paragraph(None, long, LOOSE),
            spaced_paragraph(None, long, LOOSE)
        ),
    );
    assert!(out.report.styles["body"].created);
    assert_eq!(out.report.styles["body"].name, "Body Text");
    let style = style_of(&out, "BodyText");
    assert!(
        style.contains(LOOSE) && !style.contains("<w:rPr>"),
        "{style}"
    );
    let prose = format!(
        "{}{}{}",
        spaced_paragraph(Some("FirstParagraph"), long, ""),
        spaced_paragraph(Some("BodyText"), long, LOOSE),
        spaced_paragraph(Some("BodyText"), long, LOOSE)
    );
    let out = export_synthetic(
        "75-first-paragraph-follows-the-body-spacing",
        &format!("{BOOKMAN_BODY_TEXT}{}", first_paragraph_style("")),
        &prose,
    );
    assert_eq!(
        style_ppr(&out, "BodyText"),
        format!("<w:pPr>{LOOSE}</w:pPr>")
    );
    assert_eq!(
        style_ppr(&out, "FirstParagraph"),
        format!("<w:pPr>{LOOSE}</w:pPr>")
    );
    let own = "<w:pPr><w:spacing w:after=\"480\"/></w:pPr>";
    let out = export_synthetic(
        "76-first-paragraph-with-spacing-of-its-own",
        &format!("{BOOKMAN_BODY_TEXT}{}", first_paragraph_style(own)),
        &prose,
    );
    assert_eq!(style_ppr(&out, "FirstParagraph"), own);
    let out = export_synthetic(
        "77-body-spacing-split",
        BOOKMAN_BODY_TEXT,
        &format!(
            "{}{}",
            spaced_paragraph(Some("BodyText"), long, LOOSE),
            spaced_paragraph(Some("BodyText"), long, TIGHT)
        ),
    );
    assert_eq!(style_ppr(&out, "BodyText"), "");
}

#[test]
fn spacing_nobody_set_leaves_the_body_styles_own() {
    let body_text = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
        <w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"60\" w:after=\"240\"/></w:pPr></w:style>";
    let template = || {
        synthetic(Synthetic {
            ppr_default: "<w:spacing w:line=\"276\" w:lineRule=\"auto\"/>",
            styles: &format!(
                "{body_text}{}{}",
                list_style("ListBullet", "List Bullet", 1),
                list_style("ListNumber", "List Number", 2)
            ),
            body: &format!(
                "{}{}{}{}",
                spaced_paragraph(None, PROSE, "").repeat(4),
                spaced_paragraph(Some("BodyText"), PROSE, ""),
                list_item("ListBullet", 1, "A bullet in the template's List Bullet."),
                sample_table(
                    None,
                    &[
                        row(&["Asset", "Balance"], "", ""),
                        row(&["Cash", "$1"], "", "")
                    ]
                )
            ),
            numbering: BULLET_AND_DECIMAL_NUMBERING,
            ..Synthetic::default()
        })
    };
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["roles"]["body"]["name"], "Body Text");
    assert!(
        inspection["lifted"]["spacing"].is_null(),
        "{}",
        inspection["lifted"]["spacing"]
    );
    let out = export_html_from(
        "106-unset-spacing-leaves-body-text",
        template(),
        &format!("{LISTS_HTML}{TABLE_TEXT_HTML}"),
    );
    assert_eq!(
        style_ppr(&out, "BodyText"),
        "<w:pPr><w:spacing w:before=\"60\" w:after=\"240\"/></w:pPr>"
    );
    assert!(count(&out.body(), "<w:pStyle w:val=\"BodyText\"/>") > 0);
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"ListBullet\"/>"), 2);
    assert!(!style_of(&out, "ListBullet").contains("<w:spacing"));
    let contents = style_ppr(&out, "TableContents");
    assert!(
        contents.contains("w:before=\"0\"") && contents.contains("w:after=\"0\""),
        "{contents}"
    );
}

#[test]
fn autospaced_body_spacing_is_no_choice_the_prose_keeps() {
    let paragraph = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
        <w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"100\" w:beforeAutospacing=\"1\" \
        w:after=\"100\" w:afterAutospacing=\"1\"/></w:pPr></w:style>";
    let template = || {
        synthetic(Synthetic {
            styles: paragraph,
            body: &format!(
                "{}{}",
                spaced_paragraph(None, PROSE, "").repeat(3),
                spaced_paragraph(Some("BodyText"), PROSE, "")
            ),
            ..Synthetic::default()
        })
    };
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["roles"]["body"]["name"], "Body Text");
    assert_eq!(inspection["lifted"]["spacing"]["before_pt"], 0.0);
    assert_eq!(inspection["lifted"]["spacing"]["after_pt"], 0.0);
    let out = export_html_from(
        "107-autospaced-body-takes-the-prose",
        template(),
        "<p>One paragraph.</p><p>Another.</p>",
    );
    let ppr = style_ppr(&out, "BodyText");
    assert!(!ppr.contains("Autospacing"), "{ppr}");
    assert!(
        ppr.contains("w:before=\"0\"") && ppr.contains("w:after=\"0\""),
        "{ppr}"
    );
}

fn pictures_reported(doc: &Document) -> Vec<String> {
    let inspection = docrs::markdown::inspect(doc, &MarkdownOptions::default()).unwrap();
    inspection["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["code"] == "picture_larger_than_page")
        .map(|p| p["message"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_oversized_footer_picture_is_reported_and_kept() {
    let template = fixture_template("oversized-footer-picture.docx");
    let message = "The footer has a picture 37.3 cm wide and 16.7 cm tall, wider than the page and taller than half of it (21.0 by 29.7 cm). Word hides what does not fit, but it can break PDFs and previews. Resize or remove it in the template.";
    assert_eq!(pictures_reported(&template), [message]);
    let inspection = docrs::markdown::inspect(&template, &MarkdownOptions::default()).unwrap();
    assert_eq!(
        inspection["section"]["headers_footers"]["footer"]["default"]["images"],
        2
    );
    let out = export_with(
        "78-oversized-footer-picture",
        "# Advice\n\nBody.\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    let warnings: Vec<_> = out
        .report
        .warnings
        .iter()
        .filter(|w| w.code == "picture_larger_than_page")
        .collect();
    assert_eq!(warnings.len(), 1, "{:?}", out.report.warnings);
    assert_eq!(warnings[0].message, message);
    assert_eq!(warnings[0].line, None);
    let footer = out.part("word/footer1.xml");
    assert_eq!(count(&footer, "<w:drawing>"), 2);
    assert!(
        footer.contains("cx=\"13442950\" cy=\"6005195\""),
        "{footer}"
    );
}

#[test]
fn pictures_wider_than_the_page_or_taller_than_half_of_it_are_reported() {
    let page_width = 12240 * 635;
    let half_height = 15840 * 635 / 2;
    let template = |footer: &str, cover_height: Option<i64>| {
        synthetic(Synthetic {
            body: "<w:p><w:r><w:t>Sample</w:t></w:r></w:p>",
            footer: Some(footer),
            cover_height,
            ..Synthetic::default()
        })
    };
    let fits = picture(page_width, half_height, false);
    assert_eq!(
        pictures_reported(&template(&fits, None)),
        Vec::<String>::new()
    );
    let wide = picture(page_width + 360_000, 1_000_000, true);
    assert_eq!(
        pictures_reported(&template(&wide, None)),
        [
            "The footer has a picture 22.6 cm wide and 2.8 cm tall, wider than the page (21.6 by 27.9 cm). Word hides what does not fit, but it can break PDFs and previews. Resize or remove it in the template."
        ]
    );
    let tall = picture(3_600_000, half_height + 360_000, false);
    let reported = pictures_reported(&template(&tall, None));
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert!(
        reported[0].starts_with(
            "The footer has a picture 10.0 cm wide and 15.0 cm tall, taller than half the page (21.6 by 27.9 cm)."
        ),
        "{reported:?}"
    );
    let background = picture(page_width, 2 * half_height, true);
    assert_eq!(
        pictures_reported(&template(&background, None)),
        Vec::<String>::new()
    );
    let overflowing = picture(page_width, 2 * half_height + 360_000, true);
    let reported = pictures_reported(&template(&overflowing, None));
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert!(
        reported[0].starts_with(
            "The footer has a picture 21.6 cm wide and 28.9 cm tall, taller than the page (21.6 by 27.9 cm)."
        ),
        "{reported:?}"
    );
    let watermark = "<w:p><w:r><w:pict><v:shape xmlns:v=\"urn:schemas-microsoft-com:vml\" \
        id=\"PowerPlusWaterMarkObject1\" style=\"position:absolute;width:527.85pt;height:131.95pt;rotation:315\"/>\
        </w:pict></w:r></w:p>";
    assert_eq!(
        pictures_reported(&template(watermark, None)),
        Vec::<String>::new()
    );
    let logo = picture(900_000, 432_000, false);
    assert_eq!(
        pictures_reported(&template(&logo, Some(9_000_000))),
        Vec::<String>::new()
    );
    let reported = pictures_reported(&template(&logo, Some(11_000_000)));
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert!(
        reported[0].starts_with(
            "The first-page header has a picture 13.9 cm wide and 30.6 cm tall, taller than the page (21.6 by 27.9 cm)."
        ),
        "{reported:?}"
    );
}

const SECTIONS_HTML: &str = "<h1>Heading one</h1>\
    <p>First paragraph after a heading, long enough to read as body text.</p>\
    <p>Second paragraph, an ordinary body paragraph long enough to read as body text.</p>\
    <table><tbody><tr><th><p>Asset</p></th><th><p>Value</p></th></tr>\
    <tr><td><p>Home</p></td><td><p>$1,200,000</p></td></tr></tbody></table>\
    <h2>Heading two</h2>\
    <p>Another first paragraph after a heading, long enough to read as body text.</p>";

fn export_html_from(name: &str, doc: Document, html: &str) -> Export {
    export_html_with(name, doc, html, &MarkdownOptions::default())
}

fn assert_first_paragraph_passed_over(name: &str, fixture: &str) -> serde_json::Value {
    let template = || fixture_template(fixture);
    let out = export_html_from(name, template(), SECTIONS_HTML);
    assert_eq!(
        out.report.styles["first_paragraph"].style_id.as_deref(),
        Some("BodyText")
    );
    let body = out.body();
    assert_eq!(count(&body, "<w:pStyle w:val=\"BodyText\"/>"), 3);
    assert!(!body.contains("FirstParagraph"), "{body}");
    assert_eq!(
        style_of(&out, "FirstParagraph"),
        style_xml(&part_xml(&template(), "word/styles.xml"), "FirstParagraph")
    );
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["roles"]["first_paragraph"]["name"], "Body Text");
    inspection
}

fn assert_in_order(xml: &str, tags: &[&str]) {
    let positions: Vec<usize> = tags
        .iter()
        .map(|tag| {
            xml.find(tag)
                .unwrap_or_else(|| panic!("{tag} missing from {xml}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{tags:?} out of order in {xml}"
    );
}

#[test]
fn a_lifted_colour_keeps_its_value_beside_the_theme_colour() {
    let out = export_html_from(
        "79-heading-theme-colour",
        fixture_template("heading-theme-colour.docx"),
        SECTIONS_HTML,
    );
    for id in ["Heading1", "Heading2"] {
        let rpr = style_rpr(&out, id);
        let color = rpr[rpr.find("<w:color").unwrap()..]
            .split("/>")
            .next()
            .unwrap();
        assert!(
            color.contains("w:val=\"000000\"") && color.contains("w:themeColor=\"text1\""),
            "{id}: {rpr}"
        );
        assert!(!rpr.contains("2F5496"), "{id}: {rpr}");
    }
    let heading = "<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/>\
        <w:basedOn w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr>\
        <w:rPr><w:b/><w:color w:val=\"000000\" w:themeColor=\"text1\"/></w:rPr></w:style>";
    let out = export_synthetic(
        "80-heading-colour-by-value",
        heading,
        &styled_paragraph(
            "Heading1",
            "Sample heading",
            "<w:rPr><w:color w:val=\"C00000\"/></w:rPr>",
        ),
    );
    let rpr = style_rpr(&out, "Heading1");
    assert!(rpr.contains("<w:color w:val=\"C00000\"/>"), "{rpr}");
}

#[test]
fn lifted_properties_are_written_in_schema_order() {
    let out = export_html_from(
        "81-table-cell-shading-order",
        fixture_template("table-cell-shading-order.docx"),
        SECTIONS_HTML,
    );
    let table = style_of(&out, "Table");
    let first_row = &table[table.find("w:type=\"firstRow\"").unwrap()..];
    assert_in_order(first_row, &["<w:tcPr>", "<w:tcBorders>", "<w:shd "]);
    assert!(first_row.contains("w:fill=\"1F3A5F\""), "{first_row}");

    let heading = "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/><w:jc w:val=\"center\"/><w:keepNext/>\
        <w:spacing w:before=\"240\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"32\"/><w:b/>\
        <w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/></w:rPr><w:t>Hand-made heading</w:t></w:r></w:p>";
    let shading = "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"1F3A5F\"/>";
    let header = format!(
        "<w:tcMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:top w:w=\"40\" w:type=\"dxa\"/></w:tcMar>{shading}\
         <w:tcBorders><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"1F3A5F\"/>\
         <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"1F3A5F\"/></w:tcBorders>"
    );
    let plain = header.replace(shading, "");
    let table = sample_table(
        None,
        &[
            row(&["Asset", "Value"], &header, ""),
            row(&["Home", "1"], &plain, ""),
            row(&["Car", "2"], &plain, ""),
        ],
    );
    let template = synthetic(Synthetic {
        body: &format!("{heading}{table}"),
        ..Synthetic::default()
    });
    let out = export_with(
        "82-shuffled-template-properties",
        "# Heading\n\nText.\n\n| A | B |\n| - | - |\n| 1 | 2 |\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    let heading = style_of(&out, "Heading1");
    assert_in_order(
        &heading,
        &[
            "<w:pPr>",
            "<w:keepNext/>",
            "<w:spacing ",
            "<w:jc ",
            "<w:outlineLvl ",
            "<w:rPr>",
            "<w:rFonts ",
            "<w:b/>",
            "<w:sz ",
        ],
    );
    let table = style_of(&out, "Table");
    assert_in_order(
        &table,
        &[
            "<w:tblPr>",
            "<w:tblBorders>",
            "<w:tblCellMar>",
            "<w:top w:w=\"40\"",
            "<w:left w:w=\"80\"",
        ],
    );
    let first_row = &table[table.find("w:type=\"firstRow\"").unwrap()..];
    assert_in_order(
        first_row,
        &[
            "<w:tcPr>",
            "<w:tcBorders>",
            "<w:top ",
            "<w:bottom ",
            "<w:shd ",
            "<w:tcMar>",
            "<w:top w:w=\"40\"",
            "<w:left ",
        ],
    );
}

#[test]
fn an_unused_first_paragraph_style_is_passed_over_for_the_body() {
    let inspection = assert_first_paragraph_passed_over(
        "83-first-paragraph-unused",
        "first-paragraph-unused.docx",
    );
    assert_eq!(inspection["roles"]["body"]["name"], "Body Text");

    let template = || fixture_template("first-paragraph-used.docx");
    let out = export_html_from("84-first-paragraph-used", template(), SECTIONS_HTML);
    assert_eq!(out.report.styles["first_paragraph"].name, "First Paragraph");
    let body = out.body();
    assert_eq!(count(&body, "<w:pStyle w:val=\"FirstParagraph\"/>"), 2);
    assert_eq!(count(&body, "<w:pStyle w:val=\"BodyText\"/>"), 1);
    let style = style_of(&out, "FirstParagraph");
    assert!(
        style.contains("<w:i/>") && style.contains("w:before=\"240\""),
        "{style}"
    );
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(
        inspection["roles"]["first_paragraph"]["name"],
        "First Paragraph"
    );

    let long = "A Normal paragraph, long enough to read as prose.";
    let export = |name: &str, body: &str| export_synthetic(name, &first_paragraph_style(""), body);
    let out = export(
        "85-first-paragraph-unused-normal-prose",
        &format!(
            "{}{}",
            spaced_paragraph(None, long, ""),
            spaced_paragraph(None, long, "")
        ),
    );
    assert_eq!(out.report.styles["first_paragraph"].name, "Normal");
    assert_eq!(out.report.styles["first_paragraph"].style_id, None);
    assert!(!out.body().contains("<w:pStyle w:val=\"FirstParagraph\"/>"));
    let out = export("86-first-paragraph-no-prose", "");
    assert_eq!(out.report.styles["first_paragraph"].name, "First Paragraph");
    assert_eq!(
        count(&out.body(), "<w:pStyle w:val=\"FirstParagraph\"/>"),
        2
    );
}

#[test]
fn a_body_look_needs_prose_to_go_by() {
    let template = || {
        Document::open_path_with(
            fixture("body-text-no-prose.docx"),
            &Limits::default(),
            docrs::Tolerance::word(),
        )
        .unwrap()
        .0
    };
    let out = export_html_from("87-body-text-no-prose", template(), SECTIONS_HTML);
    for role in ["body", "first_paragraph", "compact"] {
        assert_eq!(out.report.styles[role].name, "Body Text", "{role}");
        assert!(!out.report.styles[role].created, "{role}");
    }
    let styles = out.part("word/styles.xml");
    assert!(!styles.contains("Template Body Text"), "{styles}");
    assert_eq!(
        style_of(&out, "BodyText"),
        style_xml(&part_xml(&template(), "word/styles.xml"), "BodyText")
    );
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"BodyText\"/>"), 3);
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["roles"]["body"]["name"], "Body Text");
    assert!(
        inspection["lifted"]["body"].is_null(),
        "{}",
        inspection["lifted"]
    );
    assert!(
        inspection["lifted"]["spacing"].is_null(),
        "{}",
        inspection["lifted"]
    );

    let brown = "<w:rPr><w:rFonts w:ascii=\"Trebuchet MS\" w:hAnsi=\"Trebuchet MS\"/>\
        <w:color w:val=\"6B4F2A\"/><w:sz w:val=\"18\"/></w:rPr>";
    let arial_body_text = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
        <w:basedOn w:val=\"Normal\"/><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"20\"/></w:rPr></w:style>";
    let export = |name: &str, styles: &str, text: &str, rpr: &str| {
        let lines: String = (0..3)
            .map(|_| format!("<w:p><w:r>{rpr}<w:t>{text}</w:t></w:r></w:p>"))
            .collect();
        export_synthetic(name, styles, &lines)
    };
    let out = export(
        "88-letterhead-lines",
        arial_body_text,
        "Acme Wealth, 1 Main Street",
        brown,
    );
    assert_eq!(out.report.styles["body"].name, "Body Text");
    assert!(!out.report.styles["body"].created);
    assert!(!out.part("word/styles.xml").contains("Trebuchet"));
    let out = export(
        "89-prose-in-a-look-of-its-own",
        arial_body_text,
        "A paragraph of advice long enough to read as prose.",
        brown,
    );
    assert_eq!(out.report.styles["body"].name, "Template Body Text");
    assert!(style_rpr(&out, "TemplateBodyText").contains("Trebuchet"));
    let spacer = "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
        <w:basedOn w:val=\"Normal\"/><w:rPr><w:sz w:val=\"12\"/></w:rPr></w:style>";
    let out = export(
        "90-spacer-beside-short-lines",
        spacer,
        "Acme Wealth, 1 Main Street",
        "",
    );
    assert_eq!(out.report.styles["body"].name, "Body Text");
    let out = export(
        "91-spacer-beside-prose",
        spacer,
        "A Normal paragraph, long enough to read as prose.",
        "",
    );
    assert_eq!(out.report.styles["body"].name, "Normal");
}

#[test]
fn a_first_paragraph_holding_only_a_sample_label_is_not_used() {
    assert_first_paragraph_passed_over(
        "92-first-paragraph-sample-label",
        "first-paragraph-sample-label.docx",
    );

    let out = export_synthetic(
        "93-sample-labels-only",
        &format!("{BOOKMAN_BODY_TEXT}{}", first_paragraph_style("")),
        &format!(
            "{}{}",
            styled_paragraph("FirstParagraph", "First Paragraph.", ""),
            styled_paragraph("BodyText", "Body Text.", "")
        ),
    );
    assert_eq!(out.report.styles["first_paragraph"].name, "First Paragraph");
    assert_eq!(
        count(&out.body(), "<w:pStyle w:val=\"FirstParagraph\"/>"),
        2
    );
}

const LISTS_HTML: &str = "<h1>Heading one</h1>\
    <p>First paragraph after a heading, long enough to read as body text.</p>\
    <ul><li><p>A bullet point in the export.</p></li><li><p>Another bullet point in the export.</p></li></ul>\
    <h2>Heading two</h2><p>Body text under heading two, long enough to read as body text.</p>\
    <h3>Heading three</h3><p>Body text under heading three, long enough to read as body text.</p>\
    <h4>Heading four</h4><p>Body text under heading four, long enough to read as body text.</p>";

#[test]
fn a_body_text_holding_only_steps_is_not_the_body() {
    let template = || fixture_template("body-text-steps-only.docx");
    let out = export_html_from("94-body-text-steps-only", template(), LISTS_HTML);
    for role in ["body", "first_paragraph", "compact"] {
        assert_eq!(out.report.styles[role].name, "Normal", "{role}");
        assert_eq!(out.report.styles[role].style_id, None, "{role}");
    }
    assert!(!out.body().contains("BodyText"), "{}", out.body());
    assert_eq!(
        style_of(&out, "BodyText"),
        style_xml(&part_xml(&template(), "word/styles.xml"), "BodyText")
    );
    let inspection = docrs::markdown::inspect(&template(), &MarkdownOptions::default()).unwrap();
    assert_eq!(inspection["roles"]["body"]["name"], "Normal");

    let prose = "A Body Text paragraph, long enough to read as the prose of the advice.";
    let out = export_synthetic(
        "95-body-text-prose-and-steps",
        BOOKMAN_BODY_TEXT,
        &format!(
            "{}{}{}{}",
            spaced_paragraph(None, prose, ""),
            styled_paragraph("BodyText", prose, ""),
            styled_paragraph("BodyText", "Review the following:", ""),
            styled_paragraph("BodyText", "Do you wish to proceed?", "")
        ),
    );
    assert_eq!(out.report.styles["body"].name, "Body Text");
}

const BULLET_AND_DECIMAL_NUMBERING: &str = "<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/>\
    <w:lvlText w:val=\"\u{2022}\"/><w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr></w:lvl></w:abstractNum>\
    <w:abstractNum w:abstractNumId=\"1\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/>\
    <w:lvlText w:val=\"%1.\"/><w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr></w:lvl></w:abstractNum>\
    <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>";

fn list_style(id: &str, name: &str, num_id: u8) -> String {
    format!(
        "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/>\
         <w:pPr><w:numPr><w:numId w:val=\"{num_id}\"/></w:numPr></w:pPr>\
         <w:rPr><w:rFonts w:asciiTheme=\"minorHAnsi\" w:hAnsiTheme=\"minorHAnsi\"/></w:rPr></w:style>"
    )
}

fn list_item(style: &str, num_id: u8, text: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{num_id}\"/></w:numPr></w:pPr>\
         <w:r><w:t>{text}</w:t></w:r></w:p>"
    )
}

fn lists_with_reference_ids(name: &str, one: &str, two: &str, extra_num: &str) -> (String, String) {
    let numbering = BULLET_AND_DECIMAL_NUMBERING
        .replace("w:numId=\"1\"", &format!("w:numId=\"{one}\""))
        .replace("w:numId=\"2\"", &format!("w:numId=\"{two}\""))
        + extra_num;
    let style = |id: &str, name: &str, num_id: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/>\
             <w:pPr><w:numPr><w:numId w:val=\"{num_id}\"/></w:numPr></w:pPr></w:style>"
        )
    };
    let template = synthetic(Synthetic {
        styles: &(style("ListBullet", "List Bullet", one)
            + &style("ListNumber", "List Number", two)),
        numbering: &numbering,
        ..Synthetic::default()
    });
    let out = export_with(
        name,
        "- A bullet\n- Another bullet\n\n1. A step\n2. Another step\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    (out.part("word/numbering.xml"), out.body())
}

#[test]
fn a_reference_with_unicode_digit_or_lowest_i64_numbering_ids_converts_as_with_ascii_ids() {
    let ascii = lists_with_reference_ids("98-reference-ids-ascii", "1", "2", "");
    let arabic_indic =
        lists_with_reference_ids("98-reference-ids-arabic-indic", "\u{661}", "\u{662}", "");
    let ascii_digits = |text: &str| text.replace('\u{661}', "1").replace('\u{662}', "2");
    assert_eq!(
        num_ids_in_order(&ascii.0).len(),
        num_ids_in_order(&arabic_indic.0).len()
    );
    assert_eq!(ascii_digits(&arabic_indic.0), ascii.0);
    assert_eq!(ascii_digits(&arabic_indic.1), ascii.1);

    let lowest = "<w:num w:numId=\"-9223372036854775808\"><w:abstractNumId w:val=\"0\"/></w:num>";
    let (numbering, _) = lists_with_reference_ids("98-reference-ids-lowest", "1", "2", lowest);
    assert_eq!(
        num_ids_in_order(&numbering)[..3],
        ["1", "2", "-9223372036854775808"]
    );
}

#[test]
fn an_unused_list_style_takes_the_sample_lists_font_and_size() {
    let template = || fixture_template("theme-default-list-bullet-and-heading-4.docx");
    let out = export_html_from("96-theme-default-list-bullet", template(), LISTS_HTML);
    assert_eq!(out.report.styles["list_bullet"].name, "List Bullet");
    assert_eq!(
        style_rpr(&out, "ListBullet"),
        "<w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:sz w:val=\"22\"/></w:rPr>"
    );
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"ListBullet\"/>"), 2);

    let list_paragraph = "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/>\
        <w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"720\"/></w:pPr>\
        <w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:sz w:val=\"24\"/></w:rPr></w:style>";
    let template = synthetic(Synthetic {
        styles: &format!(
            "{list_paragraph}{}{}",
            list_style("ListBullet", "List Bullet", 1),
            list_style("ListNumber", "List Number", 2)
        ),
        body: &format!(
            "{}{}{}",
            list_item(
                "ListParagraph",
                2,
                "The first numbered step in the template."
            ),
            list_item(
                "ListParagraph",
                2,
                "The second numbered step in the template."
            ),
            list_item(
                "ListBullet",
                1,
                "A bullet in the template's own List Bullet."
            )
        ),
        numbering: BULLET_AND_DECIMAL_NUMBERING,
        ..Synthetic::default()
    });
    let out = export_with(
        "97-list-number-from-samples",
        "- A bullet\n- Another bullet\n\n1. A step\n2. Another step\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(
        style_rpr(&out, "ListNumber"),
        "<w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:sz w:val=\"24\"/></w:rPr>"
    );
    assert_eq!(
        style_rpr(&out, "ListBullet"),
        "<w:rPr><w:rFonts w:asciiTheme=\"minorHAnsi\" w:hAnsiTheme=\"minorHAnsi\"/></w:rPr>"
    );
}

#[test]
fn a_list_style_another_role_is_mapped_to_keeps_its_definition() {
    let list_paragraph = "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/>\
        <w:basedOn w:val=\"Normal\"/><w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:sz w:val=\"24\"/></w:rPr></w:style>";
    let styles = format!(
        "{list_paragraph}{}",
        list_style("ListNumber", "List Number", 2)
    );
    let body = list_item("ListParagraph", 2, "A numbered step in the template.");
    let export = |name: &str, options: &MarkdownOptions| {
        let template = synthetic(Synthetic {
            styles: &styles,
            body: &body,
            numbering: BULLET_AND_DECIMAL_NUMBERING,
            ..Synthetic::default()
        });
        export_with(
            name,
            "1. A step\n2. Another step\n",
            Some(template),
            options,
        )
    };
    let lifted = export("119-list-look-lifted", &MarkdownOptions::default());
    assert!(style_rpr(&lifted, "ListNumber").contains("Georgia"));
    let mut shared = MarkdownOptions::default();
    shared
        .style_map
        .insert(Role::Definition, "List Number".into());
    let kept = export("119-list-look-kept-out", &shared);
    assert_eq!(
        style_rpr(&kept, "ListNumber"),
        "<w:rPr><w:rFonts w:asciiTheme=\"minorHAnsi\" w:hAnsiTheme=\"minorHAnsi\"/></w:rPr>"
    );
}

#[test]
fn an_unused_heading_on_the_theme_font_follows_the_levels_in_use() {
    let template = || fixture_template("theme-default-list-bullet-and-heading-4.docx");
    let out = export_html_from("98-theme-default-heading-4", template(), LISTS_HTML);
    let rpr = style_rpr(&out, "Heading4");
    assert!(
        rpr.contains("w:ascii=\"Arial\"")
            && rpr.contains("w:hAnsi=\"Arial\"")
            && !rpr.contains("Theme=")
            && rpr.contains("<w:i/>")
            && rpr.contains("<w:color w:val=\"2F5496\"/>"),
        "{rpr}"
    );
    let template_styles = part_xml(&template(), "word/styles.xml");
    for id in ["Heading1", "Heading2", "Heading3"] {
        assert_eq!(style_of(&out, id), style_xml(&template_styles, id), "{id}");
    }

    let heading = |level: u8, rfonts: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{level}\"><w:name w:val=\"heading {level}\"/>\
             <w:basedOn w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr>{rfonts}<w:b/></w:rPr></w:style>",
            level - 1
        )
    };
    let theme = "<w:rFonts w:asciiTheme=\"majorHAnsi\" w:hAnsiTheme=\"majorHAnsi\"/>";
    let template = synthetic(Synthetic {
        styles: &format!(
            "{}{}{}{}{}",
            heading(1, "<w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/>"),
            heading(2, theme),
            heading(3, "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/>"),
            heading(4, theme),
            heading(5, theme)
        ),
        body: &format!(
            "{}{}",
            styled_paragraph("Heading1", "Sample heading one", ""),
            styled_paragraph("Heading4", "Sample heading four", "")
        ),
        ..Synthetic::default()
    });
    let out = export_with(
        "99-heading-levels-follow-the-nearest-in-use",
        "# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\nText.\n",
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(
        style_rpr(&out, "Heading2"),
        "<w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:b/></w:rPr>"
    );
    for id in ["Heading3", "Heading4", "Heading5"] {
        let expected = if id == "Heading3" {
            "<w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:b/></w:rPr>".to_string()
        } else {
            format!("<w:rPr>{theme}<w:b/></w:rPr>")
        };
        assert_eq!(style_rpr(&out, id), expected, "{id}");
    }
}

fn section_stories(out: &Export) -> (bool, BTreeMap<(String, String), String>) {
    let body = out.part("word/document.xml");
    let sect_pr = &body[body.rfind("<w:sectPr").unwrap()..];
    let rels = out.part("word/_rels/document.xml.rels");
    let attr = |element: &str, name: &str| {
        let key = format!("{name}=\"");
        let at = element.find(&key).unwrap() + key.len();
        element[at..at + element[at..].find('"').unwrap()].to_string()
    };
    let mut stories = BTreeMap::new();
    for element in sect_pr.split('<') {
        let Some(story) = ["header", "footer"]
            .into_iter()
            .find(|story| element.starts_with(&format!("w:{story}Reference")))
        else {
            continue;
        };
        let r_id = attr(element, "r:id");
        let rel = rels
            .split("<Relationship ")
            .find(|rel| rel.contains(&format!("Id=\"{r_id}\"")))
            .unwrap();
        let part = out.part(&format!("word/{}", attr(rel, "Target")));
        let text: String = part
            .match_indices("<w:t")
            .filter(|(at, _)| matches!(part[at + 4..].chars().next(), Some('>' | ' ')))
            .map(|(at, _)| {
                let rest = &part[at..];
                let open = rest.find('>').unwrap() + 1;
                rest[open..open + rest[open..].find('<').unwrap()].to_string()
            })
            .collect();
        stories.insert((story.to_string(), attr(element, "w:type")), text);
    }
    (sect_pr.contains("<w:titlePg/>"), stories)
}

fn stories_of(entries: &[(&str, &str, &str)]) -> BTreeMap<(String, String), String> {
    entries
        .iter()
        .map(|(story, kind, text)| ((story.to_string(), kind.to_string()), text.to_string()))
        .collect()
}

#[test]
fn page_one_shows_what_the_templates_page_one_shows() {
    let export = |name: &str, fixture: &str| {
        section_stories(&export_html_from(
            name,
            fixture_template(fixture),
            SECTIONS_HTML,
        ))
    };
    let (title_page, stories) = export(
        "100-first-page-header-in-first-section",
        "first-page-header-in-first-section.docx",
    );
    assert!(title_page);
    assert_eq!(
        stories,
        stories_of(&[
            ("header", "first", "PAGE 1 LOGO"),
            ("footer", "first", "Page 1 footer"),
            ("footer", "default", "Body footer"),
        ])
    );
    let (title_page, stories) = export(
        "101-default-header-differs-by-section",
        "default-header-differs-by-section.docx",
    );
    assert!(title_page);
    assert_eq!(
        stories,
        stories_of(&[
            ("header", "first", "PAGE 1 LOGO"),
            ("footer", "first", "Page 1 footer"),
            ("header", "default", "Body header"),
            ("footer", "default", "Body footer"),
        ])
    );
    let (title_page, stories) = export(
        "102-title-page-only-in-last-section",
        "title-page-only-in-last-section.docx",
    );
    assert!(!title_page);
    assert_eq!(
        stories,
        stories_of(&[
            ("header", "default", "PAGE 1 BANNER"),
            ("footer", "default", "Body footer"),
        ])
    );
    let inspection = docrs::markdown::inspect(
        &fixture_template("default-header-differs-by-section.docx"),
        &MarkdownOptions::default(),
    )
    .unwrap();
    assert_eq!(inspection["section"]["title_page"], true);
    let shown = &inspection["section"]["headers_footers"];
    assert_eq!(shown["header"]["first"]["inherited"], true);
    assert_eq!(shown["header"]["default"]["inherited"], false);
    assert!(
        inspection["problems"]
            .to_string()
            .contains("multiple_sections"),
        "{inspection}"
    );
}

const TABLE_TEXT_HTML: &str = "<h1>Heading one</h1>\
    <p>Body text, long enough to read as the prose of a real advice document.</p>\
    <table><tbody><tr><th><p>Asset</p></th><th><p>Balance</p></th></tr>\
    <tr><td><p>Superannuation</p></td><td><p>$250,000</p></td></tr>\
    <tr><td><p>Cash</p></td><td><p>$40,000</p></td></tr></tbody></table>\
    <p>More body text after the table, long enough to read as prose.</p>";

fn header_row(out: &Export) -> (String, String) {
    let body = out.body();
    let header = body[body.find("<w:tr>").unwrap()..body.find("</w:tr>").unwrap()].to_string();
    (header, body)
}

fn inspect_default(document: &Document) -> serde_json::Value {
    docrs::markdown::inspect(document, &MarkdownOptions::default()).unwrap()
}

#[test]
fn table_cells_take_the_templates_own_table_text_styles() {
    let out = export_html_from(
        "103-table-cell-styles",
        fixture_template("table-cell-styles.docx"),
        TABLE_TEXT_HTML,
    );
    assert_eq!(out.report.styles["table_header"].name, "Table Header");
    assert_eq!(
        out.report.styles["table_contents"].name,
        "Table Normal Body"
    );
    assert_eq!(out.report.styles["table"].name, "Table Grid");
    assert!(
        out.report.created_styles.is_empty(),
        "{:?}",
        out.report.created_styles
    );
    let (header, body) = header_row(&out);
    assert_eq!(
        count(&header, "<w:pStyle w:val=\"TableHeader\"/>"),
        2,
        "{header}"
    );
    assert_eq!(count(&body, "<w:pStyle w:val=\"TableNormalBody\"/>"), 4);
    assert!(!body.contains("TableContents"));
    let mut options = MarkdownOptions::default();
    options
        .style_map
        .insert(Role::TableHeader, "Table Normal Body".into());
    let out = export_html_with(
        "103-table-cell-styles-mapped",
        fixture_template("table-cell-styles.docx"),
        TABLE_TEXT_HTML,
        &options,
    );
    assert_eq!(out.report.styles["table_header"].name, "Table Normal Body");
    assert_eq!(
        count(&header_row(&out).0, "<w:pStyle w:val=\"TableNormalBody\"/>"),
        2
    );
    let roles = role_styles(
        &fixture_template("table-cell-styles.docx"),
        &Default::default(),
    )
    .unwrap();
    let header = roles
        .iter()
        .find(|(role, _)| *role == Role::TableHeader)
        .and_then(|(_, style)| style.clone())
        .unwrap();
    assert_eq!(header.name, "Table Header");
    let inspection = inspect_default(&fixture_template("table-cell-styles.docx"));
    assert_eq!(inspection["roles"]["table_header"]["name"], "Table Header");
    assert_eq!(
        inspection["lifted"]["table"]["cell_styles"]["header"],
        "TableHeader"
    );
    assert_eq!(
        inspection["lifted"]["table"]["cell_styles"]["body"],
        "TableNormalBody"
    );
}

#[test]
fn a_table_heading_no_sample_header_is_in_takes_their_look_and_alignment() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Compact\"><w:name w:val=\"Compact\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:spacing w:before=\"36\" w:after=\"36\"/></w:pPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"TableContents\"><w:name w:val=\"Table Contents\"/><w:basedOn w:val=\"Normal\"/></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"TableContents\"/>\
        <w:pPr><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>";
    let cell = |text: &str, tc_pr: &str, r_pr: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/>{tc_pr}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr>\
             <w:r><w:rPr>{r_pr}</w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>"
        )
    };
    let navy = format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"000080\"/>{CENTRED}");
    let white = "<w:b/><w:color w:val=\"FFFFFF\"/>";
    let rows = [
        format!(
            "<w:tr>{}{}</w:tr>",
            cell("Head", &navy, white),
            cell("Head", &navy, white)
        ),
        format!(
            "<w:tr>{}{}</w:tr>",
            cell("Cell", "", ""),
            cell("Cell", "", "")
        ),
        format!(
            "<w:tr>{}{}</w:tr>",
            cell("Cell", "", ""),
            cell("Cell", "", "")
        ),
    ];
    let out = export_html_from(
        "110-unused-table-heading",
        synthetic(Synthetic {
            styles,
            body: &sample_table(None, &rows),
            ..Synthetic::default()
        }),
        TABLE_TEXT_HTML,
    );
    assert_eq!(out.report.styles["table_contents"].name, "Table Contents");
    let header = &out.report.styles["table_header"];
    assert_eq!(
        (header.name.as_str(), header.created),
        ("Table Heading", false)
    );
    let heading = style_of(&out, "TableHeading");
    assert!(
        !heading.contains("<w:jc") && heading.contains("<w:b/><w:color w:val=\"FFFFFF\"/>"),
        "{heading}"
    );
    let contents = style_of(&out, "TableContents");
    assert!(
        contents.contains("<w:spacing w:before=\"36\" w:after=\"36\"/>"),
        "{contents}"
    );
    assert!(!out.body().contains("<w:jc"));
    assert!(!style_of(&out, "Compact").contains("FFFFFF"));
    assert_eq!(
        count(&header_row(&out).0, "<w:pStyle w:val=\"TableHeading\"/>"),
        2
    );
    let table = style_of(
        &out,
        out.report.styles["table"].style_id.as_deref().unwrap(),
    );
    assert!(table.contains(&format!("{navy}</w:tcPr>")), "{table}");
}

const LIST_AND_TABLE_HTML: &str = "<h2>Review notes</h2>\
    <p>An ordinary body paragraph with enough words to count as the prose of a document.</p>\
    <ul><li><p>First point</p></li><li><p>Second point</p></li></ul>\
    <table><tbody><tr><th><p>Item</p></th><th><p>Detail</p></th></tr>\
    <tr><td><p>One</p></td><td><p>The first row</p></td></tr>\
    <tr><td><p>Two</p></td><td><p>The second row</p></td></tr></tbody></table>";

const TABLE_THEN_LIST_HTML: &str = "<table><tbody><tr><th><p>Item</p></th><th><p>Detail</p></th></tr>\
    <tr><td><p>One</p></td><td><p>The first row</p></td></tr></tbody></table>\
    <ul><li><p>First point</p></li><li><p>Second point</p></li></ul>";

const YELLOW: &str = "<w:color w:val=\"F1C400\" w:themeColor=\"accent2\"/>";

fn paragraph_style(body: &str, text: &str) -> String {
    let at = body
        .find(&format!(">{text}</w:t>"))
        .unwrap_or_else(|| panic!("no paragraph reading {text}"));
    let paragraph = &body[body[..at].rfind("<w:p>").unwrap()..at];
    let key = "<w:pStyle w:val=\"";
    let start = paragraph
        .find(key)
        .map_or(paragraph.len(), |s| s + key.len());
    paragraph[start..].split('"').next().unwrap().to_string()
}

fn assert_lists_black_and_headers_yellow(out: &Export, header_style: &str) {
    let compact = style_of(out, "Compact");
    assert!(
        compact.contains("<w:color w:val=\"000000\"/>") && !compact.contains("F1C400"),
        "{compact}"
    );
    let heading = style_of(out, header_style);
    assert!(
        heading.contains("<w:basedOn w:val=\"Compact\"/>") && heading.contains(YELLOW),
        "{heading}"
    );
    let body = out.body();
    for (text, style) in [
        ("First point", "Compact"),
        ("Second point", "Compact"),
        ("Item", header_style),
        ("Detail", header_style),
        ("One", "TableContents"),
    ] {
        assert_eq!(paragraph_style(&body, text), style, "{text}");
    }
    assert!(!body.contains("<w:color "), "{body}");
    assert_eq!(out.report.styles["compact"].name, "Compact");
}

fn role_style(template: &Document, role: Role) -> Option<docrs::markdown::RoleStyle> {
    role_styles(template, &Default::default())
        .unwrap()
        .into_iter()
        .find(|(r, _)| *r == role)
        .and_then(|(_, style)| style)
}

#[test]
fn a_header_look_stays_out_of_a_style_the_lists_use() {
    let template = || fixture_template("cell-look-shared-style.docx");
    let out = export_html_from(
        "111-cell-look-shared-style",
        template(),
        LIST_AND_TABLE_HTML,
    );
    assert_lists_black_and_headers_yellow(&out, "TableHeading");
    let header = &out.report.styles["table_header"];
    assert_eq!(
        (header.name.as_str(), header.created),
        ("Table Heading", true)
    );
    assert_eq!(out.report.created_styles, ["Table Heading"]);
    assert_eq!(
        role_style(&template(), Role::Compact).unwrap().name,
        "Compact"
    );
    assert_eq!(role_style(&template(), Role::TableHeader), None);
    let inspection = inspect_default(&template());
    assert_eq!(inspection["roles"]["compact"]["name"], "Compact");
    assert_eq!(inspection["roles"]["table_header"]["name"], "Table Heading");
    assert_eq!(inspection["roles"]["table_header"]["created"], true);
    let table = &inspection["lifted"]["table"];
    assert_eq!(table["cell_styles"]["header"], "Compact");
    assert_eq!(table["cell_text"]["header"]["color"], "F1C400");
}

#[test]
fn a_table_heading_the_sample_header_cells_do_not_wear_is_the_header_style() {
    let template = || fixture_template("cell-look-unused-table-heading.docx");
    let out = export_html_from(
        "112-cell-look-unused-table-heading",
        template(),
        LIST_AND_TABLE_HTML,
    );
    assert_lists_black_and_headers_yellow(&out, "TableHeading");
    let header = &out.report.styles["table_header"];
    assert_eq!(
        (header.name.as_str(), header.created),
        ("Table Heading", false)
    );
    assert!(out.report.created_styles.is_empty());
    assert_eq!(
        role_style(&template(), Role::TableHeader).unwrap().name,
        "Table Heading"
    );
    let inspection = inspect_default(&template());
    assert_eq!(inspection["roles"]["table_header"]["name"], "Table Heading");
    assert_eq!(inspection["roles"]["table_header"]["created"], false);
    assert_eq!(inspection["created_styles"], serde_json::json!([]));
}

#[test]
fn cell_looks_resolve_alike_whichever_role_comes_first() {
    for fixture in [
        "cell-look-shared-style.docx",
        "cell-look-unused-table-heading.docx",
    ] {
        let list_first = export_html_from(
            "113-list-first",
            fixture_template(fixture),
            LIST_AND_TABLE_HTML,
        );
        let table_first = export_html_from(
            "113-table-first",
            fixture_template(fixture),
            TABLE_THEN_LIST_HTML,
        );
        for role in ["compact", "table_contents", "table_header"] {
            assert_eq!(
                list_first.report.styles[role], table_first.report.styles[role],
                "{fixture}: {role}"
            );
        }
        for id in ["Compact", "TableContents", "TableHeading"] {
            assert_eq!(
                style_of(&list_first, id),
                style_of(&table_first, id),
                "{fixture}: {id}"
            );
        }
        assert_lists_black_and_headers_yellow(&table_first, "TableHeading");
    }
}

#[test]
fn a_cell_look_stays_out_of_a_style_the_template_writes_notes_or_text_in() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"CellHead\"><w:name w:val=\"Cell Head\"/><w:basedOn w:val=\"Normal\"/></w:style>";
    let cell = |text: &str, r_pr: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
            styled_paragraph("CellHead", text, r_pr)
        )
    };
    let red = "<w:rPr><w:color w:val=\"C00000\"/></w:rPr>";
    let rows = [
        format!("<w:tr>{}{}</w:tr>", cell("Head", red), cell("Head", red)),
        row(&["Cell", "Cell"], "", ""),
    ];
    let export = |name: &str, text: &str, footnotes: Option<&str>| {
        let body = format!("{}{text}", sample_table(None, &rows));
        let template = synthetic(Synthetic {
            styles,
            body: &body,
            footnotes,
            ..Synthetic::default()
        });
        export_html_from(name, template, TABLE_TEXT_HTML)
    };
    let cells_only = export("114-cell-only-style", "", None);
    assert_eq!(cells_only.report.styles["table_header"].name, "Cell Head");
    assert!(style_of(&cells_only, "CellHead").contains("C00000"));
    let line = styled_paragraph("CellHead", "A line of text in the cells' style", "");
    let note = format!("<w:footnote w:id=\"2\">{line}</w:footnote>");
    for (name, out) in [
        ("text", export("114-cell-style-in-text", &line, None)),
        (
            "a footnote",
            export("114-cell-style-in-note", "", Some(&note)),
        ),
    ] {
        let header = &out.report.styles["table_header"];
        assert_eq!(
            (header.name.as_str(), header.created),
            ("Table Heading", true),
            "{name}"
        );
        assert!(!style_of(&out, "CellHead").contains("C00000"), "{name}");
        let created = style_of(&out, "TableHeading");
        assert!(
            created.contains("<w:basedOn w:val=\"CellHead\"/>") && created.contains("C00000"),
            "{name}: {created}"
        );
    }
}

fn table_with_header_cells(style: &str, r_pr: &str) -> String {
    let cell = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        styled_paragraph(style, "Head", r_pr)
    );
    sample_table(
        None,
        &[
            format!("<w:tr>{cell}{cell}</w:tr>"),
            row(&["Cell", "Cell"], "", ""),
        ],
    )
}

#[test]
fn a_table_header_the_sample_cells_wear_beats_a_table_heading_also_defined() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"Normal\"/></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"TableHeader\"><w:name w:val=\"Table Header\"/><w:basedOn w:val=\"Normal\"/>\
        <w:rPr><w:b/><w:color w:val=\"00AA00\"/></w:rPr></w:style>";
    for (name, typed) in [("plain", ""), ("typed", "<w:rPr><w:i/></w:rPr>")] {
        let template = || {
            synthetic(Synthetic {
                styles,
                body: &table_with_header_cells("TableHeader", typed),
                ..Synthetic::default()
            })
        };
        let out = export_html_from("116-both-header-styles", template(), TABLE_TEXT_HTML);
        assert_eq!(
            out.report.styles["table_header"].name, "Table Header",
            "{name}"
        );
        assert_eq!(
            count(&header_row(&out).0, "<w:pStyle w:val=\"TableHeader\"/>"),
            2,
            "{name}"
        );
        let worn = style_of(&out, "TableHeader");
        assert!(
            worn.contains("<w:color w:val=\"00AA00\"/>"),
            "{name}: {worn}"
        );
        assert_eq!(worn.contains("<w:i/>"), !typed.is_empty(), "{name}: {worn}");
        assert!(
            !style_of(&out, "TableHeading").contains("<w:rPr>"),
            "{name}"
        );
        assert_eq!(
            role_style(&template(), Role::TableHeader).unwrap().name,
            "Table Header",
            "{name}"
        );
    }
}

const CENTRED_TABLE_HEADING: &str = "<w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:jc w:val=\"center\"/></w:pPr></w:style>";
const SPACED_COMPACT: &str = "<w:style w:type=\"paragraph\" w:styleId=\"Compact\"><w:name w:val=\"Compact\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"36\" w:after=\"36\"/></w:pPr></w:style>";

#[derive(Clone, Copy)]
struct SampleCells<'a> {
    style: &'a str,
    p_pr: &'a str,
    r_pr: &'a str,
}

fn sample_cells_row(cells: &[(&SampleCells<'_>, &str)]) -> String {
    let cells: String = cells
        .iter()
        .map(|(cell, text)| {
            let style = match cell.style {
                "" => String::new(),
                style => format!("<w:pStyle w:val=\"{style}\"/>"),
            };
            format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr><w:p><w:pPr>{style}{}</w:pPr>\
                 <w:r><w:rPr>{}</w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>",
                cell.p_pr, cell.r_pr
            )
        })
        .collect();
    format!("<w:tr>{cells}</w:tr>")
}

fn export_with_sample_cells(
    name: &str,
    template: Synthetic<'_>,
    head: SampleCells<'_>,
    body: SampleCells<'_>,
) -> Export {
    let table = sample_table(
        None,
        &[
            sample_cells_row(&[(&head, "Head"), (&head, "Head")]),
            sample_cells_row(&[(&body, "Cell"), (&body, "Cell")]),
        ],
    );
    let template = synthetic(Synthetic {
        body: &table,
        ..template
    });
    export_html_from(name, template, TABLE_TEXT_HTML)
}

fn header_style(out: &Export) -> (String, String) {
    let header = &out.report.styles["table_header"];
    let id = header.style_id.clone().unwrap_or_default();
    (header.name.clone(), style_of(out, &id))
}

const BOLD: &str = "<w:b/>";
const PLAIN_CELLS: SampleCells<'static> = SampleCells {
    style: "",
    p_pr: "",
    r_pr: "",
};

#[test]
fn a_centred_table_heading_leaves_unstyled_sample_headers_left_aligned() {
    for p_pr in ["", "<w:jc w:val=\"left\"/>"] {
        let out = export_with_sample_cells(
            "120-unstyled-header-cells",
            Synthetic {
                styles: CENTRED_TABLE_HEADING,
                ..Synthetic::default()
            },
            SampleCells {
                p_pr,
                r_pr: BOLD,
                ..PLAIN_CELLS
            },
            PLAIN_CELLS,
        );
        let (name, style) = header_style(&out);
        assert_eq!(name, "Table Heading");
        assert!(!style.contains("center") && style.contains(BOLD), "{style}");
        assert!(
            !out.part("word/styles.xml")
                .contains("<w:jc w:val=\"center\"/>")
        );
    }
}

#[test]
fn a_table_heading_other_text_wears_is_passed_over_when_its_alignment_differs() {
    let styles = format!("{SPACED_COMPACT}{CENTRED_TABLE_HEADING}");
    let footer = styled_paragraph("TableHeading", "Centred footer label", "");
    let out = export_with_sample_cells(
        "121-table-heading-in-footer",
        Synthetic {
            styles: &styles,
            footer: Some(&footer),
            ..Synthetic::default()
        },
        SampleCells {
            style: "Compact",
            ..PLAIN_CELLS
        },
        PLAIN_CELLS,
    );
    let (name, style) = header_style(&out);
    assert_eq!(name, "Compact");
    assert!(!style.contains("<w:jc"), "{style}");
    assert!(style_of(&out, "TableHeading").contains("<w:jc w:val=\"center\"/>"));
}

#[test]
fn a_table_heading_based_on_table_contents_does_not_pass_the_body_look_to_headers() {
    let styles = format!(
        "{SPACED_COMPACT}<w:style w:type=\"paragraph\" w:styleId=\"TableContents\"><w:name w:val=\"Table Contents\"/><w:basedOn w:val=\"Normal\"/></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"TableContents\"/></w:style>"
    );
    let out = export_with_sample_cells(
        "122-heading-based-on-contents",
        Synthetic {
            styles: &styles,
            ..Synthetic::default()
        },
        SampleCells {
            style: "Compact",
            r_pr: BOLD,
            ..PLAIN_CELLS
        },
        SampleCells {
            style: "Compact",
            r_pr: "<w:color w:val=\"C00000\"/><w:sz w:val=\"16\"/>",
            ..PLAIN_CELLS
        },
    );
    assert!(style_of(&out, "TableContents").contains("C00000"));
    let (name, style) = header_style(&out);
    assert_eq!(name, "Template Table Heading");
    assert!(
        style.contains("<w:basedOn w:val=\"Compact\"/>") && style.contains(BOLD),
        "{style}"
    );
}

#[test]
fn a_direct_alignment_reaches_table_contents_only_when_every_sample_cell_has_it() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Compact\"><w:name w:val=\"Compact\"/><w:basedOn w:val=\"Normal\"/></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"TableContents\"><w:name w:val=\"Table Contents\"/><w:basedOn w:val=\"Normal\"/></w:style>";
    let left = SampleCells {
        style: "Compact",
        ..PLAIN_CELLS
    };
    let right = SampleCells {
        p_pr: "<w:jc w:val=\"right\"/>",
        ..left
    };
    for (name, first, aligned) in [
        ("figures column", &left, false),
        ("every cell", &right, true),
    ] {
        let table = sample_table(
            None,
            &[
                sample_cells_row(&[(&left, "Asset"), (&left, "Balance")]),
                sample_cells_row(&[(first, "Cash"), (&right, "$250,000.00")]),
            ],
        );
        let template = synthetic(Synthetic {
            styles,
            body: &table,
            ..Synthetic::default()
        });
        let out = export_html_from("123-right-aligned-figures", template, TABLE_TEXT_HTML);
        assert_eq!(
            out.report.styles["table_contents"].name, "Table Contents",
            "{name}"
        );
        assert_eq!(
            style_of(&out, "TableContents").contains("<w:jc w:val=\"right\"/>"),
            aligned,
            "{name}"
        );
    }
}

#[test]
fn a_table_heading_that_inherits_spacing_the_sample_lacks_is_passed_over() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Compact\"><w:name w:val=\"Compact\"/><w:basedOn w:val=\"Normal\"/></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Base\"><w:name w:val=\"Base\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:spacing w:after=\"60\" w:line=\"300\" w:lineRule=\"auto\"/></w:pPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"Base\"/></w:style>";
    let compact = SampleCells {
        style: "Compact",
        ..PLAIN_CELLS
    };
    let out = export_with_sample_cells(
        "124-inherited-spacing",
        Synthetic {
            styles,
            ppr_default: "<w:spacing w:after=\"200\" w:line=\"276\" w:lineRule=\"auto\"/>",
            ..Synthetic::default()
        },
        SampleCells {
            r_pr: BOLD,
            ..compact
        },
        compact,
    );
    assert!(!style_of(&out, "TableHeading").contains("<w:pPr>"));
    let (name, style) = header_style(&out);
    assert_eq!(name, "Template Table Heading");
    assert!(
        style.contains("<w:basedOn w:val=\"Compact\"/>") && !style.contains("<w:spacing"),
        "{style}"
    );
}

#[test]
fn a_table_heading_a_footer_style_is_based_on_keeps_its_definition() {
    let styles = format!(
        "{SPACED_COMPACT}{CENTRED_TABLE_HEADING}<w:style w:type=\"paragraph\" w:styleId=\"FooterLabel\">\
         <w:name w:val=\"Footer Label\"/><w:basedOn w:val=\"TableHeading\"/></w:style>"
    );
    let footer = styled_paragraph("FooterLabel", "Centred footer label", "");
    let compact = SampleCells {
        style: "Compact",
        ..PLAIN_CELLS
    };
    let out = export_with_sample_cells(
        "125-footer-style-based-on-heading",
        Synthetic {
            styles: &styles,
            footer: Some(&footer),
            ..Synthetic::default()
        },
        SampleCells {
            r_pr: "<w:b/><w:color w:val=\"C00000\"/>",
            ..compact
        },
        compact,
    );
    let kept = style_of(&out, "TableHeading");
    assert!(
        kept.contains("<w:jc w:val=\"center\"/>") && !kept.contains("C00000"),
        "{kept}"
    );
    let (name, style) = header_style(&out);
    assert_eq!(name, "Template Table Heading");
    assert!(style.contains("C00000"), "{style}");
}

#[test]
fn thousands_of_styles_based_on_the_cells_style_are_checked_once() {
    let derived: String = (0..3000)
        .map(|n| {
            format!(
                "<w:style w:type=\"paragraph\" w:styleId=\"Derived{n}\"><w:name w:val=\"Derived {n}\"/><w:basedOn w:val=\"Compact\"/></w:style>"
            )
        })
        .collect();
    let styles = format!("{SPACED_COMPACT}{derived}");
    let red = SampleCells {
        style: "Compact",
        r_pr: "<w:color w:val=\"C00000\"/>",
        ..PLAIN_CELLS
    };
    let table = sample_table(
        None,
        &[
            sample_cells_row(&[(&red, "Head"), (&red, "Head")]),
            sample_cells_row(&[(&PLAIN_CELLS, "Cell"), (&PLAIN_CELLS, "Cell")]),
        ],
    );
    let template = synthetic(Synthetic {
        styles: &styles,
        body: &format!(
            "<w:p><w:r><w:t>An ordinary paragraph of prose in the default style, long enough to count as body.</w:t></w:r></w:p>{table}"
        ),
        ..Synthetic::default()
    });
    let started = std::time::Instant::now();
    let out = export_html_from("126-many-derived-styles", template, LIST_AND_TABLE_HTML);
    let took = started.elapsed();
    let (name, style) = header_style(&out);
    assert_eq!(name, "Compact");
    assert!(style.contains("C00000"), "{style}");
    assert!(
        out.report
            .created_styles
            .iter()
            .all(|name| name != "Table Heading")
    );
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}

#[test]
fn a_long_chain_of_styles_listed_child_first_is_walked_a_bounded_number_of_times() {
    let chain: String = (0..10_000)
        .map(|n| {
            let parent = match n {
                9_999 => "Compact".to_string(),
                n => format!("Chained{}", n + 1),
            };
            format!(
                "<w:style w:type=\"paragraph\" w:styleId=\"Chained{n}\"><w:name w:val=\"Chained {n}\"/><w:basedOn w:val=\"{parent}\"/></w:style>"
            )
        })
        .collect();
    let styles = format!("{chain}{SPACED_COMPACT}");
    let red = SampleCells {
        style: "Compact",
        r_pr: "<w:color w:val=\"C00000\"/>",
        ..PLAIN_CELLS
    };
    let table = sample_table(
        None,
        &[
            sample_cells_row(&[(&red, "Head"), (&red, "Head")]),
            sample_cells_row(&[(&PLAIN_CELLS, "Cell"), (&PLAIN_CELLS, "Cell")]),
        ],
    );
    let export = |name: &str, worn: &str| {
        let text = styled_paragraph(worn, "A paragraph in a style based on the cells' style", "");
        let template = synthetic(Synthetic {
            styles: &styles,
            body: &format!(
                "<w:p><w:r><w:t>An ordinary paragraph of prose in the default style, long enough to count as body.</w:t></w:r></w:p>{text}{table}"
            ),
            ..Synthetic::default()
        });
        export_html_from(name, template, LIST_AND_TABLE_HTML)
    };
    let started = std::time::Instant::now();
    let near = export("128-chained-styles-near", "Chained9990");
    let took = started.elapsed();
    let (name, style) = header_style(&near);
    assert_eq!(name, "Table Heading");
    assert!(
        style.contains("<w:basedOn w:val=\"Compact\"/>") && style.contains("C00000"),
        "{style}"
    );
    assert!(!style_of(&near, "Compact").contains("C00000"));
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}

#[test]
fn a_bold_table_heading_keeps_its_look_when_the_template_has_no_sample_table() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/><w:basedOn w:val=\"Normal\"/>\
        <w:pPr><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"1F4E79\"/><w:sz w:val=\"28\"/></w:rPr></w:style>";
    let template = || {
        synthetic(Synthetic {
            styles,
            body: "<w:p><w:r><w:t>An ordinary paragraph of prose in the default style, long enough to count as body.</w:t></w:r></w:p>",
            ..Synthetic::default()
        })
    };
    let before = {
        let styles = part_xml(&template(), "word/styles.xml");
        let at = styles.find("w:styleId=\"TableHeading\"").unwrap();
        styles[at..at + styles[at..].find("</w:style>").unwrap()].to_string()
    };
    let out = export_html_from(
        "129-bold-heading-no-sample-table",
        template(),
        TABLE_TEXT_HTML,
    );
    assert_eq!(out.report.styles["table_header"].name, "Table Heading");
    assert_eq!(style_of(&out, "TableHeading"), before);
    assert_eq!(
        count(&header_row(&out).0, "<w:pStyle w:val=\"TableHeading\"/>"),
        2
    );
}

const BOLD_FIRST_ROW_TABLE: &str = "<w:style w:type=\"table\" w:styleId=\"BoldHead\"><w:name w:val=\"Bold Head\"/>\
    <w:tblStylePr w:type=\"firstRow\"><w:rPr><w:b/><w:bCs/></w:rPr></w:tblStylePr></w:style>";

#[test]
fn a_bold_table_heading_is_passed_over_where_the_table_style_bolds_the_header_row() {
    let heading = |r_pr: &str| {
        format!(
            "{SPACED_COMPACT}<w:style w:type=\"paragraph\" w:styleId=\"TableHeading\"><w:name w:val=\"Table Heading\"/>\
             <w:basedOn w:val=\"Compact\"/><w:rPr>{r_pr}</w:rPr></w:style>"
        )
    };
    let compact = SampleCells {
        style: "Compact",
        ..PLAIN_CELLS
    };
    let export = |styles: &str, table_style: Option<&str>| {
        let table = sample_table(
            table_style,
            &[
                sample_cells_row(&[(&compact, "Head"), (&compact, "Head")]),
                sample_cells_row(&[(&compact, "Cell"), (&compact, "Cell")]),
            ],
        );
        let template = synthetic(Synthetic {
            styles,
            body: &table,
            ..Synthetic::default()
        });
        export_html_from("127-bold-table-heading", template, TABLE_TEXT_HTML)
    };
    for (toggle, flips) in [
        ("<w:b/>", true),
        ("<w:b w:val=\"0\"/>", false),
        ("<w:i/>", false),
    ] {
        let styles = format!("{}{BOLD_FIRST_ROW_TABLE}", heading(toggle));
        let out = export(&styles, Some("BoldHead"));
        let expected = if flips { "Compact" } else { "Table Heading" };
        assert_eq!(out.report.styles["table_header"].name, expected, "{toggle}");
        assert!(style_of(&out, "TableHeading").contains(toggle), "{toggle}");
    }
    let plain = "<w:style w:type=\"table\" w:styleId=\"PlainHead\"><w:name w:val=\"Plain Head\"/></w:style>";
    let out = export(&format!("{}{plain}", heading("<w:b/>")), Some("PlainHead"));
    assert_eq!(out.report.styles["table_header"].name, "Table Heading");
}

#[test]
fn a_style_no_other_role_resolves_to_takes_the_cells_look() {
    let styles = "<w:style w:type=\"paragraph\" w:styleId=\"Compact\"><w:name w:val=\"Compact\"/><w:basedOn w:val=\"Normal\"/>\
        <w:rPr><w:color w:val=\"000000\"/></w:rPr></w:style>";
    let prose = "<w:p><w:r><w:t>An ordinary paragraph of prose in the default style, long enough to count as body.</w:t></w:r></w:p>";
    let body = format!(
        "{prose}{}",
        table_with_header_cells("Compact", "<w:rPr><w:color w:val=\"C00000\"/></w:rPr>")
    );
    let template = || {
        synthetic(Synthetic {
            styles,
            body: &body,
            ..Synthetic::default()
        })
    };
    assert_eq!(
        role_style(&template(), Role::Compact).unwrap().name,
        "Normal"
    );
    assert_eq!(
        role_style(&template(), Role::TableHeader).unwrap().name,
        "Compact"
    );
    let strict = MarkdownOptions {
        style_policy: StylePolicy::Strict,
        style_map: [
            (Role::Table, "Normal Table".to_string()),
            (Role::TableContents, "Normal".to_string()),
        ]
        .into(),
        ..MarkdownOptions::default()
    };
    let exports = [
        export_html_from(
            "117-unused-compact-list-first",
            template(),
            LIST_AND_TABLE_HTML,
        ),
        export_html_from(
            "117-unused-compact-table-first",
            template(),
            TABLE_THEN_LIST_HTML,
        ),
        export_html_with(
            "117-unused-compact-strict",
            template(),
            TABLE_THEN_LIST_HTML,
            &strict,
        ),
    ];
    for out in &exports {
        let header = &out.report.styles["table_header"];
        assert_eq!((header.name.as_str(), header.created), ("Compact", false));
        assert!(
            !out.report
                .created_styles
                .contains(&"Table Heading".to_string())
        );
        assert!(style_of(out, "Compact").contains("<w:color w:val=\"C00000\"/>"));
        assert_eq!(paragraph_style(&out.body(), "Item"), "Compact");
        assert_ne!(paragraph_style(&out.body(), "First point"), "Compact");
    }
    assert_eq!(
        style_of(&exports[0], "Compact"),
        style_of(&exports[1], "Compact")
    );
}

#[test]
fn strict_styles_says_why_a_shared_cell_style_was_passed_over() {
    let options = MarkdownOptions {
        style_policy: StylePolicy::Strict,
        ..MarkdownOptions::default()
    };
    let mut template = fixture_template("cell-look-shared-style.docx");
    let err = docrs::markdown::insert_html(&mut template, LIST_AND_TABLE_HTML, &options)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(
            "table_header (tried Table Heading, Table Header; the style the sample cells wear, \
             \"Compact\", is also the style of compact, so it cannot take the cells' look: \
             map table_header to the style to use)"
        ),
        "{err}"
    );
    let mut mapped = options.clone();
    mapped.style_map.insert(Role::TableHeader, "Compact".into());
    let out = export_html_with(
        "118-strict-header-mapped",
        fixture_template("cell-look-shared-style.docx"),
        LIST_AND_TABLE_HTML,
        &mapped,
    );
    assert!(!style_of(&out, "Compact").contains("F1C400"));
}

#[test]
fn a_heading_or_body_look_stays_out_of_a_style_another_role_is_mapped_to() {
    let styles = format!(
        "{BOOKMAN_BODY_TEXT}<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/>\
         <w:basedOn w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>"
    );
    let navy = "<w:rPr><w:color w:val=\"1F3A5F\"/></w:rPr>";
    let body = format!(
        "{}{}",
        styled_paragraph("Heading1", "A sample heading", navy),
        styled_paragraph(
            "BodyText",
            "A paragraph of sample prose in Calibri, long enough to count as body text.",
            CALIBRI
        )
    );
    let template = || {
        synthetic(Synthetic {
            styles: &styles,
            body: &body,
            ..Synthetic::default()
        })
    };
    let export = |name: &str, options: &MarkdownOptions| {
        export_with(name, HEADINGS_AND_BODY, Some(template()), options)
    };
    let lifted = export("115-looks-lifted", &MarkdownOptions::default());
    assert!(style_of(&lifted, "Heading1").contains("1F3A5F"));
    assert!(style_of(&lifted, "BodyText").contains("Calibri"));

    let mut shared = MarkdownOptions::default();
    shared
        .style_map
        .insert(Role::TocHeading, "Heading 1".into());
    shared
        .style_map
        .insert(Role::BlockQuote, "Body Text".into());
    let kept = export("115-looks-kept-out", &shared);
    assert!(!style_of(&kept, "Heading1").contains("1F3A5F"));
    let body_text = style_of(&kept, "BodyText");
    assert!(
        body_text.contains("Bookman Old Style") && !body_text.contains("Calibri"),
        "{body_text}"
    );
    let inspection = docrs::markdown::inspect(&template(), &shared).unwrap();
    assert!(inspection["lifted"]["headings"]["heading_1"].is_null());
    assert!(inspection["lifted"]["body"].is_null());
    assert!(inspection["lifted"]["spacing"].is_null());
    let inspection = inspect_default(&template());
    assert_eq!(
        inspection["lifted"]["headings"]["heading_1"]["color"],
        "1F3A5F"
    );
    assert_eq!(inspection["lifted"]["body"]["font"], "Calibri");
}

#[test]
fn header_cells_look_is_read_one_property_at_a_time() {
    let cell = |text: &str, r_pr: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"3000\" w:type=\"dxa\"/></w:tcPr><w:p><w:r><w:rPr>{r_pr}</w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>"
        )
    };
    let white = "<w:b/><w:color w:val=\"FFFFFF\"/>";
    let rows = [
        format!(
            "<w:tr>{}{}{}</w:tr>",
            cell("Heading ten", &format!("{white}<w:sz w:val=\"18\"/>")),
            cell("Heading 10", ""),
            cell("Head", white)
        ),
        row(&["Cell", "Cell", "Cell"], "", ""),
    ];
    let template = synthetic(Synthetic {
        body: &sample_table(None, &rows),
        ..Synthetic::default()
    });
    let header = &inspect_default(&template)["lifted"]["table"]["cell_text"]["header"];
    assert_eq!(header["bold"], true, "{header}");
    assert_eq!(header["color"], "FFFFFF", "{header}");
    assert!(header["size_pt"].is_null(), "{header}");
}

#[test]
fn hand_formatted_table_text_goes_to_the_cell_styles() {
    let out = export_html_from(
        "104-table-cell-hand-formatting",
        fixture_template("table-cell-hand-formatting.docx"),
        TABLE_TEXT_HTML,
    );
    assert_eq!(
        out.report.created_styles,
        ["Table Contents", "Table Heading"]
    );
    assert_eq!(out.report.styles["table"].name, "Table Grid");
    let contents = style_of(&out, "TableContents");
    assert!(
        contents.contains("<w:basedOn w:val=\"Normal\"/>")
            && contents.contains("<w:sz w:val=\"16\"/>"),
        "{contents}"
    );
    let heading = style_of(&out, "TableHeading");
    assert!(
        heading.contains("<w:basedOn w:val=\"Normal\"/>")
            && heading.contains("<w:b/>")
            && !heading.contains("<w:sz "),
        "{heading}"
    );
    let (header, body) = header_row(&out);
    assert_eq!(
        count(&header, "<w:pStyle w:val=\"TableHeading\"/>"),
        2,
        "{header}"
    );
    assert_eq!(count(&body, "<w:pStyle w:val=\"TableContents\"/>"), 4);
    assert!(!body.contains("<w:sz w:val=\"16\"/>") && !header.contains("<w:b/>"));
    let inspection = inspect_default(&fixture_template("table-cell-hand-formatting.docx"));
    let table = &inspection["lifted"]["table"];
    assert_eq!(table["cell_text"]["body"]["size_pt"], 8.0);
    assert_eq!(table["cell_text"]["header"]["bold"], true);
    assert_eq!(table["direct_formatting_lifted"], false);
    assert_eq!(inspection["roles"]["table_header"]["created"], true);

    let plain = [row(&["A", "B"], "", ""), row(&["1", "2"], "", "")];
    let template = synthetic(Synthetic {
        styles: TABLE_GRID,
        body: &sample_table(Some("TableGrid"), &plain),
        ..Synthetic::default()
    });
    let out = export_with(
        "105-plain-table-text",
        TABLE_MARKDOWN,
        Some(template),
        &MarkdownOptions::default(),
    );
    assert_eq!(out.report.created_styles, ["Table Contents"]);
    let header = &out.report.styles["table_header"];
    assert_eq!(
        (header.name.as_str(), header.created),
        ("Table Contents", false)
    );
    assert_eq!(count(&out.body(), "<w:pStyle w:val=\"TableContents\"/>"), 6);
}

fn run_props_and_text(xml: &str) -> Vec<(String, String)> {
    xml.split("<w:r>")
        .skip(1)
        .map(|run| {
            let run = &run[..run.find("</w:r>").unwrap()];
            let rpr = run
                .find("<w:rPr>")
                .map(|start| run[start..run.find("</w:rPr>").unwrap() + 8].to_string())
                .unwrap_or_default();
            let mut text = String::new();
            for piece in run.split("<w:t").skip(1) {
                let open = piece.find('>').unwrap() + 1;
                text.push_str(&piece[open..piece.find("</w:t>").unwrap()]);
            }
            (rpr, text)
        })
        .collect()
}

#[test]
fn ballot_boxes_carry_their_own_font() {
    let template = || {
        synthetic(Synthetic {
            font_scheme: Some(
                "<a:fontScheme name=\"Export\">\
                 <a:majorFont><a:latin typeface=\"Arial\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>\
                 <a:font script=\"Arab\" typeface=\"Arial\"/></a:majorFont>\
                 <a:minorFont><a:latin typeface=\"Arial\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>\
                 <a:font script=\"Arab\" typeface=\"Arial\"/></a:minorFont></a:fontScheme>",
            ),
            rpr_default: "<w:rFonts w:asciiTheme=\"minorHAnsi\" w:eastAsiaTheme=\"minorEastAsia\" \
                 w:hAnsiTheme=\"minorHAnsi\" w:cstheme=\"minorBidi\"/>\
                 <w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/>\
                 <w:lang w:val=\"en-AU\" w:eastAsia=\"en-AU\" w:bidi=\"ar-SA\"/>",
            styles: "<w:style w:type=\"paragraph\" w:styleId=\"BodyText\"><w:name w:val=\"Body Text\"/>\
                 <w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"120\"/></w:pPr></w:style>",
            body: "<w:p><w:pPr><w:pStyle w:val=\"BodyText\"/></w:pPr><w:r><w:t>Sample body text \
                 long enough to read as the template's prose.</w:t></w:r></w:p>",
            ..Synthetic::default()
        })
    };
    let html = "<p>Please tick the option you choose.</p>\
        <p>\u{2610} <strong>Proceed in Full.</strong> Go ahead with every recommendation.</p>\
        <p>\u{2610} <strong>Proceed in Part.</strong> Go ahead with the ones I have marked.</p>\
        <p>\u{2610} <strong>Do Not Proceed.</strong> Take no action for now.</p>\
        <p><span style=\"color: #1F4E79; font-size: 14pt; font-family: Georgia\">\
        <strong>Done \u{2611}\u{2612} here</strong></span></p>";
    let json = serde_json::json!({
        "type": "doc",
        "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": "Please tick the option you choose."}]},
            {"type": "paragraph", "content": [
                {"type": "text", "text": "\u{2610} "},
                {"type": "text", "text": "Proceed in Full.", "marks": [{"type": "bold"}]},
                {"type": "text", "text": " Go ahead with every recommendation."}]},
            {"type": "paragraph", "content": [
                {"type": "text", "text": "\u{2610} "},
                {"type": "text", "text": "Proceed in Part.", "marks": [{"type": "bold"}]},
                {"type": "text", "text": " Go ahead with the ones I have marked."}]},
            {"type": "paragraph", "content": [
                {"type": "text", "text": "\u{2610} "},
                {"type": "text", "text": "Do Not Proceed.", "marks": [{"type": "bold"}]},
                {"type": "text", "text": " Take no action for now."}]},
            {"type": "paragraph", "content": [
                {"type": "text", "text": "Done \u{2611}\u{2612} here", "marks": [
                    {"type": "bold"},
                    {"type": "textStyle", "attrs": {"color": "#1F4E79", "fontSize": "14pt", "fontFamily": "Georgia"}}]}]}
        ]
    })
    .to_string();
    let from_html = export_html_from("106-ballot-boxes-html", template(), html);
    let mut doc = template();
    docrs::markdown::insert_tiptap(&mut doc, &json, &MarkdownOptions::default()).unwrap();
    let (bytes, _) = doc.patch_bytes().unwrap();
    let from_json = part_xml(
        &Document::open_bytes(&bytes, &Limits::default()).unwrap(),
        "word/document.xml",
    );
    assert_eq!(from_json, from_html.body(), "the two sources render alike");

    let box_fonts = "<w:rFonts w:ascii=\"MS Gothic\" w:eastAsia=\"MS Gothic\" w:hAnsi=\"MS Gothic\" \
        w:cs=\"MS Gothic\" w:hint=\"eastAsia\"/>";
    let look =
        "<w:b/><w:bCs/><w:color w:val=\"1F4E79\"/><w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>";
    let georgia = "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\" w:cs=\"Georgia\"/>";
    let runs = run_props_and_text(&from_html.body());
    let is_box = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ('\u{2610}'..='\u{2612}').contains(&ch))
    };
    for (rpr, text) in &runs {
        assert_eq!(rpr.contains(box_fonts), is_box(text), "{text:?} {rpr}");
    }
    let run = |rpr: String, text: &str| (rpr, text.to_string());
    let plain_box = run(format!("<w:rPr>{box_fonts}</w:rPr>"), "\u{2610}");
    assert_eq!(
        runs.iter().filter(|r| **r == plain_box).count(),
        3,
        "{runs:?}"
    );
    let space_after_box = run(String::new(), " ");
    let styled_boxes = run(
        format!("<w:rPr>{box_fonts}{look}</w:rPr>"),
        "\u{2611}\u{2612}",
    );
    let styled_text = [
        run(format!("<w:rPr>{georgia}{look}</w:rPr>"), "Done "),
        run(format!("<w:rPr>{georgia}{look}</w:rPr>"), " here"),
    ];
    for expected in [&space_after_box, &styled_boxes]
        .into_iter()
        .chain(&styled_text)
    {
        assert!(runs.contains(expected), "{expected:?} in {runs:?}");
    }
    assert!(!from_html.part("word/styles.xml").contains("MS Gothic"));
}

#[test]
fn emoji_ballot_box_stays_out_of_ms_gothic_run_while_plain_ballot_boxes_keep_it() {
    let html = "<p>\u{2610} Plain</p><p>\u{2611}\u{FE0F} Done</p><p>\u{2764}\u{FE0F}\u{2611}\u{FE0F} Done</p>";
    let out = export_html_from("emoji-ballot-box", synthetic(Synthetic::default()), html);
    let runs = run_props_and_text(&out.body());
    let has_gothic = |(rpr, _): &(String, String)| rpr.contains("MS Gothic");
    assert_eq!(
        runs.iter()
            .filter(|r| has_gothic(r))
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>(),
        ["\u{2610}"]
    );
    assert!(
        runs.iter()
            .any(|(rpr, t)| !rpr.contains("MS Gothic") && t == "\u{2611}\u{FE0F} Done"),
        "{runs:?}"
    );
    assert!(
        runs.iter()
            .any(|(rpr, t)| !rpr.contains("MS Gothic")
                && t == "\u{2764}\u{FE0F}\u{2611}\u{FE0F} Done"),
        "{runs:?}"
    );
}

fn converted_with_a_field() -> Document {
    let filler = "Filler text that takes a full line of the page body here.\n\n".repeat(58);
    let source = format!("# Intro\n\nDear {{{{Client}}}},\n\n{filler}# Late\n\nEnd.\n");
    let options = MarkdownOptions {
        toc: Some(true),
        ..MarkdownOptions::default()
    };
    convert(&source, Some(markdown_reference()), &options)
        .unwrap()
        .0
}

fn refresh(doc: &mut Document) -> usize {
    docrs::layout::refresh_toc_page_numbers(doc, true)
        .unwrap()
        .changed
}

#[test]
fn contents_page_numbers_follow_text_filled_in_after_conversion() {
    let mut doc = converted_with_a_field();
    let body = |doc: &Document| part_xml(doc, "word/document.xml");
    let value = "Jo Smith of a long merge value ".repeat(12);
    doc.replace_all("{{Client}}", &value, &Default::default())
        .unwrap();
    assert_eq!(page_ref_numbers(&body(&doc), "late"), ["3"]);
    assert_eq!(refresh(&mut doc), 1);
    assert_eq!(page_ref_numbers(&body(&doc), "late"), ["4"]);
    assert_eq!(page_ref_numbers(&body(&doc), "intro"), ["2"]);
    assert_eq!(refresh(&mut doc), 0);
}

#[test]
fn refreshing_right_page_numbers_leaves_the_package_as_it_was() {
    let mut doc = converted_with_a_field();
    let (before, _) = doc.patch_bytes().unwrap();
    assert_eq!(refresh(&mut doc), 0);
    let (after, _) = doc.patch_bytes().unwrap();
    assert!(before == after);
}

fn insert_serverless(source: &str, format: InputFormat) -> docrs::Result<Document> {
    let bytes = markdown_reference().patch_bytes().unwrap().0;
    let mut document = Document::open_bytes(&bytes, &Limits::serverless()).unwrap();
    insert_source(&mut document, source, format, &MarkdownOptions::default())?;
    Ok(document)
}

fn pipe_table(columns: usize, rows: &str) -> String {
    let head = "h|".repeat(columns);
    let rule = "-|".repeat(columns);
    format!("|{head}\n|{rule}\n{rows}")
}

#[test]
fn table_cells_the_source_did_not_write_are_bounded_by_max_xml_nodes() {
    use InputFormat::{Html, Markdown};
    let short = |rows: usize| pipe_table(63, &"x\n".repeat(rows));
    let wide = |rows: usize| {
        let row = "<tr><td colspan=\"63\">a</td></tr>";
        format!("<table>{}</table>", row.repeat(rows))
    };
    let empty = |rows: usize| {
        let head = "<tr><td colspan=\"63\">a</td></tr>";
        format!("<table>{head}{}</table>", "<tr></tr>".repeat(rows))
    };
    let tall = |rows: usize| {
        let cells = format!("<td rowspan=\"{}\">a</td>", rows + 1).repeat(62);
        let below = "<tr><td>b</td></tr>".repeat(rows);
        format!("<table><tr>{cells}</tr>{below}</table>")
    };
    for (source, format) in [
        (short(605), Markdown),
        (wide(605), Html),
        (empty(595), Html),
        (tall(605), Html),
    ] {
        let error = insert_serverless(&source, format).err().unwrap();
        assert_eq!(error.reason(), "max_xml_nodes");
        assert!(
            error.message().contains("the source did not write"),
            "{}",
            error.message()
        );
    }
    insert_serverless(&wide(604), Html).unwrap();
    for (source, format) in [
        (short(604), Markdown),
        (empty(594), Html),
        (tall(604), Html),
    ] {
        let error = insert_serverless(&source, format).err().unwrap();
        assert_over_max_xml_nodes_as_written(&error);
    }
}

fn assert_over_max_xml_nodes_as_written(error: &docrs::Error) {
    assert_eq!(error.reason(), "max_xml_nodes");
    assert!(
        !error.message().contains("the source did not write"),
        "{}",
        error.message()
    );
}

#[test]
fn blank_table_cells_the_source_wrote_count_as_built_not_unwritten() {
    let rows = |row: String| pipe_table(10, &format!("{row}\n").repeat(3_800));
    let html = format!(
        "<table>{}</table>",
        format!("<tr>{}</tr>", "<td></td>".repeat(10)).repeat(3_800)
    );
    for (source, format) in [
        (rows("|".repeat(11)), InputFormat::Markdown),
        (rows("| ".repeat(10) + "|"), InputFormat::Markdown),
        (html, InputFormat::Html),
    ] {
        let error = insert_serverless(&source, format).err().unwrap();
        assert_over_max_xml_nodes_as_written(&error);
    }
}

#[test]
fn padding_a_short_row_writes_the_same_cells_as_writing_them_empty() {
    let xml = |row: &str| {
        let document = insert_serverless(&pipe_table(3, row), InputFormat::Markdown).unwrap();
        let main = document.package().main_part_name().to_string();
        docrs::xml::serialize(document.package().xml(&main).unwrap())
    };
    assert!(xml("|x\n") == xml("|x|||\n"));
}

#[test]
fn a_blank_document_held_to_max_entries_refuses_more_pictures_than_fit() {
    let limits = Limits {
        max_entries: 30,
        ..Limits::default()
    };
    let save = |pictures: usize| {
        let options = MarkdownOptions {
            images: (0..pictures)
                .map(|n| (format!("{n}.png"), padded_png(n + 1)))
                .collect(),
            ..MarkdownOptions::default()
        };
        let markdown: String = (0..pictures)
            .map(|n| format!("![p]({n}.png)\n\n"))
            .collect();
        let mut doc = Document::new_with(&limits).unwrap();
        docrs::markdown::insert_markdown(&mut doc, &markdown, &options)
            .and_then(|_| doc.patch_bytes())
    };
    save(1).unwrap();
    let error = save(30).unwrap_err();
    assert_eq!(error.limit_exceeded().unwrap().limit, "max_entries");
}

fn grid_columns(body: &str) -> Vec<f64> {
    body.split("<w:gridCol w:w=\"")
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].parse().unwrap())
        .collect()
}

fn words_by_column(html: &str, header: bool) -> Vec<Vec<String>> {
    let tag = if header { "<th" } else { "<td" };
    let rows: Vec<&str> = html.split("<tr>").skip(1).collect();
    let mut columns: Vec<Vec<String>> = Vec::new();
    for row in rows {
        for (column, cell) in row.split(tag).skip(1).enumerate() {
            let cell = &cell[cell.find('>').unwrap() + 1..cell.find("</t").unwrap()];
            let mut text = String::new();
            let mut in_tag = false;
            for ch in cell.chars() {
                match ch {
                    '<' => in_tag = true,
                    '>' => {
                        in_tag = false;
                        text.push(' ');
                    }
                    _ if !in_tag => text.push(ch),
                    _ => {}
                }
            }
            let text = text.replace("&amp;", "&");
            let words = text
                .split_whitespace()
                .flat_map(|word| word.split_inclusive('-'))
                .map(str::to_string);
            if columns.len() <= column {
                columns.resize(column + 1, Vec::new());
            }
            columns[column].extend(words);
        }
    }
    columns
}

#[test]
fn every_column_is_at_least_its_longest_word_and_cell_margins_wide() {
    use docrs::layout::fonts::{FontBook, FontKind};
    let html = std::fs::read_to_string(fixture("narrow-column-table.html")).unwrap();
    let out = export_html_from(
        "327-narrow-column-heading",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let grid = grid_columns(&out.body());
    assert_eq!(grid.len(), 6);
    let mut book = FontBook::new(Vec::new());
    let mut measure = |word: &str, family: &str, bold: bool, italic: bool, size: f64| {
        let face = book.face(family, bold, italic, FontKind::Sans);
        word.chars().map(|ch| face.advance(ch) * size).sum::<f64>()
    };
    const MARGINS: f64 = 10.0;
    let looks = [
        (true, "Aptos Display", true, true, 10.0),
        (false, "Aptos", false, false, 9.0),
    ];
    for (header, family, bold, italic, size) in looks {
        for (column, words) in words_by_column(&html, header).iter().enumerate() {
            for word in words {
                let least = (measure(word, family, bold, italic, size) + MARGINS) * 20.0;
                assert!(
                    grid[column] >= least,
                    "column {column} is {} twips, narrower than {word:?} ({least:.0}): {grid:?}",
                    grid[column]
                );
            }
        }
    }
    assert_eq!(grid.iter().sum::<f64>(), 9412.0);
}

fn crowded_table(first_header: &str, first_cells: &[&str]) -> String {
    let others = |tag: &str| format!("<{tag}><p>Quillfeather</p></{tag}>").repeat(8);
    let mut html = format!("<table><tbody><tr>{first_header}{}</tr>", others("th"));
    for cell in first_cells {
        html += &format!("<tr><td>{cell}</td>{}</tr>", others("td"));
    }
    html + "</tbody></table>"
}

fn numbers_after<'a>(body: &'a str, marker: &'a str) -> impl Iterator<Item = i64> + 'a {
    body.split(marker)
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].parse().unwrap())
}

#[test]
fn a_column_only_spanning_cells_cover_keeps_a_share_when_the_words_do_not_fit() {
    let html = crowded_table(
        r#"<th colspan="2"><p>Holder Name</p></th><th><p>Quillfeather</p></th><th><p>Quillfeather</p></th>"#,
        &[r#"<p>Robin</p></td><td><p>Quillfeather</p></td><td><p>Quillfeather</p>"#],
    )
    .replacen("<td><p>Robin", r#"<td colspan="2"><p>Robin"#, 1);
    let out = export_html_from(
        "327-span-only",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let grid = grid_columns(&out.body());
    assert_eq!(grid.len(), 12, "{grid:?}");
    assert!(grid[0] + grid[1] >= 590.0, "{grid:?}");
    assert!(grid.iter().all(|w| *w >= 200.0), "{grid:?}");
}

#[test]
fn a_nested_table_is_refitted_to_the_column_the_words_shrink() {
    let nested = "<table><tbody><tr><th><p>Alpha</p></th><th><p>Beta</p></th></tr>\
                  <tr><td><p>one</p></td><td><p>two</p></td></tr></tbody></table>";
    let html = crowded_table(
        "<th><p>Details</p></th>",
        &[
            "<p>Steady Shield Plan: Accident, Illness Cover and more words here to be long</p>",
            nested,
        ],
    );
    let out = export_html_from(
        "327-nested-refit",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let body = out.body();
    let grid = grid_columns(&body);
    let widths: Vec<i64> = numbers_after(&body, "<w:tblW w:type=\"dxa\" w:w=\"").collect();
    assert_eq!(grid.len(), 11, "{grid:?}");
    assert_eq!(widths.len(), 2, "{widths:?}");
    assert_eq!(widths[1] as f64, grid[9] + grid[10], "{grid:?} {widths:?}");
    assert!(widths[1] as f64 <= grid[0], "{grid:?} {widths:?}");
}

#[test]
fn a_picture_is_refitted_to_the_column_the_words_shrink() {
    let pixel = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let html = crowded_table(
        "<th><p>Details</p></th>",
        &[
            "<p>Steady Shield Plan: Accident, Illness Cover and more words here to be long</p>",
            &format!(r#"<p><img src="{pixel}" width="400" height="20"></p>"#),
        ],
    );
    let out = export_html_from(
        "327-picture-refit",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let body = out.body();
    let grid = grid_columns(&body);
    let extents: Vec<i64> = numbers_after(&body, "<wp:extent cx=\"").collect();
    let drawn: Vec<i64> = numbers_after(&body, "<a:ext cx=\"").collect();
    assert_eq!(extents.len(), 1);
    assert_eq!(drawn, extents);
    assert!(extents[0] <= grid[0] as i64 * 635, "{grid:?} {extents:?}");
}

const NESTED_GIVEN: &str = "<table><colgroup><col style=\"width: 120px\"><col style=\"width: 80px\"></colgroup>\
    <tbody><tr><th><p>Alpha</p></th><th><p>Beta</p></th></tr>\
    <tr><td><p>one</p></td><td><p>two</p></td></tr></tbody></table>";

const LONG_DETAILS: &str =
    "<p>Steady Shield Plan: Accident, Illness Cover and more words here to be long</p>";

fn assert_nested_within_first_column(name: &str, html: &str, indent: f64) -> Vec<f64> {
    let out = export_html_from(name, fixture_template("narrow-column-heading.docx"), html);
    let body = out.body();
    let grid = grid_columns(&body);
    let widths: Vec<i64> = numbers_after(&body, "<w:tblW w:type=\"dxa\" w:w=\"").collect();
    assert_eq!(widths.len(), 2, "{widths:?}");
    let nested = &grid[grid.len() - 2..];
    assert_eq!(
        widths[1] as f64,
        nested[0] + nested[1],
        "{grid:?} {widths:?}"
    );
    assert_eq!(widths[1] as f64 + indent, grid[0], "{grid:?} {widths:?}");
    grid
}

#[test]
fn a_nested_table_with_given_widths_follows_its_column_whether_or_not_the_words_fit() {
    let crowded = crowded_table("<th><p>Details</p></th>", &[LONG_DETAILS, NESTED_GIVEN]);
    let grid = assert_nested_within_first_column("327-nested-given-crowded", &crowded, 0.0);
    assert!((grid[9] / grid[10] - 1.5).abs() < 0.01, "{grid:?}");
    let wide = |tag: &str| format!("<{tag}><p>Incomprehensibilities</p></{tag}>").repeat(4);
    let x = "<td><p>x</p></td>".repeat(4);
    let fits = format!(
        "<table><tbody><tr><th><p>Details</p></th>{}</tr>\
         <tr><td>{LONG_DETAILS}</td>{x}</tr><tr><td>{NESTED_GIVEN}</td>{x}</tr></tbody></table>",
        wide("th")
    );
    assert_nested_within_first_column("327-nested-given-fits", &fits, 0.0);
}

#[test]
fn a_nested_table_in_a_list_item_keeps_its_words_beside_the_list_indent() {
    let nested = "<ul><li><p>item</p><table><tbody><tr><th><p>Alpha</p></th><th><p>Beta</p></th></tr>\
                  <tr><td><p>one</p></td><td><p>two</p></td></tr></tbody></table></li></ul>";
    let html = crowded_table("<th><p>Details</p></th>", &[LONG_DETAILS, nested]);
    let grid = assert_nested_within_first_column("327-nested-in-list", &html, 720.0);
    assert!(grid[9] >= 450.0 && grid[10] >= 450.0, "{grid:?}");
}

#[test]
fn a_picture_in_a_table_that_fits_sits_inside_the_cell_margins() {
    let pixel = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let html = format!(
        "<table><tbody><tr><th><p>Details</p></th><th><p>Status</p></th><th><p>Amount</p></th></tr>\
         <tr><td><p>Plan</p></td><td><p>Open item</p></td><td><p>Open item</p></td></tr>\
         <tr><td><p><img src=\"{pixel}\" width=\"400\" height=\"20\"></p></td>\
         <td><p>Open item</p></td><td><p>Open item</p></td></tr></tbody></table>"
    );
    let out = export_html_from(
        "327-picture-fits",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let body = out.body();
    let grid = grid_columns(&body);
    let extents: Vec<i64> = numbers_after(&body, "<wp:extent cx=\"").collect();
    assert_eq!(extents.len(), 1);
    assert!(
        extents[0] + 200 * 635 <= grid[0] as i64 * 635,
        "{grid:?} {extents:?}"
    );
}

#[test]
fn a_picture_two_list_levels_deep_keeps_a_visible_width_inside_its_column() {
    let pixel = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let nested = format!(
        r#"<ul><li><p>item</p><ul><li><p><img src="{pixel}" width="900" height="20"></p></li></ul></li></ul>"#
    );
    let html = crowded_table("<th><p>Details</p></th>", &[LONG_DETAILS, &nested]);
    let out = export_html_from(
        "327-picture-two-levels",
        fixture_template("narrow-column-heading.docx"),
        &html,
    );
    let body = out.body();
    let grid = grid_columns(&body);
    let extents: Vec<i64> = numbers_after(&body, "<wp:extent cx=\"").collect();
    assert_eq!(extents.len(), 1);
    assert!(extents[0] >= 360 * 635, "{grid:?} {extents:?}");
    assert!(
        extents[0] + 1440 * 635 <= grid[0] as i64 * 635,
        "{grid:?} {extents:?}"
    );
}

fn style_definitions(document: &Document) -> BTreeMap<String, String> {
    let styles = part_xml(document, "word/styles.xml");
    styles
        .split("<w:style ")
        .skip(1)
        .map(|style| {
            let id = style.split("w:styleId=\"").nth(1).unwrap();
            let id = id.split('"').next().unwrap().to_string();
            let end = style.find("</w:style>").unwrap();
            (id, style[..end].to_string())
        })
        .collect()
}

#[test]
fn a_piece_wears_the_look_around_it_and_leaves_the_styles_alone() {
    let mut document = Document::new();
    insert_source(
        &mut document,
        "<h1><span style=\"color:#14665E;font-size:26pt\">Offer</span></h1>\
         <h2><span style=\"color:#14665E;font-size:17pt\">Summary</span></h2>\
         <p><span style=\"color:#333333\">A site where travellers find a tour, pick a date, pay a deposit and get their confirmation by email.</span></p>\
         <ul><li><span style=\"color:#333333\">Design</span></li></ul>\
         <table><tr><th><span style=\"color:#AA0000\">Item</span></th><th><span style=\"color:#AA0000\">Price</span></th></tr>\
         <tr><td><span style=\"color:#00AA00\">Build</span></td><td><span style=\"color:#00AA00\">5</span></td></tr></table>\
         <p><span style=\"color:#333333\">Until May.</span></p>",
        InputFormat::Html,
        &MarkdownOptions::default(),
    )
    .unwrap();
    let before = style_definitions(&document);
    docrs::markdown::insert_piece(
        &mut document,
        "## Timeline\n\nEight weeks, see [the plan](https://example.com).\n\n- Start\n\n| Week | Work |\n|:--|:--|\n| One | Draft |\n",
        InputFormat::Markdown,
        &MarkdownOptions {
            placement: Placement::Append,
            ..MarkdownOptions::default()
        },
    )
    .unwrap();
    let after = style_definitions(&document);
    for (id, definition) in &before {
        assert_eq!(after.get(id), Some(definition), "{id} changed");
    }
    let body = part_xml(&document, "word/document.xml");
    let run = |text: &str| {
        let end = body.find(&format!(">{text}")).unwrap();
        let start = body[..end].rfind("<w:r>").unwrap();
        body[start..end].to_string()
    };
    let heading = run("Timeline");
    assert!(heading.contains("w:val=\"14665E\""), "{heading}");
    assert!(heading.contains("<w:sz w:val=\"34\"/>"), "{heading}");
    assert!(after["TableHeading"].contains("AA0000"), "{after:?}");
    assert!(
        run("Eight weeks").contains("333333"),
        "{}",
        run("Eight weeks")
    );
    assert!(run("Draft").contains("00AA00"), "{}", run("Draft"));
    assert!(!run("the plan").contains("333333"), "{}", run("the plan"));
}
