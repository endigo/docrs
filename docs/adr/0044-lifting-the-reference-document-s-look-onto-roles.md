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
- A look goes only into a style its own role uses. A style another role resolves to (by name, a style map or a heading's outline level), or one the template writes other text in, keeps its definition: a cell look then goes to a created cell style based on it, and a heading, body or list look is not lifted. Body, First Paragraph and Compact count as one role, since they fall back to one another. A defined Table Heading or Table Contents is the cells' style unless the sample cells wear another of the role's own names. It is used only when it can show what the sample shows, and is otherwise passed over for the worn style or a created one based on it: it must be cell-only where anything is to change (no other role, no other text, in it or in a style based on it), it must not inherit a setting the sample cells lack, a Table Heading must not inherit from a Table Contents that took the body look, and, where the template has a sample table, it must not set a toggle property (bold, italic, caps, small caps, strikethrough) differently from the worn style while the table style sets it for those cells (with no sample table nothing disagrees with the named style, so it is used as defined), because Word toggles the paragraph style's against the table style's. It takes their typed look and the alignment and spacing their style (the default paragraph style for unstyled cells) and paragraphs set, a typed alignment only when every sample cell of the role has it; a setting only it adds is removed, never overwritten with a constant, because a value written out would beat the table style where the sample's inherited default did not (measured: a line of 276 written into Table Heading made the header row 1.44 pt taller in Word).
- Lists take the template's `List Bullet`/`List Number` numbering, or else its sample lists. Each deeper-indented sample list becomes the next level, and indents are extrapolated past the deepest level. Numbered headings are not lists.
- A paragraph after a table or list gets the template's paragraph gap as space before, because Word puts no space under a table and lists usually have none after their last item.
- Lifted spacing and looks are written in full, so no inherited value shows through. Children are written in schema order whatever order the template used.
- List level `n` comes from the style `"{name} {n+1}"` when it binds numbering (Word's built-in list styles are separate lists), else from level `n` of the base style's numbering. A sample list paragraph's style is kept only when it binds numbering or is List Paragraph; a general style the sample used for everything (Normal (Web)) gives way to List Paragraph, else the body role. Deeper levels step by the template's own spacing, never less than the marker's hanging width.
- A custom paragraph style carrying a heading's outline level ("Section Heading") is the template's heading. Word's TOC Heading takes Heading 1's look and stays out of the contents; deeper contents levels follow the first.
- The gap after a list goes only after the outermost list, and not where the last item already leaves it. Identical picture bytes share one media part. A page background is kept as it is, and none is added.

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
