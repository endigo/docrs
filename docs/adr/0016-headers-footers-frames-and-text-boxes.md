# 0016. Headers, footers, frames and text boxes

- Status: Accepted
- Date: 2026-12-03

## Context

Headers and footers push the body and are clipped; Word for Mac's rules were measured (`hm*`, `fb*`, `fp*`, `mq*`, `ff*`, `fr*`, `bq*`, `tb*`, `leftovers-f*`).

## Decision

- The body moves down (up) when the header (footer) passes the margin, unless the margin is exact; with no header the body starts at the margin; the body keeps at least 36 pt.
- Story lines are drawn while their top is less than half the page less 10 pt from the story's edge; below mode 15 a story ends before an inline object past half the page.
- Mode-15 footers are laid out from the bottom margin, then from s1, keeping s1's layout when s2 moves no line (or under 1 pt below a margin object); under a long header Word draws s2's layout.
- Header and footer lines move below bands from mode 15 for anchors from the page or paragraph; below 15 they stay.
- Footer frames from the text with no wrap sit `w:y` below the previous paragraph's end or the next block's start and take no room.
- Text boxes: inset defaults 0.1/0.05 in, 0.75 pt default line, text half the outline further in, autofit height.
- With a page background Word adds empty header/footer paragraphs (found by style name).

## Consequences

