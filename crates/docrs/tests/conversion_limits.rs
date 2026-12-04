mod support;

use docrs::markdown::{InputFormat, MarkdownOptions, insert_source};
use docrs::{Document, ErrorKind, Limits, View};
use serde_json::{Value, json};

fn convert(source: &str, format: InputFormat, limits: &Limits) -> docrs::Result<Document> {
    convert_with(source, format, limits, &MarkdownOptions::default())
}

fn convert_with(
    source: &str,
    format: InputFormat,
    limits: &Limits,
    options: &MarkdownOptions,
) -> docrs::Result<Document> {
    let mut document = Document::new_with(limits)?;
    insert_source(&mut document, source, format, options)?;
    Ok(document)
}

fn reopen(document: &Document, limits: &Limits) -> docrs::Result<()> {
    let (bytes, _) = document.patch_bytes()?;
    Document::open_bytes(&bytes, limits)?.outline(View::Current)?;
    Ok(())
}

fn padded(format: InputFormat, size: usize) -> String {
    let (head, tail) = match format {
        InputFormat::Markdown => ("a", ""),
        InputFormat::Html => ("<p>a</p><!--", "-->"),
        InputFormat::Tiptap => (
            r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"a"}]}]"#,
            "}",
        ),
    };
    let source = format!("{head}{}{tail}", " ".repeat(size - head.len() - tail.len()));
    assert_eq!(source.len(), size);
    source
}

const FORMATS: [InputFormat; 3] = [
    InputFormat::Markdown,
    InputFormat::Html,
    InputFormat::Tiptap,
];

#[test]
fn a_source_is_refused_one_byte_past_its_profiles_cap() {
    for (limits, cap) in [
        (Limits::default(), 8 << 20),
        (Limits::serverless(), 2 << 20),
    ] {
        assert_eq!(limits.max_source_bytes, cap);
        for format in FORMATS {
            let document = convert(&padded(format, cap as usize), format, &limits).unwrap();
            reopen(&document, &limits).unwrap();
            let error = convert(&padded(format, cap as usize + 1), format, &limits).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ResourceLimit);
            assert_eq!(error.reason(), "max_source_bytes");
            let limit = error.limit_exceeded().unwrap();
            assert_eq!((limit.allowed, limit.observed), (cap, cap + 1));
        }
    }
}

#[test]
fn trusted_has_no_source_cap() {
    let limits = Limits::trusted();
    assert_eq!(limits.max_source_bytes, u64::MAX);
    for format in FORMATS {
        convert(&padded(format, (8 << 20) + 1), format, &limits).unwrap();
    }
}

#[test]
fn the_default_package_budgets_are_512_mib() {
    let limits = Limits::default();
    assert_eq!(limits.max_archive_bytes, 512 << 20);
    assert_eq!(limits.max_total_part_bytes, 512 << 20);
    assert_eq!(Limits::serverless().max_total_part_bytes, 32 << 20);
    assert_eq!(Limits::trusted().max_total_part_bytes, u64::MAX);
}

#[test]
fn an_output_over_its_profile_is_refused_as_a_reopen_refuses_it() {
    let notes: String = (0..10_000)
        .map(|n| {
            format!("The adviser recommends a review[^n{n}]\n\n[^n{n}]: Set out in the guide.\n\n")
        })
        .collect();
    let long_text = "a".repeat((1 << 20) + 1);
    let pictures: String = (0..1_100).map(|n| format!("![p](p{n}.png)\n\n")).collect();
    let options = MarkdownOptions {
        images: (0..1_100u32)
            .map(|n| {
                let mut png = support::png_150dpi();
                png.extend(n.to_le_bytes());
                (format!("p{n}.png"), png)
            })
            .collect(),
        ..MarkdownOptions::default()
    };
    let serverless = Limits::serverless();
    for (source, reason) in [
        (notes, "max_xml_units"),
        (long_text, "max_text_node_bytes"),
        (pictures, "max_entries"),
    ] {
        let error = convert_with(&source, InputFormat::Markdown, &serverless, &options)
            .err()
            .unwrap_or_else(|| panic!("accepted past {reason}"));
        assert_eq!(error.reason(), reason, "{error}");
        let built =
            convert_with(&source, InputFormat::Markdown, &Limits::trusted(), &options).unwrap();
        let reopened = reopen(&built, &serverless).unwrap_err();
        assert_eq!(reopened.reason(), reason, "{reopened}");
    }
}

