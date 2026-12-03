# 0032. XML parser strictness and security posture

- Status: Accepted
- Date: 2026-12-03

## Context

Packages are untrusted. Upstream relies on its C XML parser through the upstream XML library.

## Decision

The parser is at least as strict as its C XML parser:
- DOCTYPE is refused outright: no DTD, no entity expansion, no external fetches.
- Undeclared prefixes, reserved-namespace misuse, empty prefixed declarations and duplicate attributes are errors.
- Line endings and attribute values are normalized exactly as the XML specification requires, so decoded values match the upstream XML library.
Budgets are checked while parsing and surface as `XmlError::Limit`, never as malformed input.

## Consequences

Documents with a DOCTYPE are refused even when they are otherwise harmless.

## Code

- crates/docrs/src/xml/parse.rs (parse, parse_counted).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/xml/decode.rs`

```
//! Byte-to-text decoding for XML parts.
//!
//! Supported encodings: UTF-8 (with or without BOM), UTF-16 LE/BE (BOM or
//! byte-pattern autodetection, as its C XML parser does), US-ASCII, ISO-8859-1 and
//! windows-1252. Any other declared encoding is refused rather than guessed.
//! A modified part is always re-serialized as UTF-8 with a matching
//! declaration.
```

`crates/docrs/src/xml/parse.rs`

```
//! Strict, namespace-aware XML 1.0 parser producing an [`XmlTree`].
//!
//! The parser enforces well-formedness and Namespaces-in-XML constraints at
//! least as strictly as its C XML parser (the upstream oracle's parser), with the
//! security posture upstream relies on:
//!
//! * DOCTYPE declarations are refused outright (no DTD, no entity expansion,
//!   no external fetches);
//! * undeclared prefixes, reserved-namespace misuse, empty prefixed
//!   declarations and duplicate attributes (lexical or expanded) are errors;
//! * line endings are normalized and attribute values are whitespace-normalized
//!   exactly as the XML specification requires, so decoded values match the upstream XML library.
//!
//! Resource budgets ([`Limits`]) are checked as content is consumed and
//! surface as [`XmlError::Limit`], never as malformed input.
```
