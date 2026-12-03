# 0008. Tables: grid, borders, row splitting, vertical merges and header rows

- Status: Accepted
- Date: 2026-12-03

## Context

Table geometry and row splitting follow Word for Mac 16.115 (`table-merged-nested`, `leftovers-*`, `row-move/*`, `probe-nested-565`, `t0`-`t6`) and MS-OI29500 for border conflicts.

## Decision

- Border conflicts per MS-OI29500 §2.1.169: weight (width × style number, dotted/dashed weigh 1), then style precedence, then darker colour; `nil` and `none` both yield; cut edges at page breaks take the table's top/bottom borders; Word adds the widest border to row height and centres vertical borders on grid lines.
- No whole-table cell borders from a style; no fill from a row exception; cnfStyle is ignored, the position decides; the grid holds at most 63 columns; tracked-deleted cells shift later cells left.
- Default table style cells get 5.4 pt margins; pre-2013 left tables shift by half the border and first margin; rows share the widest top/bottom margins; text clears half a side border.
- Rows split between lines only where every cell places a line; set-height rows that do not fit move; no widow control in rows before Word 2013; the last line moves when what follows does not fit; nested rows stay whole in the row their top is in.
- Vertical merges: the first row holds the first line, the last grows; aligned merges are aligned in the whole box or its first-page part, by a second pagination that does not change breaks.
- Header rows repeat (not when taller than the body) and take the first row's look; grouping by `differentiateMultirowTableHeaders` per mode; a row cut under repeated headers draws only their bottom border.

## Consequences

Table pages match Word in the probes. Unmeasured merges across pages and nested widths are #192 and #209.

## Code

