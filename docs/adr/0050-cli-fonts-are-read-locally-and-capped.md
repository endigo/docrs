# 0050. CLI fonts are read locally and capped

- Status: Accepted
- Date: 2026-12-03

## Context

`--font`, `--font-dir` and `--fallback` give fonts for layout and PDF output.

## Decision

Fonts are read locally and never stored in a .docx output. A `--font` file that cannot be read fails the command; `--font-dir` files that cannot be read, are over 64 MiB or are not supported are skipped and listed in `fonts_skipped`.

## Consequences

A font directory with junk does not fail a run; licensing of supplied fonts is not affected by .docx output.

## Code

- `crates/docrs-cli/src/fonts.rs`: `load`, `MAX_DIR_FONT_BYTES`, `dir_files`
- `crates/docrs-cli/src/main.rs`: `FontArgs`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-cli/src/fonts.rs`

```
/// A `--font-dir` file larger than this is skipped unread.
```

```
/// Reads `--font` files, failing on the first bad one, and the font files
/// of each `--font-dir`, skipping those that cannot be read, are too large
/// or are not supported.
```

`crates/docrs-cli/src/main.rs`

```
/// Fonts to lay out with, where the document embeds none of the family.
/// They are read locally and never stored in the output.
```
