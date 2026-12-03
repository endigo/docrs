# 0044. Lifting the reference document's look onto roles

- Status: Accepted
- Date: 2026-12-03

## Context

Real templates often carry their branding in a sample body formatted by hand rather than in styles. Converting with style names alone loses that look.

Conversion into a reference document must reuse what the template defines and lift looks set by hand into styles so Word, the web editor and other readers show the same document. Tests describe the heuristics.

## Decision

- A role tries the style names Markdown converters use first, then Word's built-ins. Some templates keep body formatting on a custom "Paragraph" style, so that name is also tried for the body role. A starter reference document gets every role's own style.
- The sample body is read as opened, before the body is replaced. Heading looks need at least 60% of a Heading N style's sample paragraphs. Body looks need a plurality by characters among prose paragraphs of at least 40 characters, with emphasis left out. Text over 14 pt or bold counts as a title. A body-text style the template writes no prose in is not the body.
- Sample tables beat style names: Word lets nobody create a style called "Table". Among tables of the commonest style, the group sharing a header look wins. Only visible additions become a table style. A cell's text look goes to cell paragraph styles. Header cells that show the body cells' look need no style of their own.
- Lists take the template's `List Bullet`/`List Number` numbering, or else its sample lists. Each deeper-indented sample list becomes the next level, and indents are extrapolated past the deepest level. Numbered headings are not lists.
- A paragraph after a table or list gets the template's paragraph gap as space before, because Word puts no space under a table and lists usually have none after their last item.
- Lifted spacing and looks are written in full, so no inherited value shows through. Children are written in schema order whatever order the template used.

### Markdown and editor conversion: how a reference template's styles and parts are adopted

- Reuse the template's built-ins (List Bullet levels, Quote, TOC heading, bullet instances with their overrides); add only what is missing.
- Drop the template's sample body with its footnote, pictures, unbound custom XML and thumbnail; keep headers, footers and page background; keep only custom properties a DOCPROPERTY field reads; clear the title.
- Lift a dominant hand-set look (font, size, colour, spacing) of prose into the body style; ignore letterhead lines under 40 characters, spacer paragraphs, label-only samples, and unset spacing (0 pt is no choice); with no dominant look keep the style.
- First Paragraph is used only when the template writes prose in it or has no prose at all.
- Unused heading levels follow the nearest used level's named font; unused list styles take the template bullets' font.
- Table text looks go to cell paragraph styles (Table Contents/Heading), borders/fill/margins to the table style, since a table style's colour loses to paragraph styles in Word; hand-set table looks are not lifted into a table style.
- Everything copied from a template is written in schema order.
- Table widths in twips (a web editor mis-lays percentages); touching tables are separated by a paragraph; pictures at 96 dpi capped at text width; Word's TOC block shape with estimated page numbers so Word opens without the update prompt.
- Two-section templates collapse into one section with a distinct first page when page 1 differs; a cover is detected only when page 1 would otherwise be blank and not a letterhead logo.
- Editor JSON and HTML render alike; editor defaults (left alignment) are not written; dragged column widths are kept and the rest share by text with the editor's 25 px minimum; non-formatting unknown attributes are not reported.

## Consequences

These thresholds are heuristics tuned on production templates. Changes need the template fixture corpus.

The rules are testable as stated; template fixtures in tests are synthetic shapes of real uploads with no customer content.

## Code

