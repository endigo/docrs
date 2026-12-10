#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
mod support;
#[allow(dead_code)]
#[path = "support/glyphs.rs"]
mod text;

use std::collections::BTreeSet;

use docrs::anchor::BlockTarget;
use docrs::clock::Timestamp;
use docrs::layout::{FontKind, FontSet, FontSetBuilder, LayoutTarget, bitmap_tables, morx_tables};
use docrs::markdown::{InputFormat, MarkdownOptions, insert_source_with};
use docrs::pdf::{
    PdfLimits, PdfOptions, PdfReport, render, render_unchecked_for_tests, used_fonts,
};
use docrs::{Document, Limits, Tolerance};
use reader::{Pdf, Value, qpdf_check, tokenize_content};
use support::{fixtures_root, font};
use text::{Glyph, assert_same_positions, built_in, expected, glyphs, page_fonts, records_for};

const INTER: &str = "inter/Inter[opsz,wght].ttf";
const WORD: LayoutTarget = LayoutTarget::Word;
const PDF: LayoutTarget = LayoutTarget::Pdf {
    allow_unembedded: false,
};
const SERIF: &str = "liberation/LiberationSerif-Regular.ttf";
const SANS: &str = "liberation/LiberationSans-Regular.ttf";
const MONO: &str = "liberation/LiberationMono-Regular.ttf";
const SOURCE_SANS: &str = "source-sans/SourceSans3-Regular.otf";
const EMOJI: &str = "noto-emoji/NotoEmoji-Regular.ttf";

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

