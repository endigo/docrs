//! The protection matrix for body and form-field edits, per mode, with
//! enforcement and acknowledgment on and off, and the settings
//! `set_protection` writes (docs/adr/0001-document-protection-matrix.md).

mod support;

use docrs::{Document, ErrorKind, RefusalKind};
use support::{minimal_package_with, open_bytes, package_with_settings, part_xml, snapshot};

const W_NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

const BODY: &str = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Body text</w:t></w:r></w:p><w:p><w:sdt><w:sdtPr><w:tag w:val="f"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>x</w:t></w:r></w:sdtContent></w:sdt></w:p><w:sectPr/></w:body></w:document>"#;

/// `w:documentProtection` attributes for each mode; `None` declares nothing.
const MODES: &[(&str, Option<&str>)] = &[
    ("none", None),
    ("readOnly", Some(r#"w:edit="readOnly""#)),
    ("comments", Some(r#"w:edit="comments""#)),
    ("forms", Some(r#"w:edit="forms""#)),
    ("trackedChanges", Some(r#"w:edit="trackedChanges""#)),
    ("formatting-only", Some(r#"w:formatting="1""#)),
    (
        "formatting-only with edit none",
        Some(r#"w:edit="none" w:formatting="1""#),
    ),
];

fn package(declared: Option<&str>, enforcement: &str) -> Vec<u8> {
    let protection = declared
        .map(|attrs| format!(r#"<w:documentProtection {attrs} w:enforcement="{enforcement}"/>"#))
        .unwrap_or_default();
    package_with_settings(
        BODY,
        &format!("<w:settings {W_NS}>{protection}</w:settings>"),
    )
}

fn body_allowed(mode: &str) -> bool {
    matches!(
        mode,
        "trackedChanges" | "formatting-only" | "formatting-only with edit none"
    )
}

fn form_allowed(mode: &str) -> bool {
    matches!(
        mode,
        "forms" | "trackedChanges" | "formatting-only" | "formatting-only with edit none"
    )
}

type Edit = fn(&mut Document) -> docrs::Result<()>;
type Allowed = fn(&str) -> bool;

#[test]
fn body_and_form_field_edits_follow_the_matrix() {
    let edits: [(&str, Edit, Allowed); 2] = [
        (
            "body",
            |d| d.add_paragraph("added", None).map(drop),
            body_allowed,
        ),
        (
            "form field",
            |d| d.set_control_value("typed in", Some("f"), None).map(drop),
            form_allowed,
        ),
    ];
    for (mode, declared) in MODES {
        for enforcement in ["1", "0"] {
            for acknowledged in [false, true] {
                for (what, edit, allowed) in edits {
                    let bytes = package(*declared, enforcement);
                    let mut doc = open_bytes(&bytes);
                    if acknowledged {
                        doc.acknowledge_protection().unwrap();
                    }
                    let case = format!(
                        "{what} under {mode}, enforcement {enforcement}, acknowledged {acknowledged}"
                    );
                    let expected =
                        acknowledged || enforcement == "0" || declared.is_none() || allowed(mode);
                    match edit(&mut doc) {
                        Ok(()) => {
                            assert!(expected, "{case} must refuse");
                            assert_ne!(snapshot(&doc), bytes, "{case} changed nothing");
                        }
                        Err(err) => {
                            assert!(!expected, "{case}: {err}");
                            assert_eq!(
                                err.kind(),
                                ErrorKind::Refusal(RefusalKind::DocumentProtected),
                                "{case}"
                            );
                            assert_eq!(snapshot(&doc), bytes, "{case} changed bytes");
                        }
                    }
                }
            }
        }
    }
}

/// `CT_Settings` children in schema order.
const CT_SETTINGS: &[&str] = &[
    "writeProtection",
    "view",
    "zoom",
    "removePersonalInformation",
    "removeDateAndTime",
    "doNotDisplayPageBoundaries",
    "displayBackgroundShape",
    "printPostScriptOverText",
    "printFractionalCharacterWidth",
    "printFormsData",
    "embedTrueTypeFonts",
    "embedSystemFonts",
    "saveSubsetFonts",
    "saveFormsData",
    "mirrorMargins",
    "alignBordersAndEdges",
    "bordersDoNotSurroundHeader",
    "bordersDoNotSurroundFooter",
    "gutterAtTop",
    "hideSpellingErrors",
    "hideGrammaticalErrors",
    "activeWritingStyle",
    "proofState",
    "formsDesign",
    "attachedTemplate",
    "linkStyles",
    "stylePaneFormatFilter",
    "stylePaneSortMethod",
    "documentType",
    "mailMerge",
    "revisionView",
    "trackRevisions",
    "doNotTrackMoves",
    "doNotTrackFormatting",
    "documentProtection",
    "autoFormatOverride",
    "styleLockTheme",
    "styleLockQFSet",
    "defaultTabStop",
    "autoHyphenation",
    "consecutiveHyphenLimit",
    "hyphenationZone",
    "doNotHyphenateCaps",
    "showEnvelope",
    "summaryLength",
    "clickAndTypeStyle",
    "defaultTableStyle",
    "evenAndOddHeaders",
    "bookFoldRevPrinting",
    "bookFoldPrinting",
    "bookFoldPrintingSheets",
    "drawingGridHorizontalSpacing",
    "drawingGridVerticalSpacing",
    "displayHorizontalDrawingGridEvery",
    "displayVerticalDrawingGridEvery",
    "doNotUseMarginsForDrawingGridOrigin",
    "drawingGridHorizontalOrigin",
    "drawingGridVerticalOrigin",
    "doNotShadeFormData",
    "noPunctuationKerning",
    "characterSpacingControl",
    "printTwoOnOne",
    "strictFirstAndLastChars",
    "noLineBreaksAfter",
    "noLineBreaksBefore",
    "savePreviewPicture",
    "doNotValidateAgainstSchema",
    "saveInvalidXml",
    "ignoreMixedContent",
    "alwaysShowPlaceholderText",
    "doNotDemarcateInvalidXml",
    "saveXmlDataOnly",
    "useXSLTWhenSaving",
    "saveThroughXslt",
    "showXMLTags",
    "alwaysMergeEmptyNamespace",
    "updateFields",
    "hdrShapeDefaults",
    "footnotePr",
    "endnotePr",
    "compat",
    "docVars",
    "rsids",
    "mathPr",
    "attachedSchema",
    "themeFontLang",
    "clrSchemeMapping",
    "doNotIncludeSubdocsInStats",
    "doNotAutoCompressPictures",
    "forceUpgrade",
    "captions",
    "readModeInkLockDown",
    "smartTagType",
    "schemaLibrary",
    "shapeDefaults",
    "doNotEmbedSmartTags",
    "decimalSymbol",
    "listSeparator",
];

/// Local names of the settings root's children, in document order.
fn settings_children(doc: &Document) -> Vec<String> {
    let xml = part_xml(doc, "word/settings.xml");
    let mut depth = 0usize;
    let mut names = Vec::new();
    for tag in xml.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap();
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if tag.starts_with('/') {
            depth -= 1;
            continue;
        }
        if depth == 1 {
            let qname = tag.split_whitespace().next().unwrap().trim_end_matches('/');
            names.push(qname.rsplit(':').next().unwrap().to_string());
        }
        if !tag.ends_with('/') {
            depth += 1;
        }
    }
    names
}

fn assert_schema_order(doc: &Document) {
    let names = settings_children(doc);
    let positions: Vec<usize> = names
        .iter()
        .filter_map(|name| CT_SETTINGS.iter().position(|known| known == name))
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{names:?}"
    );
}

fn count(doc: &Document, needle: &str) -> usize {
    part_xml(doc, "word/settings.xml").matches(needle).count()
}

#[test]
fn tracked_changes_protection_turns_tracking_on_in_schema_order() {
    let settings = format!(
        r#"<w:settings {W_NS}><w:zoom w:percent="100"/><w:proofState w:spelling="clean"/><w:defaultTabStop w:val="720"/><w:compat/></w:settings>"#
    );
    let mut doc = open_bytes(&package_with_settings(BODY, &settings));
    doc.set_protection("trackedChanges").unwrap();
    assert_eq!(
        settings_children(&doc),
        [
            "zoom",
            "proofState",
            "trackRevisions",
            "documentProtection",
            "defaultTabStop",
            "compat"
        ]
    );
    assert_eq!(count(&doc, "<w:trackRevisions/>"), 1);

    for mut doc in [Document::new(), open_bytes(&minimal_package_with(BODY))] {
        doc.set_protection("trackedChanges").unwrap();
        assert_schema_order(&doc);
        assert_eq!(count(&doc, "<w:trackRevisions/>"), 1);
    }
}

#[test]
fn tracked_changes_protection_keeps_tracking_already_on_and_turns_off_tracking_on() {
    for (existing, expected) in [
        ("<w:trackRevisions/>", "<w:trackRevisions/>"),
        (
            r#"<w:trackRevisions w:val="1"/>"#,
            r#"<w:trackRevisions w:val="1"/>"#,
        ),
        (r#"<w:trackRevisions w:val="0"/>"#, "<w:trackRevisions/>"),
        (
            r#"<w:trackRevisions w:val="false"/>"#,
            "<w:trackRevisions/>",
        ),
    ] {
        let settings = format!("<w:settings {W_NS}>{existing}</w:settings>");
        let mut doc = open_bytes(&package_with_settings(BODY, &settings));
        doc.set_protection("trackedChanges").unwrap();
        assert_eq!(count(&doc, "<w:trackRevisions"), 1, "{existing}");
        assert_eq!(count(&doc, expected), 1, "{existing}");
        assert_schema_order(&doc);
    }
}

#[test]
fn other_modes_leave_tracking_as_it_is() {
    for edit in ["readOnly", "comments", "forms"] {
        let mut doc = Document::new();
        doc.set_protection(edit).unwrap();
        assert_eq!(count(&doc, "trackRevisions"), 0, "{edit}");
        assert_schema_order(&doc);
    }
    let mut doc = Document::new();
    doc.set_protection("trackedChanges").unwrap();
    doc.set_protection("readOnly").unwrap();
    assert_eq!(count(&doc, "<w:trackRevisions/>"), 1);
}
