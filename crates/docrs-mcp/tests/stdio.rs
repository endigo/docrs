use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use base64::Engine;
use serde_json::{Value, json};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(root: &Path) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_docrs-mcp"))
            .arg("--root")
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut client = Client {
            child,
            input,
            output,
            next: 1,
        };
        let hello = client.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        );
        assert_eq!(hello["serverInfo"]["name"], "docrs");
        assert!(
            hello["instructions"]
                .as_str()
                .unwrap()
                .contains("view_pages")
        );
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "the server stopped"
            );
            let mut message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                assert!(message.get("error").is_none(), "{message}");
                return message["result"].take();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }

    fn json(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments);
        assert_ne!(result["isError"], true, "{result}");
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    fn edit(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments);
        assert_ne!(result["isError"], true, "{result}");
        assert_eq!(result["content"][2]["mimeType"], "image/png", "{result}");
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    fn texts(&mut self, path: &str) -> Vec<String> {
        self.json("read_document", json!({"path": path}))["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|block| block["text"].as_str().unwrap().to_string())
            .collect()
    }

    fn refusal(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.call(tool, arguments);
        assert_eq!(result["isError"], true, "{result}");
        let error: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        error["error"]["reason"].as_str().unwrap().to_string()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn checks<'a>(verdict: &'a Value, name: &str) -> Vec<&'a str> {
    verdict["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["check"] == name)
        .map(|check| check["status"].as_str().unwrap())
        .collect()
}

#[test]
fn an_agent_builds_sees_and_checks_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    let tools = client.request("tools/list", json!({}));
    let mut names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "add_content",
            "check_document",
            "create_document",
            "delete_content",
            "edit_table",
            "inspect_template",
            "move_content",
            "read_document",
            "replace_content",
            "replace_text",
            "save_as",
            "undo_edit",
            "view_pages"
        ]
    );

    let source =
        "# Invoice 42\n\nDue **1 March**.\n\n| Item | Cost |\n|:--|--:|\n| Paper | 12.50 |\n";
    let made = client.json(
        "create_document",
        json!({"source": source, "docx": "out/invoice.docx", "pdf": "out/invoice.pdf", "page_numbers": true}),
    );
    assert_eq!(made["pages"], 1);
    assert_eq!(made["counts"]["tables"], 1);
    assert_eq!(made["files"][0]["path"], "out/invoice.docx");
    assert!(
        std::fs::read(dir.path().join("out/invoice.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );

    for path in ["out/invoice.docx", "out/invoice.pdf"] {
        let view = client.call("view_pages", json!({"path": path, "width": 400}));
        assert_eq!(view["content"][0]["text"], "Page 1 of 1", "{view}");
        assert_eq!(view["content"][1]["mimeType"], "image/png");
        let png = base64::engine::general_purpose::STANDARD
            .decode(view["content"][1]["data"].as_str().unwrap())
            .unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert!((399..=400).contains(&width), "{width}");
    }

    let verdict = client.json(
        "check_document",
        json!({"path": "out/invoice.docx", "must_contain": ["Due 1 March", "12.50"], "max_pages": 1}),
    );
    assert_eq!(verdict["verdict"], "pass", "{verdict}");
    let verdict = client.json("check_document", json!({"path": "out/invoice.pdf"}));
    assert_eq!(verdict["verdict"], "pass", "{verdict}");

    let read = client.json("read_document", json!({"path": "out/invoice.docx"}));
    assert_eq!(read["pages"], 1);
    assert_eq!(read["blocks"][0]["style"], "Heading 1");
    assert_eq!(read["blocks"][2]["text"], "Item | Cost\nPaper | 12.50");
    assert_eq!(read["headers_footers_notes"], json!({"footer1": ["1"]}));

    let template = client.json("inspect_template", json!({"path": "out/invoice.docx"}));
    assert!(template.is_object());

    let again = client.json(
        "create_document",
        json!({"source": "# Shorter", "docx": "out/invoice.docx", "template": null}),
    );
    assert_eq!(again["files"][0]["path"], "out/invoice.docx");
}

#[test]
fn a_flawed_document_does_not_pass() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    let mut source = "# Report\n\n### Too deep\n\nDear {{Name}}, TODO.\n\n".to_string();
    source.push_str(&"A paragraph of text that takes a line.\n\n".repeat(80));
    let made = client.json(
        "create_document",
        json!({"source": format!("{source}![Chart](missing.png)"), "docx": "report.docx"}),
    );
    assert_eq!(made["warnings"][0]["code"], "image_not_found", "{made}");
    let verdict = client.json(
        "check_document",
        json!({"path": "report.docx", "must_contain": ["Signed"], "max_pages": 1}),
    );
    assert_eq!(verdict["verdict"], "fail");
    assert_eq!(checks(&verdict, "headings"), ["warn"]);
    assert_eq!(checks(&verdict, "placeholders"), ["warn", "warn"]);
    assert_eq!(checks(&verdict, "contains"), ["fail"]);
    assert_eq!(checks(&verdict, "page_limit"), ["fail"]);

    std::fs::write(dir.path().join("broken.docx"), "not a zip").unwrap();
    std::fs::write(dir.path().join("broken.pdf"), "not a pdf").unwrap();
    for path in ["broken.docx", "broken.pdf"] {
        let verdict = client.json("check_document", json!({"path": path}));
        assert_eq!(checks(&verdict, "opens"), ["fail"], "{verdict}");
    }
    assert_eq!(
        client.refusal("view_pages", json!({"path": "broken.pdf"})),
        "pdf_not_rendered"
    );
}

#[test]
fn files_of_the_user_are_safe() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("mine.docx"), "mine").unwrap();
    let mut client = Client::start(dir.path());
    let text = "# Hello";
    for (arguments, reason) in [
        (
            json!({"source": text, "docx": "../out.docx"}),
            "path_outside_root",
        ),
        (
            json!({"source": text, "docx": "mine.docx"}),
            "output_exists",
        ),
        (json!({"source": text}), "no_output"),
        (json!({"docx": "a.docx"}), "one_source"),
        (
            json!({"source": "![a](missing.png)", "docx": "a.docx", "pdf": "a.pdf", "strict": true}),
            "markdown_not_faithful",
        ),
    ] {
        let found = client.refusal("create_document", arguments.clone());
        assert_eq!(found, reason, "{arguments}");
    }
    assert_eq!(
        std::fs::read(dir.path().join("mine.docx")).unwrap(),
        b"mine"
    );
    assert!(!dir.path().join("a.docx").exists());
    assert_eq!(
        client.refusal("view_pages", json!({"path": "mine.docx", "pages": [0]})),
        "invalid_pages"
    );
    client.json(
        "create_document",
        json!({"source": text, "docx": "mine.docx", "overwrite": true}),
    );
}

