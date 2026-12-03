# 0029. Tree walks are iterative

- Status: Accepted
- Date: 2026-12-03

## Context

`Limits::trusted` allows element depth up to 100,000. Recursive walks over such trees would overflow the call stack.

## Decision

Every walk over an XML tree (serialization, story traversal, subtree clone and import, canonical forms) uses an explicit stack or work list, never recursion.

- Story traversal walks every story part (body, headers, footers, footnotes, endnotes, comments), skipping separator and continuation notes. Paragraphs in table cells belong to the table block; paragraphs in content controls and text boxes are their own flagged blocks; `mc:AlternateContent` contributes exactly one branch; empty paragraphs are emitted, so block indices are stable.

## Consequences

New tree walks must also be iterative. Deep-document tests guard this.

## Code

- crates/docrs/src/xml/write.rs (serialize)
- crates/docrs/src/xml/tree.rs (clone_subtree, import_nodes)
- crates/docrs/src/story.rs (iter_block_elements)
- crates/docrs/src/replace.rs (canonical_rec).
