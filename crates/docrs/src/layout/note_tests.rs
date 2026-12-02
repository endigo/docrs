//! Footnotes and endnotes through model and pagination.

use super::flow::Sink;
use super::model::{NoteId, NoteKind};
use super::*;
use crate::package::ct;
use crate::txn::RelTarget;
use crate::wml::{R, W};
use crate::xml::parse_str;

/// Arial 11 body text (12.65 points a line), Arial 10 notes (11.5).
const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="FootnoteText"><w:name w:val="footnote text"/><w:rPr><w:sz w:val="20"/></w:rPr></w:style><w:style w:type="character" w:styleId="FootnoteReference"><w:name w:val="footnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#;

/// A 216-point page with half-inch margins: a body from 36 to 180.
const SECT: &str = r#"<w:sectPr>{footer}<w:pgSz w:w="12240" w:h="4320"/><w:pgMar w:top="720" w:right="1440" w:bottom="720" w:left="1440" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr>"#;
const BODY_BOTTOM: f64 = 180.0;

const SEPARATORS: &str = r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#;

fn para(text: &str) -> String {
    format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

fn reference(local: &str, id: u32) -> String {
    format!(
        r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:{local} w:id="{id}"/></w:r>"#
    )
}

/// A paragraph ending in references to these footnotes.
fn cited(text: &str, ids: &[u32]) -> String {
    let refs: String = ids
        .iter()
        .map(|id| reference("footnoteReference", *id))
        .collect();
    format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r>{refs}</w:p>"#)
}

fn note_para(text: &str, mark: Option<&str>) -> String {
    let mark = mark.map_or(String::new(), |local| {
        format!(r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:{local}/></w:r>"#)
    });
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr>{mark}<w:r><w:t xml:space="preserve"> {text}</w:t></w:r></w:p>"#
    )
}

/// A footnote of these paragraphs, the first with the note's mark.
fn footnote(id: u32, paras: &[&str]) -> String {
    let body: String = paras
        .iter()
        .enumerate()
        .map(|(i, text)| note_para(text, (i == 0).then_some("footnoteRef")))
        .collect();
    format!(r#"<w:footnote w:id="{id}">{body}</w:footnote>"#)
}

struct Parts<'a> {
    body: &'a str,
    footnotes: &'a str,
    endnotes: &'a str,
    settings: &'a str,
    /// The default footer's paragraphs.
    footer: &'a str,
    /// Styles besides [`STYLES`].
    styles: &'a str,
}

const NONE: Parts<'static> = Parts {
    body: "",
    footnotes: "",
    endnotes: "",
    settings: "",
    footer: "",
    styles: "",
};

fn replace(txn: &mut Txn<'_>, rel: &str, name: &str, content_type: &str, xml: String) {
    let part = crate::parts::ensure_part(txn, rel, name, content_type, xml.as_bytes()).unwrap();
    *txn.tree_mut(&part).unwrap() = parse_str(&xml).unwrap();
}

fn document(parts: Parts<'_>) -> Document {
    let mut doc = Document::new();
    let mut txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut footer = String::new();
    if !parts.footer.is_empty() {
        let tree = parse_str(&format!("<w:ftr xmlns:w=\"{W}\">{}</w:ftr>", parts.footer)).unwrap();
        txn.add_xml_part("word/footer1.xml", ct::WML_FOOTER, tree)
            .unwrap();
        let id = txn
            .relate_to(&main, rt::FOOTER, RelTarget::Part("word/footer1.xml"))
            .unwrap();
        footer = format!(r#"<w:footerReference w:type="default" r:id="{id}"/>"#);
    }
    *txn.tree_mut(&main).unwrap() = parse_str(&format!(
        "<w:document xmlns:w=\"{W}\" xmlns:r=\"{R}\"><w:body>{}{}</w:body></w:document>",
        parts.body,
        SECT.replace("{footer}", &footer)
    ))
    .unwrap();
    let styles = txn.part_related_by(&main, rt::STYLES).unwrap().unwrap();
    *txn.tree_mut(&styles).unwrap() = parse_str(&format!(
        "<w:styles xmlns:w=\"{W}\">{STYLES}{}</w:styles>",
        parts.styles
    ))
    .unwrap();
    replace(
        &mut txn,
        rt::SETTINGS,
        "word/settings.xml",
        ct::WML_SETTINGS,
        format!(
            "<w:settings xmlns:w=\"{W}\">{}</w:settings>",
            parts.settings
        ),
    );
    replace(
        &mut txn,
        rt::FOOTNOTES,
        "word/footnotes.xml",
        ct::WML_FOOTNOTES,
        format!(
            "<w:footnotes xmlns:w=\"{W}\">{SEPARATORS}{}</w:footnotes>",
            parts.footnotes
        ),
    );
    if !parts.endnotes.is_empty() {
        let separators = SEPARATORS.replace("w:footnote", "w:endnote");
        replace(
            &mut txn,
            rt::ENDNOTES,
            "word/endnotes.xml",
            ct::WML_ENDNOTES,
            format!(
                "<w:endnotes xmlns:w=\"{W}\">{separators}{}</w:endnotes>",
                parts.endnotes
            ),
        );
    }
    let staged = txn.finish().unwrap();
    doc.commit(staged).unwrap();
    doc
}

fn records(doc: &Document) -> Vec<LineRecord> {
    let txn = Txn::new(doc);
    let main = doc.package().main_part_name().to_string();
    let mut out = Vec::new();
    line_records(
        &txn,
        &main,
        Vec::new(),
        |_, _| Ok(()),
        |line| {
            out.push(line);
            Ok(())
        },
    )
    .unwrap();
    out
}

fn of_story<'r>(records: &'r [LineRecord], story: &str) -> Vec<&'r LineRecord> {
    records.iter().filter(|r| r.story == story).collect()
}

fn find<'r>(records: &'r [LineRecord], text: &str) -> &'r LineRecord {
    records
        .iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no line {text:?} in {records:#?}"))
}

