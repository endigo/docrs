# 0034. Package preservation and patch-save comparison rules

- Status: Accepted
- Date: 2026-12-03

## Context

Upstream rebuilds the package from the relationship graph on save and silently drops members no relationship reaches.

## Decision

- docrs keeps every member, so unknown or orphaned parts survive a save untouched. The content types of unreachable members are informational only.
- A patch save compares relationships as a sorted multiset of `(Id, Type, Target, TargetMode)` over every `Relationship` element at any depth.
- Effective content types restrict defaults to extensions in use, computed as upstream does: `name.rsplit(".", 1)[-1].lower()` over member names containing a dot.

## Consequences

Packages can carry dead members indefinitely. The markdown converter prunes template leftovers explicitly (ADR 0045).

## Code

- crates/docrs/src/package/mod.rs (load_graph)
- crates/docrs/src/package/patch.rs (relationship_multiset, effective_content_types).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/package/mod.rs`

```
//! The OPC package: guarded reads, the relationship graph, lazily parsed XML
//! parts, patch saves and package diffs.
//!
//! A [`Package`] retains the original archive bytes and each member's
//! original inflated bytes. XML parts are parsed into [`XmlTree`] arenas on
//! demand (eagerly for the part kinds upstream parses on open). Nothing is
//! re-serialized unless it was modified, and a modified part whose result is
//! semantically identical to its original gets the original bytes back.
//!
//! **Compatibility deviation (preservation):** upstream rebuilds the package
//! from the relationship graph on save, silently dropping members that no
//! relationship reaches. This port keeps every member, so unknown or orphaned
//! parts survive a save untouched.
```

```
// Content types for members no relationship reaches (informational).
```

`crates/docrs/src/package/patch.rs`

```
//! Narrow "patch" saves (upstream `patch_save` and its comparison rules).
//!
//! * A save in which nothing changed returns the original archive bytes
//!   verbatim (no-op round trip is byte-identical).
//! * Otherwise every member keeps its original bytes unless it changed; a
//!   modified XML part that is semantically identical to its original is
//!   restored to the original bytes. Output is a deterministic ZIP in the
//!   original member order with added members appended.
//! * The finished output is re-read through the package guard before it is
//!   returned, so a save never produces a package this crate would refuse.
```

```
/// Sorted multiset of `(Id, Type, Target, TargetMode)` over every
/// `Relationship` element at any depth.
```

```
/// `(active defaults, overrides)`; defaults are restricted to extensions in
/// use, computed exactly as upstream does (`name.rsplit(".", 1)[-1].lower()`
/// over member names containing a dot).
```
