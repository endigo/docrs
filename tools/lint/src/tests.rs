use std::collections::BTreeMap;

use crate::lex::{self, Kind};
use crate::rust::{self, Rule};
use crate::{
    Counts, baseline_text, directive, disallowed_counts, generated, hash_allowed, in_scope,
    mismatches, new_baseline, parse_baseline, raised, scan_files, version_pin,
};

fn allowed(rule: Rule, files: &[(&str, &str)]) -> BTreeMap<String, Vec<(usize, bool)>> {
    let sources: Vec<rust::Source> = files
        .iter()
        .map(|(path, text)| rust::read(path.to_string(), text))
        .collect();
    let flags = rust::allowed_lines(rule, files[0].0, &sources);
    sources
        .iter()
        .map(|s| {
            let lines = s
                .comments
                .iter()
                .map(|c| c.line)
                .zip(flags[&s.path].iter().copied());
            (s.path.clone(), lines.collect())
        })
        .collect()
}

fn flags(rule: Rule, files: &[(&str, &str)], path: &str) -> Vec<bool> {
    allowed(rule, files)[path].iter().map(|&(_, a)| a).collect()
}

fn api(text: &str) -> Vec<(usize, bool)> {
    allowed(Rule::PublicApi, &[("src/lib.rs", text)])["src/lib.rs"].clone()
}

#[test]
fn comment_markers_inside_literals_are_code() {
    let lexed = lex::rust(
        "let a = \"// no\";\nlet b = r#\"/* no \"# ;\nlet c = '/';\nfn f<'a>(x: &'a str) {} // yes\n",
    );
    let lines: Vec<(usize, bool)> = lexed
        .comments
        .iter()
        .map(|c| (c.line, c.trailing))
        .collect();
    assert_eq!(lines, [(4, true)]);
}

#[test]
fn doc_comment_kinds_are_told_apart() {
    let lexed = lex::rust("//! crate\n/// item\n//// rule\n/* block\n   two */\nfn f() {}\n");
    let kinds: Vec<(Kind, usize)> = lexed.comments.iter().map(|c| (c.kind, c.lines)).collect();
    assert_eq!(
        kinds,
        [
            (Kind::InnerDoc, 1),
            (Kind::OuterDoc, 1),
            (Kind::Line, 1),
            (Kind::Block, 2)
        ]
    );
}

#[test]
fn hash_comments_skip_quotes_and_python_strings() {
    let shell = lex::hash("echo \"#1\" # note\nx=$#\n# whole\n", false);
    let lines: Vec<(usize, bool)> = shell.iter().map(|c| (c.line, c.trailing)).collect();
    assert_eq!(lines, [(1, true), (3, false)]);
    let python = lex::hash("\"\"\"\n# in a docstring\n\"\"\"\nx = 1  # note\n", true);
    assert_eq!(python.iter().map(|c| c.line).collect::<Vec<_>>(), [4]);
}

#[test]
fn c_like_comments_skip_template_strings() {
    let js = lex::c_like("const a = `\n// no\n`;\n/* one\n two */\nf(); // yes\n");
    let lines: Vec<(usize, usize)> = js.iter().map(|c| (c.line, c.lines)).collect();
    assert_eq!(lines, [(4, 2), (6, 1)]);
}

#[test]
fn public_items_fields_variants_and_methods_keep_their_docs() {
    let text = "//! Crate.\n\
                /// Public.\npub struct S {\n    /// Field.\n    pub a: u8,\n    /// Private field.\n    b: u8,\n}\n\
                /// Enum.\npub enum E {\n    /// Variant.\n    A,\n}\n\
                impl S {\n    /// Method.\n    pub fn m(&self) {}\n    /// Helper.\n    fn h(&self) {}\n}\n\
                /// Private.\nfn p() {}\n";
    let flags: Vec<bool> = api(text).into_iter().map(|(_, a)| a).collect();
    assert_eq!(
        flags,
        [true, true, true, false, true, true, true, false, false]
    );
}

