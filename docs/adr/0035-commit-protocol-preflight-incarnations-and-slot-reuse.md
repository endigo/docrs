# 0035. Commit protocol: preflight, incarnations and slot reuse

- Status: Accepted
- Date: 2026-12-03

## Context

Every operation must commit completely or leave the document and every handle unchanged. Handles must never pass for a different part that happens to reuse a name, node id or text.

The examples under `crates/docrs/examples` show the library's guarantees in use: `find_one` refuses missing or ambiguous text, a commit consumes the span, a redline is returned only after accept and reject round-trip, and a replaced reference body drops the update-fields flag.

## Decision

- Every fallible check runs before the first mutation. `preflight_commit` verifies that new parts don't collide, replaced trees exist and a staged `[Content_Types].xml` parses. A staged tree must re-read identically. Refreshed snapshots are built from staged trees, so nothing fallible follows the commit.
- Staged trees replace their live trees together. Removals are applied first, so a removed name can be added back in the same change set. Removed names stay out of part-name numbering, so the chosen name does not depend on earlier staged removals.
- Content types must declare a new part before it is added. Other parts (numbering) are staged before the story edit that uses them.
- Re-adding a removed member reuses its slot, original bytes and archive position. A patch save then sees a change, or no change, rather than a removal plus an addition.
- A part's incarnation is bumped when its name is re-added, its tree is replaced or its bytes are replaced. Live handles capture the incarnation.
- Relationship reuse matches on type, mode and case-folded target. After open, a missing target just ends its branch of the reachability walk.

### Examples demonstrate the safe-editing contract

Examples rely on, and show, these contracts: exact-one matching, span consumption on commit (re-find after), verified redlines, and templates that open without the update-fields prompt. The contracts are documented on the public API items (`Document::find_one`, `compare`, `MarkdownOptions`), not in example comments.

## Consequences

New mutating operations must stage through `Txn` and follow this order.

Example code stays short; the API docs carry the guarantee.

## Code

- crates/docrs/src/package/mod.rs (preflight_commit, place_new_part, remove_part, commit_tree, commit_bytes, refresh_reachability)
- crates/docrs/src/txn.rs (commit, relate_to, part naming)
- crates/docrs/src/replace.rs (validate_staged)
- crates/docrs/src/revision.rs (resolution commit)
- crates/docrs/src/blocks.rs.
- `crates/docrs/examples/safe_replace.rs`, `review.rs`, `redline.rs`, `markdown_reference.rs`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/examples/markdown_reference.rs`

```
// Re-render the sample body: a replaced body also drops the "update
// fields on open" flag the PAGE field set (Word computes PAGE itself),
// so documents made from this template open without a prompt.
```

`crates/docrs/examples/redline.rs`

```
//! Produce a tracked-changes redline turning ORIGINAL into REVISED. The
//! result is returned only after accepting it is proved to give REVISED and
//! rejecting it to give ORIGINAL.
//!
//! ```text
//! cargo run -p docrs --example redline -- original.docx revised.docx out.docx
//! ```
```

`crates/docrs/examples/review.rs`

```
// The span was consumed by the comment's commit; locate the text again.
```

`crates/docrs/examples/safe_replace.rs`

```
// `find_one` refuses when the text is missing or ambiguous.
```

`crates/docrs/src/blocks.rs`

```
// Numbering definitions first (they live in another part).
```

`crates/docrs/src/package/mod.rs`

```
/// Add a new XML part (transaction commit). The content-types item must
/// already declare it.
```

```
/// Add a new binary (non-XML) part such as an image (transaction
/// commit). The content-types item must already declare it.
```

```
/// Install a part added by a commit. A name no live part holds (case
/// folded) is free: a removed member of exactly that name gets its slot
/// back, keeping its original bytes and archive position so the patch
/// save sees a change (or, with identical bytes, no change) rather than a
/// removal plus an addition.
```

```
// A new incarnation of the name: handles into the removed
// member must not pass for this one.
```

```
/// Mark a member removed (transaction commit); it is left out of every
/// listing and of the saved package, and its name is free for a later
/// [`Package::add_xml_part`] or [`Package::add_binary_part`].
```

```
/// Check that a staged commit can be applied without failing part-way:
/// new parts must not collide with live parts (other than those the same
/// commit removes first) or each other, replaced trees must name existing
/// parts, and a staged `[Content_Types].xml` must parse. Returns the
/// parsed content types for [`Package::set_content_types`].
```

```
/// Open validated the graph, so a target missing now just ends its branch.
```

```
// Not a copy of the member's own tree: handles into the old one
// must not pass for the new one.
```

```
// New content from bytes is a new arena for any handle into the old.
```

`crates/docrs/src/replace.rs`

```
//!
//! Every replacement is *validate fully, then stage, then commit*:
//!
//! 1. argument, protection and freshness checks run against the live tree;
//! 2. the edit is planned completely (unique affix localization, writable
//!    segments, destination evidence, positional-marker, bookmark, control,
//!    placeholder and revision checks) without touching anything;
//! 3. the plan is applied to a clone of the story tree (node IDs retained);
//! 4. the clone replaces the live tree and the span's consumption token is
//!    recorded — together, after nothing else can fail.
//!
//! A refusal or failure at any earlier step leaves the document, every
//! handle and every file exactly as they were. Identical-text replacement is
//! an explicit unchanged report that consumes nothing.
//!
```

```
/// The staged tree must serialize to XML this crate re-reads identically.
```

`crates/docrs/src/revision.rs`

```
// The refreshed snapshot is taken from the staged trees, so nothing
// fallible follows the commit. Resolution never adds, removes or
// re-types parts, so the story list is unchanged by it.
```

`crates/docrs/src/txn.rs`

```
//! Multi-part copy-on-write transactions.
//!
//! A [`Txn`] reads through to the live package and stages every write: a
//! modified part is cloned on first write (node IDs retained), new parts and
//! relationships are recorded, and `[Content_Types].xml` is edited the way
//! the upstream Python library would describe the new parts. Nothing touches the document
//! until [`Document::commit`] applies a [`Staged`] set, after every staged
//! tree was validated; a refusal or error simply drops the transaction.
```

```
/// What [`Txn::relate_to`] matches a relationship on: type, mode and target
/// (an internal target as its case-folded member name).
```

```
// A member this transaction removes keeps its name out of the
// numbering (it can still be added back by name), so the chosen name
// does not depend on removals staged earlier in the same change set.
```

```
/// Apply a validated change set. Every staged tree replaces its live
/// tree (or becomes a new part) together; content types are reloaded.
```

```
// Every fallible check runs before the first mutation, so a failure
// leaves the package exactly as it was.
```

```
// Removals go first so a removed name can be added back.
```
