//! `docs/pdf-warnings.md` lists `pdf::WARNING_CODES` and `pdf::NOTE_CODES`.

use std::path::Path;

use docrs::pdf::{NOTE_CODES, WARNING_CODES};

fn table(codes: &[(&str, &str)]) -> String {
    let rows: String = codes
        .iter()
        .map(|(code, description)| format!("| `{code}` | {} |\n", description.replace('|', "\\|")))
        .collect();
    format!("| Code | Meaning |\n| -- | -- |\n{rows}")
}

/// The table between `<!-- {marker} -->` and `<!-- end {marker} -->`.
fn check_table(marker: &str, codes: &[(&str, &str)]) {
    let (start, end) = (
        format!("<!-- {marker} -->\n"),
        format!("<!-- end {marker} -->\n"),
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/pdf-warnings.md");
    let page = std::fs::read_to_string(&path).unwrap();
    let (before, rest) = page.split_once(&start).expect("start marker");
    let (listed, after) = rest.split_once(&end).expect("end marker");
    if std::env::var_os("DOCRS_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(
            &path,
            format!("{before}{start}{}{end}{after}", table(codes)),
        )
        .unwrap();
    } else {
        assert_eq!(
            listed,
            table(codes),
            "rewrite with DOCRS_UPDATE_SNAPSHOTS=1 cargo test -p docrs --test pdf_warning_docs"
        );
    }
}

#[test]
fn the_documented_warning_codes_are_the_librarys() {
    check_table("warning codes", WARNING_CODES);
}

#[test]
fn the_documented_note_codes_are_the_librarys() {
    check_table("note codes", NOTE_CODES);
}

fn docs(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs")
            .join(name),
    )
    .unwrap()
}

/// The `pdf_…` codes a page names in backticks.
fn named_codes(page: &str) -> Vec<&str> {
    page.split('`')
        .skip(1)
        .step_by(2)
        .filter(|quoted| {
            quoted.starts_with("pdf_")
                && quoted.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
        .collect()
}

#[test]
fn the_compatibility_page_says_why_strict_refuses_each_code() {
    let page = docs("compatibility.md");
    let (_, strict) = page
        .split_once("### What `strict` refuses")
        .expect("strict section");
    let (strict, _) = strict.split_once("\n### ").expect("next section");
    let named = named_codes(strict);
    let missing: Vec<_> = WARNING_CODES
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| !named.contains(code))
        .collect();
    assert!(missing.is_empty(), "not in compatibility.md: {missing:?}");
}

#[test]
fn the_compatibility_page_names_only_documented_codes() {
    let warnings = docs("pdf-warnings.md");
    let documented = named_codes(&warnings);
    let page = docs("compatibility.md");
    let unknown: Vec<_> = named_codes(&page)
        .into_iter()
        .filter(|code| !documented.contains(code))
        .collect();
    assert!(unknown.is_empty(), "not in pdf-warnings.md: {unknown:?}");
}
