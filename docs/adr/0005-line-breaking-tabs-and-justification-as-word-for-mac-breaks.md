# 0005. Line breaking, tabs and justification as Word for Mac breaks them

- Status: Accepted
- Date: 2026-12-03

## Context

Line breaks decide page numbers. Word's breaker has measured quirks around tabs past the right indent, justification shrink and compatibility modes.

## Decision

- Lines break at spaces, after hyphens and dashes, inside a word only when it alone is wider than the line; a justified line may instead break before its last word when keeping it would shrink spaces more than breaking would stretch them (shrink 0.25 of a space, stretch weighed at 0.5; `g3b-j*`, `rv179-j-both-over`).
- Mode 15 lets justified spaces shrink and hangs a space beside an overwide picture; below 15 an overwide picture's space and a picture/tab after leading spaces start the next line.
- Tabs: bar tabs are not stops; the hanging indent is a first-line stop; a stop at the right indent counts as past it; below mode 15 a custom stop past the right indent is honoured up to WIDEST_LINE (1,584 pt), in mode 15 up to the column edge; text that does not fit moves with its stop; positional tabs follow `probe1-ptab`.
- No justification after a tab carried past the right indent; `doNotExpandShiftReturn` controls spreading lines ending in a break.
- Leaders are set at whole multiples of their advance from the page's left edge (60 Word PDFs); the heavy leader is a plain underscore.
- A 0.001 pt tolerance on cell word breaks (Word breaks 0.003 pt over).
- A left tab that would pass the right margin ends its line with no width. A right, centre or decimal tab past the line's limit ends its text at the right indent (in mode 15 one at it too, `g3a-t03b`). A list label is not text before the tab, so its tab stays on its line.
- Positional tabs: a centre one is placed relative to the indents between the left indent and the right margin (P3); a left or centre one the text has passed starts a new line (P6–P8); a right one aligns the words that fit and wraps the rest (P9).
- The last line carries the paragraph mark, unless the paragraph ends with a page break, which keeps the mark beside it. A break with no gaps before it costs nothing only when it fits exactly.

## Consequences

Line breaks match Word in the probe suites. The numeric constants are measured, not tunable.

## Code

- `crates/docrs/src/layout/flow.rs`: `boxes`, `TabPlace`, `Line`, `Line::leaders`, `TEXT_EPSILON`, `WIDEST_LINE`, `JUSTIFIED_SHRINK`, `JUSTIFIED_STRETCH`, `tab_stop`, `close`, `Breaker::earlier_break`, `earlier_break`, `Breaker::after_overflowing_object`, `Breaker::after_leading_spaces`, `tab`, `Breaker::pass_limit`, `lines_from`
- `crates/docrs/src/layout/model/mod.rs`: `Align::justified`, `Leader::char`, `Positional::stop`, `Para`
