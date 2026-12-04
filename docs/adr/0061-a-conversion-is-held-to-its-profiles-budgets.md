# 0061. A conversion is held to its profile's budgets

- Status: Accepted
- Date: 2026-12-04

## Context

A conversion's memory grows with its source long before the output exists: the parser's events, the AST and the XML built from it. A source that parses into more XML than the profile allows was built in full and only refused when the result was reopened. Under the default profile the worst measured source shapes peaked at about 1.3 GB at 8 MiB.

## Decision

- `Limits::max_source_bytes` caps the Markdown, HTML or editor JSON one conversion reads, refused before parsing: 8 MiB by default, 2 MiB with `serverless()` (every measured shape stays under about 300 MB), unlimited with `trusted()`.
- While the output is built, the parts and binary bytes it adds and the XML nodes each part holds are charged against `max_entries`, `max_total_part_bytes`, `max_xml_nodes` and `max_xml_units`. Charges are lower bounds of what a reopen counts, so they never refuse what a reopen accepts. A table charges its grid before its cells are built, and a paragraph's inlines are flattened only up to the room left.
- Before commit, the change set is checked against the reference document's limits in the order a reopen checks them, so a refusal carries the code a reopen gives.
- `max_archive_bytes` is not checked for conversion output; the compressed size is known only when saving.

## Consequences

A conversion that commits reopens under the same profile. Struct literals of `Limits` need the new field.

## Code

- `crates/docrs/src/limits.rs`: `Limits::max_source_bytes`
- `crates/docrs/src/markdown/mod.rs`: `insert_with`
- `crates/docrs/src/txn.rs`: `Txn::charge_ahead`, `Txn::room`, `Txn::discard`, `Staged::check_within`
- `crates/docrs/src/markdown/render.rs`: `flatten`, `table`
