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