fn convert(source: &str, format: InputFormat, reference: &str) -> Document {
    let path = fixtures_root().join("pdf/references").join(reference);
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

fn para(family: &str, text: &str) -> String {
    format!(r#"<p><span style="font-family: '{family}'">{text}</span></p>"#)
}

fn options(fonts: &FontSet) -> PdfOptions {
    let mut options = PdfOptions::default();
    options.fonts = fonts.clone();
    options
}

fn pdf(document: &Document, options: &PdfOptions) -> (Vec<u8>, PdfReport, Vec<Glyph>) {
    let (bytes, report) = render(document, options).unwrap();
    qpdf_check("chain.pdf", &bytes);
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap());
    let target = LayoutTarget::Pdf {
        allow_unembedded: options.allow_unembedded,
    };
    let laid_out = records_for(document, &options.fonts, target);
    let mut placed = expected(&laid_out);
    for page in &mut placed {
        page.retain(|g| {
            !g.text.chars().all(|ch| {
                matches!(
                    ch,
                    '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{E0020}'..='\u{E007F}'
                )
            })
        });
    }
    assert_same_positions("pdf", &drawn, &placed);
    (bytes, report, drawn.concat())
}

fn codes(report: &PdfReport) -> Vec<(&'static str, usize)> {
    report.warnings.iter().map(|w| (w.code, w.count)).collect()
}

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
fn a_character_its_face_lacks_is_measured_by_the_next_face_at_each_looks_own_size() {
    let sized = |size: u32| {
        format!(
            r#"<p><span style="font-family: 'Liberation Serif'; font-size: {size}pt">a&#x2318;b</span></p>"#
        )
    };
    let document = html(&[sized(12), sized(24), sized(12)].concat());
    let fallback = set(vec![font(SERIF), font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let (_, _, drawn) = pdf(&document, &options(&fallback));
    let at = |text: &str| -> Vec<(f64, f64)> {
        drawn
            .iter()
            .filter(|g| g.text == text)
            .map(|g| (g.y, g.x))
            .collect()
    };
    let (commands, after) = (at("\u{2318}"), at("b"));
    assert_eq!(commands.len(), 3);
    let advances: Vec<f64> = commands
        .iter()
        .map(|&(y, x)| after.iter().find(|b| (b.0 - y).abs() < 1e-6).unwrap().1 - x)
        .collect();
    assert!(
        (advances[1] / advances[0] - 2.0).abs() < 0.01,
        "{advances:?}"
    );
    assert!((advances[2] - advances[0]).abs() < 1e-6, "{advances:?}");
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
    assert!(lines[1].height > lines[0].height + 1.0);
    let mut strict = options(&serif);
    strict.strict = true;
    let (_, report, drawn) = pdf(&document, &strict);
    assert_eq!(codes(&report), []);
    let at = |text: &str| drawn.iter().position(|g| g.text == text).unwrap();
    let advance = |symbol| drawn[at(symbol) + 1].x - drawn[at(symbol)].x;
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
    assert!(lines[1].height > lines[0].height);
    let (text, origins) = &breaks(&document, &FontSet::default(), WORD)[1];
    let advance = |symbol| {
        let at = text.chars().position(|ch| ch == symbol).unwrap();
        origins[at + 1] - origins[at]
    };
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
fn a_supplied_cascade_face_draws_a_symbol_from_its_outline_and_one_with_neither_outline_nor_picture_leaves_it_to_the_built_in_font()
 {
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
    let cascade = (false, "Apple Color Emoji".into());
    assert_eq!(render(emoji.clone()), cascade);
    let pictureless = retagged(emoji, b"GPOS", b"sbix");
    assert_eq!(render(pictureless.clone()), cascade);
    assert_eq!(
        render(retagged(pictureless, b"CFF ", b"CFX ")),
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

const PROBE: &str = "Aa\u{2705}Bb\u{1F534}Cc\u{1F4B0}Dd\u{274C}Ee";
const PROBED: [&str; 4] = ["\u{2705}", "\u{1F534}", "\u{1F4B0}", "\u{274C}"];
const NOTO_EMOJI_ADVANCE: f64 = 2600.0 / 2048.0;

fn aptos() -> Vec<u8> {
    renamed(font(SANS), "Aptos")
}

fn emoji_aliased(mut files: Vec<Vec<u8>>) -> FontSet {
    files.push(font(EMOJI));
    set(files, |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    })
}

#[test]
fn an_emoji_the_run_lacks_is_drawn_and_measured_in_the_emoji_slot_by_alias_or_name() {
    let document = html(&format!(
        "{}{}",
        para("Aptos", "AaBbCcDdEe"),
        para("Aptos", PROBE)
    ));
    let named = set(
        vec![aptos(), renamed(font(EMOJI), "Apple Color Emoji")],
        |_| {},
    );
    for (fonts, slot) in [
        (emoji_aliased(vec![aptos()]), "Noto Emoji"),
        (named, "Apple Color Emoji"),
    ] {
        let mut strict = options(&fonts);
        strict.strict = true;
        let (_, report, drawn) = pdf(&document, &strict);
        assert_eq!(codes(&report), []);
        assert!(sources(&report).contains(&("Aptos".into(), Some(slot.into()), "symbols")));
        let letter = drawn.iter().find(|g| g.text == "B").unwrap();
        for emoji in PROBED {
            let glyph = drawn.iter().find(|g| g.text == emoji).unwrap();
            assert!(
                !built_in(&glyph.font) && glyph.font != letter.font,
                "{emoji}"
            );
        }
        let (lines, _) = records_for(&document, &fonts, PDF);
        assert!(lines[1].height > lines[0].height);
        for target in [PDF, WORD] {
            let (text, origins) = &breaks(&document, &fonts, target)[1];
            let at = text.chars().position(|ch| ch == '\u{2705}').unwrap();
            let advance = origins[at + 1] - origins[at];
            assert!(
                (advance - NOTO_EMOJI_ADVANCE * 11.0).abs() < 1e-3,
                "{advance}"
            );
        }
    }
    let error = render(&document, &options(&set(vec![aptos()], |_| {}))).unwrap_err();
    assert_eq!(error.reason(), "pdf_glyph_missing");
    assert!(
        error.message().contains("U+2705 (Aptos)"),
        "{}",
        error.message()
    );
}

fn emoji_glyphs<'a>(drawn: &'a [Glyph], text: &str) -> Vec<&'a Glyph> {
    let letter = drawn.iter().find(|g| g.text == "B").unwrap();
    let emoji: Vec<_> = drawn
        .iter()
        .filter(|g| g.font != letter.font && text.contains(g.text.as_str()))
        .collect();
    assert!(emoji.iter().all(|g| !built_in(&g.font)), "{text}");
    emoji
}

#[test]
fn skin_tones_flag_letters_and_the_keycap_the_run_lacks_are_drawn_in_the_emoji_slot() {
    for (text, parts) in [
        ("\u{1F44D}\u{1F3FD}", ["\u{1F44D}", "\u{1F3FD}"].as_slice()),
        ("\u{1F1FA}\u{1F1F8}", &["\u{1F1FA}", "\u{1F1F8}"]),
        ("1\u{FE0F}\u{20E3}", &["\u{20E3}"]),
    ] {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let (_, report, drawn) = pdf(&document, &options(&emoji_aliased(vec![aptos()])));
        assert!(
            codes(&report)
                .iter()
                .all(|&(code, _)| code == "pdf_text_unsupported"),
            "{text}"
        );
        let emoji: Vec<_> = emoji_glyphs(&drawn, text)
            .into_iter()
            .map(|g| g.text.as_str())
            .collect();
        assert_eq!(emoji, parts, "{text}");
        let error = render(&document, &options(&set(vec![aptos()], |_| {}))).unwrap_err();
        assert_eq!(error.reason(), "pdf_glyph_missing", "{text}");
    }
}

#[test]
fn an_emoji_variation_selector_is_absent_from_tounicode_and_takes_no_width() {
    let text = "\u{2705}\u{FE0F}\u{26A0}\u{FE0E}";
    let document = html(&para("Aptos", &format!("Aa{text}Bb")));
    let fonts = emoji_aliased(vec![aptos()]);
    let mut strict = options(&fonts);
    strict.strict = true;
    let (bytes, report, drawn) = pdf(&document, &strict);
    assert_eq!(codes(&report), []);
    let pdf = Pdf::parse(&bytes).unwrap();
    let maps = page_fonts(&pdf, pdf.pages().unwrap()[0]);
    assert!(
        maps.values()
            .flat_map(|font| font.texts.values())
            .all(|text| !text.contains(['\u{FE0E}', '\u{FE0F}']))
    );
    let copied: String = drawn.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(copied, "Aa✅⚠Bb");
    let (line, origins) = &breaks(&document, &fonts, PDF)[0];
    for (at, ch) in line
        .chars()
        .enumerate()
        .filter(|&(_, ch)| matches!(ch, '\u{FE0E}' | '\u{FE0F}'))
    {
        assert_eq!(origins[at + 1], origins[at], "{ch:?} at {at}");
    }
}

#[test]
fn an_unjoined_zwj_keeps_its_preceding_glyph_in_pdfjs_copy() {
    let text = "Aa👩‍💻Bb";
    let document = html(&para("Aptos", text));
    let (bytes, report, drawn) = pdf(&document, &options(&emoji_aliased(vec![aptos()])));
    assert_eq!(codes(&report), [("pdf_text_unsupported", 1)]);
    let copied = pdfjs_four_copy(&drawn);
    assert_eq!(copied, text);
    let pdf = Pdf::parse(&bytes).unwrap();
    assert_eq!(actual_text_spans(&pdf), ["👩‍"]);
}

const CHECK: char = '\u{2705}';
const STRIKE: u16 = 32;

fn logo() -> Vec<u8> {
    std::fs::read(fixtures_root().join("pdf/images/logo.png")).unwrap()
}

fn glyph_count(font: &[u8]) -> usize {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let be = |at: usize, n: usize| font[at..at + n].iter().fold(0, |v, b| v << 8 | *b as usize);
    let maxp = (0..tables)
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == b"maxp")
        .unwrap();
    be(be(maxp + 8, 4) + 4, 2)
}

fn glyph_of(font: &[u8], ch: char) -> u16 {
    docrs::layout::Face::parse_file(font)
        .remove(0)
        .glyph(ch)
        .unwrap()
}

fn with_sbix(font: Vec<u8>, picture: Vec<u8>) -> Vec<u8> {
    let target = glyph_of(&font, CHECK);
    let glyphs: Vec<_> = (0..glyph_count(&font) as u16)
        .map(|glyph| (glyph == target).then(|| (4, -8, b"png ", picture.clone())))
        .collect();
    let sbix = bitmap_tables::sbix(&[(STRIKE / 2, &[]), (STRIKE, &glyphs)]);
    sorted(replaced(retagged(font, b"gasp", b"sbix"), b"sbix", &sbix))
}

fn sorted(mut font: Vec<u8>) -> Vec<u8> {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let mut records: Vec<Vec<u8>> = font[12..12 + 16 * tables]
        .chunks(16)
        .map(<[u8]>::to_vec)
        .collect();
    records.sort();
    font[12..12 + 16 * tables].copy_from_slice(&records.concat());
    font
}

fn with_cbdt(font: Vec<u8>, picture: Vec<u8>) -> Vec<u8> {
    let (cblc, cbdt) =
        bitmap_tables::cblc_cbdt(STRIKE as u8, glyph_of(&font, CHECK), &[Some(picture)]);
    let font = retagged(retagged(font, b"gasp", b"CBDT"), b"post", b"CBLC");
    let font = replaced(replaced(font, b"CBDT", &cbdt), b"CBLC", &cblc);
    sorted(retagged(font, b"glyf", b"glyx"))
}

fn colour_emoji(font: Vec<u8>) -> FontSet {
    let emoji = renamed(font, "Apple Color Emoji");
    set(vec![aptos(), emoji], |_| {})
}

fn pictures(pdf: &Pdf) -> Vec<(String, [f64; 6])> {
    let page = pdf.pages().unwrap()[0];
    let content = pdf.stream_data(pdf.get(page, "Contents")).unwrap();
    let mut matrix = [0.0; 6];
    let mut out = Vec::new();
    for op in reader::tokenize_content(&content).unwrap() {
        match (op.operator.as_str(), op.operands.as_slice()) {
            ("cm", numbers) => {
                matrix = std::array::from_fn(|at| numbers[at].number().unwrap());
            }
            ("Do", [Value::Name(name)]) => out.push((name.clone(), matrix)),
            _ => {}
        }
    }
    out
}

fn image_dicts(pdf: &Pdf) -> Vec<&reader::Dict> {
    pdf.objects
        .values()
        .filter_map(|value| match value {
            Value::Stream(dict, _) if dict.get("Subtype") == Some(&Value::Name("Image".into())) => {
                Some(dict)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_bitmap_emoji_is_one_interpolated_masked_picture_at_its_strike_place_and_copies_as_text() {
    let text = format!("Aa{CHECK}Bb{CHECK}\u{FE0F}Cc{CHECK}");
    let document = html(&para("Aptos", &text));
    let page_height = 792.0;
    for (table, font, [left, bottom]) in [
        ("sbix", with_sbix(font(EMOJI), logo()), [4.0, -8.0]),
        ("CBDT", with_cbdt(font(EMOJI), logo()), [2.0, -10.0]),
    ] {
        let mut strict = options(&colour_emoji(font));
        strict.strict = true;
        let (bytes, report, drawn) = pdf(&document, &strict);
        assert_eq!(codes(&report), [], "{table}");
        let pdf = Pdf::parse(&bytes).unwrap();
        let images = image_dicts(&pdf);
        assert_eq!(images.len(), 2, "{table}: the picture and its mask, once");
        let picture = images
            .iter()
            .find(|dict| dict.contains_key("SMask"))
            .unwrap();
        assert_eq!(
            picture.get("Interpolate"),
            Some(&Value::Bool(true)),
            "{table}"
        );
        let copies: Vec<_> = drawn.iter().filter(|g| g.text.starts_with(CHECK)).collect();
        let texts: Vec<&str> = copies.iter().map(|g| g.text.as_str()).collect();
        assert_eq!(texts, ["\u{2705}", "\u{2705}", "\u{2705}"], "{table}");
        let joined: String = drawn.iter().map(|g| g.text.as_str()).collect();
        assert_eq!(joined, text.replace('\u{FE0F}', ""), "{table}");
        let letter = drawn.iter().find(|g| g.text == "B").unwrap();
        let twin = &copies[0].font;
        assert!(!built_in(twin) && twin != &letter.font, "{table}");
        assert!(copies.iter().all(|g| &g.font == twin), "{table}");
        let drawn_pictures = pictures(&pdf);
        assert_eq!(drawn_pictures.len(), 3, "{table}");
        let em = 11.0 / f64::from(STRIKE);
        for ((name, matrix), copy) in drawn_pictures.iter().zip(&copies) {
            assert_eq!(name, &drawn_pictures[0].0, "{table}");
            let want = [
                48.0 * em,
                0.0,
                0.0,
                32.0 * em,
                copy.x + left * em,
                page_height - copy.y + bottom * em,
            ];
            let close = matrix.iter().zip(want).all(|(m, w)| (m - w).abs() < 0.01);
            assert!(close, "{table}: drawn at {matrix:?}, expected {want:?}");
        }
    }
}

#[test]
fn a_glyph_picture_that_cannot_be_read_or_is_over_the_budget_refuses_and_a_cut_strike_draws_the_outline()
 {
    let document = html(&para("Aptos", &format!("Aa{CHECK}Bb")));
    for font in [
        with_sbix(font(EMOJI), bitmap_tables::png(32, 32)),
        with_cbdt(font(EMOJI), bitmap_tables::png(32, 32)),
    ] {
        let error = render(&document, &options(&colour_emoji(font))).unwrap_err();
        assert_eq!(error.reason(), "pdf_image_malformed", "{error}");
    }
    let mut tight = options(&colour_emoji(with_sbix(font(EMOJI), logo())));
    tight.limits = PdfLimits::default();
    tight.limits.max_document_pixels = 100;
    let error = render(&document, &tight).unwrap_err();
    assert_eq!(error.reason(), "max_document_pixels", "{error}");
    let whole = with_sbix(font(EMOJI), logo());
    let tables = usize::from(u16::from_be_bytes([whole[4], whole[5]]));
    let record = (0..tables)
        .map(|n| 12 + 16 * n)
        .find(|&at| &whole[at..at + 4] == b"sbix")
        .unwrap();
    let length = u32::from_be_bytes(whole[record + 12..record + 16].try_into().unwrap());
    for cut in [0, 8, 40, length / 2, length - 1] {
        let mut cut_font = whole.clone();
        cut_font[record + 12..record + 16].copy_from_slice(&cut.to_be_bytes());
        let (bytes, _, drawn) = pdf(&document, &options(&colour_emoji(cut_font)));
        assert!(
            image_dicts(&Pdf::parse(&bytes).unwrap()).is_empty(),
            "{cut}"
        );
        let check = drawn.iter().find(|g| g.text == CHECK.to_string()).unwrap();
        assert!(!built_in(&check.font), "{cut}");
    }
}

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const JOINED: [&str; 4] = [
    FAMILY,
    "\u{1F1F2}\u{1F1F3}",
    "1\u{FE0F}\u{20E3}",
    "\u{1F44D}\u{1F3FD}",
];

fn be(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn with_offsets(head: &[u16], children: &[Vec<u8>]) -> Vec<u8> {
    let mut at = 2 * (head.len() + children.len());
    let mut offsets = Vec::new();
    for child in children {
        offsets.push(at as u16);
        at += child.len();
    }
    [be(head), be(&offsets), children.concat()].concat()
}

fn coverage(glyphs: &[u16]) -> Vec<u8> {
    [be(&[1, glyphs.len() as u16]), be(glyphs)].concat()
}

fn emoji_gsub(lookups: &[(u16, Vec<u8>)], ccmp: &[u16]) -> Vec<u8> {
    let scripts = [be(&[1]), b"DFLT".to_vec(), be(&[8, 4, 0, 0, 0xFFFF, 1, 0])].concat();
    let features = [
        be(&[1]),
        b"ccmp".to_vec(),
        be(&[8, 0, ccmp.len() as u16]),
        be(ccmp),
    ]
    .concat();
    let bodies: Vec<Vec<u8>> = lookups
        .iter()
        .map(|(kind, subtable)| [be(&[*kind, 0, 1, 8]), subtable.clone()].concat())
        .collect();
    let list = with_offsets(&[lookups.len() as u16], &bodies);
    let at = |n: usize| 10 + n as u16;
    let head = be(&[
        1,
        0,
        at(0),
        at(scripts.len()),
        at(scripts.len() + features.len()),
    ]);
    [head, scripts, features, list].concat()
}

fn ccmp_lookups() -> Vec<(u16, Vec<u8>)> {
    let (space, keycap, warning, check, cross, s, u, tone, thumb, woman, bag, laptop, red) =
        (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
    let ligatures: [(u16, &[u16], u16); 3] = [
        (warning, &[keycap], red),
        (thumb, &[tone], cross),
        (woman, &[space, woman, space, laptop], bag),
    ];
    let cover = coverage(&ligatures.map(|(first, _, _)| first));
    let sets: Vec<Vec<u8>> = ligatures
        .iter()
        .map(|(_, rest, glyph)| {
            let body = [be(&[*glyph, rest.len() as u16 + 1]), be(rest)].concat();
            with_offsets(&[1], &[body])
        })
        .collect();
    let mut at = 6 + 2 * sets.len() + cover.len();
    let mut head = be(&[1, (6 + 2 * sets.len()) as u16, sets.len() as u16]);
    for set in &sets {
        head.extend(be(&[at as u16]));
        at += set.len();
    }
    let ligature = [head, cover, sets.concat()].concat();
    let flags = [s, u];
    let context = [
        be(&[3, 2, 2, 18, 26]),
        be(&[0, 2, 1, 3]),
        coverage(&flags),
        coverage(&flags),
    ]
    .concat();
    let single = [be(&[2, 8, 1, check]), coverage(&[s])].concat();
    let deletion = [be(&[1, 8, 1, 14]), coverage(&[u]), be(&[0])].concat();
    vec![(4, ligature), (5, context), (1, single), (2, deletion)]
}

fn cmap(mapping: &[(u32, u16)]) -> Vec<u8> {
    let mut mapping = mapping.to_vec();
    mapping.sort();
    let groups: Vec<u8> = mapping
        .iter()
        .flat_map(|&(code, glyph)| [code, code, u32::from(glyph)])
        .flat_map(u32::to_be_bytes)
        .collect();
    let length = 16 + groups.len() as u32;
    [
        be(&[0, 1, 3, 10, 0, 12, 12, 0]),
        length.to_be_bytes().to_vec(),
        0u32.to_be_bytes().to_vec(),
        (mapping.len() as u32).to_be_bytes().to_vec(),
        groups,
    ]
    .concat()
}

fn emoji_mapping() -> Vec<(u32, u16)> {
    let face = docrs::layout::Face::parse_file(&font(EMOJI)).remove(0);
    let own = (0x20..0x1F600).filter_map(|code| {
        let glyph = face.glyph(char::from_u32(code)?)?;
        Some((code, glyph))
    });
    let glyph = |ch| face.glyph(ch).unwrap();
    own.chain([
        (0x200D, glyph(' ')),
        (u32::from('1'), glyph('\u{26A0}')),
        (0x2665, glyph('\u{2705}')),
        (0x1F468, glyph('\u{1F469}')),
        (0x1F467, glyph('\u{1F4BB}')),
        (0x1F1F2, glyph('\u{1F1F8}')),
        (0x1F1F3, glyph('\u{1F1FA}')),
    ])
    .collect()
}

fn mapping_more(joining: bool) -> FontSet {
    let mut emoji = replaced(font(EMOJI), b"cmap", &cmap(&emoji_mapping()));
    if joining {
        emoji = replaced(emoji, b"GSUB", &emoji_gsub(&ccmp_lookups(), &[0, 1]));
    }
    set(vec![aptos(), emoji], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    })
}

fn cluster_advance(document: &Document, fonts: &FontSet, target: LayoutTarget, text: &str) -> f64 {
    let (line, origins) = &breaks(document, fonts, target)[0];
    let at = line
        .find(text)
        .map(|at| line[..at].chars().count())
        .unwrap();
    origins[at + text.chars().count()] - origins[at]
}

#[test]
fn ccmp_zwj_skin_tone_flag_and_keycap_keep_each_copy_scalar_except_the_selector() {
    let fonts = mapping_more(true);
    for text in JOINED {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let mut strict = options(&fonts);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "{text}");
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
        let copied = text.replace('\u{FE0F}', "");
        let emoji = emoji_glyphs(&drawn, &copied);
        assert_eq!(emoji.len(), 1, "{text}: {emoji:?}");
        assert_eq!(emoji[0].text, copied);
        let next = drawn.iter().find(|g| g.text == "B").unwrap();
        let em = NOTO_EMOJI_ADVANCE * 11.0;
        assert!((next.x - emoji[0].x - em).abs() < 1e-3, "{text}");
        for target in [PDF, WORD] {
            let advance = cluster_advance(&document, &fonts, target, text);
            assert!((advance - em).abs() < 1e-3, "{text}: {advance}");
        }
    }
}

fn joining_cbdt() -> FontSet {
    let font = replaced(font(EMOJI), b"cmap", &cmap(&emoji_mapping()));
    let font = replaced(font, b"GSUB", &emoji_gsub(&ccmp_lookups(), &[0, 1]));
    let glyphs: Vec<_> = (2..=13).map(|_| Some(logo())).collect();
    let (cblc, cbdt) = bitmap_tables::cblc_cbdt(STRIKE as u8, 2, &glyphs);
    let font = retagged(retagged(font, b"gasp", b"CBDT"), b"post", b"CBLC");
    let font = replaced(replaced(font, b"CBDT", &cbdt), b"CBLC", &cblc);
    colour_emoji(sorted(retagged(font, b"glyf", b"glyx")))
}

#[test]
fn a_bitmap_font_draws_a_joined_sequence_as_its_one_picture_though_its_parts_have_none() {
    let fonts = joining_cbdt();
    for text in JOINED {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let mut strict = options(&fonts);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "{text}");
        let pdf = Pdf::parse(&bytes).unwrap();
        assert_eq!(pictures(&pdf).len(), 1, "{text}");
        let drawn = glyphs(&pdf).concat();
        let copied = text.replace('\u{FE0F}', "");
        let emoji = emoji_glyphs(&drawn, &copied);
        assert_eq!(emoji.len(), 1, "{text}: {emoji:?}");
        assert_eq!(emoji[0].text, copied);
        let next = drawn.iter().find(|g| g.text == "B").unwrap();
        let em = NOTO_EMOJI_ADVANCE * 11.0;
        assert!((next.x - emoji[0].x - em).abs() < 1e-3, "{text}");
        for target in [PDF, WORD] {
            let advance = cluster_advance(&document, &fonts, target, text);
            assert!((advance - em).abs() < 1e-3, "{text}: {advance}");
        }
    }
}

#[test]
fn a_face_without_the_rule_draws_the_parts_and_still_warns() {
    let fonts = mapping_more(false);
    for text in JOINED {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let (bytes, report) = render(&document, &options(&fonts)).unwrap();
        let unsupported = codes(&report)
            .iter()
            .any(|&(code, _)| code == "pdf_text_unsupported");
        assert!(unsupported, "{text}");
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
        let parts = drawn
            .iter()
            .filter(|g| text.contains(g.text.trim_end_matches('\0')));
        assert!(parts.count() > 1, "{text}");
        let advance = cluster_advance(&document, &fonts, PDF, text);
        assert!(
            advance > NOTO_EMOJI_ADVANCE * 11.0 + 1.0,
            "{text}: {advance}"
        );
    }
}

fn morx_emoji(joining: bool) -> FontSet {
    let font = replaced(font(EMOJI), b"cmap", &cmap(&emoji_mapping()));
    let face = docrs::layout::Face::parse_file(&font).remove(0);
    let sequences: Vec<Vec<u16>> = JOINED
        .iter()
        .map(|text| text.chars().filter_map(|ch| face.glyph(ch)).collect())
        .collect();
    let mut unused = (1..glyph_count(&font) as u16)
        .rev()
        .filter(|glyph| !sequences.concat().contains(glyph));
    let joined: [u16; 4] = std::array::from_fn(|_| unused.next().unwrap());
    let rules: Vec<(&[u16], u16)> = sequences
        .iter()
        .zip(joined)
        .map(|(sequence, glyph)| (&sequence[..], glyph))
        .collect();
    let pictures: Vec<_> = (0..glyph_count(&font) as u16)
        .map(|glyph| joined.contains(&glyph).then(|| (0, 0, b"png ", logo())))
        .collect();
    let sbix = bitmap_tables::sbix(&[(STRIKE, &pictures)]);
    let mut emoji = replaced(retagged(font, b"gasp", b"sbix"), b"sbix", &sbix);
    if joining {
        let morx = morx_tables::morx(&[], &rules);
        emoji = replaced(retagged(emoji, b"GSUB", b"morx"), b"morx", &morx);
    }
    set(vec![aptos(), sorted(emoji)], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    })
}

#[test]
fn a_morx_ligature_joins_an_emoji_sequence_into_one_picture_with_one_advance_and_no_warning() {
    let fonts = morx_emoji(true);
    for text in JOINED {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let mut strict = options(&fonts);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "{text}");
        let pdf = Pdf::parse(&bytes).unwrap();
        assert_eq!(pictures(&pdf).len(), 1, "{text}");
        assert_eq!(image_dicts(&pdf).len(), 2, "{text}");
        let drawn = glyphs(&pdf).concat();
        let copied = text.replace('\u{FE0F}', "");
        let emoji = emoji_glyphs(&drawn, &copied);
        assert_eq!(emoji.len(), 1, "{text}: {emoji:?}");
        assert_eq!(emoji[0].text, copied);
        let next = drawn.iter().find(|g| g.text == "B").unwrap();
        let em = NOTO_EMOJI_ADVANCE * 11.0;
        assert!((next.x - emoji[0].x - em).abs() < 1e-3, "{text}");
        for target in [PDF, WORD] {
            let advance = cluster_advance(&document, &fonts, target, text);
            assert!((advance - em).abs() < 1e-3, "{text}: {advance}");
        }
    }
    let unjoined = morx_emoji(false);
    for text in JOINED {
        let document = html(&para("Aptos", &format!("Aa{text}Bb")));
        let (bytes, report) = render(&document, &options(&unjoined)).unwrap();
        let unsupported = codes(&report)
            .iter()
            .any(|&(code, _)| code == "pdf_text_unsupported");
        assert!(unsupported, "{text}");
        assert!(pictures(&Pdf::parse(&bytes).unwrap()).is_empty(), "{text}");
    }
}

#[test]
fn an_emoji_the_emoji_font_maps_after_an_emoji_stays_in_it_but_not_after_a_space_or_tab() {
    let fonts = mapping_more(true);
    let document = html(&para("Aptos", "Aa\u{2705}\u{2665}Bb \u{2665}"));
    let (bytes, report) = render(&document, &options(&fonts)).unwrap();
    assert_eq!(codes(&report), []);
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
    let hearts: Vec<_> = drawn.iter().filter(|g| g.text == "\u{2665}").collect();
    let check = drawn.iter().find(|g| g.text == "\u{2705}").unwrap();
    let letter = drawn.iter().find(|g| g.text == "B").unwrap();
    assert_eq!(hearts[0].font, check.font);
    assert_eq!(hearts[1].font, letter.font);

    let tabbed = support::minimal_package_with(concat!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:rPr><w:rFonts w:ascii="Aptos" w:hAnsi="Aptos"/></w:rPr><w:t xml:space="preserve">"#,
        "A\u{2705}\t\u{2665}B",
        "</w:t></w:r></w:p></w:body></w:document>",
    ));
    let document = Document::open_bytes(&tabbed, &Limits::default()).unwrap();
    let (bytes, _) = render(&document, &options(&fonts)).unwrap();
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
    let heart = drawn.iter().find(|g| g.text == "\u{2665}").unwrap();
    let letter = drawn.iter().find(|g| g.text == "B").unwrap();
    assert_eq!(
        heart.font, letter.font,
        "an emoji after a tab after an emoji"
    );
}

fn coloured(font: Vec<u8>, ch: char, version: u16) -> Vec<u8> {
    let glyph = docrs::layout::Face::parse_file(&font)
        .remove(0)
        .glyph(ch)
        .unwrap()
        .to_be_bytes();
    let colr: Vec<u8> = match version {
        0 => [
            &[0, 0, 0, 1, 0, 0, 0, 14, 0, 0, 0, 20, 0, 1][..],
            &glyph,
            &[0, 0, 0, 1],
            &glyph,
            &[0, 0],
        ]
        .concat(),
        _ => [
            &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 34][..],
            &[0; 16],
            &[0, 0, 0, 1],
            &glyph,
            &[0, 0, 0, 10, 2, 0, 0, 0x40, 0],
        ]
        .concat(),
    };
    replaced(retagged(font, b"gasp", b"COLR"), b"COLR", &colr)
}

fn with_colr_layers(font: Vec<u8>, glyph: u16, layers: &[(u16, u16)], paints: &[u16]) -> Vec<u8> {
    let mixed = !paints.is_empty();
    let header = if mixed { 34 } else { 14 };
    let mut colr = be(&[
        u16::from(mixed),
        1,
        0,
        header,
        0,
        header + 6,
        layers.len() as u16,
    ]);
    if mixed {
        colr.extend(be(&[
            0,
            header + 6 + 4 * layers.len() as u16,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]));
    }
    colr.extend(be(&[glyph, 0, layers.len() as u16]));
    for &(layer, palette) in layers {
        colr.extend(be(&[layer, palette]));
    }
    if mixed {
        let count = paints.len() as u16;
        colr.extend(be(&[0, count]));
        for &glyph in paints {
            colr.extend(be(&[glyph, 0, 4 + 6 * count]));
        }
        colr.extend([2, 0, 0, 0x40, 0]);
    }
    let cpal = [
        be(&[0, 2, 2, 4, 0, 16, 1, 0]),
        vec![9, 9, 9, 255, 0, 0, 255, 255, 255, 0, 0, 128, 0, 255, 0, 255],
    ]
    .concat();
    let font = replaced(font, b"COLR", &colr);
    sorted(replaced(retagged(font, b"post", b"CPAL"), b"CPAL", &cpal))
}

fn colour_font<'a>(pdf: &'a Pdf, font: &str) -> &'a reader::Dict {
    let page = pdf.pages().unwrap()[0];
    let resources = pdf.page_attr(page, "Resources").unwrap().dict().unwrap();
    let fonts = pdf.get(resources, "Font").dict().unwrap();
    let font = pdf.get(fonts, font).dict().unwrap();
    assert_eq!(pdf.name(font, "Subtype"), "Type3");
    font
}

