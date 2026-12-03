# 0056. Font manifests are fetched defensively

- Status: Accepted
- Date: 2026-12-03

## Context

`loadFontManifest` fetches font files from caller-given URLs with caching, timeouts and abort signals.

## Decision

- The package reads its own copy of each manifest entry once.
- Redirects are refused, even when the fetch implementation followed one; URL fragments are stripped since responses never carry one.
- A file is refused before any read when its declared length exceeds both caps, and once its first four bytes show which cap applies; bodies without a stream are read whole then capped.
- Abort signals are honoured even if the fetch implementation ignores them; unread bodies are cancelled to free connections; timeouts use at most setTimeout's longest delay.
- Each file must hold the family and style its entry declares; a variable face covers both weights, not italics.

## Consequences

A malicious or misconfigured font host cannot make the package read past its caps or follow it elsewhere.

## Code

- `crates/docrs-wasm/js/pdf/index.js`: `entryOf`, `checkFile`, `abortable`, `filesOf`, `checkFaces`, `MAX_TIMEOUT_MS`
- `crates/docrs-wasm/js/test-pdf.mjs`
