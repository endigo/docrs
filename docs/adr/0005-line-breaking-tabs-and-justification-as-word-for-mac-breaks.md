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

## Consequences

Line breaks match Word in the probe suites. The numeric constants are measured, not tunable.

## Code

- `crates/docrs/src/layout/flow.rs`: `boxes`, `TabPlace`, `Line`, `Line::leaders`, `TEXT_EPSILON`, `WIDEST_LINE`, `JUSTIFIED_SHRINK`, `JUSTIFIED_STRETCH`, `tab_stop`, `close`, `Breaker::earlier_break`, `earlier_break`, `Breaker::after_overflowing_object`, `Breaker::after_leading_spaces`, `tab`, `Breaker::pass_limit`, `lines_from`
- `crates/docrs/src/layout/model/mod.rs`: `Align::justified`, `Leader::char`, `Positional::stop`, `Para`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
//! Line breaking and pagination.
//!
//! Lines break greedily at spaces, after hyphens and dashes, and inside a
//! word only when the word alone is wider than the line. A line is as tall
//! as its text (the largest ascent plus line gap and the largest descent of
//! its fonts, times the paragraph's line spacing) or its tallest inline
//! object. Pages fill top to bottom with the
//! paragraph spacing, page breaks, keep-with-next, keep-lines and
//! widow/orphan control; table rows are as tall as their tallest cell and
//! split across pages between lines. Paragraph borders take room above and
//! below the text (see [`boxes`]).
```

```
/// A tab on a line: its piece, the x it moves from and to, and its stop's
/// leader. A left tab that would pass the right margin ends its line with
/// no width.
```

```
/// One laid-out line. x values are points from the column's left edge.
///
/// Left, centred and right-aligned lines start where their text is drawn.
/// A justified line starts at the left, and the painter spreads `slack`
/// over its `gaps` when `justified`; a negative `slack` shrinks them, and
/// can be left on a justified paragraph's last line too.
```

```
/// Each tab's leader, `left` the column's x on the page. Word for Mac
/// sets leader characters at whole multiples of their advance from the
/// page's left edge, each one that fits between the tab's ends
/// (measured in 60 of its PDFs).
```

```
/// Word for Mac 16.115 breaks a cell's word 0.003 points wider than the
/// cell, so text gets only float error's slack.
```

```
/// Where Word for Mac 16.115 wraps text after a tab stop past the right
/// indent below compatibility mode 15, from the column's left edge: 22 in,
/// Word's widest page (`z1` G: the wrap falls between 1,567 and 1,599 pt).
```

```
/// How much of its width each space of a justified line may give up for
/// the line to fit (Word for Mac 16.115, `g3b-j1` to `j3`: between 0.240 and
/// 0.260 in Arial, Calibri and Aptos, with 7 or 14 spaces).
```

```
/// The stretch a justified line's spaces are measured against when Word
/// weighs it against shrinking them: twice [`JUSTIFIED_SHRINK`] (`g3b-j1`
/// to `j3`, the series that move a two-letter word).
```

```
/// Next tab stop after `x` (points from the text-area left edge). Bar
/// tabs are not stops.
```

```
// The hanging indent is a tab stop on the first line.
```

```
// Word for Mac 16.115 justifies no line that a tab stop past the
// right indent carried past it (`z1`, `z2-mode15` A, B, H, N).
```

```
/// The break before the last word when a justified line fits it only by
/// shrinking its spaces more than breaking there would stretch them,
/// each against its own allowance, or shrink them when that break is
/// over the line too (Word for Mac 16.115, `g3b-j1` to `j3`, whatever
/// follows, the end of the paragraph included; `rv179-j-both-over`).
```

```
// A break with no gaps before it can be neither stretched nor
// shrunk: it costs nothing only when it fits exactly.
```

```
/// Below compatibility mode 15, Word for Mac 16.115 hangs no space
/// beside a picture wider than its line: the space starts the next one.
```

```
/// Below compatibility mode 15, Word for Mac 16.115 starts the next line
/// with a picture or tab that does not fit after a line's leading spaces.
```

```
// Word for Mac 16.115 treats a stop at the right indent as one past it
// (`g3a-t01`, `g3a-t03a` D, E, `g3a-t04`).
```

```
// Word starts a new line at a left or centre positional tab whose
// position the text has passed (`probe1-ptab` P6 to P8).
```

```
// A right one aligns the words that fit, the rest wrapping (P9).
```

```
// Word for Mac ends the text of a right, center or decimal tab past
// the line's limit at the right indent, and in mode 15 one at it
// (`g3a-t03b`).
```

```
// A list label is not text before the tab: the tab stays on its line
// (`z2-mode15` O).
```

```
// Word for Mac 16.115 takes a stop whose text does not fit to the
// next line with it (`g3a-t02`, `g3a-t03`, `rv176-x` H).
```

```
/// Word for Mac 16.115 honours a custom stop past the right indent
/// however far below compatibility mode 15, wrapping the text after it
/// only at `WIDEST_LINE`; in mode 15, one of any alignment up to the
/// column's edge (`z2-mode15` F, K, L).
```

```
// The last line carries the paragraph mark, unless the paragraph ends
// with a page break (the mark then stays beside the break).
```

`crates/docrs/src/layout/model/mod.rs`

```
/// Word lets the spaces of a justified line shrink to fit it.
```

```
/// The character repeated: a heavy leader is the plain underscore, as in
/// Word for Mac.
```

```
/// The stop in `para`'s column `width` points wide. Word centres one
/// relative to the indents between the left indent and the right
/// margin (`probe1-ptab` P3).
```

```
/// A justified line ending in a line break is spread too, unless the
/// document sets `w:doNotExpandShiftReturn`.
```

```
/// Compatibility mode 15 or later: a justified line may shrink its
/// spaces to fit a word, and a space hangs beside a picture wider than
/// its line.
```
