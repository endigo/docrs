//! `layout --stories --line-fingerprints` against the lines of the PDF
//! docrs draws for the same document, read back with the library's test
//! reader, and against the text Word's PDF carries, fingerprinted with the
//! command's own code.

#[allow(dead_code)]
#[path = "../src/fingerprint.rs"]
mod fingerprint;
#[allow(dead_code)]
#[path = "../../docrs/tests/support/pdf.rs"]
mod reader;
#[path = "../../docrs/tests/support/mod.rs"]
mod support;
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

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn paragraph(properties: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr>{properties}</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    )
}

/// A Wingdings bullet (U+F0A7) line, then a row whose left cell holds
/// another and whose right cell's line starts 1 pt lower.
fn wingdings_and_a_staggered_row(dir: &Path) -> PathBuf {
    let bullet = r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#;
    let cell = |content: String| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
    };
    let row = cell(paragraph(bullet, "Left cell"))
        + &cell(paragraph(r#"<w:spacing w:before="20"/>"#, "Right cell"));
    let body = paragraph(bullet, "Wingdings item")
        + r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr>"#
        + &row
        + "</w:tr></w:tbl><w:p/>";
    let document =
        format!(r#"<w:document xmlns:w="{W}"><w:body>{body}<w:sectPr/></w:body></w:document>"#);
    let numbering = format!(
        r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="{bullet}"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr><w:rPr><w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#,
        bullet = '\u{F0A7}',
    );
    let package = "http://schemas.openxmlformats.org/package/2006";
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let main = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let members = [
        (
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="{package}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{main}.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="{main}.numbering+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{package}/relationships"><Relationship Id="rId1" Type="{office}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            format!(
                r#"<Relationships xmlns="{package}/relationships"><Relationship Id="rId1" Type="{office}/numbering" Target="numbering.xml"/></Relationships>"#
            ),
        ),
        ("word/document.xml", document),
        ("word/numbering.xml", numbering),
    ];
    let members: Vec<_> = members
        .iter()
        .map(|(name, xml)| support::RawMember::new(name, xml.as_bytes()))
        .collect();
    let docx = dir.join("symbols.docx");
    std::fs::write(&docx, support::build_zip(&members)).unwrap();
    docx
}

/// A Wingdings bullet's line, alone and in a row whose cells' lines start
/// 1 pt apart: `fingerprint` as docrs' PDF carries the bullet (▪),
/// `word_fingerprint` as Word for Mac's does (its low byte, §), and the row
/// joined into one `table_lines` entry in x order at its highest top.
#[test]
fn a_symbol_bullet_gets_word_s_fingerprint_and_a_staggered_row_joins() {
    let dir = tempfile::tempdir().unwrap();
    let docx = wingdings_and_a_staggered_row(dir.path());
    let salt_file = dir.path().join("salt");
    std::fs::write(&salt_file, SALT).unwrap();
    let salt = fingerprint::Salt::read(&salt_file).unwrap();
    let print = |text: &str| serde_json::json!(salt.line(text).1);
    let stdout = run(bin()
        .args(["--json", "layout", "--stories", "--line-fingerprints"])
        .arg(&salt_file)
        .arg("--font-dir")
        .arg(repo("tests/fixtures/fonts/inter"))
        .arg(&docx));
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    let page = &report["pages"][0];

    let item = &page["lines"][0];
    assert_eq!(item["fingerprint"], print("\u{25AA} Wingdings item"));
    assert_eq!(item["word_fingerprint"], print("\u{A7} Wingdings item"));
    assert_ne!(item["fingerprint"], item["word_fingerprint"]);

    let cells: Vec<_> = page["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["in_table"] == true)
        .collect();
    let [left, right] = cells[..] else {
        panic!("{cells:?}")
    };
    let top = |line: &serde_json::Value| line["top"].as_f64().unwrap();
    assert!(
        (top(right) - top(left) - 1.0).abs() < 0.05,
        "{left} {right}"
    );
    assert!(right.get("word_fingerprint").is_none());
    let [row] = &page["table_lines"].as_array().unwrap()[..] else {
        panic!("{}", page["table_lines"])
    };
    assert_eq!(row["top"], left["top"]);
    assert_eq!(row["fingerprint"], print("\u{25AA} Left cellRight cell"));
    assert_eq!(row["word_fingerprint"], print("\u{A7} Left cellRight cell"));
}
