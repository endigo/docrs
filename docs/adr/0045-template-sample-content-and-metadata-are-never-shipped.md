# 0045. Template sample content and metadata are never shipped

- Status: Accepted
- Date: 2026-12-03

## Context

Templates are often made from finished client documents. Their sample pictures, embedded files, comments, thumbnails and document properties are that client's data.

## Decision

After the body is replaced, nothing of the template's sample content remains:
- Parts only the old body referred to (pictures, embedded files, comment machinery, the thumbnail of the first page) are removed. Headers, footers, styles, numbering, theme, settings and what they reference stay. Custom XML bound by kept content controls stays.
- Image relationships stay, because an unreachable image part would block the next image part name.
- Core and extended properties lose people, title, statistics and server metadata, except values the front matter sets. Custom properties stay only while a `DOCPROPERTY` field in a kept story reads them, and kept fields showing cleared properties are reported.

## Consequences

Conversions report removed parts and cleared properties.

## Code

- crates/docrs/src/markdown/render.rs (drop_unreferenced_parts, drop_replaced_body_leftovers, clear_template_properties).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/markdown/render.rs`

```
/// Relationship types (last path segment) whose targets only body content
/// refers to, by `r:id`/`r:embed`/`r:link`.
```

```
/// Comment machinery, dropped when no comment is referenced any more.
```

```
/// After replacing the body, nothing of the template's sample content may
/// remain in the package: for a template made from a real client document,
/// its pictures, embedded files and comments are that client's data.
/// Headers, footers, styles, numbering, theme, settings and everything they
/// reference stay.
```

```
// Content controls in the kept stories bound to custom XML keep it.
```

```
// The package thumbnail is a picture of the template's first page.
```

```
/// Clean up after replacing the body: hyperlink relationships and
/// footnotes/endnotes only the old body used go. Image relationships stay:
/// the package keeps every member, and an image part left unreachable
/// would block the next image part name.
```

```
/// The template's document properties describe the template, often a
/// finished client document: its people, title, statistics and
/// a document-management server metadata, none of which may ship in every export. Core and
/// extended properties lose those (but what the front matter `set`);
/// custom properties stay only while a `DOCPROPERTY` field in a kept
/// story reads them.
```

```
// Unrelated, the part goes with the others nothing reaches.
```

```
// A kept field that shows a cleared property would come up empty
// once Word updates it.
```
