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
- A page shows the first-page story with a distinct first page (`w:titlePg`), the even one with `w:evenAndOddHeaders`, else the default; none when the section and those before it name none of that type.
- Mode 15 header and footer lines move below objects placed from the page or their paragraph, and a footer's below a top-and-bottom or square object placed from the margin; one placed from the margin leaves a header's lines and lands elsewhere than its position (`ha09`, `ha19`, `ha20`), which is reported. A line a contour keeps out moves down by its single height and space above until it clears it.
- A footer frame with a written size or vertical alignment, or one after a table or framed paragraph, before a framed paragraph, or first with space before the next paragraph, stays in the flow as unmeasured (`fr04`, `fr08`).
- A text box is drawn when it is an anchored box with no wrapping, unrotated and unflipped, with a plain fill and outline and no effects, one column of horizontal text, not linked, holding no table or floating object, and with no style text colour other than the one automatic text takes on its fill.

## Consequences

Header/footer geometry matches Word in the probes; unmeasured placements stay in the flow and are reported (#200, #206).

## Code

- `crates/docrs/src/layout/furniture.rs`: `MIN_BODY`, `STORY_CAP_MARGIN`, `page`, `Furniture::pick`, `Furniture::place`, `place`, `Furniture::text_box`, `below_bands`, `moves_lines`
- `crates/docrs/src/layout/model/mod.rs`: `Beside`, `Model`, `Model::shows`, `shows_first`, `paragraph_style_named`
- `crates/docrs/src/layout/model/text_box.rs`: `DEFAULT_INSETS`, `DEFAULT_LINE_WIDTH`, `BoxFrame::text_insets`
