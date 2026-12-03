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
- A hyperlink's target is its relationship's target with its bookmark as the fragment, else the bookmark; a target `#name` is the bookmark `name`, as Word reads it. A HYPERLINK field's `\l` bookmark becomes the fragment. A target that is a nested field's result is unknown and not linked.
- Parts of one link on one line that touch join into one rectangle. Outline titles turn controls into spaces and runs of spaces into one.

## Consequences

Navigation works across viewers without executable actions.

## Code

- `crates/docrs/src/layout/model/build.rs`: `Builder::hyperlink`, `field_link`
- `crates/docrs/src/layout/model/look.rs`: `Link::to`
- `crates/docrs/src/pdf/nav.rs`: `(module)`, `ADJACENT`, `NAME_TREE_LEAF`, `DEST_INDENT`, `DOCUMENT_START`, `Target`, `Navigation::write_outline`, `bookmark_key`, `ascii_uri`, `outline_title`, `dest_key`, `spot_destination`
- `crates/docrs/src/pdf/places.rs`: `LINK_MARGIN`, `Places`, `ParaKey`, `Places::links`, `title`
- `crates/docrs/src/pdf/preflight.rs`: `field`