#[test]
fn hidden_test_and_body_docs_are_not_public() {
    let text = "/// Hidden.\n#[doc(hidden)]\npub fn h() {}\n\
                /// Test support.\n#[cfg(feature = \"test-support\")]\npub fn t() {}\n\
                pub fn f() {\n    /// Local.\n    let x = 1;\n}\n\
                // Plain.\npub fn g() {}\n\
                // SAFETY: a lint requires it.\npub fn s() {}\n";
    let flags: Vec<bool> = api(text).into_iter().map(|(_, a)| a).collect();
    assert_eq!(flags, [false, false, false, false, true]);
}

#[test]
fn private_modules_count_only_what_is_re_exported() {
    let files = [
        ("src/lib.rs", "mod inner;\npub use inner::Shown;\n"),
        (
            "src/inner.rs",
            "/// Shown.\npub struct Shown;\n/// Not re-exported.\npub struct Kept;\nimpl Shown {\n    /// Method.\n    pub fn m(&self) {}\n}\n",
        ),
    ];
    let flags = &allowed(Rule::PublicApi, &files)["src/inner.rs"];
    assert_eq!(flags, &[(1, true), (3, false), (6, true)]);
}

#[test]
fn use_lists_with_braces_are_one_statement() {
    let files = [
        ("src/lib.rs", "mod inner;\npub use inner::{A, B};\n"),
        (
            "src/inner.rs",
            "/// A.\npub struct A;\n/// B.\npub struct B;\n",
        ),
    ];
    let flags = &allowed(Rule::PublicApi, &files)["src/inner.rs"];
    assert_eq!(flags, &[(1, true), (3, true)]);
}

#[test]
fn clap_help_is_allowed_only_on_derived_items() {
    let text = "/// About.\n#[derive(Parser)]\nstruct Cli {\n    /// Flag help.\n    flag: bool,\n}\n\
                /// Not shown.\n#[derive(Subcommand)]\nenum Command {\n    /// Subcommand help.\n    Run {\n        /// Argument help.\n        path: String,\n    },\n}\n\
                /// Helper.\nfn helper() {}\n";
    let flags: Vec<bool> = allowed(Rule::Clap, &[("src/main.rs", text)])["src/main.rs"]
        .iter()
        .map(|&(_, a)| a)
        .collect();
    assert_eq!(flags, [true, true, false, true, true, false]);
}

#[test]
fn wasm_exports_keep_their_docs() {
    let text = "/// Export.\n#[wasm_bindgen(js_name = run)]\npub fn run() {}\n/// Internal.\npub fn internal() {}\n";
    let flags: Vec<bool> = allowed(Rule::Wasm, &[("src/lib.rs", text)])["src/lib.rs"]
        .iter()
        .map(|&(_, a)| a)
        .collect();
    assert_eq!(flags, [true, false]);
}

#[test]
fn generated_files_and_version_pins_are_recognised() {
    let header =
        lex::rust("// @generated by a tool, do not edit.\n// Version line.\nconst X: u8 = 1;\n");
    assert!(generated(&header.comments));
    assert!(!generated(
        &lex::rust("// Do not edit lightly.\nfn f() {}\n").comments
    ));
    let pin = format!("      - uses: actions/checkout@{} # v7", "a".repeat(40));
    assert!(version_pin(&pin));
    assert!(!version_pin("      - run: make # build"));
}

