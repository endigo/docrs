use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_docrs"))
}

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/upstream")
        .join(rel)
}

const FRAGMENTED: &str = "generated/feature-isolated/fragmented-runs.docx";

#[test]
fn replace_writes_only_the_intended_correction() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.docx");
    std::fs::copy(fixture(FRAGMENTED), &input).unwrap();
    let out = dir.path().join("out.docx");
    let status = bin()
        .args(["--json", "replace"])
        .arg(&input)
        .args([
            "--find",
            "payment terms",
            "--with",
            "payment schedule",
            "--out",
        ])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(
        report["save"]["changed_parts"],
        serde_json::json!(["word/document.xml"])
    );

    let diff = bin()
        .args(["--json", "diff"])
        .arg(&input)
        .arg(&out)
        .output()
        .unwrap();
    let diff: serde_json::Value = serde_json::from_slice(&diff.stdout).unwrap();
    assert_eq!(diff["added"], serde_json::json!([]));
    assert_eq!(diff["removed"], serde_json::json!([]));
    assert_eq!(diff["changed"].as_array().unwrap().len(), 1);

    let found = bin()
        .args(["--json", "find"])
        .arg(&out)
        .arg("payment schedule")
        .output()
        .unwrap();
    let found: serde_json::Value = serde_json::from_slice(&found.stdout).unwrap();
    assert_eq!(found["count"], 1);
    let gone = bin()
        .arg("find")
        .arg(&out)
        .arg("payment terms")
        .status()
        .unwrap();
    assert_eq!(gone.code(), Some(3));
}

#[test]
fn refusal_preserves_an_existing_output_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    std::fs::write(&out, b"sentinel bytes").unwrap();
    let output = bin()
        .args(["--json", "replace"])
        .arg(fixture(FRAGMENTED))
        .args(["--find", "hr", "--with", "hour", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let error: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(error["error"]["code"], "ambiguous_target");
    assert_eq!(std::fs::read(&out).unwrap(), b"sentinel bytes");
    let leftovers: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(leftovers.len(), 1);
}

#[test]
fn same_path_save_and_corrupt_input() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.docx");
    std::fs::copy(fixture(FRAGMENTED), &path).unwrap();
    let status = bin()
        .arg("replace")
        .arg(&path)
        .args(["--find", "late surcharge", "--with", "late fee", "--out"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let found = bin()
        .arg("find")
        .arg(&path)
        .arg("late fee")
        .status()
        .unwrap();
    assert!(found.success());

    let corrupt = bin()
        .args(["--json", "outline"])
        .arg(fixture("generated/corrupt/broken-rel.docx"))
        .output()
        .unwrap();
    assert_eq!(corrupt.status.code(), Some(3));
    let error: serde_json::Value = serde_json::from_slice(&corrupt.stdout).unwrap();
    assert_eq!(error["error"]["reason"], "broken_relationship_target");
}

fn json_of(output: &std::process::Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stdout)))
}

#[test]
fn resolve_accepts_every_revision_like_the_ground_truth() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("accepted.docx");
    let listed = bin()
        .args(["--json", "revisions"])
        .arg(fixture("generated/redline/multiround.docx"))
        .output()
        .unwrap();
    let pending = json_of(&listed)["revisions"].as_array().unwrap().len();
    assert!(pending > 0);
    let resolved = bin()
        .args(["--json", "resolve"])
        .arg(fixture("generated/redline/multiround.docx"))
        .arg("--accept")
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(resolved.status.success());
    assert_eq!(json_of(&resolved)["count"], pending);
    let after = bin()
        .args(["--json", "revisions"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(json_of(&after)["revisions"], serde_json::json!([]));
    let diff = bin()
        .args(["--json", "text-diff"])
        .arg(&out)
        .arg(fixture("generated/redline/multiround-accepted.docx"))
        .output()
        .unwrap();
    let diff = json_of(&diff);
    for story in diff["stories"].as_array().unwrap() {
        assert_eq!(story["diff_lines"], serde_json::json!([]), "{story}");
    }
}

#[test]
fn append_reconciles_into_the_body_only() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("appended.docx");
    let output = bin()
        .args(["--json", "append"])
        .arg(fixture("generated/minimal-clean/minimal.docx"))
        .arg(fixture(FRAGMENTED))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report = json_of(&output);
    assert_eq!(report["composition"]["schema"], "paper_composition");
    assert_eq!(
        report["save"]["changed_parts"],
        serde_json::json!(["word/document.xml"])
    );
    let found = bin()
        .arg("find")
        .arg(&out)
        .arg("payment terms")
        .status()
        .unwrap();
    assert!(found.success());
}

#[test]
fn composition_refusals_preserve_an_existing_output_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    std::fs::write(&out, b"sentinel bytes").unwrap();
    let ambiguous = bin()
        .args(["--json", "insert-from"])
        .arg(fixture("generated/minimal-clean/minimal.docx"))
        .arg(fixture(FRAGMENTED))
        .args(["--start", "payment terms", "--anchor", "paragraph", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(ambiguous.status.code(), Some(3));
    assert_eq!(json_of(&ambiguous)["error"]["code"], "ambiguous_target");
    let protected = bin()
        .args(["--json", "append"])
        .arg(fixture(
            "generated/feature-isolated/protected-readonly.docx",
        ))
        .arg(fixture(FRAGMENTED))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(protected.status.code(), Some(3));
    assert_eq!(json_of(&protected)["error"]["code"], "document_protected");
    let invalid = bin()
        .args(["append"])
        .arg(fixture("generated/minimal-clean/minimal.docx"))
        .arg(fixture(FRAGMENTED))
        .args(["--styles", "merge", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(2));
    assert_eq!(std::fs::read(&out).unwrap(), b"sentinel bytes");
    let leftovers: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(leftovers.len(), 1);
}

fn examples(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/markdown")
        .join(rel)
}

#[test]
fn from_markdown_converts_the_showcase_with_the_reference() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("showcase.docx");
    let output = bin()
        .args(["--json", "from-markdown"])
        .arg(examples("showcase.md"))
        .arg("--reference")
        .arg(examples("reference.docx"))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_from_markdown");
    let counts = &report["markdown"]["counts"];
    assert_eq!(counts["tables"], 2);
    assert_eq!(
        counts["images"], 3,
        "images resolve next to the Markdown file"
    );
    assert_eq!(counts["footnotes"], 2);
    assert_eq!(report["markdown"]["warnings"], serde_json::json!([]));
    assert_eq!(report["markdown"]["created_styles"], serde_json::json!([]));
    assert_eq!(
        report["markdown"]["styles"]["code_block"]["name"],
        "Source Code"
    );
    let outline = bin().args(["outline"]).arg(&out).output().unwrap();
    assert!(outline.status.success());
    assert!(String::from_utf8_lossy(&outline.stdout).contains("Quarterly Platform Review"));
}

#[test]
fn from_markdown_reads_stdin_and_fills_a_placeholder() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("memo.docx");
    let mut child = bin()
        .args([
            "from-markdown",
            "-",
            "--placeholder",
            "{{content}}",
            "--reference",
        ])
        .arg(examples("letterhead.docx"))
        .arg("--out")
        .arg(&out)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"## Summary\n\nBody text.\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let outline = bin().args(["outline"]).arg(&out).output().unwrap();
    let text = String::from_utf8_lossy(&outline.stdout).to_string();
    let memo = text.find("MEMORANDUM").unwrap();
    let summary = text.find("Summary").unwrap();
    let footer = text.find("Confidential").unwrap();
    assert!(memo < summary && summary < footer, "{text}");
    assert!(!text.contains("{{content}}"));
}