fn colour_commands(pdf: &Pdf, font: &reader::Dict) -> Vec<reader::Op> {
    let procs = pdf.get(font, "CharProcs").dict().unwrap();
    assert_eq!(procs.len(), 1);
    tokenize_content(&pdf.stream_data(procs.values().next().unwrap()).unwrap()).unwrap()
}

#[test]
fn colr_v0_uses_the_ordered_palette_zero_layers_alpha_and_the_run_colour_in_a_mixed_font() {
    let font = font(SANS);
    let face = docrs::layout::Face::parse_file(&font).remove(0);
    let glyph = |ch| face.glyph(ch).unwrap();
    let layers = [(glyph('D'), 0), (glyph('q'), 1), (glyph('x'), 0xFFFF)];
    let fonts = set(
        vec![with_colr_layers(
            retagged(font, b"gasp", b"COLR"),
            glyph('Q'),
            &layers,
            &[glyph('Q')],
        )],
        |_| {},
    );
    let document = html(&para(
        "Liberation Sans",
        "a<span style=\"color:#00ff00\">Q</span>a",
    ));
    let mut strict = options(&fonts);
    strict.strict = true;
    let (bytes, report, text) = pdf(&document, &strict);
    assert_eq!(codes(&report), []);
    assert_eq!(
        text.iter().map(|g| g.text.as_str()).collect::<String>(),
        "aQa"
    );
    let pdf = Pdf::parse(&bytes).unwrap();
    let font = colour_font(&pdf, &text[1].font);
    let ops = colour_commands(&pdf, font);
    let paint: Vec<_> = ops
        .iter()
        .filter(|op| matches!(op.operator.as_str(), "q" | "rg" | "gs" | "Tj" | "Q"))
        .map(|op| op.operator.as_str())
        .collect();
    assert_eq!(
        paint,
        [
            "q", "rg", "Tj", "Q", "q", "rg", "gs", "Tj", "Q", "q", "Tj", "Q"
        ]
    );
    let colours: Vec<Vec<_>> = ops
        .iter()
        .filter(|op| op.operator == "rg")
        .map(|op| {
            op.operands
                .iter()
                .map(|value| value.number().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(colours, [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    let states = pdf
        .get(pdf.get(font, "Resources").dict().unwrap(), "ExtGState")
        .dict()
        .unwrap();
    let state = ops.iter().find(|op| op.operator == "gs").unwrap();
    let Value::Name(state) = &state.operands[0] else {
        panic!("state name")
    };
    let alpha = pdf
        .get(states[state].dict().unwrap(), "ca")
        .number()
        .unwrap();
    assert!((alpha - 128.0 / 255.0).abs() < 0.0005);
    let page = pdf.pages().unwrap()[0];
    let content = pdf.stream_data(pdf.get(page, "Contents")).unwrap();
    let page_ops = tokenize_content(&content).unwrap();
    let state: Vec<_> = page_ops
        .iter()
        .filter(|op| matches!(op.operator.as_str(), "rg" | "Tf"))
        .collect();
    assert_eq!(
        state[1].operands,
        [Value::Int(0), Value::Int(1), Value::Int(0)]
    );
    assert_eq!(state[2].operands[0], Value::Name(text[1].font.clone()));
}

#[test]
fn a_bitmap_picture_takes_precedence_over_colr_layers_on_the_same_glyph() {
    let font = font(EMOJI);
    let glyph = glyph_of(&font, CHECK);
    let font = retagged(with_sbix(font, logo()), b"GSUB", b"COLR");
    let hybrid = with_colr_layers(font, glyph, &[(glyph, 0)], &[]);
    let document = html(&para("Aptos", &format!("A{CHECK}B")));
    let (bytes, report, drawn) = pdf(&document, &options(&colour_emoji(hybrid)));
    assert_eq!(codes(&report), []);
    assert_eq!(drawn[1].text, CHECK.to_string());
    let pdf = Pdf::parse(&bytes).unwrap();
    assert_eq!(pictures(&pdf).len(), 1, "the glyph still draws its picture");
}

#[test]
fn a_cff_glyph_used_as_a_colr_layer_first_keeps_tounicode_when_drawn_as_text() {
    let font = font(SOURCE_SANS);
    let base = glyph_of(&font, 'Q');
    let layer = glyph_of(&font, 'a');
    let font = retagged(font, b"DSIG", b"COLR");
    let fonts = set(
        vec![with_colr_layers(font, base, &[(layer, 0)], &[])],
        |_| {},
    );
    let document = html(&para("Source Sans 3", "Qa"));
    let (bytes, report) = render(&document, &options(&fonts)).unwrap();
    assert_eq!(codes(&report), []);
    let pdf = Pdf::parse(&bytes).unwrap();
    let drawn = glyphs(&pdf).concat();
    assert_eq!(
        drawn.iter().map(|g| g.text.as_str()).collect::<Vec<_>>(),
        ["Q", "a"]
    );
    let colour = colour_font(&pdf, &drawn[0].font);
    let resources = pdf.get(colour, "Resources").dict().unwrap();
    let fonts = pdf.get(resources, "Font").dict().unwrap();
    assert!(fonts.contains_key(&drawn[1].font));
}

#[test]
fn a_v1_only_colr_glyph_uses_fallback_even_when_the_face_has_v0_layers() {
    let font = font(SANS);
    let base = glyph_of(&font, 'Q');
    let v1 = glyph_of(&font, 'R');
    let layer = glyph_of(&font, 'D');
    let font = retagged(font, b"gasp", b"COLR");
    let font = with_colr_layers(font, base, &[(layer, 0)], &[base, v1]);
    let fonts = set(vec![font, self::font(INTER)], |b| {
        b.fallback(FontKind::Sans, "Inter");
    });
    let document = html(&para("Liberation Sans", "aQRa"));
    let (bytes, report, drawn) = pdf(&document, &options(&fonts));
    assert_eq!(codes(&report), [("pdf_glyph_missing", 1)]);
    assert!(
        report.warnings[0]
            .message
            .contains("U+0052 (Liberation Sans, drawn in Inter)")
    );
    assert_ne!(drawn[2].font, drawn[0].font);
    let pdf = Pdf::parse(&bytes).unwrap();
    assert_eq!(
        colour_commands(&pdf, colour_font(&pdf, &drawn[1].font))
            .iter()
            .filter(|op| op.operator == "Tj")
            .count(),
        1
    );
}

#[test]
fn a_joined_ccmp_glyph_draws_its_colr_layers_and_copies_the_whole_cluster_once() {
    let emoji = replaced(font(EMOJI), b"cmap", &cmap(&emoji_mapping()));
    let emoji = replaced(emoji, b"GSUB", &emoji_gsub(&ccmp_lookups(), &[0, 1]));
    let emoji = with_colr_layers(
        retagged(emoji, b"gasp", b"COLR"),
        13,
        &[(4, 0), (5, 1)],
        &[],
    );
    let fonts = set(vec![aptos(), emoji], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    });
    let document = html(&para("Aptos", "A1️⃣B"));
    let mut strict = options(&fonts);
    strict.strict = true;
    let (bytes, report) = render(&document, &strict).unwrap();
    assert_eq!(codes(&report), []);
    let pdf = Pdf::parse(&bytes).unwrap();
    let text = glyphs(&pdf).concat();
    assert_eq!(
        text.iter().map(|g| g.text.as_str()).collect::<Vec<_>>(),
        ["A", "1\u{20E3}", "B"]
    );
    assert!((text[2].x - text[1].x - NOTO_EMOJI_ADVANCE * 11.0).abs() < 1e-3);
    assert_eq!(actual_text_spans(&pdf), ["1️⃣"]);
    for target in [PDF, WORD] {
        assert!(
            (cluster_advance(&document, &fonts, target, "1️⃣") - NOTO_EMOJI_ADVANCE * 11.0).abs()
                < 1e-3
        );
    }
    let procs = pdf
        .get(colour_font(&pdf, &text[1].font), "CharProcs")
        .dict()
        .unwrap();
    assert_eq!(procs.len(), 1);
    let ops = tokenize_content(&pdf.stream_data(&procs["g0"]).unwrap()).unwrap();
    assert_eq!(ops.iter().filter(|op| op.operator == "Tj").count(), 2);
}

fn replaced(mut font: Vec<u8>, tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let record = (0..tables)
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == tag)
        .unwrap();
    font.resize(font.len().next_multiple_of(4), 0);
    let offset = font.len() as u32;
    font[record + 8..record + 12].copy_from_slice(&offset.to_be_bytes());
    font[record + 12..record + 16].copy_from_slice(&(data.len() as u32).to_be_bytes());
    font.extend(data);
    font
}

#[test]
fn a_v1_only_colr_glyph_or_a_v0_glyph_without_cpal_falls_back_or_refuses() {
    let document = html(&para("Colour Emoji", "\u{2705} \u{274C}"));
    for version in [0, 1] {
        let colour = coloured(renamed(font(EMOJI), "Colour Emoji"), '\u{2705}', version);
        let alone = set(vec![colour.clone()], |_| {});
        let error = render(&document, &options(&alone)).unwrap_err();
        assert_eq!(error.reason(), "pdf_glyph_missing", "COLRv{version}");
        assert!(
            error.message().contains("U+2705 (Colour Emoji)"),
            "{}",
            error.message()
        );
        let mut strict = options(&emoji_aliased(vec![colour]));
        strict.strict = true;
        let (_, report, drawn) = pdf(&document, &strict);
        assert_eq!(codes(&report), []);
        let font_of = |text: &str| &drawn.iter().find(|g| g.text == text).unwrap().font;
        assert_ne!(font_of("\u{2705}"), font_of("\u{274C}"), "COLRv{version}");
        assert!(sources(&report).contains(&(
            "Colour Emoji".into(),
            Some("Noto Emoji".into()),
            "symbols"
        )));
    }
}

#[test]
fn a_letter_that_is_a_colr_glyph_takes_the_next_face_and_the_other_letters_still_draw() {
    let document = html(&para("Liberation Sans", "aQa"));
    for version in [0, 1] {
        let colour = coloured(font(SANS), 'Q', version);
        let error = render(&document, &options(&set(vec![colour.clone()], |_| {}))).unwrap_err();
        assert_eq!(error.reason(), "pdf_glyph_missing", "COLRv{version}");
        let fallback = set(vec![colour, font(INTER)], |b| {
            b.fallback(FontKind::Sans, "Inter");
        });
        let (_, report, drawn) = pdf(&document, &options(&fallback));
        assert_eq!(codes(&report), [("pdf_glyph_missing", 1)]);
        assert!(
            report.warnings[0]
                .message
                .contains("U+0051 (Liberation Sans, drawn in Inter)")
        );
        assert_ne!(drawn[0].font, drawn[1].font);
        assert_eq!(drawn[0].font, drawn[2].font);
    }
}

fn retagged(mut font: Vec<u8>, from: &[u8; 4], to: &[u8; 4]) -> Vec<u8> {
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let record = (0..tables)
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == from)
        .unwrap();
    font[record..record + 4].copy_from_slice(to);
    font
}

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
    let expected = 1.3 * (with_gap - 87.0 / 2048.0) / with_gap;
    assert!((ratio - expected).abs() < 1e-3, "{ratio} {expected}");
}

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

#[test]
fn a_style_whose_licence_forbids_embedding_is_drawn_from_another_and_says_so() {
    let bold = with_fs_type(&styled(font(SERIF), "Liberation Serif", "Bold"), 0x0002);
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
fn a_text_ligature_in_an_unembedded_font_counts_every_letter_it_paints() {
    let compat = r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#;
    let restricted = set(vec![with_fs_type(&font(SOURCE_SANS), 0x0002)], |_| {});
    let mut options = options(&restricted);
    options.allow_unembedded = true;
    let report = |value: &str| {
        let body = format!(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:rPr><w:rFonts w:ascii="Source Sans 3" w:hAnsi="Source Sans 3"/><w14:ligatures xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" w14:val="{value}"/></w:rPr><w:t>office staff</w:t></w:r></w:p></w:body></w:document>"#
        );
        let package = support::package_with_settings(&body, compat);
        let document = Document::open_bytes(&package, &Limits::default()).unwrap();
        let (bytes, report) = render(&document, &options).unwrap();
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
        (codes(&report), drawn.len())
    };
    let (plain, letters) = report("none");
    assert_eq!(plain, [("pdf_font_not_embedded", letters)]);
    assert_eq!(report("standard"), (plain, letters));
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

fn renamed(font: Vec<u8>, family: &str) -> Vec<u8> {
    named(font, family, None)
}

fn styled(font: Vec<u8>, family: &str, subfamily: &str) -> Vec<u8> {
    named(font, family, Some(subfamily))
}

fn named(mut font: Vec<u8>, family: &str, subfamily: Option<&str>) -> Vec<u8> {
    let be16 = |f: &[u8], at: usize| usize::from(u16::from_be_bytes([f[at], f[at + 1]]));
    let record = (0..be16(&font, 4))
        .map(|n| 12 + 16 * n)
        .find(|&at| &font[at..at + 4] == b"name")
        .unwrap();
    let table = be16(&font, record + 8) << 16 | be16(&font, record + 10);
    let count = be16(&font, table + 2);
    let strings = table + be16(&font, table + 4);
    let mut records = Vec::new();
    let mut storage = Vec::new();
    for n in 0..count {
        let at = table + 6 + 12 * n;
        let start = strings + be16(&font, at + 10);
        let text = match be16(&font, at + 6) {
            1 | 16 => Some(family),
            2 | 17 => subfamily,
            _ => None,
        };
        let name: Vec<u8> = match (text, be16(&font, at)) {
            (Some(text), 1) => text.bytes().collect(),
            (Some(text), _) => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            (None, _) => font[start..start + be16(&font, at + 8)].to_vec(),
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

#[test]
fn a_family_supplied_in_italics_draws_upright_text_as_word_and_names_each_face() {
    for family in ["Times New Roman", "Zentarq Serif"] {
        let italics = set(
            vec![
                styled(font(SERIF), family, "Italic"),
                styled(font(SERIF), family, "Bold Italic"),
            ],
            |_| {},
        );
        let document = html(&para(
            family,
            "Upright text, <strong>bold text</strong> and <em>italic text</em>",
        ));
        let (_, report, _) = pdf(&document, &options(&italics));
        let drawn: Vec<(bool, bool, bool, bool, bool)> = report
            .fonts
            .iter()
            .map(|f| {
                (
                    f.bold,
                    f.italic,
                    f.selected_bold,
                    f.selected_italic,
                    f.synthesized,
                )
            })
            .collect();
        assert_eq!(
            drawn,
            [
                (false, false, false, true, false),
                (true, false, true, true, false),
                (false, true, false, true, false),
            ]
        );
        let mut strict = options(&italics);
        strict.strict = true;
        if family == "Times New Roman" {
            assert_eq!(codes(&report), [("pdf_font_substituted", 28)]);
            assert!(report.notes.is_empty());
            let error = render(&document, &strict).unwrap_err();
            assert_eq!(error.reason(), "pdf_not_faithful");
            continue;
        }
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let notes: Vec<(&str, &str, usize)> = report
            .notes
            .iter()
            .map(|n| (n.code, n.subject, n.count))
            .collect();
        assert_eq!(
            notes,
            [
                ("pdf_font_upright_from_italic", "style", 19),
                ("pdf_font_upright_from_italic", "style", 9),
            ]
        );
        let (_, strict_report) = render(&document, &strict).unwrap();
        assert_eq!(strict_report.notes, report.notes);
    }
}

#[test]
fn a_strict_conversion_with_a_contents_notes_upright_text_measured_with_an_italic_face() {
    let italics = set(
        vec![styled(font(SERIF), "Zentarq Serif", "Italic"), font(INTER)],
        |_| {},
    );
    let path = fixtures_root().join("pdf/references/inter.docx");
    let options = MarkdownOptions {
        toc: Some(true),
        strict: true,
        ..MarkdownOptions::default()
    };
    let mut document = Document::open_path(&path, &Limits::default()).unwrap();
    let source = "<h1>A</h1><p><span style=\"font-family: 'Zentarq Serif'\">text</span></p>";
    let report =
        insert_source_with(&mut document, source, InputFormat::Html, &options, &italics).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let noted: Vec<_> = report.notes.iter().map(|n| n.code).collect();
    assert_eq!(noted, ["font_upright_from_italic"]);
}

#[test]
fn a_symbol_drawn_with_a_synthesized_bold_is_not_reported_as_a_bold_face() {
    let italics = set(
        vec![
            font("zentarq/ZentarqSerif-Italic.ttf"),
            font("zentarq/ZentarqSerif-BoldItalic.ttf"),
        ],
        |_| {},
    );
    let document = html(&para("Zentarq Serif", "<strong>\u{2192}</strong>"));
    let (_, report, _) = pdf(&document, &options(&italics));
    let symbols: Vec<_> = report
        .fonts
        .iter()
        .filter(|f| f.source == "symbols")
        .map(|f| (f.selected_family.as_deref(), f.selected_bold, f.synthesized))
        .collect();
    assert_eq!(symbols, [(Some("Times New Roman"), false, true)]);
}

fn embedding_italics_only(family: &str) -> Document {
    use docrs::layout::fonts::deobfuscate;
    use support::{ROOT_RELS, RawMember, build_zip};
    const KEY: &str = "{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0}";
    let text = |rpr: &str, text: &str| {
        run(
            family,
            rpr,
            &format!("<w:t xml:space=\"preserve\">{text}</w:t>"),
        )
    };
    let body = format!(
        r#"<w:document {MAIN}><w:body><w:p>{}{}</w:p><w:sectPr>{LETTER}</w:sectPr></w:body></w:document>"#,
        text("", "Upright text, "),
        text("<w:b/>", "bold text"),
    );
    let r = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let font_table = format!(
        r#"<w:fonts {MAIN} {r}><w:font w:name="{family}"><w:family w:val="roman"/><w:embedItalic r:id="rId1" w:fontKey="{KEY}"/><w:embedBoldItalic r:id="rId2" w:fontKey="{KEY}"/></w:font></w:fonts>"#
    );
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/><Override PartName="/word/document.xml" ContentType="{WML}.document.main+xml"/><Override PartName="/word/fontTable.xml" ContentType="{WML}.fontTable+xml"/></Types>"#
    );
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELS}/fontTable" Target="fontTable.xml"/></Relationships>"#
    );
    let font_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELS}/font" Target="fonts/font1.odttf"/><Relationship Id="rId2" Type="{RELS}/font" Target="fonts/font2.odttf"/></Relationships>"#
    );
    let embedded = |style| deobfuscate(&styled(font(SERIF), family, style), KEY).unwrap();
    let (italic, bold_italic) = (embedded("Italic"), embedded("Bold Italic"));
    let members = [
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", body.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/fontTable.xml", font_table.as_bytes()),
        RawMember::new("word/_rels/fontTable.xml.rels", font_rels.as_bytes()),
        RawMember::new("word/fonts/font1.odttf", &italic),
        RawMember::new("word/fonts/font2.odttf", &bold_italic),
    ];
    Document::open_bytes(&build_zip(&members), &Limits::default()).unwrap()
}

