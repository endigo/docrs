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

## Consequences

Upgrading Python or Unicode means regenerating the tables and updating the version strings. Test cases name invisible characters explicitly, for example U+180E (Mongolian vowel separator) and U+200B (zero-width space), neither of which is Python whitespace.

## Code

- crates/docrs/src/unicode/mod.rs
- crates/docrs/src/unicode/tables.rs (generated)
- crates/docrs/src/p1_pyclass.rs (generated)
- crates/docrs/src/bookmarks.rs (decimal_value)
- tools/gen_unicode_tables.py.

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/bookmarks.rs`

```
/// Numeric value of a Unicode decimal digit: `Nd` characters come in
/// complete, contiguous 0–9 sets, so the offset from the start of the
/// contiguous decimal run, modulo ten, is the digit value.
```

`crates/docrs/src/unicode/mod.rs`

```
//! Python-compatible Unicode predicates and folding.
//!
//! The upstream oracle's text semantics are defined by Python 3.13
//! (Unicode 15.1). Rust's `char::is_whitespace` and `to_lowercase` differ from
//! Python's `str.isspace` and `str.casefold` (e.g. `ß → ss`, `ſ → s`,
//! U+001C..U+001F count as space in Python), so this module uses tables
//! generated from the pinned interpreter (`tools/gen_unicode_tables.py`).
//!
//! Text offsets reported to callers are Unicode scalar positions, matching
//! Python string indexing; [`ScalarIndex`] maps them to UTF-8 byte offsets.
```

```
/// Python `str.lower()` is not table-pinned here; ASCII lowering is used
/// only where upstream compares ASCII-only identifiers.
```

```
// Mongolian vowel separator and ZWSP are not Python whitespace.
```

```
//! (Unicode 15.1). Rust's `char::is_whitespace`, `is_alphabetic` and
//! `to_lowercase` differ from Python's `str.isspace`, `str.isalpha` and
//! `str.casefold` (e.g. `ß → ss`, `ſ → s`, U+001C..U+001F count as space in
//! Python, U+0345 and U+24B6 are not letters), so this module uses tables
```

```
/// Python `str.isalpha()` for one character (categories Lu, Ll, Lt, Lm, Lo).
```

```
/// Python `str.isalnum()` for one character: `isalpha` or any Numeric_Type.
```

```
// Unicode encodes each set of decimal digits as one run from 0 to 9.
```
