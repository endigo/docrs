# 0006. Line height and paragraph spacing

- Status: Accepted
- Date: 2026-12-03

## Context

Line heights and spacing collapse rules decide page breaks; Word for Mac's rules were measured (`line-heights`, `an*`, `bl*`, `rv178-lines`).

## Decision

- A line stacks the largest ascent (line gap above) on the largest descent; multiple spacing adds each font's extra below the descent; at-least adds above; exact and sub-1 multiples put the baseline at 0.8.
- An inline object sits on the baseline with the text's tail below it; alone on its line it keeps the mark's extra but not the descent.
- Blanks (spaces, tabs, leaders) raise a line only when nothing else is on it; list labels count ascent only.
- The extra height of multiple spacing may overflow the bottom margin; the last line needs only its fit height.
- Paragraph gap is the larger of space after and before unless they add up (`doNotUseHTMLParagraphAutoSpacing`); contextual spacing between same-style paragraphs; no automatic spacing at a story's start or between list items; space kept after a page break is what the previous space after did not cover; pre-2013 pageBreakBefore keeps space.
- `w:beforeLines`/`afterLines` are hundredths of a 12 pt line, cascaded apart from points; lines win unless zero.

## Consequences

Vertical positions match Word's measured cases; the gap rules are shared by body, cells and notes.

## Code

- `crates/docrs/src/layout/flow.rs`: `Line`, `Extent`, `Extent::add_label`, `Extent::or_blank`, `line_height`, `baseline`, `Open`, `close`, `Para::opening_spacing`, `gap`, `space_after_break`, `spacing`, `covered`, `between_list_items`, `Flow::space_above`, `chain_need`
- `crates/docrs/src/layout/fonts.rs`: `Face::ascent`
- `crates/docrs/src/layout/model/mod.rs`: `Para`, `Model`, `Builder`
- `crates/docrs/src/layout/model/props.rs`: `PPr`, `PPr::space_before`, `lines`