#[test]
fn from_markdown_refusals_keep_the_output_file() {
    let dir = tempfile::tempdir().unwrap();
    let markdown = dir.path().join("in.md");
    std::fs::write(&markdown, "```\ncode\n```\n\n![x](missing.png)\n").unwrap();
    let out = dir.path().join("out.docx");
    std::fs::write(&out, b"sentinel").unwrap();
    for (flag, code) in [("--strict-styles", 3), ("--strict", 3)] {
        let output = bin()
            .args(["from-markdown"])
            .arg(&markdown)
            .arg(flag)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{flag}");
        assert_eq!(std::fs::read(&out).unwrap(), b"sentinel", "{flag}");
    }
    let output = bin()
        .args(["from-markdown"])
        .arg(&markdown)
        .args(["--style", "nonsense=Normal", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(std::fs::read(&out).unwrap(), b"sentinel");
}

#[test]
fn markdown_reference_and_styles_commands() {
    let dir = tempfile::tempdir().unwrap();
    let reference = dir.path().join("reference.docx");
    let output = bin()
        .args(["markdown-reference", "--out"])
        .arg(&reference)
        .output()
        .unwrap();
    assert!(output.status.success());
    let styles = bin()
        .args(["--json", "markdown-styles"])
        .arg(&reference)
        .output()
        .unwrap();
    let report = json_of(&styles);
    let roles = report["roles"].as_array().unwrap();
    assert_eq!(roles.len(), 41);
    let missing: Vec<&str> = roles
        .iter()
        .filter(|role| role["style"].is_null())
        .map(|role| role["role"].as_str().unwrap())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    let blank = bin().args(["markdown-styles"]).output().unwrap();
    let text = String::from_utf8_lossy(&blank.stdout);
    assert!(text.contains("code_block          missing"), "{text}");
}

#[test]
fn from_markdown_sets_aside_package_quirks_word_tolerates() {
    let reference = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/markdown/templates/docx-template-missing-pandoc-styles.docx");
    let dir = tempfile::tempdir().unwrap();
    let markdown = dir.path().join("in.md");
    std::fs::write(&markdown, "# Advice\n\nBody.\n").unwrap();
    let out = dir.path().join("out.docx");
    let run = |extra: &[&str]| {
        bin()
            .args(["--json", "from-markdown"])
            .arg(&markdown)
            .arg("--reference")
            .arg(&reference)
            .args(extra)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap()
    };
    let output = run(&[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = json_of(&output);
    assert_eq!(report["reference_set_aside"].as_array().unwrap().len(), 2);
    assert!(
        bin()
            .args(["outline"])
            .arg(&out)
            .output()
            .unwrap()
            .status
            .success()
    );

    std::fs::remove_file(&out).unwrap();
    let output = run(&["--strict-package"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(!out.exists());
    let output = run(&["--cover-page"]);
    assert!(output.status.success());
    assert!(json_of(&output)["markdown"]["cover_page"].is_null());
    assert!(!run(&["--cover-page", "--no-cover-page"]).status.success());
}

#[test]
fn replace_all_reports_the_count_and_refuses_when_nothing_matches() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    let output = bin()
        .args(["--json", "replace"])
        .arg(fixture(FRAGMENTED))
        .args([
            "--find",
            "payment terms",
            "--with",
            "payment schedule",
            "--all",
        ])
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report = json_of(&output);
    assert_eq!(report["replaced_count"], 1);
    assert_eq!(report["refused_count"], 0);
    assert_eq!(report["edit"]["replaced_count"], 1);

    std::fs::write(&out, b"sentinel bytes").unwrap();
    for json in [true, false] {
        let mut command = bin();
        if json {
            command.arg("--json");
        }
        let output = command
            .arg("replace")
            .arg(fixture(FRAGMENTED))
            .args(["--find", "no such text", "--with", "x", "--all", "--out"])
            .arg(&out)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(3));
        if json {
            let error = json_of(&output);
            assert_eq!(error["error"]["code"], "target_not_found");
            assert_eq!(error["error"]["reason"], "no_match");
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains("nothing replaced"), "{stderr}");
        }
        assert_eq!(std::fs::read(&out).unwrap(), b"sentinel bytes");
    }
}

#[test]
fn argument_errors_are_json_under_json() {
    for args in [
        &["--json", "replace", "x.docx", "--bogus"][..],
        &["replace", "x.docx", "--nth", "abc", "--json"],
        &["--json"],
        &["--json", "no-such-command"],
    ] {
        let output = bin().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let error = json_of(&output);
        assert_eq!(error["schema_version"], 1, "{args:?}");
        assert_eq!(error["error"]["code"], "invalid_argument", "{args:?}");
        assert_eq!(error["error"]["refusal"], false, "{args:?}");
    }
    let output = bin().args(["replace", "--bogus"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--bogus"));
    for flag in ["--help", "--version"] {
        let output = bin().args(["--json", flag]).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{flag}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("docrs"));
    }
}

#[test]
fn an_unreadable_font_is_an_io_error() {
    let output = bin()
        .args(["--json", "layout"])
        .arg(fixture(FRAGMENTED))
        .args(["--font", "/no/such/font.ttf"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    let error = json_of(&output);
    assert_eq!(error["error"]["code"], "io");
    assert_eq!(error["error"]["reason"], "font_unreadable");
}

#[test]
fn a_panic_is_an_internal_error() {
    if !cfg!(debug_assertions) {
        return;
    }
    let output = bin()
        .args(["--json", "diagnose"])
        .arg(fixture(FRAGMENTED))
        .env("DOCRS_TEST_PANIC", "1")
        .env_remove("RUST_BACKTRACE")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(70));
    let error = json_of(&output);
    assert_eq!(error["schema_version"], 1);
    assert_eq!(error["error"]["code"], "internal");
    assert_eq!(error["error"]["reason"], "internal_panic");
    let message = error["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("panic requested by DOCRS_TEST_PANIC"),
        "{message}"
    );
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = bin()
        .arg("diagnose")
        .arg(fixture(FRAGMENTED))
        .env("DOCRS_TEST_PANIC", "1")
        .env_remove("RUST_BACKTRACE")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(70));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("docrs: internal (internal_panic)"),
        "{stderr}"
    );
    assert!(!stderr.contains("thread 'main' panicked"), "{stderr}");
}

fn tiptap_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/markdown/tiptap")
        .join(name)
}

#[test]
fn each_source_format_has_its_command() {
    let dir = tempfile::tempdir().unwrap();
    let convert = |command: &str, input: &Path, out: &Path| {
        bin()
            .args(["--json", command])
            .arg(input)
            .arg("--reference")
            .arg(examples("reference.docx"))
            .arg("--out")
            .arg(out)
            .output()
            .unwrap()
    };
    let outline_of = |out: &Path| {
        let outline = bin().args(["outline"]).arg(out).output().unwrap();
        String::from_utf8_lossy(&outline.stdout).into_owned()
    };

    let from_json = dir.path().join("json.docx");
    let output = convert("from-json", &tiptap_fixture("core.json"), &from_json);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_from_json");
    assert_eq!(report["markdown"]["counts"]["tables"], 2);
    assert_eq!(
        report["markdown"]["warnings"][0]["code"],
        "remote_image_skipped"
    );
    let text = outline_of(&from_json);
    assert!(text.contains("Advice") && text.contains("After"), "{text}");

    let from_html = dir.path().join("html.docx");
    let output = convert("from-html", &tiptap_fixture("core.html"), &from_html);
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_from_html", "{report}");
    assert_eq!(report["markdown"]["counts"]["tables"], 2);
    assert_eq!(outline_of(&from_html), text);

    let renamed = dir.path().join("page.txt");
    std::fs::copy(tiptap_fixture("core.json"), &renamed).unwrap();
    let output = convert("from-json", &renamed, &dir.path().join("renamed.docx"));
    assert!(output.status.success(), "{}", json_of(&output));
    let output = convert(
        "from-markdown",
        &tiptap_fixture("core.json"),
        &dir.path().join("compat.docx"),
    );
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_from_markdown", "{report}");
    assert_eq!(report["markdown"]["counts"]["tables"], 2, "{report}");

    for command in [
        &["from-tiptap", "-"][..],
        &["from-markdown", "-", "--from", "tiptap"],
    ] {
        let out = dir.path().join("stdin.docx");
        let mut child = bin()
            .args(command)
            .arg("--out")
            .arg(&out)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"From JSON"}]}]}"#)
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{command:?}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(outline_of(&out).contains("From JSON"), "{command:?}");
    }

    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "[1, 2]").unwrap();
    let output = convert("from-json", &bad, &dir.path().join("bad.docx"));
    assert!(!output.status.success());
    let error = json_of(&output);
    assert_eq!(error["error"]["reason"], "tiptap_json_invalid", "{error}");
    let output = bin()
        .args(["--json", "from-markdown", "--from", "docbook"])
        .arg(&bad)
        .arg("--out")
        .arg(dir.path().join("bad.docx"))
        .output()
        .unwrap();
    let error = json_of(&output);
    assert_eq!(error["error"]["reason"], "invalid_format", "{error}");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("tiptap"),
        "{error}"
    );
}

