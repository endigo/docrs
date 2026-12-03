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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-cli/src/commands.rs`

```
// One value at a time: a document can have a look for every run.
```

```
/// Bytes of compact page text `layout --stories` keeps before it refuses,
/// under every limits profile: each page repeats its header's and
/// footer's part names and objects, so a page count alone bounds nothing.
```

```
/// The fewest compact bytes a line, an object and a polygon point print
/// as, to refuse a page before it is built.
```

```
/// Writes `compact`, JSON as the JSON crate prints it compact, as its pretty
/// printer would at the depth of a page in `pages`, without building it.
```

```
/// A `layout --stories` object, its polygon written from the record
/// without a JSON value a point.
```

`crates/docrs-cli/src/stream.rs`

```
//! JSON objects printed as they are serialized, so that one large array
//! is never held whole.
```

```
/// Prints `text` and a newline on stdout; a closed stdout ends it quietly.
```

```
/// Prints `head` with `key` holding `items` on stdout, compact with
/// `schema_version` under `--json`, else pretty. A closed stdout ends the
/// output quietly, as `layout --lines` does.
```

`crates/docrs-cli/tests/cli.rs`

```
/// Output larger than a pipe holds, its reader closed first: each command
/// stops quietly, as `layout --lines` does.
```
