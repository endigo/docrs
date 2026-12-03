# 0007. Pagination, keeps and the layout sink contract

- Status: Accepted
- Date: 2026-12-03

## Context

Pagination places lines, rows and notes and reports them to a sink (PDF painter, records).

## Decision

- Sink calls come once a placement is final; an `Err` stops pagination.
- Widow control defaults on, as in Word for Mac.
- Keep-with-next chains break the page when the chain and the first lines after it, with footnotes, do not fit; a chain taller than a page moves only when it reaches rows kept with the next; a manual break ends the chain; measuring stops past a page's height.
- A section's first page keeps space before.
- The split loop always places at least one line per page so it terminates.
- A line or table row ending up to 0.0001 pt past the body's bottom stays on the page; one ending further moves on. Word for Mac 16.115 keeps one ending 0.000098 pt past and moves one ending 0.000146 pt past, in modes 12 and 15, with line heights not rounded to twips (`p29-page-bottom`, `review-pr184`).
- Headers and footers leave each page its own room; a line taller than any page's room is placed at once.

## Consequences

Pagination is deterministic and bounded; keeps follow Word's measured chain behaviour.

## Code

- `crates/docrs/src/layout/flow.rs`: `Sink`, `Flow`, `Flow::keep_chain`, `Flow::chain_need`
- `crates/docrs/src/layout/flow/split.rs`: `split_row`
- `crates/docrs/src/layout/model/build.rs`: `paragraph`
