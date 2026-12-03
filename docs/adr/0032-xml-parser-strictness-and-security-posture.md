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

- Supported encodings: UTF-8 (with or without BOM), UTF-16 LE/BE (BOM or byte-pattern detection), US-ASCII, ISO-8859-1 and windows-1252. Any other declared encoding is refused rather than guessed; a modified part is always written back as UTF-8 with a matching declaration.

## Consequences

Documents with a DOCTYPE are refused even when they are otherwise harmless.

## Code

- crates/docrs/src/xml/parse.rs (parse, parse_counted).