#[test]
fn replace_refuses_nth_with_all() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.docx");
    std::fs::copy(fixture(FRAGMENTED), &input).unwrap();
    let before = std::fs::read(&input).unwrap();
    let out = bin()
        .args(["--json", "replace"])
        .arg(&input)
        .args([
            "--find", "payment", "--with", "x", "--all", "--nth", "2", "--out",
        ])
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["error"]["reason"], "argument_conflict");
    assert_eq!(std::fs::read(&input).unwrap(), before);
}

#[test]
fn layout_lines_prints_one_json_object_a_line() {
    let output = bin()
        .args(["layout", "--lines"])
        .arg(fixture(FRAGMENTED))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut records = stdout
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap());
    let table = records.next().unwrap();
    let looks = table["looks"].as_array().unwrap();
    assert!(table["links"].is_array());
    let lines: Vec<serde_json::Value> = records.collect();
    assert!(!lines.is_empty());
    for line in &lines {
        assert_eq!(line["page"], 1);
        assert_eq!(line["story"], "body");
        for key in ["x", "y", "width", "baseline", "page_width", "page_height"] {
            assert!(line[key].is_number(), "{key}: {line}");
        }
        assert!(line["baseline"].as_f64() > line["y"].as_f64());
        let runs = line["runs"].as_array().unwrap();
        let text: String = runs.iter().map(|r| r["text"].as_str().unwrap()).collect();
        assert_eq!(text, line["text"].as_str().unwrap());
        for run in runs {
            let look = &looks[run["look"].as_u64().unwrap() as usize];
            assert!(look["size"].as_f64().unwrap() > 0.0, "{look}");
        }
    }
    assert!(
        lines
            .iter()
            .any(|l| !l["text"].as_str().unwrap().is_empty())
    );
}

fn stories_strings_are_allowed(value: &serde_json::Value, key: &str) {
    const RELATIVE: [&str; 13] = [
        "page",
        "margin",
        "column",
        "character",
        "paragraph",
        "line",
        "leftMargin",
        "rightMargin",
        "topMargin",
        "bottomMargin",
        "insideMargin",
        "outsideMargin",
        "other",
    ];
    let one_of = |text: &str, known: &[&str]| known.contains(&text);
    match value {
        serde_json::Value::String(text) => {
            let numbered = |prefix: &str| {
                text.strip_prefix(prefix)
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            };
            let allowed = match key {
                "schema" => text == "docrs_layout_stories",
                "part" => {
                    let stem = text
                        .strip_prefix("word/")
                        .and_then(|t| t.strip_suffix(".xml"));
                    stem.is_some_and(|s| s.bytes().all(|b| b.is_ascii_alphanumeric()))
                }
                "story" => {
                    ["body", "footnotes", "endnotes"].contains(&text.as_str())
                        || numbered("header")
                        || numbered("footer")
                }
                "missing_fonts" => true,
                "kind" => one_of(text, &["picture", "text_box", "rule", "other"]),
                "wrap" => one_of(text, &["none", "top_and_bottom", "square", "contour"]),
                "wrap_text" => one_of(text, &["bothSides", "left", "right", "largest", "other"]),
                "keeps" => one_of(text, &["band", "beside", "nothing"]),
                "relative" => one_of(text, &RELATIVE),
                "item_kind" => one_of(text, &["paragraph", "frame", "table", "floating_table"]),
                "from_x" | "from_y" => one_of(text, &["text", "margin", "page", "other"]),
                "y_align" => one_of(
                    text,
                    &[
                        "inline", "top", "center", "bottom", "inside", "outside", "other",
                    ],
                ),
                "x_align" => one_of(
                    text,
                    &["left", "center", "right", "inside", "outside", "other"],
                ),
                "frame_wrap" => one_of(
                    text,
                    &[
                        "auto",
                        "notBeside",
                        "around",
                        "tight",
                        "through",
                        "none",
                        "other",
                    ],
                ),
                "cause" => [
                    "overflow",
                    "manual",
                    "page_break_before",
                    "keep_lines",
                    "section",
                ]
                .contains(&text.as_str()),
                "fingerprint" | "word_fingerprint" => {
                    text.len() == 16 && text.bytes().all(|b| b.is_ascii_hexdigit())
                }
                _ => false,
            };
            assert!(allowed, "{key}: {text}");
        }
        serde_json::Value::Array(items) => {
            for item in items {
                stories_strings_are_allowed(item, key);
            }
        }
        serde_json::Value::Object(fields) => {
            for (field, item) in fields {
                let field = match (key, field.as_str()) {
                    ("first_item", "kind") => "item_kind",
                    ("first_item", "wrap") => "frame_wrap",
                    ("from", _) => "relative",
                    _ => field,
                };
                stories_strings_are_allowed(item, field);
            }
        }
        _ => {}
    }
}