#[test]
fn characters_the_bundled_fonts_lack_are_drawn_or_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    let result = client.call(
        "create_document",
        json!({"source": "Angle α and β.", "pdf": "greek.pdf"}),
    );
    let text = result["content"][0]["text"].as_str().unwrap();
    if result["isError"] == true {
        assert!(text.contains("pdf_glyph_missing"), "{text}");
    } else {
        assert!(dir.path().join("greek.pdf").exists());
    }
}

#[test]
fn a_pdf_is_built_by_small_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    let pdf = || std::fs::read(dir.path().join("offer.pdf")).unwrap();
    client.json(
        "create_document",
        json!({"source": "# Offer", "pdf": "offer.pdf"}),
    );
    let first = pdf();
    let added = client.edit(
        "add_content",
        json!({"path": "offer.pdf", "source": "Valid for **six** weeks.\n\n| Item | Cost |\n|--|--|\n| Design | 20 |"}),
    );
    assert_eq!(added["blocks_now"][1]["text"], "Valid for six weeks.");
    assert_eq!(added["pdf"], "offer.pdf");
    assert_eq!(added["docx"], Value::Null);
    let second = pdf();
    assert_ne!(first, second);

    client.edit(
        "replace_text",
        json!({"path": "offer.pdf", "old_text": "six", "new_text": "eight"}),
    );
    client.edit(
        "edit_table",
        json!({"path": "offer.pdf", "table": {"text": "Design"}, "action": "add_row", "values": ["Build", "55"]}),
    );
    client.edit(
        "edit_table",
        json!({"path": "offer.pdf", "table": {"text": "Design"}, "action": "set_cell", "row": 2, "column": 2, "text": "25"}),
    );
    client.edit(
        "add_content",
        json!({"path": "offer.pdf", "source": "## Scope", "before": {"text": "Valid for"}}),
    );
    client.edit(
        "replace_content",
        json!({"path": "offer.pdf", "from": {"text": "Scope"}, "source": "## What you get\n\n- A website"}),
    );
    assert_eq!(
        client.texts("offer.pdf"),
        [
            "Offer",
            "What you get",
            "A website",
            "Valid for eight weeks.",
            "Item | Cost\nDesign | 25\nBuild | 55"
        ]
    );
    let verdict = client.json(
        "check_document",
        json!({"path": "offer.pdf", "must_contain": ["eight weeks", "55"]}),
    );
    assert_eq!(verdict["verdict"], "pass", "{verdict}");

    client.edit(
        "delete_content",
        json!({"path": "offer.pdf", "from": {"text": "What you get"}, "to": {"text": "A website"}}),
    );
    for left in (0..7).rev() {
        let undone = client.edit("undo_edit", json!({"path": "offer.pdf"}));
        assert_eq!(undone["undo_steps_left"], left);
        if left == 1 {
            assert_eq!(pdf(), second);
        }
    }
    assert_eq!(pdf(), first);
    assert_eq!(
        client.refusal("undo_edit", json!({"path": "offer.pdf"})),
        "nothing_to_undo"
    );

    client.json("save_as", json!({"path": "offer.pdf", "to": "offer.docx"}));
    let both = client.edit(
        "add_content",
        json!({"path": "offer.docx", "source": "Thank you."}),
    );
    assert_eq!(both["pdf"], "offer.pdf");
    assert_eq!(client.texts("offer.docx"), ["Offer", "Thank you."]);
    assert_ne!(pdf(), first);
}