fn editor_json(size: usize) -> String {
    let text = |text: &str, marks: Value| json!({"type": "text", "text": text, "marks": marks});
    let mut content = Vec::new();
    let mut n = 0;
    loop {
        let section = [
            json!({"type": "heading", "attrs": {"level": 2, "textAlign": null},
                   "content": [text(&format!("Section {n}"), json!([]))]}),
            json!({"type": "paragraph", "attrs": {"textAlign": "justify"}, "content": [
                text("The adviser recommends that the client ", json!([])),
                text("reviews the portfolio", json!([{"type": "bold"}])),
                text(" each quarter, as set out in ", json!([])),
                text("the guide", json!([{"type": "link", "attrs": {"href": "https://example.com/guide", "target": "_blank"}}])),
                text(", noting the ", json!([])),
                text("fees", json!([{"type": "textStyle", "attrs": {"color": "#dc2626", "fontFamily": "", "fontSize": ""}}])),
                text(" that apply.", json!([{"type": "italic"}])),
            ]}),
            json!({"type": "bulletList", "content": (0..3).map(|i| json!({"type": "listItem", "content": [
                {"type": "paragraph", "content": [text(&format!("Point {i} of section {n}"), json!([]))]}]})).collect::<Vec<_>>()}),
            json!({"type": "table", "content": (0..3).map(|r| json!({"type": "tableRow", "content": (0..4).map(|c| json!({
                "type": if r == 0 { "tableHeader" } else { "tableCell" }, "attrs": {"colspan": 1, "rowspan": 1, "colwidth": null},
                "content": [{"type": "paragraph", "content": [text(&format!("r{r}c{c}"), json!([]))]}]})).collect::<Vec<_>>()})).collect::<Vec<_>>()}),
        ];
        let before = content.clone();
        content.extend(section);
        if serde_json::to_string(&json!({"type": "doc", "content": content}))
            .unwrap()
            .len()
            > size
        {
            return serde_json::to_string(&json!({"type": "doc", "content": before})).unwrap();
        }
        n += 1;
    }
}

fn editor_html(size: usize) -> String {
    let mut html = String::new();
    let mut n = 0;
    loop {
        let section = format!(
            "<h2>Section {n}</h2><p style=\"text-align: justify;\">The adviser recommends that the client \
             <strong>reviews the portfolio</strong> each quarter, as set out in \
             <a href=\"https://example.com/guide\" target=\"_blank\">the guide</a>, noting the \
             <span style=\"color: #dc2626;\">fees</span> <em>that apply.</em></p>\
             <ul><li><p>First point</p></li><li><p>Second point</p></li></ul>\
             <table><tbody><tr><th><p>Item</p></th><th><p>Value</p></th></tr>\
             <tr><td><p>Fee</p></td><td><p>1%</p></td></tr></tbody></table>"
        );
        if html.len() + section.len() > size {
            return html;
        }
        html.push_str(&section);
        n += 1;
    }
}

#[test]
fn production_sized_editor_sources_convert_under_both_profiles() {
    let json = editor_json(954_000);
    assert!(json.len() > 940_000, "{}", json.len());
    let html = editor_html(92_000);
    assert!(html.len() > 90_000, "{}", html.len());
    for limits in [Limits::default(), Limits::serverless()] {
        for (source, format) in [(&json, InputFormat::Tiptap), (&html, InputFormat::Html)] {
            let document = convert(source, format, &limits).unwrap();
            reopen(&document, &limits).unwrap();
        }
    }
}

#[test]
fn a_243_000_character_document_converts_under_serverless() {
    let paragraph = "The adviser recommends that the client reviews the portfolio each quarter. ";
    let mut source = String::new();
    let mut n = 0;
    while source.len() < 243_000 {
        if n % 20 == 0 {
            source.push_str(&format!("## Section {n}\n\n"));
        }
        source.push_str(&paragraph.repeat(4));
        source.push_str("\n\n");
        n += 1;
    }
    let limits = Limits::serverless();
    let document = convert(&source, InputFormat::Markdown, &limits).unwrap();
    reopen(&document, &limits).unwrap();
}