Header/footer geometry matches Word in the probes; unmeasured placements stay in the flow and are reported (#200, #206).

## Code

- `crates/docrs/src/layout/furniture.rs`: `MIN_BODY`, `STORY_CAP_MARGIN`, `page`, `Furniture::pick`, `Furniture::place`, `place`, `Furniture::text_box`, `below_bands`, `moves_lines`
- `crates/docrs/src/layout/model/mod.rs`: `Beside`, `Model`, `Model::shows`, `shows_first`, `paragraph_style_named`
- `crates/docrs/src/layout/model/text_box.rs`: `DEFAULT_INSETS`, `DEFAULT_LINE_WIDTH`, `BoxFrame::text_insets`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/frames.rs`

```
/// The height its lines take from the header (footer) distance, as
/// the body is pushed by: their content height with paragraph
/// spacing, or the shown lines' when it is cut short.
```

```
/// A header's or footer's: `band` (it keeps the body out of its
/// height), `beside` (the body's lines run beside it) or
/// `nothing`. `None` for the body's and notes', which take no room.
```

`crates/docrs/src/layout/furniture.rs`

```
/// The body keeps at least this much of the page's height.
```

```
/// A story's lines start less than half the page less this from its edge.
```

```
/// A mode 15 footer under an object placed from the margin keeps its layout
/// from s1 when the one from s2 moves its lines less than this (`fp02`: 0.17
/// pt); the bound is unmeasured.
```

```
// Word pushes the body down (up) when the header (footer) runs past
// the top (bottom) margin, unless that margin is exact; with no
// header (footer) the body starts at the margin (`hm01` to `hm15`).
// A footer leaves the body at least its least height below the
// header. The bands of their wrapping objects at its edge move it
// further (`hw01` to `hw14`), to at most its bottom, where one line
// goes on each page (`e01`, `e07`).
```

```
/// The first page's story with a distinct first page, an even page's
/// with distinct even pages, else the default; none when the section
/// and those before it name none of that type.
```

```
/// Emit a story's lines and give its height, at most a footer's room,
/// and its wrapping objects' bands. Lines from half the page less 10 pt
/// past the story's edge on are not drawn: a header's below the header
/// distance, a footer's above its bottom (measured from its top, as for
/// a header); nor are a footer's lines past its room.
```

```
// Word for Mac draws a header's lines while their top is less than
// half the page less 10 pt below the header distance, whatever the
// margins; the body then starts below the last one's space after.
```

```
// Below compatibility mode 15, Word for Mac 16.115 ends a story
// before a line whose inline object reaches past half the page, and
// the rest takes no room (`leftovers-f1` to `f3`, `pr124`).
```

```
// Word for Mac lays a mode 15 footer out from the bottom
// margin: that height (s1) ends the body. Laid out again
// from s1, its height places it at s2, unless the layout
// from s2 moves no line where the one from s1 did: then
// it keeps that one (`yq04`, `fb01` to `fb05`, `rq01`,
// `mq01` to `mq03`). Below an object from the margin it
// also keeps it when the layout from s2 moves a line
// under 1 pt (`fp02`, `fp05`); under a header past the
// top margin it draws it, and the body keeps the
// footer's own height (`mp01`, `mp07`).
```

```
// Under a header past the top margin Word draws
// the layout from s2 even then (`mq04`).
```

```
// Leaving out what follows such a picture is Word's layout; what
// it does with one in a story's table is unmeasured.
```

```
/// A text box's lines inside its insets, with its fields' values on
/// the page. Word for Mac aligns the text with its last paragraph's
/// space after and fits an `a:spAutoFit` box's height to it
/// (`tb1-frame`, `tb2-autofit-layers`).
```

```
/// How far a header's or footer's lines move down: each from compatibility
/// mode 15 that a band crosses, with the space above it, starts at its
/// bottom (`hw18`, `ha01` to `ha21`, `hc05`, `fb01`); one a contour keeps
/// out moves down by its single height and space above until it clears it
/// (`hc01`, `hc04`, `hcp07` to `hcp11`; a footer's, `rq05`). Those after
/// it follow. Below mode 15 they stay.
/// Each test against a contour is charged its points.
```

```
/// Word for Mac moves a mode 15 header's or footer's lines below an object
/// placed from the page or its paragraph (`ha10`, `ha21`, `fb01`, `fb03`),
/// and a footer's below a top-and-bottom or square one placed from the
/// margin (`fp01` to `fp05`, `mq01`, `mq02`); one placed from a margin
/// leaves a header's and lands elsewhere than its position (`ha09`, `ha19`,
/// `ha20`).
```

`crates/docrs/src/layout/model/mod.rs`

```
/// A frame from the text with no wrap, which a footer places beside
/// its lines ([`Beside`]).
/// One with a written size or a vertical alignment is not: unmeasured
/// (`fr08`).
```

```
/// A footer's frame (`w:framePr`) from the text with no wrap, of one
/// paragraph or several in a row with the same `w:framePr`: Word for Mac
/// places it `w:y` below where the paragraph before it ends with its space
/// after, or where the block after it starts, and it takes no room (`ff01`
/// to `ff03`, `fp04`, `fr01` to `fr03`, `fr05` to `fr07`, `fr09`).
```

```
/// Each run of blocks framed alike that a footer places beside its lines,
/// with its place and what it is placed from (into the blocks left in the flow), or
/// `None` where Word's place is unmeasured and it stays in the flow: after
/// a table or a framed paragraph, before a framed paragraph, or first with
/// space before the paragraph after it (`fr04`).
```

```
/// With a page background (`w:background`), the header and footer a
/// page with none of its own shows.
```

```
/// Whether some page shows `story`: the body, and each section's
/// default header and footer, its first-page ones with `w:titlePg` and
/// its even-page ones with `w:evenAndOddHeaders`.
```

```
/// With a page background, Word for Mac 16.115 lays out each header the
/// first section names with an empty paragraph after its own, but not a
/// later section's (`bq02`); a page with no header shows an empty paragraph
/// in the style named `header` and that one, and a page with no footer one
/// in the style named `footer` (`hm45` to `hm57`, `bq01` to `bq09`, modes
/// 12 to 15).
```

```
/// The id of the paragraph style Word names `name` (any case), which Word
/// takes for its header and footer whatever the id (`bq07`, `bq08`).
```

`crates/docrs/src/layout/model/text_box.rs`

```
/// `bodyPr`'s inset defaults: 0.1 inch beside the text, 0.05 inch above
/// and below.
```

```
/// A DrawingML line without `w` is 0.75 pt wide.
```

```
/// The edges of the text area inside a box: Word for Mac keeps the text
/// half the outline's width further in than the insets (`tb1-frame`).
```

```
/// An anchored text box with no wrapping: an unrotated, unflipped
/// rectangle with a plain fill and outline and no effects, one column of
/// horizontal text, not linked to another box, holding no table nor
/// floating object, and no style text colour but the one automatic text
/// takes on its fill.
```
