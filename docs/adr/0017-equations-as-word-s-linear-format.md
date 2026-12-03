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
- A math run takes the paragraph's properties under its own, with `m:sty` (letters slanted when absent) unless `m:nor` makes it ordinary text; its font is the one it names when supplied, else Cambria Math when supplied, else the paragraph's. A character the face lacks comes from the next face of the chain on the same line.
- A supplied font's MATH table is used only when its script sizes are percentages, its shifts within an em and its space after a script within half an em. Script space after is left out so only operator spacing shows.

## Consequences

Equations take Word's height and copy as linear text, but are not typeset.

## Code

- `crates/docrs/src/layout/model/equation.rs`: `(module)`, `MATH_FONT`, `lone_equation`, `equation`, `Builder::math_para`, `Builder::scripts`, `Builder::math_rpr`, `Builder::math_font`
- `crates/docrs/src/layout/model/math.rs`: `(module)`, `CAMBRIA_MATH`, `MathScripts::read`, `linear_text`, `levels`, `operator_space`, `Line`, `Line::nary`, `tests::PLAIN`
- `crates/docrs/src/layout/model/mod.rs`: `Equation`
