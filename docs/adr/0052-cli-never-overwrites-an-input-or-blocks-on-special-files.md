# 0052. CLI never overwrites an input or blocks on special files

- Status: Accepted
- Date: 2026-12-03

## Context

An output path may alias an input through symbolic or hard links, or through directories the write would create; a named pipe as output would block `is_same_file`.

## Decision

Before writing, resolve where the write lands (longest existing ancestor resolved, the rest applied as names, since a directory the write creates cannot be a link) and refuse when it is one of the inputs by device/inode (volume/file index on Windows, via a a same-file check crate check crate, so hard links count). Resolve before opening so a named pipe is replaced, not opened. The check creates nothing.

## Consequences

`--out` equal to an input is refused safely on every platform; symlink tests need privileges on Windows.

## Code

- `crates/docrs-cli/src/commands.rs`: `refuse_overwriting`, `landing`, `write_pdf`
- `Cargo.toml`: a same-file check crate
- `crates/docrs-cli/tests/cli.rs`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`Cargo.toml`

```
# The CLI's output-is-input guard: same file by device and inode, or by
# volume and file index on Windows, so hard links count.
```

`crates/docrs-cli/src/commands.rs`

```
/// Refuses an output that is one of `inputs`, through a symbolic or hard
/// link, or a directory the write would create, too. Creates nothing.
```

```
// `is_same_file` opens both paths, which blocks on a named pipe.
```

```
/// Where a write to `path` lands once it has created the directories it
/// needs: its longest existing ancestor resolved, then the rest applied
/// as names, since a directory the write creates is no symbolic link.
```

`crates/docrs-cli/tests/cli.rs`

```
// Symbolic links need a privilege on Windows.
```

```
/// A named pipe as the output is replaced by the PDF, without the guard
/// blocking on opening it.
```
