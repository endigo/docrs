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
- A line's highlight and shading leave unfilled what at-least spacing adds above the text and what multiple spacing, or a cell's taller paragraph mark, adds below the descent; an exact line is filled whole. Automatic text is white on a dark shading or fill; a highlight never changes it.
- Table strokes are drawn as maximal runs: collinear strokes on the same side that touch join, and overlapping strokes with different borders take Word's ranking. A double or triple border's lines and gaps are each drawn as thick. Underline and wave patterns run from the page's left edge, so split stretches keep their rhythm.
- A note separator's rule is its run's strikeout rounded to whole grid steps (0.72 pt in Calibri 10 and 11, 0.48 pt in Times New Roman, Arial, Cambria, Georgia and Helvetica at 10–12 pt).

## Consequences

Painted output overlays Word's PDFs in the measured cases; mixed-size underlines are fitted (#216).

## Code

- `crates/docrs/src/layout/strokes.rs`: `drawn_strokes`, `drawn_side`, `strokes`
- `crates/docrs/src/pdf/boxes.rs`: `(module)`, `DEVICE`, `dash`, `open_text_box`
- `crates/docrs/src/pdf/decorate.rs`: `Span`, `ink`, `Pattern`, `SHAPE_TOP`, `DOUBLE_GAP`, `HEAVY`, `WAVE_DROP`, `strikes`, `draw`, `wave`
- `crates/docrs/src/pdf/paint.rs`: `(module)`, `SYNTHETIC_STROKE`, `Painter`, `BAR_WIDTH`, `SEPARATOR_STEP`, `drawn_glyph`, `Painter::bars`, `Painter::spans`, `draw`, `MIN_SHIFT`, `tj`, `line`, `filled`
- `crates/docrs/src/pdf/picture.rs`: `Pictures::page_stream`
- `crates/docrs/src/pdf/table.rs`: `(module)`, `fills`, `borders`, `open`, `runs`, `Ranked`
