# 0023. PDF fidelity reporting: preflight, warnings and refusal

- Status: Accepted
- Date: 2026-12-03

## Context

A PDF must never be silently incomplete or unfaithful.

PDF output is checked by a strict reader written apart from the writer, independent re-implementations (PNG unfiltering, LZW, area-average reduction), golden files, an external PDF checker and the system PDF renderer. Where Word was not measured, the PDF draws a plausible result and warns; `strict` refuses.

## Decision

- Preflight scans every construct and sorts it into drawn, not yet drawn, and unsupported in v1; `check` always refuses not-yet-drawn constructs and unplaceable notes, and with `strict` any warning.
- What only painting finds (profiles, animation, unreadable data, navigation) is reconciled with preflight and checked again; table marks over-report, never under-report.
- Undrawable pictures become a grey box with a cross; other errors refuse.
- Tracked deletions are left out; references in headers/footers or to missing notes are left out and reported.
- Warnings use fixed vocabularies; `redact` removes all input text.
- PDF export is experimental and exempt from semantic versioning until the release that completes it; its output is deterministic for a given build.
- A contents entry whose number is not a page reference field, or has a number as text before one, shows its saved number; an entry without a number is drawn as it is. Fields a story leaves without `end` show what layout read of them.
- The PDF of a document with tracked changes is the PDF of its accepted form, and the preflight says the changes are flattened. Word for Mac prints a book-fold document as booklet sheets (`mm09`); the PDF has a page per page, which is reported.
- `w:balanceSingleByteDoubleByteWidth` is reported whenever on: Word widens the space after an inline picture by 0.15 em only together with the other Word 2003 East Asian settings.
- A picture link is counted apart from text links, so it cannot hide a text link only navigation drops; a VML fallback inside `mc:AlternateContent` is not counted again; a VML shape's text box or picture counts before it is taken for a plain rule.

### PDF tests: independent readers, golden files, and unmeasured constructs warned of

- Test-side decoders and the PDF reader are written independently of the library so a shared mistake cannot pass.
- Golden files are regenerated only with `DOCRS_BLESS=1 cargo test -p docrs --test <name> ...`, then checked by the external PDF checker and reviewed.
- The external checker is skipped locally when missing and required on CI.
- `DOCRS_IMAGE_CASES=DIR` keeps image cases for `tools/pdf/image_check.swift`.
- Constructs Word was not measured on are drawn and reported with a warning code; `strict` refuses exactly when a warning is raised; the same broken link in per-page header copies is counted once; VML fallbacks are not counted twice.
- Liberation fonts stand in for Arial and Times New Roman metrics; alias differences (e.g. U+2010 width) are reported.

## Consequences

Users learn exactly what a PDF changes, and strict mode guarantees fidelity.

PDF correctness does not depend on the writer's own reader. The warning list (`docs/pdf-warnings.md`) is the inventory of unmeasured behaviour.

## Code

- `crates/docrs/src/layout/fields.rs`: `Shown`
- `crates/docrs/src/layout/model/marks.rs`: `TableMarks`
- `crates/docrs/src/pdf/chain.rs`: `Chain::check`, `Chain::painted_only`
- `crates/docrs/src/pdf/mod.rs`: `render`, `add_layout_warnings`, `paint`, `PdfReport::add_navigation`
- `crates/docrs/src/pdf/picture.rs`: `xobject`, `undrawable`, `placeholder`
- `crates/docrs/src/pdf/preflight.rs`: `(module)`, `DRAWN`, `shown_stories`, `Scan::note_reference`, `Scan::toc_entry_end`, `Scan::close_fields`, `Scan::drawing`, `Scan::vml`, `deleted`, `in_deleted_cell`, `compat_on`
- `crates/docrs/tests/support/pdf.rs`, `support/glyphs.rs` (`qpdf_check`), `support/shapes.rs`
- `crates/docrs/tests/pdf.rs`, `pdf_fonts.rs`, `pdf_images.rs`, `pdf_text.rs` (golden tests), `pdf_chain.rs`, `pdf_gaps.rs`, `pdf_links.rs`, `pdf_notes.rs`, `pdf_preflight.rs`, `pdf_tables.rs`
- `crates/docrs/src/pdf/*` (warning codes)
