//! `docs/pdf-warnings.md` lists `pdf::WARNING_CODES`.

use std::path::Path;

use docrs::pdf::WARNING_CODES;

const START: &str = "<!-- warning codes -->\n";
const END: &str = "<!-- end warning codes -->\n";

fn table() -> String {
    let rows: String = WARNING_CODES
        .iter()
        .map(|(code, description)| format!("| `{code}` | {} |\n", description.replace('|', "\\|")))
        .collect();
    format!("| Code | Meaning |\n| -- | -- |\n{rows}")
}

#[test]
fn the_documented_warning_codes_are_the_librarys() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/pdf-warnings.md");
    let page = std::fs::read_to_string(&path).unwrap();
    let (before, rest) = page.split_once(START).expect("start marker");
    let (listed, after) = rest.split_once(END).expect("end marker");
    if std::env::var_os("DOCRS_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, format!("{before}{START}{}{END}{after}", table())).unwrap();
    } else {
        assert_eq!(
            listed,
            table(),
            "rewrite with DOCRS_UPDATE_SNAPSHOTS=1 cargo test -p docrs --test pdf_warning_docs"
        );
    }
}
