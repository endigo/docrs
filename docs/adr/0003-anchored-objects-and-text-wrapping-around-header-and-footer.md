# 0003. Anchored objects and text wrapping around header and footer objects

- Status: Accepted
- Date: 2026-12-03

## Context

Word places anchored drawings by `wp:positionH/V` and wraps text around them. docrs models only the room header and footer objects take from the body and their own story, as measured in Word for Mac 16.115 (`hw*`, `hcp*`, `bw*`, `rv*`, `e*`, `tq*`, `yq*` probes).

## Decision

- Only a header's or footer's wrapping object takes room from the body; body floating objects take none.
- Top-and-bottom objects keep a band; square objects keep a band when they span the column, else lines wrap beside them; tight/through wrap by polygon.
- Bands use the effect extent in all modes; from mode 15 objects above the page stay there, below mode 15 they are moved onto it.
- The first body line steps past a contour by its single height and space above (multiple spacing's extra not counted).
- Lines beside an object share a row: one height and baseline; a row beside an object stays on one page.
- Placement keys use the paragraph address plus story because per-page copies are freed and addresses reused.
- VML shapes: no `w10:wrap` takes no room, `topAndBottom` does, tight/through act as square, 9 pt default distance.

## Consequences

The body's top and bottom and the lines beside objects match Word in measured cases. Unmeasured overlaps are reported (see #191, #200).

## Code

- `crates/docrs/src/layout/anchor.rs`: `Spot`, `ParaTop`, `Placer::margin_from`, `line`, `furniture`, `with_effect`, `keeps`, `para_top`
- `crates/docrs/src/layout/beside.rs`: `(module)`, `Lanes`, `Lanes::next_offset`, `row`
- `crates/docrs/src/layout/flow.rs`: `Breaker::settle_row`, `open`, `Flow::past_contour`, `place_para`
- `crates/docrs/src/layout/furniture.rs`: `Body::step_past`, `Band`, `Band::keeps_out`
- `crates/docrs/src/layout/model/object.rs`: `(module)`, `Object`, `vml_placement`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/anchor.rs`

```
/// The width of the story's column: the body's column, or the margins'
/// in a header or footer (Word for Mac 16.115, `rv178-col-objects`).
```

```
/// Its address, told apart from another paragraph's only together with
/// the rest: a header or footer may be laid out from a per-page copy
/// freed before the next one is made.
```

```
/// Word for Mac places an object from the margin from where the header
/// leaves the body, below the top margin when the header runs past it,
/// and ends the top margin there (`t2p01` to `t2p05`, `mp01` to `mp07`).
```

```
// A paragraph's first line starts it again; a later one continues
// the paragraph only straight after its line before.
```

```
/// Where a header's or footer's anchor puts its extent and what it keeps
/// text out of. Word for Mac moves an object that keeps a band onto the
/// page, one taller than the page to its top (`hw12`, `hw16`, `e02`,
/// `e08`, `yq01`), but from compatibility mode 15 leaves one above the
/// page's top, whatever it is placed from (`tq01`, `tq04`, `yq02`, `yq03`);
/// it leaves others where they are (`e04`).
/// Also gives the extent grown by its effect extent ([`with_effect`]).
```

```
/// `rect` grown by the object's effect extent, which Word for Mac keeps
/// text out of as it does the extent, on each side and in compatibility
/// mode 14 too (`hm02`, `hm04`, `xe02`, `xe04`, `xe06`).
```

```
/// A top-and-bottom object keeps a band when it or its distance from text
/// overlaps the column (`e06`, `ee06`), a square one when they span it, a
/// contour one when its polygon crosses it. `bounds` is `rect` with its
/// effect extent.
```

```
/// The top of a paragraph whose first line starts at `line_top`, above
/// the space before it keeps there, which Word places objects from
/// (`hcp04`); `previous` is the bottom of its story's line before.
```

`crates/docrs/src/layout/beside.rs`

```
//! Header and footer objects the body's lines wrap beside: square, tight
//! and through wrapping that leaves a side of the column. Word for Mac
//! narrows each body line whose box crosses the object and its distance
//! from text to the column beside it, in any compatibility mode
//! (`bw01` to `bw23`).
```

```
/// A line had no room beside an object anywhere above the body's
/// bottom, and kept the column where it was.
```

```
/// Where a line `offset` below the first, `height` tall, that has no
/// room beside the objects there goes next: below a square picture,
/// with its paragraph's space before when it is the first line
/// (`rv06`); else down by its height, and that space (`hcp10`, `rv05`).
/// `None` when that is past the body's bottom.
```

```
/// The stretches a row of text from `start` to `limit` (from the column's
/// left) holds, left to right, within the indents (`bw13`): from the first
/// that holds its first word, `word` wide (`bw09`, `bw24`); none when no
/// stretch does. Word fills each in turn (`bw05`).
```

`crates/docrs/src/layout/flow.rs`

```
/// Gives the open row's lines one height and baseline, the largest
/// ascent and descent among them (`rv07`).
```

```
// No stretch it is held against is wider than the widest left in the
// row or the line's room; `holds` allows EPSILON past it.
```

```
// A right-aligned label keeps to the room beside the object.
```

```
/// Where a page's first line goes, `y` holding the space above it and
/// `height` its single height: down by both until they clear the
/// contour, at most to the body's bottom; a line it moves past that
/// is reported. Multiple spacing's extra does not count (`tt01`, `tt07`).
```

```
/// Where `table`'s row `height` tall from `y` goes: below the objects
/// that reach across the table there (`bw15`, `rv01`, `rv02`). One that
/// leaves no room below it on the page is left across the row, as
/// unmeasured (Word moves the table beside it, `rv03`, `rv04`).
```

```
// The pieces of a row beside an object stay on one page.
```

`crates/docrs/src/layout/furniture.rs`

```
/// Word for Mac moves the body's first line down by its own height
/// and space above until it clears a contour across the body's top
/// and the column, in any compatibility mode (`hcp01` to `hcp09`).
```

```
/// From compatibility mode 15, its story's lines it crosses move below it.
```

```
/// Whether the band keeps out a line `width` wide from `top`, `height`
/// tall, in the column from `left` to `right`: a contour leaves it a
/// side as wide as it needs, an empty line any (`hcp10`).
```

```
// A band counts the line's spaced height, a contour its single
// one (`tt01`); a header line with multiple spacing is unmeasured.
```

`crates/docrs/src/layout/model/object.rs`

```
//! Drawings and VML shapes: an inline one takes its place in a line, an
//! anchored (absolutely positioned) one is placed by its position; only a
//! header's or footer's wrapping one takes room from the body.
```

```
/// `wp:effectExtent` (left, top, right, bottom): the room past the
/// extent for effects and rotation, which an inline box takes and a
/// header's or footer's wrapping object keeps text out of.
```

```
/// Where an absolutely positioned VML shape is placed, as an anchored
/// drawing; `None` for one in the line. Without a `w10:wrap` type it takes
/// no room (`hl20` to `hl22`, `hl26`), with `topAndBottom` it does (`hv01`,
/// `hv07`); `tight` and `through` wrap as `square` (`hv04`). Its sides keep
/// 9 pt from text by default (`hl27`).
```
