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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
/// The height that must fit above the bottom margin: Word lets the
/// extra height of multiple line spacing overflow it.
```

```
/// The text extent of a line. Word for Mac stacks the largest ascent on
/// the largest descent of the fonts on the line, the line gap counting
/// above the text; multiple line spacing adds each font's share of extra
/// height (`extra`: the multiple less one), which [`baseline`] puts below.
```

```
/// A list label counts with its ascent only, plus the extra height of
/// the line's text font (the paragraph mark's on a line without text).
```

```
/// This extent, or `blank`'s where it has no text: spaces and tabs,
/// leaders included, raise a line only when nothing else is on it
/// (Word for Mac 16.115, `line-heights` lh06 to lh08, `review-pr175` r08).
```

```
/// The height of a line whose text is `text` points tall (multiple line
/// spacing included), `tail` of it below the baseline, and tallest object
/// `object` points. An object sits on the baseline with the text's tail
/// below it (Word for Mac 16.115: a 201.6 pt picture at 1.15 spacing makes
/// a 205.66 pt line).
```

```
/// From the line top (Word for Mac 16.115, the ascent including the line
/// gap): a multiple of 1 or more puts its extra below the descent,
/// at-least spacing above the ascent, and an exact line or a multiple
/// below 1 has its baseline at 0.8 of its height. A multiple line's object
/// taller than that has its bottom on the baseline, which is never below
/// the line's height less its descent (a line of a list label only).
```

```
/// Text other than spaces, tabs and a line break: a line with an
/// object and only those has the object alone (`hl02`, `hv10`, `hv13`).
```

```
// Word for Mac (the corpus's showcase pictures): an object alone on
// its line keeps the mark's extra spacing below it, not its descent.
```

```
/// Its space before at the start of the document or another story (a
/// header, footer, text box, or the first note of a page or of the
/// endnotes), where Word adds no automatic (HTML) spacing (`tr03`,
/// `tr07`, `an01` to `an14`).
```

```
/// The gap between `previous` and `para`: the larger of the previous
/// paragraph's space after and this one's space before, unless they add up.
/// A space after contextual spacing removed still covers the space before.
```

```
/// The space above a paragraph a page break moved to a new page (after a
/// next-page section break, `pageBreakBefore` before Word 2013, or a split
/// table row): Word keeps what the previous paragraph's space after did not
/// cover, or all of it where the two add up (`an23`, `an24`).
```

```
/// `previous`'s space after and `para`'s space before, after contextual
/// spacing removed either between paragraphs of one style.
```

```
/// The part of `para`'s space before that `previous`'s space after covers
/// where the two collapse: all of the space after even when contextual
/// spacing removed it (Word for Mac 16.115, `an23` and `an24`).
```

```
/// Automatic (HTML) spacing is not added between list items.
```

```
/// The space above `para` here: none at the top of a page (but the
/// first), else the gap after the previous paragraph.
```

```
// The last of them only needs its fitting height.
```

`crates/docrs/src/layout/fonts.rs`

```
/// Ascent plus line gap in ems: Word for Mac sets the gap above the
/// text, so on a line mixing fonts it adds to the ascent.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// The space after above it and its space before add up, under
/// `w:doNotUseHTMLParagraphAutoSpacing` (Word for Mac, `an19`, `an23`).
```

```
/// Before Word 2013 (compatibility mode under 15, or none), a paragraph
/// `pageBreakBefore` moves to a new page keeps some space before.
```

```
/// Automatic (HTML) paragraph spacing applies: without
/// `w:doNotUseHTMLParagraphAutoSpacing`, under which Word takes the
/// written space (`an06`, `an12`).
```

`crates/docrs/src/layout/model/props.rs`

```
/// `w:beforeLines` and `w:afterLines` in points, cascaded apart from
/// the points.
```

```
/// It opens a story with space before: written, or automatic only
/// when `html_spacing` is off (`w:doNotUseHTMLParagraphAutoSpacing`),
/// as [`Para::opening_spacing`](super::Para::opening_spacing) gives it.
```

```
/// The space before: the resolved lines unless zero, else the resolved
/// points, whichever level set each (Word for Mac 16.115, `rv178-lines`).
```

```
/// `w:beforeLines` or `w:afterLines` in points: hundredths of a 12 pt line
/// whatever the font and line spacing (Word for Mac 16.115, `bl01`-`bl14`).
```
