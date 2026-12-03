# 0058. Building, packing and testing the npm packages

- Status: Accepted
- Date: 2026-12-03

## Context

One crate builds two npm packages: `docrs-wasm` (DOCX) and `pdfrs-wasm` (DOCX and PDF).

## Decision

- The `pdf` feature is on by default so workspace tests and lints cover it; `build.sh` builds `docrs-wasm` without it.
- The crate does not use workspace lints: the workspace forbids unsafe code and the generated glue is unsafe; the crate writes none.
- the WebAssembly bindings generator-cli is the version Cargo.lock pins; the name section is removed (it only names stack frames; panic text is kept).
- `TYPINGS` is `pub` because the custom section reads it only on wasm32.
- Packages are tested as npm installs them from `npm pack` tarballs, with a TypeScript consumer; a smoke test loads them by dynamic import from a bundler build, a test-runner mock and a serverless framework's routes, with tools pinned by package-lock (bundler and test runner need Node 22).
- Glue file reads are checked against the directory the runtime is handed, since bundlers rename assets.
- The CLI used by wasm tests is located in the test's own target directory, never above `CACHEDIR.TAG`.

## Consequences

What CI tests is what npm serves.

## Code

- `crates/docrs-wasm/Cargo.toml`, `build.sh`, `smoke.sh`, `test.sh`
- `crates/docrs-wasm/js/runtime.js`, `test-support.mjs`, `test.mjs`
- `crates/docrs-wasm/src/lib.rs`: `TYPINGS`
- `crates/docrs-wasm/src/pdf.rs`: `cli`
