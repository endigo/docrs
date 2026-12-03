# 0041. Markdown and HTML conversion rules

- Status: Accepted
- Date: 2026-12-03

## Context

The converter maps Markdown, editor HTML and front matter onto Word. Many mapping choices follow the HTML standard, browser behaviour or other Markdown converters. They were documented only next to the code.

## Decision

- The whole source is parsed into a tree first: tight lists, defined footnotes and lone images are known only later. Blocks are built detached and attached at the end, so the body is touched once. Heading bookmarks are planned before rendering, so links can point forward.
- Dialect rules: intraword `H~2~O` and `x^2^` are rescanned as converters read them, and a single-paragraph picture from HTML is an ordinary paragraph, not a figure. Page-break markers are `<!-- pagebreak -->`, an empty `data-page-break` element or CSS break properties. `<p></p>` is an intentional blank line. Table captions use the `Table: …` syntax. Heading slugs follow GitHub's rule.
- HTML follows the standard and browsers: hidden elements are dropped with their content, `<p>` closes as the standard lists, misnested formatting closes and reopens, unclosed inline spans end with their block, and whitespace runs collapse. Colours become `RRGGBB` and only the first font family is used, with generic families mapped to fonts every Word has. Column widths in percent are carried as negative numbers until the table width is known.
- Front matter reads only the metadata subset (scalars, quoted strings, block scalars, flat lists) and ignores the rest rather than guessing, following YAML rules for comments, indentation and folding.
- Tables: HTML's table model places spans. Grids are cut to Word's 63 columns, with overflowing cells moved into the last one. Column widths come from the editor's widths or from text weights. The last column takes rounding error, and no column is narrower than the editor's minimum.
- Pictures: an editor size in CSS pixels at 96 per inch, never wider than the text. Media part names come from the source only when they carry an image extension. Shape ids are renumbered after attaching.
- One warning is recorded per kind of loss, at its first line. Characters XML cannot carry are dropped from the source because Word refuses the file. The starter reference document is stamped with the bundled document's date: it is deterministic, and WebAssembly has no clock.
- Cover detection: a first page counts as blank when it opens with empty paragraphs up to a page break, or with at least eight of them. A reference contents title over 80 characters is ignored. When layout does not settle within its bounds, Word is asked to number the contents.
- `is_padding_cell` depends on undocumented the Markdown parser crate offsets, and a dedicated test guards that behaviour.

## Consequences

Changes to these rules change conversion output and need fixture updates.

## Code

