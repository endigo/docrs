//! The font chain: which face draws each character, the fidelity each
//! source gives, symbols, licences, and what the report and refusals say.

#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
mod support;
#[allow(dead_code)]
#[path = "support/glyphs.rs"]
mod text;

use std::collections::BTreeSet;
use std::path::PathBuf;

use docrs::anchor::BlockTarget;
use docrs::clock::Timestamp;
use docrs::layout::{FontKind, FontSet, FontSetBuilder, LayoutTarget};
use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
use docrs::pdf::{
    PdfLimits, PdfOptions, PdfReport, render, render_unchecked_for_tests, used_fonts,
};
use docrs::{Document, Limits, Tolerance};
use reader::{Pdf, Value};
use text::{
    Glyph, assert_same_positions, built_in, expected, glyphs, page_fonts, qpdf_check, records_for,
};

const INTER: &str = "inter/Inter[opsz,wght].ttf";
const WORD: LayoutTarget = LayoutTarget::Word;
const PDF: LayoutTarget = LayoutTarget::Pdf {
    allow_unembedded: false,
};
const SERIF: &str = "liberation/LiberationSerif-Regular.ttf";
const SANS: &str = "liberation/LiberationSans-Regular.ttf";
const MONO: &str = "liberation/LiberationMono-Regular.ttf";
const SOURCE_SANS: &str = "source-sans/SourceSans3-Regular.otf";

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn font(path: &str) -> Vec<u8> {
    std::fs::read(fixtures().join("fonts").join(path)).unwrap()
}

/// The fonts at `files`, configured by `with`.
fn set(files: Vec<Vec<u8>>, with: impl FnOnce(&mut FontSetBuilder)) -> FontSet {
    let mut builder = FontSet::builder();
    for file in files {
        builder.add(file).unwrap();
    }
    with(&mut builder);
    builder.build()
}

fn fonts(paths: &[&str]) -> FontSet {
    set(paths.iter().map(|path| font(path)).collect(), |_| {})
}

/// `source` converted into the reference `reference`, at a fixed time.
fn convert(source: &str, format: InputFormat, reference: &str) -> Document {
    let path = fixtures().join("pdf/references").join(reference);
    let mut document = Document::open_path_with(&path, &Limits::default(), Tolerance::word())
        .unwrap()
        .0;
    let options = MarkdownOptions {
        now: Some(Timestamp::from_utc(2026, 11, 28, 9, 0, 0).unwrap()),
        ..MarkdownOptions::default()
    };
    insert_source_with(&mut document, source, format, &options, &FontSet::default()).unwrap();
    document
}

fn html(body: &str) -> Document {
    convert(body, InputFormat::Html, "inter.docx")
}

