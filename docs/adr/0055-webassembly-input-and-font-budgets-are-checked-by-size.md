# 0055. WebAssembly input and font budgets are checked by size before copying

- Status: Accepted
- Date: 2026-12-03

## Context

Copying an input into WebAssembly memory grows it for good. Font sets live in instance memory and must survive instance recycling.

## Decision

- Inputs are refused by size before anything is copied: JavaScript checks the lengths it holds (a string's UTF-8 size is at least its UTF-16 length, so the check never refuses what fits), Rust checks exact sizes again. A positional reference and `options.reference` both count. Editor JSON is stringified first so it is sized like any source.
- The `serverless` profile targets a 512 MB function: 2 MiB source (`Limits::max_source_bytes`, see [0061](0061-a-conversion-is-held-to-its-profiles-budgets.md)), 12 MiB reference plus images, 384 KiB of field text (the process peaks are in the limits profiles record).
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
