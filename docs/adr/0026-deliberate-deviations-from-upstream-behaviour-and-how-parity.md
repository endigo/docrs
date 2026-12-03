# 0026. Deliberate deviations from upstream behaviour, and how parity is checked

- Status: Accepted
- Date: 2026-12-03

## Context

docrs ports the upstream Python library Python library (see ADR 0027), so upstream behaviour is the specification by default. In a few places upstream behaviour is unsafe, has side effects on read, or depends on Python semantics with no Rust equivalent. Each of these departures was explained in a comment next to the code.

Tests document observable behaviour that either reproduces an upstream quirk for parity or deliberately corrects it (atomic refusals, immutable spans, kept relationships, namespace-aware comparison).

docrs-compat (unpublished, test-only) runs the Rust core and the pinned Python oracle on the same inputs and compares results.

`loader-smoke` converts outputs with another office suite as an independent reader.

## Decision

docrs departs from upstream deliberately in these cases, and only in these cases:
- Reads never create parts. `Document::core_properties`, `Document::styles`, the format resolver and `Document::comments` report the values upstream's default part would hold (core properties, the bundled default styles), or an empty snapshot. Upstream adds that part to the package as a side effect of the first read.
- Timestamps are always explicit UTC instants (`clock::Timestamp`). There is no naive local-time form, unlike upstream's naive Python datetimes.
- Semantic XML equivalence resolves the prefixes inside the known QName-valued attributes (`xsi:type`, the `mc:*` attributes, `mc:Choice/@Requires`) and compares the resolved names. Upstream compares those values as text. So a prefix rebound to another URI is a change, and two prefixes bound to the same URI are equal.
- Removing a header/footer reference keeps the relationship while another `r:id` still references it. Upstream drops it and leaves that reference dangling.
- `ST_OnOff` tokens outside the schema read as false. the upstream Python library raises `InvalidXmlError` for them.
- `Image::layout_dimensions` treats a resolution of zero or below as 96 dpi, the default Word assumes. Upstream raises `ZeroDivisionError`.

### Where docrs matches the upstream library and where it deliberately differs

Parity is the default for observable results (style lookups creating the default styles part, `None` for the default paragraph style, line-rule reading, scalar counting of core properties, stringification of non-string values, case-insensitive member resolution, schema order of inserted children). docrs deliberately differs where upstream is non-atomic or lossy:
- every refusal leaves the package byte-identical (no half-written title, no empty paragraph after a bad image);
- spans are immutable values: a span whose text a split shortened refuses as stale; handles into a removed and re-added member are stale;
- relationships still referenced (shared header `rId`) and members no relationship reaches are kept;
- QName-valued attributes compare by resolved namespace; attributes in a default-namespace tree get a declared prefix;
- tracked replacement across mixed direct formats collapses to the starting run's format and reports it.
Each deliberate deviation is listed in docrs-compat `DEVIATIONS` with its reason.

### docrs-compat parity semantics and intentional deviations

- The oracle checkout must be at the expected revision (an abbreviated revision must be unambiguous; a failed `git` never matches).
- Intentional differences are listed in `DEVIATIONS` keyed `case@op` with a reason; anything else that differs fails. Upstream raw exceptions and crashing `diagnose` count as classified by Rust.
- Comparison is semantic: per-step outcome, refusal category and value; changed and added part sets; relationships by resolved target, content types by effective type, other XML by semantic equivalence; identical reopened outlines; the oracle must reopen every Rust output. Report `schema` fields and Rust-only fields are not compared.
- Adapters reproduce Python semantics where the case encoding needs them: negative indexing, `bool()` truthiness, exception classes (`AttributeError`, `TypeError`, `ValueError` for unknown names), floats as IEEE-754 bit patterns.
- Pinned upstream quirks: protected originals redlined unasked; `w:trPrChange` resolves like a row deletion; `_copy_letterhead` has no rollback (success paths only).
- Oracle requests are dealt round-robin to `DOCRS_ORACLE_JOBS` processes (default one per core), a few requests each to amortise start-up.

