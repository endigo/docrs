# docrs

A preservation-first DOCX editing library and CLI in Rust: guarded OPC
reads, lossless XML arenas, narrow patch saves, typed refusals. Markdown,
editor HTML and TipTap JSON convert to Word through a reference template,
and (experimental) draw as PDF.

* Try it in your browser: [endigo.github.io/docrs](https://endigo.github.io/docrs/), Markdown or HTML to Word and PDF with your own template and fonts ([demo/](demo/README.md))
* Compatibility: [docs/compatibility.md](docs/compatibility.md)
* PDF export (beta): [below](#pdf-export-beta-experimental) · Warning codes: [docs/pdf-warnings.md](docs/pdf-warnings.md)
* Capability ledger: [docs/capabilities.md](docs/capabilities.md) · Case format: [docs/cases.md](docs/cases.md)
* TipTap JSON, node by node: [docs/tiptap.md](docs/tiptap.md)
* Notices: [NOTICE.md](NOTICE.md) (MIT, upstream attribution) · Changes: [CHANGELOG.md](CHANGELOG.md)

## Install

| Use | Package | Install |
| -- | -- | -- |
| Rust library | [`docrs`](crates/docrs/README.md) | `cargo add docrs` (add `--features markdown` for Markdown/HTML to Word) |
| Command line (`docrs`) | [`docrs-cli`](crates/docrs-cli/README.md) | `cargo install docrs-cli --locked`, or a prebuilt binary from the release page |
| Node.js, serverless functions | [`docrs-wasm`](crates/docrs-wasm/js/README.md) on npm (WebAssembly) | `npm install docrs-wasm` |
| PDF in Node.js, serverless functions (experimental) | [`pdfrs-wasm`](crates/docrs-wasm/js/pdf/README.md) on npm (WebAssembly) | `npm install pdfrs-wasm` |

Rust 1.88 or newer for the library, 1.92 for the command. The npm packages
are ES modules only from 1.2.0, for Node.js 20.19 or newer within 20.x, or
22.12 or newer (`require()` works there too); Node 18 stays on 1.1.

## Guarantees

* **Preservation.** Parts are edited in place in a namespace-preserving XML
  arena; unknown elements, attributes, comments, processing instructions and
  namespace declarations survive. A no-op save is the original archive byte
  for byte, and a save rewrites only the parts an operation changed.
* **Refusal atomicity.** Every operation validates first and commits last. A
  refusal or error leaves the document, its live handles and any existing
  output file unchanged.
* **Local freshness.** Spans and block handles carry evidence of what they
  addressed; using one after the text moved, or in another document, is
  refused instead of silently editing something else.
* **Unicode.** Offsets are Unicode scalar positions; normalized search
  (case-folding, typographic folds, whitespace) maps every match back to whole
  source characters.

## CLI

```bash
docrs diagnose input.docx
docrs outline input.docx --view current
docrs find input.docx "payment terms" --normalized
docrs replace input.docx --find 'payment terms' --with 'payment schedule' --out output.docx
docrs replace input.docx --find 'Acme' --with 'Acme Ltd' --all --out output.docx
docrs insert input.docx section.md --after 'Summary' --out output.docx       # Markdown, HTML or JSON
docrs move input.docx --from 'Timeline' --to 'Week 8' --before 'Prices' --out output.docx
docrs delete input.docx --from 'Old plans' --to 'Sell beans online' --out output.docx
docrs add-row input.docx 'November' '16,100' --after 'October' --out output.docx
docrs revisions input.docx
docrs resolve input.docx --accept [--author NAME] --out output.docx
docrs compare original.docx revised.docx --author Reviewer --out redline.docx
docrs append base.docx addition.docx [--styles import_renamed] --out combined.docx
docrs insert-from base.docx source.docx --start 'Clause 4' --end 'Clause 6' --anchor 'Clause 3' --out out.docx
docrs text-diff a.docx b.docx
docrs pending input.docx
docrs from-markdown notes.md --reference template.docx --out notes.docx
docrs from-html page.html --reference template.docx --out page.docx      # editor HTML
docrs from-json page.json --reference template.docx --out page.docx      # TipTap getJSON()
docrs markdown-reference --out reference.docx   # starter template to restyle
docrs markdown-styles template.docx             # which style each element takes
docrs markdown-inspect template.docx            # what a conversion takes from it
docrs layout input.docx                         # estimated page of each paragraph
docrs layout input.docx --stories               # header, footer, body and floating object extents per page (no text)
docrs pdf input.docx --out out.pdf --font-dir fonts --images pages   # experimental; pages/page-1.png…
docrs diff a.docx b.docx
docrs roundtrip input.docx --out copy.docx
```

`docrs --help` lists every command and `docrs <command> --help` its options.
`--json` prints machine-readable reports (`schema_version: 1`), and errors,
argument errors included, as a JSON object on stdout. Exit codes:
0 success, 2 invalid argument, 3 refusal (ambiguous, not found, protected,
unsupported structure, boundary, relationship policy, malformed package),
4 resource limit, 5 I/O, 70 internal error (a panic included). `find` and
`replace` (with `--all` too) exit 3 when nothing matches. `--out` may equal the input;
outputs are written atomically. `--acknowledge-protection` (on `replace`,
`resolve`, `compare`, `append`, `insert-from`, `from-markdown`, `from-html` and
`from-json`) proceeds through
Restrict Editing without removing it. `--trusted` uses the trusted-input
resource profile instead of the default budgets.

## Markdown to DOCX

`from-markdown` renders Markdown into a reference document the way the
reference documents of other Markdown converters work: the reference supplies every style, the page setup,
headers, footers and theme; the Markdown supplies the body. Each element
takes a style by role (the style names Markdown converters use first, then
Word's built-ins), so both such reference documents and ordinary Word
templates work.

```bash
docrs from-markdown examples/markdown/showcase.md \
  --reference examples/markdown/reference.docx --out showcase.docx
docrs from-markdown examples/markdown/memo.md --reference examples/markdown/letterhead.docx \
  --placeholder '{{content}}' --out memo.docx
docrs from-markdown examples/markdown/receipt.md --out receipt.docx
docrs from-markdown examples/markdown/till-receipt.md \
  --reference examples/markdown/till-roll.docx --out till-receipt.docx
```

`examples/markdown` also holds a ticket, a menu, a recipe and a meeting
agenda; the web demo offers each of them in Markdown and HTML.

* Supported: CommonMark + GitHub tables, task lists, strikethrough,
  footnotes and alerts; definition lists; heading ids and internal links;
  sub/superscript; images (local, beside the Markdown, or `data:`,
  scaled to the page); front
  matter (title block and document properties); `[TOC]`/`toc: true`;
  page breaks; LaTeX math as native Word equations.
* Images are read only from the Markdown file's directory (standard
  input: the current directory) or `--resource-path`: absolute, UNC and
  `file:` paths and paths leading out of it are refused with a warning.
  Links keep their target only for `http`, `https`, `mailto`, `tel`,
  `#heading` and relative references. The template's thumbnail (a
  picture of its first page) is left out when the conversion replaces
  the template's body (the default; `--append` and `--placeholder` keep
  the document's own).
* Missing styles are added and reported; `--strict-styles` refuses instead,
  `--style code_block="My Code"` maps a role, `--strict` refuses on any
  loss (missing image, unsupported HTML or LaTeX). Refusals change nothing.
* Lists take the reference's own List Bullet / List Number numbering
  (glyphs, colours, indents) where it defines them; `--converter-lists`
  uses the converter's definitions instead. The bundled reference and the
  converter's lists bullet level 1 with •, level 2 with ◦ and level 3
  with ▪, then ◦ and ▪ in turn. Simple HTML blocks (tables
  with lists in cells, `<p></p>` blank lines) are converted too.
* HTML browsers do not display (`<head>`, `<title>`, `<style>`,
  `<script>`, `<template>`, `<noscript>`, …) is dropped with its content
  and reported (`html_element_skipped`). Tables wider than Word's 63
  columns are narrowed: spans are cut back and cells past the last column
  merge into it (`table_columns_clamped`).
* Input nested deeper than 128 levels (block quotes, lists, emphasis,
  links, HTML elements, math groups) is refused with `resource_limit`
  (`markdown_nesting_too_deep`) before anything changes.
* Tables span the full text width. A column with no width of its own is
  never narrower than its longest word, as set (header rows included),
  plus the cell margins, as Word's autofit keeps it; when those minimums
  do not fit the page, the margins are kept and the rest is shared by
  word width, and words break, as in Word. Words are measured in the
  fonts given (`--font`, `loadFonts`) and the bundled metrics of 210
  families; a family with neither is taken at the widest of Arial,
  Calibri, Cambria, Helvetica and Times New Roman. Cells use the
  template's Table Heading (or Table Header) and Table Contents styles
  where it defines them, else the paragraph styles its own sample tables
  write their text in (header and body rows apart: roles `table_header`
  and `table_contents`), with the hand formatting those cells share
  lifted onto them (and, for a Table Heading or Table Contents the sample
  cells do not wear, the alignment and spacing of the style they do
  wear). A look goes only into a style that table cells alone use: where
  another role resolves to the cells' style, or the template writes
  other text in it, the cells get a style of their own based on it and
  the shared style stays as defined. A template whose tables carry no
  text look of their own gets a compact Table Contents style.
  The table of contents is Word's table-of-contents block (heading
  and entries in one content control, so Word offers Update Table), titled
  as the template's own contents is, else "Table of Contents", unless
  `--toc-title` says otherwise, and written
  out with links to each heading and page numbers computed by estimating
  Word for Mac's layout, so it needs no field update (`--no-toc-numbers`
  leaves the numbers out;
  `--toc-page-numbers` asks Word to recompute them on open).
  `--page-numbers` adds a page-number footer when the template has none.
