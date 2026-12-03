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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/error.rs`

```
//! Error contract.
//!
//! Every fallible operation returns [`Error`]. Its [`ErrorKind`] separates the
//! outcome classes the port must keep distinct:
//!
//! * [`ErrorKind::Refusal`] — a *safe refusal*. The operation changed nothing:
//!   the in-memory document, every live handle and every file on disk are
//!   exactly as they were. The seven [`RefusalKind`]s mirror upstream's
//!   `PaperRefusal` subclasses (`MalformedPackageError` included).
//! * [`ErrorKind::InvalidArgument`] — the caller passed something unusable
//!   (upstream raises `TypeError`/`ValueError`). Also leaves state unchanged.
//! * [`ErrorKind::ResourceLimit`] — an explicit [`crate::Limits`] budget was
//!   exceeded, and [`LimitExceeded`] names the budget; or (reason
//!   `out_of_memory`, without [`LimitExceeded`]) the memory an input needs
//!   could not be reserved. Never evidence that the input is malformed.
//! * [`ErrorKind::Io`] — the filesystem failed. A failed save never replaces
//!   an existing destination, but it does not undo an earlier successful edit.
//! * [`ErrorKind::Internal`] — an invariant inside this crate failed (a bug).
//!
//! Machine-readable identity is [`Error::code`] (stable, snake_case) plus
//! [`Error::reason`] (a finer stable sub-code). Human messages are context
//! only and are not part of the compatibility contract.
```
