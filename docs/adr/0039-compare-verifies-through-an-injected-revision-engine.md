# 0039. Compare verifies through an injected revision engine

- Status: Accepted
- Date: 2026-12-03

## Context

Compare's contract is the algebra `accept_all(compare(A, B)) == B` and `reject_all(compare(A, B)) == A`, which needs the revision engine. Compare must not depend on it structurally.

## Decision

The revision engine is injected through a `Verifier` hook that resolves revisions for materialization and for the algebra proof. Without a verifier, compare refuses inputs that need materialization and reports `algebra_unverified` as a finding. It never skips anything silently.

## Consequences

Builds without the default verifier still produce honest results.

## Code

- crates/docrs/src/compare.rs (Verifier, compare_with, default_verifier).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/compare.rs`

```
//! Compare: a native tracked-changes redline (upstream `_compare.py`).
//!
//! `compare(original, revised)` returns the original with `w:ins`/`w:del`
//! markup that transforms it into the revised document. The algebra is the
//! contract — `accept_all(compare(A, B)) == B`, `reject_all(compare(A, B)) ==
//! A`, `compare(A, A)` emits nothing, and fixed inputs (with a fixed date)
//! produce identical output. Everything compare cannot express as a clean
//! redline refuses with `unsupported_structure` (declared limits: insertions
//! and deletions only; no move or format synthesis; no cross-story moves;
//! whole-block add/remove only beside story-container blocks; changed merged
//! rows, objects, fields, controls, package-part changes and formatting
//! differences refuse; block and sequence budgets refuse before quadratic
//! work). The original is gated like any writer: Restrict Editing that
//! forbids body edits refuses unless [`CompareOptions::acknowledge_protection`]
//! is set.
```

```
/// Hook for materializing input revisions and proving the algebra; filled
/// in by the revision engine (`crate::revision`).
```

```
/// Produce the redline. `verifier` resolves revisions for `materialize` and
/// for the algebra proof; without it compare refuses inputs that need
/// materialization and skips nothing silently (`algebra_unverified` is
/// reported as a finding).
```