/// A paragraph of `text` in `family`.
fn para(family: &str, text: &str) -> String {
    format!(r#"<p><span style="font-family: '{family}'">{text}</span></p>"#)
}

fn options(fonts: &FontSet) -> PdfOptions {
    let mut options = PdfOptions::default();
    options.fonts = fonts.clone();
    options
}

/// The PDF, its report, and its glyphs, which are where layout placed them.
fn pdf(document: &Document, options: &PdfOptions) -> (Vec<u8>, PdfReport, Vec<Glyph>) {
    let (bytes, report) = render(document, options).unwrap();
    qpdf_check("chain.pdf", &bytes);
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
    let target = LayoutTarget::Pdf {
        allow_unembedded: options.allow_unembedded,
    };
    let laid_out = records_for(document, &options.fonts, target);
    assert_same_positions("pdf", &drawn, &expected(&laid_out));
    (bytes, report, drawn.concat())
}

fn codes(report: &PdfReport) -> Vec<(&'static str, usize)> {
    report.warnings.iter().map(|w| (w.code, w.count)).collect()
}

/// Each font entry as (requested, selected, source).
fn sources(report: &PdfReport) -> Vec<(String, Option<String>, &'static str)> {
    report
        .fonts
        .iter()
        .map(|f| {
            (
                f.requested_family.clone(),
                f.selected_family.clone(),
                f.source,
            )
        })
        .collect()
}

/// Each line's text and character origins, laid out for `target`.
fn breaks(document: &Document, fonts: &FontSet, target: LayoutTarget) -> Vec<(String, Vec<f64>)> {
    records_for(document, fonts, target)
        .0
        .into_iter()
        .map(|line| {
            let origins = line
                .runs
                .iter()
                .flat_map(|run| run.origins.clone())
                .collect();
            (line.text, origins)
        })
        .collect()
}

const PLAIN: &str = "The quarterly report covers revenue, costs and the outlook for the \
next two quarters, with each region's figures set against the plan agreed in January.\n\n\
Office moves start on the fifth of the month; every team receives a floor plan, a packing \
list and the date its desks will be ready, and questions go to the operations desk.\n";

#[test]
fn a_supplied_font_draws_its_family_with_no_warning() {
    let fonts = fonts(&[INTER]);
    let (_, report, _) = pdf(
        &html(&para("Inter", "Inter, as uploaded")),
        &options(&fonts),
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(sources(&report).contains(&("Inter".into(), Some("Inter".into()), "supplied")));
}

#[test]
fn a_metric_alias_breaks_lines_as_words_font_does() {
    let document = convert(PLAIN, InputFormat::Markdown, "times-new-roman.docx");
    let aliased = set(vec![font(SERIF)], |b| {
        b.metric_aliases();
    });
    assert_eq!(
        breaks(&document, &aliased, PDF),
        breaks(&document, &FontSet::default(), WORD)
    );
    let (_, report, _) = pdf(&document, &options(&aliased));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let alias = (
        "Times New Roman".to_string(),
        Some("Liberation Serif".to_string()),
        "alias",
    );
    assert!(sources(&report).contains(&alias), "{:?}", sources(&report));
    let mut redacted = report.clone();
    redacted.redact();
    assert_eq!(
        sources(&redacted),
        sources(&report),
        "bundled names are public"
    );
}

/// What the READMEs say of `--metric-aliases` and `--trusted`.
#[test]
fn times_is_a_metric_alias_and_trusted_output_stays_capped() {
    let aliased = set(vec![font(SERIF)], |b| {
        b.metric_aliases();
    });
    let (_, report, _) = pdf(&html(&para("Times", "Times")), &options(&aliased));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let alias = ("Times".into(), Some("Liberation Serif".into()), "alias");
    assert!(sources(&report).contains(&alias), "{:?}", sources(&report));
    assert_eq!(PdfLimits::trusted().max_output_bytes, 4 << 30);
}

#[test]
fn a_tested_pair_declared_as_an_alias_is_silent_but_where_it_differs_from_words_font() {
    let declared = set(vec![font(SERIF)], |b| {
        b.alias("Times New Roman", "Liberation Serif");
    });
    let document = convert(PLAIN, InputFormat::Markdown, "times-new-roman.docx");
    let (_, report, _) = pdf(&document, &options(&declared));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let mut strict = options(&declared);
    strict.strict = true;
    render(&document, &strict).unwrap();
    // Word's Times New Roman draws U+2010 HYPHEN wider than Liberation
    // Serif does: each one drawn through the alias is reported.
    let hyphens = "Co\u{2010}operation and re\u{2010}entry.\n";
    let document = convert(hyphens, InputFormat::Markdown, "times-new-roman.docx");
    for aliased in [
        declared,
        set(vec![font(SERIF)], |b| {
            b.metric_aliases();
        }),
    ] {
        let (_, report, _) = pdf(&document, &options(&aliased));
        assert_eq!(codes(&report), [("pdf_font_substituted", 2)]);
        assert!(
            report.warnings[0]
                .message
                .contains("Times New Roman Regular (drawn in Liberation Serif, whose U+2010 is another width than Word's)"),
            "{}",
            report.warnings[0].message
        );
    }
}

#[test]
fn the_aptos_of_a_package_with_no_styles_part_is_refused_or_falls_back_as_sans() {
    use support::{ROOT_RELS, RawMember, build_zip};
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let body = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>plain</w:t></w:r></w:p></w:body></w:document>"#;
    let members = [
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", body.as_bytes()),
    ];
    let document = Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap();
    let refused = render(&document, &options(&fonts(&[INTER]))).unwrap_err();
    assert_eq!(refused.reason(), "pdf_font_program_missing");
    assert!(refused.to_string().contains("Aptos Regular"), "{refused}");
    let sans = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let (_, report, _) = pdf(&document, &options(&sans));
    assert!(sources(&report).contains(&("Aptos".into(), Some("Inter".into()), "fallback")));
}

#[test]
fn a_declared_fallback_draws_a_missing_family_and_says_so() {
    let document = html(&para("Calibri", "Calibri was never uploaded"));
    let refused = render(&document, &options(&fonts(&[INTER]))).unwrap_err();
    assert_eq!(refused.reason(), "pdf_font_program_missing");
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let words = breaks(&document, &FontSet::default(), WORD);
    assert_eq!(
        breaks(&document, &fallback, WORD),
        words,
        "Word's pages keep Calibri's metrics"
    );
    assert_ne!(breaks(&document, &fallback, PDF), words);
    let (_, report, _) = pdf(&document, &options(&fallback));
    assert_eq!(codes(&report), [("pdf_font_substituted", 26)]);
    let message = &report.warnings[0].message;
    assert!(
        message.contains("Calibri Regular (drawn in Inter)"),
        "{message}"
    );
    assert!(sources(&report).contains(&("Calibri".into(), Some("Inter".into()), "fallback")));
    let mut strict = options(&fallback);
    strict.strict = true;
    assert_eq!(
        render(&document, &strict).unwrap_err().reason(),
        "pdf_not_faithful"
    );
    let mut redacted = report.clone();
    redacted.redact();
    assert_eq!(
        redacted
            .fonts
            .iter()
            .find(|f| f.source == "fallback")
            .unwrap()
            .selected_family
            .as_deref(),
        Some("redacted")
    );
}

#[test]
fn the_refusal_names_every_missing_face() {
    let document = html(&format!(
        "{}<p><span style=\"font-family: 'Calibri'\"><strong>bold</strong></span></p>{}",
        para("Calibri", "regular"),
        para("Brand Serif", "<em>italic</em>")
    ));
    let error = render(&document, &options(&fonts(&[INTER]))).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
    let missing: BTreeSet<(String, bool, bool)> = error
        .details()
        .unwrap()
        .missing_fonts
        .iter()
        .map(|f| (f.family.clone(), f.bold, f.italic))
        .collect();
    let expected = BTreeSet::from([
        ("Brand Serif".to_string(), false, true),
        ("Calibri".to_string(), false, false),
        ("Calibri".to_string(), true, false),
    ]);
    assert_eq!(missing, expected);
    for name in ["Brand Serif Italic", "Calibri Regular", "Calibri Bold"] {
        assert!(error.message().contains(name), "{}", error.message());
    }
}

#[test]
fn a_character_its_face_lacks_is_measured_and_drawn_by_the_next_face() {
    let document = html(&format!(
        "{}{}",
        para("Liberation Serif", "Plain line"),
        para("Liberation Serif", "Command \u{2318} line")
    ));
    let without = fonts(&[SERIF, INTER]);
    let error = render(&document, &options(&without)).unwrap_err();
    assert_eq!(error.reason(), "pdf_glyph_missing");
    assert!(
        error.message().contains("U+2318 (Liberation Serif)"),
        "{}",
        error.message()
    );
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let (lines, _) = records_for(&document, &fallback, PDF);
    let (plain, command) = (&lines[0], &lines[1]);
    let face = |path: &str| docrs::layout::Face::parse_file(&font(path)).remove(0);
    let (serif, sans) = (face(SERIF), face(INTER));
    let descent = |f: &docrs::layout::Face| f.line_height() - f.ascent();
    let mixed = serif.ascent().max(sans.ascent()) + descent(&serif).max(descent(&sans));
    let ratio = command.height / plain.height;
    assert!(
        (ratio - mixed / serif.line_height()).abs() < 1e-6,
        "{} → {}: {ratio}",
        plain.height,
        command.height
    );
    let (_, report, drawn) = pdf(&document, &options(&fallback));
    assert_eq!(codes(&report), [("pdf_glyph_missing", 1)]);
    assert!(
        report.warnings[0]
            .message
            .contains("U+2318 (Liberation Serif, drawn in Inter)")
    );
    let command = drawn.iter().find(|g| g.text == "\u{2318}").unwrap();
    let letter = drawn.iter().find(|g| g.text == "C").unwrap();
    assert_ne!(command.font, letter.font);
}

#[test]
fn a_common_symbol_its_face_lacks_is_measured_in_words_cascade_and_drawn_by_the_built_in_font() {
    let document = html(&format!(
        "{}{}",
        para("Liberation Serif", "Plain line"),
        para("Liberation Serif", "Done \u{2714} \u{2605} \u{21D2} line")
    ));
    let serif = fonts(&[SERIF]);
    let (lines, _) = records_for(&document, &serif, PDF);
    // Segoe UI Symbol's and the emoji font's lines are taller.
    assert!(lines[1].height > lines[0].height + 1.0);
    let mut strict = options(&serif);
    strict.strict = true;
    let (_, report, drawn) = pdf(&document, &strict);
    assert_eq!(codes(&report), []);
    let at = |text: &str| drawn.iter().position(|g| g.text == text).unwrap();
    let advance = |symbol| drawn[at(symbol) + 1].x - drawn[at(symbol)].x;
    // Word for Mac's faces: the emoji font, Segoe UI Symbol, Cambria Math.
    let size = 11.0;
    for (symbol, ems, face) in [
        ("\u{2714}", 1.0, "Apple Color Emoji"),
        ("\u{2605}", 1706.0 / 2048.0, "Segoe UI Symbol"),
        ("\u{21D2}", 1773.0 / 2048.0, "Cambria Math"),
    ] {
        assert!(built_in(&drawn[at(symbol)].font), "{symbol}");
        assert!((advance(symbol) - ems * size).abs() < 1e-3, "{symbol}");
        assert!(sources(&report).contains(&(
            "Liberation Serif".into(),
            Some(face.into()),
            "symbols"
        )));
    }
}

#[test]
fn contents_numbers_measure_a_symbol_the_bundled_family_lacks_in_words_cascade() {
    let document = html(&format!(
        "{}{}",
        para("Cambria", "Plain line"),
        para("Cambria", "Key \u{25CF} risk \u{25AA} low")
    ));
    let (lines, _) = records_for(&document, &FontSet::default(), WORD);
    // The emoji font's line is taller.
    assert!(lines[1].height > lines[0].height);
    let (text, origins) = &breaks(&document, &FontSet::default(), WORD)[1];
    let advance = |symbol| {
        let at = text.chars().position(|ch| ch == symbol).unwrap();
        origins[at + 1] - origins[at]
    };
    // Times New Roman's ●, the emoji font's ▪ (Word for Mac).
    assert!((advance('\u{25CF}') - 1237.0 / 2048.0 * 11.0).abs() < 1e-3);
    assert!((advance('\u{25AA}') - 11.0).abs() < 1e-3);
}

#[test]
fn a_supplied_face_of_words_cascade_draws_the_common_symbols_a_face_lacks() {
    let document = html(&para("Liberation Serif", "So \u{21D2} line"));
    let symbols = set(
        vec![font(SERIF), renamed(font(SOURCE_SANS), "Cambria Math")],
        |_| {},
    );
    let mut strict = options(&symbols);
    strict.strict = true;
    let (_, report, drawn) = pdf(&document, &strict);
    assert_eq!(codes(&report), []);
    let implies = drawn.iter().find(|g| g.text == "\u{21D2}").unwrap();
    assert!(!built_in(&implies.font));
    assert!(sources(&report).contains(&(
        "Liberation Serif".into(),
        Some("Cambria Math".into()),
        "symbols"
    )));
}

#[test]
fn a_supplied_cascade_face_of_colour_bitmaps_leaves_the_symbol_to_the_built_in_font() {
    let document = html(&para("Liberation Serif", "So \u{21D2} line"));
    let emoji = renamed(font(SOURCE_SANS), "Apple Color Emoji");
    let render = |emoji: Vec<u8>| {
        let mut strict = options(&set(vec![font(SERIF), emoji], |_| {}));
        strict.strict = true;
        let (_, report, drawn) = pdf(&document, &strict);
        assert_eq!(codes(&report), []);
        let implies = drawn.iter().find(|g| g.text == "\u{21D2}").unwrap();
        let (_, selected, _) = sources(&report)
            .into_iter()
            .find(|(_, _, source)| *source == "symbols")
            .unwrap();
        (built_in(&implies.font), selected.unwrap())
    };
    assert_eq!(render(emoji.clone()), (false, "Apple Color Emoji".into()));
    // Word for Mac's emoji font lacks ⇒; Cambria Math has it.
    assert_eq!(
        render(retagged(emoji, b"GPOS", b"sbix")),
        (true, "Cambria Math".into())
    );
}

#[test]
fn a_declared_fallback_draws_a_common_symbol_only_after_words_cascade() {
    let document = html(&para("Liberation Serif", "So \u{21D2} \u{2318} line"));
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Serif, "Inter");
    });
    let (_, report, drawn) = pdf(&document, &options(&fallback));
    let implies = drawn.iter().find(|g| g.text == "\u{21D2}").unwrap();
    let command = drawn.iter().find(|g| g.text == "\u{2318}").unwrap();
    assert!(built_in(&implies.font));
    assert!(!built_in(&command.font));
    assert_eq!(codes(&report), [("pdf_glyph_missing", 1)]);
    assert!(report.warnings[0].message.contains("U+2318"));
}

