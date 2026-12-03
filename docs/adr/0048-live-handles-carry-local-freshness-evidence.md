# 0048. Live handles carry local freshness evidence

- Status: Accepted
- Date: 2026-12-03

## Context

Handles (spans, blocks, paragraphs, controls, styles) outlive edits. A handle into old content must never authorize an edit to new content, even when node ids or text line up.

## Decision

- `NodeId`s index an append-only arena and are never reused. Cloning a tree for staging keeps the ids of the same logical nodes. Every mutation bumps the node's revision and the tree's mutation counter, and detaching or inserting bumps its structural generation. Part incarnations cover re-added members (ADR 0035).
- A `Span` records its atoms' identities and structural generations, their edit-sensitive context (run, paragraph, revision, control, hyperlink and field scopes and attributes) and its atom sequence. Unknown visible run content becomes a `U+FFFC` barrier, so a match never jumps across an unmodelled object.
- Block-operation anchors are exact text (found with `find_one`, refusing on ambiguity), a live span inside one paragraph, or a live block. Live targets must belong to the document, be fresh and come from the `current` view. Legacy anchors cannot authorize mutations.

## Consequences

Stale handles refuse with `target_not_found` instead of editing the wrong content.

## Code

- crates/docrs/src/xml/tree.rs (NodeId, rev, struct_gen, mutation_count)
- crates/docrs/src/search.rs (Span, Signature)
- crates/docrs/src/anchor.rs (require_owner, require_current_view, locate_block).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/anchor.rs`

```
//! Block-operation anchors (upstream `blocks._locate_anchor_paragraph`).
//!
//! A [`BlockTarget`] is an exact string (found with `find_one`; ambiguity
//! refuses), a live [`Span`] wholly inside one paragraph, or a live [`Block`].
//! Live targets must belong to the document, be fresh, and come from the
//! `current` view; legacy anchors cannot authorize mutations.
```

`crates/docrs/src/search.rs`

```
//! Exact and normalized text search over visibility-complete traversal
//! (upstream `search.py`, read side).
//!
//! Search assembles text across fragmented runs and paragraph boundaries
//! (each boundary is one `"\n"`). A [`Span`] maps a visible-text interval
//! back to the concrete text atoms that hold it and carries *local freshness
//! evidence*: the atoms' node identities and structural generations, their
//! edit-sensitive context (run, paragraph, revision/control/hyperlink/field
//! scopes and attributes) and the atom sequence of the captured interval.
//! Offsets are Unicode scalar positions, matching Python string indexing.
//!
//! Unknown visible run content becomes a barrier (`U+FFFC`) so a match can
//! never silently jump across an unmodeled object.
```

`crates/docrs/src/xml/tree.rs`

```
//! Lossless, namespace-aware XML arena.
//!
//! The arena is the preservation authority for a parsed part. It keeps:
//!
//! * every node in document order — elements, merged character data
//!   (text, CDATA and references, like the upstream XML library's `.text`/`.tail`), comments and
//!   processing instructions, plus top-level prolog/epilog comments and PIs;
//! * each element's lexical prefix and namespace declarations exactly where
//!   they appeared, so serialization reproduces the original scopes and
//!   QName-valued attribute values (`xsi:type`, `mc:Ignorable`,
//!   `mc:Choice/@Requires`, unknown vocabularies) keep their meaning;
//! * attributes in original order with their resolved namespace.
//!
//! [`NodeId`]s index an append-only arena and are never reused, so a detached
//! node can never be confused with later content. Cloning a tree (used for
//! transaction staging) retains the IDs of the same logical nodes. Every
//! mutation bumps the touched node's revision and the tree's mutation counter;
//! handles use these as local freshness evidence.
```
