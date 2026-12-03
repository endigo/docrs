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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-compat/src/hostile.rs`

```
/// A `synthetic:<name>` document's bytes. The builders are deterministic,
/// so the whole catalogue is built once and shared (the first of a
/// repeated name wins, as a linear search would find it).
```

`crates/docrs-compat/src/ops/bookmarks.rs`

```
/// `ext.p1_bookmark_then_footnote`: one span object bookmarked, then
/// footnoted (the span must stay live across the first commit).
```

`crates/docrs-compat/src/ops/composition.rs`

```
//! Ops adapters for upstream `docx.composition`.
//!
//! The ops runner gives every case one fresh destination document; the
//! source document is an argument:
//!
//! * `{"$source": "<fixture>"}` or `{"$source": "<fixture>", "steps": [...]}`
//!   — the fixture (`new`, `synthetic:<name>` or an upstream fixture path)
//!   opened fresh, then built with ordinary ops steps run on it. Sources are
//!   cached per destination document and spec, so several arguments of one
//!   case address the same source object (as in the oracle).
//! * `{"$source_span": "<text>", "source": <spec>, "view"?, "nth"?, ...}` and
//!   `{"$source_block": "<text>", "source": <spec>, "view"?, "index"?}` —
//!   live source anchors.
//!
//! Synthetic and `new` sources are also written to `target/p6-sources/`
//! so the oracle (`tools/oracle/ext_p6.py`) opens the same bytes; the ops
//! runner runs every Rust case before the oracle batch.
```

```
/// Every source spec an argument mentions (so all are built before the
/// cache is borrowed).
```

`crates/docrs-compat/src/ops/controls.rs`

```
/// `ext.p1_control_set_twice`: one handle, two writes (handle freshness
/// across a commit).
```

`crates/docrs-compat/src/ops/inherited.rs`

```
//! Ops adapters for the remaining inherited the upstream Python library public API (work
//! package P7, M7). Oracle helpers live in `tools/oracle/ext_p7.py` (which
//! loads `tools/oracle/p7_*.py`); every `ext.p7_*` name registered there has
//! an adapter here with the same name. The shared encoders below mirror
//! `tools/oracle/p7_common.py`.
//!
//! Submodules by area: sections / headers / footers / settings, core
//! properties, styles (writing), text (paragraph format, tab stops, fonts,
//! inline shapes, comment ranges) and tables.
```

`crates/docrs-compat/src/ops/links.rs`

```
/// `ext.p1_link_stale_span`: a span captured before another edit of the
/// same text is refused as stale.
```

`crates/docrs-compat/src/ops/mod.rs`

```
//! Rust side of shared ops cases: `"module.function"` → adapter.
//!
//! Each module file exposes `lookup(name) -> Option<OpFn>` for the upstream
//! names it implements (e.g. `"bookmarks.create_bookmark"`). Arguments use
//! the same `$`-tagged encoding as `tools/oracle/oracle.py` (`$span`,
//! `$paragraph`, `$block`, `$table`, `$date`, `$new`).
```

```
/// Decode a `$block` argument (first block whose text equals the value).
```

```
/// Decode a block target: a plain string, `$block`, `$span` or `$paragraph`
/// (a paragraph is addressed through a span inside it).
```

`crates/docrs-compat/src/ops/tableops.rs`

```
//! Ops adapters for upstream `docx.tableops`.
//!
//! `{"$table": "near text", "match"?}` decodes through `find_table`, as the
//! oracle does; a returned table encodes as `{"type": "Table", "rows":
//! [[cell text…]…]}` (see `tools/oracle/ext_p3.py`).
```

`crates/docrs-compat/src/opsrun.rs`

```
/// A file stem that stays distinct on case-insensitive filesystems: each
/// uppercase ASCII letter becomes `^` plus its lowercase form.
```

`crates/docrs-compat/src/synthetic/p1.rs`

```
//! Synthetic documents for M4 work package p1 (controls, bookmarks, links,
//! notes). Each mirrors the inline XML upstream tests build on top of a
//! blank document, gathered so one fixture serves many cases.
```

```
// test_verbs placeholder control (PLACEHOLDER fixture shape)
```

```
/// A package whose document root declares only the `w` namespace (new
/// `r:`/`w14:` markup must declare its own prefixes).
```

`crates/docrs-compat/src/synthetic/p2.rs`

```
//! Synthetic documents for M4 work package p2 (numbering, blocks, fields).
//!
//! Every part is written compactly (no indentation whitespace) so the
//! oracle's `remove_blank_text` parse and the Rust arena agree on content.
```

```
/// The canonical `PaperBulletList` abstract (as upstream writes it).
```

`crates/docrs-compat/src/synthetic/p3.rs`

```
//! Synthetic documents for M4 work package p3 (tableops, formatting,
//! styles).
//!
//! Most documents start from the upstream `minimal.docx` fixture (the
//! the upstream Python library default template) with a replaced body and extra styles, so
//! they reproduce the shapes upstream tests build with the upstream Python library
//! (`add_table`, `cell.text = …`, `add_style`, …). The two `p3-sty-*`
//! documents carry the styles parts of upstream's the upstream test runner test files
//! `sty-behav-props.docx` and `sty-known-styles.docx` (the upstream Python library, MIT;
//! see `NOTICE.md`), trimmed to the latent-style exceptions the scenarios
//! use.
```

```
/// `<w:r><w:t>text</w:t></w:r>` with `xml:space` as the upstream Python library writes it.
```

```
/// A upstream `add_table` cell: `tcW` then content.
```

```
// Complex later template cells (upstream `_make_complex_template_cell`).
```

```
// Tracked revision metadata (upstream `_append_revision_marker`).
```

```
/// Drop the indentation between tags: the upstream Python library parses with
/// `remove_blank_text`, so upstream `patch_save` would rewrite any
/// pretty-printed part it loaded, even unchanged.
```

`crates/docrs-compat/src/synthetic/p4.rs`

```
//! Synthetic documents for M4 work package p4 (pictures, media naming,
//! whitespace-sensitive authoring). Every image is generated here from code
//! (tiny PNG/GIF bytes), never committed as an opaque binary.
```

```
/// A 1×1 PNG (upstream `TINY_PNG`, `tests/paper/test_composition.py`).
```

```
/// The blank document (`Document()` / bundled `default.docx`) with the
/// pretty-printing whitespace of its XML parts removed the way
/// the upstream Python library's `remove_blank_text` parser drops it on load. Upstream never
/// keeps that whitespace once it edits the part, while this port preserves
/// it, so parity cases on "a blank document" use this variant.
```

```
/// Every XML part of `package` re-serialized without blank text
/// (upstream `remove_blank_text` semantics, see `parts::template`).
```

`crates/docrs-compat/src/synthetic/p5.rs`

```
//! Synthetic documents for work package p5 (M5 review workflows).
//!
//! Each document reproduces, as a file, the in-memory XML an upstream test
//! builds before resolving revisions or operating on comments (the tests
//! named next to each document). Derived documents edit an upstream fixture
//! textually and keep every other member byte-identical.
```

```
/// An upstream fixture with textual edits `(member, from, to)` applied (each
/// `from` must occur) and extra members appended.
```

```
// test_revisions.py::it_keeps_story_level_section_changes_as_inert_evidence
```

```
// test_resolution.py::DescribeExoticTypesStayRefused (one doc per type)
```

```
// test_revisions.py::it_reports_a_census... (moves + a tblPrChange)
```

```
// test_audit_revisions.py::it_refuses_stale_revision_and_revisions_snapshots
```

```
// test_audit_revisions.py::it_prevalidates_malformed_comment_reference_ids
```

```
// ...::it_prevalidates_malformed_comment_range_ids
```

```
// ...::it_refuses_a_mixed_author_move_unit_before_mutation
```

```
// test_resolution.py::it_refuses_an_orphaned_move_atomically
```

```
// test_resolution.py::it_refuses_a_cross_story_move
```

```
// test_resolution.py::it_removes_the_whole_table_when_its_last_row_resolves_away
```

```
// test_audit_revision_compounds.py::DescribeIndividualDestructiveClosure /
// DescribeFilteredDestructiveClosure
```

```
// DescribeMoveAndParagraphCompounds
```

```
// Orphan and fallback refusals of `_refuse_unaccounted_markup`.
```

```
// test_audit_revisions.py::it_drops_unreferenced_relationships_and_payloads_but_keeps_shared_ones
```

```
// test_audit_revisions.py note-body cleanup and
// test_audit_revision_compounds.py note preflights.
```

```
// test_audit_revisions.py::it_removes_only_matching_comments_extended_entries
```

```
// ...::it_removes_identity_rows_keyed_on_a_nested_last_paragraph
```

```
// ...::it_removes_an_entire_discarded_comment_thread
```

```
// test_audit_revision_compounds.py comment preflights
```

```
// test_practical_review_hardening.py
```

```
// test_audit_commentops.py::it_compares_anchor_marker_ids_numerically
```

```
// ...::it_refuses_invalid_anchor_marker_ids_atomically
```

```
// test_audit_text_atomicity.py::it_refuses_a_colliding_comments_extended_part_before_resolution
```

```
// ...::it_refuses_malformed_existing_comment_ids_before_splitting_runs /
// it_refuses_malformed_unrelated_comment_ids_before_reply_metadata
```

`crates/docrs-compat/src/synthetic/p6.rs`

```
//! Synthetic documents for work package P6 (composition): destinations and
//! sources mirroring the documents upstream's composition tests build with
//! the upstream Python library and raw `OxmlElement` edits. Every package starts from the
//! compacted default template (upstream `remove_blank_text` semantics)
//! or the compact `minimal.docx` fixture; images are generated here.
```

```
/// The default template (upstream `docx.Document()`), compacted.
```

`crates/docrs-compat/src/synthetic/p7.rs`

```
//! Synthetic documents for work package p7 (M7: the remaining inherited
//! the upstream Python library API). Most P7 cases use upstream's the upstream test runner test documents from
//! the pinned checkout (`features/steps/test_files`, read at run time, not
//! copied); these documents cover structures those files lack: shared
//! header definitions, merges that fail half-way, unknown markup next to
//! edited properties, and universal-measure / hanging-indent values.
```

```
/// Every XML part of `package` re-serialized without blank text
/// (upstream `remove_blank_text` semantics, see `parts::template`), so a
/// pretty-printed upstream document can be compared part by part.
```

```
/// Every the upstream test runner test document (`features/steps/test_files/*.docx`, read
/// from the pinned checkout at run time; none when the checkout is not
/// linked) re-serialized without blank text, as `p7-compact-<stem>`.
/// Upstream re-serializes every part it loads without inter-element
/// whitespace, so only blank-text-free inputs compare part by part.
```

`tools/oracle/ext_p6.py`

```
# Same stem as the Rust `case_safe_file_stem` (case-insensitive FS).
```