* Branding a template only shows in its sample content (hand-formatted
  headings, body text or tables, Word list buttons, custom bullet styles)
  is lifted into styles: a look merges into the style attribute by
  attribute (a run setting only the complex-script font keeps the style's
  Latin font), and body text takes the look and the paragraph spacing the
  most of the template's prose (paragraphs of 40 characters or more)
  shows, a First Paragraph style the template
  uses following it. A First Paragraph the template writes no prose in,
  or a Body Text style it writes no prose in (short lines and list items
  do not count) while its prose is in Normal, is passed over for the
  body's style. A `List Bullet` or `List Number` style the template never
  writes in takes the font and size of its own bulleted or numbered sample
  paragraphs, and a heading level it never uses, still in the theme's
  font, takes the font it named on the nearest level it does use. A
  heading or body style a style map also sends another role to keeps its
  definition, and takes no look. Tables
  follow the style most sample tables use; a header fill or banding added
  by hand becomes a table style (`Template Table` when the template
  already has a `Table` style).
* Page 1 of the output shows the header and footer the template's page 1
  shows (its first section's first-page ones when it has a distinct first
  page, else its default ones); later pages show its last section's, which
  inherit from earlier sections what the last lacks. When the two differ
  the output's single section gets a distinct first page. Page size and
  margins come from the last section.