#[test]
fn the_contents_follow_the_headings() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    client.json(
        "create_document",
        json!({"source": "", "docx": "book.docx", "toc": true}),
    );
    let path = "book.docx";
    let contents = |client: &mut Client| client.texts(path).swap_remove(0);
    client.edit(
        "add_content",
        json!({"path": path, "source": "# One & only\n\nText.\n\n\\newpage\n\n## Two"}),
    );
    assert_eq!(
        contents(&mut client),
        "Table of Contents\nOne & only\t2\nTwo\t3"
    );
    client.edit(
        "move_content",
        json!({"path": path, "from": {"text": "Two"}, "before": {"text": "One & only"}}),
    );
    assert_eq!(
        contents(&mut client),
        "Table of Contents\nTwo\t2\nOne & only\t2"
    );
    client.edit("undo_edit", json!({"path": path}));
    client.edit(
        "add_content",
        json!({"path": path, "source": "# Zero\n\n## Two", "before": {"text": "One & only"}}),
    );
    client.edit(
        "replace_text",
        json!({"path": path, "old_text": "One & only", "new_text": "One"}),
    );
    assert_eq!(
        contents(&mut client),
        "Table of Contents\nZero\t2\nTwo\t2\nOne\t2\nTwo\t3"
    );
    let file = docrs::Document::open(dir.path().join(path)).unwrap();
    let xml = file.package().xml("word/document.xml").unwrap();
    let named = |element: &str, attribute: &str| -> Vec<String> {
        xml.descendants(xml.root())
            .filter(|node| docrs::wml::is_w(xml, *node, element))
            .filter_map(|node| docrs::wml::w_attr(xml, node, attribute))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(named("hyperlink", "anchor"), named("bookmarkStart", "name"));
    let breaks = xml
        .descendants(xml.root())
        .filter(|node| docrs::wml::is_w(xml, *node, "pageBreakBefore"))
        .count();
    assert_eq!(breaks, 1);
    client.edit(
        "delete_content",
        json!({"path": path, "from": {"text": "Zero"}, "to": {"text": "Two", "block": 7}}),
    );
    assert_eq!(
        contents(&mut client),
        "Table of Contents\nNo headings to list."
    );
}

