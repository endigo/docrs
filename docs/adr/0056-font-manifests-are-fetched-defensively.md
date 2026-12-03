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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/pdf/index.js`

```
// The package's own reading of a manifest entry, so nothing the caller
// holds is read twice.
```

```
// A response's url never has a fragment; keeping one would read as a redirect.
```

```
// Over both caps it fails whichever applies, so it is refused before any read.
```

```
// A declared length is checked once the first bytes tell which cap it is under.
```

```
// Without a stream the body is read whole, then capped like a stream.
```

```
// Settles with `promise`, or rejects with the signal's reason once it aborts,
// whether or not the fetch implementation honours the signal.
```

```
// A fetch that followed a redirect anyway.
```

```
// An unread body holds its connection.
```

```
// Each entry's file must hold the family and style it declares; a
// variable face covers both weights.
```

`crates/docrs-wasm/js/test-pdf.mjs`

```
// A fragment is not sent, so a response without it is no redirect.
```

```
// A response without a stream (a fetch polyfill 2) is capped by its length.
```

```
// A declared length between the two caps is refused once the first bytes show a single face.
```

```
// A variable face covers both weights, not italics.
```
