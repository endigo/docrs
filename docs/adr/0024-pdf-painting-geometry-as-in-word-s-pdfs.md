# 0024. PDF painting geometry as in Word's PDFs

- Status: Accepted
- Date: 2026-12-03

## Context

Lines, borders, underlines and fills must sit where Word for Mac draws them.

## Decision

- Word draws on a 1/300 in grid: line thickness rounded down to 0.24 pt steps; table fills and borders snap to it; horizontal table lines below their grid line, vertical centred; sides first so horizontals draw corners; doubles open into each other.
- Paragraph boxes: filled rectangles for solid lines, dashed strokes for broken ones; text boxes clip lines past their bottom.
- Underlines: single/dotted/dashed at the face's post line; double, thick, heavy and wavy from a size-placed top with fixed point lengths; strikethrough per run, raised with it; trailing spaces highlighted, not underlined.
- Synthetic bold stroked size/32.3 and scaled 0.98, italic sheared 87/256, about the raised baseline.
- Glyph positions via TJ, following the pen as a reader computes it; shifts below 0.01 em dropped.
- Layers: header/footer under body; behind-text, text, in-front by relativeHeight; cell fills under text and lines over it.
- Bar tabs 0.24 pt with the left edge at the stop, through space after on the last line; pictures clipped to exact-height lines.

## Consequences

Painted output overlays Word's PDFs in the measured cases; mixed-size underlines are fitted (#216).

## Code

