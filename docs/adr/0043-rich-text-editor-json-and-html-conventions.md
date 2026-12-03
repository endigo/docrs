# 0043. Rich-text editor JSON and HTML conventions

- Status: Accepted
- Date: 2026-12-03

## Context

Rich-text editors emit their own HTML and document JSON. Some of their conventions are defaults that must not be read as instructions.

## Decision

- Editor JSON maps onto the same tree as the editor's HTML, so a document converts the same either way. Every warning goes on line 1 because the JSON has no lines.
- `null` and `""` attributes are unset: editors write them for defaults. The editor's default alignment is not an instruction, so the reference styles keep theirs. A picture with its own alignment is its own paragraph, and the editor wraps pictures in an aligned `div`.
- Links split per formatting change are joined back together. Spans are at least 1 and no wider than HTML spans. Page-break nodes are recognised under their common names. Videos keep only their address. `target`, `rel` and `class` attributes are dropped. Unknown app attributes are ignored. Task items come from `data-checked`, and the checkbox label holds no text. The editor's column-width floor and minimum column width (`cellMinWidth`, 25 px) are honoured, and cell `align` is read as `<td align>`.
- `<mark data-color>` gives a highlight over any background. Column widths come from `colwidth` (one per spanned column) and `colgroup`; unsized columns are no narrower than the editor's `cellMinWidth`. A cell's `align` reads as `<td align>`. The default alignment is `null` in editor version 3 and `left` before; neither is an instruction.

## Consequences

New editor versions may need their conventions added here.

## Code

- crates/docrs/src/markdown/tiptap.rs
- crates/docrs/src/markdown/html.rs
- crates/docrs/src/markdown/render.rs (MIN_COLUMN_PX).
