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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/Cargo.toml`

```
# On by default so that workspace tests and lints cover the PDF code;
# build.sh builds docrs-wasm without it.
```

```
# Not `[lints] workspace = true`: the workspace forbids unsafe code, and the
# `#[wasm_bindgen]` glue is generated unsafe code. This crate writes none.
```

`crates/docrs-wasm/build.sh`

```
# Build both npm packages from this crate: docrs-wasm (DOCX) into
# crates/docrs-wasm/pkg and pdfrs-wasm (DOCX and PDF, feature `pdf`) into
# crates/docrs-wasm/pkg-pdf:
#   crates/docrs-wasm/build.sh [--pack]
# Needs the wasm32-unknown-unknown target and the WebAssembly bindings generator-cli at the
# version Cargo.lock pins. --pack also runs `npm pack` into
# crates/docrs-wasm/pack: each tarball installs exactly what npm would serve.
```

```
# The name section only names functions in stack traces; panic messages keep
# their text without it.
```

`crates/docrs-wasm/js/runtime.js`

```
// Bundlers rename the assets, so the glue's read is checked against the directory it is handed.
```

`crates/docrs-wasm/js/test-support.mjs`

```
// What the package tests share. The package under test is the built one in
// DOCRS_WASM_PKG, or the default each test file passes to `load`.
```

```
// require() of an ES module with a default export adds `__esModule`, as Node does for interop.
```

`crates/docrs-wasm/js/test.mjs`

```
// Node tests both packages pass: the conversions of the 1.0 line and panic
// recovery. Run crates/docrs-wasm/build.sh first; DOCRS_WASM_PKG names the
// package (default: docrs-wasm). test.sh tests both from their tarballs.
```

`crates/docrs-wasm/smoke.sh`

```
# Install both packed tarballs into a separate ES module package and load them
# only by `await import()`: from a bundler's build, under a test runner's
# module mock, and from a serverless framework's route handlers that keep both
# packages external, after crates/docrs-wasm/build.sh --pack:
#   crates/docrs-wasm/smoke.sh
```

```
# The tools come from package-lock.json, so a new release of one of their
# dependencies cannot change what is installed.
```

```
# The bundler and test runner need Node 22; on Node 20 only the framework runs.
```

`crates/docrs-wasm/src/lib.rs`

```
/// The TypeScript declarations of both packages (`docrs.d.ts`); `pub`
/// because the custom section below only reads it on wasm32. The `pdf`
/// build adds `pdf::TYPINGS`, merging into these interfaces.
```

`crates/docrs-wasm/src/pdf.rs`

```
/// The `docrs` command `cargo test --workspace` builds in this test's
/// profile directory: the nearest directory above the test binary that
/// holds it (`target/debug/deps/..` before Cargo's build-dir layout,
/// `target/debug/build/docrs-wasm/<hash>/../../..` since). The search
/// stops below the target directory, the one Cargo tags with
/// `CACHEDIR.TAG`, so a `docrs` elsewhere on the disk is never taken.
/// Under `cargo test -p docrs-wasm` the binary may be older than the
/// tree: build docrs-cli first.
```
