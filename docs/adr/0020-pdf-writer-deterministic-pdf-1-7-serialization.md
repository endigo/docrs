# 0020. PDF writer: deterministic PDF 1.7 serialization

- Status: Accepted
- Date: 2026-12-03

## Context

The PDF must be byte-identical for a given build and input, valid for strict readers, and resilient to errors mid-write.

## Decision

- PDF 1.7 with a classic xref table; each object appended whole or not at all.
- Dictionaries keep insertion order; numbers in fixed notation, at most three decimals, no -0 or exponent, capped at 2^31-1; names and strings escaped per ISO 32000-1 7.3.4-7.3.5 (CR escaped, PDFDocEncoding literal or UTF-16BE).
- The file ID is the first 16 bytes of SHA-256 of the body, twice; dates come from the caller, never the clock.
- Page sides within ISO 32000-1 Annex C; one writer per export.

## Consequences

Output is reproducible and diffable; there is no clock or randomness in the file.

## Code

- `crates/docrs/src/pdf/meta.rs`: `file_id`
- `crates/docrs/src/pdf/mod.rs`: `MIN_PAGE_SIDE`
- `crates/docrs/src/pdf/writer.rs`: `(module)`, `MAX_REAL`, `Ref`, `Dict`, `Dict::reserve`, `Writer::stream_raw`, `emit`, `write_number`, `write_name`, `write_text`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/pdf/meta.rs`

```
/// Document information. Dates come from the caller, never the clock.
```

```
/// The trailer's `/ID`: both halves are the first 16 bytes of SHA-256 over the body.
```

`crates/docrs/src/pdf/mod.rs`

```
/// Page side limits in points (ISO 32000-1 Annex C).
```

`crates/docrs/src/pdf/writer.rs`

```
//! A PDF 1.7 object serializer with a classic xref table, deterministic for a
//! given build.
//!
//! Each object is appended whole or not at all: after an error in an object
//! write (a budget exceeded, a bad value) the writer is unchanged and can go
//! on. [`Writer::finish`] consumes it.
```

```
/// A whole real is written as an integer, and readers take integers up to
/// 2^31 − 1 (ISO 32000-1 Annex C).
```

```
/// An indirect object number from [`Writer::alloc`]. There is one writer per
/// export, so a `Ref` is only ever used with the writer that made it.
```

```
/// A dictionary that keeps its keys in insertion order.
```

```
/// Adds a key the writer owns, refusing one the caller already set.
```

```
/// Writes `data` as it is. `Some(filter)` names its encoding; with `None`,
/// a `/Filter` already in `dict` is kept, which is how to write a filter
/// array.
```

```
// Writing to a Vec cannot fail.
```

```
/// Fixed notation with at most three decimals; never `-0` or an exponent.
```

```
/// ISO 32000-1 7.3.5: bytes outside `!`..`~`, delimiters and `#` as `#xx`;
/// NUL is not allowed at all.
```

```
/// Literal only where PDFDocEncoding and ASCII agree; UTF-16BE otherwise.
```

```
// A raw CR in a literal string is read back as LF (7.3.4.2).
```
