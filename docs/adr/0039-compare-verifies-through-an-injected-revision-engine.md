# 0039. Compare verifies through an injected revision engine

- Status: Accepted
- Date: 2026-12-03

## Context

Compare's contract is the algebra `accept_all(compare(A, B)) == B` and `reject_all(compare(A, B)) == A`, which needs the revision engine. Compare must not depend on it structurally.

## Decision

The revision engine is injected through a `Verifier` hook that resolves revisions for materialization and for the algebra proof. Without a verifier, compare refuses inputs that need materialization and reports `algebra_unverified` as a finding. It never skips anything silently.

- The algebra is the contract: `accept_all(compare(A, B)) == B`, `reject_all(compare(A, B)) == A`, `compare(A, A)` emits nothing, and fixed inputs with a fixed date give identical output.
- What compare cannot express as a clean redline refuses with `unsupported_structure`: it writes insertions and deletions only, synthesizes no moves or formatting, moves nothing across stories, adds or removes whole blocks only beside story-container blocks, and refuses changed merged rows, objects, fields, controls, package-part changes and formatting differences. Block and sequence budgets refuse before quadratic work.

## Consequences

Builds without the default verifier still produce honest results.

## Code

- crates/docrs/src/compare.rs (Verifier, compare_with, default_verifier).
