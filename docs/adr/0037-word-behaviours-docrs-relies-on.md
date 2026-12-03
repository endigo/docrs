# 0037. Word behaviours docrs relies on

- Status: Accepted
- Date: 2026-12-03

## Context

Several rules come from how Word (for Mac, unless noted) opens or displays documents. They are not in the specification and cannot be derived from the code.

## Decision

docrs relies on these Word behaviours:
- A paragraph that names no style takes the last style with `w:default` on, else the style whose `w:name` is `Normal` in any case, not its `w:styleId` (measured). A `basedOn` walk stops at a cycle or the 16th style.
- Word fuses adjacent sibling tables and refuses a story that ends in a table, so empty paragraphs pad them. A table has at most 63 columns. Every cell ends with a paragraph.
- Word refuses a file that contains a character XML 1.0 cannot carry.
- A document without a compatibility mode lays out as Word 2007 (12). A template without compatibility settings gets Word 2013+ mode, as Word writes it. An inherited "update fields on open" is dropped when the body is replaced.
- Word repeats the previous section's header or footer for a type a section does not define. A section without `w:pgSz` is US Letter.
- Word shows sixteen highlight colours, and other colours become run shading. Built-in styles are stored under lower-case internal names, with ids equal to the UI name without spaces. In `w:rFonts` a theme attribute beats a named font. A paragraph style's colour beats a table style's. Table styles draw lines from `tblBorders` and padding from `tblCellMar`. `w:tblLook` comes as Word 2010 attributes or the older hexadecimal value.
- Word's table of contents is a content control holding the heading and entries, so Update Table replaces them together. Word lists no heading without text, writes each entry with a dot-leader tab and a PAGEREF field, and titles the contents "Table of Contents". Bullet glyphs are Symbol U+F0B7, Courier New U+25E6 and Wingdings U+F0A7. Each ordered list is its own numbering instance, restarted at its start number.
- A justified body stretches manual line breaks unless told not to. Word for the web mis-lays percentage-width tables, so tables use a fixed layout at full text width.

## Consequences

These rules should be re-measured when the target Word version changes. The Word oracle tests are where a change shows up.

## Code

