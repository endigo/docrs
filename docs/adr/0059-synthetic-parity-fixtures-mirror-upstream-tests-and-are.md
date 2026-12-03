# 0059. Synthetic parity fixtures mirror upstream tests and are generated, compact and shared

- Status: Accepted
- Date: 2026-12-03

## Context

Parity cases need documents shaped like those upstream tests build in memory.

## Decision

- Synthetic documents reproduce, as files, the XML upstream tests build; each is named after and traceable to the upstream test or helper it mirrors (record that in the fixture name or a table, not a comment).
- Images are generated from code, never committed as opaque binaries; upstream test documents are read from the pinned checkout at run time, not copied; trimmed upstream styles parts are credited in NOTICE.md.
- Parts are written without inter-element whitespace, because the upstream parser drops blank text and rewrites pretty-printed parts on save while docrs preserves it; a compacted blank template is used for parity on "a blank document".
- The catalogue is built once; the first of a repeated name wins. Derived fixtures require every textual edit to apply.
- Case arguments use a `$`-tagged encoding shared with the oracle (`$span`, `$block` = first block with equal text, `$paragraph` via a span inside it, `$table` via `find_table`, `$source` cached per destination); every `ext.p7_*` oracle helper has a same-named adapter.
- Output file stems are case-safe (`^` plus lowercase per capital) on both sides.

## Consequences

Fixtures are reproducible and reviewable as code; provenance moves into names.

## Code

- `crates/docrs-compat/src/synthetic/*.rs`, `hostile.rs`: `synthetic_document`
- `crates/docrs-compat/src/ops/mod.rs`, `ops/composition.rs`, `ops/inherited.rs`, `ops/tableops.rs`
- `crates/docrs-compat/src/opsrun.rs`: `case_safe_file_stem`
- `tools/oracle/ext_p6.py`
