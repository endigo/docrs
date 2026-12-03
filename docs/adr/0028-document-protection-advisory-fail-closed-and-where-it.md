# 0028. Document protection: advisory, fail closed, and where it applies

- Status: Accepted
- Date: 2026-12-03

## Context

Word's Restrict Editing (`w:documentProtection`) is advisory: anyone can remove it. The protection matrix ([ADR 0001](0001-document-protection-matrix.md)) decides which the upstream Python library operations refuse under it. Comments recorded how far the gate reaches.

## Decision

- An unrecognised `w:edit` restriction permits nothing (fail closed).
- `Document::acknowledge_protection` is an in-memory override only. It is never persisted, and docrs never removes the setting.
- The inherited the upstream Python library authoring operations are not gated, as in upstream. Only the upstream Python library's own operations consult the matrix.
- Compare gates the original document. The revised input becomes a throwaway working copy and is not gated, and the original keeps the caller's acknowledgment.

## Consequences

Callers who need inherited operations gated must check `protection_status` themselves.

## Code

- crates/docrs/src/protection.rs (permits, refuse_if_protected)
- crates/docrs/src/document.rs (protection_acknowledged)
- crates/docrs/src/authoring.rs
- crates/docrs/src/compare.rs (compare_with).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/authoring.rs`

```
//! The inherited the upstream Python library authoring API (upstream `document.py`,
//! `blkcntnr.py`, `text/paragraph.py`, `text/run.py`, `text/parfmt.py`,
//! `text/font.py`, `table.py`, `parts/story.py`, `package.py`,
//! `oxml/*`; the upstream Python library, MIT, see `NOTICE.md`).
//!
//! Handles ([`Paragraph`], [`Run`], [`Table`], [`Cell`]) are live and local:
//! each carries the document identity, the package member, the element's
//! node id and freshness evidence (root, parent and structural generation).
//! Every operation re-validates its handle, stages its writes in a
//! [`crate::txn::Txn`] and commits last, so a refusal or error leaves the
//! document and every other handle unchanged.
//!
//! XML effects follow upstream exactly, including the upstream XML library's text semantics:
//! removing an element removes its tail text, and `insert(0, …)` (used for
//! `w:pPr`, `w:rPr`, `w:tcPr`) lands after an element's leading text.
//! Like upstream, these inherited operations are not gated by document
//! protection (only the upstream Python library's own operations are).
```

`crates/docrs/src/compare.rs`

```
// The revised input is a throwaway working copy; the
// original was gated above and keeps the caller's
// acknowledgment.
```

`crates/docrs/src/document.rs`

```
/// In-memory protection override (never persisted).
```

`crates/docrs/src/protection.rs`

```
//! Document-protection awareness (upstream `protection.py`).
//!
//! Word's Restrict Editing writes `w:documentProtection` into the settings
//! part. Mutating operations consult it per mode *and* per operation class
//! (the matrix below, measured in Word upstream except where noted) and
//! refuse with `document_protected`. Protection is advisory: the single
//! override is [`crate::Document::acknowledge_protection`], an in-memory flag
//! that is never persisted. This crate never strips the setting.
```

```
// An unrecognised restriction is not a licence.
```

```
//! (the matrix below, see `docs/adr/0001-document-protection-matrix.md`) and
```

```
/// The protection matrix, measured in Word (`docs/adr/0001-document-protection-matrix.md`);
/// `None` mode is the formatting-only row.
```
