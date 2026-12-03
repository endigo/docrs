# 0048. Live handles carry local freshness evidence

- Status: Accepted
- Date: 2026-12-03

## Context

Handles (spans, blocks, paragraphs, controls, styles) outlive edits. A handle into old content must never authorize an edit to new content, even when node ids or text line up.

## Decision

- `NodeId`s index an append-only arena and are never reused. Cloning a tree for staging keeps the ids of the same logical nodes. Every mutation bumps the node's revision and the tree's mutation counter, and detaching or inserting bumps its structural generation. Part incarnations cover re-added members (ADR 0035).
- A `Span` records its atoms' identities and structural generations, their edit-sensitive context (run, paragraph, revision, control, hyperlink and field scopes and attributes) and its atom sequence. Unknown visible run content becomes a `U+FFFC` barrier, so a match never jumps across an unmodelled object.
- Block-operation anchors are exact text (found with `find_one`, refusing on ambiguity), a live span inside one paragraph, or a live block. Live targets must belong to the document, be fresh and come from the `current` view. Legacy anchors cannot authorize mutations.
- The XML arena is lossless and is the preservation authority for a parsed part: every node in document order (elements, merged character data as the upstream XML library's `.text`/`.tail`, comments, processing instructions, prolog and epilog), each element's lexical prefix and declarations where they appeared, so QName-valued attributes (`xsi:type`, `mc:Ignorable`, `mc:Choice/@Requires`) keep their meaning, and attributes in original order.
- Handles (`Paragraph`, `Run`, `Table`, `Cell`) carry the document identity, the package member, the node id and freshness evidence (root, parent and structural generation). Every operation re-validates its handle, stages its writes in a `Txn` and commits last, so a refusal leaves the document and every other handle unchanged.
- Search assembles text across fragmented runs and paragraph boundaries, each boundary one `"\n"`.

## Consequences

Stale handles refuse with `target_not_found` instead of editing the wrong content.

## Code

- crates/docrs/src/xml/tree.rs (NodeId, rev, struct_gen, mutation_count)
- crates/docrs/src/search.rs (Span, Signature)
- crates/docrs/src/anchor.rs (require_owner, require_current_view, locate_block).