#[test]
fn a_strict_pdf_draws_a_document_that_embeds_only_italic_faces_and_notes_them() {
    let document = embedding_italics_only("Zentarq Serif");
    let mut strict = PdfOptions::default();
    strict.strict = true;
    let (_, report) = render(&document, &strict).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let notes: Vec<&str> = report.notes.iter().map(|n| n.code).collect();
    assert_eq!(
        notes,
        [
            "pdf_font_upright_from_italic",
            "pdf_font_upright_from_italic"
        ]
    );
}

const ZERO_WIDTH: [char; 5] = ['\u{200B}', '\u{2060}', '\u{FEFF}', '\u{200C}', '\u{200D}'];

#[test]
fn the_five_zero_width_characters_draw_with_no_warning_in_text_and_alone_in_a_cell() {
    for (family, path) in [("Liberation Mono", MONO), ("Liberation Serif", SERIF)] {
        let fonts = fonts(&[path, INTER]);
        let body = |inside: &str, alone: &str| {
            format!(
                "{}<table><tr><td>{}</td><td>{}</td></tr></table>{}",
                para(family, &format!("Signed{inside}here")),
                para(family, "Signed"),
                para(family, alone),
                para(family, alone),
            )
        };
        let plain = records_for(&html(&body("", "x")), &fonts, PDF).0;
        let geometry = |lines: &[docrs::layout::LineRecord]| {
            lines
                .iter()
                .map(|l| (l.page, l.y, l.height))
                .collect::<Vec<_>>()
        };
        for ch in ZERO_WIDTH {
            let ch = ch.to_string();
            let document = html(&body(&ch, &ch));
            let (bytes, report) = render(&document, &options(&fonts)).unwrap();
            qpdf_check("zero-width.pdf", &bytes);
            let name = format!("{family} {ch:?}");
            assert_eq!(codes(&report), [], "{name}");
            let lines = records_for(&document, &fonts, PDF).0;
            assert_eq!(geometry(&lines), geometry(&plain), "{name}");
            assert_eq!(lines[0].width, plain[0].width, "{name}");
        }
    }
}

