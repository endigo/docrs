# 0019. Layout records carry no document text

- Status: Accepted
- Date: 2026-12-03

## Context

`docrs layout --stories/--lines` output is used for diagnostics and comparison against Word.

Comparing docrs' layout with Word's PDF of private documents must not reveal their text.

## Decision

- Story records carry numbers and part names only.
- Line text is included only when asked for, to fingerprint, and is never printed.

### Keyed line fingerprints compare layout with Word without text

- `layout --stories --line-fingerprints SALT` prints, per line, a letter count and the first 16 hex digits of HMAC-SHA-256 of its normalised text keyed with the salt file (at least 16 bytes). Neither text nor salt is ever printed.
- Normalisation drops invisible characters and white space, spells out ligatures, maps Unicode hyphens to ASCII and drops leader runs; `tools/layout/pdf-line-fingerprints.swift` must implement the same.
- Table lines are joined as PDF text extraction reads a row (boxes sharing half the smaller height, x order); `word_fingerprint` covers text Word's PDF carries differently (symbol bullets: U+F0B7 in Symbol, Wingdings low byte); Private Use Area `w:sym` characters are dropped.
- `fingerprint`'s unit tests live in a separate file so the parity test that includes `fingerprint.rs` does not rerun them.

## Consequences

Records can be shared without leaking document content.

Lines can be matched across tools on confidential corpora. Any change to normalisation must change both implementations together.

## Code

- `crates/docrs/src/layout/frames.rs`: `(module)`, `StoryLine`
- `crates/docrs-cli/src/fingerprint.rs`: `Salt`, `normalise`, `MIN_SALT`, `DIGITS`
- `crates/docrs-cli/src/commands.rs`: `prints`, `table_lines`
- `crates/docrs-cli/src/paragraphs.rs`: `symbol`
- `tools/layout/pdf-line-fingerprints.swift`: `normalise`, `shares`
- `crates/docrs-cli/tests/fingerprint_parity.rs`