/// `font` with its table `from` renamed `to`.
fn retagged(mut font: Vec<u8>, from: &[u8; 4], to: &[u8; 4]) -> Vec<u8> {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let record = (0..tables)
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == from)
        .unwrap();
    font[record..record + 4].copy_from_slice(to);
    font
}

/// `font` with its OS/2 `fsType` set to `fs_type`.
fn with_fs_type(font: &[u8], fs_type: u16) -> Vec<u8> {
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let os2 = (0..be(4, 2))
        .map(|index| 12 + 16 * index)
        .find(|record| &font[*record..record + 4] == b"OS/2")
        .map(|record| be(record + 8, 4))
        .unwrap();
    assert!(be(os2, 2) >= 2, "fsType bits 8 and 9 need OS/2 version 2");
    let mut out = font.to_vec();
    out[os2 + 8..os2 + 10].copy_from_slice(&fs_type.to_be_bytes());
    out
}

/// `font` claiming the Japanese code page (`OS/2` `ulCodePageRange1` bit 17).
fn japanese(mut font: Vec<u8>) -> Vec<u8> {
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let os2 = (0..be(4, 2))
        .map(|index| 12 + 16 * index)
        .find(|record| &font[*record..record + 4] == b"OS/2")
        .map(|record| be(record + 8, 4))
        .unwrap();
    assert!(be(os2, 2) >= 1, "code page ranges need OS/2 version 1");
    font[os2 + 79] |= 0x02;
    font
}

#[test]
fn a_font_claiming_an_east_asian_code_page_takes_words_line_under_strict() {
    let document = html(&para("Song", "Total<br>Total<br>Total"));
    let pitch = |song: Vec<u8>| {
        let fonts = set(vec![font(INTER), song], |_| {});
        let mut options = options(&fonts);
        options.strict = true;
        let (_, report, glyphs) = pdf(&document, &options);
        assert_eq!(codes(&report), []);
        glyphs[5].y - glyphs[0].y
    };
    let latin = renamed(font(SERIF), "Song");
    let ratio = pitch(japanese(latin.clone())) / pitch(latin.clone());
    let face = docrs::layout::Face::parse_file(&latin).remove(0);
    let with_gap = face.line_height();
    // Liberation Serif: ascender 1825, descender 443, line gap 87.
    let expected = 1.3 * (with_gap - 87.0 / 2048.0) / with_gap;
    assert!((ratio - expected).abs() < 1e-3, "{ratio} {expected}");
}

/// `font` (TrueType) whose `cmap` also maps U+4E00, to glyph 1.
fn with_han(font: &[u8]) -> Vec<u8> {
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let segments: [(u16, u16, u16); 3] = [
        (0x20, 0x7E, 3_u16.wrapping_sub(0x20)),
        (0x4E00, 0x4E00, 1_u16.wrapping_sub(0x4E00)),
        (0xFFFF, 0xFFFF, 1),
    ];
    let count = segments.len() as u16;
    let mut words = vec![0, 1, 3, 1, 0, 12, 4, 16 + 8 * count, 0, 2 * count, 0, 0, 0];
    words.extend(segments.map(|(_, end, _)| end));
    words.push(0);
    words.extend(segments.map(|(start, ..)| start));
    words.extend(segments.map(|(.., delta)| delta));
    words.extend([0; 3]);
    let cmap: Vec<u8> = words.into_iter().flat_map(u16::to_be_bytes).collect();
    let record = (0..be(4, 2))
        .map(|index| 12 + 16 * index)
        .find(|record| &font[*record..record + 4] == b"cmap")
        .unwrap();
    let mut out = font.to_vec();
    out.resize(out.len().next_multiple_of(4), 0);
    let at = out.len() as u32;
    out[record + 8..record + 12].copy_from_slice(&at.to_be_bytes());
    out[record + 12..record + 16].copy_from_slice(&(cmap.len() as u32).to_be_bytes());
    out.extend(cmap);
    out
}

