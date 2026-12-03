# 0010. Sections, page setup and margins

- Status: Accepted
- Date: 2026-12-03

## Context

Section breaks change page size, margins, numbering and headers; Word for Mac's rules were measured (`mm*`, `cw*`, `hm*`).

## Decision

- A section starts on the same page only when continuous on paper of the same size; even/odd starts follow the shown number's parity; the blank page shows nothing.
- A negative margin is exact: header/footer never move the body.
- A gutter at the top stops mirroring; with distinct even headers alone the gutter flips on even pages.
- `w:cols` with `equalWidth` off: the first `w:col` when `num` is 1, else the only one listed; otherwise ignored.
- An empty section-break paragraph ending a page takes no height and reports at the previous paragraph's start; `vAlign both` is top; section properties in body order.
- A continuous section begins on the open page, which keeps its number; the next page is numbered as if it had shown the section's start.
- Section breaks are found at any depth, as the layout model finds them; a break paragraph's own bookmarks belong to the section it ends.
- Measured on Word for Mac 16.115: `mm01`–`mm13` for gutters, `cw01`–`cw05` and `rv178-col-two-listed` for column widths.

## Consequences

Section geometry matches Word in measured cases; multi-column layout is #193.

## Code

- `crates/docrs/src/layout/flow.rs`: `Flow::next_section`, `next_section`, `Flow::needs_blank_page`, `place_para`
- `crates/docrs/src/layout/furniture.rs`: `PageAt`, `Furniture::restart_after`
- `crates/docrs/src/layout/mod.rs`: `Sections::visit`
- `crates/docrs/src/layout/model/mod.rs`: `Page`, `Section`, `section_properties`, `page_of`, `unequal_column`
