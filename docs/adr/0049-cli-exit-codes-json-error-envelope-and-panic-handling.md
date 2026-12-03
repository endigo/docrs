# 0049. CLI exit codes, JSON error envelope and panic handling

- Status: Accepted
- Date: 2026-12-03

## Context

Scripts drive `docrs` and read stdout. The argument parser prints its own plain-text errors and Rust panics exit 101 with a report on stderr.

## Decision

- Exit codes: 0 success; 2 invalid usage or argument; 3 safe refusal (nothing changed); 4 resource budget exceeded; 5 I/O failure; 70 internal error.
- With `--json`, stdout carries exactly one JSON object with `schema_version: 1`, errors included. `--json` is detected in argv before the argument parser parses so parse errors use the envelope too; `--help` and `--version` print to stdout and succeed.
- A panic is caught and reported as exit 70, reason `internal_panic`, instead of Rust's 101; `RUST_BACKTRACE` still prints the default report to stderr. The `DOCRS_TEST_PANIC` hook exists in debug builds only.
- Mutating commands report success only after the output file is atomically committed; `replace --all` that replaced nothing refuses like a single replace.

## Consequences

Callers branch on exit codes and parse one JSON object. The README table is the user-facing copy of this contract.

## Code

- `crates/docrs-cli/src/main.rs`: `main`, `usage_error`, `guarded`, `exit_code`
- `crates/docrs-cli/src/commands.rs`: `replace`, `nothing_replaced`
- `crates/docrs-cli/README.md` (exit codes)
