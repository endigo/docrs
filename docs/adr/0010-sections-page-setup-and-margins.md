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

## Consequences

Section geometry matches Word in measured cases; multi-column layout is #193.

## Code

- `crates/docrs/src/layout/flow.rs`: `Flow::next_section`, `next_section`, `Flow::needs_blank_page`, `place_para`
- `crates/docrs/src/layout/furniture.rs`: `PageAt`, `Furniture::restart_after`
- `crates/docrs/src/layout/mod.rs`: `Sections::visit`
- `crates/docrs/src/layout/model/mod.rs`: `Page`, `Section`, `section_properties`, `page_of`, `unequal_column`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
/// Start section `next` after the current paragraph: on this page when
/// it is continuous on paper of the same size, else on a new page, after
/// a blank one when an even or odd start needs it.
/// `empty_mark`: the top of the breaking paragraph's line when it is empty.
```

```
// Word gives an empty section-break paragraph ending a page no height.
```

```
/// Word gives an even or odd start the parity of the number its first
/// page shows, not of the physical page.
```

```
// Word reports an empty section-break paragraph where the
// paragraph before it starts.
```

`crates/docrs/src/layout/furniture.rs`

```
/// Added before an odd or even section start: Word draws nothing on it.
```

```
/// A continuous section starting at `start` begins on the open page,
/// which keeps its number; Word for Mac numbers the next one as if it
/// had shown `start`.
```

`crates/docrs/src/layout/mod.rs`

```
/// Section breaks are found at any depth, as the layout model finds
/// them; a break paragraph's own bookmarks belong to the section it ends.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// `w:top` (`w:bottom`) is negative: the margin is its absolute value
/// and the header (footer) never moves the body.
```

```
/// The body's column width: `text_width`, or the one column's own
/// width when the section lists it with `w:equalWidth` off.
```

```
/// `w:vAlign`: where the body sits between the margins; `both` is top.
```

```
/// Section properties in body order: those ending a section inside a
/// paragraph, then the body's own (the last section).
```

```
// Word for Mac 16.115 (`mm01` to `mm13`): a gutter at the top stops the
// margins mirroring; with distinct even headers alone the gutter goes
// to the other side on even pages.
```

```
/// The width of a section's one column when its `w:cols` turns
/// `w:equalWidth` off: the first `w:col` when `w:num` is 1, else the only one
/// listed. Word ignores `w:col` otherwise (Word for Mac 16.115, `cw01` to
/// `cw05`, `rv178-col-two-listed`).
```
