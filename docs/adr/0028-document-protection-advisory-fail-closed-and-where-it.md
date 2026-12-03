# 0028. Document protection: advisory, fail closed, and where it applies

- Status: Accepted
- Date: 2026-12-03

## Context

Word's Restrict Editing (`w:documentProtection`) is advisory: anyone can remove it. The protection matrix ([ADR 0001](0001-document-protection-matrix.md)) decides, per protection mode and operation class, which mutating operations refuse under it.

## Decision

- An unrecognised `w:edit` restriction permits nothing (fail closed).
- `Document::acknowledge_protection` is an in-memory override only. It is never persisted, and docrs never removes the setting.
- Every mutating operation consults the matrix, the inherited authoring API included (paragraphs, tables, pictures, sections, styles and core properties). A forbidden edit refuses with `document_protected` and leaves the package byte-identical.
- Compare gates the original document. The revised input becomes a throwaway working copy and is not gated, and the original keeps the caller's acknowledgment.

## Consequences

Editing a protected document takes an explicit acknowledgment, which is never written to the file.

## Code

- crates/docrs/src/protection.rs (permits, refuse_if_protected)
- crates/docrs/src/document.rs (protection_acknowledged)
- crates/docrs/src/authoring.rs, sections.rs, styles_write.rs, coreprops.rs (each mutator's `refuse_if_protected` call)
- crates/docrs/src/compare.rs (compare_with).
