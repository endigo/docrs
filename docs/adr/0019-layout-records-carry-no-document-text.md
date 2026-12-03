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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-cli/src/commands.rs`

```
/// `text`'s `letters` and `fingerprint`, and `word_fingerprint` for
/// `word`, the text as Word's PDF carries it when that differs.
```

```
/// The body's table lines joined across a row as a PDF's text extraction
/// and the PDF tool read it: lines whose boxes share at least half the
/// smaller height, in x order.
```

`crates/docrs-cli/src/fingerprint.rs`

```
//! Keyed line fingerprints for `layout --stories --line-fingerprints`:
//! a line's letter count and an HMAC-SHA-256 of its normalised text keyed
//! with the caller's salt, so lines can be matched with another layout's
//! without the text. `tools/layout/pdf-line-fingerprints.swift` computes the
//! same for a PDF's lines.
```

```
/// The fewest salt bytes accepted.
```

```
/// Hex digits of the HMAC kept.
```

```
/// The caller's key. Never printed.
```

```
/// Drops invisible characters and white space, spells out ligatures, makes
/// Unicode hyphens ASCII and drops leader runs of three or more `.`, `·`,
/// `-` or `_`.
```

`crates/docrs-cli/src/fingerprint_tests.rs`

```
//! `fingerprint`'s unit tests, apart so that the parity test, which
//! includes `fingerprint.rs`, does not run them again.
```

`crates/docrs-cli/src/paragraphs.rs`

```
/// `w:sym`'s character, unless it is in the Private Use Area (a symbol
/// font's own encoding).
```

`crates/docrs-cli/tests/cli.rs`

```
/// Every string in a `layout --stories` report is a part or story name, a
/// missing font family or a fixed value: never document text.
```

```
/// The salt and every line's text stay out of a fingerprinted report;
/// fingerprints change with the salt.
```

`crates/docrs-cli/tests/fingerprint_parity.rs`

```
//! `layout --stories --line-fingerprints` against the lines of the PDF
//! docrs draws for the same document, read back with the library's test
//! reader, and against the text Word's PDF carries, fingerprinted with the
//! command's own code.
```

```
/// The reference's bullets are Word's: U+F0B7 in Symbol.
```

```
/// A Wingdings bullet's line, alone and in a row whose cells' lines start
/// 1 pt apart: `fingerprint` as docrs' PDF carries the bullet (▪),
/// `word_fingerprint` as Word for Mac's does (its low byte, §), and the row
/// joined into one `table_lines` entry in x order at its highest top.
```

`crates/docrs/src/layout/frames.rs`

```
//! Each page's header and footer extents, body area and anchored objects
//! (`docrs layout --stories`): numbers and part names, no text.
```

```
/// Its list label and text as docrs' PDF carries them, to fingerprint;
/// filled only when asked for, and never to be printed.
```

```
/// The same as Word for Mac's PDF carries it, when that differs: a
/// symbol font's codes as their low bytes.
```

`tools/layout/pdf-line-fingerprints.swift`

```
// Fingerprints each text line of a PDF the way `docrs layout --stories
// --line-fingerprints` does a document's, to match Word's PDF with docrs'
// layout without the text. macOS only: pieces are the system PDF renderer's
// (`selectionsByLine` of each page's text); pieces whose boxes share most
// of their height are on one baseline and make one line, in x order, as a
// list label and its text do in docrs' `lines` and a table row's cells in
// its `table_lines`.
//
//   swift tools/layout/pdf-line-fingerprints.swift FILE.pdf SALT_FILE
//
// Prints one JSON object a line: page (from 1), top, height, x and width
// (points from the page's top-left corner), letters and fingerprint, and,
// when the system PDF renderer gave the line in several pieces, `pieces` with each one's x,
// width, letters and fingerprint. Never prints the text or the salt.
```

```
/// The same normalisation as docrs-cli's `fingerprint::normalise`.
```
