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
        (Limits::default(), 4 << 20),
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
        convert(&padded(format, (4 << 20) + 1), format, &limits).unwrap();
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

fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

fn pictures(count: usize, padding: usize) -> (String, MarkdownOptions) {
    let source = (0..count).map(|n| format!("![p](p{n}.png)\n\n")).collect();
    let options = MarkdownOptions {
        images: (0..count)
            .map(|n| {
                let mut png = support::png_150dpi();
                png.extend((n as u64).to_le_bytes());
                png.extend(noise(padding, n as u64));
                (format!("p{n}.png"), png)
            })
            .collect(),
        ..MarkdownOptions::default()
    };
    (source, options)
}

#[test]
fn a_saved_archive_over_max_archive_bytes_is_refused_as_a_reopen_refuses_it() {
    let (source, options) = pictures(1, 9 << 20);
    let serverless = Limits::serverless();
    let document = convert_with(&source, InputFormat::Markdown, &serverless, &options).unwrap();
    let error = document.patch_bytes().unwrap_err();
    assert_eq!(error.reason(), "max_archive_bytes", "{error}");
    let built = convert_with(&source, InputFormat::Markdown, &Limits::trusted(), &options).unwrap();
    let reopened = reopen(&built, &serverless).unwrap_err();
    assert_eq!(reopened.reason(), "max_archive_bytes", "{reopened}");
    let (source, options) = pictures(1, 7 << 20);
    let document = convert_with(&source, InputFormat::Markdown, &serverless, &options).unwrap();
    reopen(&document, &serverless).unwrap();
}

#[test]
fn parts_the_reference_drops_are_not_charged_as_entries() {
    let serverless = Limits::serverless();
    let (source, options) = pictures(987, 0);
    let document = convert_with(&source, InputFormat::Markdown, &serverless, &options).unwrap();
    reopen(&document, &serverless).unwrap();
    let (source, options) = pictures(988, 0);
    let Err(error) = convert_with(&source, InputFormat::Markdown, &serverless, &options) else {
        panic!("accepted past max_entries");
    };
    assert_eq!(error.reason(), "max_entries", "{error}");
    let built = convert_with(&source, InputFormat::Markdown, &Limits::trusted(), &options).unwrap();
    assert_eq!(
        reopen(&built, &serverless).unwrap_err().reason(),
        "max_entries"
    );
}

fn parses_every_part(bytes: &[u8], limits: &Limits) -> bool {
    let document = match Document::open_bytes(bytes, limits) {
        Ok(document) => document,
        Err(error) if error.kind() == ErrorKind::ResourceLimit => return false,
        Err(error) => panic!("{error}"),
    };
    let names: Vec<String> = document
        .package()
        .parts()
        .map(|part| part.name().to_string())
        .collect();
    names
        .iter()
        .filter(|name| name.ends_with(".xml") || name.ends_with(".rels"))
        .all(|name| match document.package().xml(name) {
            Ok(_) => true,
            Err(error) if error.kind() == ErrorKind::ResourceLimit => false,
            Err(error) => panic!("{name}: {error}"),
        })
}

#[test]
fn parts_made_from_templates_are_charged_the_nodes_they_keep() {
    let reference = support::build_zip(&[
        support::RawMember::new("[Content_Types].xml", support::CT_XML.as_bytes()),
        support::RawMember::new("_rels/.rels", support::ROOT_RELS.as_bytes()),
        support::RawMember::new("word/document.xml", support::DOCUMENT_XML.as_bytes()),
    ]);
    let convert_under = |limits: &Limits| {
        let mut document = Document::open_bytes(&reference, limits)?;
        insert_source(
            &mut document,
            "Text",
            InputFormat::Markdown,
            &MarkdownOptions::default(),
        )?;
        Ok::<_, docrs::Error>(document)
    };
    let (built, _) = convert_under(&Limits::trusted())
        .unwrap()
        .patch_bytes()
        .unwrap();
    for max_xml_nodes in (150..450).step_by(5) {
        let limits = Limits {
            max_xml_nodes,
            ..Limits::trusted()
        };
        let converted = convert_under(&limits).is_ok();
        assert_eq!(
            converted,
            parses_every_part(&built, &limits),
            "max_xml_nodes {max_xml_nodes}"
        );
    }
    assert!(
        convert_under(&Limits {
            max_xml_nodes: 300,
            ..Limits::trusted()
        })
        .is_ok()
    );
}

