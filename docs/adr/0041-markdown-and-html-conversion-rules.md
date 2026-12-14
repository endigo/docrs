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
- Tables: HTML's table model places spans. Grids are cut to Word's 63 columns, with overflowing cells moved into the last one. Column widths come from the editor's widths or from text weights. The last column takes rounding error, and no column is narrower than the editor's minimum. A column without a width is also no narrower than its longest word in its rendered font plus the cell margins, measured after the table is written; when the minimums exceed the room, the margins are kept and the rest is shared by word width, as Word for Mac's autofit does. A nested table counts at its columns' minimums, plus the list indent when it sits in a list item, and is fitted again to its final column, given widths or not. A picture counts at its width plus its list and block-quote indents and the cell margins, so a picture scaled to its column widens that column by the margins; a picture wider than its final column is scaled down to it, never below a quarter inch (360 twips). A column that only spanning cells cover takes its part of the spanning cell's minimum.
- Pictures: an editor size in CSS pixels at 96 per inch, never wider than the text. Media part names come from the source only when they carry an image extension. Shape ids are renumbered after attaching.
- One warning is recorded per kind of loss, at its first line. Characters XML cannot carry are dropped from the source because Word refuses the file. The starter reference document is stamped with the bundled document's date: it is deterministic, and WebAssembly has no clock.
- Cover detection: a first page counts as blank when it opens with empty paragraphs up to a page break, or with at least eight of them. A reference contents title over 80 characters is ignored. When layout does not settle within its bounds, Word is asked to number the contents.
- `is_padding_cell` depends on undocumented the Markdown parser crate offsets, and a dedicated test guards that behaviour.
- After a table of contents the content starts on a new page: the first body paragraph gets `pageBreakBefore`, a leading table gets a page-break paragraph before it, and a body that already opens with a page break is left alone. A centred PAGE field goes into a new default footer unless the final section already has a footer; a template's footer is never changed.
- Heading bookmarks use GitHub's slug (lower case, punctuation dropped, spaces to `-`). Image references match the `images` map percent-decoded once, without a leading `./`. List levels indent 360 twips each with a 360 hanging indent; a body without section properties is 6 in wide.
- Raw HTML in Markdown covers what editors and HTML-to-Markdown tools emit (paragraphs, headings, lists, quotes, rules, breaks, inline emphasis and links, tables of paragraphs or lists); anything else is reported by tag name and its text kept. A list item outside any list is a bullet, and consecutive ones form one list. The last of equal-precedence CSS declarations wins.
- A header or footer picture shown in the flow is reported when it is wider than the page or taller than half of it (taller than the page in a first-page header, which holds a cover); an anchored one may cover the page.

## Consequences

Changes to these rules change conversion output and need fixture updates.

## Code

- crates/docrs/src/markdown/{mod,ast,html,frontmatter,render,inspect,stories}.rs.
