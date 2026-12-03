# 0047. Error contract: outcome classes and stable codes

- Status: Accepted
- Date: 2026-12-03

## Context

Callers act on why an operation failed, and upstream separates refusals (`PaperRefusal` subclasses) from argument errors. The contract was described in the `error` module docs.

## Decision

Every fallible operation returns one `Error` with an `ErrorKind`:

- `Refusal(RefusalKind)`: nothing changed. The in-memory document, every live handle and every file are exactly as they were. The seven kinds mirror upstream's `PaperRefusal` subclasses.
- `InvalidArgument`: the caller passed something unusable (upstream `TypeError`/`ValueError`), and nothing changed.
- `ResourceLimit`: a `Limits` budget was exceeded (`LimitExceeded` names it), or memory could not be reserved (reason `out_of_memory`). It is never evidence of malformed input.
- `Io`: the filesystem failed. A failed save never replaces the destination but does not undo an earlier edit.
- `Internal`: a bug.
Identity is `Error::code` plus `Error::reason`, both stable snake_case. Messages are context only and not part of the compatibility contract.

## Consequences

New failure paths must pick a kind and a stable reason. Changing a code or reason is a breaking change.

## Code

- crates/docrs/src/error.rs (Error, ErrorKind, RefusalKind, LimitExceeded).
