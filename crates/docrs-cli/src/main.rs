mod commands;
mod contents;
mod edit;
mod fingerprint;
#[cfg(test)]
mod fingerprint_tests;
mod fonts;
mod images;
mod paragraphs;
#[cfg(test)]
mod stories_tests;
mod stream;

use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use docrs::{Error, ErrorKind};

#[derive(Parser)]
#[command(
    name = "docrs",
    version,
    about = "Preservation-first DOCX inspection and safe editing"
)]
struct Cli {
    /// Emit machine-readable JSON (schema_version 1).
    #[arg(long, global = true)]
    json: bool,
    /// Use the trusted-input resource profile instead of the default budgets.
    #[arg(long, global = true)]
    trusted: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Classify a file before opening it (never fails on bad input).
    Diagnose {
        /// File to diagnose.
        file: std::path::PathBuf,
    },
    /// Part-by-part semantic diff of two packages.
    Diff {
        /// First package.
        a: std::path::PathBuf,
        /// Second package.
        b: std::path::PathBuf,
    },
    /// Every block of every story, plus blind-region counts.
    Outline {
        /// Input package.
        input: std::path::PathBuf,
        /// Text layer: current, original or all.
        #[arg(long, default_value = "current")]
        view: String,
    },
    /// Locate text (exact by default) across every story.
    Find {
        /// Input package.
        input: std::path::PathBuf,
        /// Text to find.
        text: String,
        /// Use normalized (case/typography/whitespace-folded) matching.
        #[arg(long)]
        normalized: bool,
        /// Text layer: current, original or all.
        #[arg(long, default_value = "current")]
        view: String,
        /// Restrict to one story (e.g. word/document.xml).
        #[arg(long)]
        story: Option<String>,
    },
    /// Replace one exact occurrence (or all with --all) and save atomically.
    Replace {
        /// Input package.
        input: std::path::PathBuf,
        /// Text to find.
        #[arg(long)]
        find: String,
        /// Replacement text.
        #[arg(long = "with")]
        with_text: String,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Replace every match (per-match refusals are reported).
        #[arg(long)]
        all: bool,
        /// Use normalized matching.
        #[arg(long)]
        normalized: bool,
        /// Select the nth match (1-based) instead of requiring uniqueness.
        #[arg(long, conflicts_with = "all")]
        nth: Option<usize>,
        /// Restrict to one story.
        #[arg(long)]
        story: Option<String>,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Unified diff of visible block text between two documents.
    TextDiff {
        /// First document.
        a: std::path::PathBuf,
        /// Second document.
        b: std::path::PathBuf,
        /// Text layer: current, original or all.
        #[arg(long, default_value = "current")]
        view: String,
    },
    /// What accepting every pending revision would change (original vs current).
    Pending {
        /// Input document.
        input: std::path::PathBuf,
    },
    /// Produce a verified tracked-changes redline turning ORIGINAL into REVISED.
    Compare {
        /// Original document.
        original: std::path::PathBuf,
        /// Revised document.
        revised: std::path::PathBuf,
        /// Revision author.
        #[arg(long)]
        author: String,
        /// Revision date (ISO 8601 with zone; default now).
        #[arg(long)]
        date: Option<String>,
        /// Use whole-block granularity instead of word level.
        #[arg(long)]
        block: bool,
        /// Resolve pending input revisions first: accept or reject.
        #[arg(long)]
        materialize: Option<String>,
        /// Proceed despite Restrict Editing on the original (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
        /// Output path for the redline.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Pending tracked changes, in document order.
    Revisions {
        /// Input document.
        input: std::path::PathBuf,
    },
    /// Accept or reject every pending revision (optionally one author's).
    Resolve {
        /// Input document.
        input: std::path::PathBuf,
        /// Accept the revisions.
        #[arg(long, conflicts_with = "reject", required_unless_present = "reject")]
        accept: bool,
        /// Reject the revisions.
        #[arg(long)]
        reject: bool,
        /// Only revisions by this author.
        #[arg(long)]
        author: Option<String>,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Append SOURCE's body (styles, numbering, media, links, bookmarks reconciled).
    Append {
        /// Destination document.
        input: std::path::PathBuf,
        /// Document whose body is appended.
        source: std::path::PathBuf,
        /// Style reconciliation: match_by_name or import_renamed.
        #[arg(long, default_value = "match_by_name")]
        styles: String,
        /// Section start: new_page or continuous.
        #[arg(long, default_value = "new_page")]
        section: String,
        /// Letterhead: destination or source.
        #[arg(long, default_value = "destination")]
        headers: String,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Copy a range of SOURCE's body blocks after the paragraph containing --anchor.
    InsertFrom {
        /// Destination document.
        input: std::path::PathBuf,
        /// Document the blocks come from.
        source: std::path::PathBuf,
        /// Exact text in the source paragraph that starts the range.
        #[arg(long)]
        start: String,
        /// Exact text in the destination paragraph to insert after.
        #[arg(long)]
        anchor: String,
        /// Exact text in the source paragraph that ends the range.
        #[arg(long, conflicts_with = "count")]
        end: Option<String>,
        /// Number of blocks to copy when there is no --end.
        #[arg(long, default_value_t = 1)]
        count: i64,
        /// Leave out the start block.
        #[arg(long)]
        exclude_start: bool,
        /// Leave out the end block (requires --end).
        #[arg(long, requires = "end")]
        exclude_end: bool,
        /// Style reconciliation: match_by_name or import_renamed.
        #[arg(long, default_value = "match_by_name")]
        styles: String,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Add Markdown, HTML or TipTap JSON to a document: at the end, or
    /// before or after a block (a paragraph or table of the body). The new
    /// text takes the look of the text around it.
    Insert {
        /// Input document.
        input: std::path::PathBuf,
        /// What to add (`-` reads standard input).
        source: std::path::PathBuf,
        /// Source format: markdown, html or tiptap (default: html for
        /// .html/.htm files, tiptap for .json, else markdown).
        #[arg(long)]
        from: Option<String>,
        /// Put it before this block: text the block holds, or its number in
        /// `docrs outline`, as #12.
        #[arg(long, value_name = "BLOCK")]
        before: Option<String>,
        /// Put it after this block.
        #[arg(long, value_name = "BLOCK", conflicts_with = "before")]
        after: Option<String>,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Delete a block (a paragraph or table of the body), or every block
    /// from one to another.
    Delete {
        /// Input document.
        input: std::path::PathBuf,
        /// The block: text it holds, or its number in `docrs outline`, as #12.
        #[arg(long, value_name = "BLOCK")]
        from: String,
        /// The last block to delete (default: only --from).
        #[arg(long, value_name = "BLOCK")]
        to: Option<String>,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Move a block (a paragraph or table of the body), or every block from
    /// one to another, unchanged: before or after a block, or to the end.
    Move {
        /// Input document.
        input: std::path::PathBuf,
        /// The block: text it holds, or its number in `docrs outline`, as #12.
        #[arg(long, value_name = "BLOCK")]
        from: String,
        /// The last block to move (default: only --from).
        #[arg(long, value_name = "BLOCK")]
        to: Option<String>,
        /// Put it before this block: text the block holds, or its number in
        /// `docrs outline`, as #12.
        #[arg(long, value_name = "BLOCK")]
        before: Option<String>,
        /// Put it after this block.
        #[arg(long, value_name = "BLOCK", conflicts_with = "before")]
        after: Option<String>,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Add a row to a table, formatted as the row above it.
    AddRow {
        /// Input document.
        input: std::path::PathBuf,
        /// The text of each cell, in order.
        #[arg(required = true, allow_negative_numbers = true)]
        values: Vec<String>,
        /// The row above: text it holds, as in one cell or as "Pen | 1".
        #[arg(long, value_name = "ROW")]
        after: String,
        /// The table, when more than one holds that text: text it holds, or
        /// its number in `docrs outline`, as #12.
        #[arg(long, value_name = "BLOCK")]
        table: Option<String>,
        /// Output path (may equal the input).
        #[arg(long)]
        out: std::path::PathBuf,
        /// Proceed despite Restrict Editing (the setting is kept).
        #[arg(long)]
        acknowledge_protection: bool,
    },
    /// Convert Markdown into a .docx styled by a reference document.
    FromMarkdown {
        #[command(flatten)]
        source: ConvertArgs,
        /// Source format: markdown, html or tiptap (default: html for
        /// .html/.htm files, tiptap for .json, else markdown).
        #[arg(long, hide = true)]
        from: Option<String>,
    },
    /// Convert editor HTML into a .docx styled by a reference document.
    FromHtml(ConvertArgs),
    /// Convert TipTap JSON (`editor.getJSON()`) into a .docx styled by a
    /// reference document.
    #[command(visible_alias = "from-tiptap")]
    FromJson(ConvertArgs),
    /// Write a starter reference document showing every Markdown style.
    MarkdownReference {
        /// Output path.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Show which style each Markdown role takes from a reference document.
    MarkdownStyles {
        /// Reference document (default: the bundled blank document).
        reference: Option<std::path::PathBuf>,
        /// Map a style role to an existing style (repeatable).
        #[arg(long = "style", value_name = "ROLE=STYLE")]
        styles: Vec<String>,
        /// Refuse a reference package with irregularities Word tolerates.
        #[arg(long)]
        strict_package: bool,
    },
    /// Estimate where Word for Mac breaks pages: each paragraph's page and
    /// position, headings' pages, fonts measured (JSON).
    Layout {
        /// The .docx file.
        file: std::path::PathBuf,
        #[command(flatten)]
        fonts: FontArgs,
        /// Print every line instead, one JSON object a line: page, its
        /// page_width and page_height, story, x, y, width, height, baseline,
        /// tabs (points from the page's top-left corner), each tab's leader
        /// (its character, first x and count), slack, gaps, last, align, text
        /// and runs (text by look), after one object with the looks and
        /// links. Each table row part on a page is an object with `row` (its
        /// index), page, page_width, page_height, story, x, y,
        /// width, height, first, last, repeat (a repeated header) and cells
        /// (x, width, and the content offsets `from` and `to` on this page).
        /// Experimental.
        #[arg(long)]
        lines: bool,
        /// With --lines, lay out as `docrs pdf` does: --fallback applies,
        /// and a font whose licence forbids embedding is passed over.
        /// Without it, the layout is Word's: a family Word has keeps its
        /// metrics.
        #[arg(long, requires = "lines")]
        pdf: bool,
        /// Print, as JSON, the document's compatibility mode and each
        /// page's lines' tops and heights, what ended the page before, its
        /// first item and the paragraphs at its top and bottom, and its
        /// header and footer instead: their part, the height their
        /// lines take from the header (footer) distance (`room`) and with
        /// their anchored objects and those objects' distances from text
        /// (`extent`); the body area before and after the objects' bands
        /// and the top and bottom of the body's lines on the page
        /// (`body_used`); and every anchored object the PDF painter draws,
        /// in any story: its frame, what it is positioned from, wrap,
        /// distances, whether it is behind text, what it keeps the body out
        /// of and whether it took room. Points from the page's top-left
        /// corner. Holds no document text. Fields: crates/docrs-cli/README.md.
        /// Experimental.
        #[arg(long, conflicts_with = "lines")]
        stories: bool,
        /// With --stories, add each line's letter count and a fingerprint
        /// of its normalised text: HMAC-SHA-256 keyed with this file's
        /// bytes (16 or more), its first 16 hex digits. Neither the text
        /// nor the salt is printed. Normalisation, and the tool that
        /// fingerprints a PDF's lines the same way: crates/docrs-cli/README.md.
        #[arg(long, value_name = "SALT_FILE", requires = "stories")]
        line_fingerprints: Option<std::path::PathBuf>,
    },
    /// What a conversion will take from a reference document: role styles,
    /// lifted branding, the section kept, headers and footers, cover page,
    /// compatibility mode and problems in plain language (JSON).
    MarkdownInspect {
        /// Reference document.
        reference: std::path::PathBuf,
        /// Map a style role to an existing style (repeatable).
        #[arg(long = "style", value_name = "ROLE=STYLE")]
        styles: Vec<String>,
        /// Inspect as for a conversion with page numbers.
        #[arg(long)]
        page_numbers: bool,
        /// Inspect as for a conversion forcing a cover page.
        #[arg(long, conflicts_with = "no_cover_page")]
        cover_page: bool,
        /// Inspect as for a conversion turning a cover page off.
        #[arg(long)]
        no_cover_page: bool,
        /// Refuse a reference package with irregularities Word tolerates.
        #[arg(long)]
        strict_package: bool,
    },
    /// The families and styles font files provide, as a document names them.
    Fonts {
        /// Font files (TTF, OTF, TTC or OTC).
        #[arg(required_unless_present = "font_dirs")]
        files: Vec<std::path::PathBuf>,
        /// The font files in DIR (repeatable), as `--font-dir` reads them.
        #[arg(long = "font-dir", value_name = "DIR")]
        font_dirs: Vec<std::path::PathBuf>,
    },
    /// Export a .docx as PDF (experimental). Text is drawn where the layout
    /// estimate places it, in the document's embedded fonts or those given
    /// with --font and --font-dir; constructs not drawn yet are refused.
    Pdf {
        /// The .docx file.
        input: std::path::PathBuf,
        /// Output path (never the input).
        #[arg(
            long,
            required_unless_present = "preflight",
            conflicts_with = "preflight"
        )]
        out: Option<std::path::PathBuf>,
        /// Also write each page as an image, page-1.png and so on, to DIR
        /// (made if missing; images of the same name are replaced).
        #[arg(long, value_name = "DIR", conflicts_with = "preflight")]
        images: Option<std::path::PathBuf>,
        /// Report what a PDF would leave out or change, without writing one.
        #[arg(long)]
        preflight: bool,
        /// Refuse when the PDF would not show the document faithfully.
        #[arg(long)]
        strict: bool,
        /// Reference a font with no program to embed by name instead of
        /// refusing; viewers without it substitute another.
        #[arg(long)]
        allow_unembedded: bool,
        #[command(flatten)]
        navigation: NavigationArgs,
        #[command(flatten)]
        fonts: FontArgs,
    },
    /// Open and patch-save without edits (byte-identical when unchanged).
    Roundtrip {
        /// Input package.
        input: std::path::PathBuf,
        /// Output path.
        #[arg(long)]
        out: std::path::PathBuf,
    },
}

#[derive(Args)]
struct FontArgs {
    /// A font file: TTF, OTF, TTC or OTC (repeatable). A file that cannot
    /// be read fails the command.
    #[arg(long = "font", value_name = "FILE")]
    fonts: Vec<std::path::PathBuf>,
    /// The .ttf, .otf, .ttc and .otc files in DIR (repeatable). Files that
    /// cannot be read, are over 64 MiB or are not supported fonts are
    /// skipped and listed in `fonts_skipped`.
    #[arg(long = "font-dir", value_name = "DIR")]
    font_dirs: Vec<std::path::PathBuf>,
    /// For a PDF, lay out and draw a family of KIND (serif, sans or mono)
    /// that no font provides in FAMILY, one of the fonts given, and draw in
    /// it what a font lacks (repeatable); the PDF reports it. A common
    /// symbol (check mark, arrow, geometric shape) takes Word for Mac's
    /// cascade first. A .docx's contents page numbers ignore it.
    #[arg(long = "fallback", value_name = "KIND=FAMILY")]
    fallbacks: Vec<String>,
    /// Lay out and draw FAMILY in TO, one of the fonts given (repeatable);
    /// `Apple Color Emoji=Noto Emoji` draws emoji a font lacks in Noto Emoji.
    #[arg(long = "alias", value_name = "FAMILY=TO")]
    aliases: Vec<String>,
    /// Lay out Arial, Times New Roman, Times and Courier New in the
    /// Liberation fonts given, whose advances equal theirs.
    #[arg(long)]
    metric_aliases: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum OutputFormat {
    Docx,
    Pdf,
}

#[derive(Args)]
struct ConvertArgs {
    /// Source file (`-` reads standard input).
    input: std::path::PathBuf,
    /// Reference document supplying styles, lists, page setup, headers
    /// and footers (default: the bundled blank document).
    #[arg(long)]
    reference: Option<std::path::PathBuf>,
    /// Output path.
    #[arg(long)]
    out: std::path::PathBuf,
    /// What to write: docx, or pdf (experimental; text drawn as `docrs pdf`
    /// draws it). Never taken from the output's extension.
    #[arg(long, value_enum, default_value = "docx")]
    format: OutputFormat,
    /// Replace only the body paragraph reading exactly this text.
    #[arg(long, conflicts_with = "append")]
    placeholder: Option<String>,
    /// Append after the reference document's body instead of replacing it.
    #[arg(long)]
    append: bool,
    /// Map a style role to an existing style, e.g. code_block="My Code" (repeatable).
    #[arg(long = "style", value_name = "ROLE=STYLE")]
    styles: Vec<String>,
    /// Refuse when the reference document lacks a style (default: add it).
    #[arg(long)]
    strict_styles: bool,
    /// Refuse instead of warning when something cannot be converted (or,
    /// with --format pdf, drawn) faithfully.
    #[arg(long)]
    strict: bool,
    /// With --format pdf, reference a font with no program to embed by
    /// name instead of refusing.
    #[arg(long)]
    allow_unembedded: bool,
    /// Directory relative image paths resolve against (default: the source file's).
    #[arg(long)]
    resource_path: Option<std::path::PathBuf>,
    /// Add a table of contents (overrides front matter `toc`).
    #[arg(long, conflicts_with = "no_toc")]
    toc: bool,
    /// Never add a table of contents from front matter.
    #[arg(long)]
    no_toc: bool,
    /// Heading levels in the table of contents (1-9).
    #[arg(long)]
    toc_depth: Option<i64>,
    /// Title above the table of contents (default: the title of the reference document's own contents, else Table of Contents)
    #[arg(long)]
    toc_title: Option<String>,
    /// Add N to every heading level (-1 makes `##` a Heading 1).
    #[arg(long, allow_hyphen_values = true, default_value_t = 0)]
    shift_heading_level: i8,
    /// Typographic quotes, dashes and ellipses.
    #[arg(long)]
    smart: bool,
    /// Do not render the front-matter title block.
    #[arg(long)]
    no_title_block: bool,
    /// Do not copy front matter into the document properties.
    #[arg(long)]
    no_properties: bool,
    /// Do not caption stand-alone images with their alt text (HTML and
    /// JSON input never add captions).
    #[arg(long)]
    no_captions: bool,
    /// Ignore the reference's List Bullet / List Number numbering and
    /// use the converter's own list definitions.
    #[arg(long)]
    converter_lists: bool,
    /// Ask Word to update the table of contents on open (it prompts).
    #[arg(long)]
    toc_page_numbers: bool,
    /// Leave the table of contents without the page numbers this
    /// conversion computes by estimating Word's layout.
    #[arg(long)]
    no_toc_numbers: bool,
    /// Add a centred page number footer when the reference has none.
    #[arg(long)]
    page_numbers: bool,
    /// Keep the reference's first page as a cover: the content starts on
    /// page 2 (default: only when a cover is detected).
    #[arg(long, conflicts_with = "no_cover_page")]
    cover_page: bool,
    /// Start the content on page 1, turning a detected cover's distinct
    /// first page off.
    #[arg(long)]
    no_cover_page: bool,
    /// Proceed despite Restrict Editing on the reference (the setting is kept).
    #[arg(long)]
    acknowledge_protection: bool,
    /// Refuse a reference package with irregularities Word tolerates
    /// (Office `[trash]` members, data in a ZIP directory entry) instead
    /// of setting them aside.
    #[arg(long)]
    strict_package: bool,
    #[command(flatten)]
    navigation: NavigationArgs,
    #[command(flatten)]
    fonts: FontArgs,
}

#[derive(Args)]
struct NavigationArgs {
    /// With PDF output: no bookmarks of the headings.
    #[arg(long)]
    no_outline: bool,
    /// With PDF output: no clickable links, and no destinations for the
    /// document's bookmarks.
    #[arg(long)]
    no_links: bool,
}

fn exit_code(err: &Error) -> u8 {
    match err.kind() {
        ErrorKind::Refusal(_) => 3,
        ErrorKind::InvalidArgument => 2,
        ErrorKind::ResourceLimit => 4,
        ErrorKind::Io => 5,
        ErrorKind::Internal => 70,
    }
}

fn main() -> ExitCode {
    let json = std::env::args_os().any(|arg| arg == "--json");
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => return usage_error(err, json),
    };
    let limits = if cli.trusted {
        docrs::Limits::trusted()
    } else {
        docrs::Limits::default()
    };
    match guarded(|| commands::run(&cli.command, &limits, cli.json)) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            if cli.json {
                println!("{}", err.to_json());
            } else {
                eprintln!("docrs: {err}");
            }
            ExitCode::from(exit_code(&err))
        }
    }
}

fn usage_error(err: clap::Error, json: bool) -> ExitCode {
    use clap::error::ErrorKind as Clap;
    if !json || matches!(err.kind(), Clap::DisplayHelp | Clap::DisplayVersion) {
        err.exit();
    }
    let reason = match err.kind() {
        Clap::UnknownArgument => "unknown_argument",
        Clap::InvalidSubcommand => "unknown_command",
        Clap::MissingRequiredArgument => "missing_argument",
        Clap::MissingSubcommand | Clap::DisplayHelpOnMissingArgumentOrSubcommand => {
            "missing_command"
        }
        Clap::InvalidValue | Clap::ValueValidation | Clap::InvalidUtf8 => "invalid_value",
        Clap::ArgumentConflict => "argument_conflict",
        _ => "invalid_usage",
    };
    let message = err.render().to_string();
    let message = message.trim().trim_start_matches("error: ");
    let err = Error::invalid_argument(reason, message);
    println!("{}", err.to_json());
    ExitCode::from(exit_code(&err))
}

static PANIC_LOCATION: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn guarded(command: impl FnOnce() -> docrs::Result<u8>) -> docrs::Result<u8> {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(location) = info.location()
            && let Ok(mut slot) = PANIC_LOCATION.lock()
        {
            *slot = Some(location.to_string());
        }
        if std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0") {
            default_hook(info);
        }
    }));
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[cfg(debug_assertions)]
        if std::env::var_os("DOCRS_TEST_PANIC").is_some() {
            panic!("panic requested by DOCRS_TEST_PANIC");
        }
        command()
    }))
    .unwrap_or_else(|payload| {
        let what = payload
            .downcast_ref::<&str>()
            .map(|text| text.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_string());
        let at = PANIC_LOCATION
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
            .map(|location| format!(" at {location}"))
            .unwrap_or_default();
        Err(Error::internal(
            "internal_panic",
            format!("docrs panicked{at}: {what} (this is a bug; please report it)"),
        ))
    })
}
