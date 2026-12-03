# 0025. PDF navigation: links, destinations and outline

- Status: Accepted
- Date: 2026-12-03

## Context

Links and bookmarks must work in viewers and be safe.

## Decision

- Internal links go to named destinations (so a link may precede its bookmark); `_top` is built in at page 1's text area; bookmark names match case-insensitively, first wins.
- Only http, https, mailto and tel URIs are written, 7-bit with percent-encoding; never Launch, JavaScript or file actions.
- Destination names are ASCII with percent-encoding because readers order non-ASCII name-tree keys differently; 64 names per leaf.
- Link rectangles extend 2.16 pt past the text (Word's), through justified gaps and space after; destinations 2.16 pt left of the text, `/XYZ` as Word writes them.
- Outline: every item open, skipped levels nest, titles flattened and include labels but not note references.
- Link ids keyed by paragraph and order so per-page copies and repeated header rows keep theirs.

## Consequences

Navigation works across viewers without executable actions.

## Code

- `crates/docrs/src/layout/model/build.rs`: `Builder::hyperlink`, `field_link`
- `crates/docrs/src/layout/model/look.rs`: `Link::to`
- `crates/docrs/src/pdf/nav.rs`: `(module)`, `ADJACENT`, `NAME_TREE_LEAF`, `DEST_INDENT`, `DOCUMENT_START`, `Target`, `Navigation::write_outline`, `bookmark_key`, `ascii_uri`, `outline_title`, `dest_key`, `spot_destination`
- `crates/docrs/src/pdf/places.rs`: `LINK_MARGIN`, `Places`, `ParaKey`, `Places::links`, `title`
- `crates/docrs/src/pdf/preflight.rs`: `field`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/model/build.rs`

```
/// `w:hyperlink`'s link: its relationship's target, with its bookmark as
/// the fragment, else the bookmark. A relationship to `#name` is the
/// bookmark `name`. Made once a relationship and bookmark.
```

```
/// A HYPERLINK field's target: its URI (with `\l`'s bookmark as the
/// fragment), else the bookmark; a URI `#name` is the bookmark `name`.
```

`crates/docrs/src/layout/model/look.rs`

```
/// A link to `uri`: `#name` is the bookmark `name`, as Word reads it.
```

`crates/docrs/src/pdf/nav.rs`

```
//! Links, named destinations and the outline: gathered while pages are
//! painted, written with the pages.
//!
//! Internal links go to named destinations, so a link may name a bookmark
//! that a later page sets. `_top` is built in: the top of page 1's text
//! area, as in Word's PDF. Only `http`, `https`, `mailto` and `tel` URIs
//! are written; no Launch, JavaScript or file action ever is.
```

```
/// Parts of one link on one line closer than this, in points, are one rect.
```

```
/// Entries per leaf of the `/Dests` name tree.
```

```
/// Word's PDF destinations start this far left of the text, in points.
```

```
/// The anchor of Word's "Top of the Document" link, which needs no bookmark.
```

```
/// Allowed and 7-bit ASCII.
```

```
/// Part `rect` of link `id` on `line` (the painter's line index) of
/// `page`. A part touching the previous part of the same link on the
/// same line extends its rectangle.
```

```
/// A bookmark on the line of `page` whose text starts at `left` and
/// whose top is `top`; the first of a name, in any case, wins.
```

```
/// The left and top of page 1's text area, where `_top` goes. Without
/// it, `_top` goes to the top of page 1.
```

```
/// Every item open; a heading deeper than the one before it is its
/// child whatever levels it skips.
```

```
/// Word matches bookmark names without regard to case.
```

```
/// `/URI` is 7-bit ASCII (ISO 32000-1 12.6.4.7): other bytes, controls and
/// spaces are percent-encoded.
```

```
/// Line breaks, tabs and other controls become spaces, runs of spaces one.
```

```
/// A destination's name in the PDF: the bookmark name with `%`, controls
/// and non-ASCII bytes percent-encoded. Readers order name tree keys
/// differently once they are not ASCII (an independent PDF checker decodes them as text).
```

```
/// `[page /XYZ x top 0]`, as Word writes a bookmark's destination.
```

`crates/docrs/src/pdf/places.rs`

```
/// Word's link rectangles reach this far, in points, past the text's ends
/// (measured in Word for Mac's PDFs).
```

```
/// Each hyperlink's id by its paragraph and its order among the
/// paragraph's links, so a repeated header row's links and a page
/// header's keep theirs whatever a page number before them shows.
```

```
/// A repeated header row paints its paragraphs again.
```

```
/// A paragraph by its story and its node in the story's part: a header or
/// footer with a field is painted from a copy laid out for each page.
```

```
/// One rectangle per hyperlink on the line, from its first piece to
/// the end of its last drawn one, the spaces between its words and
/// their justified gaps included. As Word's, it reaches
/// [`LINK_MARGIN`] past each end, to the right edge of the text when
/// the link goes on onto the next line, and on the paragraph's last
/// line down through its space after.
```

```
/// A heading's text with its list label, as the outline shows it; its note
/// references are left out.
```

`crates/docrs/src/pdf/preflight.rs`

```
// The target is a nested field's result, unknown here.
```