#[test]
fn edits_never_guess() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start(dir.path());
    client.json(
        "create_document",
        json!({"source": "Same.\n\nSame.\n\nOther.", "docx": "a.docx", "pdf": "a.pdf"}),
    );
    std::fs::copy(dir.path().join("a.docx"), dir.path().join("mine.docx")).unwrap();
    std::fs::copy(dir.path().join("a.pdf"), dir.path().join("mine.pdf")).unwrap();
    let before = std::fs::read(dir.path().join("a.docx")).unwrap();
    for (tool, arguments, reason) in [
        (
            "replace_text",
            json!({"path": "a.docx", "old_text": "Same", "new_text": "New"}),
            "text_ambiguous",
        ),
        (
            "delete_content",
            json!({"path": "a.docx", "from": {"text": "Same."}}),
            "text_ambiguous",
        ),
        (
            "delete_content",
            json!({"path": "a.docx", "from": {"text": "Other.", "block": 1}}),
            "text_does_not_match",
        ),
        (
            "delete_content",
            json!({"path": "a.docx", "from": {"text": "Other."}, "to": {"text": "Same.", "block": 1}}),
            "range_backwards",
        ),
        (
            "add_content",
            json!({"path": "a.docx", "source": "x", "after": {"text": "Gone"}}),
            "text_not_found",
        ),
        (
            "add_content",
            json!({"path": "a.docx", "source": "x", "after": {"block": 1}, "before": {"block": 2}}),
            "one_place",
        ),
        (
            "edit_table",
            json!({"path": "a.docx", "table": {"text": "Other."}, "action": "delete_row", "row": 1}),
            "not_a_table",
        ),
        (
            "replace_text",
            json!({"path": "a.docx", "old_text": "Other", "new_text": "Other"}),
            "nothing_changed",
        ),
        (
            "add_content",
            json!({"path": "mine.docx", "source": "x"}),
            "not_made_here",
        ),
        (
            "add_content",
            json!({"path": "mine.pdf", "source": "x"}),
            "pdf_not_editable",
        ),
        (
            "save_as",
            json!({"path": "a.docx", "to": "mine.pdf"}),
            "output_exists",
        ),
    ] {
        let found = client.refusal(tool, arguments.clone());
        assert_eq!(found, reason, "{tool} {arguments}");
    }
    assert_eq!(std::fs::read(dir.path().join("a.docx")).unwrap(), before);
    assert_eq!(std::fs::read(dir.path().join("mine.docx")).unwrap(), before);

    client.edit(
        "add_content",
        json!({"path": "mine.docx", "source": "Added.", "overwrite": true}),
    );
    client.edit("undo_edit", json!({"path": "mine.docx"}));
    assert_eq!(std::fs::read(dir.path().join("mine.docx")).unwrap(), before);

    client.edit("add_content", json!({"path": "a.docx", "source": "Added."}));
    std::fs::write(dir.path().join("a.docx"), &before).unwrap();
    assert_eq!(
        client.refusal("undo_edit", json!({"path": "a.docx"})),
        "nothing_to_undo"
    );
}
