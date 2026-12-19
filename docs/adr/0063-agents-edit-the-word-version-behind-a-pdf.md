# 0063. Agents edit the Word version behind a PDF

- Status: Accepted
- Date: 2026-12-19

## Context

An agent that can only make a whole document again cannot work in small steps, and each new version may change parts nobody asked about. A PDF holds placed glyphs, not paragraphs, so text cannot be added to it and flow on.

## Decision

- The Word document is the source. Each edit changes it, saves it and redraws the PDF made from it. The server keeps the Word version of every PDF it makes in a session, also when no Word file was asked for. Any other PDF is refused.
- A block is a top-level paragraph, table or content control of the body. It is named by its text, with its number only to choose between equal texts. Missing or ambiguous text is refused.
- New content goes through the Markdown converter at a marker paragraph and takes the document's styles. Where a template's typed colours, fonts and sizes would be written into its styles, an edit writes them on the new text instead, so text elsewhere keeps its look. A style the document lacks is added.
- An edit is worked out in memory and written only when the result opens and, with a PDF, draws.
- Deleting and moving refuse a section break, and half of a field, bookmark, comment or move.
- The table of contents is written again when the headings differ from its entries, only if it has the settings docrs writes.
- Undo keeps the bytes of earlier versions in memory: 50 steps or 128 MiB per document. A file changed by something else loses its history.
- `markdown::insert_piece`, `Document::commit`, `Block::node` and `tableops::table_of` are public but hidden, for this crate only.

## Consequences

Undo gives back the exact earlier file. A PDF from an earlier session can be changed only through its Word file. Edits inside a content control or text box are limited to replacing text.

## Code

- `crates/docrs-mcp/src/edit.rs`: `locate`, `add`, `replace_content`, `move_content`, `refuse_cut`, `mend`
- `crates/docrs/src/markdown/styles.rs`: `Existing`, `Resolver::wear`, `Resolver::dress`
- `crates/docrs-mcp/src/contents.rs`: `refresh`
- `crates/docrs-mcp/src/session.rs`: `Books::change`, `Books::undo`