### The independent-loader gate must really run

The gate passes only when the office suite's binary starts and produces a non-empty PDF for every input. A launcher that exists but cannot run is an environment failure, never a pass; the release-mode flag treats an unavailable suite as failure.

## Consequences

Parity tests must allow for exactly these differences. A new deviation needs an entry here. The public docs still describe the observable behaviour; this record keeps the reasons.

A reader of a test no longer needs a comment to learn whether the behaviour is parity or deviation: the deviations list and this ADR say so. New deviations need a `DEVIATIONS` entry.

Parity failures are real differences; deviations are reviewable in one list.

A broken install cannot silently green the gate.

## Code

- crates/docrs/src/clock.rs (Timestamp)
- crates/docrs/src/xml/equiv.rs (trees_equivalent, QName-valued attribute handling)
- crates/docrs/src/coreprops.rs (Document::core_properties)
- crates/docrs/src/styles.rs (Styles, on_off)
- crates/docrs/src/formatting.rs (resolver)
- crates/docrs/src/comments.rs (Document::comments)
- crates/docrs/src/sections.rs (drop_rel)
- crates/docrs/src/image.rs (Image::layout_dimensions).
- `crates/docrs-compat/src/main.rs`: `DEVIATIONS`
- `crates/docrs/src/span*`, `crates/docrs/src/authoring/*`, `crates/docrs/src/xml/*` (behaviour under test)
- tests: `authoring.rs`, `authoring_more.rs`, `comments.rs`, `coreprops.rs`, `kernel.rs`, `sections.rs`, `styles_write.rs`, `xml_preservation.rs`, `xml_deep.rs`, `part_revival.rs`, `replace.rs`, `search.rs`, `zip_guard.rs`
- `crates/docrs-compat/src/main.rs`: `DEVIATIONS`, `kernel_parity`
- `crates/docrs-compat/src/oracle.rs`: `check_revision`, `run`
- `crates/docrs-compat/src/opsrun.rs`, `cases.rs`, `m3.rs`, `m6.rs`
- `crates/docrs-compat/src/ops/*.rs`, `ops/inherited/*.rs`
- `tools/oracle/*.py`
- `crates/docrs-compat/src/loader.rs`: `working_soffice`, `representative_outputs`
- `.github/workflows/ci.yml` (install step)

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-compat/src/cases.rs`

```
//! Shared JSON operation cases (`tests/cases/*.json`, see `docs/cases.md`).
//!
//! Each file: `{"schema_version": 1, "id", "fixture", "upstream": [...],
//! "cases": [{"needle", "with", "all"?, "match"?, "nth"?, "again"?,
//! "expect": {"outcome": "ok"|"error", "category"?, "changed_parts"?,
//! "reopen_contains"?, "reopen_absent"?}, "deviation"?}]}`. Every case runs on
//! a fresh document in Rust (checked against `expect`) and in the oracle
//! (checked against Rust), and refusals must leave an existing output
//! file untouched.
```

`crates/docrs-compat/src/loader.rs`

```
//! Independent-loader smoke: another office suite headless PDF conversion.
//!
//! The check passes only when a another office suite binary actually starts and
//! produces a non-empty PDF for every input. A launcher that exists but
//! cannot run (e.g. pointing at a removed application bundle) is reported as
//! an environment failure, never as a pass.
```

`crates/docrs-compat/src/m3.rs`

```
//! M3 safe-replacement parity: generated replace cases run through Rust and
//! the oracle on fresh documents, comparing outcomes, reports, changed-part
//! sets and the semantic content of the edited parts.
```

```
/// Whether the Rust and oracle replace reports agree once the oracle's is
/// normalized (the `schema` of either is not compared).
```

`crates/docrs-compat/src/m6.rs`

```
// Upstream redlines protected originals unasked (and
// reports `document_protection_present`).
```

`crates/docrs-compat/src/main.rs`

```
//! docrs-compat: test-only compatibility harness.
//!
//! * `kernel-parity` — runs the frozen fixture corpus plus a generated
//!   hostile-archive corpus through the Rust core and the pinned Python oracle
//!   and compares open outcomes, no-op patch saves, diagnoses and package
//!   diffs. Intentional deviations are listed in [`DEVIATIONS`]; anything
//!   else that differs fails the run.
//! * `cases` — runs shared JSON operation cases (`tests/cases/*.json`).
//! * `loader-smoke` — requires a *working* another office suite and converts outputs
//!   to PDF; a broken launcher fails clearly rather than passing.
```

```
/// Cases where Rust intentionally differs from the oracle, keyed
/// `case@op`, with the reason.
```

```
// Upstream leaks a raw exception (BadZipFile, KeyError, the upstream XML library
// XMLSyntaxError, NotImplementedError); Rust classifies it.
```

```
// Upstream `diagnose` itself crashes; Rust returns a diagnosis.
```

`crates/docrs-compat/src/ops/composition.rs`

```
/// `ext.p6_copy_letterhead(source, styles=)`: upstream `_copy_letterhead`
/// with a fresh report (success paths only; upstream has no rollback there).
```

`crates/docrs-compat/src/ops/formatting.rs`

```
// Upstream raises TypeError for anything that is not a Run, Paragraph
// or Span; the Rust API cannot express such a target at all.
```

`crates/docrs-compat/src/ops/inherited.rs`

```
/// Python list indexing (negative from the end).
```

```
/// Upstream exception class for a Rust error reason that stands for a
/// non-refusal the upstream Python library exception (`p7_common.error_class`); `None` when
/// the error should surface as an error step.
```

```
/// Run `f`; an error with an upstream exception class becomes
/// `{"error": class}` (as `p7_common.error_class`).
```

`crates/docrs-compat/src/ops/inherited/styles.rs`

```
/// `p7_common.error_class` plus the style-specific `AttributeError`.
```

```
// `bool(value)` for the flags.
```

`crates/docrs-compat/src/ops/inherited/text.rs`

```
// Floats as IEEE-754 bit patterns (`p7_text._bits`).
```

`crates/docrs-compat/src/ops/tableops.rs`

```
/// Upstream `to_dict()` of a `ReplaceResult` (no Rust-only `changed`).
```

```
/// A 0-based index argument; negative indices are out of range upstream.
```

`crates/docrs-compat/src/opsrun.rs`

```
//! Shared ops cases (`tests/ops/*.json`): multi-step authoring scenarios run
//! on fresh documents through Rust adapters (`ops/`) and the oracle's
//! dynamic dispatcher, then compared step by step and part by part.
//!
//! Case file: `{"schema_version": 1, "id", "fixture", "upstream": [...],
//! "cases": [{"name", "steps": [{"op": "module.function", "args": [...],
//! "kwargs": {...}}], "expect": {"steps": [{"outcome", "category"?}],
//! "changed_parts"?, "added_parts"?, "reopen_contains"?, "reopen_absent"?},
//! "deviation"?}]}`.
//!
//! Comparison: per-step outcome, refusal category and returned value; the
//! changed and added part sets; every changed or added part's meaning
//! (relationships by resolved target, content types by the effective type of
//! each member, other XML by semantic equivalence); identical reopened
//! outlines; and the oracle must reopen every Rust output.
```

`crates/docrs-compat/src/oracle.rs`

```
/// Refuse to compare against an oracle checkout at the wrong revision.
```

```
// An abbreviated expected revision must still be unambiguous, and a
// failed `git` (empty output) never matches.
```

```
/// Run `requests` through the oracle; results come back in order.
///
/// Requests are independent, so they are dealt round-robin to parallel
/// oracle processes (`DOCRS_ORACLE_JOBS`, default one per core).
```

```
// Each process pays the interpreter and import start-up, so keep a few
// requests per process.
```

`crates/docrs-compat/src/synthetic/p5.rs`

```
// Upstream classifies any w:trPr child revision as a row marker, so a
// w:trPrChange resolves like a row deletion (parity quirk, pinned).
```

```
// A single-row table that is its cell's only block: an empty paragraph
// takes its place when the row resolves away.
```

`crates/docrs/src/authoring.rs`

```
/// Python `int(value)` for a `str.isdigit()` id, saturating. Upstream's
/// `int()` raises on digits that are not decimal (`²`); those are skipped.
```

`crates/docrs/src/clock.rs`

```
//! Timestamps for revision and comment stamping (upstream `_clock.py` and
//! `ST_DateTime`).
//!
//! OOXML dates are written as UTC `YYYY-MM-DDTHH:MM:SSZ` with whole seconds,
//! exactly as upstream serializes them. Operations take `Option<Timestamp>`;
//! `None` means [`Timestamp::now`]. Upstream interprets *naive* Python
//! datetimes in the local zone; this API has no naive form — callers supply
//! an instant (deliberate, documented difference).
```

`crates/docrs/src/comments.rs`

```
//! Document comments: the inherited the upstream Python library API (`comments.py`,
//! `parts/comments.py`, `oxml/comments.py`; MIT, see `NOTICE.md`) and
//! upstream `Span.comment`.
//!
//! [`Document::comments`] is a read snapshot of the `w:comment` children of
//! the related comments part; it never creates the part (upstream
//! materializes an empty `word/comments.xml` on first read). [`Comment`]
//! handles carry freshness evidence: mutations re-validate that the comment
//! element is still a child of the document's live comments part.
//! Authoring creates `word/comments.xml` (from upstream's
//! `default-comments.xml` template) and the modern identity parts on first
//! use, all inside one transaction.
```

`crates/docrs/src/coreprops.rs`

```
//! Core document properties (`docProps/core.xml`; the upstream Python library
//! `opc/coreprops.py`, `oxml/coreprops.py`, `opc/parts/coreprops.py` and
//! `OpcPackage._core_properties_part`; MIT, see `NOTICE.md`).
//!
//! [`Document::core_properties`] reads all fifteen Dublin Core properties
//! with upstream's semantics: text properties are the element's leading
//! text (upstream XML `.text`) or `""`, dates are parsed as W3CDTF (invalid strings
//! read as `None`), `revision` is a non-negative integer (anything else
//! reads as `0`). Reading never creates a part: for a package without core
//! properties it reports the values upstream's default part would hold
//! (`title` "Word Document", `last_modified_by` "the upstream Python library", revision
//! one) with `modified` `None` and `part` `None` (upstream creates the part on
//! first access and stamps `modified` with the current time).
//!
//! [`Document::set_core_properties`] applies assignments atomically. When
//! the package has no core-properties part it first creates
//! `docProps/core.xml` exactly like `CorePropertiesPart.default` (with the
//! caller's `now`, or the current time, as `modified`) and relates it from
//! the package root.
```

`crates/docrs/src/formatting.rs`

```
//! Effective-format resolver — read-only, provenance-bearing (upstream
//! `formatting.py`).
//!
//! "What formatting does this text actually carry": document defaults →
//! paragraph-style inheritance chain → character-style chain → direct
//! formatting. Every [`ResolvedValue`] names the layer it came from; what
//! the resolver does not compute is declared in
//! [`EffectiveFormat::unresolved`] — "unresolved" is a legal answer, a wrong
//! guess is not.
//!
//! Toggle properties (ISO 29500-1 §17.7.3) XOR through the style layers:
//! direct formatting is absolute; otherwise the effective value is the XOR
//! of every layer that specifies *true*. Ordinary properties take the
//! nearest specification. Table-style conditional formatting, numbering-mark
//! properties and theme resolution are declared unresolved, exactly as
//! upstream.
//!
//! Targets map upstream's the upstream Python library proxies onto live Rust handles:
//! `Span` → [`FormatTarget::Span`], `Paragraph` → [`FormatTarget::Paragraph`]
//! (any [`BlockTarget`] addressing one paragraph), `Run` →
//! [`FormatTarget::RunAt`] (the run holding a span's first character).
//! Resolution never mutates the document: without a styles part the bundled
//! default styles are read (upstream would add that part as a side effect).
```

`crates/docrs/src/image.rs`

```
/// [`Image::scaled_dimensions`] for laying a picture out rather than
/// matching upstream: a resolution of zero (or below) counts as 96 dpi,
/// the Windows default Word assumes for an image without a usable one,
/// where upstream raises `ZeroDivisionError`. A zero pixel size is
/// still refused (`zero_division`) when the other side has to be
/// scaled from it.
```

`crates/docrs/src/sections.rs`

```
/// `Part.drop_rel(rId)`: remove the relationship when fewer than two
/// `r:id` references to it remain in the part. Upstream drops it even when
/// another section still references the definition, leaving that reference
/// dangling; this keeps a relationship that is still referenced.
```

`crates/docrs/src/styles.rs`

```
//! Read side of the style collection (upstream `styles` package as
//! shipped by upstream: `styles/__init__.py` (`BabelFish`), `styles.py`,
//! `style.py`, `latent.py` and `oxml/styles.py`; MIT, see `NOTICE.md`).
//!
//! [`Styles`] is an owned snapshot of the styles part: lookup by UI name
//! (with the special-case `BabelFish` aliases) and by style id, the default
//! style per type, base and next styles, the on/off display properties and
//! the latent-style defaults and exceptions. Reading never creates or edits
//! a part: a document without a styles part reads the bundled default
//! template (upstream would add that part to the package as a side effect).
//!
//! Writing styles belongs to the authoring packages; they reuse the
//! `pub(crate)` element readers at the bottom of this module.
```

```
/// `ST_OnOff` as the upstream Python library reads it: `1`/`true`/`on` are true. Tokens
/// outside the schema read as false (the upstream Python library raises `InvalidXmlError`).
```

`crates/docrs/src/xml/equiv.rs`

```
//! Semantic XML equivalence (upstream `xml_equivalent`).
//!
//! Element and attribute names compare by namespace URI plus local name, so
//! prefix choices never matter while URIs always do. Attribute order is
//! insignificant; child order is significant; character data compares
//! verbatim, whitespace included. Comments and processing instructions are
//! nodes (inside elements and in the prolog/epilog). The XML declaration is
//! not compared.
//!
//! **Compatibility deviation (deliberate correction):** upstream compares
//! QName-valued attribute *values* textually. This port resolves the prefixes
//! in the known QName-valued attributes — `xsi:type`, the
//! markup-compatibility attributes (`mc:Ignorable`, `mc:MustUnderstand`,
//! `mc:ProcessContent`, `mc:PreserveElements`, `mc:PreserveAttributes`) and
//! `mc:Choice/@Requires` — and compares the resolved names. A prefix rebound
//! to a different URI is therefore a change, and two prefixes bound to the
//! same URI are equal.
```

`crates/docrs/tests/authoring.rs`

```
// The default paragraph style resolves to None but still adds w:pPr.
```

```
// Unlike upstream, a bad image leaves no empty paragraph behind.
```

```
// Like upstream, a style lookup creates the default styles part; a failed
// lookup leaves the package alone.
```

`crates/docrs/tests/authoring_more.rs`

```
// An exact length keeps an existing atLeast rule.
```

```
// Only w:line present reads as MULTIPLE.
```

```
// Moving a tab stop replaces its element: the old handle goes stale.
```

```
// Same top, different bottoms: upstream's inverted-L check refuses the span.
```

```
// `_Cell.add_table` sizes from the cell width and appends a paragraph.
```

`crates/docrs/tests/bookmarks.rs`

```
// The span follows the split and stays usable, as upstream's does.
```

`crates/docrs/tests/comments.rs`

```
// Only a tail was split: the span still denotes its text (as upstream).
```

```
// Splitting off a leading prefix shortens the matched text node; Rust
// spans are immutable values (upstream rewrites the span's offsets in
// place), so the old span no longer proves its text and refuses.
```

`crates/docrs/tests/composition.rs`

```
// upstream's `source.styles` adds a default styles part to the source
```

`crates/docrs/tests/coreprops.rs`

```
// Only the leading text counts (upstream XML `.text`); invalid dates read None.
```

```
// Upstream would have assigned the title first (no rollback).
```

```
// 255 scalars (astral characters count once, as in Python) is fine.
```

```
// `str(value)` for a non-string text value.
```

`crates/docrs/tests/image.rs`

```
// "BM" alone is recognized as BMP and then runs out of bytes.
```

```
// JFIF is detected at offset 6 regardless of what precedes it.
```

`crates/docrs/tests/kernel.rs`

```
// Parts whose re-serialization is byte-identical need no restoring.
```

```
// A member no relationship reaches (upstream drops these on save).
```

`crates/docrs/tests/links.rs`

```
// The span now lies in a hyperlink: it is no longer a valid anchor.
```

`crates/docrs/tests/markdown.rs`

```
// Upstream's own sizing divides by the zero resolution.
```

`crates/docrs/tests/numbering.rs`

```
// The live span still addresses the same paragraph (only pPr changed).
```

`crates/docrs/tests/package_parts.rs`

```
// The relationship resolves case-insensitively to the new member.
```

`crates/docrs/tests/part_revival.rs`

```
//! A member removed and added again under the same name is a new member:
//! handles captured into the old one are stale, even when the new content
//! lines up with the old node for node.
```

`crates/docrs/tests/properties.rs`

```
// Old spans may be stale, never silently applied to moved text.
```

`crates/docrs/tests/protection_gate.rs`

```
//! Restrict Editing gates every inherited writer (authoring, sections,
//! styles, core properties): a forbidden edit refuses `document_protected`
//! and leaves the package byte-identical; acknowledging protection lets it
//! through.
```

`crates/docrs/tests/replace.rs`

```
// Changing text that spans two different direct formats collapses into
// the starting run's formatting, and says so.
```

`crates/docrs/tests/revision.rs`

```
// The rejected insertion's comment body went with it.
```

`crates/docrs/tests/revision_multiround.rs`

```
// Upstream leaves an empty `w:pPr` where a paragraph-mark stamp was the
// only paragraph property (parity with the oracle is pinned by the ops
// sweep); apart from those, the accepted part equals the ground truth.
```

`crates/docrs/tests/search.rs`

```
// A needle covering half of an expansion is not source-aligned.
```

```
// Exact needles cannot begin or end on a separator.
```

```
// Normalized matching collapses the separator into whitespace.
```

`crates/docrs/tests/sections.rs`

```
// Portrait is the default orientation and is written as no attribute;
// NEW_PAGE removes w:type.
```

```
// rId7 is still referenced by section one (upstream would drop it).
```

`crates/docrs/tests/styles.rs`

```
// the upstream test runner doc-styles: a document with no styles part has 4 styles.
```

`crates/docrs/tests/styles_write.rs`

```
// next_paragraph_style falls back to the style itself.
```

```
// No w:latentStyles: added before the first w:style.
```

```
// The new w:pPr goes before the existing w:rPr (CT_Style order).
```

`crates/docrs/tests/xml_deep.rs`

```
// `a` is free on w:r (bound outside) even though w:t redeclares it.
```

`crates/docrs/tests/xml_preservation.rs`

```
//! Namespace-scope, QName and unknown-content preservation (no upstream test
//! covers XML namespace collisions; these are port-owned regressions).
```

```
/// Deliberate correction over upstream: QName-valued attribute values are
/// compared by resolved namespace.
```

```
// With w as the default namespace, attributes get a declared w prefix.
```

`crates/docrs/tests/zip_guard.rs`

```
// Case-insensitive member resolution, as Word accepts.
```

`tools/oracle/ext_p3.py`

```
except KeyError as exc:  # the Rust API reports an unknown name as invalid_argument
```