- crates/docrs/src/markdown/{mod,ast,html,frontmatter,render,inspect,stories}.rs.

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/markdown/ast.rs`

```
//! Markdown events (the Markdown parser crate) folded into a small block/inline tree.
//!
//! Rendering needs things the event stream only reveals later — whether a
//! list is tight, which footnotes are defined, whether a paragraph holds
//! nothing but an image — so the whole document is collected first.
```

```
/// Add a warning unless an identical one (code and message) is already
/// there: one warning per kind of loss, at its first line.
```

```
/// Direct run formatting an editor set on a span (HTML `style`): colours as
/// `RRGGBB`, the first font family, a size in half-points.
```

```
/// Width of each grid column when the editor gave one: CSS pixels, or
/// a percentage of the text width as a negative number.
```

```
/// Place each row's cells on the grid (HTML's table model: a cell takes the
/// next column not covered by a row span from above). Every row gets a slot
/// for every grid column, sorted by column; returns the rows and the
/// column count. Spans never widen the grid past Word's 63 columns: a span
/// reaching past the last column is cut back to it, and a cell starting
/// beyond it spans one column and one row.
```

```
/// Parsed from HTML: a picture alone in a paragraph is an ordinary
/// paragraph, not a figure.
```

```
/// Whether `event` is of a cell the parser added to pad a short row: unlike
/// a written empty cell, which follows its `|`, it is empty past the row's end.
```

```
/// Markdown converters read `H~2~O` and `x^2^` inside words; the parser only accepts
/// `~sub~` and `^sup^` at word boundaries, so text runs are rescanned.
```

```
/// `~x~` is a subscript and `^x^` a superscript: non-empty, no whitespace, not in a `~~` run.
```

```
/// HTML that means "page break": `<!-- pagebreak -->`, or one empty element
/// such as `<div data-page-break="">` or a `div` with
/// `page-break-before/after: always` or `break-before/after: page`.
```

```
/// Close the raw-HTML spans open at the top: inline HTML cannot hold
/// blocks, so an unclosed one ends with its block, as browsers end it.
```

```
/// Adjacent text events (the parser splits text at `[`, `!`, …) merge.
```

```
// A span, heading or cell holds no blocks: kept in line.
```

```
// An unmatched end tag needs no report: its start tag was reported
// or was a transparent wrapper.
```

```
// With an image open inside it the end tag waits for the image's
// container to close it.
```

```
// Markdown spans opened inside it (`<b>*x</b>*`) end with it and
// reopen after it, as browsers treat misnested formatting: the
// parser still has to close them.
```

```
// Presentation-only wrappers: their text needs no markup.
```

```
/// A table row past Word's 63 columns keeps 63 cells: the cells past the
/// last column move into it, one after another. Returns whether any moved.
```

```
/// `is_padding_cell` rests on offsets the Markdown parser crate does not document.
```

`crates/docrs/src/markdown/frontmatter.rs`

```
//! Front matter: the YAML (`---`) or TOML (`+++`) block at the top of a
//! Markdown file. Only the subset documents use for metadata is read —
//! scalars, quoted strings, block scalars and flat lists; anything else is
//! ignored rather than guessed at.
```

```
/// The characters of `text` outside quoted strings; `\"` does not close a
/// double-quoted one.
```

```
/// A plain (unquoted) scalar ends at ` #`.
```

```
/// Leading ASCII spaces: YAML indents with spaces only, so a tab or a
/// non-ASCII space (U+00A0, U+3000, …) starts the content. Always a char
/// boundary of `line`.
```

```
// Blank lines may be shorter than the indentation, or blank with
// other white space, so each drops at most its own spaces.
```

```
// `- name: X` (a mapping item): keep the name.
```

```
/// YAML `>` folding: single newlines become spaces, blank lines newlines.
```

`crates/docrs/src/markdown/html.rs`

```
//! Raw HTML blocks in Markdown, for the subset editors and HTML-to-Markdown
//! tools emit: paragraphs, headings, lists, quotes, rules, line breaks,
//! inline emphasis and links, and tables whose cells hold paragraphs or
//! lists. Anything else is reported by tag name and its text is kept.
```

```
/// A quote opens an attribute value only right after `=`.
```

```
/// Elements browsers do not display (the HTML standard's rendering rules
/// give them `display: none`, and `noscript` with scripting on): they are
/// dropped with their content.
```

```
// `<p><li>`, `<p><div>`: a block closes a paragraph that
// never had content; browsers draw nothing for it.
```

```
/// The HTML standard's "special" elements a list item does not close past.
```

```
/// Start tags that close an open `<p>`, as the HTML standard lists them.
```

```
/// A CSS colour as `RRGGBB`. `Some(None)` for values that set no colour of
/// their own (`inherit`, `transparent`, …); `None` when unreadable.
```

```
/// The first family of a CSS `font-family` list; a generic family becomes a
/// font every Word installation has.
```

```
/// A CSS length in pixels (`200`, `200px`, `150pt`, `2in`, `5cm`); `None`
/// for relative units (`%`, `em`) and anything unreadable.
```

```
/// A column width: CSS pixels, or a percentage of the table's width
/// (negative, so the two stay apart until the table's width is known).
```

```
/// Word's yellow.
```

```
/// The last of equal precedence wins, as the last CSS declaration does.
```

```
// Pictures never exceed the text width anyway.
```

```
// HTML collapses whitespace runs.
```

```
// An item outside any list (`<p><li>…</li></p>`) is drawn as
// a bullet; consecutive ones form one list.
```

```
/// The table block of `rows` as an editor wrote them: leading header rows
/// repeat, spans are placed on the grid (narrowed to Word's 63 columns),
/// each cell's `colwidth` fills the grid columns `widths` (from `colgroup`)
/// left open, and percentage widths are of `table_width` when the table
/// has one. Also whether the table was narrowed.
```

```
/// Fit a table into Word's 63 columns: a cell starting past the last column
/// moves its content into the cell before it, or into the cell covering that
/// column from a row above. Returns whether anything changed.
```

```
/// Leading and trailing whitespace of a paragraph is not content, nor is a
/// final line break (browsers draw `<p>a<br></p>` as one line).
```

```
/// Whether `html` is one empty paragraph (`<p></p>`, `<p><br></p>`):
/// an intentional blank line.
```

`crates/docrs/src/markdown/inspect.rs`

```
//! What a conversion will take from a reference document, read before any
//! conversion runs: the style each role resolves to, the branding lifted
//! from sample content, the section whose page setup, headers and footers
//! the output keeps, cover page, compatibility mode and lists, with the
//! problems a practice can fix in Word, in plain language.
//!
//! The roles, lists, lifting, cover page and page-number outcome come from a
//! trial conversion of a small probe document inside a transaction that is
//! discarded, so they are exactly what a real conversion would do.
```

`crates/docrs/src/markdown/mod.rs`

```
//! Markdown → DOCX: render Markdown into a document, styled by a reference
//! document (the reference-document model of Markdown converters).
//!
//! The reference document supplies every style, the list and page setup,
//! headers and footers, the theme and the settings; the Markdown supplies
//! the body. Elements take styles by *role* ([`Role`]) — the style names
//! Markdown converters use first, then Word's built-ins — so a reference
//! document made for such a converter and an ordinary Word template both
//! work. A conversion is one transaction: it commits completely or, on any
//! refusal or error, not at all.
//!
//! Supported: CommonMark plus GitHub tables, task lists, strikethrough,
//! footnotes and alerts; definition lists, heading ids (`{#id}`),
//! super/subscript, inline HTML spans (`<u>`, `<sup>`, `<br>`, …), front
//! matter (title block and core properties), internal links to headings
//! (bookmarks), local and `data:` images, page breaks (`\newpage`,
//! `<!-- pagebreak -->`), a table of contents (`[TOC]` or `toc: true`) and
//! LaTeX math as native Word equations. Remote images are not fetched and
//! math commands outside the supported subset stay as text; both are
//! reported as warnings.
```

```
// Word refuses a file holding a character XML cannot carry; the source
// loses it, not the conversion.
```

```
// Stamped with the bundled blank document's own date: the starter is
// the same every time, and WebAssembly has no clock.
```

`crates/docrs/src/markdown/render.rs`

```
//! The parsed Markdown tree written as WordprocessingML inside one
//! transaction.
//!
//! Blocks are built as detached elements scoped to their final parent and
//! attached at the end, so the body is only touched once everything built.
```

```
/// Width used when the document has no section properties (6in in EMU).
```

```
/// Left indent per list level, in twips (with a 360 hanging indent).
```

```
/// A horizontal rule: a bottom border under an otherwise empty line.
```

```
/// The footnotes part and the id the next footnote takes, once known:
/// every note this renderer adds has the highest id so far.
```

```
/// The shape id the next picture in a part takes (`next_id` over the
/// part's attached tree), once read. Blocks are built detached, so only
/// attaching a footnote's content raises it.
```

```
/// Whether the reference document's own body leaves its first page blank:
/// it opens with empty paragraphs up to a page break, or with at least
/// eight of them (padding that pushes the sample past a cover).
```

```
/// GitHub's heading slug: lower-case, punctuation dropped, spaces → `-`.
```

```
/// Bookmark names for every heading, planned before rendering so links
/// can point forward.
```

```
// Editor HTML has no figures: its pictures sit in
// ordinary paragraphs.
```

```
// Code and link runs keep their own character style.
```

```
// The media part is named after the source only when that name has
// an image extension (`img-123`, `photo?id=4` do not); otherwise
// after the detected format, so the part gets a content type.
```

```
// The editor's size (CSS pixels, 96 per inch), else the image's
// own; never wider than the text.
```

```
// A size no drawing can hold: a damaged header or an absurd editor size.
```

```
/// Pictures were built detached, so each took the same next free id;
/// give them distinct ones now that they are attached.
```

```
/// Write each contents entry's page number: settle the finished
/// document's layout (Word for Mac's line and page breaking from font
/// metrics), the numbers included, then write them. When the layout
/// does not settle within its bounds, Word is asked to number them.
```

```
/// The content after the table of contents starts on a new page: the
/// first body paragraph gets `pageBreakBefore`, a leading table gets a
/// page-break paragraph in front, and a body that already opens with a
/// page break is left alone (no empty page).
```

```
/// A centred PAGE field in a new default footer, unless the final
/// section already has a footer (a template's footer is never changed).
```

```
/// An image reference as the `images` map is matched: percent-decoded once,
/// without a leading `./`.
```

```
/// Column widths in twips filling `total`: the editor's widths in
/// proportion when it sized every column, weights from the text when it
/// sized none. In between, a sized column keeps its pixels (a percentage
/// is of the text width) and the others share what is left by their text,
/// none narrower than the editor's minimum column; the whole is scaled
/// down only when the sized columns and those minimums do not fit.
```

```
// A column the sharing would put under the floor takes the floor; the others share the rest.
```

```
// The last column takes the rounding so the columns fill the width.
```

```
/// Each column's weight from its text: long body text wants room, within
/// limits, a header wraps between its words, and no column is narrower
/// than its longest word.
```

```
/// `Table: caption` / `: caption` (the extended Markdown table caption syntax): the
/// caption without its marker.
```

```
// A 1 pt paragraph mark keeps the empty line thin.
```

```
/// The title of the reference document's own table of contents: the first
/// text before the TOC field in its table-of-contents block (the content
/// control Word and other office suites write), or the TOC Heading paragraph just
/// before a bare TOC field. Trimmed; none when blank or over 80 characters.
```

`crates/docrs/src/markdown/stories.rs`

```
/// A picture a header or footer cannot show whole. An inline picture sits
/// in the story's text flow and pushes or clips: wider than the page, or
/// taller than half of it (taller than the page in a first-page header,
/// which holds the cover of templates that have one). An anchored picture
/// is placed by position and may cover the page, as a letterhead
/// background does: wider or taller than the page.
```
