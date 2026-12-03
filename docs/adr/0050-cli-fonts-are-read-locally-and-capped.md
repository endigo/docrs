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