#[test]
fn layout_stories_reports_each_page_s_header_footer_and_objects_without_text() {
    let file = repo("tests/fixtures/markdown/templates/v2/letterhead-header-footer.docx");
    let output = bin()
        .args(["--json", "layout", "--stories"])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["schema"], "docrs_layout_stories");
    assert!(report.get("compatibility_mode").is_some());
    let page = &report["pages"][0];
    assert_eq!(page["header"]["part"], "word/header2.xml");
    assert_eq!(page["header"]["room"]["top"], page["margins"]["header"]);
    assert!(page["body"]["top"].as_f64() >= page["header"]["room"]["bottom"].as_f64());
    let object = &page["objects"][0];
    let field = |key: &str| object[key].as_str().unwrap_or_default().to_string();
    assert_eq!(
        ["story", "kind", "wrap", "keeps"].map(field),
        ["header2", "picture", "none", "nothing"]
    );
    assert_eq!(object["from"]["y"], "page");
    assert_eq!(object["polygon"], serde_json::json!([]));
    assert_eq!(page["header"]["first_item"]["kind"], "paragraph");
    let line = &page["lines"][0];
    let number = |key: &str| line[key].as_f64().unwrap();
    assert!(number("x") >= page["margins"]["left"].as_f64().unwrap());
    assert!(number("x") + number("width") <= number("right"));
    assert_eq!(
        (&object["nested"], &object["took_room"]),
        (&serde_json::json!(false), &serde_json::json!(false))
    );
    stories_strings_are_allowed(&report, "");
    for alt in ["Logo 2", "Synthetic logo"] {
        assert!(!stdout.contains(alt), "{alt} in {stdout}");
    }
}

#[test]
fn layout_stories_fingerprints_lines_without_text_or_salt() {
    let file = repo("tests/fixtures/markdown/templates/v2/letterhead-header-footer.docx");
    let dir = tempfile::tempdir().unwrap();
    let stories = |salt: &str| {
        let path = dir.path().join("salt");
        std::fs::write(&path, format!("{salt}\n")).unwrap();
        let output = bin()
            .args(["--json", "layout", "--stories", "--line-fingerprints"])
            .arg(&path)
            .arg(&file)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0));
        String::from_utf8(output.stdout).unwrap()
    };
    let salt = "salt-0123456789-abcdef";
    let stdout = stories(salt);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["line_fingerprints"], true);
    stories_strings_are_allowed(&report, "");
    assert!(!stdout.contains(salt));
    let lines = bin()
        .args(["layout", "--lines"])
        .arg(&file)
        .output()
        .unwrap();
    let texts: Vec<String> = String::from_utf8(lines.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|line| Some(line["text"].as_str()?.trim().to_string()))
        .filter(|text| text.len() > 3)
        .collect();
    assert!(!texts.is_empty());
    for text in texts {
        assert!(!stdout.contains(&text), "{text} in the report");
    }
    let body: Vec<&serde_json::Value> = report["pages"][0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["story"] == "body")
        .collect();
    assert!(body[0]["letters"].as_u64() > Some(0));
    let other: serde_json::Value =
        serde_json::from_str(&stories("another-salt-0123456789")).unwrap();
    assert_ne!(
        body[0]["fingerprint"],
        other["pages"][0]["lines"][2]["fingerprint"]
    );
    assert_eq!(body[0]["top"], other["pages"][0]["lines"][2]["top"]);
}

#[test]
fn layout_stories_refuses_a_short_or_missing_salt() {
    let file = repo("tests/fixtures/markdown/templates/v2/letterhead-header-footer.docx");
    let dir = tempfile::tempdir().unwrap();
    let short = dir.path().join("salt");
    std::fs::write(&short, "tiny1\n").unwrap();
    let output = bin()
        .args(["--json", "layout", "--stories", "--line-fingerprints"])
        .arg(&short)
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("salt_too_short") && !stdout.contains("tiny1"));
    let missing = bin()
        .args(["layout", "--stories", "--line-fingerprints"])
        .arg(dir.path().join("none"))
        .arg(&file)
        .output()
        .unwrap();
    assert_ne!(missing.status.code(), Some(0));
    let without_stories = bin()
        .args(["layout", "--line-fingerprints"])
        .arg(&short)
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(without_stories.status.code(), Some(2));
}

#[test]
fn layout_lines_shows_repeated_headers_and_continued_rows() {
    let rows = |fixture: &str| -> Vec<serde_json::Value> {
        let output = bin()
            .args(["layout", "--lines"])
            .arg(repo("tests/fixtures/layout/geometry").join(fixture))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0));
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter(|record| record.get("row").is_some())
            .collect()
    };
    let headers = rows("header-rows.docx");
    let repeated = headers.iter().filter(|row| row["repeat"] == true);
    assert_eq!(repeated.count(), 12);
    let long: Vec<_> = rows("row-three-pages.docx")
        .into_iter()
        .filter(|row| row["row"] == 1)
        .collect();
    let flags: Vec<_> = long
        .iter()
        .map(|row| {
            (
                row["page"].clone(),
                row["first"].clone(),
                row["last"].clone(),
            )
        })
        .collect();
    assert_eq!(
        flags,
        [(1, true, false), (2, false, false), (3, false, true)].map(|(page, first, last)| (
            page.into(),
            first.into(),
            last.into()
        ))
    );
    for row in &long {
        let cells = row["cells"].as_array().unwrap();
        assert_eq!(cells.len(), 2);
        for key in ["x", "width", "from", "to"] {
            assert!(cells[0][key].is_number(), "{key}: {row}");
        }
    }
}

#[test]
fn layout_lines_puts_the_showcase_footnotes_where_word_does() {
    let lines = lines_through_reference(&examples("showcase.md"), true);
    let cited = lines
        .iter()
        .find(|l| l["text"] == "Footnotes work too.1 A second reference uses another note.2")
        .unwrap();
    assert_eq!(cited["page"], 2);
    let notes: Vec<(&str, f64)> = lines
        .iter()
        .filter(|l| l["story"] == "footnotes" && l["text"] != "")
        .map(|l| (l["text"].as_str().unwrap(), l["baseline"].as_f64().unwrap()))
        .collect();
    let word = [
        ("1 A short footnote with formatting and a link.", 746.16),
        ("2 A footnote with two paragraphs.", 757.44),
        (
            "Its second paragraph is indented in the Markdown source.",
            768.72,
        ),
    ];
    assert_eq!(notes.len(), word.len(), "{notes:?}");
    for ((text, baseline), (word_text, word_baseline)) in notes.iter().zip(word) {
        assert_eq!(*text, word_text);
        assert!(near(*baseline, word_baseline), "{text}: {baseline}");
    }
    assert!(
        lines
            .iter()
            .filter(|l| l["story"] == "footnotes")
            .all(|l| l["page"] == 2)
    );
}

