# 0030. Own ZIP guard and deterministic ZIP output

- Status: Accepted
- Date: 2026-12-03

## Context

Untrusted packages can be ambiguous: several end records, prefixed bytes, overlapping members, case-colliding names. A general ZIP crate's tolerance would decide what docrs accepts.

## Decision

- docrs parses the central directory itself, so every structural rule is enforced in-crate. All end records whose comment reaches end-of-file are candidates, and more than one is ambiguous.
- Structural checks run before the leading-bytes check, so a malformed archive keeps its more specific diagnosis. Word itself refuses an archive that does not start at byte 0.
- File/directory prefix collisions are checked over the whole name set, so the diagnosis does not depend on archive order.
- Exact reserved package names pass the member-name check. Their case variants are diagnosed by the reserved-name check.
- The writer reserves each member's stored size up front, so a large package never holds an old and a new buffer at once while the output grows.

## Consequences

ZIP features outside the guard (multi-disk, encryption, other methods) stay refused.

## Code

- crates/docrs/src/package/zip_read.rs (read_archive, preflight, end_record_offsets)
- crates/docrs/src/package/names.rs (validate_member_name)
- crates/docrs/src/package/zip_write.rs (write_archive).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/package/names.rs`

```
// Reserved package item (case variants reach their own diagnosis).
```

`crates/docrs/src/package/zip_read.rs`

```
//! Unambiguous ZIP reads for OPC packages (upstream `_zipguard.py`).
//!
//! This is a self-contained central-directory parser rather than a wrapper
//! over a general ZIP crate: every structural rule is enforced here, so the
//! guarantee does not depend on what a third-party reader tolerates.
//!
//! Rules (all refusals are `malformed_package`):
//!
//! * exactly one end-of-central-directory record accounting for the file's
//!   end; consistent ZIP64 records; single-disk only; a central directory that
//!   is exactly one region whose record count matches;
//! * the archive begins at byte 0 (no prefixed bytes);
//! * member names are canonical OPC part names: no duplicates, no
//!   case-ambiguous pairs (Python `casefold`), no file/directory prefix
//!   collisions, URI-legal ASCII with canonical percent escapes;
//! * stored or deflated only, no encryption or patched data, regular files;
//! * local headers agree with the central directory (flags, method, name,
//!   CRC and sizes, data descriptors); no overlapping or trailing data;
//! * every member is inflated from raw bytes so the actual inflated length,
//!   deflate end-of-stream and CRC are checked even when metadata lies.
//!
//! Directory records (names ending in `/`) are validated as inert and then
//! ignored, as OPC readers do. `[Content_Types].xml` is inflated and validated
//! first so a broken content-types item is diagnosed before other members are
//! inflated.
//!
//! Budgets from [`Limits`] are applied to declared sizes before allocation and
//! to actual sizes while inflating.
```

```
// Word refuses a package that does not begin at the start of the file.
// Runs after structural checks so a malformed archive keeps its own,
// more specific diagnosis.
```

```
// Directory-prefix collisions: a name cannot denote both a file and a
// directory. Checked over the whole name set first so the diagnosis does
// not depend on archive order.
```

```
/// Offsets of every end record whose comment length reaches exactly to the
/// end of the file, scanning the last `END_RECORD_SIZE + MAX_END_COMMENT`
/// bytes in order.
```

`crates/docrs/src/package/zip_write.rs`

```
//! Deterministic ZIP output (upstream `_deterministic_zip_bytes`).
//!
//! Members are written in the given order, deflated at the default level,
//! with a fixed 1980-01-01 00:00:00 timestamp, `0o644` permissions, no extra
//! fields and no data descriptors. For a fixed input and a pinned build the
//! bytes are identical across runs; they are not expected to match Python's
//! compressor output byte-for-byte. ZIP64 is not emitted: outputs that would
//! need it are refused as a resource limit.
```

```
// Reserve the stored size up front (deflate rarely exceeds it), so the
// output does not grow by doubling: a large package would otherwise hold
// its old and new buffers at once.
```