/// One-line paragraphs filling `count` lines.
fn filler(count: usize) -> String {
    (1..=count).map(|n| para(&format!("Line {n}"))).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_note_that_fits_sits_on_the_body_bottom_below_its_separator() {
    let doc = document(Parts {
        body: &cited("Text", &[1]),
        footnotes: &footnote(1, &["Note one."]),
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "Text1").page, 1);
    let notes = of_story(&records, "footnotes");
    let [separator, note] = notes[..] else {
        panic!("{notes:#?}")
    };
    assert_eq!(separator.text, "");
    assert_eq!(note.text, "1 Note one.");
    assert!(close(note.y + note.height, BODY_BOTTOM), "{note:?}");
    assert!(
        close(separator.y + separator.height, note.y),
        "{separator:?}"
    );
    let layout = estimate(&doc);
    assert_eq!(layout.pages, 1);
    assert_eq!(
        layout.placed.len(),
        1,
        "note paragraphs are not body paragraphs"
    );
}

#[test]
fn a_centred_section_centres_its_body_above_the_notes_which_stay_at_the_foot() {
    let centred = SECT
        .replace("{footer}", "")
        .replace("</w:sectPr>", r#"<w:vAlign w:val="center"/></w:sectPr>"#);
    let body = cited("Text", &[1]) + &format!("<w:p><w:pPr>{centred}</w:pPr></w:p>");
    let doc = document(Parts {
        body: &body,
        footnotes: &footnote(1, &["Note one."]),
        ..NONE
    });
    let records = records(&doc);
    let text = find(&records, "Text1");
    let notes = of_story(&records, "footnotes");
    let [separator, note] = notes[..] else {
        panic!("{notes:#?}")
    };
    assert_eq!((text.page, separator.page, note.page), (1, 1, 1));
    assert!(close(note.y + note.height, BODY_BOTTOM), "{note:?}");
    assert!(
        close(text.y - 36.0, separator.y - (text.y + text.height)),
        "{text:?} {separator:?}"
    );
}

fn estimate(doc: &Document) -> Layout {
    let txn = Txn::new(doc);
    layout(&txn, doc.package().main_part_name(), Vec::new()).unwrap()
}

#[test]
fn a_reference_line_that_fits_without_its_note_moves_with_it() {
    // Ten lines leave 17.5 points: room for the line, not for the
    // separator and the note too.
    let body = filler(10) + &cited("Cited", &[1]);
    let doc = document(Parts {
        body: &body,
        footnotes: &footnote(1, &["The note."]),
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "Line 10").page, 1);
    assert_eq!(find(&records, "Cited1").page, 2);
    let notes = of_story(&records, "footnotes");
    assert!(notes.iter().all(|n| n.page == 2), "{notes:#?}");
    assert_eq!(notes.len(), 2);
}

/// The page of `line` after a citing line and seven fillers, under a
/// one-line note: its single-height separator starts at 155.85, and `line`
/// at 137.2.
fn page_above_the_note(settings: &str, separator_ppr: &str, line: &str) -> u32 {
    let separator = format!(
        r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>{separator_ppr}</w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>"#
    );
    let line = format!(r#"<w:p><w:pPr>{line}</w:pPr><w:r><w:t>Tested</w:t></w:r></w:p>"#);
    let doc = document(Parts {
        body: &(cited("Cited", &[1]) + &filler(7) + &line),
        footnotes: &(separator + &footnote(1, &["The note."])),
        settings,
        ..NONE
    });
    find(&records(&doc), "Tested").page
}

const MODE_15: &str = r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;
/// Double spacing: the text ends at 149.85, the line at 162.5.
const DOUBLE: &str = r#"<w:spacing w:line="480"/>"#;
/// The line ends at 149.85, its 8 points after it at 157.85.
const SPACED: &str = r#"<w:spacing w:after="160"/>"#;

#[test]
fn below_mode_15_multiple_spacing_s_extra_and_space_after_run_into_the_notes() {
    assert_eq!(page_above_the_note("", "", DOUBLE), 1);
    assert_eq!(page_above_the_note("", "", SPACED), 1);
}

#[test]
fn in_mode_15_a_line_under_footnotes_stays_above_them_with_its_space_after() {
    assert_eq!(page_above_the_note(MODE_15, "", ""), 1);
    assert_eq!(page_above_the_note(MODE_15, "", DOUBLE), 2);
    assert_eq!(page_above_the_note(MODE_15, "", SPACED), 2);
    let less = r#"<w:spacing w:after="100"/>"#;
    assert_eq!(page_above_the_note(MODE_15, "", less), 1);
}

/// The pages of the lines after a citing line and `above` fillers, under a
/// one-line note in mode 15: the notes start at 155.85.
fn pages_above_the_note(above: usize, tested: &str, texts: &[&str]) -> Vec<u32> {
    let doc = document(Parts {
        body: &(cited("Cited", &[1]) + &filler(above) + tested),
        footnotes: &footnote(1, &["The note."]),
        settings: MODE_15,
        ..NONE
    });
    let records = records(&doc);
    texts.iter().map(|t| find(&records, t).page).collect()
}

#[test]
fn keep_lines_counts_the_space_after_above_footnotes() {
    // Four lines end at 149.85, their 8 points after at 157.85.
    let pages = |keep: &str| {
        let tested = format!(
            r#"<w:p><w:pPr>{keep}{SPACED}</w:pPr><w:r><w:t>One</w:t><w:br/><w:t>Two</w:t><w:br/><w:t>Three</w:t><w:br/><w:t>Four</w:t></w:r></w:p>"#
        );
        pages_above_the_note(4, &tested, &["One", "Two", "Three", "Four"])
    };
    assert_eq!(pages(""), [1, 1, 2, 2]);
    assert_eq!(pages("<w:keepLines/>"), [2, 2, 2, 2]);
}

#[test]
fn keep_with_next_counts_the_space_after_above_footnotes() {
    let pages = |after: u32| {
        let next = format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr><w:r><w:t>Next</w:t></w:r></w:p>"#
        );
        pages_above_the_note(6, &(heading("h", "Heading") + &next), &["Heading", "Next"])
    };
    assert_eq!(pages(100), [1, 1]);
    assert_eq!(pages(160), [2, 2]);
}

/// `heading_2line_15spaced_nowidow` and `heading_5line_15spaced` (Word for
/// Mac 16.115): the last line taken with the heading fits above the notes
/// but its 1.5 spacing does not, and Word moves the heading with it.
#[test]
fn keep_with_next_counts_multiple_spacing_s_extra_above_footnotes() {
    let pages = |above: usize, before: u32, count: usize, widow: u32, mode: &str| {
        let lines: Vec<String> = (1..=count).map(|n| format!("Next {n}")).collect();
        let tested = format!(
            r#"<w:p><w:pPr><w:keepNext/><w:spacing w:before="{before}"/></w:pPr><w:r><w:t>Heading</w:t></w:r></w:p><w:p><w:pPr><w:widowControl w:val="{widow}"/><w:spacing w:line="360"/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>"#,
            lines.join("</w:t><w:br/><w:t>")
        );
        let doc = document(Parts {
            body: &(cited("Cited", &[1]) + &filler(above) + &tested),
            footnotes: &footnote(1, &["The note."]),
            settings: mode,
            ..NONE
        });
        let records = records(&doc);
        let page = |text: &str| find(&records, text).page;
        let first = lines.iter().map(|line| page(line)).collect::<Vec<_>>();
        (page("Heading"), first)
    };
    assert_eq!(pages(6, 0, 2, 0, MODE_15), (2, vec![2; 2]));
    assert_eq!(pages(4, 160, 5, 1, MODE_15), (2, vec![2; 5]));
    // Below mode 15 the extra runs into the notes.
    assert_eq!(pages(6, 0, 2, 0, "").0, 1);
    assert_eq!(pages(4, 160, 5, 1, "").0, 1);
}

#[test]
fn a_separator_s_spacing_takes_room_only_where_the_settings_list_it() {
    let spaced = r#"<w:spacing w:after="240"/>"#;
    let listed = format!(r#"<w:footnotePr><w:footnote w:id="-1"/></w:footnotePr>{MODE_15}"#);
    assert_eq!(page_above_the_note(MODE_15, spaced, ""), 1);
    assert_eq!(page_above_the_note(&listed, spaced, ""), 2);
}

#[test]
fn a_long_note_goes_on_under_the_continuation_separator_each_line_once() {
    let lines: Vec<String> = (1..=30).map(|n| format!("Note line {n}.")).collect();
    let texts: Vec<&str> = lines.iter().map(String::as_str).collect();
    let body = cited("Cited", &[1]) + &para("After");
    let doc = document(Parts {
        body: &body,
        footnotes: &footnote(1, &texts),
        ..NONE
    });
    let records = records(&doc);
    let notes = of_story(&records, "footnotes");
    let shown: Vec<&str> = notes
        .iter()
        .map(|n| n.text.as_str())
        .filter(|t| !t.is_empty())
        .collect();
    let mut expected = vec!["1 Note line 1.".to_string()];
    expected.extend((2..=30).map(|n| format!(" Note line {n}.")));
    assert_eq!(shown, expected, "every note line once, in order");
    let pages: Vec<u32> = notes.iter().map(|n| n.page).collect();
    assert_eq!((pages[0], *pages.last().unwrap()), (1, 3), "{pages:?}");
    for page in [2, 3] {
        let first = notes.iter().find(|n| n.page == page).unwrap();
        assert_eq!(
            first.text, "",
            "page {page} opens with the continuation separator"
        );
    }
    // Page 2 holds only the note; the body goes on above its end on page 3.
    assert!(of_story(&records, "body").iter().all(|r| r.page != 2));
    let after = find(&records, "After");
    let last = notes.last().unwrap();
    assert_eq!(after.page, 3);
    assert!(after.y + after.height <= notes.iter().find(|n| n.page == 3).unwrap().y + 0.01);
    assert!(close(last.y + last.height, BODY_BOTTOM));
    assert_eq!(estimate(&doc).pages, 3);
}

#[test]
fn two_references_on_one_line_take_both_notes_in_order() {
    let body = format!(
        r#"<w:p><w:r><w:t>A</w:t></w:r>{}<w:r><w:t xml:space="preserve"> B</w:t></w:r>{}</w:p>"#,
        reference("footnoteReference", 7),
        reference("footnoteReference", 3),
    );
    let doc = document(Parts {
        body: &body,
        footnotes: &(footnote(3, &["Three."]) + &footnote(7, &["Seven."])),
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "A1 B2").page, 1);
    let notes: Vec<&str> = of_story(&records, "footnotes")
        .iter()
        .map(|n| n.text.as_str())
        .collect();
    assert_eq!(notes, ["", "1 Seven.", "2 Three."]);
}

fn table(rows: &[String]) -> String {
    let rows: String = rows
        .iter()
        .map(|cell| format!("<w:tr><w:tc><w:tcPr><w:tcW w:w=\"4000\" w:type=\"dxa\"/></w:tcPr>{cell}</w:tc></w:tr>"))
        .collect();
    format!("<w:tbl><w:tblGrid><w:gridCol w:w=\"4000\"/></w:tblGrid>{rows}</w:tbl>")
}

#[test]
fn a_reference_in_a_table_cell_reserves_on_the_page_its_row_lands() {
    let body = filler(9) + &table(&[para("Plain"), cited("Cell", &[1])]) + &para("");
    let doc = document(Parts {
        body: &body,
        footnotes: &footnote(1, &["From a cell."]),
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "Plain").page, 1);
    assert_eq!(find(&records, "Cell1").page, 2);
    let note = find(&records, "1 From a cell.");
    assert_eq!(note.page, 2);
    assert!(close(note.y + note.height, BODY_BOTTOM));
}

#[test]
fn endnotes_follow_the_last_block_numbered_in_roman() {
    let body = format!(
        r#"<w:p><w:r><w:t>End</w:t></w:r>{}</w:p>"#,
        reference("endnoteReference", 1)
    );
    let endnote = format!(
        r#"<w:endnote w:id="1">{}</w:endnote>"#,
        note_para("An endnote.", Some("endnoteRef"))
    );
    let doc = document(Parts {
        body: &body,
        endnotes: &endnote,
        ..NONE
    });
    let records = records(&doc);
    let cited = find(&records, "Endi");
    let endnotes = of_story(&records, "endnotes");
    let [separator, note] = endnotes[..] else {
        panic!("{endnotes:#?}")
    };
    assert_eq!(note.text, "i An endnote.");
    assert!(close(separator.y, cited.y + cited.height));
    assert!(close(note.y, separator.y + separator.height));
    assert!(of_story(&records, "footnotes").is_empty());
    assert_eq!(estimate(&doc).placed.len(), 1);
}

/// A note paragraph with automatic (HTML) space before.
fn auto_spaced(para: String) -> String {
    para.replace(
        "<w:pPr>",
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="0"/>"#,
    )
}

/// The gaps above each note line after the first.
fn gaps(lines: &[&LineRecord]) -> Vec<f64> {
    lines
        .windows(2)
        .map(|pair| ((pair[1].y - pair[0].y - pair[0].height) * 100.0).round() / 100.0)
        .collect()
}

/// `an03`, `an09`, `an14`: the first endnote opens without automatic (HTML)
/// space before; the later ones keep it.
#[test]
fn only_the_first_endnote_opens_without_automatic_space_before() {
    let refs: String = (1..=3)
        .map(|id| reference("endnoteReference", id))
        .collect();
    let body = format!(r#"<w:p><w:r><w:t>End</w:t></w:r>{refs}</w:p>"#);
    let endnotes: String = (1..=3)
        .map(|id| {
            let para = auto_spaced(note_para(&format!("Endnote {id}."), Some("endnoteRef")));
            format!(r#"<w:endnote w:id="{id}">{para}</w:endnote>"#)
        })
        .collect();
    let doc = document(Parts {
        body: &body,
        endnotes: &endnotes,
        ..NONE
    });
    let records = records(&doc);
    let endnotes = of_story(&records, "endnotes");
    assert_eq!(endnotes.len(), 4, "{endnotes:#?}");
    assert_eq!(gaps(&endnotes), [0.0, 14.0, 14.0]);
}

/// The first endnote is the first the body cites, wherever the part lists
/// it.
#[test]
fn the_first_endnote_cited_opens_without_automatic_space_before() {
    let body = format!(
        r#"<w:p><w:r><w:t>End</w:t></w:r>{}{}</w:p>"#,
        reference("endnoteReference", 2),
        reference("endnoteReference", 1)
    );
    let endnotes: String = (1..=2)
        .map(|id| {
            let para = auto_spaced(note_para(&format!("Endnote {id}."), Some("endnoteRef")));
            format!(r#"<w:endnote w:id="{id}">{para}</w:endnote>"#)
        })
        .collect();
    let doc = document(Parts {
        body: &body,
        endnotes: &endnotes,
        ..NONE
    });
    let records = records(&doc);
    let endnotes = of_story(&records, "endnotes");
    let texts: Vec<&str> = endnotes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["", "i Endnote 2.", "ii Endnote 1."]);
    assert_eq!(gaps(&endnotes), [0.0, 14.0]);
}

/// `an02`, `an08`, `an13`, `an21`: the first footnote of a page opens without
/// automatic (HTML) space before; the later ones keep it.
#[test]
fn only_a_page_s_first_footnote_opens_without_automatic_space_before() {
    let footnotes: String = (1..=4)
        .map(|id| {
            let para = auto_spaced(note_para(&format!("Note {id}."), Some("footnoteRef")));
            format!(r#"<w:footnote w:id="{id}">{para}</w:footnote>"#)
        })
        .collect();
    let body = cited("One", &[1, 2, 3])
        + r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#
        + &cited("Two", &[4]);
    let doc = document(Parts {
        body: &body,
        footnotes: &footnotes,
        ..NONE
    });
    let records = records(&doc);
    let notes = of_story(&records, "footnotes");
    let page = |page| {
        notes
            .iter()
            .copied()
            .filter(|n| n.page == page)
            .collect::<Vec<_>>()
    };
    let (first, second) = (page(1), page(2));
    assert_eq!(gaps(&first), [0.0, 14.0, 14.0], "{first:#?}");
    assert_eq!(gaps(&second), [0.0], "{second:#?}");
    let last = first.last().unwrap();
    assert!(close(last.y + last.height, BODY_BOTTOM), "{last:?}");
}

#[test]
fn footnote_numbers_restart_on_each_page_when_settings_say_so() {
    let body =
        cited("One", &[1]) + r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"# + &cited("Two", &[2]);
    let doc = document(Parts {
        body: &body,
        footnotes: &(footnote(1, &["First."]) + &footnote(2, &["Second."])),
        settings: r#"<w:footnotePr><w:numFmt w:val="lowerLetter"/><w:numRestart w:val="eachPage"/></w:footnotePr>"#,
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "Onea").page, 1);
    assert_eq!(find(&records, "Twoa").page, 2);
    assert_eq!(find(&records, "a First.").page, 1);
    assert_eq!(find(&records, "a Second.").page, 2);
}

/// Word reads `w:numStart` as an unsignedShort: a larger start is kept at
/// 65535, which a format past its longest mark counts over from.
#[test]
fn a_note_mark_at_an_extreme_start_stays_short() {
    let formats = [
        "decimal",
        "decimalZero",
        "lowerLetter",
        "upperLetter",
        "lowerRoman",
        "upperRoman",
        "chicago",
        "ordinal",
        "cardinalText",
        "none",
    ];
    let starts = [
        "0",
        "-1",
        "-9223372036854775808",
        "2147483647",
        "4294967295",
        "9223372036854775807",
    ];
    for format in formats {
        for start in starts {
            let settings = format!(
                r#"<w:footnotePr><w:numFmt w:val="{format}"/><w:numStart w:val="{start}"/></w:footnotePr>"#
            );
            let doc = document(Parts {
                body: &cited("One", &[1, 2]),
                footnotes: &(footnote(1, &["First."]) + &footnote(2, &["Second."])),
                settings: &settings,
                ..NONE
            });
            let records = records(&doc);
            let cited = records.iter().find(|r| r.text.starts_with("One")).unwrap();
            assert!(cited.text.len() <= 64, "{format} {start}: {}", cited.text);
        }
    }
    let marks = |format: &str, start: &str| {
        let settings = format!(
            r#"<w:footnotePr><w:numFmt w:val="{format}"/><w:numStart w:val="{start}"/></w:footnotePr>"#
        );
        let doc = document(Parts {
            body: &cited("One", &[1]),
            footnotes: &footnote(1, &["First."]),
            settings: &settings,
            ..NONE
        });
        records(&doc)
            .into_iter()
            .find(|r| r.text.starts_with("One"))
            .unwrap()
            .text
    };
    // (65535 - 1) mod 120 is 14: the third symbol, four times.
    assert_eq!(
        marks("chicago", "4294967295"),
        format!("One{}", "\u{2021}".repeat(4))
    );
    assert_eq!(marks("lowerLetter", "-1"), "One ");
}

/// Word for Mac's note marks past each format's longest, and its 0.
#[test]
fn note_marks_start_over_and_write_0_as_in_word() {
    let marks = |format: &str, start: u32| {
        let settings = format!(
            r#"<w:footnotePr><w:numFmt w:val="{format}"/><w:numStart w:val="{start}"/></w:footnotePr>"#
        );
        let doc = document(Parts {
            body: &(cited("One", &[1]) + &cited("Two", &[2])),
            footnotes: &(footnote(1, &["First."]) + &footnote(2, &["Second."])),
            settings: &settings,
            ..NONE
        });
        let records = records(&doc);
        ["One", "Two"].map(|body| {
            let line = records.iter().find(|r| r.text.starts_with(body)).unwrap();
            line.text[body.len()..].to_string()
        })
    };
    assert_eq!(marks("chicago", 120), ["\u{a7}".repeat(30), "*".into()]);
    assert_eq!(marks("lowerLetter", 780), ["z".repeat(30), "a".into()]);
    assert_eq!(marks("upperRoman", 3999), ["MMMCMXCIX", "MMMM"]);
    assert_eq!(marks("lowerRoman", 32768), ["i", "ii"]);
    for (format, zero, next) in [
        ("lowerLetter", " ", "a"),
        ("lowerRoman", " ", "i"),
        ("chicago", "", "*"),
    ] {
        assert_eq!(marks(format, 0), [zero, next], "{format}");
    }
}

#[test]
fn a_custom_mark_is_its_own_text_and_takes_no_number() {
    let body = format!(
        r#"<w:p><w:r><w:t>A</w:t></w:r><w:r><w:footnoteReference w:customMarkFollows="1" w:id="1"/><w:t>*</w:t></w:r>{}</w:p>"#,
        reference("footnoteReference", 2)
    );
    let custom = r#"<w:footnote w:id="1"><w:p><w:r><w:t>* Custom.</w:t></w:r></w:p></w:footnote>"#;
    let doc = document(Parts {
        body: &body,
        footnotes: &(custom.to_string() + &footnote(2, &["Numbered."])),
        ..NONE
    });
    let records = records(&doc);
    assert_eq!(find(&records, "A*1").page, 1);
    find(&records, "* Custom.");
    find(&records, "1 Numbered.");
}

#[derive(Default)]
struct Unplaced(Vec<NoteId>);

impl Sink for Unplaced {
    fn note_unplaced(&mut self, note: NoteId) -> Result<()> {
        self.0.push(note);
        Ok(())
    }
}

fn paginate_into<S: Sink>(doc: &Document, sink: &mut S) -> Result<()> {
    let txn = Txn::new(doc);
    settle(
        &txn,
        doc.package().main_part_name(),
        &FontSet::default(),
        LayoutTarget::Word,
    )?
    .0
    .paginate(sink)
}

#[test]
fn a_note_whose_table_goes_on_to_the_next_page_is_reported_and_laid_out() {
    let rows: Vec<String> = (1..=20).map(|n| para(&format!("Row {n}"))).collect();
    let note = format!(
        r#"<w:footnote w:id="1">{}{}</w:footnote>"#,
        note_para("Table:", Some("footnoteRef")),
        table(&rows)
    );
    let doc = document(Parts {
        body: &cited("Cited", &[1]),
        footnotes: &note,
        ..NONE
    });
    let mut sink = Unplaced::default();
    paginate_into(&doc, &mut sink).unwrap();
    let note = NoteId {
        kind: NoteKind::Footnote,
        index: 0,
    };
    assert_eq!(sink.0, [note], "reported once");
    let records = records(&doc);
    for n in 1..=20 {
        find(&records, &format!("Row {n}"));
    }
}

#[test]
fn a_note_taller_than_the_page_still_ends() {
    let huge = r#"<w:footnote w:id="1"><w:p><w:r><w:rPr><w:sz w:val="300"/></w:rPr><w:t>Huge</w:t></w:r></w:p><w:p><w:r><w:t>After the huge line.</w:t></w:r></w:p></w:footnote>"#;
    let doc = document(Parts {
        body: &cited("Cited", &[1]),
        footnotes: huge,
        ..NONE
    });
    let records = records(&doc);
    let huge = find(&records, "Huge");
    assert_eq!(huge.page, 2);
    assert!(
        huge.height > BODY_BOTTOM - 36.0 && huge.y > 36.0,
        "{huge:?}"
    );
    assert_eq!(find(&records, "After the huge line.").page, 3);
}

#[test]
fn notes_count_toward_the_work_budget() {
    let lines: Vec<String> = (1..=40).map(|n| format!("Note line {n}.")).collect();
    let texts: Vec<&str> = lines.iter().map(String::as_str).collect();
    let notes: String = (1..=300).map(|id| footnote(id, &texts)).collect();
    let body: String = (1..=300).map(|id| cited("Cited", &[id])).collect();
    let doc = document(Parts {
        body: &body,
        footnotes: &notes,
        ..NONE
    });
    let pages = estimate(&doc).pages;
    assert!(pages > 300, "{pages}");
    TEST_LAYOUT_WORK.set(Some(20_000));
    let error = paginate_into(&doc, &mut Vec::new()).unwrap_err();
    TEST_LAYOUT_WORK.set(None);
    assert_eq!(error.reason(), "max_layout_work");
}

/// The least work budget `doc` lays out within.
fn least_work(doc: &Document) -> u64 {
    let (mut low, mut high) = (0, 1 << 24);
    while low + 1 < high {
        let mid = (low + high) / 2;
        TEST_LAYOUT_WORK.set(Some(mid));
        let fits = paginate_into(doc, &mut Vec::new()).is_ok();
        TEST_LAYOUT_WORK.set(None);
        if fits { high = mid } else { low = mid }
    }
    high
}

#[test]
fn a_note_split_over_many_pages_takes_work_by_its_lines() {
    // Bordered paragraphs, alternating so that each draws a box of its own.
    let split = |lines: usize| {
        let paras: String = (0..lines)
            .map(|line| {
                let kind = if line % 2 == 0 { "single" } else { "double" };
                format!(
                    r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/><w:pBdr><w:top w:val="{kind}" w:sz="4" w:space="1" w:color="000000"/></w:pBdr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#
                )
            })
            .collect();
        let notes = format!(r#"<w:footnote w:id="1">{paras}</w:footnote>"#);
        let doc = document(Parts {
            body: &cited("Cited", &[1]),
            footnotes: &notes,
            ..NONE
        });
        assert!(estimate(&doc).pages as usize > lines / 20, "{lines}");
        least_work(&doc)
    };
    let (once, twice) = (split(400), split(800));
    assert!(twice < once * 21 / 10, "{once} {twice}");
    // Each part's lines and boxes are charged: about three a line.
    assert!(twice - once > 2_000, "{once} {twice}");
}

#[test]
fn notes_sit_on_the_body_bottom_a_tall_footer_raises() {
    // Four footer lines (50.6 pt) pass the 36 pt margin: the body ends at
    // 165.4, and the note with it.
    let doc = document(Parts {
        body: &cited("Text", &[1]),
        footnotes: &footnote(1, &["Above the footer."]),
        footer: &filler(4),
        ..NONE
    });
    let records = records(&doc);
    let note = find(&records, "1 Above the footer.");
    let footer = of_story(&records, "footer1");
    assert_eq!(footer.len(), 4);
    assert!(
        close(note.y + note.height, footer[0].y),
        "{note:?} {footer:?}"
    );
}

fn heading(bookmark: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:keepNext/></w:pPr><w:bookmarkStart w:id="0" w:name="{bookmark}"/><w:r><w:t>{text}</w:t></w:r><w:bookmarkEnd w:id="0"/></w:p>"#
    )
}

#[test]
fn notes_move_the_pages_bookmarks_report() {
    // Without its note the cited line and the bookmark after it fit on
    // page 1.
    let body = filler(9) + &cited("Cited", &[1]) + &heading("After", "After");
    let with_note = document(Parts {
        body: &body,
        footnotes: &footnote(1, &["A note.", "Two lines."]),
        ..NONE
    });
    assert_eq!(estimate(&with_note).bookmark_page("After"), Some(2));
    let without = document(Parts {
        body: &(filler(9) + &para("Cited") + &heading("After", "After")),
        ..NONE
    });
    assert_eq!(estimate(&without).bookmark_page("After"), Some(1));
}

/// `w5-head-keeplines`, `w6-head-widow3` and `w7-head-note` (Word for Mac
/// 16.115): a heading moves with a paragraph that moves whole, or that its
/// own note moves.
#[test]
fn keep_with_next_counts_what_moves_the_next_paragraph() {
    let pages = |above: usize, next: &str, notes: &str| {
        let body = filler(above) + &heading("Kept", "Heading") + next;
        let doc = document(Parts {
            body: &body,
            footnotes: notes,
            ..NONE
        });
        let records = records(&doc);
        let first = records.iter().find(|r| r.text.starts_with("Next"));
        (find(&records, "Heading").page, first.unwrap().page)
    };
    let lines = |count: usize, ppr: &str| {
        let rest = "<w:br/><w:t>Line</w:t>".repeat(count - 1);
        format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>Next</w:t>{rest}</w:r></w:p>")
    };
    let widow = r#"<w:widowControl/>"#;
    // The heading and two lines fit; the whole paragraph does not.
    assert_eq!(pages(8, &lines(4, "<w:keepLines/>"), ""), (2, 2));
    assert_eq!(pages(8, &lines(3, widow), ""), (2, 2));
    assert_eq!(pages(8, &lines(4, widow), ""), (1, 1));
    // The heading and the citing line fit, its note does not.
    let citing = cited("Next", &[1]);
    let note = footnote(1, &["The note."]);
    assert_eq!(pages(9, &citing, &note), (2, 2));
}

/// One cell of eight one-line paragraphs with 18 points after each, the
/// one at `cited` (from 1) citing `note`, after one body line: the cell's
/// lines end 12.65, 43.3, 73.95, 104.6 and 135.25 points below its top,
/// so four fit on the page, leaving 26.75 points.
fn spaced_cell(cited: usize, note: &str) -> Vec<LineRecord> {
    let spaced = |text: &str, refs: &str| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="360"/></w:pPr><w:r><w:t>{text}</w:t></w:r>{refs}</w:p>"#
        )
    };
    let cell: String = (1..=8)
        .map(|n| match n == cited {
            true => spaced("Cited", &reference("footnoteReference", 1)),
            false => spaced(&format!("Row line {n}"), ""),
        })
        .collect();
    let doc = document(Parts {
        body: &(filler(1) + &table(&[cell]) + &para("")),
        footnotes: note,
        ..NONE
    });
    records(&doc)
}

/// Footnote 1: three paragraphs of `size` half-points.
fn sized_note(size: u32) -> String {
    let lines: String = (1..=3)
        .map(|n| {
            format!(
                r#"<w:p><w:r><w:rPr><w:sz w:val="{size}"/></w:rPr><w:t>Note line {n}.</w:t></w:r></w:p>"#
            )
        })
        .collect();
    format!(r#"<w:footnote w:id="1">{lines}</w:footnote>"#)
}

/// The page of each of the cell's lines, the cited one as `0`.
fn cell_pages(records: &[LineRecord]) -> Vec<(u32, u32)> {
    records
        .iter()
        .filter_map(|r| {
            let line = match r.text.as_str() {
                "Cited1" => 0,
                text => text.strip_prefix("Row line ")?.parse().ok()?,
            };
            Some((line, r.page))
        })
        .collect()
}

#[test]
fn a_splitting_cell_keeps_its_lines_when_their_note_fits() {
    // The separator and the one-line note (24.15) fit under four lines.
    let records = spaced_cell(2, &footnote(1, &["Note line 1."]));
    let pages = cell_pages(&records);
    assert_eq!(pages[..5], [(1, 1), (0, 1), (3, 1), (4, 1), (5, 2)]);
    assert_eq!(find(&records, "1 Note line 1.").page, 1);
}

#[test]
fn a_splitting_cell_gives_up_its_cited_last_line_with_its_note() {
    // A 16.1-point note line does not fit under the separator below four
    // lines: one retry drops the fourth, which cites it.
    let records = spaced_cell(4, &sized_note(28));
    let pages = cell_pages(&records);
    assert_eq!(pages[..4], [(1, 1), (2, 1), (3, 1), (0, 2)]);
    assert_eq!(find(&records, "Note line 1.").page, 2);
    assert!(of_story(&records, "footnotes").iter().all(|n| n.page != 1));
}

#[test]
fn a_splitting_cell_gives_up_lines_until_its_note_starts() {
    // A 46-point note line fits under two lines, not three or four: two
    // retries, and the cited second line stays with the note's start.
    let records = spaced_cell(2, &sized_note(80));
    let pages = cell_pages(&records);
    assert_eq!(pages[..3], [(1, 1), (0, 1), (3, 2)]);
    let first = find(&records, "Note line 1.");
    assert_eq!(first.page, 1);
    assert!(close(first.y + first.height, BODY_BOTTOM), "{first:?}");
}

#[test]
fn a_splitting_row_ends_at_the_line_whose_note_goes_on() {
    // As Word lays out pr68-flag.docx (pr-proof/pr68/word): the cell's
    // lines below the citing line wait for the page after the note's
    // continuation, and the cell beside keeps its line.
    let cell = |content: String| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
    };
    let lines: String = (0..8)
        .map(|n| match n {
            2 => cited("cell line 2", &[1]),
            n => para(&format!("cell line {n}")),
        })
        .collect();
    let row = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#,
        cell(lines),
        cell(para("side"))
    );
    let note: Vec<String> = (0..20).map(|n| format!("Note line {n}.")).collect();
    let note: Vec<&str> = note.iter().map(String::as_str).collect();
    let doc = document(Parts {
        body: &(filler(2) + &row + &para("after")),
        footnotes: &footnote(1, &note),
        ..NONE
    });
    let records = records(&doc);
    let page = |text: &str| find(&records, text).page;
    assert_eq!(
        (0..8)
            .map(|n| page(&format!("cell line {n}{}", if n == 2 { "1" } else { "" })))
            .collect::<Vec<_>>(),
        [1, 1, 1, 3, 3, 3, 3, 3]
    );
    assert_eq!((page("side"), page("after")), (1, 3));
    assert_eq!(page("1 Note line 0."), 1);
    assert!(
        records
            .iter()
            .all(|r| r.page != 2 || r.story == "footnotes")
    );
}

#[test]
fn below_mode_15_a_separator_s_spacing_counts_only_above_a_note_going_on() {
    let spaced = r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:after="240"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>"#;
    let tops = |settings: &str, note_lines: usize| {
        let lines: Vec<String> = (1..=note_lines)
            .map(|n| format!("Note line {n}."))
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let doc = document(Parts {
            body: &(filler(5) + &cited("Cited", &[1])),
            footnotes: &(spaced.to_string() + &footnote(1, &lines)),
            settings,
            ..NONE
        });
        let records = records(&doc);
        let notes = of_story(&records, "footnotes");
        (notes[0].page, notes[0].y, notes[1].y)
    };
    let mode_15 = r#"<w:footnotePr><w:footnote w:id="-1"/></w:footnotePr><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#;
    // A whole one-line note ends at 180, its 12.65-point separator above
    // it: in mode 15 the separator's own 12 points go below the rule.
    let (_, separator, note) = tops(mode_15, 1);
    assert!(
        close(note, 168.5) && close(separator, 143.85),
        "{separator} {note}"
    );
    // Below mode 15 they count nothing while the notes fit whole.
    let (_, separator, note) = tops("", 1);
    assert!(
        close(note, 168.5) && close(separator, 155.85),
        "{separator} {note}"
    );
    // Above a note going on, they count in either mode.
    for settings in ["", mode_15] {
        let (page, separator, note) = tops(settings, 20);
        assert_eq!(page, 1);
        assert!(close(note - separator, 24.65), "{separator} {note}");
    }
}

#[test]
fn an_unlisted_separator_s_spacing_goes_above_its_line() {
    let styled = r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr><w:pStyle w:val="Spaced"/></w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>"#;
    let doc = document(Parts {
        body: &(filler(5) + &cited("Cited", &[1])),
        footnotes: &(styled.to_string() + &footnote(1, &["Note."])),
        settings: r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#,
        styles: r#"<w:style w:type="paragraph" w:styleId="Spaced"><w:pPr><w:spacing w:after="240" w:line="480" w:lineRule="auto"/></w:pPr></w:style>"#,
        ..NONE
    });
    let records = records(&doc);
    let notes = of_story(&records, "footnotes");
    // The line's single height ends on the note.
    assert!(
        close(notes[1].y - notes[0].y, 12.65),
        "{} {}",
        notes[0].y,
        notes[1].y
    );
}

/// Each paragraph box with its page.
#[derive(Default)]
struct Boxes {
    page: u32,
    boxes: Vec<(u32, super::flow::ParaBox)>,
}

impl Sink for Boxes {
    fn page(&mut self, page: &super::flow::PageStart) -> Result<()> {
        self.page = page.number;
        Ok(())
    }

    fn para_box(&mut self, boxed: &super::flow::ParaBox) -> Result<()> {
        self.boxes.push((self.page, *boxed));
        Ok(())
    }
}

/// A shaded paragraph with a bottom border taking 3 + 12 points below it.
fn boxed_cited(text: &str, ids: &[u32]) -> String {
    cited(text, ids).replacen(
        "<w:p>",
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="24" w:space="12" w:color="000000"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="DDDDDD"/></w:pPr>"#,
        1,
    )
}

#[test]
fn a_paragraph_box_ends_above_the_footnote_area() {
    // The cited line fits above its note; its bottom border would reach
    // into the note area.
    let doc = document(Parts {
        body: &(filler(8) + &boxed_cited("Boxed", &[1])),
        footnotes: &footnote(1, &["Note one."]),
        ..NONE
    });
    let records = records(&doc);
    let line = find(&records, "Boxed1");
    let notes = of_story(&records, "footnotes");
    let separator = notes[0];
    assert_eq!((line.page, separator.page), (1, 1));
    let mut sink = Boxes::default();
    paginate_into(&doc, &mut sink).unwrap();
    let [(1, boxed)] = sink.boxes[..] else {
        panic!("{:#?}", sink.boxes)
    };
    assert!(close(boxed.top, line.y), "{boxed:?} {line:?}");
    let fill = boxed.fill.unwrap();
    for bottom in [boxed.bottom, boxed.sides.1, fill.bottom] {
        assert!(bottom <= separator.y + 0.01, "{boxed:?} {separator:?}");
    }
}

#[test]
fn a_bottom_aligned_page_moves_its_paragraph_boxes_down_with_their_lines() {
    let bottom = SECT
        .replace("{footer}", "")
        .replace("</w:sectPr>", r#"<w:vAlign w:val="bottom"/></w:sectPr>"#);
    let body = boxed_cited("Boxed", &[]) + &format!("<w:p><w:pPr>{bottom}</w:pPr></w:p>");
    let doc = document(Parts {
        body: &body,
        ..NONE
    });
    let records = records(&doc);
    let line = find(&records, "Boxed");
    assert!(line.y > 100.0, "moved down: {line:?}");
    let mut sink = Boxes::default();
    paginate_into(&doc, &mut sink).unwrap();
    let [(1, boxed)] = sink.boxes[..] else {
        panic!("{:#?}", sink.boxes)
    };
    assert!(close(boxed.top, line.y), "{boxed:?} {line:?}");
    assert!(
        close(boxed.bottom, line.y + line.height + 15.0),
        "{boxed:?} {line:?}"
    );
}

#[test]
fn bordered_endnote_paragraphs_join_among_themselves_and_not_the_body() {
    let body =
        boxed_cited("End", &[]).replace("</w:p>", &(reference("endnoteReference", 1) + "</w:p>"));
    let boxed = |text: &str, mark| {
        note_para(text, mark).replacen(
            "</w:pPr>",
            r#"<w:pBdr><w:bottom w:val="single" w:sz="24" w:space="12" w:color="000000"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="DDDDDD"/></w:pPr>"#,
            1,
        )
    };
    let endnote = format!(
        r#"<w:endnote w:id="1">{}{}</w:endnote>"#,
        boxed("First.", Some("endnoteRef")),
        boxed("Second.", None)
    );
    let doc = document(Parts {
        body: &body,
        endnotes: &endnote,
        ..NONE
    });
    let records = records(&doc);
    let mut sink = Boxes::default();
    paginate_into(&doc, &mut sink).unwrap();
    let [(1, cited), (1, first), (1, second)] = sink.boxes[..] else {
        panic!("{:#?}", sink.boxes)
    };
    let rule = cited.bottom_line;
    assert!(rule.is_some());
    assert_eq!((first.bottom_line, second.bottom_line), (None, rule));
    assert!(close(first.top, find(&records, "i First.").y), "{first:?}");
    assert!(
        close(second.top, find(&records, " Second.").y),
        "{second:?}"
    );
    assert!(close(first.fill.unwrap().bottom, second.top), "{first:?}");
}

/// A note holding twenty rows, the first column merged down them all with
/// its content aligned `valign`.
fn merged_note(tag: &str, valign: &str) -> String {
    let cell = |pr: &str, text: &str| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/>{pr}</w:tcPr>{}</w:tc>"#,
            para(text)
        )
    };
    let restart = format!(r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{valign}"/>"#);
    let rows: String = (1..=20)
        .map(|n| {
            let merged = match n {
                1 => cell(&restart, "Merged"),
                _ => cell("<w:vMerge/>", ""),
            };
            format!("<w:tr>{merged}{}</w:tr>", cell("", &format!("Row {n}")))
        })
        .collect();
    format!(
        r#"<w:{tag} w:id="1">{}<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>{rows}</w:tbl></w:{tag}>"#,
        note_para("Table:", None)
    )
}

#[test]
fn an_aligned_merge_a_note_breaks_across_pages_is_aligned_to_the_top() {
    for (tag, cite) in [("footnote", "Cited"), ("endnote", "Ended")] {
        let places = |valign: &str| {
            let note = merged_note(tag, valign);
            let body = cited(cite, &[1]).replace("footnote", tag);
            let parts = match tag {
                "footnote" => Parts {
                    body: &body,
                    footnotes: &note,
                    ..NONE
                },
                _ => Parts {
                    body: &body,
                    endnotes: &note,
                    ..NONE
                },
            };
            let records = records(&document(parts));
            let merged = find(&records, "Merged");
            assert_ne!(merged.page, find(&records, "Row 20").page, "{tag}");
            (merged.page, merged.y)
        };
        assert_eq!(places("bottom"), places("top"), "{tag}");
    }
}

/// A note's anchored object is reported, as the painter draws it, and the
/// document's compatibility mode with it.
#[test]
fn page_records_report_a_note_s_object_and_the_compatibility_mode() {
    let logo = r#"<w:r><w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="0" distR="0" simplePos="0" behindDoc="0" relativeHeight="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="127000" cy="127000"/><wp:wrapNone/><wp:docPr id="9" name="Mark"/></wp:anchor></w:drawing></w:r>"#;
    let note = format!(
        r#"<w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:t>Note</w:t></w:r>{logo}</w:p></w:footnote>"#
    );
    let doc = document(Parts {
        body: &cited("Body", &[1]),
        footnotes: &note,
        settings: MODE_15,
        ..NONE
    });
    let txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let mut pages = Vec::new();
    let document = page_records(
        &txn,
        &main,
        &FontSet::default(),
        LayoutTarget::Word,
        true,
        |page| {
            pages.push(page);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(document.compatibility_mode, Some(15));
    let [object] = &pages[0].objects[..] else {
        panic!("{:?}", pages[0].objects)
    };
    assert_eq!(
        (
            object.story.as_str(),
            object.id,
            object.keeps,
            object.x,
            object.y
        ),
        ("footnotes", Some(9), None, 0.0, 0.0)
    );
}

/// The lines `doc` had counted when refused under a budget of `most`.
fn lines_at_refusal(doc: &Document, most: u64) -> u64 {
    let txn = Txn::new(doc);
    let main = doc.package().main_part_name();
    let (mut settled, _) = settle(&txn, main, &FontSet::default(), LayoutTarget::Word).unwrap();
    settled.model.max_lines = most;
    let error = settled.paginate(&mut Vec::new()).unwrap_err();
    assert_eq!(error.reason(), "max_layout_lines");
    error.limit_exceeded().unwrap().observed
}

#[test]
fn every_layout_stops_breaking_lines_just_past_the_budget() {
    // 2,000 hyphens with no width for text: a line each, two in a column.
    let long = format!(
        r#"<w:p><w:pPr><w:ind w:left="12000"/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>"#,
        "-".repeat(2_000)
    );
    let short = para("x");
    let shorts = short.repeat(50);
    let cell = |content: &str| {
        format!("<w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/></w:tcPr>{content}</w:tc>")
    };
    let grid = "<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>";
    let wide_row = format!(
        "<w:tbl>{grid}<w:tr>{}{}</w:tr></w:tbl>",
        cell(&long),
        cell(&short).repeat(50)
    );
    let mut rows = vec![short.clone(); 50];
    rows[0].clone_from(&long);
    let nested = table(&[table(&rows) + &para("")]);
    let centred = |row: usize| {
        let merge = if row == 0 {
            r#"<w:vMerge w:val="restart"/><w:vAlign w:val="center"/>"#
        } else {
            "<w:vMerge/>"
        };
        let text = if row == 0 { &long } else { &short };
        format!(
            "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"2000\" w:type=\"dxa\"/>{merge}</w:tcPr>{short}</w:tc>{}</w:tr>",
            cell(text)
        )
    };
    let merged = format!(
        "<w:tbl>{grid}{}</w:tbl>",
        (0..50).map(centred).collect::<String>()
    );
    let cases = [
        (
            "body",
            Parts {
                body: &long,
                ..NONE
            },
        ),
        (
            "note",
            Parts {
                body: &cited("Cited", &[1]),
                footnotes: &format!(r#"<w:footnote w:id="1">{long}</w:footnote>"#),
                ..NONE
            },
        ),
        (
            "footer",
            Parts {
                body: &short,
                footer: &long,
                ..NONE
            },
        ),
        (
            "cell",
            Parts {
                body: &(table(&[long.clone() + &shorts]) + &short),
                ..NONE
            },
        ),
        (
            "row",
            Parts {
                body: &(wide_row + &short),
                ..NONE
            },
        ),
        (
            "nested rows",
            Parts {
                body: &(nested + &short),
                ..NONE
            },
        ),
        (
            "centred merge",
            Parts {
                body: &(merged + &short),
                ..NONE
            },
        ),
    ];
    for (shape, parts) in cases {
        let observed = lines_at_refusal(&document(parts), 1_000);
        // A nested table's lines count once more copied up: half again.
        let most = if shape == "nested rows" { 1_520 } else { 1_020 };
        // Fifty more short paragraphs, cells or rows would pass it by 90.
        assert!(observed < most, "{shape}: {observed}");
    }
}
