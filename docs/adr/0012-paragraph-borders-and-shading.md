# 0012. Paragraph borders and shading

- Status: Accepted
- Date: 2026-12-03

## Context

Paragraph borders change line positions and the painted boxes; Word for Mac's geometry was measured.

## Decision

- Consecutive paragraphs with equal borders and indents form a group: top above the first, `between` above the others, bottom below the last.
- Boxes sit 1.44 pt outside the indents; `between` takes its space above and below; side lines run through shared spacing; fills reach the next joined shaded box; in cells Word clips to the cell and fills to the side lines.
- Compound borders set each line and gap at the border width; widths are eighths of a point (picture borders points).

## Consequences

Box geometry matches Word's PDFs in measured cases.

## Code

- `crates/docrs/src/layout/flow/boxes.rs`: `(module)`, `OUTSET`, `BoxIndex`, `SLACK`, `Joins::lead`, `ParaBox`, `Fill`, `new`, `ParaBox::in_cell`, `ParaBox::reach_down`
- `crates/docrs/src/layout/model/look.rs`: `Border::thickness`, `read_border`