#[test]
fn an_east_asian_font_claiming_no_code_page_refuses_strict() {
    let fonts = set(vec![with_han(&renamed(font(SERIF), "Song"))], |_| {});
    let document = html(&para("Song", "Total"));
    let mut options = options(&fonts);
    let (_, report, _) = pdf(&document, &options);
    assert_eq!(codes(&report), [("pdf_layout_feature_ignored", 1)]);
    assert!(report.warnings[0].message.contains("Song"));
    options.strict = true;
    assert!(render(&document, &options).is_err());
}

/// `font` with its subfamily (name id 2) renamed Bold.
fn as_bold(font: &[u8]) -> Vec<u8> {
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let name = (0..be(4, 2))
        .map(|index| 12 + 16 * index)
        .find(|record| &font[*record..record + 4] == b"name")
        .map(|record| be(record + 8, 4))
        .unwrap();
    let strings = name + be(name + 4, 2);
    let mut out = font.to_vec();
    for record in (0..be(name + 2, 2)).map(|index| name + 6 + 12 * index) {
        if be(record + 6, 2) != 2 {
            continue;
        }
        let text: Vec<u8> = if be(record, 2) == 1 {
            b"Bold".to_vec()
        } else {
            "Bold".encode_utf16().flat_map(u16::to_be_bytes).collect()
        };
        let at = strings + be(record + 10, 2);
        out[at..at + text.len()].copy_from_slice(&text);
        out[record + 8..record + 10].copy_from_slice(&(text.len() as u16).to_be_bytes());
    }
    out
}

#[test]
fn a_style_whose_licence_forbids_embedding_is_drawn_from_another_and_says_so() {
    let bold = with_fs_type(&as_bold(&font(SERIF)), 0x0002);
    let fonts = set(vec![font(SERIF), bold], |_| {});
    assert!(fonts.faces().iter().any(|f| f.bold && !f.embeddable));
    let document = html(&para("Liberation Serif", "Plain and <strong>bold</strong>"));
    let (_, report, _) = pdf(&document, &options(&fonts));
    assert_eq!(codes(&report), [("pdf_font_substituted", 4)]);
    let message = &report.warnings[0].message;
    let named = "Liberation Serif Bold (its licence forbids embedding; drawn from Regular)";
    assert!(message.contains(named), "{message}");
}

fn serif_paragraph() -> Document {
    html(&para(
        "Liberation Serif",
        "Licensed text, measured as uploaded",
    ))
}

#[test]
fn a_font_whose_licence_forbids_embedding_is_missing_for_a_pdf() {
    let document = serif_paragraph();
    for fs_type in [0x0002, 0x0200] {
        let restricted = with_fs_type(&font(SERIF), fs_type);
        let alone = set(vec![restricted.clone()], |_| {});
        let error = render(&document, &options(&alone)).unwrap_err();
        assert_eq!(error.reason(), "pdf_font_program_missing");
        assert!(error.message().contains("licence"), "{}", error.message());
        let fallback = set(vec![restricted, font(INTER)], |b| {
            b.fallback(FontKind::Serif, "Inter");
        });
        let serif = fonts(&[SERIF]);
        assert_eq!(
            breaks(&document, &fallback, WORD),
            breaks(&document, &serif, WORD),
            "Word's pages measure with the font itself"
        );
        assert_ne!(
            breaks(&document, &fallback, PDF),
            breaks(&document, &serif, PDF),
            "the face that draws measures"
        );
        let (bytes, report, drawn) = pdf(&document, &options(&fallback));
        assert_eq!(
            codes(&report),
            [("pdf_font_substituted", drawn.len())],
            "{fs_type:#06x}"
        );
        let message = &report.warnings[0].message;
        let named = "Liberation Serif Regular (its licence forbids embedding; drawn in Inter)";
        assert!(message.contains(named), "{message}");
        assert!(!String::from_utf8_lossy(&bytes).contains("LiberationSerif"));
    }
}

#[test]
fn a_font_list_whose_licence_forbids_embedding_says_so() {
    let name = "Brand-SemiBold;Calibri";
    let document = runs(&[(name, "<w:t>Licensed text</w:t>")]);
    let file = with_fs_type(&renamed(font(SERIF), name), 0x0002);
    let restricted = set(vec![file], |_| {});
    let error = render(&document, &options(&restricted)).unwrap_err();
    assert!(error.message().contains("licence"), "{}", error.message());
}

#[test]
fn allow_unembedded_references_a_font_by_name_with_layouts_widths() {
    let document = serif_paragraph();
    let restricted = set(vec![with_fs_type(&font(SERIF), 0x0002)], |_| {});
    let mut options = options(&restricted);
    options.allow_unembedded = true;
    let (bytes, report, drawn) = pdf(&document, &options);
    assert_eq!(codes(&report), [("pdf_font_not_embedded", drawn.len())]);
    let pdf = Pdf::parse(&bytes).unwrap();
    let page = pdf.pages().unwrap()[0];
    let fonts = page_fonts(&pdf, page);
    let named = &fonts[&drawn[0].font];
    assert_eq!(named.subtype, "TrueType");
    assert!(String::from_utf8_lossy(&bytes).contains("/BaseFont /LiberationSerif"));
    assert!(!String::from_utf8_lossy(&bytes).contains("/FontFile"));
    let font = pdf
        .resolve(
            pdf.get(
                pdf.resolve(pdf.page_attr(page, "Resources").unwrap())
                    .dict()
                    .unwrap(),
                "Font",
            ),
        )
        .dict()
        .unwrap();
    let font = pdf.resolve(&font[&drawn[0].font]).dict().unwrap();
    let descriptor = pdf.get(font, "FontDescriptor").dict().unwrap();
    let number = |key: &str| pdf.get(descriptor, key).number().unwrap();
    let Value::Array(bbox) = pdf.get(descriptor, "FontBBox") else {
        panic!("no FontBBox");
    };
    // Liberation Serif's own head bbox and hhea ascent, in thousandths.
    assert!(bbox[0].number().unwrap() < 0.0, "{bbox:?}");
    assert_eq!((number("Ascent"), number("ItalicAngle")), (891.0, 0.0));
    let missing = html(&para("Calibri", "Calibri by name"));
    let (_, report, _) = self::pdf(&missing, &options);
    assert!(sources(&report).contains(&("Calibri".into(), Some("Calibri".into()), "not_embedded")));
}

