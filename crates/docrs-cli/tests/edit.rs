use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use docrs::Document;
use serde_json::Value;

fn docrs(dir: &Path, args: &[&str], input: &str) -> (i32, Value) {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_docrs"))
        .arg("--json")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

fn ok(dir: &Path, args: &[&str], input: &str) -> Value {
    let (code, value) = docrs(dir, args, input);
    assert_eq!(code, 0, "{args:?}: {value}");
    value
}

fn reason(dir: &Path, args: &[&str], input: &str) -> (i32, String) {
    let (code, value) = docrs(dir, args, input);
    let reason = value["error"]["reason"].as_str().unwrap_or_default();
    (code, reason.to_string())
}

fn texts(path: PathBuf) -> Vec<String> {
    Document::open(path)
        .unwrap()
        .blocks(docrs::View::Current)
        .unwrap()
        .into_iter()
        .map(|block| block.text)
        .collect()
}

#[test]
fn a_document_is_built_by_small_edits() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ok(dir, &["from-markdown", "-", "--out", "a.docx"], "# Offer\n");
    let source = "## Prices\n\n| Item | Cost |\n|--|--:|\n| Design | 2 |\n";
    let report = ok(dir, &["insert", "a.docx", "-", "--out", "a.docx"], source);
    assert_eq!(report["count"], 2);
    std::fs::write(dir.join("next.html"), "<h2>Next steps</h2><p>Reply.</p>").unwrap();
    ok(
        dir,
        &[
            "insert",
            "a.docx",
            "next.html",
            "--before",
            "Prices",
            "--out",
            "a.docx",
        ],
        "",
    );
    ok(
        dir,
        &[
            "add-row", "a.docx", "Discount", "-1", "--after", "Design", "--out", "a.docx",
        ],
        "",
    );
    ok(
        dir,
        &[
            "move",
            "a.docx",
            "--from",
            "Next steps",
            "--to",
            "Reply.",
            "--out",
            "b.docx",
        ],
        "",
    );
    let wanted = [
        "Offer",
        "Prices",
        "Item\nCost\nDesign\n2\nDiscount\n-1",
        "Next steps",
        "Reply.",
    ];
    assert_eq!(texts(dir.join("b.docx")), wanted);
    assert_eq!(texts(dir.join("a.docx"))[1], "Next steps");
    ok(
        dir,
        &[
            "delete", "b.docx", "--from", "Prices", "--to", "Design", "--out", "b.docx",
        ],
        "",
    );
    assert_eq!(texts(dir.join("b.docx")), ["Offer", "Next steps", "Reply."]);
}

#[test]
fn an_unclear_edit_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ok(
        dir,
        &["from-markdown", "-", "--out", "a.docx"],
        "Same.\n\nSame.\n",
    );
    let before = std::fs::read(dir.join("a.docx")).unwrap();
    let delete = |block: &str| {
        reason(
            dir,
            &["delete", "a.docx", "--from", block, "--out", "a.docx"],
            "",
        )
    };
    assert_eq!(delete("Same."), (3, "ambiguous_target".to_string()));
    assert_eq!(delete("Absent"), (3, "target_not_found".to_string()));
    assert_eq!(
        reason(dir, &["insert", "a.docx", "-", "--out", "a.docx"], " "),
        (2, "empty_source".to_string())
    );
    assert_eq!(std::fs::read(dir.join("a.docx")).unwrap(), before);
    ok(
        dir,
        &["delete", "a.docx", "--from", "#1", "--out", "a.docx"],
        "",
    );
    assert_eq!(texts(dir.join("a.docx")), ["Same."]);
}

#[test]
fn the_contents_follow_the_headings() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ok(
        dir,
        &["from-markdown", "-", "--toc", "--out", "a.docx"],
        "# One & only\n\nText.\n\n\\newpage\n\n## Two\n",
    );
    let contents = |count: usize| texts(dir.join("a.docx"))[..count].to_vec();
    assert_eq!(
        contents(3),
        ["Table of Contents", "One & only\t2", "Two\t3"]
    );
    ok(
        dir,
        &[
            "insert",
            "a.docx",
            "-",
            "--before",
            "One & only",
            "--out",
            "a.docx",
        ],
        "# Zero\n\n## Two\n",
    );
    assert_eq!(
        contents(5),
        [
            "Table of Contents",
            "Zero\t2",
            "Two\t2",
            "One & only\t2",
            "Two\t3"
        ]
    );
    ok(
        dir,
        &[
            "move", "a.docx", "--from", "Zero", "--after", "Text.", "--out", "a.docx",
        ],
        "",
    );
    assert_eq!(
        contents(5),
        [
            "Table of Contents",
            "Two\t2",
            "One & only\t2",
            "Zero\t2",
            "Two\t3"
        ]
    );
    let document = Document::open(dir.join("a.docx")).unwrap();
    let xml = document.package().xml("word/document.xml").unwrap();
    let breaks = xml
        .descendants(xml.root())
        .filter(|node| docrs::wml::is_w(xml, *node, "pageBreakBefore"))
        .count();
    assert_eq!(breaks, 1);
}

#[test]
fn pages_are_written_as_images() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reference = repo.join("tests/fixtures/pdf/references/inter.docx");
    let fonts = repo.join("tests/fixtures/fonts/inter");
    ok(
        dir,
        &[
            "from-markdown",
            "-",
            "--reference",
            reference.to_str().unwrap(),
            "--out",
            "a.docx",
        ],
        "# One\n\n\\newpage\n\nTwo.\n",
    );
    let report = ok(
        dir,
        &[
            "pdf",
            "a.docx",
            "--out",
            "a.pdf",
            "--images",
            "pages",
            "--font-dir",
            fonts.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(report["pdf"]["pages"], 2);
    assert_eq!(report["images"].as_array().unwrap().len(), 2);
    for page in ["pages/page-1.png", "pages/page-2.png"] {
        let png = std::fs::read(dir.join(page)).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        assert_eq!((side(16), side(20)), (935, 1210));
    }
}
