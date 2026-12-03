# 0055. WebAssembly input and font budgets are checked by size before copying

- Status: Accepted
- Date: 2026-12-03

## Context

Copying an input into WebAssembly memory grows it for good. Font sets live in instance memory and must survive instance recycling.

## Decision

- Inputs are refused by size before anything is copied: JavaScript checks the lengths it holds (a string's UTF-8 size is at least its UTF-16 length, so the check never refuses what fits), Rust checks exact sizes again. A positional reference and `options.reference` both count. Editor JSON is stringified first so it is sized like any source.
- The `serverless` profile targets a 512 MB function: 384 KiB source, 12 MiB reference plus images, 384 KiB of field text (the process peaks are in the limits profiles record).
- Inputs are moved, not copied, and released as soon as possible.
- Font sets: refused by file sizes before reading; a collection is capped whole and its faces by the bytes the largest of its first 64 faces reads; loading is all-or-nothing; handles are counted across instances in JavaScript (copies are what caps bound); registry ids are never reused; collected handles are released best-effort via `FinalizationRegistry`, keyed by instance generation so a replaced instance is not retained; per-tenant caches share nothing.
- PDF caps only lower the profile's, never raise it; the output cap bounds content streams before compression.

## Consequences

Budgets hold in serverless memory limits; a font set handle works on any instance.

## Code

- `crates/docrs-wasm/src/lib.rs`: `check_sizes`, `check_js_sizes`, `convert`, `InputLimits`
- `crates/docrs-wasm/src/fonts.rs`: `FontLimits`, `face_bytes`, `load`, `register`, `MAX_COLLECTION_FACES`
- `crates/docrs-wasm/src/pdf.rs`: `PdfSettings`
- `crates/docrs-wasm/js/pdf/index.js`: `checkSet`, `checkHandles`, `fontSet`, `fontsIn`, `release`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/pdf/index.js`

```
// pdfrs-wasm: the conversions and PDF output. Font sets live in an
// instance's memory: each handle keeps its files and registers them again on
// the next instance that needs them.
```

```
// Refuse a set by its sizes alone: `sizes.faces` is the number of files
// before they are read. A collection is capped whole here and by the bytes
// its largest face reads once the instance reads it.
```

```
// Font set handles not yet freed or collected, whatever instance they were
// last registered in: their copies of the files are what the caps bound.
```

```
// Best effort: a collected handle no longer counts, and its set is freed if
// its instance is still live. A ledger names that instance by generation:
// holding the instance itself would keep a replaced one alive.
```

`crates/docrs-wasm/js/test-pdf.mjs`

```
// Handles count across instances: a reset frees no room.
```

```
// Another tenant's cache, or none, shares nothing.
```

```
// The output cap bounds the content streams before they are compressed too.
```

`crates/docrs-wasm/js/test.mjs`

```
// A WeakRef keeps its target to the end of the job that made it.
```

`crates/docrs-wasm/src/fonts.rs`

```
//! Font sets the caller loads once and passes to conversions by registry
//! id. The registry lives in the instance's memory: `js/index.js` keeps the
//! files and registers them again on a fresh instance.
```

```
/// One face: a font file's length, or for a face of a collection the
/// bytes it reads ([`face_bytes`]).
```

```
/// A collection's length, held whole however few bytes its faces read.
```

```
/// Font set handles alive at once (counted by `js/index.js`).
```

```
/// Refuse files by their sizes alone, before any is read: a
/// collection by its own cap, its faces once it is read.
```

```
/// Faces read from one collection, as `docrs` reads them.
```

```
/// The bytes the largest of a collection's first 64 faces reads: its table
/// directory and the tables it lists, each clipped to the file, as a copy of
/// that face alone would hold them. The whole file when a face's directory
/// cannot be read.
```

```
/// Build a set from `files` under `limits`, refusing them all when one
/// cannot be read (the error names its index), and the number of faces
/// each file gave. A collection's faces are measured before it is parsed.
```

```
/// Live sets are capped by `js/index.js`, which counts its handles across
/// instances; here they only need ids that are never reused.
```

`crates/docrs-wasm/src/lib.rs`

```
/// Resource budgets: `default`, or `serverless` for a 512 MB function.
```

```
// About 190 pages of editor HTML. Measured peaks in Node 24:
// 384 KiB of table-heavy HTML with 12 MiB of pictures, or with
// an 8 MiB template, about 190 MB of process memory.
```

```
/// Refuse inputs over budget by their sizes alone, before anything reads
/// them: the source text, the reference document (also bounded by the
/// package's `max_archive_bytes`, as opening it would be) and the reference
/// and images together. The JavaScript entry points call this with the
/// lengths of the JavaScript values, before copying them into WebAssembly
/// memory; the Rust functions call it again with the exact sizes.
```

```
// Moved in by `convert`, not copied.
```

```
/// Convert `source` (Markdown, editor HTML or the rich-text editor JSON, by `format`) with `options`
/// (see [`Options`]); `now` stamps any document property the conversion
/// has to create. Atomic: a refusal returns the error and produces
/// nothing.
///
/// Takes the options by value: the template and image bytes are moved, not
/// copied, and each input is released once it is no longer needed, so a
/// conversion holds as few copies of large inputs as it can (WebAssembly
/// memory never shrinks, so the peak is what an instance keeps).
```

```
/// Check the budgets of the `limits` option against the sizes of the source
/// and of the `reference` and `images` options as JavaScript holds them,
/// before any of them is copied into WebAssembly memory, and in the `pdf`
/// build the `fonts` set by the sizes it was loaded with. A string's UTF-8
/// size is at least its UTF-16 length, so the source check never refuses
/// what fits; the exact size is checked again after the copy.
```

```
// Both a positional reference and `options.reference` are copied in,
// so both count.
```

```
// One JavaScript string, sized like any other source before it is
// copied into WebAssembly memory.
```

```
// The default budgets read the same bytes and refuse them as a malformed
// package, not by size.
```

`crates/docrs-wasm/src/pdf.rs`

```
/// How to draw the PDF. A cap lowers the `limits` profile's and never
/// raises it.
```
