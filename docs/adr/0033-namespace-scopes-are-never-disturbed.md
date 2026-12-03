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
- Serialization writes namespace declarations exactly where the tree holds them, in their original order, and every name keeps its lexical prefix, so the source's namespace scopes are reproduced.
- Character data and attribute values are escaped so a re-parse yields identical values; tabs, newlines and carriage returns in attributes are written as character references. The XML declaration is kept when the source had one, with its encoding rewritten to UTF-8.

## Consequences

An insert that would change the meaning of a prefix refuses instead of rewriting.

## Code

- crates/docrs/src/xml/tree.rs (set_attr, insert, import_subtree)
- crates/docrs/src/links.rs (hyperlink wrapping).
