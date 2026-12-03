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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow/boxes.rs`

```
//! Paragraph borders and shading: the room borders take beside the text,
//! and the box each paragraph draws on a page.
//!
//! Consecutive paragraphs with equal borders and indents form one group:
//! the top border above the first, `between` above each of the others, the
//! bottom border below the last.
```

```
/// Word for Mac draws a paragraph's box this far outside its indents
/// (measured: borders and fills alike, with or without side borders).
```

```
/// A layout's paragraph boxes by their tops, so a part of a layout split
/// over pages finds those reaching into it without looking at the others.
```

```
/// Far wider than the rounding of a box's edges moved onto a page.
```

```
/// The room the line above `para`'s text takes, and where in it the
/// line starts. Word gives `between` its space both above and below
/// (measured: Times New Roman 12 pt, ½ pt line, space 4, after 6:
/// pitch 28.32 for a 13.8 pt line).
```

```
/// Where the side lines start and end: Word runs them through the
/// spacing the paragraph shares with its neighbours (measured).
```

```
/// The left and right edges of the cell holding the box, which Word
/// clips it to (measured).
```

```
/// A paragraph's shading: its colour, its left and right edges, and its
/// bottom, which reaches the next box when the next paragraph joins this
/// one and is shaded too.
```

```
// Word fills up to the side lines in a box closed above or below,
// else only to the outset (measured).
```

```
/// The box in a table cell, where Word fills up to the side lines and
/// leaves the space above a between line without fill or side lines
/// (measured).
```

```
/// The paragraph that follows on this page, `gap` below this box, of
/// which `after` is this paragraph's space after. The fill reaches a
/// shaded paragraph that joins, down to its between line; the side lines
/// run through `after`, but end with the fill of a shaded paragraph that
/// ends its group (measured).
```

`crates/docrs/src/layout/model/look.rs`

```
/// The lines and the gaps between them: Word sets each `width` wide.
```

```
// Line widths are eighths of a point (¼–12 pt); picture borders' are points.
```
