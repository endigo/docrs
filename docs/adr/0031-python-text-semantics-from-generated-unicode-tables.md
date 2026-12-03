# 0031. Python text semantics from generated Unicode tables

- Status: Accepted
- Date: 2026-12-03

## Context

Upstream's text semantics are Python 3.13's (Unicode 15.1). Rust's `char::is_whitespace`, `to_lowercase` and `is_alphabetic` differ from Python's `isspace`, `casefold` and `isalpha`. For example, `ß` casefolds to `ss`, `ſ` to `s`, and U+001C..U+001F are whitespace in Python. Since #154 was closed, no path uses Rust predicates for them.

## Decision

- Python's `isspace`, `casefold`, `isalpha`, `isalnum`, `isdecimal` and `\w` come from tables generated from the pinned interpreter (`tools/gen_unicode_tables.py`). The generated files carry a do-not-edit header naming the Python and Unicode versions, and the comment lint must allow that header.
- `str.lower()` is not table-pinned. ASCII lowering is used only where upstream compares ASCII-only identifiers.
- The value of a Unicode decimal digit is its offset within its contiguous `Nd` run, modulo ten, which holds because `Nd` digits come in complete 0–9 sets.
- Offsets reported to callers are Unicode scalar positions, as in Python string indexing.
- `isalpha` is categories Lu, Ll, Lt, Lm and Lo (so U+0345 and U+24B6 are not letters); `isalnum` is `isalpha` or any Numeric_Type. `ScalarIndex` maps scalar offsets to UTF-8 byte offsets.

## Consequences

Upgrading Python or Unicode means regenerating the tables and updating the version strings. Test cases name invisible characters explicitly, for example U+180E (Mongolian vowel separator) and U+200B (zero-width space), neither of which is Python whitespace.

## Code

- crates/docrs/src/unicode/mod.rs
- crates/docrs/src/unicode/tables.rs (generated)
- crates/docrs/src/unicode/tables.rs (generated)
- crates/docrs/src/bookmarks.rs (decimal_value)
- tools/gen_unicode_tables.py.