#[test]
fn a_long_word_breaks_after_u200b_and_u200c_as_in_word_but_not_after_u2060() {
    let fonts = fonts(&[MONO]);
    let half = "m".repeat(40);
    let first_line = |ch: char| {
        let document = html(&para("Liberation Mono", &format!("{half}{ch}{half}")));
        records_for(&document, &fonts, PDF).0[0].text.clone()
    };
    for ch in ['\u{200B}', '\u{200C}'] {
        assert_eq!(first_line(ch).trim_end_matches(ch), half);
    }
    for ch in ['\u{2060}', '\u{FEFF}', '\u{200D}'] {
        assert!(first_line(ch).len() > half.len() + 1, "U+{:04X}", ch as u32);
    }
}

#[test]
fn u200d_and_ufeff_keep_a_hyphen_from_ending_the_line_and_u2060_does_not() {
    let fonts = fonts(&[MONO]);
    let half = "m".repeat(40);
    let first_line = |joiner: &str| {
        let text = format!("{half}-{joiner}{half}");
        let document = html(&para("Liberation Mono", &text));
        records_for(&document, &fonts, PDF).0[0].text.clone()
    };
    assert_eq!(first_line(""), format!("{half}-"));
    assert_eq!(first_line("\u{2060}"), format!("{half}-"));
    for joiner in ["\u{200D}", "\u{FEFF}"] {
        assert!(first_line(joiner).len() > half.len() + 4, "{joiner:?}");
    }
}

