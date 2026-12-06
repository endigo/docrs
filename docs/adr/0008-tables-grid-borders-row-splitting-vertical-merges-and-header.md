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
- In a cell, automatic spacing is dropped at the top and bottom, but a list item keeps its automatic space after. With contextual spacing a cell's last paragraph drops its space after before a paragraph of its style starting the cell to its right; a contextual space before is dropped after a paragraph of its style ending the cell to its left, and in a first row's first cell after the paragraph before the table. A cell's end, a row's end (for the first cell of the next row) and a table's end count as a paragraph in the paragraph style named Normal (whether or not it is the default; an unstyled paragraph when no style is the default or named Normal) (`v121-cells`, `review-pr245`), and the paragraph before a table drops its contextual space after before a first cell of its style.
- A `nil` side of `w:tcMar` is unset, so the table's margin applies; a `nil` side of `w:tblCellMar` is 0. The empty paragraph after a cell's last nested table takes no height (`table-merged-nested`).
- A row is kept with the next when the first paragraph of its first cell (inside nested tables too) is; header rows go with the first row below them when it is kept. Rows a keep chain from before the table reaches move on their own only in mode 15.
- A continued row part is at least the row's set height, closes a bottom margin below its content, and only the last part aligns vertically; a nested row cut over pages keeps its border and top margin above its content (`beta-docs/probe-nested-565`). A header or can't-split row running off the paper draws no line whose top is past the edge.
- A merge continuation whose first row is deleted starts a merge.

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
