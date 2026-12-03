# 0042. LaTeX math subset

- Status: Accepted
- Date: 2026-12-03

## Context

Markdown documents use a subset of LaTeX math, and Word lays out OMML natively.

## Decision

docrs converts scripts, fractions, roots, large operators with limits, delimiters, accents, matrices, cases, aligned equations, Greek letters, symbols and font commands. Commands outside the subset keep their source text and are reported. Whitespace is insignificant except inside `\text`. An unbalanced closing brace is ignored. Scripts after a function name belong to the name (`\sin^2 x`). A group with one child, or a flattened sequence, is used instead of an invisible delimiter, which would add space.

## Consequences

Unsupported math stays readable as source.

## Code

- crates/docrs/src/markdown/math.rs (parse, group_node, write_math).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/markdown/math.rs`

```
//! LaTeX math → Office Math (OMML), for the subset Markdown documents use:
//! scripts, fractions, roots, large operators with limits, delimiters,
//! accents, matrices, cases and aligned equations, Greek letters, symbols
//! and font commands. Word lays the result out natively. Commands outside
//! the subset keep their source text and are reported.
```

```
/// Whitespace: insignificant in math, kept by `\text{…}`.
```

```
// Unbalanced: ignore.
```

```
// `\sin^2 x`: scripts belong to the name.
```

```
/// A group becomes one node when it is a single node, else a run-less
/// container (an invisible delimiter would add space, so a sole child or a
/// flattened sequence is used).
```
