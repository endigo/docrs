# 0040. Own XPath 1.0 subset for data bindings

- Status: Accepted
- Date: 2026-12-03

## Context

Data-bound content controls carry `w:dataBinding/@w:xpath` into custom XML stores. Upstream evaluates these with the upstream XML library.

## Decision

docrs ships a self-contained XPath 1.0 evaluator over `XmlTree` instead of adding a dependency. It covers the full expression grammar, the listed axes and node tests, and the core function library except `id`, `lang` and the namespace axis. Operators are disambiguated by XPath 1.0 §3.7. Unsupported constructs, syntax errors and evaluation errors map to distinct errors; the upstream XML library raises `XPathEvalError` for the last kind. The document element is the context node.

## Consequences

Bindings outside the subset refuse explicitly.

## Code

- crates/docrs/src/p1_xpath.rs (evaluate, tokenizer)
- crates/docrs/src/controls.rs (evaluate_store_xpath).

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/p1_xpath.rs`

```
//! A self-contained XPath 1.0 evaluator over [`XmlTree`], used only to
//! resolve `w:dataBinding/@w:xpath` in custom XML stores (upstream evaluates
//! them with the upstream XML library).
//!
//! Supported: the full expression grammar (`or`, `and`, equality,
//! relational, additive, multiplicative, unary minus, union, filter and
//! location paths with abbreviations), the axes child, descendant,
//! descendant-or-self, self, parent, ancestor, ancestor-or-self,
//! following-sibling, preceding-sibling and attribute, node tests by name,
//! `prefix:*`, `*`, `node()`, `text()`, `comment()` and
//! `processing-instruction()`, and the core function library except `id`,
//! `lang` and the namespace axis. Constructs outside that subset are
//! reported as [`XError::Unsupported`]; syntax errors as
//! [`XError::Syntax`]; undefined prefixes and unknown functions as
//! [`XError::Eval`] (the upstream XML library raises `XPathEvalError` for those).
```

```
// An operator is expected when a preceding token exists that is not
// one of `@ :: ( [ ,` or an operator (XPath 1.0 §3.7).
```

```
/// Evaluate `expr` with the document element of `tree` as context node.
```
