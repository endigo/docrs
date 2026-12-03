# 0043. Rich-text editor JSON and HTML conventions

- Status: Accepted
- Date: 2026-12-03

## Context

Rich-text editors emit their own HTML and document JSON. Some of their conventions are defaults that must not be read as instructions.

## Decision

- Editor JSON maps onto the same tree as the editor's HTML, so a document converts the same either way. Every warning goes on line 1 because the JSON has no lines.
- `null` and `""` attributes are unset: editors write them for defaults. The editor's default alignment is not an instruction, so the reference styles keep theirs. A picture with its own alignment is its own paragraph, and the editor wraps pictures in an aligned `div`.
- Links split per formatting change are joined back together. Spans are at least 1 and no wider than HTML spans. Page-break nodes are recognised under their common names. Videos keep only their address. `target`, `rel` and `class` attributes are dropped. Unknown app attributes are ignored. Task items come from `data-checked`, and the checkbox label holds no text. The editor's column-width floor and minimum column width (`cellMinWidth`, 25 px) are honoured, and cell `align` is read as `<td align>`.

## Consequences

New editor versions may need their conventions added here.

## Code

- crates/docrs/src/markdown/tiptap.rs
- crates/docrs/src/markdown/html.rs
- crates/docrs/src/markdown/render.rs (MIN_COLUMN_PX).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/markdown/html.rs`

```
/// The alignment a picture asks for: `text-align` on the `img`, as the rich-text editor's
/// TextAlign extension writes it when configured for `image`.
```

```
/// A highlight colour given outright (`<mark data-color>`, the rich-text editor's
/// `highlight` mark), over any background. False when `value` is not a
/// colour, for the caller to report.
```

```
/// the rich-text editor's `colwidth` (one width per spanned column).
```

```
// A picture with an alignment of its own (the rich-text editor's block
// image) is a paragraph of its own.
```

```
// The editor wraps each picture in a `div` carrying its
// alignment.
```

```
// the rich-text editor task lists: `<li data-checked="true">`.
```

```
// A task item's checkbox `label` holds no text.
```

```
// the rich-text editor's floor for columns the user never sized.
```

`crates/docrs/src/markdown/mod.rs`

```
//! source as written, never a resolved path or an operating system error.
//!
//! Editor HTML is a second source format ([`insert_html`]): the HTML subset
//! rich-text editors emit, including text and highlight colours, fonts,
//! paragraph and cell alignment, `colgroup` widths, `colspan`/`rowspan`,
//! picture sizes and alignment, and page-break markers. CSS without a Word
//! equivalent is reported (`html_style_dropped`).
//!
//! the rich-text editor document JSON (`editor.getJSON()`) is a third source format
//! ([`insert_tiptap`]): the nodes and marks of the rich-text editor's own extensions
//! convert as the same document's HTML does, from the JSON directly, with
//! the editor's default alignment left to the reference document's styles.
//! Node, mark and attribute types with no Word equivalent are reported
//! (`tiptap_node_dropped`, `tiptap_mark_dropped`,
//! `tiptap_attribute_dropped`); `docs/tiptap.md` in the repository lists
//! every node and mark with what Word gets. [`inspect`] reports what a
//! conversion will take from a reference document.
```

`crates/docrs/src/markdown/render.rs`

```
/// The editor's narrowest column (the rich-text editor's `cellMinWidth`).
```

`crates/docrs/src/markdown/tiptap.rs`

```
//! the rich-text editor document JSON (`editor.getJSON()`, the editor's document
//! format) folded into the converter's blocks.
//!
//! The document is a tree of nodes, `{"type": "doc", "content": [...]}`,
//! each node `{"type", "attrs"?, "content"?, "marks"?, "text"?}`. The node
//! and mark names of the rich-text editor 3's own extensions map onto the same tree the
//! Markdown and HTML sources produce, so a document converts the same from
//! its JSON as from its `getHTML()`: paragraphs and headings with
//! `textAlign`, bullet, ordered and task lists, block quotes, code blocks,
//! rules, hard breaks, images (a picture standing alone in its paragraph
//! aligns it by its own `textAlign`), tables with `colspan`, `rowspan` and
//! `colwidth`, the marks bold, italic, underline, strike, code, subscript,
//! superscript, link, highlight and textStyle (colour, font, size,
//! background), inline and block math, details, mentions, YouTube embeds
//! (as links), a table of contents and page breaks. An editor's default
//! alignment (`left`, `start`) is not written, so the reference document's
//! styles keep theirs.
//!
//! Nothing is dropped silently: a node type with no Word equivalent keeps
//! its text (`tiptap_node_dropped`), a mark type keeps its text without the
//! formatting (`tiptap_mark_dropped`), and a formatting attribute with no
//! equivalent is ignored (`tiptap_attribute_dropped`). Attributes that carry
//! no formatting (ids, classes, an app's own data) are ignored like HTML's
//! `class`.
//!
//! Refused, with nothing changed: a source that is not JSON, a root that is
//! not a `doc` node and a node without a `type` (`tiptap_json_invalid`), and
//! arrays and objects nested deeper than [`MAX_NESTING_DEPTH`]
//! (`markdown_nesting_too_deep`; a node and its content are two levels).
```

```
/// The line every warning of a JSON conversion is filed under; the document
/// has no lines of its own (editor HTML is treated the same).
```

```
/// An attribute that is set. `null` and `""` count as unset: the rich-text editor
/// writes `null` for a default (`textAlign`) and `""` for a style a
/// text has none of (`textStyle`'s `color`, `highlight`'s `color`).
```

```
/// A cell span: at least 1, and no wider than HTML's spans are read.
```

```
/// `pageBreak`, `page-break`, `page_break`, … as apps and the rich-text editor Pages name
/// their page-break node.
```

```
/// Join a link onto an equal link before it: an editor writes one link as a
/// text node per change of formatting.
```

```
/// The alignment a block asks for. The editor's default (`null` in
/// the rich-text editor 3, `left` before) is not an instruction, so the reference
/// document's styles keep their own.
```

```
/// `own`, or for a picture standing alone its own `textAlign` (the rich-text editor's
/// TextAlign extension configured for `image`).
```

```
// `inlines` read the same nodes already, so none can be refused here.
```

```
/// A picture with an alignment of its own (the rich-text editor's block image) is a
/// paragraph of its own.
```

```
// An embedded video has no place in Word; its address does.
```

```
// As the editor shows it.
```

```
// The glyph is the editor's to look up; the name stays.
```

```
// `target`, `rel` and `class` are the page's concern, not
// the document's.
```

```
// the rich-text editor 3.32's cell `align`, as `<td align>`.
```
