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