#[test]
fn a_visible_character_no_face_maps_still_refuses_beside_zero_width_ones() {
    let document = html(&para("Liberation Serif", "Signed\u{200B}\u{2060} \u{2318}"));
    let error = render(&document, &options(&fonts(&[SERIF]))).unwrap_err();
    assert_eq!(error.reason(), "pdf_glyph_missing");
    assert_eq!(error.message(), "no font draws U+2318 (Liberation Serif)");
}

fn actual_text_spans(pdf: &Pdf) -> Vec<String> {
    let mut spans = Vec::new();
    for page in pdf.pages().unwrap() {
        let content = pdf.stream_data(pdf.get(page, "Contents")).unwrap();
        let mut open = None;
        for op in tokenize_content(&content).unwrap() {
            match (op.operator.as_str(), op.operands.as_slice()) {
                ("BDC", [Value::Name(tag), Value::Dict(dict)]) if tag == "Span" => {
                    let Value::Str(bytes) = &dict["ActualText"] else {
                        panic!("ActualText must be a string");
                    };
                    assert_eq!(&bytes[..2], &[0xFE, 0xFF]);
                    let (units, remainder) = bytes[2..].as_chunks::<2>();
                    assert!(remainder.is_empty());
                    let utf16 = units.iter().copied().map(u16::from_be_bytes);
                    let text = char::decode_utf16(utf16)
                        .collect::<Result<String, _>>()
                        .unwrap();
                    assert!(open.replace((text, 0)).is_none());
                }
                ("TJ", _) => {
                    if let Some((_, glyphs)) = &mut open {
                        *glyphs += 1;
                    }
                }
                ("EMC", _) => {
                    let (text, glyphs) = open.take().expect("EMC must close a span");
                    assert_eq!(glyphs, 1);
                    spans.push(text);
                }
                ("ET", _) => assert!(open.is_none()),
                _ => {}
            }
        }
        assert!(open.is_none());
    }
    spans
}