* A template whose first-page header draws a cover (and whose sample body
  leaves page 1 blank) keeps page 1 as the cover; `--no-cover-page` turns
  the cover off, `--cover-page` keeps page 1 as a cover whenever the first
  page is distinct.
* Reference documents with irregularities Word tolerates (Office `[trash]`
  members, data-free ZIP directory entries) are read with those set aside
  and reported; `--strict-package` refuses them as the library does by
  default.
* `--append` adds after the existing body; `--placeholder TEXT` replaces
  one marker paragraph; the default replaces the body.
* Example templates: `examples/markdown/reference.docx` and
  `letterhead.docx` (built by `cargo run -p docrs --features markdown
  --example markdown_reference -- examples/markdown/reference.docx`, which
  writes `letterhead.docx` next to it). `tools/markdown/check.sh DIR --word`
  re-exports every feature test and reopens the files with the pinned
  python-docx oracle, a Markdown converter (when installed) and Microsoft Word for Mac.

## PDF export (beta, experimental)

docrs draws a `.docx`, or the document a conversion produces, as a PDF with
its own engine: no Word and no other office suite. The page estimates that number
the table of contents also place the PDF's lines, so the two agree.
**Experimental**: the API, the options and the output are exempt from
semantic versioning until the beta ends. It covers English (Latin) text in
v1. How close it comes to Word, and
what it lacks, is in
[docs/compatibility.md](docs/compatibility.md#pdf-export-against-word-for-mac).

```bash
docrs pdf report.docx --out report.pdf --font-dir fonts
docrs from-markdown notes.md --reference template.docx --format pdf --out notes.pdf --font-dir fonts
docrs pdf report.docx --preflight          # what a PDF would leave out or change
docrs fonts --font-dir fonts               # the families the files provide
```

```rust
// docrs = { version = "…", features = ["pdf"] }
use docrs::layout::FontSet;
use docrs::pdf::{PdfOptions, render};
use docrs::{Document, Limits};

let document = Document::open_path("report.docx", &Limits::default())?;
let mut fonts = FontSet::builder();
fonts.add(std::fs::read("Inter.ttf")?)?;
let mut options = PdfOptions::default();
options.fonts = fonts.build();
let (pdf, report) = render(&document, &options)?;
```

### What is drawn

* Paragraphs (alignment, justification, spacing, indents), headings, lists
  with their labels, tab stops and leaders, bar tabs.
* Bold, italic, underline styles, strikethrough, highlight, colour, run
  shading, superscript and subscript, small and all caps; paragraph borders
  and shading.
* Tables with their style, merged cells, nesting, rows split across pages
  and repeated header rows.
* Inline and anchored DrawingML pictures (JPEG, PNG, GIF, BMP) with crop,
  rotation and flips.
* Each page's header and footer (first, even, default), with `PAGE`,
  `NUMPAGES`, `SECTIONPAGES` and `PAGEREF` (contents page numbers included)
  computed from the PDF's own pages.
* Several sections, each with its own paper, headers and footers.
* `TITLE`, `AUTHOR`, `SUBJECT`, `KEYWORDS` and `DOCPROPERTY` fields, as
  Word for Mac exports them: headers and footers show the document's current
  properties, and the body and footnotes keep the saved results. A field there
  marked dirty, in a document that updates fields on open, or with an empty
  saved result shows the current property with a warning, which `strict`
  refuses (unmeasured in Word).
* Soft and no-break hyphens.
* Footnotes and endnotes; equations as a line of text.
* Clickable hyperlinks (`http`, `https`, `mailto`, `tel` and bookmarks),
  named destinations and an outline of the headings.
* Task-list boxes, Symbol/Wingdings bullets and Courier New's `o` and ◦
  bullets from a built-in symbol font when their fonts are not supplied.
* Check marks, crosses, arrows and geometric shapes (✓ ✔ ✗ ✘ ✕ ✖ → ← ↑ ↓ ↔
  ⇒ □ ■ ▪ ▫ ● ○ ◦ ◆ ◇ ★ ☆ ▲ △ ▼ ▽ ▶ ◀ ►) a run's font lacks, measured in the
  face Word for Mac takes each from, and drawn by it or the built-in symbol
  font.

### Refused, approximated, strict

A PDF never silently leaves something out. What it would not show faithfully
is a warning with a stable code ([all codes](docs/pdf-warnings.md)) in the
report.

* **Always refused** (`pdf_not_yet_drawn`, the subjects listed in the
  error): run borders (`w:bdr`) and bar borders, diagonal cell borders,
  links on pictures and shapes, VML pictures and horizontal rules, the
  `w:pgNum` page number, and fields other than the page and property fields
  above, `TOC`, `HYPERLINK`, `DATE`, `TIME`, `PRINTDATE`, `MERGEFIELD` and
  `INCLUDEPICTURE` (`REF`, `SEQ` and the rest).
* **Always refused** (`pdf_footnote_layout_unsupported`): footnotes beneath
  the text, footnote columns, endnotes at the end of each of several
  sections, a note table that would continue on the next page, a
  continuation notice with content, and a note cited only from another note.
* **Left out or approximated** (a warning): charts, SmartArt, embedded
  objects, shapes, text boxes (but a header's or footer's text box with no
  wrapping is drawn) and watermarks are left out; several columns
  are laid out as one; text does not wrap around floating pictures, except
  that a header's or footer's top-and-bottom picture keeps the body clear;
  TIFF, EMF, WMF and other unread pictures become a grey box; tracked changes show
  as accepted and comments are not shown; date, merge and linked picture
  fields keep their saved result; equations are linearized; right-to-left,
  complex-script, CJK and combining-mark text may be drawn wrongly; page
  borders, line numbers, frames, drop caps, floating tables and other layout
  features are ignored; a centred or bottom-aligned merged cell a page break
  cuts in a way Word was not measured with is aligned to the top; a double or
  triple table border meeting an unlike one, and a header row's merged cell
  running into the rows below a repeated header, are not drawn as Word draws
  them; positional tabs and paragraph borders or shading in a table cell are
  drawn as Word was measured to draw them, not in every combination.
* **Strict** (`--strict`, `PdfOptions::strict`, `strict: true`): any warning
  refuses with `pdf_not_faithful`, so a document with equations or
  right-to-left or complex-script text is refused. Without it the PDF is
  written and the warnings are reported. What `strict` still accepts,
  sub-point drawing differences and a few unmeasured cases, is
  [listed](docs/compatibility.md#deferred-without-a-warning).

`preflight` (`docrs pdf --preflight`) reports the document's constructs
without drawing; font warnings appear only when drawing.

### Fonts

You supply the font files: docrs ships none, and the library never scans the
system. A run is measured and drawn by the same face: a font the document
embeds, else one you give (TTF, OTF, TTC or OTC, variable fonts included;
CFF2, WOFF and Type 1 are refused).

* A family and style with neither is refused with
  `pdf_font_program_missing`, and every missing one is listed
  (`details.missing_fonts`). A bold or italic the family has none of is
  synthesized, as Word does. A family given in italic faces alone draws
  its upright text in them and its bold in the bold italic, as Word does
  with only those faces installed, and notes it per face
  (`pdf_font_upright_from_italic`, `font_upright_from_italic`; `strict`
  does not refuse a note); supply the upright files to draw it upright.
  For a family name the bundled metrics know, the PDF gives the
  `pdf_font_substituted` warning (subject `style`) instead of its note,
  and `strict` refuses it.
* A name no font has is read as Word for Mac reads it: as its font table
  `w:altName` when Word has that font, else, for a list or a PDF
  converter's name, as the family Word reads it as or Word's substitute.
  Each face `pdf::used_fonts` lists, and each one `details.missing_fonts`
  lists, keeps the name as the document gives it in `family`, as in 1.1,
  and carries the family it resolves to with no fonts supplied
  (`resolved`) and the families that draw it in the order Word tries them
  (`candidates`); the
  layout's `missing_fonts` have theirs in `missing_font_candidates`
  (`docrs layout --json` too). A name measured in its `w:altName` is in the
  layout's `alt_name_fonts` (`name`, `stand_in`, `candidates`), and a
  conversion's report `notes` and a PDF drawn in the altName say so
  (`font_alt_name_used`, `pdf_font_alt_name_used`); `--strict` refuses
  neither.
* **Aliases** draw one family in another: `--alias FAMILY=TO`,
  `--metric-aliases` (Arial, Times New Roman, Times and Courier New in the
  Liberation fonts you give), `FontSet::builder().alias()` in Rust,
  `aliases` in Node.
* **Emoji** a font lacks, skin-tone modifiers, flag letters and the keycap
  U+20E3 included, are drawn and measured, as by Word for Mac's emoji
  font, in a font you supply as Apple Color Emoji or alias that name to:
  `--alias "Apple Color Emoji=Noto Emoji"`, `.alias("Apple Color Emoji",
  "Noto Emoji")`, `aliases: { "Apple Color Emoji": "Noto Emoji" }` in Node.
  A monochrome emoji font draws, and so does a colour one of pictures (`sbix`
  such as Apple Color Emoji, or `CBDT`): each emoji is its picture from the
  font's largest strike, over copyable text. COLR version 0 glyphs draw as
  vector layers from CPAL palette 0 with copyable text. Glyphs with only COLR
  version 1 paint fall through to the next font or refuse with
  `pdf_glyph_missing`. Other bitmap-only fonts refuse with
  `font_format_unsupported`.
  A sequence (zero-width joiners, flags, keycaps, skin tones) that the
  font's GSUB `ccmp` or, as in Apple Color Emoji, its `morx` ligatures join
  is drawn and measured as one glyph; one it does not join is drawn in parts and raises `pdf_text_unsupported`.
* **Fallbacks** by kind (`--fallback sans=Inter`,
  `FontSetBuilder::fallback`) draw a family nothing else provides, and the
  characters a font lacks. For a common symbol above, Word for Mac's cascade
  comes first; a declared fallback serves the characters it does not model.
  The Node package has no fallbacks.
* Substitutions are reported (`pdf_font_substituted`, `pdf_glyph_missing`),
  except the metric-compatible Liberation aliases (a U+2010 hyphen drawn
  through them for Arial or Times is still reported); `report.fonts` says
  what drew each family.
* A font whose licence (`fsType`) forbids embedding is passed over as if
  missing. `--allow-unembedded` (`PdfOptions::allow_unembedded`) instead
  names a font without an embeddable program in the PDF.
* `pdf::used_fonts` lists the families and styles a PDF of the document draws
  (body, headers, footers and notes, field values included), for loading only
  those. The Node package also loads fonts from a **manifest**
  of https URLs or bytes (`loadFontManifest`).

### Command line

| Option | Effect |
| -- | -- |
| `docrs pdf IN.docx --out OUT.pdf` | write the PDF, atomically; the output may not be the input |
| `--format pdf` on `from-markdown`, `from-html`, `from-json` | write the converted document as PDF (default `docx`; the extension is never read) |
| `--font FILE`, `--font-dir DIR` (repeatable) | fonts to use |
| `--fallback KIND=FAMILY` (`serif`, `sans`, `mono`), `--alias FAMILY=TO`, `--metric-aliases` | substitutes, as above |
| `--allow-unembedded` | reference fonts without a program by name |
| `--strict` | refuse on any warning (with a conversion, on any conversion loss too) |
| `--no-outline`, `--no-links` | no bookmarks pane; no links or destinations |
| `--images DIR` (`docrs pdf` only) | also write each page as `DIR/page-1.png` and so on, about 110 dots per inch |
| `--preflight` (`docrs pdf` only) | the report alone, nothing written |

Refusals exit 3 and resource limits 4; `--json` puts the report under `pdf`.
A PDF is capped at 2,000 pages, 256 MiB and 32 / 256 million decoded pixels
per picture / document (a picture of up to four times the cap is reduced
to fit it, with a `pdf_image_downsampled` note `--strict` does not refuse);
`--trusted` lifts these, keeping a 4 GiB file cap.
Output is deterministic for a given build.

In Node, PDF is the separate package `pdfrs-wasm`: `toPdf` draws a `.docx`,
every conversion takes `pdf: true` (the `--format pdf` of the command line),
and `loadFonts`, `loadFontManifest`, `createFontCache` and `usedFonts` supply
fonts, with `limits: "serverless"` budgets: see its
[README](crates/docrs-wasm/js/pdf/README.md#pdf-experimental).

## Node.js (WebAssembly)

`crates/docrs-wasm` compiles the Markdown conversion to WebAssembly
for Node.js, as two npm packages: `docrs-wasm` (Word) and, with its `pdf`
feature, `pdfrs-wasm` (Word and PDF, experimental). No native binaries, no external converter, no office suite. Bytes go in and
out as `Uint8Array`; nothing touches the file system.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked   # the version Cargo.lock pins; build.sh checks
crates/docrs-wasm/build.sh --pack     # pkg/, pkg-pdf/ and their tarballs in pack/
crates/docrs-wasm/test.sh             # tests each installed tarball
```

```ts
import { fromMarkdown } from "docrs-wasm";

const { docx, report, referenceSetAside } = fromMarkdown(markdown, {
  reference: templateBytes,            // optional .docx template
  toc: true,
  pageNumbers: true,
  images: { "chart.png": chartBytes }, // images the Markdown refers to
});
```

Options follow the CLI flags in camelCase, with `--no-…` flags as booleans
(`tocNumbers: false`, `templateLists: false`, `coverPage: false`), `styles`
as an object and images passed in `images`; unknown names are refused.
Errors are `Error`s with `code`, `reason`, `refusal` and `limit`;
`limits: "serverless"` budgets apply to every function and refuse oversized
inputs before copying them. After a panic (a bug; a
`WebAssembly.RuntimeError`) the next call runs on a fresh instance. Also
exported: `fromHtml`, `fromJson` (the editor's `getJSON()`),
`inspectReference`, `markdownStyles`, `referenceDocument` and `version`.
For [PDF](#pdf-export-beta-experimental), install `pdfrs-wasm`. In a serverless
function, call it on the Node.js runtime and mark both packages as external
dependencies in your bundler or framework; the package README has a
complete handler. Both packages are ES modules only
from 1.2.0 and need Node.js 20.19 or newer within 20.x, or 22.12 or newer, where CommonJS can still
`require()` them; for Node 18, or a bundler that cannot load an ES module,
stay on 1.1.

## Library

```rust
use docrs::{Document, FindOptions, Limits, ReplaceOptions};

let mut document = Document::open_path("in.docx", &Limits::default())?;
let span = document.find_one("payment terms", &FindOptions::default())?;
document.replace(&span, "payment schedule", &ReplaceOptions::default())?;
document.save("out.docx")?;
```

### Resource limits

`Limits::default()`, `Limits::serverless()` (a 512 MB function) and
`Limits::trusted()` budget every open and conversion; past one, the call is
refused with `resource_limit` and the limit's name.

| | default | serverless | trusted |
|---|--:|--:|--:|
| archive (`max_archive_bytes`) | 512 MiB | 8 MiB | unlimited |
| all parts (`max_total_part_bytes`) | 512 MiB | 32 MiB | unlimited |
| XML (`max_xml_units`) | 2,000,000 | 200,000 | unlimited |
| conversion source (`max_source_bytes`) | 4 MiB | 2 MiB | unlimited |

A conversion is refused before parsing past `max_source_bytes`, and while
it builds past the others. Peak resident memory (MB of 10^6 bytes) of a native process converting
the worst measured sources into a `.docx` in memory (the library call, or
the command line writing the file), refused or not:

| source shape | serverless 1 MiB | serverless 2 MiB | default 1 MiB | default 2 MiB | default 4 MiB |
|---|--:|--:|--:|--:|--:|
| Plain paragraphs | 152 | 264 | 561 | 996 | 874 |
| Links | 178 | 256 | 891 | 738 | 1,241 |
| Pictures | 125 | 87 | 225 | 429 | 673 |
| Footnotes | 127 | 178 | 553 | 521 | 564 |
| Nested lists and quotes | 207 | 352 | 1,271 | 1,206 | 1,340 |
| Tables | 173 | 302 | 717 | 933 | 821 |
| Short styled runs | 163 | 257 | 818 | 597 | 713 |
| Flat lists | 167 | 285 | 1,063 | 1,117 | 866 |

The default profile's worst case is about 1.35 GB (short Markdown lists
inside 14 quotes, refused), so a small serverless function should convert
with `Limits::serverless()`, whose worst is about 350 MB (Markdown lists 20
deep, refused).

Runnable examples in `crates/docrs/examples/`: `safe_replace`,
`review` (tracked change + comment), `compose` (append with style
reconciliation) and `redline` (verified compare), e.g.
`cargo run -p docrs --example redline -- a.docx b.docx out.docx`.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# Every oracle parity suite plus the loader gate (requires .reference/ and .venv/;
# without LibreOffice the loader gate reports UNVERIFIED unless --require-libreoffice):
cargo run --release -p docrs-compat -- check --upstream-rev 3c0f9a5
```

The pinned Python project is a development oracle only; the crates are
Python-free at runtime.

## License

MIT. Portions are adapted from paper-docx; see [NOTICE.md](NOTICE.md).
