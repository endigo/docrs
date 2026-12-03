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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/test-pdf.mjs`

```
// Times New Roman through the tested Liberation Serif alias is silent.
```

```
// Tools that read a PDF as others will: an independent PDF checker, and the system PDF renderer on macOS.
```

```
// On CI an independent PDF checker is installed, so a missing one fails rather than skips.
```

`crates/docrs/src/layout/fields.rs`

```
/// Its saved result; the PDF engine does not draw it yet.
```

`crates/docrs/src/layout/model/marks.rs`

```
/// What of a table style the PDF changes. Every conditional format counts
/// whatever the table's `w:tblLook` turns off, so it can over-report, never
/// under-report.
```

`crates/docrs/src/pdf/chain.rs`

```
/// Decides every character of the body, the headers and footers some
/// page shows and the notes, marks and page field values included,
/// counting what the report states; refuses a family and style without
/// a program, naming every one (`pdf_font_program_missing`), and a
/// character nothing draws (`pdf_glyph_missing`).
```

```
/// The warnings only painting earned: what a page field or a note mark
/// shows that no checked character does.
```

`crates/docrs/src/pdf/mod.rs`

```
//! PDF export. **Experimental**: exempt from semantic versioning until the
//! release that completes it. Output is deterministic for a given build.
//!
//! [`render`] lays the document out as the TOC page numbers are laid out
//! and draws its text where layout placed it, in the fonts that measured
//! it. [`preflight`] reports what a document holds that a PDF would not
//! show faithfully. While the engine is incomplete, every construct it does
//! not draw yet is a `pdf_not_yet_drawn` warning, and [`PdfReport::check`]
//! refuses it, so a PDF is never silently incomplete.
```

```
// A link navigation left out, or what only drawing finds (an image's
// profile, animation or unreadable data), that the preflight did not
// count.
```

```
/// Adds to `reported` what layout changes in the stories some page shows:
/// stories cut off, page numbers written otherwise, page references it
/// cannot place. A story a warning already names is not counted again.
```

```
/// Lays out and draws `document`, adding what its fonts change, what
/// navigation leaves out and what only drawing finds to `report`, and
/// refusing as [`PdfReport::check`] does before drawing; `stand_in` draws
/// what nothing else does.
```

```
/// Navigation's warnings, where the preflight counted fewer of a code
/// and subject: it reads the same links, so it normally counts as many,
/// with their locations.
```

`crates/docrs/src/pdf/picture.rs`

```
// Preflight already counts the formats it knows by type.
```

```
/// A picture the PDF shows as a placeholder; every other error refuses.
```

```
/// A grey box with a cross, where a picture cannot be drawn.
```

`crates/docrs/src/pdf/preflight.rs`

```
//! The scan behind [`preflight`]: every construct of the body, the headers
//! and footers the sections show, and the footnotes and endnotes, with the
//! formatting their styles give them, sorted into drawn, not drawn yet, and
//! unsupported in v1.
```

```
/// Subjects the painter draws; each painter PR adds its own.
```

```
/// The headers and footers some page shows, with their kind: each
/// section's own, else the previous section's of the same type; first-page
/// ones only with `w:titlePg`, even-page ones only with
/// `w:evenAndOddHeaders`.
```

```
/// A reference layout leaves out: in a header or footer, which Word
/// does not allow, or to a note the document does not have.
```

```
/// A contents entry whose number is not a page reference field, or
/// that has a number as text before one, shows its saved number. One
/// without a number (no digit, and no tab or `\n`) is drawn as it is.
```

```
/// Fields a story leaves without `end`: the PDF shows what layout
/// read of them, not what Word would.
```

```
/// An inline or floating object: a watermark, else its click links and
/// its wrapping. Layout reports a header's or footer's wrap outside a
/// table where it does not model it.
```

```
/// A VML shape. Its text box or picture counts first, so a rule that
/// holds either is not mistaken for a plain rule.
```

```
/// Inside a tracked deletion, which the PDF leaves out.
```

```
/// In a row or cell a tracked deletion took, which the PDF leaves out.
```

```
/// The compatibility setting `name` is on. Word for Mac was measured to
/// widen the space after an inline picture by 0.15 em under
/// `w:balanceSingleByteDoubleByteWidth` with the other Word 2003 East Asian
/// ones, and not under it alone: that setting is reported either way.
```

`crates/docrs/tests/pdf.rs`

```
/// After an intended change to the output, regenerate the file with
/// `DOCRS_BLESS=1 cargo test -p docrs --test pdf output_matches_the_golden_file`,
/// then run an independent PDF checker --check` on it and review the diff.
```

`crates/docrs/tests/pdf_chain.rs`

```
// Word's Times New Roman draws U+2010 HYPHEN wider than Liberation
// Serif does: each one drawn through the alias is reported.
```

```
// Segoe UI Symbol's and the emoji font's lines are taller.
```

```
// Word for Mac's faces: the emoji font, Segoe UI Symbol, Cambria Math.
```

```
// Times New Roman's ●, the emoji font's ▪ (Word for Mac).
```

```
// Word for Mac's emoji font lacks ⇒; Cambria Math has it.
```

```
// A fallback without the character is no help.
```

```
/// A second section numbering its notes afresh in roman from 3888: the
/// marks counted are those it shows, not the first section's.
```

`crates/docrs/tests/pdf_fonts.rs`

```
/// After an intended change to the output, regenerate the file with
/// `DOCRS_BLESS=1 cargo test -p docrs --test pdf_fonts output_matches_the_golden_file`,
/// then run an independent PDF checker --check` on it and review the diff.
```

`crates/docrs/tests/pdf_gaps.rs`

```
/// A page field with no saved result: only painting finds what it draws.
```

```
/// A page field may show any digit; the message of a warning only painting
/// earned quotes those drawn.
```

```
// Layout's estimate of the .docx, which numbers contents, is unchanged.
```

```
// `Company` is a built-in property the PDF does not read.
```

```
// The saved result is ASCII; the property takes the other font slot.
```

`crates/docrs/tests/pdf_images.rs`

```
//! Image XObjects read back by the test reader: every PNG colour type and
//! depth, JPEG passed through, GIF and BMP decoded, budgets and hostile
//! files. Set `DOCRS_IMAGE_CASES=DIR` to keep each case's PDF next to its
//! source for `tools/pdf/image_check.swift`.
```

```
/// A case's PDF, checked by an independent PDF checker and kept for the comparison with the system PDF renderer.
```

```
/// PNG row filters undone, written apart from the library's decoder.
```

```
/// GIF's LZW, written apart from the library's decoder.
```

```
// The system image decoder's first frame: a red square from x 4 to 19,
// rows 8 to 23 counted from the bottom.
```

```
/// After an intended change to the output, regenerate the file with
/// `DOCRS_BLESS=1 cargo test -p docrs --test pdf_images output_matches_the_golden_file`,
/// then run an independent PDF checker --check` on it and review the diff.
```

```
/// Each output pixel the average of the source area it covers, colour
/// weighed by opacity, written apart from the library's reducer.
```

`crates/docrs/tests/pdf_links.rs`

```
/// an independent PDF checker --check` exits 0 with no warning; skipped where an independent PDF checker is missing.
```

```
/// The link rectangles of `name` drawn in Liberation Sans, which has
/// Arial's metrics, with the report.
```

```
/// Footnotes (#68): a bookmark in a note is a destination at its line, a
/// link in a note goes where it says, and a note's heading is not in the
/// outline, nor a heading's note reference in its title.
```

```
/// Sections (#67) of different page sizes and margins: each heading is
/// in the one outline at its own page's top, and a link across the break
/// lands on the next section's first line.
```

```
/// A bookmark after the body's last paragraph is in the document, so the
/// preflight finds it, but no line holds it: only navigation finds the
/// link dropped, after drawing, and `strict` still refuses.
```

```
/// A repeated header row draws its link on every page; navigation counts
/// a missing target once, as the preflight does.
```

`crates/docrs/tests/pdf_notes.rs`

```
/// What layout cannot draw as Word does is reported, so strict refuses it:
/// a page field in a note, a reference to a note the document lacks or in
/// a header, a number format a numbered mark is not written in, and a continuation
/// notice with text (refused in either mode).
```

```
/// What Word was not measured on is drawn, and warned about.
```

```
/// A body line keeping its space after above a note going on was measured
/// in mode 15. Below it stays as before, and is reported where keeping the
/// space would have moved it.
```

```
/// Below mode 15, Word can fit one more body line than docrs above a note
/// going on under unlisted separators; pages without both are not reported.
```

```
/// Note splits apply no widow control: report one it would have moved, and
/// below mode 15 a page the separator's line alone would take more of.
```

```
// Below mode 15, a separator spaced more than a line leaves room the
// line's height alone would fill with another note line.
```

```
/// An unlisted separator setting its own spacing, zero included, was
/// measured only as the footnote separator in mode 15.
```

`crates/docrs/tests/pdf_pictures.rs`

```
// Header and footer both hold a field, so each page lays them out from
// a copy; the footer's picture must not take the header line's top.
```

```
/// Placements and settings Word was measured to treat otherwise.
```

```
// `tb3-overfull-colour` (Word for Mac 16.115): `flipV` turns the text
// upside down, which layout does not draw.
```

`crates/docrs/tests/pdf_preflight.rs`

```
/// A DrawingML shape in Word's `mc:AlternateContent`, with a VML fallback
/// that must not count again.
```

```
// A reference to a note the document does not have, and one in a
// header, are left out.
```

```
/// `--preflight` reads a footer's frames as layout does: space before
/// counts under `w:doNotUseHTMLParagraphAutoSpacing` even when automatic,
/// and the frames are named in document order.
```

```
// A picture link is counted apart, so it cannot hide a text link that
// only navigation drops.
```

```
// One whose entries hold their numbers as text keeps them; one without
// numbers (`\n`, or the converter's placeholder) is drawn as it is.
```

```
// VML pictures are not drawn at all, so a missing part is no
// placeholder: the picture is reported as not drawn.
```

```
/// Word for Mac 16.115 prints such a document as booklet sheets of two pages
/// (`mm09`); the PDF has a page per page.
```

`crates/docrs/tests/pdf_tables.rs`

```
// Word was measured where the first page's part ends between rows and
// holds the content; content filling its box needs no alignment.
```

```
/// The PDF of `tracked` is the PDF of `accepted`, and preflight says the
/// changes are flattened.
```

```
// The deleted cells cover no width: d still starts at the left edge.
```

```
// Breaks through the merge warn; a table whole on a page does
// not.
```

```
/// A running merge that a splitting row leaves no line is warned of: Word
/// closes the rows up after it (`leftovers-c1`, banded).
```

```
/// A split row's set height is warned of only where the bottom margin cuts
/// it (`v2-set-short` matches Word otherwise); a nested table broken between
/// rows is drawn as Word draws it (`r5-nested-table-rows`).
```

`crates/docrs/tests/pdf_text.rs`

```
/// After an intended change to the output, regenerate the file with
/// `DOCRS_BLESS=1 cargo test -p docrs --test pdf_text the_output_is_deterministic`,
/// then run an independent PDF checker --check` on it and review the diff.
```

```
/// A header and a footer with a page field are laid out again on each
/// page; each one's link to a missing bookmark is counted once.
```

```
/// A page number before a link shows more digits from page 10 on, which
/// moves the link's pieces in the copy laid out for that page.
```

```
// The conversion saved the settled numbers; the PDF draws them
// again over the stale 99s.
```

```
/// The preflight finds a PAGEREF without a bookmark in the body and layout
/// one to a missing bookmark in the footer: one warning names both.
```

```
/// The fields the PR 73 review probed: drawn as computed, or refused by
/// `strict`, never drawn otherwise in silence.
```

```
/// The preflight reports the chapter numbers that layout leaves out of a
/// page number, as the render does.
```

`crates/docrs/tests/support/glyphs.rs`

```
/// an independent PDF checker --check` passes; skipped where an independent PDF checker is missing, except in CI.
```

`crates/docrs/tests/support/pdf.rs`

```
//! A strict PDF reader for tests: classic xref files only. Written apart from
//! the library's writer so that a shared mistake cannot pass unnoticed.
```
