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
- An object placed from the margin is placed from where the header leaves the body, below the top margin when the header runs past it, and the top margin ends there (`t2p01`–`t2p05`, `mp01`–`mp07`). An object that keeps a band is moved onto the page, one taller than the page to its top; from mode 15 one above the page's top stays there.
- A header's or footer's story column is the margins'; the body's is its column. A right-aligned label keeps to the room beside an object; a row of lines beside objects takes its largest ascent and descent.
- A table row that crosses an object starts below it on every page; one that would leave no room below it on the page stays across the object and is reported (Word moves the table beside it, `rv03`, `rv04`).

## Consequences

The body's top and bottom and the lines beside objects match Word in measured cases. Unmeasured overlaps are reported (see #191, #200).

## Code

- `crates/docrs/src/layout/anchor.rs`: `Spot`, `ParaTop`, `Placer::margin_from`, `line`, `furniture`, `with_effect`, `keeps`, `para_top`
- `crates/docrs/src/layout/beside.rs`: `(module)`, `Lanes`, `Lanes::next_offset`, `row`
- `crates/docrs/src/layout/flow.rs`: `Breaker::settle_row`, `open`, `Flow::past_contour`, `place_para`
- `crates/docrs/src/layout/furniture.rs`: `Body::step_past`, `Band`, `Band::keeps_out`
- `crates/docrs/src/layout/model/object.rs`: `(module)`, `Object`, `vml_placement`