#[test]
fn actual_text_keeps_both_variation_selectors_and_the_full_joined_keycap() {
    let document = html(&para("Aptos", "✅️ ⚠︎ 1️⃣"));
    let (bytes, _) = render(&document, &options(&morx_emoji(true))).unwrap();
    qpdf_check("actual-text.pdf", &bytes);
    let pdf = Pdf::parse(&bytes).unwrap();
    assert_eq!(actual_text_spans(&pdf), ["✅️", "⚠︎", "1️⃣"]);
}

#[test]
fn emoji_followed_by_variation_selector_keeps_its_advance_and_following_space_position() {
    let bitmap_fonts = morx_emoji(true);
    let outline_fonts = emoji_aliased(vec![aptos()]);
    for (fonts, text, copied, emoji) in [
        (&bitmap_fonts, "1️⃣ Fees", "1⃣ Fees", "1⃣"),
        (&outline_fonts, "⚠️ Review", "⚠ Review", "⚠"),
    ] {
        let document = html(&para("Aptos", text));
        let mut strict = options(fonts);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "{text}");
        let pdf = Pdf::parse(&bytes).unwrap();
        let fonts = page_fonts(&pdf, pdf.pages().unwrap()[0]);
        let drawn = glyphs(&pdf).concat();
        let head = drawn.iter().find(|g| g.text == emoji).unwrap();
        let space = drawn.iter().find(|g| g.text == " ").unwrap();
        let font = &fonts[&head.font];
        let cid = font
            .texts
            .iter()
            .find(|(_, t)| t.as_str() == emoji)
            .unwrap()
            .0;
        let advance = NOTO_EMOJI_ADVANCE * 1000.0;
        assert!((font.widths[cid] - advance).abs() < 1.0, "{text}");
        assert!((space.x - head.x - advance * 0.011).abs() < 1e-3, "{text}");
        assert_eq!(space.y, head.y);
        assert_eq!(
            drawn.iter().map(|g| g.text.as_str()).collect::<String>(),
            copied
        );
    }
}

const ENGLAND_TAGS: &str = "\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";

fn pdfjs_four_copy(drawn: &[Glyph]) -> String {
    drawn
        .iter()
        .filter(|g| !g.text.ends_with(['\u{200D}', '\u{E007F}']))
        .map(|g| g.text.as_str())
        .collect::<String>()
        .replace('\0', "")
}

#[test]
fn tag_flag_and_following_space_survive_pdfjs_four_format_mark_filter() {
    let flag = format!("🏴{ENGLAND_TAGS}");
    let text = format!("{flag} England won.");
    let mut map = emoji_mapping();
    map.push((0x1F3F4, glyph_of(&font(EMOJI), CHECK)));
    let emoji = replaced(font(EMOJI), b"cmap", &cmap(&map));
    let fonts = set(vec![aptos(), emoji], |builder| {
        builder.alias("Apple Color Emoji", "Noto Emoji");
    });
    let (bytes, _, _) = pdf(&html(&para("Aptos", &text)), &options(&fonts));
    let pdf = Pdf::parse(&bytes).unwrap();
    let drawn = glyphs(&pdf).concat();
    assert_eq!(pdfjs_four_copy(&drawn), text);
    assert_eq!(drawn[0].text, "🏴");
    assert_eq!(drawn[1].text, format!("{ENGLAND_TAGS} "));
    assert!((drawn[1].x - drawn[0].x - NOTO_EMOJI_ADVANCE * 11.0).abs() < 1e-3);
    assert!(drawn.iter().all(|g| g.y == drawn[0].y));
    assert_eq!(actual_text_spans(&pdf), [flag.as_str(), " "]);

    let document = html(&para("Aptos", &flag));
    let (bytes, _) = render(&document, &options(&fonts)).unwrap();
    let pdf = Pdf::parse(&bytes).unwrap();
    assert_eq!(pdfjs_four_copy(&glyphs(&pdf).concat()), flag);
    assert_eq!(actual_text_spans(&pdf), [flag.as_str(), ""]);
}

fn with_test_advances(font: Vec<u8>, overrides: &[(u16, f64)]) -> Vec<u8> {
    let table = |tag: &[u8; 4]| {
        let record = font[12..]
            .as_chunks::<16>()
            .0
            .iter()
            .take(u16::from_be_bytes(font[4..6].try_into().unwrap()) as usize)
            .find(|record| &record[..4] == tag)
            .unwrap();
        let start = u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize;
        let length = u32::from_be_bytes(record[12..16].try_into().unwrap()) as usize;
        &font[start..start + length]
    };
    let upem = f64::from(u16::from_be_bytes(
        table(b"head")[18..20].try_into().unwrap(),
    ));
    let mut hhea = table(b"hhea").to_vec();
    let hmtx = table(b"hmtx");
    let count = glyph_count(&font) as u16;
    let long = u16::from_be_bytes(hhea[34..36].try_into().unwrap());
    hhea[34..36].copy_from_slice(&count.to_be_bytes());
    let advances: Vec<_> = (0..count)
        .flat_map(|glyph| {
            let at = usize::from(glyph.min(long - 1)) * 4;
            let advance = overrides.iter().find(|&&(g, _)| g == glyph).map_or_else(
                || u16::from_be_bytes(hmtx[at..at + 2].try_into().unwrap()),
                |&(_, points)| (points * upem / 12.0).round() as u16,
            );
            let lsb = if glyph < long {
                usize::from(glyph) * 4 + 2
            } else {
                usize::from(long) * 4 + usize::from(glyph - long) * 2
            };
            [
                advance.to_be_bytes(),
                hmtx[lsb..lsb + 2].try_into().unwrap(),
            ]
            .concat()
        })
        .collect();
    replaced(replaced(font, b"hhea", &hhea), b"hmtx", &advances)
}

