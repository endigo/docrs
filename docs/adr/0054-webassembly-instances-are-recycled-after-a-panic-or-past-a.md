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
