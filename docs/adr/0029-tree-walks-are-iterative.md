# 0029. Tree walks are iterative

- Status: Accepted
- Date: 2026-12-03

## Context

`Limits::trusted` allows element depth up to 100,000. Recursive walks over such trees would overflow the call stack.

## Decision

Every walk over an XML tree (serialization, story traversal, subtree clone and import, canonical forms) uses an explicit stack or work list, never recursion.

## Consequences

New tree walks must also be iterative. Deep-document tests guard this.

## Code

- crates/docrs/src/xml/write.rs (serialize)
- crates/docrs/src/xml/tree.rs (clone_subtree, import_nodes)
- crates/docrs/src/story.rs (iter_block_elements)
- crates/docrs/src/replace.rs (canonical_rec).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/replace.rs`

```
/// Pre-order with an explicit stack (`None` closes an element), so subtree
/// depth costs no call stack.
```

`crates/docrs/src/story.rs`

```
//! Visibility-complete story traversal and inspection (upstream `story.py`).
//!
//! * Every story part is walked: body, headers, footers, footnotes, endnotes,
//!   comments. Separator and continuation-separator notes are skipped.
//! * Paragraphs inside table cells belong to the table block; paragraphs in
//!   content controls and text boxes are emitted as their own (flagged)
//!   blocks.
//! * `mc:AlternateContent` contributes exactly one branch (see
//!   [`crate::wml::first_choice_children`]).
//! * Empty paragraphs are emitted; block indices are stable.
//!
//! Walkers are iterative so deep (trusted-profile) documents cannot exhaust
//! the call stack.
```

`crates/docrs/src/xml/tree.rs`

```
/// Copy the subtree at `id` in pre-order (copies get IDs in document
/// order) with an explicit stack, so depth costs no call stack.
```

```
/// Copy the subtree at `node` of `source` into this arena in pre-order
/// (namespaces re-interned here) with an explicit stack.
```

`crates/docrs/src/xml/write.rs`

```
// Iterative to keep deep trees off the call stack.
```
