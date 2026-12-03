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
- Word keeps comment threading outside `word/comments.xml`: `word/commentsExtended.xml` holds one `w15:commentEx` per comment, keyed by the `w14:paraId` of its last paragraph, with `w15:done` (resolved) and `w15:paraIdParent` (reply of); identity rows live in `word/commentsIds.xml` (`w16cid`) and `word/commentsExtensible.xml` (`w16cex`).
- A Word-legal bookmark name starts with a letter, holds word characters and is at most 40 long, unique without regard to case.
- A template's page 1 shows its first section's first-page header and footer when it has a distinct first page, else its default ones; later pages show the last section's defaults, inherited from an earlier section when missing.
- A sample's attributes override a style's one by one; a font or colour set by name drops the theme attribute Word would prefer, and the other way round. `w:color` keeps its `w:val` as the schema requires. `w:tblLook` is read from the attributes Word 2010 writes, else decoded from the older hexadecimal `w:val`.

## Consequences

These rules should be re-measured when the target Word version changes. The Word oracle tests are where a change shows up.

## Code

- crates/docrs/src/styles.rs (word_default_paragraph_style, based_on_chain)
- crates/docrs/src/blocks.rs (rich block insertion)
- crates/docrs/src/markdown/{ast,inspect,render,stories,styles}.rs.