fn lines_through_reference(source: &std::path::Path, toc: bool) -> Vec<serde_json::Value> {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    let mut convert = bin();
    convert
        .args(["--json", "from-markdown"])
        .arg(source)
        .arg("--reference")
        .arg(examples("reference.docx"))
        .arg("--out")
        .arg(&out);
    if toc {
        convert.arg("--toc");
    }
    assert!(convert.output().unwrap().status.success());
    let output = bin()
        .args(["layout", "--lines"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn note_baselines(lines: &[serde_json::Value], page: u64) -> Vec<f64> {
    lines
        .iter()
        .filter(|l| l["story"] == "footnotes" && l["page"] == page && l["text"] != "")
        .map(|l| l["baseline"].as_f64().unwrap())
        .collect()
}

fn near(ours: f64, word: f64) -> bool {
    (ours - word).abs() < 0.5
}

#[test]
fn layout_lines_continue_a_long_note_where_word_does() {
    let mut markdown = String::from(
        "# A note over three pages\n\nThis paragraph cites a long note.[^long] The body goes on after it.\n",
    );
    for n in 1..25 {
        markdown += &format!(
            "\nBody paragraph {n} keeps the text flowing so that the pages fill with ordinary lines of prose around the note.\n"
        );
    }
    markdown += "\n[^long]: The note starts on the page of its reference.\n";
    for n in 1..70 {
        markdown += &format!(
            "\n    Note paragraph {n}: a note this long cannot fit on one page, so Word continues it under the continuation separator.\n"
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("long-note.md");
    std::fs::write(&source, markdown).unwrap();
    let lines = lines_through_reference(&source, false);
    let cited = lines
        .iter()
        .find(|l| l["text"] == "This paragraph cites a long note.1 The body goes on after it.")
        .unwrap();
    assert!(near(cited["baseline"].as_f64().unwrap(), 127.68), "{cited}");
    let first = note_baselines(&lines, 1);
    assert_eq!(first.len(), 53);
    assert!(
        near(first[0], 178.08) && near(first[52], 768.72),
        "{first:?}"
    );
    let second = note_baselines(&lines, 2);
    assert!(near(second[0], 98.40), "{second:?}");
    assert!(near(*second.last().unwrap(), 768.72), "{second:?}");
    let rule = lines
        .iter()
        .find(|l| l["story"] == "footnotes" && l["page"] == 2)
        .unwrap();
    assert_eq!(
        rule["text"], "",
        "page 2 opens with the continuation separator"
    );
    assert!(near(note_baselines(&lines, 3)[0], 484.80));
    assert!(
        !lines.iter().any(|l| l["story"] == "body" && l["page"] == 2),
        "the body resumes on page 3"
    );
    assert_eq!(
        lines.iter().map(|l| l["page"].as_u64().unwrap()).max(),
        Some(4)
    );
}

#[test]
fn layout_lines_ends_quietly_when_its_reader_stops() {
    use std::io::{BufRead, BufReader};
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("long.md");
    let docx = dir.path().join("long.docx");
    std::fs::write(&source, "A line of text.\n\n".repeat(3000)).unwrap();
    let status = bin()
        .arg("from-markdown")
        .arg(&source)
        .arg("--out")
        .arg(&docx)
        .status()
        .unwrap();
    assert!(status.success());
    let mut child = bin()
        .args(["layout", "--lines"])
        .arg(&docx)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert!(first.starts_with('{'), "{first}");
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

const INTER_DIR: &str = "tests/fixtures/fonts/inter";

fn font_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let inter = repo(INTER_DIR).join("Inter[opsz,wght].ttf");
    std::fs::copy(inter, dir.path().join("Inter.ttf")).unwrap();
    std::fs::write(dir.path().join("OFL.txt"), "licence").unwrap();
    std::fs::write(dir.path().join("broken.TTF"), "not a font").unwrap();
    let big = std::fs::File::create(dir.path().join("huge.otf")).unwrap();
    big.set_len(65 << 20).unwrap();
    dir
}

fn skipped(report: &serde_json::Value, key: &str) -> Vec<(String, String)> {
    report[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let path = std::path::Path::new(item["path"].as_str().unwrap());
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, item["reason"].as_str().unwrap().to_string())
        })
        .collect()
}

#[test]
fn fonts_lists_faces_and_the_directory_files_it_skips() {
    let dir = font_dir();
    let output = bin()
        .args(["--json", "fonts", "--font-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_fonts");
    let files = report["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0]["faces"],
        serde_json::json!([{"family": "Inter", "bold": false, "italic": false, "style": "regular", "variable": true, "word_family": null, "cff": false, "embeddable": true, "subsettable": true}])
    );
    assert_eq!(
        skipped(&report, "skipped"),
        [
            ("broken.TTF".into(), "font_format_unsupported".into()),
            ("huge.otf".into(), "font_file_too_large".into()),
        ]
    );

    let output = bin()
        .args(["--json", "fonts"])
        .arg(repo(INTER_DIR).join("OFL.txt"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        json_of(&output)["error"]["reason"],
        "font_format_unsupported"
    );
}

type Retag = (&'static [u8; 4], &'static [u8; 4]);

fn retagged(font: &mut [u8], tags: &[Retag]) {
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    for record in (12..12 + 16 * count).step_by(16) {
        if let Some((_, to)) = tags
            .iter()
            .find(|(from, _)| font[record..record + 4] == from[..])
        {
            font[record..record + 4].copy_from_slice(*to);
        }
    }
}

#[test]
fn an_sbix_or_cbdt_colour_font_is_listed_and_another_bitmap_only_one_refused() {
    let emoji = std::fs::read(repo(
        "tests/fixtures/fonts/noto-emoji/NotoEmoji-Regular.ttf",
    ))
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cases: [(&str, &[Retag]); 3] = [
        ("sbix.ttf", &[(b"glyf", b"glyx"), (b"gasp", b"sbix")]),
        (
            "cbdt.ttf",
            &[(b"glyf", b"glyx"), (b"gasp", b"CBDT"), (b"post", b"CBLC")],
        ),
        (
            "ebdt.ttf",
            &[(b"glyf", b"glyx"), (b"gasp", b"EBDT"), (b"post", b"EBLC")],
        ),
    ];
    for (name, tags) in cases {
        let mut font = emoji.clone();
        retagged(&mut font, tags);
        std::fs::write(dir.path().join(name), font).unwrap();
    }
    let output = bin()
        .args(["--json", "fonts", "--font-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report = json_of(&output);
    let mut listed: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| {
            let path = std::path::Path::new(file["path"].as_str().unwrap());
            path.file_name().unwrap().to_string_lossy().into_owned()
        })
        .collect();
    listed.sort();
    assert_eq!(listed, ["cbdt.ttf", "sbix.ttf"]);
    assert_eq!(
        skipped(&report, "skipped"),
        [("ebdt.ttf".into(), "font_format_unsupported".into())]
    );
}

#[test]
fn a_supplied_font_measures_the_contents_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let convert = |fonts: &[&std::ffi::OsStr]| {
        let output = bin()
            .args(["--json", "from-markdown"])
            .arg(repo("tests/fixtures/pdf/sources/toc.md"))
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .arg("--out")
            .arg(dir.path().join("toc.docx"))
            .args(fonts)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0));
        json_of(&output)
    };
    let without = convert(&[]);
    assert_eq!(
        without["markdown"]["toc"]["missing_fonts"],
        serde_json::json!(["Inter"])
    );
    assert!(without.get("fonts_skipped").is_none());
    let fonts = font_dir();
    let with = convert(&["--font-dir".as_ref(), fonts.path().as_os_str()]);
    assert_eq!(
        with["markdown"]["toc"]["missing_fonts"],
        serde_json::json!([])
    );
    assert_eq!(skipped(&with, "fonts_skipped").len(), 2);

    let output = bin()
        .args(["--json", "layout"])
        .arg(dir.path().join("toc.docx"))
        .arg("--font")
        .arg(repo(INTER_DIR).join("OFL.txt"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn pdf_preflight_prints_the_report() {
    let output = bin()
        .args(["--json", "pdf", "--preflight"])
        .arg(fixture("generated/feature-isolated/textbox.docx"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    let codes: Vec<&str> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"pdf_text_box_skipped"), "{codes:?}");
    assert_eq!(report["set_aside"], serde_json::json!([]));
    let help = bin().arg("--help").output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(
        help.contains("pdf") && help.contains("experimental"),
        "{help}"
    );
}

fn inter_memo(dir: &Path) -> PathBuf {
    let docx = dir.join("memo.docx");
    let output = bin()
        .arg("from-markdown")
        .arg(repo("tests/fixtures/pdf/sources/memo.md"))
        .arg("--reference")
        .arg(repo("tests/fixtures/pdf/references/inter.docx"))
        .arg("--out")
        .arg(&docx)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    docx
}

fn is_pdf(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| bytes.starts_with(b"%PDF-1.7"))
}

#[test]
fn pdf_writes_the_document_with_the_fonts_given() {
    let dir = tempfile::tempdir().unwrap();
    let docx = inter_memo(dir.path());
    let pdf = dir.path().join("memo.pdf");
    let output = bin()
        .args(["--json", "pdf"])
        .arg(&docx)
        .arg("--out")
        .arg(&pdf)
        .arg("--font-dir")
        .arg(repo(INTER_DIR))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = json_of(&output);
    assert_eq!(report["schema"], "docrs_pdf");
    assert_eq!(report["pdf"]["pages"], 2);
    assert!(is_pdf(&pdf));

    let missing = dir.path().join("missing.pdf");
    let output = bin()
        .args(["--json", "pdf"])
        .arg(&docx)
        .arg("--out")
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let error = &json_of(&output)["error"];
    assert_eq!(error["reason"], "pdf_font_program_missing");
    assert_eq!(error["details"]["missing_fonts"][0]["family"], "Inter");
    assert!(!missing.exists());

    let output = bin().arg("pdf").arg(&docx).output().unwrap();
    assert_eq!(output.status.code(), Some(2), "--out or --preflight");
}

#[test]
fn pdf_falls_back_and_references_fonts_by_name_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let docx = inter_memo(dir.path());
    let pdf = dir.path().join("memo.pdf");
    let run = |args: &[&str]| {
        bin()
            .args(["--json", "pdf"])
            .arg(&docx)
            .arg("--out")
            .arg(&pdf)
            .args(args)
            .output()
            .unwrap()
    };
    let serif = repo("tests/fixtures/fonts/liberation/LiberationSerif-Regular.ttf");
    let serif = serif.to_str().unwrap();
    let output = run(&["--font", serif, "--fallback", "serif=Liberation Serif"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = json_of(&output);
    assert_eq!(report["pdf"]["warnings"][0]["code"], "pdf_font_substituted");
    let fonts = report["pdf"]["fonts"].as_array().unwrap();
    assert!(
        fonts.iter().any(|f| f["requested_family"] == "Inter"
            && f["selected_family"] == "Liberation Serif"
            && f["source"] == "fallback"),
        "{report}"
    );
    let output = run(&[
        "--font",
        serif,
        "--fallback",
        "serif=Liberation Serif",
        "--strict",
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(json_of(&output)["error"]["reason"], "pdf_not_faithful");
    let output = run(&["--allow-unembedded"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        json_of(&output)["pdf"]["warnings"][0]["code"],
        "pdf_font_not_embedded"
    );
    let output = run(&["--fallback", "cursive=Inter"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(json_of(&output)["error"]["reason"], "fallback_invalid");
}

#[test]
fn a_declared_fallback_leaves_words_layout_alone() {
    let dir = tempfile::tempdir().unwrap();
    let docx = dir.path().join("memo.docx");
    let output = bin()
        .arg("from-markdown")
        .arg(repo("tests/fixtures/pdf/sources/memo.md"))
        .arg("--reference")
        .arg(repo("tests/fixtures/pdf/references/arial.docx"))
        .arg("--out")
        .arg(&docx)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let lines = |args: &[&str]| {
        let output = bin()
            .args(["layout", "--lines"])
            .arg(&docx)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let inter = repo(INTER_DIR);
    let inter = inter.to_str().unwrap();
    let word = lines(&[]);
    assert_eq!(word.matches("\"page\":").count(), 47);
    assert_eq!(
        lines(&["--font-dir", inter, "--fallback", "sans=Inter"]),
        word
    );
    let pdf = lines(&["--font-dir", inter, "--fallback", "sans=Inter", "--pdf"]);
    assert_ne!(pdf, word, "the PDF measures Arial's text in Inter");
    let output = bin()
        .args(["--json", "layout", "--lines"])
        .arg(&docx)
        .args(["--fallback", "sans=Inter"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error = &json_of(&output)["error"];
    assert_eq!(error["reason"], "fallback_not_supplied");
    assert!(
        error["message"].as_str().unwrap().contains("Inter"),
        "{error}"
    );
}

#[test]
fn pdf_links_and_outline_can_be_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("linked.md");
    std::fs::write(&source, "# Heading\n\nA [link](https://example.com).\n").unwrap();
    let written = |flags: &[&str]| {
        let out = dir.path().join(format!("linked{}.pdf", flags.join("")));
        let output = bin()
            .arg("from-markdown")
            .arg(&source)
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .args(["--format", "pdf", "--font-dir"])
            .arg(repo(INTER_DIR))
            .args(flags)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
        let bytes = std::fs::read(&out).unwrap();
        let has = |key: &[u8]| bytes.windows(key.len()).any(|w| w == key);
        (has(b"/Annots"), has(b"/Outlines"))
    };
    assert_eq!(written(&[]), (true, true));
    assert_eq!(written(&["--no-links"]), (false, true));
    assert_eq!(written(&["--no-outline"]), (true, false));
    assert_eq!(written(&["--no-links", "--no-outline"]), (false, false));
}

#[test]
fn pdf_refuses_to_write_over_its_input() {
    let dir = tempfile::tempdir().unwrap();
    let docx = inter_memo(dir.path());
    let before = std::fs::read(&docx).unwrap();
    let hard = dir.path().join("hard.pdf");
    std::fs::hard_link(&docx, &hard).unwrap();
    let through_new_directory = dir.path().join("new").join("..").join("memo.docx");
    let outs = vec![docx.clone(), hard, through_new_directory];
    #[cfg(unix)]
    let outs = {
        let mut outs = outs;
        let soft = dir.path().join("soft.pdf");
        std::os::unix::fs::symlink(&docx, &soft).unwrap();
        outs.push(soft);
        let dangling = dir.path().join("dangling.pdf");
        std::os::unix::fs::symlink("nodir/../memo.docx", &dangling).unwrap();
        outs.push(dangling);
        outs
    };
    for out in outs {
        let output = bin()
            .args(["--json", "pdf"])
            .arg(&docx)
            .arg("--out")
            .arg(&out)
            .arg("--font-dir")
            .arg(repo(INTER_DIR))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{}", out.display());
        assert_eq!(json_of(&output)["error"]["reason"], "output_is_input");
        assert_eq!(std::fs::read(&docx).unwrap(), before);
    }
    let reference = dir.path().join("reference.docx");
    std::fs::copy(repo("tests/fixtures/pdf/references/inter.docx"), &reference).unwrap();
    let kept = std::fs::read(&reference).unwrap();
    let output = bin()
        .args(["--json", "from-markdown"])
        .arg(repo("tests/fixtures/pdf/sources/memo.md"))
        .arg("--reference")
        .arg(&reference)
        .args(["--format", "pdf", "--out"])
        .arg(dir.path().join("other").join("..").join("reference.docx"))
        .arg("--font-dir")
        .arg(repo(INTER_DIR))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(json_of(&output)["error"]["reason"], "output_is_input");
    assert_eq!(std::fs::read(&reference).unwrap(), kept);
    for made in ["new", "nodir", "other"] {
        assert!(!dir.path().join(made).exists(), "a refusal left {made}/");
    }
}

#[cfg(unix)]
#[test]
fn pdf_replaces_a_named_pipe_output_without_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let docx = inter_memo(dir.path());
    let fifo = dir.path().join("out.pdf");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|status| status.success()) {
        eprintln!("skipped: mkfifo is unavailable");
        return;
    }
    let mut child = bin()
        .args(["--json", "pdf"])
        .arg(&docx)
        .arg("--out")
        .arg(&fifo)
        .arg("--font-dir")
        .arg(repo(INTER_DIR))
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > std::time::Duration::from_secs(60) {
            child.kill().unwrap();
            panic!("docrs pdf blocked on the named pipe");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert!(status.success());
    assert!(std::fs::read(&fifo).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn each_convert_command_writes_pdf_with_format_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let sources = [
        ("from-markdown", repo("tests/fixtures/pdf/sources/memo.md")),
        ("from-html", dir.path().join("page.html")),
        ("from-json", dir.path().join("doc.json")),
    ];
    std::fs::write(
        &sources[1].1,
        "<h1>Title</h1><p>Some <strong>bold</strong> text.</p>",
    )
    .unwrap();
    std::fs::write(
        &sources[2].1,
        r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Hello"}]}]}"#,
    )
    .unwrap();
    for (command, source) in &sources {
        let out = dir.path().join(format!("{command}.pdf"));
        let output = bin()
            .args(["--json", command])
            .arg(source)
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .args(["--format", "pdf", "--out"])
            .arg(&out)
            .arg("--font-dir")
            .arg(repo(INTER_DIR))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{command}: {output:?}");
        let report = json_of(&output);
        assert!(report["pdf"]["pages"].as_u64().unwrap() >= 1, "{report}");
        assert!(report.get("save").is_none());
        assert!(is_pdf(&out), "{command}");
    }
    let docx = dir.path().join("named.pdf");
    let output = bin()
        .arg("from-html")
        .arg(&sources[1].1)
        .arg("--out")
        .arg(&docx)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(
        std::fs::read(&docx).unwrap().starts_with(b"PK"),
        "the extension never picks the format"
    );
    let output = bin()
        .arg("from-html")
        .arg(&sources[1].1)
        .args(["--format", "pdf", "--strict", "--out"])
        .arg(dir.path().join("strict.pdf"))
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "no font program for the default fonts"
    );
}

fn merge_across_pages_html() -> String {
    let rows: String = (1..80)
        .map(|n| format!("<tr><td>row {n}</td></tr>"))
        .collect();
    let merged = "merged<br>".repeat(60);
    format!(
        r#"<table><tbody><tr><td rowspan="80" style="vertical-align: middle">{merged}</td><td>row 0</td></tr>{rows}</tbody></table>"#
    )
}

#[test]
fn a_conversion_to_pdf_prints_the_pdf_s_warnings() {
    let dir = tempfile::tempdir().unwrap();
    let html = dir.path().join("merge.html");
    std::fs::write(&html, merge_across_pages_html()).unwrap();
    let output = bin()
        .arg("from-html")
        .arg(&html)
        .arg("--reference")
        .arg(repo("tests/fixtures/pdf/references/inter.docx"))
        .args(["--format", "pdf", "--out"])
        .arg(dir.path().join("merge.pdf"))
        .arg("--font-dir")
        .arg(repo(INTER_DIR))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("\n  warning: pdf_layout_feature_ignored: "),
        "{text}"
    );
}

#[test]
fn pdf_warns_of_an_aligned_merge_across_pages_and_strict_exits_3() {
    let dir = tempfile::tempdir().unwrap();
    let html = dir.path().join("merge.html");
    std::fs::write(&html, merge_across_pages_html()).unwrap();
    let docx = dir.path().join("merge.docx");
    let output = bin()
        .arg("from-html")
        .arg(&html)
        .arg("--reference")
        .arg(repo("tests/fixtures/pdf/references/inter.docx"))
        .arg("--out")
        .arg(&docx)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = dir.path().join("merge.pdf");
    let run = |args: &[&str]| {
        bin()
            .args(["--json", "pdf"])
            .arg(&docx)
            .arg("--out")
            .arg(&pdf)
            .arg("--font-dir")
            .arg(repo(INTER_DIR))
            .args(args)
            .output()
            .unwrap()
    };
    let output = run(&["--strict"]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert_eq!(json_of(&output)["error"]["reason"], "pdf_not_faithful");
    assert!(!pdf.exists());
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let warnings = &json_of(&output)["pdf"]["warnings"];
    assert!(
        warnings.as_array().unwrap().iter().any(|w| {
            w["code"] == "pdf_layout_feature_ignored"
                && w["subject"] == "merged cell alignment across pages"
        }),
        "{warnings}"
    );
    assert!(is_pdf(&pdf));
}

#[test]
fn a_closed_output_pipe_ends_outline_and_layout_with_exit_0() {
    let large = fixture("generated/large/large-5000-paragraphs.docx");
    for args in [
        &["outline"][..],
        &["--json", "outline"],
        &["layout"],
        &["--json", "layout"],
        &["layout", "--lines"],
    ] {
        let mut child = bin()
            .args(args)
            .arg(&large)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let output = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {stderr}");
        assert!(stderr.is_empty(), "{args:?}: {stderr}");
    }
}

#[test]
fn from_markdown_stops_reading_a_source_past_max_source_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    let cap = 4usize << 20;
    let source = |len: usize| format!("a{}", " ".repeat(len - 1));
    let markdown = dir.path().join("in.md");
    std::fs::write(&markdown, source(cap)).unwrap();
    let run = |input: &Path| {
        bin()
            .args(["--json", "from-markdown"])
            .arg(input)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap()
    };
    assert!(run(&markdown).status.success());
    std::fs::write(&markdown, source(cap + 3)).unwrap();
    let refused = run(&markdown);
    assert_eq!(refused.status.code(), Some(4));
    let report = String::from_utf8_lossy(&refused.stdout).to_string();
    assert!(
        report.contains("max_source_bytes") && report.contains("4194307"),
        "{report}"
    );

    let mut child = bin()
        .args(["--json", "from-markdown", "-", "--out"])
        .arg(&out)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        use std::io::Write;
        let _ = stdin.write_all(source(cap + 3).as_bytes());
    });
    let refused = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert_eq!(refused.status.code(), Some(4));
    let report = String::from_utf8_lossy(&refused.stdout).to_string();
    assert!(
        report.contains("max_source_bytes") && report.contains("4194305"),
        "{report}"
    );
}

#[test]
fn zero_width_characters_no_font_maps_convert_to_pdf_without_warnings() {
    let dir = tempfile::tempdir().unwrap();
    let serif = repo("tests/fixtures/fonts/liberation/LiberationSerif-Regular.ttf");
    for ch in ['\u{200B}', '\u{2060}', '\u{FEFF}', '\u{200C}', '\u{200D}'] {
        let span = |text: &str| {
            format!(r#"<p><span style="font-family: 'Liberation Serif'">{text}</span></p>"#)
        };
        let html = dir.path().join("cell.html");
        std::fs::write(
            &html,
            format!(
                "{}<table><tr><td>{}</td><td>{}</td></tr></table>",
                span(&format!("Signed{ch}here")),
                span("Signed"),
                span(&ch.to_string()),
            ),
        )
        .unwrap();
        let output = bin()
            .args(["--json", "from-html"])
            .arg(&html)
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .arg("--out")
            .arg(dir.path().join("cell.pdf"))
            .args(["--format", "pdf", "--strict", "--font"])
            .arg(&serif)
            .arg("--font-dir")
            .arg(repo(INTER_DIR))
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "U+{:04X} {output:?}",
            ch as u32
        );
        assert_eq!(json_of(&output)["pdf"]["warnings"], serde_json::json!([]));
    }
}

#[test]
fn an_alias_to_a_supplied_emoji_font_draws_emoji_the_run_font_lacks() {
    let dir = tempfile::tempdir().unwrap();
    let html = dir.path().join("emoji.html");
    std::fs::write(
        &html,
        r#"<p><span style="font-family: 'Liberation Serif'">&#x2705; Fees were discussed &#x1F534;</span></p>"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        bin()
            .args(["--json", "from-html"])
            .arg(&html)
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .arg("--out")
            .arg(dir.path().join("emoji.pdf"))
            .args(["--format", "pdf", "--strict", "--font"])
            .arg(repo(
                "tests/fixtures/fonts/liberation/LiberationSerif-Regular.ttf",
            ))
            .arg("--font")
            .arg(repo(
                "tests/fixtures/fonts/noto-emoji/NotoEmoji-Regular.ttf",
            ))
            .args(args)
            .output()
            .unwrap()
    };
    let output = run(&["--alias", "Apple Color Emoji=Noto Emoji"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = json_of(&output);
    assert_eq!(report["pdf"]["warnings"], serde_json::json!([]));
    assert!(
        report["pdf"]["fonts"].as_array().unwrap().iter().any(|f| {
            f["requested_family"] == "Liberation Serif"
                && f["selected_family"] == "Noto Emoji"
                && f["source"] == "symbols"
        }),
        "{report}"
    );
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(json_of(&output)["error"]["reason"], "pdf_glyph_missing");
    let output = run(&["--alias", "Apple Color Emoji"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(json_of(&output)["error"]["reason"], "alias_invalid");
}

#[test]
fn an_aliased_emoji_font_draws_skin_tones_flags_and_keycaps_and_an_emoji_with_u_fe0f_passes_strict()
{
    let dir = tempfile::tempdir().unwrap();
    let run = |text: &str, args: &[&str]| {
        let html = dir.path().join("emoji.html");
        std::fs::write(
            &html,
            format!(r#"<p><span style="font-family: 'Liberation Serif'">Fees {text} discussed</span></p>"#),
        )
        .unwrap();
        let output = bin()
            .args(["--json", "from-html"])
            .arg(&html)
            .arg("--reference")
            .arg(repo("tests/fixtures/pdf/references/inter.docx"))
            .arg("--out")
            .arg(dir.path().join("emoji.pdf"))
            .args(["--format", "pdf", "--font"])
            .arg(repo(
                "tests/fixtures/fonts/liberation/LiberationSerif-Regular.ttf",
            ))
            .arg("--font")
            .arg(repo(
                "tests/fixtures/fonts/noto-emoji/NotoEmoji-Regular.ttf",
            ))
            .args(args)
            .output()
            .unwrap();
        (output.status.code(), json_of(&output))
    };
    const ALIAS: [&str; 2] = ["--alias", "Apple Color Emoji=Noto Emoji"];
    let (status, report) = run(
        "\u{2705}\u{FE0F} \u{26A0}\u{FE0F}",
        &[&ALIAS[..], &["--strict"]].concat(),
    );
    assert_eq!(status, Some(0), "{report}");
    assert_eq!(report["pdf"]["warnings"], serde_json::json!([]));
    let sequences = "\u{1F44D}\u{1F3FD} \u{1F1FA}\u{1F1F8} 1\u{FE0F}\u{20E3}";
    let (status, report) = run(sequences, &ALIAS);
    assert_eq!(status, Some(0), "{report}");
    let warnings = report["pdf"]["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().all(|w| w["code"] == "pdf_text_unsupported"),
        "{report}"
    );
    let (status, report) = run(sequences, &[]);
    assert_eq!(status, Some(3));
    assert_eq!(report["error"]["reason"], "pdf_glyph_missing");
}
