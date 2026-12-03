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
- `ST_OnOff` tokens outside the schema read as false. The upstream Python library raises `InvalidXmlError` for them.
- `Image::layout_dimensions` treats a resolution of zero or below as 96 dpi, the default Word assumes. Upstream raises `ZeroDivisionError`.
- Semantic XML equivalence: names compare by namespace URI and local name; attribute order is insignificant, child order significant; character data compares verbatim, whitespace included; comments and processing instructions are nodes (inside elements and in the prolog and epilog); the XML declaration is not compared. The resolved QName attributes are `xsi:type`, `mc:Ignorable`, `mc:MustUnderstand`, `mc:ProcessContent`, `mc:PreserveElements`, `mc:PreserveAttributes` and `mc:Choice/@Requires`.
- Dates are written as UTC `YYYY-MM-DDTHH:MM:SSZ` with whole seconds, as upstream serializes them; an operation given no timestamp uses the current time.
- A part whose re-serialization is byte-identical needs no restoring on save; a member no relationship reaches is kept (upstream drops it); member names resolve case-insensitively, as Word accepts.
- Upstream targets the Rust API cannot express (a formatting target that is not a run, paragraph or span) are not adapted; upstream's `TypeError` for them has no Rust counterpart.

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
- `crates/docrs/src/search.rs`, `crates/docrs/src/authoring.rs`, `crates/docrs/src/xml/*` (behaviour under test)
- tests: `authoring.rs`, `authoring_more.rs`, `comments.rs`, `coreprops.rs`, `kernel.rs`, `sections.rs`, `styles_write.rs`, `xml_preservation.rs`, `xml_deep.rs`, `part_revival.rs`, `replace.rs`, `search.rs`, `zip_guard.rs`
- `crates/docrs-compat/src/main.rs`: `DEVIATIONS`, `kernel_parity`
- `crates/docrs-compat/src/oracle.rs`: `check_revision`, `run`
- `crates/docrs-compat/src/opsrun.rs`, `cases.rs`, `m3.rs`, `m6.rs`
- `crates/docrs-compat/src/ops/*.rs`, `ops/inherited/*.rs`
- `tools/oracle/*.py`
- `crates/docrs-compat/src/loader.rs`: `working_soffice`, `representative_outputs`
- `.github/workflows/ci.yml` (install step)