#[test]
fn ballot_neighbours_match_word_widths_across_selectors_spaces_and_runs() {
    let base = with_test_advances(
        aptos(),
        &[
            ('A', 7.07),
            ('B', 7.25),
            (' ', 2.44),
            ('D', 8.00),
            ('o', 6.50),
            ('n', 6.50),
            ('e', 6.79),
            ('P', 9.00),
            ('Q', 9.67),
            ('R', 9.67),
        ]
        .map(|(ch, size)| (glyph_of(&aptos(), ch), size)),
    );
    let face = docrs::layout::Face::parse_file(&base).remove(0);
    let mut map: Vec<_> = "AB Done"
        .chars()
        .map(|ch| (ch as u32, face.glyph(ch).unwrap()))
        .collect();
    map.extend(
        [('☑', 'P'), ('☐', 'Q'), ('☒', 'R')]
            .map(|(box_ch, glyph)| (box_ch as u32, face.glyph(glyph).unwrap())),
    );
    let base = replaced(base, b"cmap", &cmap(&map));

    let emoji = font(EMOJI);
    let emoji = with_test_advances(
        emoji.clone(),
        &(2..glyph_count(&emoji) as u16)
            .map(|glyph| (glyph, 12.0))
            .collect::<Vec<_>>(),
    );
    let glyph = glyph_of(&emoji, CHECK);
    let mut map: Vec<_> = emoji_mapping()
        .into_iter()
        .filter(|&(code, _)| !matches!(code, 0x2611 | 0x2764 | 0x1F600))
        .collect();
    map.extend([0x2611, 0x2764, 0x1F600].map(|code| (code, glyph)));
    let emoji = replaced(emoji, b"cmap", &cmap(&map));
    let emoji = replaced(emoji, b"GSUB", &emoji_gsub(&ccmp_lookups(), &[0, 1]));
    let fonts = set(vec![base, emoji], |builder| {
        builder.alias("Apple Color Emoji", "Noto Emoji");
    });

    let rows = [
        ("❤️☑️ Done", 51.23),
        ("A❤️☑️B", 35.32),
        ("A😀❤️☑️B", 47.32),
        ("A❤️☑️😀B", 50.32),
        ("A❤️☑️ 😀B", 49.76),
        ("A❤️☑️ B😀", 49.76),
        ("A☑️😀B", 38.32),
        ("A😀☑️B", 38.32),
        ("☑️❤️ Done", 54.23),
        ("❤️☑️❤️ Done", 66.23),
        ("A❤️ ☑️😀B", 52.76),
        ("A❤️☑😀B", 50.32),
        ("A❤️☑️⚠️B", 50.32),
        ("A⚠️☑️B", 35.32),
        ("A😀❤️☑️👍🏽👨‍👩‍👧🇲🇳1️⃣B", 98.32),
        ("A❤️|☑️|😀B", 50.32),
        ("A❤️|^☑️|😀B", 50.32),
        ("❤️☑️ Done", 51.23),
        ("A❤️☑️😀B", 50.32),
        ("A❤️☑️B", 35.32),
        ("A❤️☑️☑️B", 44.32),
        ("A❤️☑️❤️☑️B", 59.32),
        ("A❤️☑️☑️❤️B", 62.32),
        ("A❤️☑️\u{200D}☑️B", 47.32),
        ("A❤️☑️", 28.07),
        ("A❤️☑️☐☒B", 54.66),
        ("❤️", 12.00),
        ("^☑", 12.00),
    ];
    let mut xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#.to_string();
    for (row, _) in rows {
        xml.push_str("<w:p>");
        for run in row.split('|') {
            let (family, text) = run
                .strip_prefix('^')
                .map_or(("Aptos", run), |text| ("MS Gothic", text));
            xml.push_str(&format!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}" w:eastAsia="{family}" w:cs="{family}"/><w:sz w:val="24"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#,
            ));
        }
        xml.push_str("</w:p>");
    }
    xml.push_str("</w:body></w:document>");
    let bytes = support::minimal_package_with(&xml);
    let document = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let lines = records_for(&document, &fonts, PDF).0;
    assert_eq!(lines.len(), rows.len());
    for (index, (line, (row, word))) in lines.iter().zip(rows).enumerate() {
        let want = if index == 23 { word - 3.0 } else { word };
        assert!(
            (line.width - want).abs() < 0.025,
            "row {} ({row}): {} vs {want}",
            index + 1,
            line.width
        );
    }
}

#[test]
fn sticky_emoji_font_follows_words_neighbour_rule_for_ballot_box_and_keeps_explicit_ms_gothic() {
    let check_glyph = glyph_of(&font(EMOJI), CHECK);
    let mut emoji_map = emoji_mapping();
    for code in [0x2611, 0x2764, 0x26A0, 0x1F600] {
        if !emoji_map.iter().any(|&(c, _)| c == code) {
            emoji_map.push((code, check_glyph));
        }
    }
    let emoji = replaced(font(EMOJI), b"cmap", &cmap(&emoji_map));
    let emoji = with_sbix(emoji, logo());
    let text_with_ballot = {
        let mut map = Vec::new();
        let face = docrs::layout::Face::parse_file(&aptos()).remove(0);
        for ch in [' ', 'A', 'B', 'D', 'o', 'n', 'e'] {
            map.push((ch as u32, face.glyph(ch).unwrap()));
        }
        map.push((0x2611, face.glyph('D').unwrap()));
        replaced(aptos(), b"cmap", &cmap(&map))
    };
    let fonts = set(vec![text_with_ballot, emoji.clone()], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    });

    for (line, colour) in [
        ("A\u{1F600}\u{2611}\u{FE0F}B", true),
        ("A\u{2611}\u{FE0F}\u{1F600}B", true),
        ("A\u{2764}\u{FE0F}\u{2611}\u{FE0F}\u{1F600}B", true),
        ("A\u{2764}\u{FE0F}\u{2611}\u{FE0F}B", false),
        ("A\u{26A0}\u{FE0F}\u{2611}\u{FE0F}B", false),
        ("A\u{1F600}\u{2764}\u{FE0F}\u{2611}\u{FE0F}B", false),
        ("A\u{2764}\u{FE0F}\u{2611}\u{FE0F} \u{1F600}B", false),
        ("\u{2611}\u{FE0F} Done", false),
    ] {
        let document = html(&para("Aptos", line));
        let mut strict = options(&fonts);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "{line}");
        assert!(
            !report
                .fonts
                .iter()
                .any(|f| f.requested_family.eq_ignore_ascii_case("MS Gothic")),
            "{line}: {:?}",
            report.fonts
        );
        let pdf = Pdf::parse(&bytes).unwrap();
        let drawn = glyphs(&pdf).concat();
        let letter = drawn
            .iter()
            .find(|g| g.text == "A" || g.text == "D")
            .unwrap();
        let ballot = drawn.iter().find(|g| g.text == "\u{2611}").unwrap();
        assert_eq!(
            ballot.font != letter.font,
            colour,
            "{line}: expected colour={colour}, ballot={} letter={}",
            ballot.font,
            letter.font
        );
    }

    let explicit_gothic = support::minimal_package_with(concat!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Aptos" w:hAnsi="Aptos"/></w:rPr><w:t>A&#x2764;&#xFE0F;</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="MS Gothic" w:eastAsia="MS Gothic" w:hAnsi="MS Gothic" w:cs="MS Gothic"/></w:rPr><w:t>&#x2611;&#xFE0F;</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Aptos" w:hAnsi="Aptos"/></w:rPr><w:t>&#x1F600;B</w:t></w:r>"#,
        r#"</w:p></w:body></w:document>"#,
    ));
    let document = Document::open_bytes(&explicit_gothic, &Limits::default()).unwrap();
    let mut strict = options(&fonts);
    strict.strict = true;
    let (bytes, report) = render(&document, &strict).unwrap();
    assert_eq!(
        codes(&report),
        [],
        "explicit MS Gothic box with FE0F warns nothing"
    );
    let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
    let ballot = drawn.iter().find(|g| g.text == "\u{2611}").unwrap();
    assert!(
        built_in(&ballot.font),
        "explicit MS Gothic stays monochrome: {}",
        ballot.font
    );

    let text_without_ballot = set(vec![aptos(), emoji], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    });
    for line in [
        "\u{2764}\u{FE0F}\u{2611}\u{FE0F} Done",
        "\u{2764}\u{FE0F} \u{2611}\u{FE0F} Done",
        "\u{2611}\u{FE0F} Done",
    ] {
        let document = html(&para("Aptos", line));
        let mut strict = options(&text_without_ballot);
        strict.strict = true;
        let (bytes, report) = render(&document, &strict).unwrap();
        assert_eq!(codes(&report), [], "missing ballot in text font: {line}");
        let drawn = glyphs(&Pdf::parse(&bytes).unwrap()).concat();
        let letter = drawn.iter().find(|g| g.text == "D").unwrap();
        let ballot = drawn.iter().find(|g| g.text == "\u{2611}").unwrap();
        assert_ne!(ballot.font, letter.font, "{line}: drawn in colour");
    }
}

#[test]
fn keycap_with_mapped_zero_width_selector_retries_ccmp_and_keeps_all_three_scalars_in_actual_text()
{
    let mut map = emoji_mapping();
    let selector_glyph = glyph_of(&font(EMOJI), ' ');
    map.push((0xFE0F, selector_glyph));
    let ccmp_with_selector = replaced(font(EMOJI), b"cmap", &cmap(&map));
    let ccmp_with_selector = replaced(
        ccmp_with_selector,
        b"GSUB",
        &emoji_gsub(&ccmp_lookups(), &[0, 1]),
    );
    let fonts = set(vec![aptos(), ccmp_with_selector], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    });
    let document = html(&para("Aptos", "1\u{FE0F}\u{20E3} Fees"));
    let mut strict = options(&fonts);
    strict.strict = true;
    let (bytes, report) = render(&document, &strict).unwrap();
    assert_eq!(
        codes(&report),
        [],
        "mapped U+FE0F must not block ccmp keycap ligature"
    );
    let pdf = Pdf::parse(&bytes).unwrap();
    let copied: String = glyphs(&pdf)
        .concat()
        .iter()
        .map(|g| g.text.as_str())
        .collect();
    assert_eq!(copied, "1\u{20E3} Fees");
    assert_eq!(actual_text_spans(&pdf), ["1️⃣"]);

    let without_ccmp = replaced(font(EMOJI), b"cmap", &cmap(&map));
    let unjoined_fonts = set(vec![aptos(), without_ccmp], |b| {
        b.alias("Apple Color Emoji", "Noto Emoji");
    });
    let (_, unjoined_report) = render(&document, &options(&unjoined_fonts)).unwrap();
    assert!(
        unjoined_report
            .warnings
            .iter()
            .any(|w| w.code == "pdf_text_unsupported" && w.subject == "combining marks"),
        "unjoined keycap still warns: {:?}",
        unjoined_report.warnings
    );
}