fn under_nodes(max_xml_nodes: u64) -> Limits {
    Limits {
        max_xml_nodes,
        ..Limits::trusted()
    }
}

#[test]
fn text_of_one_format_is_written_as_one_run_across_inlines() {
    let link_between = r#"{"type":"doc","content":[{"type":"paragraph","content":[
        {"type":"text","text":"a"},{"type":"text","text":"b"},
        {"type":"text","text":"l","marks":[{"type":"link","attrs":{"href":"https://example.com"}}]},
        {"type":"text","text":"c"},{"type":"text","text":"d"}]}]}"#;
    for (source, format, runs) in [
        ("<p>a<span>b</span>c</p>", InputFormat::Html, vec!["abc"]),
        ("a\nb", InputFormat::Markdown, vec!["a b"]),
        (link_between, InputFormat::Tiptap, vec!["ab", "l", "cd"]),
    ] {
        let document = convert(source, format, &Limits::default()).unwrap();
        let xml = support::document_xml(&document);
        let written: Vec<&str> = xml
            .split("<w:t>")
            .skip(1)
            .map(|run| &run[..run.find("</w:t>").unwrap()])
            .collect();
        assert_eq!(written, runs, "{source}");
        assert_eq!(xml.matches("<w:r>").count(), runs.len(), "{source}");
    }
}

#[test]
fn text_that_merges_into_one_run_is_counted_as_one_against_the_room() {
    let lines = "a\n".repeat(25_000);
    let document = convert(&lines, InputFormat::Markdown, &under_nodes(21_000)).unwrap();
    assert_eq!(support::document_xml(&document).matches("<w:r>").count(), 1);
}

#[test]
fn a_paragraph_of_more_runs_than_the_room_is_refused_before_it_is_written() {
    let runs = "*a*b".repeat(11_000);
    for max_xml_nodes in 21_000..21_010 {
        let mut document = Document::new_with(&under_nodes(max_xml_nodes)).unwrap();
        let before = support::snapshot(&document);
        let Err(error) = insert_source(
            &mut document,
            &runs,
            InputFormat::Markdown,
            &MarkdownOptions::default(),
        ) else {
            panic!("accepted under max_xml_nodes {max_xml_nodes}");
        };
        assert_eq!(
            error.to_string(),
            format!(
                "resource_limit (max_xml_nodes): building XML part \"word/document.xml\": \
                 resource budget max_xml_nodes exceeded: allowed {max_xml_nodes}, observed at \
                 least {}; this is a configured policy limit, not evidence the input is malformed",
                max_xml_nodes + 1
            )
        );
        assert_eq!(support::snapshot(&document), before);
    }
}

const WEBASSEMBLY_STACK_BYTES: usize = 1 << 20;

fn emphasis(depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", "*a ".repeat(depth), " a*".repeat(depth))
}

fn deepest_and_one_deeper() -> [(InputFormat, String, String); 3] {
    let quotes = |depth: usize| {
        format!(
            "{}b [^1] c\n\n[^1]: {}\n",
            "> ".repeat(depth),
            emphasis(depth - 1, "n")
        )
    };
    let inline = |depth: usize| {
        format!(
            "{}\n\n[^1]: {}\n",
            emphasis(depth, "b [^1] [l*i*](https://example.com) c"),
            emphasis(depth, "n [l](https://example.org) m")
        )
    };
    let html = |depth: usize| {
        format!(
            "{}<p>x</p>{}",
            "<blockquote>".repeat(depth),
            "</blockquote>".repeat(depth)
        )
    };
    [
        (InputFormat::Markdown, quotes(128), quotes(129)),
        (InputFormat::Markdown, inline(126), inline(127)),
        (InputFormat::Html, html(127), html(128)),
    ]
}