#[test]
fn a_font_that_forbids_subsetting_is_embedded_whole() {
    let whole = with_fs_type(&font(SERIF), 0x0100);
    let fonts = set(vec![whole.clone()], |_| {});
    let (bytes, report, _) = pdf(&serif_paragraph(), &options(&fonts));
    assert!(report.warnings.is_empty());
    let pdf = Pdf::parse(&bytes).unwrap();
    let page = pdf.pages().unwrap()[0];
    let resources = pdf
        .resolve(pdf.page_attr(page, "Resources").unwrap())
        .dict()
        .unwrap();
    let fonts = pdf.get(resources, "Font").dict().unwrap();
    let type0 = pdf.resolve(fonts.values().next().unwrap()).dict().unwrap();
    let Value::Array(descendants) = pdf.get(type0, "DescendantFonts") else {
        panic!("no descendants");
    };
    let cid_font = pdf.resolve(&descendants[0]).dict().unwrap();
    let descriptor = pdf.get(cid_font, "FontDescriptor").dict().unwrap();
    let file = pdf.get(descriptor, "FontFile2").dict().unwrap();
    assert_eq!(pdf.get(file, "Length1").number(), Some(whole.len() as f64));
    let Value::Name(base_font) = pdf.get(cid_font, "BaseFont") else {
        panic!("no BaseFont");
    };
    assert!(!base_font.contains('+'), "{base_font}");
}

#[test]
fn a_style_the_family_has_but_nobody_supplied_is_substituted() {
    let document = html(&para("Arial", "Arial <strong>bold</strong>"));
    let aliased = set(vec![font(SANS)], |b| {
        b.metric_aliases();
    });
    let (_, report, _) = pdf(&document, &options(&aliased));
    assert_eq!(codes(&report), [("pdf_font_substituted", 4)]);
    assert!(
        report.warnings[0]
            .message
            .contains("Arial Bold (drawn from Regular)")
    );
    let bold = report.fonts.iter().find(|f| f.bold).unwrap();
    assert!(bold.synthesized && bold.source == "alias");
    let unknown = html(&para(
        "Source Sans 3",
        "<strong>Bold</strong> Word cannot know",
    ));
    let (_, report, _) = pdf(&unknown, &options(&fonts(&[SOURCE_SANS])));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(report.fonts.iter().any(|f| f.bold && f.synthesized));
}

const LISTS: &str = "- first\n- second\n- third\n\n- [ ] open task\n- [x] done task\n";

/// The converter's lists, the second and third items moved to levels 1
/// and 2 of the library's bullet list (Courier New `o`, Wingdings ▪).
fn lists() -> Document {
    let mut document = convert(LISTS, InputFormat::Markdown, "inter.docx");
    let bullets = document.ensure_bullet_definition().unwrap();
    for (text, level) in [("second", 1), ("third", 2)] {
        document
            .apply_numbering(BlockTarget::Text(text), bullets, level)
            .unwrap();
    }
    document
}

#[test]
fn bulleted_and_task_lists_draw_their_symbols_with_no_warning_under_strict() {
    let document = lists();
    let mut strict = options(&fonts(&[INTER]));
    strict.strict = true;
    let (bytes, report, drawn) = pdf(&document, &strict);
    assert!(report.warnings.is_empty());
    let symbols: Vec<&str> = drawn
        .iter()
        .filter(|g| built_in(&g.font))
        .map(|g| g.text.as_str())
        .collect();
    assert_eq!(
        symbols,
        [
            "\u{2022}", "o", "\u{25AA}", "\u{2022}", "\u{2610}", "\u{2022}", "\u{2612}"
        ]
    );
    for family in ["Symbol", "Courier New", "Wingdings", "MS Gothic"] {
        assert!(
            sources(&report).contains(&(family.into(), None, "symbols")),
            "{family}: {:?}",
            sources(&report)
        );
    }
    assert!(bytes.windows(6).any(|w| w == b"/Type3"));
    let used = used_fonts(&document).unwrap();
    let optional: Vec<(&str, bool)> = used
        .iter()
        .map(|u| (u.family.as_str(), u.optional))
        .collect();
    assert_eq!(
        optional,
        [
            ("Symbol", true),
            ("Inter", false),
            ("Courier New", true),
            ("Wingdings", true),
            ("MS Gothic", true)
        ]
    );
    assert!(used.iter().all(|u| !u.embedded));
}

fn nested_list() -> Document {
    let mut document = Document::default();
    let source = "- 1\n  - 2\n    - 3\n      - 4\n        - 5\n          - 6\n";
    let options = MarkdownOptions {
        now: Some(Timestamp::from_utc(2026, 11, 28, 9, 0, 0).unwrap()),
        ..MarkdownOptions::default()
    };
    insert_source_with(
        &mut document,
        source,
        InputFormat::Markdown,
        &options,
        &FontSet::default(),
    )
    .unwrap();
    document
}

fn drawn_bullets(drawn: &[Glyph]) -> Vec<(&str, bool)> {
    drawn
        .iter()
        .filter(|g| !g.text.chars().all(|c| c.is_ascii_digit()))
        .map(|g| (g.text.as_str(), built_in(&g.font)))
        .collect()
}

#[test]
fn nested_bullets_draw_with_the_built_in_font_when_their_fonts_are_missing() {
    let cambria = set(vec![renamed(font(SERIF), "Cambria")], |_| {});
    let mut strict = options(&cambria);
    strict.strict = true;
    let (_, report, drawn) = pdf(&nested_list(), &strict);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let built = |text| (text, true);
    assert_eq!(
        drawn_bullets(&drawn),
        [
            "\u{2022}", "\u{25E6}", "\u{25AA}", "\u{25E6}", "\u{25AA}", "\u{25E6}"
        ]
        .map(built)
    );
    for family in ["Symbol", "Courier New", "Wingdings"] {
        assert!(sources(&report).contains(&(family.into(), None, "symbols")));
    }
}

#[test]
fn a_supplied_courier_new_draws_its_own_white_bullet() {
    let supplied = set(
        vec![
            renamed(font(SERIF), "Cambria"),
            renamed(font(MONO), "Courier New"),
        ],
        |_| {},
    );
    let (_, report, drawn) = pdf(&nested_list(), &options(&supplied));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let white: Vec<(&str, bool)> = drawn_bullets(&drawn)
        .into_iter()
        .filter(|(text, _)| *text == "\u{25E6}")
        .collect();
    assert_eq!(white, [("\u{25E6}", false); 3]);
}

/// A document of `body`'s runs, each `(rFonts, content)`.
fn runs(runs: &[(&str, &str)]) -> Document {
    let body: String = runs
        .iter()
        .map(|(font, content)| {
            format!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/></w:rPr>{content}</w:r>"#
            )
        })
        .collect();
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>{body}</w:p></w:body></w:document>"#
    );
    Document::open_bytes(&support::minimal_package_with(&xml), &Limits::default()).unwrap()
}

