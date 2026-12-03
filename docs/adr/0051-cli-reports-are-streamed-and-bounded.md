# 0051. CLI reports are streamed and bounded

- Status: Accepted
- Date: 2026-12-03

## Context

`layout --lines`, `layout --stories` and per-run looks can produce very large JSON. Each page of `--stories` repeats its header's and footer's part names and objects, so a page count alone bounds nothing.

## Decision

- Large arrays are serialized item by item (`stream::object`), never held whole; pretty output is produced from compact text without building a `Value`.
- `layout --stories` keeps at most 256 MiB of compact page text under every limits profile (`--trusted` included) and refuses with `max_stories_bytes` (exit 4); a page is refused before it is built when its least size (100 bytes per line, object or point) passes the budget.
- A closed stdout ends output quietly with exit 0.

## Consequences

Memory stays flat on huge documents; the report's byte bound is documented in the CLI README.

## Code

- `crates/docrs-cli/src/stream.rs`: `object`, `print`, `print_text`
- `crates/docrs-cli/src/commands.rs`: `MAX_STORIES_BYTES`, `LINE_BYTES`, `stories_report`, `write_pretty`, `ObjectJson`
- `crates/docrs-cli/src/stories_tests.rs`
