# 0057. JavaScript options are strict and redaction applies early

- Status: Accepted
- Date: 2026-12-03

## Context

the JavaScript value bridge ignores unknown fields; JavaScript callers forward `undefined` for unset options; error messages may echo input.

## Decision

- Unknown (misspelt) options are refused; options set to `undefined` or `null` count as unset.
- `redact` is read before anything else so no type error echoes input text.
- `now` is a finite millisecond time from 0 to the end of year 9999.
- Merge fields: `{{Name}}` or `{{{Name}}}`; values are text within one paragraph (no line breaks, tabs, control characters or braces), validated whether or not the field occurs; filled with the core's untracked replace-all after a text-size budget check; contents page numbers are not re-settled after filling and Word updates them.
- Reference-inspection options may omit `pdf` and `docx`.
- `aliases` must be a plain object.
- Test hooks are exposed under a `Symbol`, so the namespace holds only documented names.
- The Rust crate is unpublished: its crate doc is not a public front page; the conversion is plain Rust tested natively and the wasm functions only translate values; nothing touches a file system.
- Merge fields are filled in every story (body, headers, footers, text boxes); fields not named are left as they are, and `""` blanks one. Warnings and errors carry no text taken from the input. A string, array or Map passed as options is refused, since spreading it would read as other names.

## Consequences

Typos fail loudly; redacted runs leak no input.

## Code

- `crates/docrs-wasm/src/lib.rs`: `options_with`, `set_fields`, `timestamp_from_millis`, `check_fields`, `fill_fields`, `reference_options`
- `crates/docrs-wasm/src/fonts.rs`: `font_options`
- `crates/docrs-wasm/js/index.js`, `js/pdf/index.js`