- crates/docrs/src/styles.rs (word_default_paragraph_style, based_on_chain)
- crates/docrs/src/blocks.rs (rich block insertion)
- crates/docrs/src/markdown/{ast,inspect,render,stories,styles}.rs.

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/blocks.rs`

```
// Word fuses adjacent sibling tables and refuses a story ending in a
// table: pad with an empty paragraph where needed.
```

`crates/docrs/src/commentops.rs`

```
//! Comment thread operations: anchored text, replies, resolution, deletion
//! (upstream `commentops.py`, MIT; see `NOTICE.md`).
//!
//! Word models threading and resolution outside `word/comments.xml`, in
//! `word/commentsExtended.xml`: one `w15:commentEx` per comment, keyed by
//! the `w14:paraId` of the comment's last paragraph, carrying `w15:done`
//! (resolved) and `w15:paraIdParent` (reply-of). Modern identity rows live in
//! `word/commentsIds.xml` (`w16cid`) and `word/commentsExtensible.xml`
//! (`w16cex`). Every mutation validates first and stages all writes in one
//! [`Txn`], so refusals change nothing.
```

`crates/docrs/src/markdown/ast.rs`

```
/// Word's limit on the columns of a table.
```

```
/// Whether XML 1.0 cannot carry `c` in text or an attribute: a C0 control
/// other than tab, line feed and carriage return, or the non-characters
/// U+FFFE and U+FFFF. Word refuses a file holding one.
```

`crates/docrs/src/markdown/inspect.rs`

```
// Word lays out a document that names no mode as Word 2007 did.
```

`crates/docrs/src/markdown/render.rs`

```
/// Title above the table of contents, what Word's own insertion gives.
```

```
/// Word's sixteen highlight colours (`w:highlight`); any other colour is
/// written as run shading.
```

```
/// Run shading fill (`RRGGBB`): a highlight in a colour Word's
/// highlighter lacks.
```

```
/// Settings for a document whose body was replaced: an inherited
/// "update fields on open" (left by fields in the old body) would make Word
/// ask about fields the new body may not have, and a template without any
/// compatibility settings is laid out by Word in legacy mode, so it gets
/// Word 2013+ mode as Word itself writes it.
```

```
// Markdown line breaks become manual breaks; in a justified body style
// Word would stretch each such line across the page unless told not to.
```

```
/// A Word-legal bookmark name for `slug` (letter first, word characters,
/// at most 40), unique against `taken` (case-insensitive).
```

```
// Word joins tables that touch; keep them apart.
```

```
// Fixed layout at the full text width: a percentage width
// (`pct`) would also fill the page in desktop Word, but Word for
// the web mis-lays such tables.
```

```
// A cell must end with a paragraph.
```

```
/// Every ordered list gets its own instance restarted at its start
/// number (instances of one definition otherwise continue counting).
```

```
// Word's table-of-contents block: heading and entries in one content
// control, so Word offers Update Table and replaces them together.
```

```
// The field's result is built from the headings, so every reader
// shows the entries without updating fields; page numbers need
// layout, which Word's own update of the field (the instruction has
// no `\n` switch) supplies.
```

```
// Word's own update lists no heading without text.
```

```
// As Word writes an entry: a dot-leader tab to the
// right margin and a PAGEREF field whose result is
// the page number (filled in after layout).
```

```
/// Symbol's U+F0B7 and Wingdings' U+F0A7 are Word's own bullets; Courier
/// New has U+25E6.
```

```
// Section 1 (page 1): header rId1, footer rId2. The last section
// defines footer rId3 and inherits the header: page 1 differs from
// the body pages by its footer, so the section gets a distinct
// first page carrying page 1's header and footer.
```

`crates/docrs/src/markdown/stories.rs`

```
/// The headers and footers the output's single section shows. Page 1 shows
/// what the template's page 1 shows: the first section's first-page header
/// and footer when it has a distinct first page, else its default ones. The
/// other pages show the last section's default ones, inherited from an
/// earlier section when it lacks them (Word reuses the previous section's
/// header of a type the section does not define). When page 1 differs from
/// the other pages, the section has a distinct first page with page 1's
/// header and footer in the first-page slots.
```

```
/// Page width and height of a section in twips (`w:pgSz`), US Letter
/// without one.
```

`crates/docrs/src/markdown/styles.rs`

```
/// The name Word shows for an internal style name (built-ins such as
/// `footnote text` are stored in lower case).
```

```
/// Lays one `w:spacing` element over this spacing; a `line` brings its
/// rule along (`auto` when it names none).
```

```
/// The font and size `layers` of run properties resolve to, nearest first,
/// as Word does: each font slot from the nearest `w:rFonts` that sets it,
/// where a theme attribute beats the name on the same element.
```

```
// The sample's attributes override the style's one by one; the rest
// stay. A font or colour set by name drops the theme attribute Word
// would otherwise prefer, and the other way round, short of what the
// sample sets itself.
```

```
// `w:color` keeps its `w:val`, which the schema requires: Word
// prefers the theme colour when both are set anyway.
```

```
/// `w:tblLook` flags of a table, from the attributes Word 2010 writes or
/// else decoded from the older hexadecimal `w:val`.
```

```
/// Word draws a table style's row and column lines from `tblBorders`
/// (`insideH`, `insideV` and the outer sides), not from a whole-table
/// `tcBorders`.
```

```
// Word reads a table style's cell padding from `tblCellMar`, not `tcMar`.
```

```
/// Header-row text colour from `table_style` (or a style it is based on)
/// that the cell paragraph style would hide: in Word a paragraph style's
/// colour beats a table style's, so white header text set by the table
/// style turns body-coloured on the header fill unless written on the runs.
```

```
/// Name a created style is written under (Word's internal name for
/// built-ins, so Word recognizes them).
```

```
// Word's ids for built-ins are the UI name without spaces
// (`FootnoteText`), which `style_id_from_name` gives for UI names.
```

`crates/docrs/src/styles.rs`

```
/// The paragraph style Word for Mac gives a paragraph that names none: the
/// last one with `w:default` on, else the one whose `w:name` is `Normal` in
/// any case, not its `w:styleId` (measured). Of several named Normal, the
```

```
/// A style and the styles it is based on, nearest first; a cycle or the
/// sixteenth style ends the walk.
```