#[test]
fn other_symbols_warn_and_extract_as_what_they_stand_for() {
    let document = runs(&[
        ("Inter", r#"<w:t xml:space="preserve">Fly </w:t>"#),
        ("Inter", r#"<w:sym w:font="Wingdings" w:char="F051"/>"#),
        ("Symbol", "<w:t>p</w:t>"),
        ("Inter", r#"<w:sym w:font="Symbol" w:char="F0B7"/>"#),
    ]);
    assert!(
        docrs::pdf::preflight(&document)
            .unwrap()
            .warnings
            .is_empty()
    );
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Serif, "Inter");
    });
    let (_, report, drawn) = pdf(&document, &options(&fallback));
    assert_eq!(codes(&report), [("pdf_symbol_substituted", 2)]);
    let message = &report.warnings[0].message;
    assert!(message.contains("U+F051 in Wingdings") && message.contains("U+0070 in Symbol"));
    let texts: Vec<(&str, bool)> = drawn
        .iter()
        .map(|g| (g.text.as_str(), built_in(&g.font)))
        .collect();
    assert_eq!(
        texts,
        [
            ("F", false),
            ("l", false),
            ("y", false),
            (" ", false),
            ("\u{2708}", true),
            ("\u{3C0}", false),
            ("\u{2022}", true)
        ]
    );
    let mut strict = options(&fallback);
    strict.strict = true;
    assert_eq!(
        render(&document, &strict).unwrap_err().reason(),
        "pdf_not_faithful"
    );
}

#[test]
fn one_character_running_on_in_another_look_is_drawn_in_that_look() {
    let document = runs(&[("Inter", "<w:t>pp</w:t>"), ("Symbol", "<w:t>p</w:t>")]);
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Serif, "Inter");
    });
    let (_, _, drawn) = pdf(&document, &options(&fallback));
    let texts: Vec<&str> = drawn.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(texts, ["p", "p", "\u{3C0}"]);
}

/// The glyphs' texts, each with whether a built-in font drew it.
fn drawn_by(glyphs: &[Glyph]) -> Vec<(&str, bool)> {
    glyphs
        .iter()
        .map(|g| (g.text.as_str(), built_in(&g.font)))
        .collect()
}

#[test]
fn ms_gothic_boxes_and_spaces_need_no_font() {
    let document = html(&para("MS Gothic", "\u{2610} \u{2611} \u{2612}"));
    let mut strict = options(&FontSet::default());
    strict.strict = true;
    let (_, report, drawn) = pdf(&document, &strict);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        drawn_by(&drawn),
        [
            ("\u{2610}", true),
            (" ", true),
            ("\u{2611}", true),
            (" ", true),
            ("\u{2612}", true)
        ]
    );
    assert!(used_fonts(&document).unwrap().iter().all(|u| u.optional));
}

#[test]
fn ms_gothic_text_without_its_font_is_never_drawn_as_boxes() {
    for text in ["\u{2610} Yes", "\u{65E5}\u{672C}"] {
        let document = html(&para("MS Gothic", text));
        let none = options(&FontSet::default());
        let err = render(&document, &none).unwrap_err();
        assert_eq!(err.reason(), "pdf_font_program_missing", "{text}");
        assert!(err.to_string().contains("MS Gothic Regular"), "{err}");
        let used = used_fonts(&document).unwrap();
        assert!(used.iter().any(|u| u.family == "MS Gothic" && !u.optional));
    }
    // A fallback without the character is no help.
    let document = html(&para("MS Gothic", "\u{65E5}"));
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    assert_eq!(
        render(&document, &options(&fallback)).unwrap_err().reason(),
        "pdf_font_program_missing"
    );
}

#[test]
fn u_1680_in_ms_gothic_is_white_space_with_ink() {
    let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:rPr><w:rFonts w:ascii=\"MS Gothic\" w:hAnsi=\"MS Gothic\"/></w:rPr><w:t>\u{1680}</w:t></w:r></w:p></w:body></w:document>";
    let package = support::minimal_package_with(xml);
    let document = Document::open_bytes(&package, &Limits::default()).unwrap();
    let error = render(&document, &options(&FontSet::default())).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
}

#[test]
fn ms_gothic_text_takes_a_declared_fallback_which_measures_it() {
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
        b.fallback(FontKind::Serif, "Inter");
    });
    let document = html(&para("MS Gothic", "\u{2610} Now"));
    let (_, report, drawn) = pdf(&document, &options(&fallback));
    assert_eq!(codes(&report), [("pdf_font_substituted", 3)]);
    assert!(
        report.warnings[0]
            .message
            .contains("MS Gothic Regular (drawn in Inter")
    );
    assert_eq!(
        drawn_by(&drawn),
        [
            ("\u{2610}", true),
            (" ", true),
            ("N", false),
            ("o", false),
            ("w", false)
        ]
    );
    // The letters advance as they do set in Inter.
    let inter = html(&para("Inter", "Now"));
    let (_, _, set_in_inter) = pdf(&inter, &options(&fallback));
    let advances = |glyphs: &[Glyph]| [glyphs[1].x - glyphs[0].x, glyphs[2].x - glyphs[1].x];
    for (got, want) in advances(&drawn[2..]).iter().zip(advances(&set_in_inter)) {
        assert!((got - want).abs() < 0.01, "{got} {want}");
    }
}

