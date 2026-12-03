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
- Hyperlink relationships and footnotes or endnotes only the old body used go with it; comment machinery goes once no comment is referenced. A part that only removed content reached goes with the others nothing reaches.

## Consequences

Conversions report removed parts and cleared properties.

## Code

- crates/docrs/src/markdown/render.rs (drop_unreferenced_parts, drop_replaced_body_leftovers, clear_template_properties).
