# 0036. Atomic save: close before rename

- Status: Accepted
- Date: 2026-12-03

## Context

Saving is an atomic replacement through a same-directory temporary file. On WebAssembly, `File` is an inert stub with no `Drop`.

## Decision

The temporary file is closed explicitly before the rename. Saving to a path is unsupported on WebAssembly.

## Consequences

None beyond the documented save semantics.

## Code

- crates/docrs/src/package/save.rs (write_atomic).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/package/save.rs`

```
//! Atomic filesystem saves (upstream `_write_bytes_atomically`).
//!
//! The output bytes are computed and validated *before* the filesystem is
//! touched. They are then written to a same-directory temporary file,
//! flushed and `fsync`ed, given the destination's permission bits, and
//! renamed over the destination (`rename(2)` on Unix, `MoveFileEx` with
//! replace semantics on Windows). Any failure before the rename leaves an
//! existing destination byte-for-byte intact and removes the temporary file.
//!
//! A destination symlink is followed: the link's target is replaced and the
//! link itself is kept. If the link changes while the save runs, the save
//! refuses before replacing anything.
//!
//! A failed save does not undo an earlier successful in-memory edit; the two
//! are separate operations.
```

```
// Close before renaming. (On WebAssembly `File` is an inert stub
// with no `Drop`; saving to a path is unsupported there anyway.)
```
