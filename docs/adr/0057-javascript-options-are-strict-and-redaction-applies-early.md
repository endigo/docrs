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

## Consequences

Typos fail loudly; redacted runs leak no input.

## Code

- `crates/docrs-wasm/src/lib.rs`: `options_with`, `set_fields`, `timestamp_from_millis`, `check_fields`, `fill_fields`, `reference_options`
- `crates/docrs-wasm/src/fonts.rs`: `font_options`
- `crates/docrs-wasm/js/index.js`, `js/pdf/index.js`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/index.js`

```
// For tests; a symbol, not an export, so the namespace holds the documented names only.
```

`crates/docrs-wasm/js/pdf/index.js`

```
// Spreading a string, an array or a Map would read as other names.
```

```
// For tests; a symbol, not an export, so the namespace holds the documented names only.
```

`crates/docrs-wasm/src/fonts.rs`

```
/// `loadFonts` options, refusing unknown ones (the JavaScript value bridge reads only
/// the fields it knows).
```

`crates/docrs-wasm/src/lib.rs`

```
//! WebAssembly bindings of `docrs` for Node.js: Markdown, editor HTML or
//! the rich-text editor JSON to DOCX with a reference document, the same conversion as
//! the CLI's `from-markdown`, `from-html` and `from-json`, and the reference
//! document inspection of `markdown-inspect`.
//!
//! The conversion itself ([`convert`]) is plain Rust and tested natively;
//! the `#[wasm_bindgen]` functions only translate JavaScript values. Bytes
//! cross as `Uint8Array`; reports cross as plain objects shaped like the
//! CLI's JSON. Nothing touches a file system: the reference document and
//! images are passed in, and the time comes from JavaScript's clock.
```

```
/// Time for any document property the conversion creates, in
/// milliseconds since the Unix epoch (default: now); finite, from 0 to
/// the end of the year 9999.
```

```
/// Warnings and errors carry no text taken from the input.
```

```
/// `{{Name}}` merge fields to fill once converted: name → value. A
/// field is `{{`, the name (spaces around it allowed) and `}}`, or the
/// same in triple braces, in any story (body, headers, footers, text
/// boxes); fields not named here are left as they are (give `""` to
/// blank one). A value is text within one paragraph: no line breaks,
/// tabs or other control characters, and no `{{` or `}}`.
```

```
/// The latest time `now` may give: the end of the year 9999, in
/// milliseconds since the Unix epoch.
```

```
/// The contents' page numbers did not settle after `fields` were filled:
/// they keep the conversion's, and Word updates them.
```

```
/// Refuse a field value that would not fill as text within a paragraph,
/// whether or not the document holds that field.
```

```
/// Fill `fields` with the core's untracked replace-all; `None` when no
/// fields were given. Refuses before filling when the text added would
/// exceed `budget`. Reports how many replacements were made, the field
/// names left in the document, and any a replacement refused (with the
/// core's code).
```

```
// Option names and types are the caller's code, not input data, but a
// value echoed in a type error could be; honour `redact` early.
```

```
// the JavaScript value bridge reads only the fields it knows, so a misspelt
// option would be ignored silently; refuse it instead. An option set to
// `undefined` or `null` counts as not set, as JavaScript callers
// forwarding optional values expect.
```

```
/// The options of `inspectReference` and `markdownStyles`: a conversion's,
/// which in the `pdf` build may hold no `pdf` or `docx`, since neither draws
/// nor writes.
```

```
/// The fields of `options` not set to `undefined` or `null`, which count as
/// not set.
```

```
// A filled field makes the contents numbers measured a second time.
```
