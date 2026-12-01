//! `layout --stories --line-fingerprints` against the lines of the PDF
//! docrs draws for the same document, read back with the library's test
//! reader and fingerprinted with the command's own code.

#[allow(dead_code)]
#[path = "../src/fingerprint.rs"]
mod fingerprint;
#[allow(dead_code)]
#[path = "../../docrs/tests/support/pdf.rs"]
mod reader;
#[allow(dead_code)]
#[path = "../../docrs/tests/support/glyphs.rs"]
mod text;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const SALT: &str = "parity-salt-0123456789";

/// The reference's bullets are Word's: U+F0B7 in Symbol.
const BULLETS: &str = "\
- First item with a few words
- Second item
  - Nested item
- Last item
";

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_docrs"))
}

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn run(command: &mut Command) -> Vec<u8> {
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    output.stdout
}

fn bullet_list(dir: &Path) -> PathBuf {
    let source = dir.join("bullets.md");
    std::fs::write(&source, BULLETS).unwrap();
    let docx = dir.join("bullets.docx");
    run(bin()
        .arg("from-markdown")
        .arg(&source)
        .arg("--reference")
        .arg(repo("tests/fixtures/pdf/references/inter.docx"))
        .arg("--out")
        .arg(&docx));
    docx
}

/// Each page's line fingerprints, counted.
type Prints = BTreeMap<(usize, String), usize>;

fn drawn_prints(pdf: &Path, salt: &fingerprint::Salt) -> (Prints, String) {
    let pdf = reader::Pdf::parse(&std::fs::read(pdf).unwrap()).unwrap();
    let mut prints = Prints::new();
    let mut all = String::new();
    for (page, glyphs) in text::glyphs(&pdf).into_iter().enumerate() {
        let mut lines: BTreeMap<i64, Vec<text::Glyph>> = BTreeMap::new();
        for glyph in glyphs {
            lines
                .entry((glyph.y * 100.0).round() as i64)
                .or_default()
                .push(glyph);
        }
        for mut glyphs in lines.into_values() {
            glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
            let line: String = glyphs.iter().map(|g| g.text.as_str()).collect();
            all.push_str(&line);
            if let (_, Some(print)) = salt.line(&line) {
                *prints.entry((page + 1, print)).or_default() += 1;
            }
        }
    }
    (prints, all)
}

fn reported_prints(docx: &Path, salt: &Path) -> Prints {
    let stdout = run(bin()
        .args(["--json", "layout", "--stories", "--line-fingerprints"])
        .arg(salt)
        .arg("--font-dir")
        .arg(repo("tests/fixtures/fonts/inter"))
        .arg(docx));
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    let mut prints = Prints::new();
    for page in report["pages"].as_array().unwrap() {
        let number = page["page"].as_u64().unwrap() as usize;
        for line in page["lines"].as_array().unwrap() {
            if let Some(print) = line["fingerprint"].as_str() {
                *prints.entry((number, print.to_string())).or_default() += 1;
            }
        }
    }
    prints
}

#[test]
fn a_bullet_list_s_lines_fingerprint_as_its_pdf_s_text() {
    let dir = tempfile::tempdir().unwrap();
    let docx = bullet_list(dir.path());
    let pdf = dir.path().join("bullets.pdf");
    run(bin()
        .arg("pdf")
        .arg(&docx)
        .arg("--out")
        .arg(&pdf)
        .arg("--font-dir")
        .arg(repo("tests/fixtures/fonts/inter")));
    let salt_file = dir.path().join("salt");
    std::fs::write(&salt_file, SALT).unwrap();
    let salt = fingerprint::Salt::read(&salt_file).unwrap();

    let (drawn, text) = drawn_prints(&pdf, &salt);
    assert_eq!(text.matches('\u{2022}').count(), 4, "{text}");
    let reported = reported_prints(&docx, &salt_file);
    assert_eq!(reported.values().sum::<usize>(), 4);
    assert_eq!(reported, drawn);
}
