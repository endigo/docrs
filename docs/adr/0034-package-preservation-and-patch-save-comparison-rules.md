# 0034. Package preservation and patch-save comparison rules

- Status: Accepted
- Date: 2026-12-03

## Context

Upstream rebuilds the package from the relationship graph on save and silently drops members no relationship reaches.

## Decision

- docrs keeps every member, so unknown or orphaned parts survive a save untouched. The content types of unreachable members are informational only.
- A patch save compares relationships as a sorted multiset of `(Id, Type, Target, TargetMode)` over every `Relationship` element at any depth.
- Effective content types restrict defaults to extensions in use, computed as upstream does: `name.rsplit(".", 1)[-1].lower()` over member names containing a dot.
- A save in which nothing changed returns the original archive bytes verbatim. Otherwise every member keeps its original bytes unless it changed, and a modified XML part semantically identical to its original gets its original bytes back; the output keeps the original member order with added members appended, and is re-read through the package guard before it is returned.
- XML parts are parsed on demand (eagerly for the kinds upstream parses on open), and nothing is re-serialized unless modified.

## Consequences

Packages can carry dead members indefinitely. The markdown converter prunes template leftovers explicitly (ADR 0045).

## Code

- crates/docrs/src/package/mod.rs (load_graph)
- crates/docrs/src/package/patch.rs (relationship_multiset, effective_content_types).
