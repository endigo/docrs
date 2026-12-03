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
