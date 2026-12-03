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