- `crates/docrs/src/layout/strokes.rs`: `drawn_strokes`, `drawn_side`, `strokes`
- `crates/docrs/src/pdf/boxes.rs`: `(module)`, `DEVICE`, `dash`, `open_text_box`
- `crates/docrs/src/pdf/decorate.rs`: `Span`, `ink`, `Pattern`, `SHAPE_TOP`, `DOUBLE_GAP`, `HEAVY`, `WAVE_DROP`, `strikes`, `draw`, `wave`
- `crates/docrs/src/pdf/paint.rs`: `(module)`, `SYNTHETIC_STROKE`, `Painter`, `BAR_WIDTH`, `SEPARATOR_STEP`, `drawn_glyph`, `Painter::bars`, `Painter::spans`, `draw`, `MIN_SHIFT`, `tj`, `line`, `filled`
- `crates/docrs/src/pdf/picture.rs`: `Pictures::page_stream`
- `crates/docrs/src/pdf/table.rs`: `(module)`, `fills`, `borders`, `open`, `runs`, `Ranked`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/strokes.rs`

```
/// [`row_strokes`] where Word draws them: each vertical line centred half
/// the left border right of its grid line, and the horizontal ones from the
/// first's left side to the last's right side.
```

```
// Columns of no width put several grid lines on one place.
```

```
// The table's top and bottom, and those a page break draws, cover the
// corners; a line between rows stops at the outer sides unless it is a
// double, which opens into them.
```

```
// A part with no height has no sides; nor would they read as vertical.
```

`crates/docrs/src/pdf/boxes.rs`

```
//! Paragraph borders and shading. As in Word for Mac's PDFs, fills and
//! solid lines are filled rectangles; broken lines are stroked with a dash.
```

```
/// Word for Mac draws a line in whole 1/300ths of an inch, rounded down,
/// with its inner edge where the border's width puts it (measured).
```

```
/// A broken style's dash pattern, in drawn widths (Word for Mac's PDFs).
```

```
/// Opens a text box's layer: its fill, its outline on its edge, then a
/// clip to its frame, as Word for Mac hides the lines past a box's bottom
/// (`tb1-frame`), and the text state a page starts with.
```

`crates/docrs/src/pdf/decorate.rs`

```
/// An ordinary space after the line's last other piece: highlighted,
/// not underlined or struck.
```

```
/// The colour `colour` draws in, for text shaded `look`'s shading, else
/// the paragraph's or its text box's fill `under`: `auto` is white on a
/// [dark](Rgb::dark) one, else black; a highlight never changes it.
```

```
// Word for Mac 16.115's underline shapes, measured on Inter 11 pt and
// Times New Roman 11 and 16 pt. Single, dotted and dashed lines take the
// face's `post` line; double, thick, heavy and wavy ones start at a top
// placed by the size and take widths from the face's thickness. Lengths
// are fixed in points, whatever the size or face.
```

```
/// Where double, thick, heavy and wavy lines start below the baseline, in
/// ems (0.72 pt at 11 pt, 0.96 at 16).
```

```
/// Double: two lines half the face's thickness, this far apart.
```

```
/// Thick and heavy lines are this many face thicknesses wide.
```

```
/// A wave: from peak to trough the face's thickness, its top this far
/// below the shapes' top; stroked 0.24 pt (heavy 0.96), 2.4 pt long,
/// clipped to a 2 pt band. A double wave is two plain ones 0.48 pt apart,
/// each clipped to 1 pt. Word's bands were measured at 11 pt; a band is
/// never narrower than its wave and stroke, so larger waves are not cut.
```

```
/// Word's underline under a stretch mixing sizes is at 0.88 of the largest
/// run's position and 0.86 of its thickness (fitted to Word for Mac on
/// Inter, 8–24 pt: within 0.25 pt for two sizes; Word's own rule is not
/// known). Raised and lowered runs, super- and subscript included, are
/// underlined with the text on the baseline and do not count.
```

```
/// Strikethrough at each run's own line, raised with the run; a double
/// one is two lines a thickness apart on either side of it.
```

```
// The pattern runs from the page's left edge, so stretches of
// one underline keep its rhythm.
```

```
// A cubic's control points 4/3 out put its peak at the wave's height.
```

```
// Whole periods left of the page are skipped, which keeps the phase.
```

`crates/docrs/src/pdf/paint.rs`

```
//! The painter: a layout sink that draws each line where layout placed it,
//! every glyph at the x layout measured, in the face that measured it.
```

```
/// Word for Mac's synthesized styles (measured): a bold face drawn from a
/// regular one is stroked size / 32.3 wide and scaled to 0.98 of its height
/// (layout adds its wider advance), and an italic one is sheared 87/256.
```

```
/// Table cells' fills and border lines, the body's and the headers'
/// and footers' apart: the fills under the text, the lines over it.
```

```
/// Paragraph boxes' shading, the body's and the headers' and footers'
/// apart, each over its cells' fills and under its text.
```

```
/// Word for Mac strokes a bar tab 0.24 pt wide, its left edge at the stop.
```

```
/// Word for Mac sets lines on a 1/300-inch grid: a note separator's rule is
/// its run's strikeout, rounded to whole steps of this (0.72 pt in Calibri 10 and
/// 11 pt, 0.48 in Times New Roman, Arial, Cambria, Georgia and Helvetica
/// at 10 to 12 pt, all 42 memo and showcase corpus PDFs).
```

```
// A bold fallback symbol is filled emboldened; it takes the
// synthesized bold's height.
```

```
/// A vertical rule for each bar tab of `para`, from the line's top to
/// its bottom, and on the paragraph's last line through its space after
/// (Word for Mac, measured).
```

```
/// The decorations' view of `pieces` at `origins`, `left` from the
/// page's left edge, `tab_end` giving the stop each tab moves to; none
/// when no piece is decorated. Ordinary spaces after the last drawn
/// piece trail, before a line break too, as Word leaves them; tabs and
/// no-break spaces do not.
```

```
// The rise is in the matrix, not `Ts`, so a synthesized style shears
// and scales about the raised baseline.
```

```
/// Shifts smaller than this, in thousandths of an em, are left out: they
/// only undo the rounding of `/W`, and the pen keeps the error bounded.
```

```
/// The `TJ` array that sets each glyph at its x: after a glyph, the
/// pen moves by the advance `/W` gives it, and a number moves it on to
/// the next glyph's x. The pen is followed as a reader computes it, from
/// the numbers as written, so no rounding accumulates.
```

```
// Word for Mac clips a picture to a line of exact height (measured).
```

```
/// Where a line's highlight and shading start below its top, and how tall
/// they are. Word for Mac 16.115 leaves unfilled what at-least spacing adds
/// above the text, and what multiple spacing, or a cell's taller paragraph
/// mark, adds below the descent; an exact line is filled whole.
```

`crates/docrs/src/pdf/picture.rs`

```
/// The page's content stream: the headers' and footers' layer under
/// the body's, each its behind-text objects, its text, then its
/// in-front objects, by `relativeHeight`.
```

`crates/docrs/src/pdf/table.rs`

```
//! Table cells' fills and border lines. Word for Mac snaps both to its
//! 1/300-inch device grid, draws a horizontal line below its grid line, and
//! above the table's bottom and a page's end, and centres a vertical one.
```

```
/// The fills of row `row`'s part `slice`, its top-left at `origin`: as in
/// Word, between the side borders.
```

```
/// A page's border lines, each maximal run once. The sides are drawn
/// first, so the horizontal lines draw the corners they cross, as in Word.
/// `strokes` as runs onto `out`, failing once `out` passes `cap` bytes, so
/// a page's border bytes are capped as they are written. Two doubles of one
/// width open into each other where they meet, as in Word: no line of one
/// crosses the other's gap.
```

```
// A double or triple line's lines and gaps are each drawn as thick.
```

```
// Ends snapped apart by less than this still meet.
```

```
/// Strokes as maximal runs: collinear strokes on the same side of their
/// line that touch join, and where two overlap with different borders
/// Word's ranking picks one.
```

```
// Adding zero makes -0.0 the 0.0 it equals.
```

```
/// A stroke's border on one grid line, ordered by Word's ranking, then the
/// one listed first.
```
