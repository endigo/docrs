# 0054. WebAssembly instances are recycled after a panic or past a memory high-water mark

- Status: Accepted
- Date: 2026-12-03

## Context

The build aborts on panic, leaving the instance trapped; any exception unwinding through wasm frames leaves the stack pointer behind. WebAssembly memory never shrinks. The WebAssembly bindings generator glue keeps its instance in a private variable.

## Decision

- `runtime.js` evaluates the glue as a function and creates a fresh instance when the current one is poisoned or has grown past `highWater` (128 MiB for the PDF package), whether the call succeeded or not; the file is not re-read and the module not recompiled.
- Measured peaks (Node 26): conversions with a 16 MiB font set under 50 MiB; the largest serverless inputs leave 142 MiB; 130 pages of editor HTML with a 24-face set leave 40 MiB; 770 pages under default budgets 119 MiB.
- The panic hook writes what panicked to `console.error`; the call throws `WebAssembly.RuntimeError` and the next call runs on a fresh instance.
- The error's stack is formatted before release, since the JavaScript engine holds the instance through an unformatted trace.
- No top-level await, so `require()` of the ES module works (Node 20.19+, 22.12+).

## Consequences

A panic or a large job costs one instance, not the process. Font sets must be re-registered on new instances (ADR 0055).

## Code

- `crates/docrs-wasm/js/runtime.js`: `runtime`, `marking`, `onInstance`
- `crates/docrs-wasm/js/pdf/index.js`: `HIGH_WATER`
- `crates/docrs-wasm/src/lib.rs`: `start`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/pdf/index.js`

```
// WebAssembly memory never shrinks: after a call leaves the instance past
// this, the next call runs on a fresh one. Measured in Node 26: conversions
// with a 16 MiB font set stay under 50 MiB; the largest the serverless
// budgets allow (384 KiB of table HTML, 12 MiB of pictures) leave 142 MiB.
// PDFs: 130 pages of editor HTML (the serverless source budget) with a
// 24-face set leave 40 MiB; 770 pages under the default budgets, 119 MiB.
```

`crates/docrs-wasm/js/runtime.js`

```
// Both packages' entry points (index.js) run on this. The WebAssembly bindings generator glue
// (docrs.js) keeps its instance in a variable of its own with no way to
// replace it, and a panic leaves that instance poisoned. This file evaluates
// the glue as a function and calls it again for a fresh instance once the
// current one is poisoned, or has grown past `highWater`.
// No top-level await: require() of an ES module (Node 20.19+ within 20.x, 22.12+) refuses one.
```

```
// An exception that unwinds through the module's frames, whatever it is,
// leaves its stack pointer behind: the instance is poisoned.
```

```
// The glue's `fs` and `WebAssembly`: the file is not read again and the
// module not compiled again.
```

```
// Run `body` on the live instance; replace the instance once a call
// poisons it or leaves it past `highWater`, whether the call succeeded or not.
```

```
// the JavaScript engine holds the instance through the unformatted stack trace.
```

`crates/docrs-wasm/js/test-pdf.mjs`

```
// About 1,000 pages: past the high-water mark.
```

`crates/docrs-wasm/js/test-support.mjs`

```
// A trap the way a panic ends (the allocator asked for more than the address
// space holds), raised inside a call while the conversion reads the options.
```

`crates/docrs-wasm/src/lib.rs`

```
/// The build aborts on a panic: the instance traps with `RuntimeError:
/// unreachable` and the package's entry point (`js/index.js`) replaces it
/// with a fresh one. Say what panicked on `console.error` first.
```
