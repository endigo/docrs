# 0033. Namespace scopes are never disturbed

- Status: Accepted
- Date: 2026-12-03

## Context

Unknown vocabularies can hold QName-valued attribute values, which cannot be enumerated. Changing a namespace scope can silently change what they mean.

## Decision

- A new namespaced attribute takes a prefix already bound at the element. Attributes cannot use the default namespace, so a prefix is declared on the element itself, as the upstream XML library does.
- Brand-new markup must resolve every name to its stored namespace at the destination.
- An imported subtree declares its free prefixes (used inside, bound outside) in order of first use.
- When wrapping existing runs, attributes are set last, so declaring `r` on the new element cannot change the namespace scope of the runs moved into it.

## Consequences

An insert that would change the meaning of a prefix refuses instead of rewriting.

## Code

- crates/docrs/src/xml/tree.rs (set_attr, insert, import_subtree)
- crates/docrs/src/links.rs (hyperlink wrapping).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/links.rs`

```
// Attributes last: declaring `r` on the new element before the runs
// move in would change their namespace scope.
```

`crates/docrs/src/xml/tree.rs`

```
// Attributes cannot use the default namespace: declare a
// prefix on the element itself (the upstream XML library generates one too).
```

```
// Brand-new markup: every name must resolve to its stored namespace.
```

```
// Free prefixes: used in the subtree but bound outside it, in
// document order of first use. One pre-order pass keeps count of the
// declarations on the path from `node` to the visited element.
```

`crates/docrs/src/xml/write.rs`

```
//! Serialization of an [`XmlTree`] back to UTF-8 bytes.
//!
//! Namespace declarations are written exactly where the arena holds them, in
//! their original order, and every name keeps its lexical prefix; the output
//! therefore reproduces the source's namespace scopes. Character data and
//! attribute values are escaped so that a re-parse yields identical decoded
//! values (tabs, newlines and carriage returns in attributes are written as
//! character references). The XML declaration is kept when the source had
//! one, with its encoding rewritten to UTF-8.
```
