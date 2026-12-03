# 0017. Equations as Word's linear format

- Status: Accepted
- Date: 2026-12-03

## Context

Office Math is not typeset; equations must be measured and drawn consistently and extract as readable text.

## Decision

- An equation is one line of Word's linear format (`a^2+b^2=c^2`), measured and drawn as the same string, given to the PDF as ActualText.
- Scripts are smaller and raised/lowered by Cambria Math's MATH constants (from a supplied font's table when sane, else Word's copy); operator spacing medium/thick, none inside scripts.
- A lone `m:oMath` is a display equation, stacked as tall as Word stacks it (capped at 16 lines); `m:oMathPara` centres by default.
- Cambria Math is drawn only when supplied; the font never needs a family the paragraph does not; n-ary operands take a space instead of Word's ▒.

## Consequences

Equations take Word's height and copy as linear text, but are not typeset.

## Code

- `crates/docrs/src/layout/model/equation.rs`: `(module)`, `MATH_FONT`, `lone_equation`, `equation`, `Builder::math_para`, `Builder::scripts`, `Builder::math_rpr`, `Builder::math_font`
- `crates/docrs/src/layout/model/math.rs`: `(module)`, `CAMBRIA_MATH`, `MathScripts::read`, `linear_text`, `levels`, `operator_space`, `Line`, `Line::nary`, `tests::PLAIN`
- `crates/docrs/src/layout/model/mod.rs`: `Equation`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/model/equation.rs`

```
//! Equations in the layout model: each one's linear form in its runs'
//! looks, with subscripts and superscripts set small and lowered or
//! raised, and a display equation as tall as Word stacks it.
```

```
/// Word's math font, drawn only when the document or the caller supplies it.
```

```
/// The paragraph's only content is this `m:oMath`, which Word then sets as
/// a display equation.
```

```
// A character the face lacks is drawn in the next face
// of the chain that has it, on the equation's line.
```

```
/// `m:oMathPara`, aligned as its `m:jc` says (Word's default centres it).
```

```
/// Cambria Math's script geometry: from the supplied font's MATH table
/// when there is one, else as Word's copy has it.
```

```
/// A math run's properties over the paragraph's, with its `m:sty`
/// (letters slanted when it has none, as Word does) unless `m:nor`
/// makes it ordinary text.
```

```
/// The font a math run's slot is laid out in: the one it names when
/// that is supplied, else Cambria Math when supplied, else the
/// paragraph's, so that an equation never needs a font its paragraph
/// does not.
```

`crates/docrs/src/layout/model/math.rs`

```
//! Office Math as one line of text, after Word's linear format, so that an
//! equation is measured and drawn as the same string.
```

```
/// Cambria Math's MATH table, read from the copy in Word for Mac 16.115's
/// fonts (2048 units per em). Word sets every equation in Cambria Math, so
/// this is Word's script rule whatever font draws the equation.
```

```
/// A font's MATH table (OpenType `MathConstants`), when its script
/// sizes are percentages, its shifts within an em and its space after a
/// script within half an em.
```

```
// The value records after the four header fields: 4 bytes each.
```

```
/// The linear text, `^` and `_` included: what a reader extracts and a
/// warning quotes.
```

```
/// How many text lines tall Word stacks `math` in a display: a fraction
/// stacks its numerator on its denominator, a matrix or equation array
/// its rows, an n-ary operator or a limit its limits at script size;
/// stacks nest by adding. Past [`MAX_LEVELS`], one line.
```

```
/// The space Word sets on each side of a binary operator (a medium math
/// space) or a relation (a thick one), in ems.
```

```
/// In a script or a limit, where Word sets no operator spacing.
```

```
/// `∑_(i=1)^n x`. Word puts `▒` before the operand; a space reads better
/// and every text font has one.
```

```
/// Cambria Math's scripts without the space after them, so that the
/// drawn text shows only operator spacing.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// An equation's pieces and its linear text, which a PDF gives them as
/// `ActualText` so that the equation copies as `a^2+b^2=c^2`.
```
