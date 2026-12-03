---
name: delete-comment
description: Use when comments have crept back into part of the tree (a file, a crate, a directory) or comment-lint fails, to sweep them out the way the 2026-12 comment sweep did. Each comment is categorised, decisions move to ADRs, excuses become issues, the rest is deleted, and the baseline goes down. Invoke as /delete-comment [path].
---

# Delete comments

Sweep the comments under `[path]` (default: the whole tree) out of the code. Read every comment before you delete it: a lost decision is the expensive mistake.

## Scope

- Every Rust `//`, `//!`, `///` and `/* */`, and `//` or `#` comments in JS/MJS/TS, Swift, C, shell, TOML, YAML and Python. Python docstrings, Markdown and fixtures (`tests/fixtures/`) are out of scope.
- `cargo run -p comment-lint -- list [path]` lists the lines that count; `list --all [path]` adds the allowed ones.

Kept, and allowed by the lint (still read them for decisions and excuses):

- `///` on the public API of the published crates: what `docrs` exports from `lib.rs`, with re-exports resolved by path. Items behind `#[doc(hidden)]`, `cfg(test)` or the `test-support` feature are not public API.
- The crate-root `//!` of `crates/docrs/src/lib.rs`, and exactly one `//!` line at the top of each public module file: a plain sentence saying what the module is for, with no decisions or history. A second line, or a `//!` on a module outside the public API, counts.
- Functional docs: clap derive help in `docrs-cli` and `docrs-compat` (it becomes `--help`), `#[wasm_bindgen]` export docs in `docrs-wasm`.
- Shebangs, `SPDX-License-Identifier:` lines in a file's leading comment header, `// SAFETY:` comments a lint requires, lint directives (`# noqa`, `shellcheck`, `eslint`), version-pin comments after `uses:` in workflows, and generated files (a header saying generated, do not edit: change the generator, not the file).

A kept doc that names third-party software is reworded in place (the naming rule: Word, Adobe and pdf.js only; say "the upstream Python library", "another office suite", "a bundler"). File paths and identifiers stay.

## Categories and actions

| Category | What it is | Action |
| --- | --- | --- |
| tautology | Repeats what the code shows, narrates steps, names the item again | delete |
| stale | No longer true of the code (check it) | delete; in a kept doc, rewrite the line |
| excuse | Justifies a hack, guess, approximation or unmeasured shortcut | delete + issue |
| decision | A non-obvious why: measured Word behaviour, a spec quirk, a security or limit rationale, the rejected obvious alternative | delete + ADR |
| keep | In the kept list with nothing to move | keep |

- Unsure between tautology and decision: decision.
- A kept doc holding a decision or an excuse keeps only its API description; the rest moves to the ADR or issue (move-part).
- An excuse with a measured half: the issue gets the gap, the ADR states the measured half.
- Arithmetic in a test (how an expected number is derived) is a tautology unless it cites a Word measurement or a spec value.

## ADRs

`docs/adr/NNNN-slug.md`, next free number, and a row in `docs/adr/README.md`. Prefer adding to the existing record of the same subject over a new one. The record states the decision itself; it does not quote the deleted comments (git history and the ledger keep them). A mapping table is added only where the decision needs one.

```
# NNNN. Title

- Status: Accepted
- Date: YYYY-MM-DD

## Context
## Decision
## Consequences
## Code            (paths and functions, no line numbers)
```

## Issues

One per distinct hack. Search open and closed issues first (`gh issue list --state all --search ...`); a gap a closed issue fixed is stale, not an issue. File with `gh issue create`:

```
## Current behavior   (file and function, what it does now; the deleted comments quoted)
## Desired behavior
## Verification       (the fixture to build, the Word for Mac measurement, the warning or doubt to remove)
```

## Ledger

Record each comment block before deleting, one JSON object per line, in a scratch file kept with the PR notes:

```
{"file":"crates/...","lines":"120-124","kind":"///","n_lines":5,"category":"decision","reason":"one line","action":"delete+adr","ref":"ADR 0011 or #N","public_api":false}
```

Line numbers are against the commit you started from.

## Checks before the PR

1. The diff is comment-only: strip comments and blank lines from the tree before and after and compare token streams; any other difference (rustfmt folding a block that held only a comment, a nested `if` clippy wants collapsed once its comment is gone) is listed in the PR.
2. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the tests of the touched crates, and `cargo doc --no-deps` with no new warnings.
3. `docrs --help`, each subcommand's `--help` and `--version` are byte-identical to before, unless a kept help line was reworded (list it).
4. `cargo run -p comment-lint -- baseline` to lower the baseline, then `cargo run -p comment-lint` passes. Commit the lowered `tools/lint/comment-baseline.txt` with the deletions: CI fails when a count drops and the baseline was not lowered in the same change, and the command refuses to raise a count.
