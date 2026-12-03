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
- Read rules, every refusal `malformed_package`: exactly one end record accounting for the file's end, consistent ZIP64 records, single disk, one central-directory region whose count matches; the archive begins at byte 0; member names are canonical OPC part names with no duplicates, no case-ambiguous pairs (Python `casefold`), no file/directory prefix collisions, URI-legal ASCII with canonical percent escapes; stored or deflated only, no encryption or patched data, regular files; local headers agree with the central directory, with no overlapping or trailing data; every member is inflated from raw bytes so the real length, end of stream and CRC are checked even when metadata lies.
- Directory records are validated as inert and ignored. `[Content_Types].xml` is inflated and validated first. Budgets apply to declared sizes before allocation and to actual sizes while inflating.
- Written ZIPs keep the given member order, deflate at the default level, and carry a fixed 1980-01-01 00:00:00 timestamp, `0o644` permissions, no extra fields and no data descriptors, so a fixed input and build give identical bytes.

## Consequences

ZIP features outside the guard (multi-disk, encryption, other methods) stay refused.

## Code

- crates/docrs/src/package/zip_read.rs (read_archive, preflight, end_record_offsets)
- crates/docrs/src/package/names.rs (validate_member_name)
- crates/docrs/src/package/zip_write.rs (write_archive).
