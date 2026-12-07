mod support;

use docrs::{Document, FindOptions, Limits, ReplaceOptions, View};
use proptest::prelude::*;
use support::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("DOCRS_PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(96), .. ProptestConfig::default() })]

    #[test]
    fn random_replacements_commit_fully_or_not_at_all(
        steps in prop::collection::vec((0usize..12, 0usize..6, "[a-zA-Z ]{0,6}"), 1..6)
    ) {
        let input = fixture("generated/feature-isolated/fragmented-runs.docx");
        let mut doc = Document::open_bytes(&input, &Limits::default()).unwrap();
        let mut spans = Vec::new();
        for (start, len, with) in steps {
            let text: String = doc.blocks(View::Current).unwrap().iter().map(|b| b.text.clone()).collect::<Vec<_>>().join("\n");
            let chars: Vec<char> = text.chars().collect();
            if chars.is_empty() { break; }
            let start = start % chars.len();
            let end = (start + len.max(1)).min(chars.len());
            let needle: String = chars[start..end].iter().collect();
            let found = doc.find_text(&needle, &FindOptions::default()).unwrap_or_default();
            let Some(span) = found.into_iter().next() else { continue };
            spans.push(span.clone());
            let before = doc.patch_bytes().unwrap().0;
            match doc.replace(&span, &with, &ReplaceOptions::default()) {
                Ok(report) => {
                    let (after, _) = doc.patch_bytes().unwrap();
                    prop_assert!(Document::open_bytes(&after, &Limits::default()).is_ok());
                    if !report.changed { prop_assert_eq!(after, before); }
                }
                Err(err) => {
                    prop_assert!(err.is_refusal() || err.kind() == docrs::ErrorKind::InvalidArgument, "{}", err);
                    prop_assert_eq!(doc.patch_bytes().unwrap().0, before);
                }
            }
            for old in &spans {
                let snapshot = doc.patch_bytes().unwrap().0;
                if doc.replace(old, "Q", &ReplaceOptions::default()).is_err() {
                    prop_assert_eq!(doc.patch_bytes().unwrap().0, snapshot);
                }
            }
        }
    }
}