#[test]
fn the_deepest_nesting_converts_under_each_profile_on_a_bounded_stack() {
    std::thread::Builder::new()
        .stack_size(WEBASSEMBLY_STACK_BYTES)
        .spawn(|| {
            for limits in [Limits::default(), Limits::serverless()] {
                for (format, deepest, deeper) in deepest_and_one_deeper() {
                    convert(&deepest, format, &limits).unwrap();
                    let error = convert(&deeper, format, &limits).unwrap_err();
                    assert_eq!(error.reason(), "markdown_nesting_too_deep");
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn quote_chain(format: InputFormat, depth: usize, inner: &str) -> String {
    match format {
        InputFormat::Markdown => format!("{}{inner}\n\n", ">".repeat(depth)),
        InputFormat::Html => format!(
            "{}<p>{inner}</p>{}",
            "<blockquote>".repeat(depth),
            "</blockquote>".repeat(depth)
        ),
        InputFormat::Tiptap => {
            let mut node =
                format!(r#"{{"type":"paragraph","content":[{{"type":"text","text":"{inner}"}}]}}"#);
            for _ in 0..depth {
                node = format!(r#"{{"type":"blockquote","content":[{node}]}}"#);
            }
            format!(r#"{{"type":"doc","content":[{node}]}}"#)
        }
    }
}

fn left_indents(xml: &str) -> Vec<Option<&str>> {
    xml.split("<w:p>")
        .skip(1)
        .map(|p| {
            let p = &p[..p.find("</w:p>").unwrap()];
            p.find("w:left=\"")
                .map(|at| &p[at + 8..][..p[at + 8..].find('"').unwrap()])
        })
        .collect()
}

#[test]
fn a_chain_of_quotes_indents_its_text_by_the_chain_s_depth() {
    for format in FORMATS {
        for depth in 1..=4 {
            let document =
                convert(&quote_chain(format, depth, "a"), format, &Limits::default()).unwrap();
            let indent = (depth >= 2).then(|| (720 * depth).to_string());
            assert_eq!(
                left_indents(&support::document_xml(&document)),
                [indent.as_deref()],
                "{format:?} {depth}"
            );
        }
    }
    let document = convert(
        "> > > a\n>\n> b\n",
        InputFormat::Markdown,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        left_indents(&support::document_xml(&document)),
        [Some("2160"), None]
    );
}

fn repeated_to(unit: &str, size: usize) -> String {
    unit.repeat(size / unit.len())
}

#[test]
fn deep_quotes_and_lists_at_the_serverless_cap_are_refused_while_built() {
    let limits = Limits::serverless();
    let cap = limits.max_source_bytes as usize;
    let lists_in_quotes = format!("{}- a\n\n", ">".repeat(14));
    let html_lists = format!("{}a{}", "<ul><li>".repeat(3), "</li></ul>".repeat(3));
    for (source, format) in [
        (repeated_to(&lists_in_quotes, cap), InputFormat::Markdown),
        (
            repeated_to(&quote_chain(InputFormat::Markdown, 14, "a"), cap),
            InputFormat::Markdown,
        ),
        (repeated_to(&html_lists, cap), InputFormat::Html),
    ] {
        let error = convert(&source, format, &limits).unwrap_err();
        assert_eq!(error.reason(), "max_xml_nodes", "{format:?}");
        assert!(error.to_string().contains("building XML part"), "{error}");
    }
}

#[test]
fn deep_quote_chains_in_html_and_editor_json_convert_at_the_serverless_cap() {
    let limits = Limits::serverless();
    let cap = limits.max_source_bytes as usize;
    let chain = quote_chain(InputFormat::Tiptap, 14, "a");
    let node = &chain[r#"{"type":"doc","content":["#.len()..chain.len() - 2];
    let nodes = vec![node; (cap - 30) / (node.len() + 1)].join(",");
    for (source, format) in [
        (
            repeated_to(&quote_chain(InputFormat::Html, 14, "a"), cap),
            InputFormat::Html,
        ),
        (
            format!(r#"{{"type":"doc","content":[{nodes}]}}"#),
            InputFormat::Tiptap,
        ),
    ] {
        let document = convert(&source, format, &limits).unwrap();
        reopen(&document, &limits).unwrap();
    }
}
