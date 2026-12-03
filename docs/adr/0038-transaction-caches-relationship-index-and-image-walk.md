# 0038. Transaction caches: relationship index and image walk

- Status: Accepted
- Date: 2026-12-03

## Context

Adding relationships and pictures in bulk would otherwise rescan the relationships part, and walk the relationship graph again, for every addition.

## Decision

- `Txn` keeps one index per relationships part (ids, plus the first relationship per key), so adding a relationship does not rescan the part.
- `Txn` caches the reference implementation's `ImageParts` walk (depth-first from the package over `IMAGE` relationships), keeping only what picture reuse and numbering read. The cache is kept after `relate_to` adds `source → target` only when the new relationship cannot change what reuse and numbering read. Otherwise it is dropped.

## Consequences

Any new mutation that can change image reachability must invalidate the walk. Randomised tests compare the cached walk with a fresh one.

## Code

- crates/docrs/src/txn.rs (RelIndex, ImageWalk, extend_image_walk).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/txn.rs`

```
/// One relationships part's ids and first relationship per [`RelKey`], so
/// adding a relationship does not rescan the part.
```

```
/// What the reference implementation's `ImageParts` walk finds: a
/// depth-first walk of the relationship graph from the package, listing the
/// parts reached by `IMAGE` relationships. Only what picture reuse and
/// numbering read is kept, so a new picture can be added without walking
/// again.
```

```
/// Keep the image walk after `relate_to` added `source → target`, when
/// the new relationship cannot change what reuse and numbering read;
/// otherwise drop it.
```
