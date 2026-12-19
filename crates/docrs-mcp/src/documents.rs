use std::path::{Path, PathBuf};

use docrs::layout::{FontSet, LayoutTarget, LineRecord, Record};
use docrs::markdown::{InputFormat, MarkdownOptions, MarkdownReport};
use docrs::pdf::{PdfOptions, PdfReport, UsedFont};
use docrs::txn::Txn;
use docrs::xml::NodeId;
use docrs::{Document, Limits, Tolerance};

use crate::edit;
use crate::failure::{Failure, Outcome};
use crate::fonts::Fonts;

pub struct Source {
    pub text: String,
    pub format: InputFormat,
    pub images: PathBuf,
}

#[derive(Default)]
pub struct Settings {
    pub template: Option<PathBuf>,
    pub toc: Option<bool>,
    pub page_numbers: bool,
    pub strict: bool,
}

pub struct Built {
    pub document: Document,
    pub report: MarkdownReport,
}

pub struct Drawn {
    pub pdf: Vec<u8>,
    pub report: PdfReport,
    pub fonts: FontSet,
}

pub fn read_source(path: &Path) -> Outcome<String> {
    let unreadable = |error| Failure::new("source_unreadable", format!("{error}"));
    let size = std::fs::metadata(path).map_err(unreadable)?.len();
    within_limit(size)?;
    std::fs::read_to_string(path).map_err(unreadable)
}

pub fn within_limit(size: u64) -> Outcome<()> {
    let allowed = Limits::default().max_source_bytes;
    if size > allowed {
        return Err(docrs::Error::limit("max_source_bytes", allowed, size).into());
    }
    Ok(())
}

pub fn read(path: &Path) -> Outcome<Vec<u8>> {
    let unreadable = |error| Failure::new("file_unreadable", format!("{error}"));
    let allowed = Limits::default().max_archive_bytes;
    let size = std::fs::metadata(path).map_err(unreadable)?.len();
    if size > allowed {
        return Err(docrs::Error::limit("max_archive_bytes", allowed, size).into());
    }
    std::fs::read(path).map_err(unreadable)
}

pub fn insert(
    document: &mut Document,
    source: &Source,
    before: Option<NodeId>,
    marker: &str,
    options: MarkdownOptions,
) -> Outcome<MarkdownReport> {
    let placement = edit::place_marker(document, before, marker)?;
    let options = MarkdownOptions {
        placement,
        resource_dir: Some(source.images.clone()),
        figure_captions: source.format == InputFormat::Markdown,
        title_block: false,
        set_properties: false,
        ..options
    };
    Ok(docrs::markdown::insert_piece(
        document,
        &source.text,
        source.format,
        &options,
    )?)
}

pub fn open(path: &Path) -> Outcome<(Document, Vec<String>)> {
    Ok(Document::open_path_with(
        path,
        &Limits::default(),
        Tolerance::word(),
    )?)
}

pub fn build(source: &Source, settings: &Settings, fonts: &Fonts) -> Outcome<Built> {
    let built = convert(source, settings, &FontSet::default())?;
    let unmeasured = built
        .report
        .toc
        .as_ref()
        .is_some_and(|toc| !toc.missing_fonts.is_empty());
    if !unmeasured {
        return Ok(built);
    }
    let used = docrs::pdf::used_fonts(&built.document)?;
    convert(source, settings, &fonts.for_used(&used, false))
}

fn convert(source: &Source, settings: &Settings, fonts: &FontSet) -> Outcome<Built> {
    let mut document = match &settings.template {
        Some(path) => open(path)?.0,
        None => Document::new_with(&Limits::default())?,
    };
    let options = MarkdownOptions {
        resource_dir: Some(source.images.clone()),
        toc: settings.toc,
        page_numbers: settings.page_numbers,
        strict: settings.strict,
        figure_captions: source.format == InputFormat::Markdown,
        ..MarkdownOptions::default()
    };
    let report = docrs::markdown::insert_source_with(
        &mut document,
        &source.text,
        source.format,
        &options,
        fonts,
    )?;
    Ok(Built { document, report })
}

pub fn draw(document: &Document, fonts: &Fonts, strict: bool) -> Outcome<Drawn> {
    let used = docrs::pdf::used_fonts(document)?;
    match draw_with(document, fonts, &used, false, strict) {
        Err(error) if error.reason() == "pdf_glyph_missing" => {
            Ok(draw_with(document, fonts, &used, true, strict)?)
        }
        result => Ok(result?),
    }
}

fn draw_with(
    document: &Document,
    fonts: &Fonts,
    used: &[UsedFont],
    every_symbol: bool,
    strict: bool,
) -> docrs::Result<Drawn> {
    let mut options = PdfOptions::default();
    options.fonts = fonts.for_used(used, every_symbol);
    options.strict = strict;
    let (pdf, report) = docrs::pdf::render(document, &options)?;
    Ok(Drawn {
        pdf,
        report,
        fonts: options.fonts,
    })
}

pub fn lines(document: &Document, fonts: &FontSet) -> Outcome<Vec<LineRecord>> {
    let txn = Txn::new(document);
    let main = document.package().main_part_name().to_string();
    let mut lines = Vec::new();
    docrs::layout::records_for(
        &txn,
        &main,
        fonts,
        LayoutTarget::Pdf {
            allow_unembedded: false,
        },
        |_, _| Ok(()),
        |record| {
            if let Record::Line(line) = record {
                lines.push(line);
            }
            Ok(())
        },
    )?;
    Ok(lines)
}