fn counts(entries: &[(&str, usize)]) -> Counts {
    entries.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

#[test]
fn check_fails_on_new_comments_and_on_an_unlowered_baseline() {
    let baseline = counts(&[("a.rs", 2), ("b.rs", 1)]);
    assert!(mismatches(&baseline, &counts(&[("a.rs", 2), ("b.rs", 1)])).is_empty());
    let errors = mismatches(&baseline, &counts(&[("a.rs", 3), ("c.rs", 1)]));
    assert_eq!(errors.len(), 3);
    assert!(errors[0].starts_with("a.rs: 3 comment lines, baseline 2; delete"));
    assert!(errors[1].starts_with("b.rs: 0 comment lines, baseline 1; lower"));
    assert!(errors[2].starts_with("c.rs: 1 comment lines, baseline 0; delete"));
}

#[test]
fn the_baseline_never_rises_and_round_trips() {
    let baseline = counts(&[("a.rs", 2)]);
    assert!(raised(&baseline, &counts(&[("a.rs", 1)])).is_empty());
    assert_eq!(raised(&baseline, &counts(&[("a.rs", 3)])).len(), 1);
    let text = baseline_text(&counts(&[("dir/a b.rs", 4), ("z.rs", 1)]));
    assert_eq!(text, "dir/a b.rs 4\nz.rs 1\n");
    assert_eq!(
        parse_baseline(&text),
        Ok(counts(&[("dir/a b.rs", 4), ("z.rs", 1)]))
    );
}

#[test]
fn re_exports_resolve_by_path_and_skip_hidden_ones() {
    let files = [
        (
            "src/lib.rs",
            "pub mod layout;\npub mod styles;\nmod variation;\nmod a;\npub use a::X;\nmod m;\npub use m::{inner::{A as Z}, B};\n",
        ),
        (
            "src/layout.rs",
            "mod model;\n#[doc(hidden)]\npub use model::Look;\npub use model::Shown;\n",
        ),
        (
            "src/layout/model.rs",
            "/// Hidden.\npub struct Look;\n/// Shown.\npub struct Shown;\n",
        ),
        ("src/styles.rs", "/// Public.\npub struct Style;\n"),
        (
            "src/variation.rs",
            "/// Private.\npub struct Style;\nimpl Style {\n    /// Method.\n    pub fn m(&self) {}\n}\n",
        ),
        ("src/a.rs", "mod b;\npub use b::X;\npub use b::Y;\n"),
        (
            "src/a/b.rs",
            "/// X.\npub struct X;\n/// Y.\npub struct Y;\n",
        ),
        ("src/m.rs", "pub mod inner;\n/// B.\npub struct B;\n"),
        (
            "src/m/inner.rs",
            "/// A.\npub struct A;\n/// C.\npub struct C;\n",
        ),
    ];
    assert_eq!(
        flags(Rule::PublicApi, &files, "src/layout/model.rs"),
        [false, true]
    );
    assert_eq!(flags(Rule::PublicApi, &files, "src/styles.rs"), [true]);
    assert_eq!(
        flags(Rule::PublicApi, &files, "src/variation.rs"),
        [false, false]
    );
    assert_eq!(flags(Rule::PublicApi, &files, "src/a/b.rs"), [true, false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/m.rs"), [true]);
    assert_eq!(
        flags(Rule::PublicApi, &files, "src/m/inner.rs"),
        [true, false]
    );
}

#[test]
fn a_public_module_may_have_one_summary_line() {
    let files = [
        (
            "src/lib.rs",
            "//! Crate.\n//! More.\npub mod a;\npub mod b;\nmod c;\n#[doc(hidden)]\npub mod d;\n",
        ),
        ("src/a.rs", "//! One line.\n"),
        ("src/b.rs", "//! One line.\n//! Two lines.\n"),
        ("src/c.rs", "//! Private.\n"),
        ("src/d.rs", "//! Hidden.\n"),
    ];
    assert_eq!(flags(Rule::PublicApi, &files, "src/lib.rs"), [true, true]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/a.rs"), [true]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/b.rs"), [false, false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/c.rs"), [false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/d.rs"), [false]);
    assert_eq!(flags(Rule::Clap, &files[1..2], "src/a.rs"), [false]);
}

#[test]
fn a_module_summary_is_one_line_comment_at_the_top() {
    let files = [
        (
            "src/lib.rs",
            "pub mod a;\npub mod b;\npub mod c;\npub mod d;\n",
        ),
        ("src/a.rs", "/*! One\n two\n three */\n"),
        ("src/b.rs", "pub fn f() {\n    //! Inside.\n}\n"),
        ("src/c.rs", "use x::y;\n//! Late.\n"),
        ("src/d.rs", "//! Top.\n#![allow(dead_code)]\nuse x::y;\n"),
    ];
    assert_eq!(flags(Rule::PublicApi, &files, "src/a.rs"), [false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/b.rs"), [false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/c.rs"), [false]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/d.rs"), [true]);
}

#[test]
fn an_alias_names_what_a_re_export_shows() {
    let files = [
        (
            "src/lib.rs",
            "mod a;\npub use a::{X as Y};\nmod b;\npub use b::Z;\n",
        ),
        ("src/a.rs", "/// X.\npub struct X;\n"),
        ("src/b.rs", "mod c;\npub use c::{W as Z};\npub use c::V;\n"),
        (
            "src/b/c.rs",
            "/// W.\npub struct W;\n/// V.\npub struct V;\n",
        ),
    ];
    assert_eq!(flags(Rule::PublicApi, &files, "src/a.rs"), [true]);
    assert_eq!(flags(Rule::PublicApi, &files, "src/b/c.rs"), [true, false]);
}

#[test]
fn crate_visibility_and_private_types_are_not_public() {
    let text = "/// Crate.\npub(crate) fn f() {}\n\
                struct P;\nimpl Clone for P {\n    /// Clone.\n    fn clone(&self) -> Self { P }\n}\n\
                pub struct Q;\nimpl Clone for Q {\n    /// Clone.\n    fn clone(&self) -> Self { Q }\n}\n";
    let flags: Vec<bool> = api(text).into_iter().map(|(_, a)| a).collect();
    assert_eq!(flags, [false, false, true]);
}

#[test]
fn wasm_structs_keep_docs_on_public_fields_only() {
    let text = "#[wasm_bindgen]\npub struct W {\n    /// Public.\n    pub a: u8,\n    /// Private.\n    b: u8,\n}\n\
                #[doc(hidden)]\n#[wasm_bindgen]\npub fn h() {}\n/// Hidden.\n#[doc(hidden)]\n#[wasm_bindgen]\npub fn g() {}\n";
    assert_eq!(
        flags(Rule::Wasm, &[("src/lib.rs", text)], "src/lib.rs"),
        [true, false, false]
    );
}

#[test]
fn odd_input_does_not_panic() {
    assert!(lex::rust("let c = '\\").comments.is_empty());
    let python = lex::hash("x = \"\\\u{e9} # no\" # yes\n", true);
    assert_eq!(
        python.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
        ["# yes"]
    );
    let pin = format!("uses: a@{}\u{e9}b # v1", "a".repeat(39));
    assert!(!version_pin(&pin));
}

#[test]
fn shebangs_directives_and_generated_headers_are_narrow() {
    let comments = lex::hash("#!/bin/sh\n#!/bin/sh\n# noqa: E501\n# note\n", false);
    let lines = ["#!/bin/sh", "#!/bin/sh", "# noqa: E501", "# note"];
    let flags: Vec<bool> = (0..comments.len())
        .map(|k| hash_allowed(&comments, k, &lines))
        .collect();
    assert_eq!(flags, [true, false, true, false]);
    assert!(directive(&comments[2]));
    assert!(!directive(&comments[3]));
    assert!(!generated(
        &lex::rust("// generated by hand\nfn f() {}\n").comments
    ));
    assert!(!in_scope("tests/fixtures/a.py"));
    assert!(in_scope("tools/a.py"));
}

#[test]
fn the_tree_scan_counts_what_the_rules_disallow() {
    let files = vec![
        (
            "crates/docrs/src/lib.rs".to_string(),
            "//! Crate.\npub mod a;\n".to_string(),
        ),
        (
            "crates/docrs/src/a.rs".to_string(),
            "//! A.\n// note\npub fn f() {}\n".to_string(),
        ),
        (
            "tools/x.sh".to_string(),
            "#!/bin/sh\n# SPDX-License-Identifier: MIT\n# note\necho # trailing\n".to_string(),
        ),
        (
            "tools/y.rs".to_string(),
            "// SPDX-License-Identifier: MIT\nfn f() {}\n// SPDX-License-Identifier: MIT\n"
                .to_string(),
        ),
        ("README.md".to_string(), "# Title\n".to_string()),
    ];
    let counts = disallowed_counts(&scan_files(files));
    let expected: Counts = [
        ("crates/docrs/src/a.rs", 1),
        ("tools/x.sh", 2),
        ("tools/y.rs", 1),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    assert_eq!(counts, expected);
}

#[test]
fn the_baseline_command_refuses_to_raise() {
    let baseline = counts(&[("a.rs", 2)]);
    assert_eq!(
        new_baseline(&baseline, &counts(&[("a.rs", 1)])),
        Ok("a.rs 1\n".to_string())
    );
    assert!(new_baseline(&baseline, &counts(&[("a.rs", 3)])).is_err());
    assert!(new_baseline(&baseline, &counts(&[("b.rs", 1)])).is_err());
}
