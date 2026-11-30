//! Footnotes and endnotes in the PDF, read back by the test reader: the
//! separators' rules and the notes' lines where Word for Mac draws them.

mod support;

#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
#[allow(dead_code)]
#[path = "support/glyphs.rs"]
mod text;

use docrs::layout::FontSet;
use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
use docrs::pdf::{PdfOptions, paint_for_tests, render, render_unchecked_for_tests};
use docrs::{Document, Limits, Tolerance};
use reader::{Pdf, tokenize_content};
use support::{RawMember, build_zip, repo_root};
use text::{Glyph, glyphs, qpdf_check};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const LIBERATION: &str = "liberation/LiberationSerif-Regular.ttf";

fn font(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join("tests/fixtures/fonts").join(path)).unwrap()
}

/// A filled rule: its page, left, top (from the page's top), width and
/// thickness.
#[derive(Debug, Clone, Copy)]
struct Rule {
    page: usize,
    left: f64,
    top: f64,
    width: f64,
    thickness: f64,
}

/// Every filled rectangle under 1 pt high, page by page.
fn rules(pdf: &Pdf) -> Vec<Rule> {
    let heights: Vec<f64> = pdf.media_boxes().unwrap().iter().map(|b| b[3]).collect();
    let mut out = Vec::new();
    for (page, (dict, height)) in pdf.pages().unwrap().into_iter().zip(heights).enumerate() {
        let content = pdf.stream_data(pdf.get(dict, "Contents")).unwrap();
        let mut pending = Vec::new();
        for op in tokenize_content(&content).unwrap() {
            let n = |at: usize| op.operands[at].number().unwrap();
            match op.operator.as_str() {
                "re" => pending.push(Rule {
                    page,
                    left: n(0),
                    top: height - n(1) - n(3),
                    width: n(2),
                    thickness: n(3),
                }),
                "f" => out.extend(pending.drain(..).filter(|r| r.thickness < 1.0)),
                _ => pending.clear(),
            }
        }
    }
    out
}

/// A page's lines in drawing order: text and baseline, the lowest origin
/// of its glyphs (a note's mark is raised).
fn lines(drawn: &[Glyph]) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for glyph in drawn {
        match out.iter_mut().find(|(_, y)| (*y - glyph.y).abs() < 5.0) {
            Some((text, y)) => {
                text.push_str(&glyph.text);
                *y = y.max(glyph.y);
            }
            None => out.push((glyph.text.clone(), glyph.y)),
        }
    }
    out
}

fn near(ours: f64, word: f64, within: f64) -> bool {
    (ours - word).abs() < within
}

/// The CLI test's long note (`layout_lines_continue_a_long_note_where_word_does`)
/// in the examples' reference, measured with the bundled metrics.
fn long_note() -> Document {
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
    let reference = repo_root().join("examples/markdown/reference.docx");
    let mut document = Document::open_path_with(reference, &Limits::default(), Tolerance::word())
        .unwrap()
        .0;
    insert_source_with(
        &mut document,
        &markdown,
        InputFormat::Markdown,
        &MarkdownOptions::default(),
        &FontSet::default(),
    )
    .unwrap();
    document
}

/// Word for Mac 16.115's PDF of the same DOCX (`pr-proof/pr68/word`): a
/// 144 pt rule above the note's start, a full-width one above each part
/// going on, and the note's lines on Word's baselines.
#[test]
fn a_long_note_is_drawn_where_word_draws_it() {
    let bytes = paint_for_tests(&long_note(), &FontSet::default(), &font(LIBERATION)).unwrap();
    qpdf_check("long-note.pdf", &bytes);
    let pdf = Pdf::parse(&bytes).unwrap();
    let rules = rules(&pdf);
    let word = [(0, 163.44, 144.0), (1, 83.76, 470.64), (2, 470.16, 470.64)];
    assert_eq!(rules.len(), word.len(), "{rules:?}");
    for (rule, (page, top, width)) in rules.iter().zip(word) {
        assert_eq!(rule.page, page, "{rule:?}");
        assert!(near(rule.left, 62.4, 0.1), "{rule:?}");
        // The bundled metrics have no strikeout: Georgia's own puts the
        // rule 0.37 pt higher, within 0.25 pt of Word's.
        assert!(near(rule.top, top, 0.6), "{rule:?} against {top}");
        assert!(near(rule.width, width, 0.1), "{rule:?} against {width}");
        assert!(near(rule.thickness, 0.48, 0.01), "{rule:?}");
    }
    let drawn = glyphs(&pdf);
    let page = |at: usize| lines(&drawn[at]);
    let first = page(0);
    let start = first
        .iter()
        .position(|(text, _)| text.starts_with("1 The note starts"))
        .unwrap();
    let notes: Vec<f64> = first[start..]
        .iter()
        .filter(|(text, _)| !text.starts_with("Page"))
        .map(|(_, y)| *y)
        .collect();
    assert_eq!(notes.len(), 53);
    assert!(near(notes[0], 178.08, 0.5) && near(notes[52], 768.72, 0.5));
    assert!(
        first[..start]
            .iter()
            .all(|(text, _)| !text.contains("Note paragraph")),
        "body text first, then the page's notes"
    );
    let second = page(1);
    let continued = second
        .iter()
        .find(|(text, _)| text.starts_with("Note paragraph"))
        .unwrap();
    assert!(near(continued.1, 98.40, 0.5), "{continued:?}");
    assert!(
        !second
            .iter()
            .any(|(text, _)| text.starts_with("Body paragraph")),
        "the body resumes on page 3"
    );
}

/// Word's two separators of a notes part of `kind`.
fn separators(kind: &str) -> String {
    format!(
        r#"<w:{kind} w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:{kind}><w:{kind} w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:{kind}>"#
    )
}

/// A Letter document whose body is `body`, with `footnotes` and `endnotes`
/// (after each part's two separators), in 11 pt Liberation Serif.
fn noted(body: &str, footnotes: &str, endnotes: &str) -> Document {
    noted_with(
        body,
        "",
        &(separators("footnote") + footnotes),
        &(separators("endnote") + endnotes),
    )
}

/// [`noted`], with `section` in the section's properties and each notes
/// part's whole content given.
fn noted_with(body: &str, section: &str, footnotes: &str, endnotes: &str) -> Document {
    package(
        body,
        section,
        footnotes,
        endnotes,
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>"#,
        "",
    )
}

