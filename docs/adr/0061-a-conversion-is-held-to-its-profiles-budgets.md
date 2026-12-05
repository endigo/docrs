# 0061. A conversion is held to its profile's budgets

- Status: Accepted
- Date: 2026-12-04

## Context

A conversion's memory grows with its source long before the output exists: the parser's events, the AST and the XML built from it. A source that parses into more XML than the profile allows was built in full and only refused when the result was reopened, and a source of any size was read whole.

## Decision

- `Limits::max_source_bytes` caps the Markdown, HTML or editor JSON one conversion reads, refused before parsing: 4 MiB by default, 2 MiB with `serverless()`, unlimited with `trusted()`. Converting into a `.docx` natively, every measured shape stays under about 350 MB under `serverless()` (Markdown lists 20 deep, refused) and about 1.35 GB under the default profile at 4 MiB (short Markdown lists inside 14 quotes, refused), since a chain of quotes is parsed as one block with its level count; it was about 1.6 GB. Through `docrs-wasm` the worst are about 320 MB (short styled Markdown runs, refused) and 950 MB (short Markdown links with URLs, refused). The default was set to 4 MiB when packed Markdown links reached about 2.1 GB at 8 MiB. Since a paragraph's runs are written as they are flattened, every measured shape at 8 MiB stays under about 1.65 GB (the same quoted lists), and the default stays 4 MiB. The command line reads at most one byte past the cap.
- While the output is built, the parts and binary bytes it adds and the XML nodes each part holds are charged against `max_entries`, `max_total_part_bytes`, `max_xml_nodes` and `max_xml_units`. Charges are lower bounds of what a reopen counts, so they never refuse what a reopen accepts: entries count only the parts added (the reference's unreferenced parts are dropped after the body is built), and a part made from a template is charged only the nodes it keeps. A table charges its grid before its cells are built, and a paragraph's inlines are flattened only up to the room left.
- Before commit, the change set is checked against the reference document's limits in the order a reopen checks them; saving checks the archive against `max_archive_bytes`, since the compressed size is known only then (for every save, as a reopen would refuse it).
- A refusal names a budget the output passes, and the code a reopen gives when it passes only one. Past several, the charge refuses in build order, which can name another: matching a reopen exactly would mean building the whole output first. `max_xml_units` counts the parts read or written, as a reopen counts the parts it reads.

## Consequences

A conversion that commits and saves reopens under the same profile. Struct literals of `Limits` need the new field.

## Code

- `crates/docrs/src/limits.rs`: `Limits::max_source_bytes`
- `crates/docrs/src/markdown/mod.rs`: `insert_with`
- `crates/docrs/src/txn.rs`: `Txn::charge`, `Txn::room`, `Txn::discard`, `Txn::add_xml_part`, `Staged::check_within`
- `crates/docrs/src/package/patch.rs`: `patch_bytes`
- `crates/docrs-cli/src/commands.rs`: `read_source`
- `crates/docrs/src/markdown/render.rs`: `flatten`, `table`
