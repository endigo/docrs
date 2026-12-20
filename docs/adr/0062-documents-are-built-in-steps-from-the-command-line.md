# 0062. Documents are built in steps from the command line

- Status: Accepted
- Date: 2026-12-20

## Context

An agent works best in small steps: add a piece, look at the page, change a line. Converting a whole document again for each change may alter parts nobody asked about. An agent that can run a command needs no server for this.

## Decision

- The steps are commands of `docrs`, each reading a file and writing `--out`. No state is kept between them, so there is no undo: an earlier version is an earlier output file.
- A block is a top-level paragraph, table or content control of the body. It is named by its text, or by its `docrs outline` number. Missing or ambiguous text is refused.
- New content goes through the Markdown converter at a marker paragraph. Where a template's typed colours, fonts and sizes would be written into its styles, an edit writes them on the new text instead, so text elsewhere keeps its look. A style the document lacks is added.
- Deleting and moving refuse a section break, and half of a field, bookmark, comment or move.
- The table of contents is written again when the headings differ from its entries, only if it has the settings docrs writes.
- A PDF holds placed glyphs, not paragraphs, so it is never edited: its `.docx` is, and the PDF is written again.
- `docrs pdf --images` draws the PDF it has just made, in the same process. It does not open PDFs from elsewhere. The renderer needs Rust 1.92, so `docrs-cli` has its own minimum version; the library does not depend on the renderer.
- `markdown::insert_piece`, `Document::commit`, `Block::node` and `tableops::table_of` are public but hidden, for this crate only.

## Consequences

Replacing a block with new content takes two commands, `insert` and `delete`. Cells are changed with `replace`. Edits inside a content control or text box are limited to replacing text.

## Code

- `crates/docrs-cli/src/edit.rs`: `edit`, `insert`, `delete`, `move_blocks`, `add_row`, `refuse_cut`, `mend`
- `crates/docrs-cli/src/contents.rs`: `refresh`
- `crates/docrs-cli/src/images.rs`: `draw`, `save`
- `crates/docrs/src/markdown/styles.rs`: `Existing`, `Resolver::wear`, `Resolver::dress`