/// A Letter document of these parts' content.
fn package(
    body: &str,
    section: &str,
    footnotes: &str,
    endnotes: &str,
    styles: &str,
    settings: &str,
) -> Document {
    let part = |kind: &str, notes: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:{kind}s xmlns:w="{W}" xmlns:r="{R}">{notes}</w:{kind}s>"#
        )
    };
    let section = format!(
        r#"<w:sectPr>{section}<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#
    );
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{body}{section}</w:body></w:document>"#
    );
    // A `w:docDefaults` half left out takes Word's defaults; these take none.
    let defaults = if styles.contains("<w:docDefaults") {
        ""
    } else {
        "<w:docDefaults><w:rPrDefault/><w:pPrDefault/></w:docDefaults>"
    };
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="{W}">{defaults}{styles}</w:styles>"#
    );
    let settings = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:settings xmlns:w="{W}">{settings}</w:settings>"#
    );
    let wml = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let types = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{wml}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{wml}.styles+xml"/><Override PartName="/word/footnotes.xml" ContentType="{wml}.footnotes+xml"/><Override PartName="/word/endnotes.xml" ContentType="{wml}.endnotes+xml"/><Override PartName="/word/settings.xml" ContentType="{wml}.settings+xml"/></Types>"#
    );
    let rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rS" Type="{R}/styles" Target="styles.xml"/><Relationship Id="rF" Type="{R}/footnotes" Target="footnotes.xml"/><Relationship Id="rE" Type="{R}/endnotes" Target="endnotes.xml"/><Relationship Id="rT" Type="{R}/settings" Target="settings.xml"/></Relationships>"#
    );
    let (footnotes, endnotes) = (part("footnote", footnotes), part("endnote", endnotes));
    let members = [
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", support::ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/styles.xml", styles.as_bytes()),
        RawMember::new("word/footnotes.xml", footnotes.as_bytes()),
        RawMember::new("word/endnotes.xml", endnotes.as_bytes()),
        RawMember::new("word/settings.xml", settings.as_bytes()),
    ];
    support::open_bytes(&build_zip(&members))
}

fn run(content: &str) -> String {
    format!("<w:r>{content}</w:r>")
}