#[test]
fn a_note_mark_in_ms_gothic_is_measured_by_the_fallback_that_draws_it() {
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    // How far the letter after the mark stands from it.
    let after_mark = |family: &str| {
        let body = format!(
            r#"<w:p>{}{}</w:p><w:sectPr>{LETTER}</w:sectPr>"#,
            run(family, SUPERSCRIPT, r#"<w:footnoteReference w:id="1"/>"#),
            run("", "", "<w:t>x</w:t>"),
        );
        let note = r#"<w:footnote w:id="1"><w:p/></w:footnote>"#;
        let document = with_footnotes(&body, note);
        let (bytes, _) = render_unchecked_for_tests(&document, &options(&fallback)).unwrap();
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
        let at = |text: &str| drawn.iter().find(|g| g.text == text).unwrap().x;
        at("x") - at("1")
    };
    assert!((after_mark("MS Gothic") - after_mark("Inter")).abs() < 0.01);
}

#[test]
fn a_supplied_ms_gothic_that_forbids_embedding_is_measured_by_the_fallback() {
    let gothic = with_fs_type(&renamed(font(SERIF), "MS Gothic"), 0x0002);
    let fallback = set(vec![gothic, font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let mut options = options(&fallback);
    options.allow_unembedded = true;
    let advance = |family: &str| {
        let (_, _, drawn) = pdf(&html(&para(family, "Now")), &options);
        drawn[1].x - drawn[0].x
    };
    assert!((advance("MS Gothic") - advance("Inter")).abs() < 0.01);
}

#[test]
fn a_tab_leader_in_ms_gothic_takes_a_declared_fallback() {
    let gothic = r#"<w:rFonts w:ascii="MS Gothic" w:hAnsi="MS Gothic"/>"#;
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="2000"/></w:tabs></w:pPr><w:r><w:rPr>{gothic}</w:rPr><w:tab/><w:t>a</w:t></w:r></w:p></w:body></w:document>"#
    );
    let package = support::minimal_package_with(&xml);
    let document = Document::open_bytes(&package, &Limits::default()).unwrap();
    let fallback = set(vec![font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
        b.fallback(FontKind::Serif, "Inter");
    });
    let (_, report, drawn) = pdf(&document, &options(&fallback));
    assert!(
        report
            .warnings
            .iter()
            .all(|w| w.code == "pdf_font_substituted"),
        "{:?}",
        report.warnings
    );
    assert!(drawn.iter().any(|g| g.text == "."));
    assert!(drawn.iter().all(|g| !built_in(&g.font)));
}

/// `font` with every family name record rewritten to `family`.
fn renamed(mut font: Vec<u8>, family: &str) -> Vec<u8> {
    let be16 = |f: &[u8], at: usize| usize::from(u16::from_be_bytes([f[at], f[at + 1]]));
    let record = (0..be16(&font, 4))
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == b"name")
        .unwrap();
    let table = be16(&font, record + 8) << 16 | be16(&font, record + 10);
    let count = be16(&font, table + 2);
    let strings = table + be16(&font, table + 4);
    // A new name table at the end of the file, so a longer name fits.
    let mut records = Vec::new();
    let mut storage = Vec::new();
    for n in 0..count {
        let at = table + 6 + 12 * n;
        let start = strings + be16(&font, at + 10);
        let name: Vec<u8> = match (be16(&font, at + 6), be16(&font, at)) {
            (1 | 16, 1) => family.bytes().collect(),
            (1 | 16, _) => family.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            _ => font[start..start + be16(&font, at + 8)].to_vec(),
        };
        records.extend_from_slice(&font[at..at + 8]);
        records.extend((name.len() as u16).to_be_bytes());
        records.extend((storage.len() as u16).to_be_bytes());
        storage.extend(name);
    }
    let mut name = vec![0, 0];
    name.extend((count as u16).to_be_bytes());
    name.extend(((6 + records.len()) as u16).to_be_bytes());
    name.extend(records);
    name.extend(storage);
    font.resize(font.len().next_multiple_of(4), 0);
    let offset = font.len() as u32;
    font[record + 8..record + 12].copy_from_slice(&offset.to_be_bytes());
    font[record + 12..record + 16].copy_from_slice(&(name.len() as u32).to_be_bytes());
    font.extend(name);
    font
}

#[test]
fn a_symbol_fonts_own_glyphs_extract_as_what_they_stand_for() {
    let document = runs(&[("Symbol", "<w:t>p</w:t>")]);
    let symbol = set(vec![renamed(font(SANS), "Symbol")], |_| {});
    let (_, report, drawn) = pdf(&document, &options(&symbol));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(drawn.len(), 1);
    assert!(!built_in(&drawn[0].font));
    assert_eq!(drawn[0].text, "\u{3C0}");
}

#[test]
fn more_than_255_distinct_symbols_start_another_built_in_font() {
    let symbols: String = (0x21..=0x7E)
        .chain(0xF021..=0xF0FF)
        .filter_map(char::from_u32)
        .filter(|ch| !"&<>".contains(*ch))
        .take(300)
        .collect();
    assert_eq!(symbols.chars().count(), 300);
    let document = runs(&[("Wingdings 3", &format!("<w:t>{symbols}</w:t>"))]);
    let (_, report, drawn) = pdf(&document, &options(&FontSet::default()));
    assert_eq!(codes(&report), [("pdf_symbol_substituted", 300)]);
    let fonts: BTreeSet<&str> = drawn.iter().map(|g| g.font.as_str()).collect();
    assert_eq!(fonts, BTreeSet::from(["S1", "S2"]));
    let texts: String = drawn.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(texts, symbols);
}

const MAIN: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A run in `family` (the document default, Liberation Serif, when empty).
fn run(family: &str, rpr: &str, content: &str) -> String {
    let fonts = if family.is_empty() {
        String::new()
    } else {
        format!(r#"<w:rFonts w:ascii="{family}" w:hAnsi="{family}"/>"#)
    };
    format!("<w:r><w:rPr>{fonts}{rpr}</w:rPr>{content}</w:r>")
}

const LETTER: &str = r#"<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#;
const SUPERSCRIPT: &str = r#"<w:vertAlign w:val="superscript"/>"#;

/// "Plain line" citing footnote 1, whose mark is in `body_mark`; the note's
/// own mark is in `note_mark` and its text, `text`, in `note_text`.
fn noted(body_mark: &str, note_mark: &str, note_text: &str, text: &str) -> Document {
    let body = format!(
        r#"<w:p>{}{}</w:p><w:sectPr>{LETTER}</w:sectPr>"#,
        run("", "", "<w:t>Plain line</w:t>"),
        run(body_mark, SUPERSCRIPT, r#"<w:footnoteReference w:id="1"/>"#),
    );
    let note = format!(
        r#"<w:footnote w:id="1"><w:p>{}{}</w:p></w:footnote>"#,
        run(note_mark, SUPERSCRIPT, "<w:footnoteRef/>"),
        run(
            note_text,
            "",
            &format!(r#"<w:t xml:space="preserve"> {text}</w:t>"#)
        ),
    );
    with_footnotes(&body, &note)
}

/// A document of `body`, in Liberation Serif, with `notes` after the
/// footnote separators.
fn with_footnotes(body: &str, notes: &str) -> Document {
    use support::{ROOT_RELS, RawMember, build_zip};
    let body = format!(r#"<w:document {MAIN}><w:body>{body}</w:body></w:document>"#);
    let notes = format!(
        r#"<w:footnotes {MAIN}><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>{notes}</w:footnotes>"#
    );
    let styles = format!(
        r#"<w:styles {MAIN}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults></w:styles>"#
    );
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{WML}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{WML}.styles+xml"/><Override PartName="/word/footnotes.xml" ContentType="{WML}.footnotes+xml"/></Types>"#
    );
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELS}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{RELS}/footnotes" Target="footnotes.xml"/></Relationships>"#
    );
    let members = [
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", body.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/styles.xml", styles.as_bytes()),
        RawMember::new("word/footnotes.xml", notes.as_bytes()),
    ];
    Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
}

#[test]
fn the_refusal_names_the_faces_of_notes_and_their_marks() {
    let document = noted("Body Mark", "Note Mark", "Note Text", "A note.");
    let error = render_unchecked_for_tests(&document, &options(&fonts(&[SERIF]))).unwrap_err();
    assert_eq!(error.reason(), "pdf_font_program_missing");
    for name in [
        "Body Mark Regular",
        "Note Mark Regular",
        "Note Text Regular",
    ] {
        assert!(error.message().contains(name), "{}", error.message());
    }
    assert!(!error.message().contains("Liberation Serif"));
}

#[test]
fn a_note_character_its_face_lacks_is_drawn_by_the_next_face_and_counted() {
    let document = noted("", "", "", "Command \u{2318} note.");
    let without = fonts(&[SERIF, INTER]);
    let error = render_unchecked_for_tests(&document, &options(&without)).unwrap_err();
    assert_eq!(error.reason(), "pdf_glyph_missing");
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let (bytes, report) = render_unchecked_for_tests(&document, &options(&fallback)).unwrap();
    qpdf_check("notes.pdf", &bytes);
    assert_eq!(codes(&report), [("pdf_glyph_missing", 1)]);
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
    let command = drawn.iter().find(|g| g.text == "\u{2318}").unwrap();
    let letter = drawn.iter().find(|g| g.text == "C").unwrap();
    assert_ne!(command.font, letter.font);
    assert_eq!(drawn.iter().filter(|g| g.text == "1").count(), 2);
}

/// A second section numbering its notes afresh in roman from 3888: the
/// marks counted are those it shows, not the first section's.
#[test]
fn note_marks_are_counted_as_each_section_numbers_them() {
    let cite = |id: u32| {
        run(
            "Calibri",
            SUPERSCRIPT,
            &format!(r#"<w:footnoteReference w:id="{id}"/>"#),
        )
    };
    let first = format!(
        r#"<w:p><w:pPr><w:sectPr><w:type w:val="continuous"/>{LETTER}</w:sectPr></w:pPr>{}{}</w:p>"#,
        run("", "", "<w:t>One</w:t>"),
        cite(1),
    );
    let second = format!(
        r#"<w:p>{}{}</w:p><w:sectPr><w:footnotePr><w:numFmt w:val="lowerRoman"/><w:numStart w:val="3888"/><w:numRestart w:val="eachSect"/></w:footnotePr><w:type w:val="continuous"/>{LETTER}</w:sectPr>"#,
        run("", "", "<w:t>Two</w:t>"),
        cite(2),
    );
    let notes: String = (1..=2)
        .map(|id| {
            format!(
                r#"<w:footnote w:id="{id}"><w:p>{}{}</w:p></w:footnote>"#,
                run("", SUPERSCRIPT, "<w:footnoteRef/>"),
                run("", "", "<w:t>A note.</w:t>"),
            )
        })
        .collect();
    let document = with_footnotes(&(first + &second), &notes);
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Serif, "Inter");
    });
    let (bytes, report) = render_unchecked_for_tests(&document, &options(&fallback)).unwrap();
    let texts: String = glyphs(&Pdf::parse(&bytes).unwrap())
        .concat()
        .iter()
        .map(|g| g.text.as_str())
        .collect();
    assert!(texts.contains("mmmdccclxxxviii"), "{texts}");
    let marks = "1".len() + "mmmdccclxxxviii".len();
    assert_eq!(codes(&report), [("pdf_font_substituted", marks)]);
}