- `crates/docrs/src/layout/flow.rs`: `CellLine`, `ParaOffset`, `Column`, `cell_layout`, `closes_nested_table`, `drops_after`, `cell_top`, `keeps_with_next`, `held_with_next`, `reach`, `row_layout`, `TopEdge`, `Flow::draw_row`, `repeat_headers`, `Flow::continue_table`, `Flow::break_before_row`, `place_table`
- `crates/docrs/src/layout/flow/merge.rs`: `(module)`, `Placement::first_page_room`, `past_nested_rows`, `Merges::repeated`, `share`
- `crates/docrs/src/layout/flow/split.rs`: `(module)`, `Rest::cut`, `cut`, `Rest::cut_top`, `cut_running_merges`, `every_cell_lets_split`, `Flow::set_height_overflows`, `split_row`
- `crates/docrs/src/layout/mod.rs`: `paginate_merges`, `place_merges`, `line`
- `crates/docrs/src/layout/model/edges.rs`: `(module)`, `GridCell`, `Edges::cut`, `conflict`, `rank`, `weight`, `brightness`
- `crates/docrs/src/layout/model/look.rs`: `BorderStyle::precedence`, `BorderStyle::number`, `Edge`
- `crates/docrs/src/layout/model/mod.rs`: `Cell`, `Row`, `Table`
- `crates/docrs/src/layout/model/table.rs`: `MAX_GRID_COLUMNS`, `SAME_LINE`, `candidates`, `Exception`, `new`, `grid_cell`, `TableReader::style_margins`, `TableReader::edges`, `table`, `border_heights`, `places`, `header_rows`, `share_margins`, `border_insets`, `shrink_nested`
- `crates/docrs/src/layout/model/tests.rs`: `cnf_style_does_not_move_a_cell_into_a_format`
- `crates/docrs/src/pdf/preflight.rs`: `wordml`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
/// Where the content splits when this line is the first to move: its
/// top less the space its paragraph keeps there, or a nested row's top for the row's first lines, so the row's
/// top border and end move with them.
```

```
/// Where the row splits instead when this is the first line that does
/// not fit, when widow control would otherwise leave one line of the
/// paragraph behind or send one ahead: an earlier line's top.
```

```
/// What a split needs below it besides the row's bottom margin: its
/// paragraph's space after where something follows in the cell, and a
/// nested cell's bottom margin.
```

```
/// Below `offset` where it is drawn: its merged cell's alignment. Rows
/// and pages break by `offset` alone.
```

```
/// A cell: automatic spacing at its top and bottom is dropped. With
/// the last paragraph of the cell before it in the row and the first of
/// the cell after it, and whether only its height is wanted.
```

```
// A part continuing a row keeps it above the paragraph
// (Word for Mac 16.115, `row-move/q6` and `q7`).
```

```
// Not between the first two lines, which would
// leave one (Word moves the row whole).
```

```
// Word for Mac 16.115 needs the nested cell's
// bottom margin too (`leftovers-t1` H and I).
```

```
/// Word gives the empty paragraph that has to follow a cell's last nested
/// table no height (Word for Mac 16.115, `table-merged-nested`).
```

```
/// A cell's last paragraph keeps no automatic spacing. With contextual
/// spacing it drops its space after only before a paragraph of its style
/// starting the cell to its right, and keeps it in a row's last cell (Word
/// for Mac 16.115, a lone cell paragraph and the corpus's cell of inline
/// code beside text).
```

```
/// The space above a cell's first paragraph. Word drops a contextual
/// space before after a paragraph of its style ending the cell to its left
/// (Word for Mac 16.115, `banded-table-style` corpus).
```

```
/// Word keeps a row with the next when the first paragraph of its first
/// cell, inside nested tables too, is kept with the next; its other
/// paragraphs do not count.
```

```
/// Whether row `row` is kept with the next; the `headers` header rows go
/// with the first row below them when it is kept.
```

```
/// How far below `y` row `row` needs to be on the page there, with merged
/// lines starting above it reaching `hanging` on the page. A border closing
/// the table under the row goes below all of them.
```

```
// A merged-up cell's own paragraph mark still holds its row
// open.
```

```
// A merged cell's text may go on into its next rows: `share`
// judges it at the merge's end.
```

```
/// Nothing: Word draws a row cut under repeated headers below their
/// bottom border alone.
```

```
/// Draw `table`'s row `row` whole with its top at `y`. Word cuts a
/// header or can't-split row that runs off the paper: lines whose top
/// is past its edge are not drawn.
```

```
// Word repeats no header taller than the page body.
```

```
/// Opens the page a table goes on to before its row `row`: under its
/// repeated headers, else under its top border.
/// `next` is the height of the row part that follows the headers there:
/// they go below the objects that block both.
```

```
/// Opens a new page for row `row` of `table`, as `continue_table` does.
/// Without repeated headers the row's part starts under the table's cut
/// border. Returns the edge to draw above the part.
```

```
// Word for Mac: rows a chain from before the table reaches move
// on their own only in mode 15, and without what follows the table.
```

`crates/docrs/src/layout/flow/merge.rs`

```
//! Vertical merges: the first cell's content runs on through the rows it
//! covers. The first of them holds at least the first line and the space
//! above it, unless that line is taller than its other cells' content, and
//! only the last grows to hold the rest (Word for Mac 16.115,
//! `table-merged-nested`, `banded-table-style` and 30 and 36 point lines,
//! with and without space before, beside 10 and 11 point rows).
//!
//! The rows are laid out from the unbroken table, so a row split over
//! pages must end no higher against its merged lines than it does whole,
//! or the next row's merged lines are drawn over them.
//!
//! Centred and bottom-aligned content is aligned in the whole merged box,
//! or, across pages, in the box's part on its first page (Word for Mac).
//! Alignment moves only where content is drawn: rows and pages break as
//! when it is aligned to the top.
```

```
/// The room to align in across pages, as Word was measured to: the
/// first page's part ends between rows and holds all the content.
```

```
/// `limit` moved down to the end of any nested row begun above it: such a
/// row stays whole, with all it holds, in the row its top is in, and splits
/// over pages there.
```

```
/// The same table's merges for its first `headers` rows drawn again:
/// a merge going on below them is shown there aligned to the top.
```

```
// A line may hang into the next row: a split row holds its
// top and does not grow by what hangs.
```

`crates/docrs/src/layout/flow/split.rs`

```
//! Rows across pages: each cell continues from its own cut, page after
//! page, and a nested table splits with the cell holding it.
```

```
/// The first line that moves to the next page when this part's top is
/// `top` below a slice of `available` points, widow control applied;
/// none when the rest fits. Also the lines looked at. Before Word 2013,
/// Word for Mac 16.115 applies no widow control here.
```

```
// Word for Mac 16.115 also moves the last line when only what follows
// it does not fit.
```

```
/// A nested row's border at the cut and its top margin, which Word
/// keeps above its content on a later page (`beta-docs/probe-nested-565`:
/// 5.65 pt side and 2.85 pt top margins at both levels).
```

```
/// Moves `cut` up to the first line ending below `limit`; true where no
/// line is left, which Word's rows close up after and these do not
/// (`leftovers-c1`), or widow control moves one more (unmeasured).
```

```
/// Where a row splits, a merge going on below it keeps no line ending below
/// what the other cells keep, even if it then keeps none (Word for Mac
/// 16.115, `leftovers-t1` E and F, `leftovers-c1`); one ending in the row
/// keeps what fits (`row-move/q7`). True where that is not followed.
```

```
/// Word for Mac 16.115 splits a row between lines only where every cell
/// with a line left places one; else it moves the row whole.
```

```
/// Word for Mac moves, not splits, a row whose set height does not fit
/// below `y`.
```

```
// Not before the row is known to split: a merge it leaves no
// line does not move it whole.
```

```
// No line can move on, only padding: Word moves the row whole.
```

```
// A continued part is at least the row's set height
// (measured), no further than the page's bottom, which
// Word was not measured against.
```

```
// Word closes the part a bottom margin below its content.
```

```
// Only the row's last part aligns its content vertically.
```

`crates/docrs/src/layout/mod.rs`

```
/// [`flow::paginate`], and again when a page break falls inside an aligned
/// merged box, to draw its content as Word does. Alignment moves no row or
/// page break, so the second layout breaks where the first did.
```

```
// An earlier pass's breaks may have differed.
```

```
/// Say how far down each merge of `blocks` in `crossing` is drawn: in its
/// first page's part where Word was measured to, the body; else at the top,
/// with a warning.
```

```
// A table header row drawn again keeps its first page.
```

`crates/docrs/src/layout/model/edges.rs`

```
//! Table borders on the grid: each cell's candidate edges, then Word's
//! conflict resolution between neighbours (MS-OI29500 §2.1.169).
```

```
/// Top and bottom where a page break cuts the table: the cell's as if
/// its row were the table's first, or last.
```

```
/// Where a page break cuts row `row`, over grid column `column`: the
/// table's top border on the page after (`top`), else its bottom
/// border on the page before, closing a vertical merge there too.
```

```
/// The border drawn between two candidates, the first in reading order
/// winning ties. `nil` and `none` both yield: Word for Mac 16.115 draws the
/// other cell's line beside a `nil` one.
```

```
/// Word's ranking: the heavier border, then the earlier style, then the
/// darker colour. Word for Mac 16.115 draws a double 0.5 point over a single
/// 1.5 point of the same weight, and under a single 2.25 point.
```

```
/// Width in eighths of a point times the style's number.
```

```
/// Compared in turn: R + B + 2G, then B + 2G, then G.
```

`crates/docrs/src/layout/model/look.rs`

```
/// Its rank among equal-weight borders: lower wins.
```

```
/// The factor of its width in a border's weight; dotted and dashed
/// borders weigh 1 whatever their width (MS-OI29500 §2.1.169).
```

```
/// A cell edge as one level of the table cascade sets it: `None` defers to
/// the next level, `Nil` ends the lookup with no line. Against the adjacent
/// cell's edge both yield.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// A merge's continuation takes the fill and alignment of its first cell.
```

```
/// Width of the border above the row (the table's top border, else
/// the inside one), and below it for the last row: Word adds both to
/// the row's height.
```

```
/// `w:tblInd`; before Word 2013 less the first cell's left margin and
/// `shift`, so that its text lines up with the body's.
```

```
/// Half the left border. Word centres a vertical border on its grid
/// line, drawn here to the right of ours, so cell text sits this far in.
```

```
// The right line's outer edge is on the column's.
```

`crates/docrs/src/layout/model/table.rs`

```
/// Word's table grid holds at most 63 columns.
```

```
/// Grid positions this close are one line.
```

```
/// A cell's candidate edges from cascade levels, nearest first: the first
/// line or `nil` wins, and `none` defers to the next level (MS-OI29500
/// §2.1.169).
```

```
/// A row exception (`w:tblPrEx`): table properties for one row. Word for
/// Mac 16.115 draws no fill from its `w:shd`.
```

```
// Word for Mac 16.115: a table on the default table style, or on one
// based on it, has 5.4 points each side where no style sets them;
// any other, or one in a document with no default, has none.
```

```
// A continuation of no merge, as when its first row is deleted,
// starts one.
```

```
/// A cell's fill and vertical alignment: its own, else its formats'
/// (the last to apply first), the style's and the table's;
/// a merge's continuation keeps its first cell's.
/// The margins the table style's cell properties set in a cell
/// `regions` reach, the last format to apply winning.
```

```
/// A cell's candidate edges: its own, its formats' (the last to apply
/// first), the row's and the table's; and its top and bottom where a
/// page break cuts it, which take the table's top and bottom borders
/// (Word for Mac 16.115).
```

```
// Word before 2013 moves a left-aligned table not nested in another
// left by half its left border and its first cell's left margin,
// except a margin set by a table style apart from the default one,
// or any in a package with no table style (`row-move/q1` to `q3`).
```

```
// An automatic nested width was measured in a cell with no side
// margins and no cell to its right; set widths everywhere they are
// kept.
```

```
/// Word adds the widest border above each row, and below the last, to its
/// height, at its drawn width; on a page the table continues from or to, the
/// one drawn there.
```

```
/// Where each kept row's kept cells sit. Cells after a deleted one move left
/// and keep their widths, so `grid` gains a line wherever one then ends, up
/// to Word's columns; past them a side takes the next line. A side past the
/// grid has no position, so its cell takes its own span, and the cells after
/// it follow by count.
```

```
/// The count of `tbl`'s leading rows marked `w:tblHeader`, which Word
/// repeats on each page and gives the first row's look.
```

```
/// Word for Mac 16.115 gives every cell of a row the widest top margin and
/// the widest bottom margin among them.
```

```
/// A cell's text clears its half of a side border, which a margin narrower
/// than that does not: in Word for Mac 16.115 a 32 point cell with no
/// margins between 0.5 point borders breaks a 31.78 point word.
```

```
/// Fits a nested table no wider than its cell where Word for Mac 16.115 was
/// measured to: it shrinks one of automatic width to the cell, and narrows
/// no other, nor any for the borders it pushes past the cell's edge.
```

```
/// Fits a nested table no wider than its cell elsewhere: an automatic width
/// shrinks so that it covers nothing beside the cell (unmeasured). A set
/// width is kept, its last column reaching past the cell's text by the
/// margins and borders, as in Word (`beta-docs/probe-nested-565`: a fixed
/// width equal to cells with 5.65 pt side margins, in a row's first and
/// last cells, every line on Word's page and with Word's break).
```

`crates/docrs/src/layout/model/tests.rs`

```
// cnfStyle records what applied; the position decides (ECMA-376
// §17.4.7).
```

`crates/docrs/src/pdf/preflight.rs`

```
// Word draws no fill from a row exception's shading, nor does the PDF.
```
