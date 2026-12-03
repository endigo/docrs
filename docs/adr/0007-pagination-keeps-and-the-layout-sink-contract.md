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

## Consequences

Pagination is deterministic and bounded; keeps follow Word's measured chain behaviour.

## Code

- `crates/docrs/src/layout/flow.rs`: `Sink`, `Flow`, `Flow::keep_chain`, `Flow::chain_need`
- `crates/docrs/src/layout/flow/split.rs`: `split_row`
- `crates/docrs/src/layout/model/build.rs`: `paragraph`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
/// Each call comes once its placement is final; an `Err` stops pagination.
```

```
/// Nothing placed in this section yet (its first page keeps space
/// before).
```

```
/// Before a keep-with-next chain: break the page when the chain and
/// the first lines of what follows it, with their footnotes, do not fit.
/// Word for Mac moves a chain taller than a page only when it reaches
/// rows kept with the next.
```

```
/// What a keep-with-next chain from `blocks[start]` at `y` needs, with
/// the first lines of what follows it. A manual page break ends what
/// has to fit, with its line; a table's rows kept with the next carry
/// the chain through it. Measuring stops past a page's height.
```

```
/// Word for Mac 16.115 keeps a line or row ending 0.000098 points past the
/// body's bottom and moves one ending 0.000146 past, in modes 12 and 15, with
/// line heights not rounded to twips (`p29-page-bottom`, `review-pr184`).
```

`crates/docrs/src/layout/flow/split.rs`

```
// Headers and footers leave each page its own room. A line
// taller than any page's room is placed now; else, as a
// paragraph's line, one is placed only when no cell can
// place one, so each page places a line and the loop ends.
```

`crates/docrs/src/layout/model/build.rs`

```
// Word for Mac applies widow control unless it is turned off.
```