/// Word reads `w:numStart` as an unsignedShort: chicago marks from the
/// largest 32-bit start are drawn from 65535, counted over from `*`.
#[test]
fn note_marks_from_an_extreme_start_are_drawn_short() {
    let cite = |id: u32| {
        run(
            "",
            SUPERSCRIPT,
            &format!(r#"<w:footnoteReference w:id="{id}"/>"#),
        )
    };
    let body = format!(
        r#"<w:p>{}{}{}</w:p><w:sectPr><w:footnotePr><w:numFmt w:val="chicago"/><w:numStart w:val="4294967295"/></w:footnotePr>{LETTER}</w:sectPr>"#,
        run("", "", "<w:t>One</w:t>"),
        cite(1),
        cite(2),
    );
    let notes: String = (1..=2)
        .map(|id| {
            format!(
                r#"<w:footnote w:id="{id}"><w:p>{}{}</w:p></w:footnote>"#,
                run("", SUPERSCRIPT, "<w:footnoteRef/>"),
                run("", "", "<w:t>A note.</w:t>"),
            )
        })
        .collect();
    let document = with_footnotes(&body, &notes);
    let fonts = set(vec![font(SERIF)], |_| {});
    let (bytes, _) = render_unchecked_for_tests(&document, &options(&fonts)).unwrap();
    let texts: String = glyphs(&Pdf::parse(&bytes).unwrap())
        .concat()
        .iter()
        .map(|g| g.text.as_str())
        .collect();
    let marks = "\u{2021}".repeat(4) + &"\u{a7}".repeat(4);
    assert!(texts.contains(&format!("One{marks}")), "{texts}");
}

/// "Plain line", an upright equation of `equation`, and a `KEYWORDS` field showing
/// `title`, all in Liberation Serif.
fn equation_and_title(equation: &str, title: &str) -> Document {
    use support::{RawMember, build_zip};
    let math = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;
    let body = format!(
        r#"<w:document {MAIN} {math}><w:body><w:p>{}</w:p><w:p><m:oMath><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>{equation}</m:t></m:r></m:oMath></w:p><w:p><w:fldSimple w:instr=" KEYWORDS " w:dirty="true">{}</w:fldSimple></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        run("", "", "<w:t>Plain line</w:t>"),
        run("", "", "<w:t>Stored</w:t>"),
    );
    let styles = format!(
        r#"<w:styles {MAIN}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults></w:styles>"#
    );
    let core = format!(
        r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><cp:keywords>{title}</cp:keywords></cp:coreProperties>"#
    );
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{WML}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{WML}.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
    );
    let root = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELS}/styles" Target="styles.xml"/></Relationships>"#
    );
    let members = [
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", root.as_bytes()),
        RawMember::new("docProps/core.xml", core.as_bytes()),
        RawMember::new("word/document.xml", body.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/styles.xml", styles.as_bytes()),
    ];
    Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
}

#[test]
fn equations_and_field_results_draw_a_character_their_face_lacks_in_the_next_face() {
    let without = fonts(&[SERIF, INTER]);
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    for (equation, title) in [("x\u{2318}", "Title"), ("x", "Command \u{2318}")] {
        let document = equation_and_title(equation, title);
        let error = render_unchecked_for_tests(&document, &options(&without)).unwrap_err();
        assert_eq!(error.reason(), "pdf_glyph_missing", "{}", error.message());
        assert!(
            error.message().contains("U+2318 (Liberation Serif)"),
            "{}",
            error.message()
        );
        let (bytes, report) = render_unchecked_for_tests(&document, &options(&fallback)).unwrap();
        qpdf_check("equation.pdf", &bytes);
        assert_eq!(
            codes(&report),
            [("pdf_glyph_missing", 1), ("pdf_field_cached", 1)]
        );
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
        assert_same_positions(
            "pdf",
            &drawn,
            &expected(&records_for(&document, &fallback, PDF)),
        );
        let drawn = drawn.concat();
        let command = drawn.iter().find(|g| g.text == "\u{2318}").unwrap();
        let letter = drawn.iter().find(|g| g.text == "P").unwrap();
        assert_ne!(command.font, letter.font, "{equation} {title}");
        assert!(
            !drawn.iter().any(|g| g.text == "S"),
            "the stored result is replaced"
        );
    }
}