- crates/docrs/src/markdown/styles.rs (Resolver, Sample, lift_table)
- crates/docrs/src/markdown/render.rs (template_list, list gaps).
- `crates/docrs/src/markdown/*` (template inspection, lifting, tables, TOC, cover)
- tests: `markdown.rs`, `markdown_parse.rs`, `tiptap.rs`
- `crates/docrs-wasm/js/test.mjs`, `test-support.mjs` (`EDITOR_HTML`)

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/test-support.mjs`

```
// The editor HTML contract (the shapes a rich-text editor emits), synthetic.
```

`crates/docrs-wasm/js/test.mjs`

```
// A key without an extension still gives the part one (Word refuses
// a media part without a content type).
```

`crates/docrs-wasm/src/lib.rs`

```
// Editor HTML has no figure captions.
```

`crates/docrs/src/markdown/render.rs`

```
/// Paragraph indent written on the item when the template defines no
/// such level (`(left, hanging)`, extrapolated from its deepest level).
```

```
// A starter reference document carries every role's style, used
// or not, so each can be restyled in Word.
```

```
/// A paragraph right after a table or a list gets the gap the template
/// leaves between paragraphs (its style's space after, else 6 pt) as
/// space before, when its style gives it none: Word puts no space under
/// a table, and list styles usually have none after their last item, so
/// the text would touch the last row or item. `list_ends` are the
/// indices in `nodes` of each outermost list's last node.
```

```
// A last item that already leaves the gap below needs no more.
```

```
// The template's sample table shows which conditional looks
// (first column, banding, …) it wants; the header row look
// follows whether the table has one.
```

```
/// The list look the reference document's `name` styles define: level
/// `n` comes from `"{name} {n+1}"` when that style binds numbering
/// (Word's built-in list styles are separate lists), else from level
/// `n` of the base style's numbering.
```

```
// Without such styles, the list paragraphs of the template's own
// sample body (Word's list buttons, or a custom style that binds
// numbering), read from the document as opened, before the body was
// replaced.
```

```
// A sample list paragraph's style is taken only when it is a
// list style (it binds the numbering itself) or List
// Paragraph; a general style the sample body used for
// everything (Normal (Web) in HTML-converted documents) is
// replaced by List Paragraph, or else by the body role.
```

```
// Numbered headings are not lists.
```

```
// Each further sample list indented deeper than the last becomes
// the next level ("Second Bullet Point").
```

```
// Deeper than the template goes: its deepest look, its indent step continued.
```

```
// Step by the template's own spacing, never less
// than the marker's hanging width.
```

`crates/docrs/src/markdown/styles.rs`

```
//! Which reference-document style each Markdown element takes.
//!
//! Every element has a *role*. A role looks its style up by name in the
//! reference document, trying the name Markdown converters use first (so
//! their reference documents work unchanged) and then the nearest Word built-in. When none
//! exists the converter either adds a definition (the default) or refuses
//! ([`StylePolicy::Strict`]); body-text roles always end at the document's
//! default paragraph style, so they never need either. Roles resolve on
//! first use, so a conversion only touches the styles it needs.
```

```
// Some firms keep body formatting on a custom "Paragraph" style.
```

```
/// Add each role's own (first-candidate) style even when a fallback
/// exists, so a starter reference document has every style separately.
```

```
/// Gives a `List Bullet` or `List Number` style (`id`) the template
/// never writes text in the font and size of the template's own
/// bulleted (`bullets`) or numbered sample paragraphs, which sit in
/// another style, so the exported list looks like the template's.
```

```
// Body-text variants follow the body role (which may be lifted
// from the template's sample text).
```

```
// A body-text style the template writes no text in
// is not the template's body: a converter's spacer
// Body Text while the default style carries the
// prose, or a First Paragraph the prose never uses.
```

```
// The sample tables beat the style names: Word lets nobody
// create a style called "Table", so a template's is often
// an empty leftover while its sample tables carry the look.
```

```
// The sample tables' own cell styles beat the names. The
// header cells' counts when it is not the body cells';
// one the template also writes other text in is left as
// it is, a shared hand look going to a style created on it.
```

```
// A custom paragraph style carrying the heading's outline
// level ("Section Heading") is the template's heading.
```

```
// Header cells showing the body cells' text look need no
// style of their own.
```

```
// On the cells' own style when they have one, else on
// Compact with the table style's spacing; never on
// Table Contents, which may carry the body cells'
// hand formatting.
```

```
// Word's own TOC Heading: Heading 1's look, kept out
// of the contents.
```

```
// A deeper contents level follows the first, so
// the whole contents share the template's look.
```

```
// Headings, titles and contents entries normally sit on
// the default style; when the body font had to be lifted
// from the template's sample text they take it too.
```

```
// An existing style whose sample paragraphs show another look by hand
// takes that look, so the converted text looks like the template's own.
```

```
// A style the template keeps for its cells takes the hand
// formatting the sample cells share; header cells on the
// body cells' style took it there.
```

```
/// The spacing an existing style of a body-text role takes: for the
/// body, the prose's; for a variant wearing only the default style's
/// spacing, what the body took.
```

```
/// The look an existing style of a body-text role takes: the one its own
/// sample paragraphs show, or, for a variant (First Paragraph, Compact)
/// wearing only the default style's look, the body's.
```

```
/// Whether paragraph style `id` counts as `role`'s own cell style: a
/// header style that is the body cells' resolved style is not.
```

```
/// Whether a paragraph style shows only the default style's look in the
/// respect `own` tests: neither it nor a parent short of the default has
/// one of its own, and it does not descend from `body`, which hands its
/// look down anyway.
```

```
/// Writes `spacing` into the style's paragraph properties in full, so no
/// inherited value shows through.
```

```
/// Branding the reference document shows only in its sample body (the
/// body the conversion replaces): headings made with direct outline
/// levels, body text formatted by hand, the sample table's style or its
/// direct formatting. Read from the document as opened.
```

```
/// The run look at least 60% of a Heading N style's sample paragraphs set
/// by hand: what the template shows for that heading, whatever its style
/// says.
```

```
/// The run look carrying the most characters of a style's prose
/// paragraphs, by style id (`None`: the default style), when it is set
/// by hand and beats every other look, the style's own included;
/// emphasis left out.
```

```
/// What the text of a sample table's header or body cells shares: the
/// paragraph style, not the default, carrying the most text, and the run
/// look set by hand carrying the most (`None`: plain, or no shared look).
```

```
/// Characters from which a sample paragraph is prose the body look and
/// spacing can be read from, rather than a letterhead or label line.
```

```
/// The `w:` children of `node` in schema order, whatever order the template
/// wrote them in; children the schema does not name follow, in their order.
```

```
/// Whether the template writes no prose in this style while its prose
/// is elsewhere: in the default style, or, for a First Paragraph, in
/// any style at all. Only prose counts as use: templates built from a
/// Markdown converter's sample reference carry one short line per style
/// ("First Paragraph."), a label rather than use, and a Body Text
/// holding only the steps of a closing section is not the body.
```

```
/// The font an unused heading style still on the theme's font follows:
/// the one the practice set by name on the nearest higher level it does
/// use. A heading the template uses, or one with a named font anywhere
/// in its chain, is left as it is.
```

```
/// Whether the template writes in paragraph style `id` only inside
/// tables, so the cells' hand formatting may join it; a style its text
/// or its headers and footers also use is left as it is.
```

```
/// Whether the sample tables' header cells show a text look of their
/// own: set by hand, or a body-cell style or look that is not theirs.
/// Without one they take the body cells' style.
```

```
/// The spacing the body style takes from the prose, the unstyled
/// paragraphs' and the style's own, when it differs from what the style
/// gives; `body_style` `None` is the default style, or a style to be
/// created on it. Where nobody set the prose's spacing, the style's
/// own stands, unless Word spaces it automatically.
```

```
// Named apart from a Body Text the template keeps unused.
```

```
// Text over 14 pt or bold is a title, not body text.
```

```
// Among the tables of the commonest style, the group sharing a header
// look wins: layout tables and one-offs lose to the data tables.
```

```
// A plurality by characters: a tie, or plain text in the lead,
// leaves the style as it is.
```

```
/// The table style a group of alike sample tables adds by hand: borders,
/// shading, margins and vertical alignment; `None` when nothing visible is
/// added. The cells' text look goes to the cell paragraph styles instead
/// (`Sample::cell_look`), where every reader applies it and a header size
/// is not overridden by the body's.
```

```
// Shading alone separates banded rows; borders are shared.
```

```
// Only a visible addition is worth a style of its own (a Markdown
// converter's zero-width header rule, for instance, is not).
```

`crates/docrs/tests/markdown.rs`

```
// An undefined label is not a footnote reference in GFM: it stays text.
```

```
// The reference document's sample footnote went with its body.
```

```
// The reference already defines the list styles; they are reused.
```

```
// The reference defines List Bullet, List Bullet 2 and List Bullet 3
// (separate lists, as Word's built-ins are), so each level takes its
// own style and numbering.
```

```
// examples/markdown/reference.docx's List Bullet styles bind Symbol discs.
```

```
// The full A4 text width, 11906 - 2 * 1247 twips, in twips and not a
// percentage: Word for the web mis-lays percentages.
```

```
// Word joins tables that touch; a paragraph keeps the two apart.
```

```
// The 2400 px banner shrinks to the A4 text width: 11906 - 2 * 1247
// twips = 5,976,620 EMU.
```

```
// Identical bytes share one media part; the reference document's sample
// image went with its body.
```

```
// A width asked of a picture with no pixel width cannot be scaled.
```

```
// Written out with estimated page numbers, the contents needs no field
// update, so Word opens it without asking; the field stays for Word's own.
```

```
// A [TOC] marker in the text adds no page break of its own.
```

```
// Word's table-of-contents block: heading, entries and the field inside
// one content control; the body paragraphs the upstream Python library lists follow it.
```

```
// Estimated pages: the contents on 1, A on 2 (the page break after the
// contents), B on 3, C on 5.
```

```
// The editor allows empty headings; Word's update leaves them out.
```

```
// The template's own title is cleared all the same, not replaced.
```

```
// Pictures at the editor's size (96 dpi), capped at the text width.
```

```
// The sample's Normal (Web) is for its table cells (below), not the body.
```

```
// The table style carries the cells' borders, fill and margins; their
// text look goes to the cell paragraph styles.
```

```
// The cells' own style, Normal (Web), also carries sample body text, so
// it is left as it is: a Table Contents on it takes the look most of
// the body cells' text sets by hand (Arial, black, 10 pt, not the first
// column's bold orange), and a Table Heading on it their white bold.
```

```
// Only the property the footer's DOCPROPERTY field reads stays.
```

```
// Also after a numbered list, whose items leave a little space below.
```

```
// Only after the outermost list: an item after a nested list gets none.
```

```
// The sample body's picture, the custom XML no content control is bound
// to and the first page's thumbnail leave; the header and footer stay.
```

```
// Existing Word built-ins are used rather than duplicated.
```

```
// Bullets use the template's instance (numId 6, with its lvlOverride);
// the level the template lacks continues its indent step.
```

```
// Intentional blank lines (`<p></p>`) survive.
```

```
// Synthetic templates in the shapes practices upload: observed in real export
// templates, built here from scratch, no customer content.
```

```
/// A Markdown converter's own `Table` style as an upload normaliser leaves it: no borders,
/// no fill (advisers cannot create a style named "Table" in Word).
```

```
// The header text's white bold goes to a Table Heading on the cells'
// style (Body Text, grey), where every reader applies it; a table
// style's colour would lose to the paragraph style's in Word.
```

```
// "Table1": what a practice makes when Word will not let it name a
// style "Table".
```

```
// A letterhead logo, or a sample that does not leave page 1 blank, is
// not a cover.
```

```
// Half and half: no look is dominant, the style stays.
```

```
// Mostly plain: the style already shows what the template shows.
```

```
/// The reference's page background (`w:background`) is kept as it is,
/// which moves Word's headers, and none is added.
```

```
// Prose in Arial 10 pt grey carries 52% of the text, an address block in
// 8 pt and a bold sub-heading the rest, all in Normal.
```

```
// A First Paragraph the template uses, wearing only Normal's look,
// follows the body; one with a font of its own keeps it.
```

```
// A 6 pt Body Text used on empty spacer paragraphs only; the prose is
// Normal, Arial 11 pt by style.
```

```
// The same spacer style beside Normal prose formatted by hand: the look
// goes into a style added beside the template's, named apart from it.
```

```
// The gap above a paragraph after a table stays: the style now leaves
// none, so the conversion's 6 pt fallback goes on the paragraph.
```

```
// Unstyled prose spaced by hand, no run look: the Body Text added for
// it carries the spacing and nothing else.
```

```
// A First Paragraph the template uses, with no spacing of its own,
// follows the body; one with its own keeps it.
```

```
// Half and half: no spacing leads, the style stays as it is.
```

```
// Body Text sets 3 pt before and 12 pt after. Most prose is unstyled,
// and nothing above it sets before or after: Normal has no pPr and the
// defaults set only the line. Its 0 pt is no choice to lift.
```

```
// Pasted web content brings a body style Word spaces automatically.
// The unstyled prose sets nothing and reads tight, so the body takes
// its 0 pt rather than the automatic gaps.
```

```
// An anchored picture is placed by position and may cover the page, as
// a letterhead background does: reported only when it does not fit.
```

```
// Word's watermarks are VML shapes; they are not measured.
```

```
// A first-page header holds the cover of templates that have one: its
// picture is reported only when it does not fit on the page.
```

```
/// The repro content of the 2026-10-27 re-scoring, its `input.html`.
```

```
// Every heading is coloured by hand with a value and a theme colour;
// the style takes both (w:val is required).
```

```
// A colour set by value alone still drops the style's theme colour.
```

```
// The sample table's header cells put w:shd before w:tcBorders, as some
// editors save it; the table style is written in schema order.
```

```
// Everything copied from a template part is ordered the same: a heading
// made by hand with its paragraph and run properties shuffled, a table
// whose cells list margins, shading and borders backwards.
```

```
// The table-level order comes from how the lifted table is assembled;
// the margin sides inside it from the sort.
```

```
// The control: a First Paragraph the template uses, with a look of its
// own (italic, 12 pt before), is kept as the template defines it.
```

```
// When the prose is the default style, so is the first paragraph.
```

```
// A template with no prose at all says nothing: First Paragraph is used.
```

```
// Body Text is defined (15 pt) and the template's only text is two
// short Normal lines in Times: nothing is lifted, Body Text is the body.
```

```
// Letterhead lines (under 40 characters) in a look of their own do not
// lift it over the template's Body Text; the same look on prose does.
```

```
// A spacer Body Text is passed over for Normal only when Normal
// carries prose.
```

```
// The template's only First Paragraph text is the line "First
// Paragraph.", one line per style as a Markdown converter's sample reference has;
// the prose is Body Text.
```

```
// The same label beside no prose at all says nothing: First Paragraph
// stays in use.
```

```
// A Body Text holding prose beside its steps is the body.
```

```
// List Bullet binds the bullet numbering but no paragraph uses it; the
// template's bullets are List Paragraph (Arial from Normal, 11 pt from
// the defaults) in the theme's minor font by the style.
```

```
// List Number the same way, from numbered paragraphs (Georgia 12 pt by
// List Paragraph); a List Bullet the template writes in keeps its font.
```

```
// Headings 1 to 3 are used and set Arial by name; Heading 4 is unused
// and still on the theme's major font. It follows Heading 3's font and
// keeps the rest of its look.
```

```
// The nearest level in use decides: Heading 2 (theme font, unused)
// follows Heading 1's Arial; Heading 3 names Georgia and is left alone;
// Heading 4 (theme font, used) is left alone, and so is Heading 5 behind
// it, since the nearest level in use has no named font.
```

```
// Two-section templates: a cover or letter section whose page 1 carries
// the logo, then a section for the body pages. The export's single
// section shows page 1's header and footer on page 1 and the body
// pages' after, with a distinct first page when they differ.
```

```
// Section 1 shows a banner in its default header; the last section
// turns a distinct first page on with only a first-page footer, and
// inherits the rest: page 1 and the body pages are the same.
```

```
// The sample tables put header cells in "Table Header" (bold 10 pt) and
// body cells in "Table Normal Body" (8 pt); 0.3.10 put every cell in a
// Table Contents built on the body.
```

```
// The same look applied by hand in Normal: header runs bold, body runs
// 8 pt. 0.3.10 lifted the looks into a table style, which only Word
// applies, and which gave the header the body's size as well.
```

```
// Tables whose text carries no look of its own keep today's Table
// Contents built on the body, and the header cells share it.
```

```
// Arial theme fonts with no East Asian or complex script font, and
// Arabic as the complex script language: Arial has no box to fall back on.
```

`crates/docrs/tests/markdown_parse.rs`

```
// Image descriptions become alt text, not body text, and a fence's
// info string is not text at all (```x opens a code block named x),
// so those sources are not checked.
```

```
// The head goes with everything in it, one warning per element kind, and
// script text is not read as markup.
```

```
// Tab, line breaks and the characters XML allows but discourages (U+007F,
// U+FEFF) stay.
```

`crates/docrs/tests/tiptap.rs`

```
//! the rich-text editor document JSON (`editor.getJSON()`) as a source: the fixtures a
//! the rich-text editor 3 editor produced (`tests/fixtures/markdown/tiptap`, generated
//! through the rich-text editor's own schema) render as the same document from their JSON
//! as from their HTML; nodes the HTML only hints at (math, details,
//! mentions) come through from the JSON; what has no Word equivalent is
//! reported; what is not a document is refused with nothing changed.
```

```
// The editor's default alignment is not written: only the three asked
// for, the cell's and the centred picture's.
```

```
// The second table: the column the editor sized at 120 px keeps it;
// the two it left alone share the rest by their text.
```

```
// An unknown attribute that is not formatting (`letterSpacing`) is an
// app's own and not reported.
```

```
// A paragraph of spaces stays: the editor wrote it.
```

```
// The first column dragged to 120 px stays 120 px (1800 twips); the
// others share the rest by their text.
```

```
// Sized columns wider than the text: everything scaled down in
// proportion, the unsized column from the editor's 25 px minimum.
```

```
// A spanning cell with no `colwidth` sizes nothing: the column keeps
// the width a cell below it carries.
```

```
// The other seven share the rest by their text, a header by its
// longest word: "Residents" over "Total", none down at the floor.
```