fn text(text: &str) -> String {
    run(&format!(r#"<w:t xml:space="preserve">{text}</w:t>"#))
}

fn superscript(content: &str) -> String {
    format!(r#"<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr>{content}</w:r>"#)
}

fn para(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

fn note(kind: &str, words: &str) -> String {
    format!(
        r#"<w:{kind} w:id="1">{}</w:{kind}>"#,
        para(&(superscript(&format!("<w:{kind}Ref/>")) + &text(words)))
    )
}

fn both_notes() -> Document {
    let body = para(
        &(text("A footnote")
            + &superscript(r#"<w:footnoteReference w:id="1"/>"#)
            + &text(" and an endnote")
            + &superscript(r#"<w:endnoteReference w:id="1"/>"#)),
    ) + &para(&text("The last paragraph."));
    noted(
        &body,
        &note("footnote", " The footnote."),
        &note("endnote", " The endnote."),
    )
}

fn liberation() -> PdfOptions {
    let mut fonts = FontSet::builder();
    fonts.add(font(LIBERATION)).unwrap();
    let mut options = PdfOptions::default();
    options.fonts = fonts.build();
    options
}

/// The footnote at the foot of the page under the 2-inch separator, and
/// the endnote after the last paragraph under its own; strict accepts it.
#[test]
fn strict_draws_a_footnote_and_an_endnote() {
    let mut options = liberation();
    options.strict = true;
    let (bytes, report) = render(&both_notes(), &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    qpdf_check("notes.pdf", &bytes);
    let pdf = Pdf::parse(&bytes).unwrap();
    let drawn = lines(&glyphs(&pdf)[0]);
    let texts: Vec<&str> = drawn.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "A footnote1 and an endnotei",
            "The last paragraph.",
            "i The endnote.",
            "1 The footnote.",
        ],
        "body text, the endnotes after it, then the page's footnotes"
    );
    let baseline = |at: usize| drawn[at].1;
    let rules = rules(&pdf);
    assert_eq!(rules.len(), 2, "{rules:?}");
    for rule in &rules {
        assert!(near(rule.left, 72.0, 0.01) && near(rule.width, 144.0, 0.01));
    }
    let (endnote, footnote) = (rules[0], rules[1]);
    assert!(baseline(1) < endnote.top && endnote.top < baseline(2));
    assert!(baseline(2) < footnote.top && footnote.top < baseline(3));
    assert!(baseline(3) > 700.0, "at the foot of the page");
}

/// Word never splits a note holding a table across pages: such a note is
/// refused, not drawn otherwise (past the preflight, which still refuses
/// tables).
#[test]
fn a_note_whose_table_would_go_on_is_refused() {
    let row = format!("<w:tr><w:tc>{}</w:tc></w:tr>", para(&text("Row")));
    let table = format!(
        "<w:tbl><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid>{}</w:tbl>",
        row.repeat(80)
    );
    let footnote = format!(
        r#"<w:footnote w:id="1">{}{table}{}</w:footnote>"#,
        para(&superscript("<w:footnoteRef/>")),
        para("")
    );
    let body =
        para(&(text("Cites a long table") + &superscript(r#"<w:footnoteReference w:id="1"/>"#)));
    let err = render_unchecked_for_tests(&noted(&body, &footnote, ""), &liberation()).unwrap_err();
    assert_eq!(err.reason(), "pdf_footnote_layout_unsupported", "{err}");
    assert!(err.message().contains("footnote 1 holds a table"), "{err}");
}

const INTER: &str = "inter/Inter[opsz,wght].ttf";

/// Liberation Serif and Inter.
fn liberation_and_inter() -> PdfOptions {
    let mut fonts = FontSet::builder();
    fonts.add(font(LIBERATION)).unwrap();
    fonts.add(font(INTER)).unwrap();
    let mut options = PdfOptions::default();
    options.fonts = fonts.build();
    options.strict = true;
    options
}

/// A one-footnote body whose footnotes part has `separator` as its
/// separator paragraph, Word's continuation separator, and the note.
fn with_separator(separator: &str) -> Document {
    let body = para(&(text("Cites") + &superscript(r#"<w:footnoteReference w:id="1"/>"#)));
    let footnotes = format!(
        r#"<w:footnote w:type="separator" w:id="-1">{separator}</w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>{}"#,
        note("footnote", " The note.")
    );
    noted_with(&body, "", &footnotes, &separators("endnote"))
}

/// The separator paragraph's alignment places its rule, as it would a
/// 2-inch word: centred between the margins, or ending at the right one.
#[test]
fn an_aligned_separator_is_placed_by_its_alignment() {
    for (align, left) in [("left", 72.0), ("center", 234.0), ("right", 396.0)] {
        let separator = format!(
            r#"<w:p><w:pPr><w:jc w:val="{align}"/></w:pPr><w:r><w:separator/></w:r></w:p>"#
        );
        let (bytes, report) = render(&with_separator(&separator), &liberation_and_inter()).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let rules = rules(&Pdf::parse(&bytes).unwrap());
        assert_eq!(rules.len(), 1, "{align}: {rules:?}");
        assert!(near(rules[0].left, left, 0.01), "{align}: {rules:?}");
        assert!(near(rules[0].width, 144.0, 0.01), "{align}: {rules:?}");
    }
}

/// A right or centre tab aligns a separator by its rule's length.
#[test]
fn a_tab_aligns_the_separator_after_it() {
    for (align, pos, left) in [("right", 9360, 396.0), ("center", 4680, 234.0)] {
        let separator = format!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="{align}" w:pos="{pos}"/></w:tabs></w:pPr><w:r><w:tab/></w:r><w:r><w:separator/></w:r></w:p>"#
        );
        let (bytes, _) = render(&with_separator(&separator), &liberation_and_inter()).unwrap();
        let rules = rules(&Pdf::parse(&bytes).unwrap());
        assert_eq!(rules.len(), 1, "{align}: {rules:?}");
        assert!(near(rules[0].left, left, 0.01), "{align}: {rules:?}");
        assert!(near(rules[0].width, 144.0, 0.01), "{align}: {rules:?}");
    }
}

/// Text after a separator starts where its rule ends.
#[test]
fn text_after_a_separator_follows_its_rule() {
    let separator = para(&(text("Notes ") + &run("<w:separator/>") + &text("end")));
    let (bytes, _) = render(&with_separator(&separator), &liberation_and_inter()).unwrap();
    let pdf = Pdf::parse(&bytes).unwrap();
    let rule = rules(&pdf)[0];
    let drawn = &glyphs(&pdf)[0];
    let notes = drawn.iter().find(|g| g.text == "N").unwrap();
    let end = drawn
        .iter()
        .find(|g| g.text == "e" && g.x > rule.left)
        .unwrap();
    assert!(notes.x < rule.left, "{notes:?} {rule:?}");
    assert!(
        near(end.x, rule.left + rule.width, 0.01),
        "{end:?} {rule:?}"
    );
}

/// Word sets the rule on a 1/300-inch grid at its run's strikeout: 0.72 pt
/// in a face whose strikeout is near 0.07 em at 11 pt (Calibri in the
/// corpus, Inter here), 0.48 in Liberation Serif.
#[test]
fn the_rule_is_as_thick_as_its_run_s_strikeout_on_word_s_grid() {
    for (fonts, thickness) in [
        ("", 0.48),
        (r#"<w:rFonts w:ascii="Inter" w:hAnsi="Inter"/>"#, 0.72),
    ] {
        let separator = format!(r#"<w:p><w:r><w:rPr>{fonts}</w:rPr><w:separator/></w:r></w:p>"#);
        let (bytes, _) = render(&with_separator(&separator), &liberation_and_inter()).unwrap();
        let rules = rules(&Pdf::parse(&bytes).unwrap());
        assert!(
            near(rules[0].thickness, thickness, 0.001),
            "{fonts}: {rules:?}"
        );
    }
}

/// What layout cannot draw as Word does is reported, so strict refuses it:
/// a page field in a note, a reference to a note the document lacks or in
/// a header, a number format a numbered mark is not written in, and a continuation
/// notice with text (refused in either mode).
#[test]
fn notes_drawn_otherwise_are_reported() {
    let cites = |id: &str| {
        para(&(text("Cites") + &superscript(&format!(r#"<w:footnoteReference w:id="{id}"/>"#))))
    };
    let field = format!(
        r#"<w:footnote w:id="1">{}</w:footnote>"#,
        para(
            &(superscript("<w:footnoteRef/>")
                + r#"<w:fldSimple w:instr=" PAGE "><w:r><w:t>9</w:t></w:r></w:fldSimple>"#)
        )
    );
    let locked_field = field.replace("<w:fldSimple ", r#"<w:fldSimple w:fldLock="1" "#);
    let notice = format!(
        r#"<w:footnote w:type="continuationNotice" w:id="2">{}</w:footnote>"#,
        para(&text("Continued"))
    );
    let empty_notice = r#"<w:footnote w:type="continuationNotice" w:id="2"><w:p/></w:footnote>"#;
    let footnote = note("footnote", " The note.");
    let hebrew = r#"<w:footnotePr><w:numFmt w:val="hebrew1"/></w:footnotePr>"#;
    let roman = r#"<w:footnotePr><w:numFmt w:val="upperRoman"/></w:footnotePr>"#;
    let cases = [
        ("", cites("1"), field, Some("pdf_field_cached")),
        // Word keeps a locked page field's saved result in a note.
        ("", cites("1"), locked_field, None),
        (
            "",
            cites("7"),
            footnote.clone(),
            Some("pdf_note_reference_dropped"),
        ),
        (
            hebrew,
            cites("1"),
            footnote.clone(),
            Some("pdf_field_format_approximated"),
        ),
        (roman, cites("1"), footnote.clone(), None),
        (
            hebrew,
            para(&superscript(
                r#"<w:footnoteReference w:customMarkFollows="1" w:id="1"/><w:t>*</w:t>"#,
            )),
            footnote.clone(),
            None,
        ),
        (
            "",
            cites("1"),
            notice + &footnote,
            Some("pdf_footnote_layout_unsupported"),
        ),
        ("", cites("1"), empty_notice.to_string() + &footnote, None),
    ];
    for (section, body, notes, code) in cases {
        let footnotes = separators("footnote") + &notes;
        let document = noted_with(&body, section, &footnotes, &separators("endnote"));
        let report = docrs::pdf::preflight(&document).unwrap();
        let codes: Vec<&str> = report.warnings.iter().map(|w| w.code).collect();
        assert_eq!(codes, Vec::from_iter(code), "{notes}");
    }
}

/// Settings of compatibility `mode`, listing the separators when `listed`,
/// as Word's own files do.
fn settings(mode: u32, listed: bool) -> String {
    let list = if listed {
        r#"<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>"#
    } else {
        ""
    };
    format!(
        r#"{list}<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat>"#
    )
}

/// The documents of the Word checks in Word for Mac 16.115 (`03-separators`,
/// `04-separator-tab`, `05-footnote-parity`): Letter, 1 in margins, Arial
/// 11, single lines and no spacing.
fn word_check(mode: u32, body: &str, footnotes: &str, endnotes: &str, section: &str) -> Document {
    package(
        body,
        section,
        footnotes,
        endnotes,
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        &settings(mode, true),
    )
}

/// A part's two separators, each a paragraph of `properties` holding
/// `before` ahead of its rule.
fn ruled(kind: &str, properties: &str, before: &str) -> String {
    ruled_each(kind, [properties; 2], before)
}

/// [`ruled`], the separator's and the continuation separator's paragraphs
/// of their own `properties`.
fn ruled_each(kind: &str, properties: [&str; 2], before: &str) -> String {
    [("separator", -1), ("continuationSeparator", 0)]
        .into_iter()
        .zip(properties)
        .map(|((rule, id), properties)| {
            format!(
                r#"<w:{kind} w:type="{rule}" w:id="{id}"><w:p><w:pPr>{properties}</w:pPr>{before}<w:r><w:{rule}/></w:r></w:p></w:{kind}>"#
            )
        })
        .collect()
}

/// `element`, or the documents' spacing when it says none.
fn spacing(element: &str) -> &str {
    if element.is_empty() {
        r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#
    } else {
        element
    }
}

/// Note `id` of `count` one-line paragraphs.
fn lined(kind: &str, id: u32, count: usize) -> String {
    let lines: String = (1..=count)
        .map(|n| {
            let mark = if n == 1 {
                superscript(&format!("<w:{kind}Ref/>"))
            } else {
                String::new()
            };
            para(&(mark + &text(&format!(" {kind} line {n}"))))
        })
        .collect();
    format!(r#"<w:{kind} w:id="{id}">{lines}</w:{kind}>"#)
}

fn cites(kind: &str, ids: &[u32]) -> String {
    let marks: String = ids
        .iter()
        .map(|id| superscript(&format!(r#"<w:{kind}Reference w:id="{id}"/>"#)))
        .collect();
    para(&(text("cites a note") + &marks))
}

fn paragraphs(word: &str, count: usize) -> String {
    (1..=count)
        .map(|n| para(&text(&format!("{word} {n}"))))
        .collect()
}

struct Drawn {
    rules: Vec<Rule>,
    pages: Vec<Vec<(String, f64)>>,
}

impl Drawn {
    fn of(document: &Document) -> Drawn {
        let bytes = paint_for_tests(document, &FontSet::default(), &font(LIBERATION)).unwrap();
        let pdf = Pdf::parse(&bytes).unwrap();
        Drawn {
            rules: rules(&pdf),
            pages: glyphs(&pdf).iter().map(|page| lines(page)).collect(),
        }
    }

    /// The baselines of `page`'s lines holding `words`.
    fn baselines(&self, page: usize, words: &str) -> Vec<f64> {
        self.pages[page]
            .iter()
            .filter(|(text, _)| text.contains(words))
            .map(|(_, y)| *y)
            .collect()
    }

    /// The rules are on `expected`'s pages, at its tops.
    fn assert_rules(&self, expected: &[(usize, f64)], case: &str) {
        assert_eq!(self.rules.len(), expected.len(), "{case}: {:?}", self.rules);
        for (rule, &(page, top)) in self.rules.iter().zip(expected) {
            assert!(
                rule.page == page && near(rule.top, top, 0.25),
                "{case}: {rule:?} against page {page} at {top}"
            );
        }
    }
}

/// Rows 3c, 3d and 3f: where the separator paragraph's spacing puts the
/// rule. The footnote's after goes below it; the endnote's before counts
/// for nothing.
#[test]
fn a_separator_s_spacing_places_its_rule_as_in_word() {
    let cases = [
        ("", 689.52, 193.20, 208.80),
        (
            r#"<w:spacing w:before="480" w:after="240" w:line="240" w:lineRule="auto"/>"#,
            677.52,
            193.20,
            220.80,
        ),
        (
            r#"<w:spacing w:before="0" w:after="480" w:line="240" w:lineRule="auto"/>"#,
            665.52,
            193.20,
            232.80,
        ),
        (
            r#"<w:spacing w:before="480" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            689.52,
            193.20,
            208.80,
        ),
        (
            r#"<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="auto"/>"#,
            676.80,
            193.20,
            221.28,
        ),
        (
            r#"<w:spacing w:before="0" w:after="0" w:line="600" w:lineRule="exact"/>"#,
            685.92,
            206.88,
            226.08,
        ),
        (
            r#"<w:spacing w:before="0" w:after="0" w:line="600" w:lineRule="atLeast"/>"#,
            689.52,
            210.48,
            226.08,
        ),
        (
            r#"<w:spacing w:before="0" w:after="0" w:line="276" w:lineRule="auto"/>"#,
            687.60,
            193.20,
            210.72,
        ),
    ];
    let body = paragraphs("body", 4)
        + &cites("footnote", &[1])
        + &paragraphs("after", 2)
        + &cites("endnote", &[1, 2])
        + &para(&text("last body paragraph"));
    for (attributes, footnote, endnote, first) in cases {
        let properties = spacing(attributes);
        let drawn = Drawn::of(&word_check(
            15,
            &body,
            &(ruled("footnote", properties, "") + &lined("footnote", 1, 2)),
            &(ruled("endnote", properties, "") + &lined("endnote", 1, 2) + &lined("endnote", 2, 1)),
            "",
        ));
        drawn.assert_rules(&[(0, endnote), (0, footnote)], attributes);
        let line = drawn.baselines(0, "endnote line 1")[0];
        assert!(
            near(line, first, 0.25),
            "{attributes}: {line} against {first}"
        );
    }
}

/// A 150-line footnote cited after 20 paragraphs, 40 more following.
fn long_footnote(mode: u32, attributes: &str, before: &str, tabs: &str) -> Drawn {
    let properties = spacing(attributes).to_string() + tabs;
    let body = paragraphs("body", 20) + &cites("footnote", &[1]) + &paragraphs("after", 40);
    Drawn::of(&word_check(
        mode,
        &body,
        &(ruled("footnote", &properties, before) + &lined("footnote", 1, 150)),
        "",
        "",
    ))
}

/// Rows 3a and 3e: the continuation separator is the separator's 2 inches
/// in mode 15, the column's width below it, and the spacing counts.
#[test]
fn a_continuation_separator_is_drawn_and_counted_as_in_word() {
    let before = r#"<w:spacing w:before="480" w:after="0" w:line="240" w:lineRule="auto"/>"#;
    let after = r#"<w:spacing w:before="0" w:after="480" w:line="240" w:lineRule="auto"/>"#;
    let cases = [
        (15, "", [348.00, 82.32, 82.32, 449.04], 144.0, 50, 97.92),
        (14, "", [348.00, 82.32, 82.32, 449.04], 468.0, 50, 97.92),
        (
            15,
            before,
            [373.20, 107.52, 107.52, 373.20],
            144.0,
            48,
            123.12,
        ),
        (15, after, [349.20, 83.76, 83.76, 349.20], 144.0, 48, 123.12),
    ];
    for (mode, attributes, tops, width, count, first) in cases {
        let case = format!("mode {mode} {attributes}");
        let drawn = long_footnote(mode, attributes, "", "");
        drawn.assert_rules(&[0, 1, 2, 3].map(|page| (page, tops[page])), &case);
        assert!(near(drawn.rules[0].width, 144.0, 0.01), "{case}");
        for rule in &drawn.rules[1..] {
            assert!(
                near(rule.left, 72.0, 0.01) && near(rule.width, width, 0.01),
                "{case}: {rule:?}"
            );
        }
        let lines = drawn.baselines(1, "footnote line");
        assert_eq!(lines.len(), count, "{case}");
        assert!(near(lines[0], first, 0.25), "{case}: {}", lines[0]);
    }
}

/// `3e-orig`: in mode 15 Word spaces a listed continuation separator as the
/// footnote separator, whatever its own spacing.
#[test]
fn a_continuation_separator_takes_the_separator_s_spacing_as_in_word() {
    let before = r#"<w:spacing w:before="480" w:after="0" w:line="240" w:lineRule="auto"/>"#;
    let after = r#"<w:spacing w:before="0" w:after="480" w:line="240" w:lineRule="auto"/>"#;
    let plain = spacing("");
    let cases = [
        (
            [before, plain],
            [373.20, 107.52, 107.52, 373.20],
            48,
            123.12,
        ),
        ([after, plain], [349.20, 83.76, 83.76, 349.20], 48, 123.12),
        ([plain, before], [348.00, 82.32, 82.32, 449.04], 50, 97.92),
        ([plain, after], [348.00, 82.32, 82.32, 449.04], 50, 97.92),
    ];
    let body = paragraphs("body", 20) + &cites("footnote", &[1]) + &paragraphs("after", 40);
    for (properties, tops, count, first) in cases {
        let case = format!("{properties:?}");
        let footnotes = ruled_each("footnote", properties, "") + &lined("footnote", 1, 150);
        let drawn = Drawn::of(&word_check(15, &body, &footnotes, "", ""));
        drawn.assert_rules(&[0, 1, 2, 3].map(|page| (page, tops[page])), &case);
        let lines = drawn.baselines(1, "footnote line");
        assert_eq!(lines.len(), count, "{case}");
        assert!(near(lines[0], first, 0.25), "{case}: {}", lines[0]);
    }
}

/// A continuation separator spaced unlike the separator was not measured
/// elsewhere: it keeps its own spacing, and a page drawing it warns.
#[test]
fn a_continuation_separator_spaced_unlike_the_separator_warns_where_unmeasured() {
    let after = r#"<w:spacing w:before="0" w:after="480" w:line="240" w:lineRule="auto"/>"#;
    let double = r#"<w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="auto"/>"#;
    let plain = spacing("");
    let warned = ["a note separator's spacing"];
    let doubted = |kind: &str, mode, listed, properties, count| {
        let notes = ruled_each(kind, properties, "") + &lined(kind, 1, count);
        let (footnotes, endnotes) = if kind == "footnote" {
            (notes.as_str(), "")
        } else {
            ("", notes.as_str())
        };
        let body = paragraphs("body", 20) + &cites(kind, &[1]) + &paragraphs("after", 40);
        doubts(&spaced_by_default(
            (mode, listed, 0),
            &body,
            footnotes,
            endnotes,
        ))
    };
    assert!(doubted("footnote", 15, true, [after, plain], 150).is_empty());
    assert_eq!(doubted("footnote", 14, true, [after, plain], 150), warned);
    assert_eq!(doubted("footnote", 15, false, [after, plain], 150), warned);
    assert_eq!(doubted("footnote", 15, true, [plain, double], 150), warned);
    assert_eq!(doubted("endnote", 15, true, [after, plain], 150), warned);
    assert!(doubted("footnote", 15, false, [after, plain], 2).is_empty());
    assert!(doubted("endnote", 15, true, [after, plain], 2).is_empty());
}

/// Rows 4a and 4b: after a tab, mode 15 draws both separators where the
/// tab puts them; below it the continuation separator spans the column.
#[test]
fn a_continuation_separator_after_a_tab_is_drawn_as_in_word() {
    let tab =
        |kind: &str, at: u32| format!(r#"<w:tabs><w:tab w:val="{kind}" w:pos="{at}"/></w:tabs>"#);
    let cases = [
        (tab("right", 9360), 396.0),
        (tab("center", 4680), 234.0),
        (tab("left", 4680), 306.0),
    ];
    for (tabs, left) in cases {
        for mode in [15, 14] {
            let drawn = long_footnote(mode, "", "<w:r><w:tab/></w:r>", &tabs);
            let (first, continued) = (drawn.rules[0], drawn.rules[1]);
            assert!(
                near(first.left, left, 0.01) && near(first.width, 144.0, 0.01),
                "{tabs}: {first:?}"
            );
            let expected = if mode == 15 {
                (left, 144.0)
            } else {
                (72.0, 468.0)
            };
            assert!(
                near(continued.left, expected.0, 0.01) && near(continued.width, expected.1, 0.01),
                "mode {mode} {tabs}: {continued:?}"
            );
        }
    }
}

/// Row 3b: a page whose note goes on keeps room for the continuation
/// notice under it.
#[test]
fn a_note_going_on_leaves_room_for_the_continuation_notice() {
    let notice = |paragraph: &str| {
        format!(r#"<w:footnote w:type="continuationNotice" w:id="9">{paragraph}</w:footnote>"#)
    };
    let tall = r#"<w:p><w:pPr><w:spacing w:before="480" w:after="480"/><w:rPr><w:sz w:val="72"/></w:rPr></w:pPr></w:p>"#;
    let cases = [
        (String::new(), 29, 348.00),
        (notice("<w:p/>"), 28, 348.00),
        (notice(tall), 22, 347.04),
    ];
    let body = paragraphs("body", 20) + &cites("footnote", &[1]) + &paragraphs("after", 40);
    for (notice, count, top) in cases {
        let drawn = Drawn::of(&word_check(
            15,
            &body,
            &(ruled("footnote", spacing(""), "") + &notice + &lined("footnote", 1, 70)),
            "",
            "",
        ));
        assert_eq!(drawn.baselines(0, "footnote line").len(), count, "{notice}");
        assert!(near(drawn.rules[0].top, top, 0.25), "{:?}", drawn.rules[0]);
    }
}

/// Section one, ending on the line citing a `count`-line footnote, then a
/// section starting on `start`.
fn cited_at_a_section_end(count: usize, start: &str) -> Document {
    let size = r#"<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#;
    let last = format!(
        "<w:p><w:pPr><w:sectPr>{size}</w:sectPr></w:pPr>{}{}</w:p>",
        text("cites, ending section one"),
        superscript(r#"<w:footnoteReference w:id="1"/>"#)
    );
    word_check(
        15,
        &(paragraphs("body", 30) + &last + &para(&text("section two"))),
        &(ruled("footnote", spacing(""), "") + &lined("footnote", 1, count)),
        "",
        &format!(r#"<w:type w:val="{start}"/>"#),
    )
}

/// Rows 5b to 5d: a note needing two or more further pages is finished on
/// pages of its own; one page's rest goes on the page an odd start leaves
/// blank.
#[test]
fn a_note_going_on_at_a_section_s_end_is_finished_as_in_word() {
    for (count, start, pages) in [
        (40, "oddPage", 3),
        (100, "oddPage", 5),
        (100, "nextPage", 4),
    ] {
        let drawn = Drawn::of(&cited_at_a_section_end(count, start));
        let case = format!("{count} {start}");
        assert_eq!(drawn.pages.len(), pages, "{case}");
        assert_eq!(drawn.baselines(pages - 1, "section two").len(), 1, "{case}");
        let noted: usize = (0..pages)
            .map(|page| drawn.baselines(page, "footnote line").len())
            .sum();
        assert_eq!(noted, count, "{case}");
        assert!(drawn.baselines(1, "body").is_empty(), "{case}");
    }
}

/// The subjects a strict export of `document` refuses it for.
fn doubts(document: &Document) -> Vec<String> {
    let (_, report) = render(document, &liberation()).unwrap();
    report
        .warnings
        .iter()
        .filter(|w| w.code == "pdf_layout_feature_ignored")
        .map(|w| w.subject.to_string())
        .collect()
}

/// What Word was not measured on is drawn, and warned about.
#[test]
fn unmeasured_separator_placements_warn() {
    let spaced = r#"<w:spacing w:after="240"/>"#;
    let body = para(
        &(text("Cites")
            + &superscript(r#"<w:footnoteReference w:id="1"/>"#)
            + &superscript(r#"<w:endnoteReference w:id="1"/>"#)),
    );
    let direct = noted_with(
        &body,
        "",
        &(ruled("footnote", spaced, "") + &note("footnote", " Note.")),
        &(ruled("endnote", spaced, "") + &note("endnote", " Note.")),
    );
    let found = doubts(&direct);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0], "a note separator's spacing");
    assert!(doubts(&both_notes()).is_empty());

    // One page of a note going on into a section starting a new page.
    let last = format!(
        "<w:p><w:pPr><w:sectPr/></w:pPr>{}</w:p>",
        superscript(r#"<w:footnoteReference w:id="1"/>"#)
    );
    let next = noted(
        &(paragraphs("body", 30) + &last + &para(&text("section two"))),
        &lined("footnote", 1, 40),
        "",
    );
    // Below mode 15 the next section's text then shares the note's page.
    let expected = [
        "a footnote going on into the next section",
        "body text above a note going on",
    ];
    assert_eq!(doubts(&next), expected);
}

/// A mode-15 document of the `19-sepfollow` checks: Arial 11 with Word's
/// default spacing, which the bare separators and the notes inherit.
fn default_spaced(body: &str, footnotes: &str, endnotes: &str) -> Document {
    package(
        body,
        "",
        &(separators("footnote") + footnotes),
        &(separators("endnote") + endnotes),
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        &settings(15, true),
    )
}

/// `v15_foot`: both separators are full paragraphs with their spacing below
/// the rule, a split note keeps its last line's space after on the page, and
/// so does each body line under the note going on.
#[test]
fn a_listed_separator_s_inherited_spacing_counts_as_in_word() {
    let body = paragraphs("body", 20) + &cites("footnote", &[1]) + &paragraphs("after", 40);
    let drawn = Drawn::of(&default_spaced(&body, &lined("footnote", 1, 150), ""));
    let counts: Vec<usize> = (0..drawn.pages.len())
        .map(|page| drawn.baselines(page, "footnote line").len())
        .collect();
    assert_eq!(counts, [7, 28, 28, 28, 28, 28, 3, 0]);
    drawn.assert_rules(
        &[
            (0, 554.16),
            (1, 99.60),
            (2, 99.60),
            (3, 99.60),
            (4, 99.60),
            (5, 99.60),
            (6, 640.80),
        ],
        "v15_foot",
    );
    assert!(near(drawn.baselines(0, "footnote line")[0], 578.88, 0.25));
    assert!(near(drawn.baselines(1, "footnote line")[0], 124.08, 0.25));
    assert_eq!(drawn.baselines(6, "after").len(), 25);
}

/// `v15_end`: each further page of endnotes opens under a full-width
/// continuation separator and keeps its lines, moved down past the margin.
#[test]
fn endnotes_going_on_move_down_under_their_continuation_separator() {
    let body = paragraphs("body", 4) + &cites("endnote", &[1]) + &para(&text("last"));
    let drawn = Drawn::of(&default_spaced(&body, "", &lined("endnote", 1, 90)));
    drawn.assert_rules(
        &[(0, 209.28), (1, 79.44), (2, 79.44), (3, 79.44)],
        "v15_end",
    );
    for rule in &drawn.rules[1..] {
        assert!(
            near(rule.left, 72.0, 0.01) && near(rule.width, 468.0, 0.01),
            "{rule:?}"
        );
    }
    for (page, count, last) in [(1, 30, 731.76), (2, 30, 731.76), (3, 7, 233.76)] {
        let lines = drawn.baselines(page, "endnote line");
        assert_eq!(lines.len(), count, "page {page}");
        assert!(near(lines[0], 103.92, 0.25), "{}", lines[0]);
        assert!(near(lines[count - 1], last, 0.25), "{}", lines[count - 1]);
    }
}

/// A document in Liberation Serif of compatibility `mode`, its paragraphs
/// spaced `after` twentieths by default.
fn spaced_by_default(
    (mode, listed, after): (u32, bool, u32),
    body: &str,
    footnotes: &str,
    endnotes: &str,
) -> Document {
    package(
        body,
        "",
        footnotes,
        endnotes,
        &format!(
            r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="{after}"/></w:pPr></w:pPrDefault></w:docDefaults>"#
        ),
        &settings(mode, listed),
    )
}

/// `long_normal`, its probes and `v15_foot` unlisted: in mode 15, unlisted
/// separators with inherited spacing are measured; above a note going on,
/// none of the separator's spacing takes room.
#[test]
fn an_unlisted_separator_s_spacing_takes_no_room_above_a_note_going_on() {
    let tight = |kind: &str, content: &str| {
        format!(r#"<w:p><w:pPr><w:spacing w:after="0"/></w:pPr>{content}</w:p>"#)
            .replace("{kind}", kind)
    };
    let cite = |id: u32| superscript(&format!(r#"<w:footnoteReference w:id="{id}"/>"#));
    let note = |id: u32, count: usize| {
        let lines: String = (0..count)
            .map(|n| tight("footnote", &text(&format!("footnote {id} line {n}"))))
            .collect();
        format!(r#"<w:footnote w:id="{id}">{lines}</w:footnote>"#)
    };
    let drawn = |after: u32, body: &str, notes: &str| {
        let document = spaced_by_default(
            (15, false, after),
            body,
            &(separators("footnote") + notes),
            "",
        );
        let first = Drawn::of(&document).baselines(0, "footnote").len();
        (first, doubts(&document))
    };
    let body = tight("footnote", &(text("cites") + &cite(1)));
    let (plain, warnings) = drawn(0, &body, &note(1, 70));
    assert!(warnings.is_empty(), "{warnings:?}");
    let (spaced, warnings) = drawn(1200, &body, &note(1, 70));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(spaced, plain);

    // Nor after a note that fits whole.
    let body = tight("footnote", &(text("first") + &cite(1)))
        + &tight("footnote", &(text("second") + &cite(2)));
    let (_, warnings) = drawn(240, &body, &(note(1, 1) + &note(2, 70)));
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn a_footnote_going_on_below_mode_15_warns_of_what_was_not_measured() {
    let long = |footnotes: &str, after| {
        doubts(&spaced_by_default(
            (14, false, after),
            &cites("footnote", &[1]),
            &(footnotes.to_string() + &lined("footnote", 1, 70)),
            "",
        ))
    };
    let notice = r#"<w:footnote w:type="continuationNotice" w:id="9"><w:p/></w:footnote>"#;
    assert_eq!(
        long(&(separators("footnote") + notice), 0),
        ["a continuation notice's room"]
    );
    let indented = ruled("footnote", r#"<w:ind w:left="720"/>"#, "");
    assert_eq!(long(&indented, 0), ["an indented continuation separator"]);
    assert_eq!(
        long(&separators("footnote"), 160),
        ["a split note's paragraph spacing"]
    );
}

#[test]
fn unmeasured_endnotes_going_on_warn() {
    let endnotes = |listed, notes: &str, ids: &[u32]| {
        doubts(&spaced_by_default(
            (15, listed, 0),
            &cites("endnote", ids),
            "",
            &(separators("endnote") + notes),
        ))
    };
    let long = lined("endnote", 1, 90);
    assert!(endnotes(true, &long, &[1]).is_empty());
    assert_eq!(
        endnotes(false, &long, &[1]),
        ["an endnote continuation separator"]
    );
    let notice = r#"<w:endnote w:type="continuationNotice" w:id="9"><w:p/></w:endnote>"#;
    assert_eq!(
        endnotes(true, &(notice.to_string() + &long), &[1]),
        ["an endnote continuation notice"]
    );
    let second = r#"<w:endnote w:id="2"><w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Second.</w:t></w:r></w:p></w:endnote>"#;
    assert_eq!(
        endnotes(true, &(lined("endnote", 1, 2) + second), &[1, 2]),
        ["an endnote continuation separator"]
    );
}

/// A body line keeping its space after above a note going on was measured
/// in mode 15. Below it stays as before, and is reported where keeping the
/// space would have moved it.
#[test]
fn space_after_above_a_note_going_on_is_kept_only_where_measured() {
    let spaced =
        r#"<w:p><w:pPr><w:spacing w:after="720"/></w:pPr><w:r><w:t>after</w:t></w:r></w:p>"#;
    let drawn = |mode, listed| {
        let document = spaced_by_default(
            (mode, listed, 0),
            &(cites("footnote", &[1]) + &spaced.repeat(30)),
            &(separators("footnote") + &lined("footnote", 1, 70)),
            "",
        );
        let under_note = Drawn::of(&document).baselines(1, "after").len();
        (under_note, doubts(&document))
    };
    for listed in [true, false] {
        let (kept, warnings) = drawn(15, listed);
        assert!(warnings.is_empty(), "{warnings:?}");
        let (lines, warnings) = drawn(14, listed);
        assert_eq!(lines, kept + 1, "listed {listed}");
        let expected = if listed {
            "space after above footnotes"
        } else {
            "body text above a note going on"
        };
        assert_eq!(warnings, [expected]);
    }
}

/// Below mode 15, Word can fit one more body line than docrs above a note
/// going on under unlisted separators; pages without both are not reported.
#[test]
fn below_mode_15_body_text_above_a_note_going_on_warns() {
    let long = |mode, after: usize| {
        doubts(&spaced_by_default(
            (mode, false, 0),
            &(cites("footnote", &[1]) + &paragraphs("after", after)),
            &(separators("footnote") + &lined("footnote", 1, 70)),
            "",
        ))
    };
    assert_eq!(long(14, 60), ["body text above a note going on"]);
    assert!(long(14, 0).is_empty());
    assert!(long(15, 60).is_empty());
}

/// Below mode 15, listed plain separators were not measured with a line
/// whose space after does not fit above the notes.
#[test]
fn below_mode_15_space_after_above_listed_footnotes_warns() {
    let filled = |listed, after: u32| {
        let spaced = format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr><w:r><w:t>after</w:t></w:r></w:p>"#
        );
        let mut found: Vec<String> = Vec::new();
        // One of these page fills leaves less than the space after.
        for count in 20..60 {
            found.extend(doubts(&spaced_by_default(
                (14, listed, 0),
                &(cites("footnote", &[1]) + &paragraphs("body", count) + &spaced),
                &(separators("footnote") + &lined("footnote", 1, 2)),
                "",
            )));
        }
        found.dedup();
        found
    };
    assert_eq!(filled(true, 200), ["space after above footnotes"]);
    assert!(filled(true, 0).is_empty());
    assert!(filled(false, 200).is_empty());
}

#[test]
fn an_endnote_above_footnotes_warns() {
    let drawn = |mode, footnotes: &[u32]| {
        let body = cites("endnote", &[1])
            + &if footnotes.is_empty() {
                String::new()
            } else {
                cites("footnote", footnotes)
            };
        doubts(&spaced_by_default(
            (mode, false, 0),
            &body,
            &(separators("footnote") + &lined("footnote", 1, 2)),
            &(separators("endnote") + &lined("endnote", 1, 2)),
        ))
    };
    assert_eq!(drawn(15, &[1]), ["an endnote above footnotes"]);
    assert!(drawn(15, &[]).is_empty());
    assert!(drawn(14, &[1]).is_empty());
}

/// Note splits apply no widow control: report one it would have moved, and
/// below mode 15 a page the separator's line alone would take more of.
#[test]
fn an_unlisted_note_split_that_was_not_measured_warns() {
    let words = "word ".repeat(30);
    let note = |count: usize| {
        let paragraph = para(&text(&words));
        format!(
            r#"<w:footnote w:id="1">{}</w:footnote>"#,
            paragraph.repeat(count)
        )
    };
    let split = |mode, filler: usize| {
        doubts(&spaced_by_default(
            (mode, false, 0),
            &(paragraphs("body", filler) + &cites("footnote", &[1])),
            &(separators("footnote") + &note(40)),
            "",
        ))
    };
    // Two-line paragraphs: one of two neighbouring page heights splits one.
    let widowed = ["widow control in a split note"];
    assert!((0..2).any(|filler| split(15, filler) == widowed));

    // Below mode 15, a separator spaced more than a line leaves room the
    // line's height alone would fill with another note line.
    let tight = r#"<w:p><w:pPr><w:spacing w:after="0"/></w:pPr><w:r><w:t>line</w:t></w:r></w:p>"#;
    let long = |after| {
        doubts(&spaced_by_default(
            (14, false, after),
            &cites("footnote", &[1]),
            &(separators("footnote")
                + &format!(r#"<w:footnote w:id="1">{}</w:footnote>"#, tight.repeat(70))),
            "",
        ))
    };
    assert!(long(0).is_empty());
    assert_eq!(long(280), ["a note separator's spacing"]);
}

/// An unlisted separator setting its own spacing, zero included, was
/// measured only as the footnote separator in mode 15.
#[test]
fn an_unlisted_separator_s_own_spacing_warns_where_unmeasured() {
    let zero = r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#;
    let doubted = |kind: &str, mode, listed| {
        let notes = ruled(kind, zero, "") + &lined(kind, 1, 2);
        let (footnotes, endnotes) = if kind == "footnote" {
            (notes.as_str(), "")
        } else {
            ("", notes.as_str())
        };
        doubts(&spaced_by_default(
            (mode, listed, 160),
            &cites(kind, &[1]),
            footnotes,
            endnotes,
        ))
    };
    let warned = ["a note separator's spacing"];
    assert!(doubted("footnote", 15, false).is_empty());
    assert_eq!(doubted("footnote", 14, false), warned);
    assert_eq!(doubted("endnote", 15, false), warned);
    for kind in ["footnote", "endnote"] {
        assert!(doubted(kind, 15, true).is_empty());
    }
    // The continuation separator's, on a page that draws it.
    let continuation = separators("footnote").replace(
        "<w:p><w:r><w:continuationSeparator/>",
        &format!("<w:p><w:pPr>{zero}</w:pPr><w:r><w:continuationSeparator/>"),
    );
    let long = |separators: &str, count| {
        doubts(&spaced_by_default(
            (15, false, 0),
            &cites("footnote", &[1]),
            &(separators.to_string() + &lined("footnote", 1, count)),
            "",
        ))
    };
    assert!(long(&continuation, 2).is_empty());
    assert_eq!(long(&continuation, 70), warned);
    // The footnote separator's own multiple spacing, or its own spacing
    // with a note going on.
    let footnote = |properties: &str| {
        separators("footnote").replace(
            "<w:p><w:r><w:separator/>",
            &format!("<w:p><w:pPr>{properties}</w:pPr><w:r><w:separator/>"),
        )
    };
    let double = footnote(r#"<w:spacing w:after="0" w:line="480" w:lineRule="auto"/>"#);
    assert_eq!(long(&double, 2), warned);
    assert!(long(&footnote(zero), 2).is_empty());
    assert_eq!(long(&footnote(zero), 70), warned);
}
