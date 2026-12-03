# 0004. Fields: what layout computes, what keeps its saved result

- Status: Accepted
- Date: 2026-12-03

## Context

Field results in a .docx are cached text. Layout must decide which fields to recompute for a PDF or TOC and in which format, matching Word for Mac's PDF export.

## Decision

- Only page numbers, page counts, page references and document properties are computed; every other field shows its stored result. Nothing is fetched or evaluated.
- Locked fields keep their results, except PAGE and NUMPAGES in headers and footers, which Word updates anyway.
- Property fields: the body and footnotes show the saved result (nothing if empty), headers and footers the current property; built-in names shadow custom properties; only text and numbers show as written, on one line; operands turn a property field into a setter.
- Number formats: letters and roman numerals write 0 as a space; letters repeat (y, z, aa, bb); unsupported formats fall back to arabic digits.
- Case switches: Caps title-cases an all-capitals value fully, otherwise only words starting lower case; uncertain words are warned.
- `PAGE\*roman` is split before the switch; a field closed out of order or nested keeps its stored result; computed fields never nest.
- Pages are settled by fixed-point iteration (at most 8 passes; repeats refuse `pdf_layout_not_converged`); a page-0 contents number is left empty so a refresh retakes it.
- Body fields Word was not measured on (dirty, `updateFields`, empty result) show the current value with a warning.

## Consequences

Output matches Word's PDFs for measured fields; everything else is visibly cached. Format gaps are #188, #189, #190 and #225; page numbers past roman 3999 and letters 780 follow Word since #152 was closed.

## Code

- `crates/docrs/src/layout/fields.rs`: `(module)`, `NumberFormat::write`, `write`, `apply`, `words`, `instruction`, `cached`, `lock_holds`, `saved_in_body`, `UNMEASURED_PROPERTY`, `Unmeasured`, `mark_fields`, `BUILT_IN`, `Properties`, `properties`, `on_one_line`, `value_chars`, `feeds_back`, `show_para`
- `crates/docrs/src/layout/mod.rs`: `show_body_properties`, `settle`, `write_page_numbers`, `drop_unclosed_page_refs`
- `crates/docrs/src/layout/model/build.rs`: `FieldPart`, `Field`, `LiveField::close`, `Builder::saved_property`, `run`
- `crates/docrs/src/layout/model/mod.rs`: `Para`, `Section`
- `crates/docrs/src/pdf/preflight.rs`: `field`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/fields.rs`

```
//! Fields layout shows with their current value: page numbers, page counts,
//! page references and document properties. Every other field shows the
//! result stored in the document; nothing is fetched or evaluated.
```

```
/// Letters and numerals write 0 as a space, as Word does. Numbers they do
/// not reach and negative numbers are written in arabic.
```

```
// Word repeats the letter: y, z, aa, bb.
```

```
// Word title-cases an all-capitals value; in any other it does
// so only to the words starting in lower case.
```

```
/// Whether Word was not measured on `Caps` for `word`: it starts with
/// punctuation or a digit and holds letters, changes length in the other
/// case, or has a letter `Caps` may or may not capitalise after a hyphen
/// or the like. Measured are `o'neil` (`O'neil`) and, left as written,
/// `JEAN-PAUL`.
```

```
/// An instruction's words: quoted operands as written, and unquoted ones
/// split before each switch, so `PAGE\\*roman` reads as `PAGE \\* roman`.
```

```
// What a document property's text is not formatted by: a number format
// or picture, a date picture, a second case, or another switch.
```

```
// With an operand, these set the property instead.
```

```
// The switches above are read as a page number's.
```

```
/// The page, date, merge and picture fields a PDF shows as saved when
/// layout does not compute them, as subjects.
```

```
/// Whether a locked field of `code` in a `story` ([`StoryId::kind`]) keeps
/// its result. Word for Mac updates only PAGE and NUMPAGES in headers and
/// footers though locked.
```

```
/// The property fields Word for Mac's PDF export leaves as saved in the body
/// and in footnotes, showing nothing for one with no saved result, while it
/// updates them in headers and footers. The fields [`Unmeasured`] names show
/// the current property, with a warning; endnotes follow footnotes,
/// unmeasured.
```

```
/// Whether a PDF shows the saved result of the field of `code` in a `story`
/// though layout reads its property.
```

```
/// The subject of a body property field that shows the current property
/// because Word's result for it was not measured.
```

```
/// Which of the body's fields Word was not measured on: one marked
/// `w:dirty`, any in a document with `w:updateFields`, and one whose saved
/// result is empty.
```

```
/// Found reading on from the field's beginning: an empty result, or
/// `w:dirty` on a later mark.
```

```
/// Adds to `marked` the fields under `node` whose saved result shows nothing
/// (a field without a `separate` has none), and those dirty on a later mark.
```

```
/// The names `DOCPROPERTY` reads a built-in property by, which a custom
/// property of the same name does not stand for.
```

```
/// Document properties by lower-cased name: the core properties under
/// their field names, then the custom ones not named as a built-in one.
```

```
// Word formats dates, booleans and the like; only text and numbers
// are shown as written.
```

```
/// A property's value as a field shows it: no line breaks or other
/// controls.
```

```
// Arabic digits for every format: each writes some numbers in arabic.
```

```
// 0 is written as a space.
```

```
/// Whether one pass's values can change the next: any computed field but
/// a document property, and a page number outside the body (its page is
/// known as it is laid out).
```

```
// Spans are in order and apart; one that is not keeps its result.
```

```
// The span's start is where the previous pass laid the field out.
```

```
/// What Word for Mac writes for a number past its letters or roman
/// numerals (measured on `=` fields, modes 12 and 15), whatever the case
/// switch (unmeasured).
```

```
/// Past this, and past letters, page numbers are written as Word writes `=`
/// fields: Word for Mac exports no PDF with pages numbered from past 780.
```

```
/// Whether Word was not measured writing page number `n` in this format.
```

```
/// Letters and numerals write 0 as a space and numbers past them as
/// [`PAST_FORMAT_TEXT`], as Word does; negative numbers in arabic.
```

```
// 0 is written as a space. Word's error text past the format is
// decided where it is drawn.
```

`crates/docrs/src/layout/mod.rs`

```
/// The body's document property fields that show their values, as headers,
/// footers and notes have them from the build; page fields keep their saved
/// results.
```

```
/// Lay `main` out until every page number, page count and page reference,
/// in the body and in each page's header and footer, shows what the layout
/// it is shown in gives it, and every page breaks where the pass before
/// broke it. Refuses with `pdf_layout_not_converged` when the values
/// repeat an earlier pass's or after 8 passes. Also gives the fonts it
/// measured with.
```

```
// Page 0 in letters or roman numerals: a contents number is
// left empty, not a space, so a later refresh takes it again.
```

```
/// Internal to docrs-wasm, not covered by semver. With `converted_only`,
/// only the contents the last Markdown conversion of this document wrote.
/// Entries in a section whose page number format layout does not write, or
/// with chapter numbers, keep their numbers.
```

```
/// [`refresh_toc_page_numbers`], except that page numbers which are not
/// estimated ([`leaves_toc_to_word`]) keep their stored values, Word is
/// asked to update fields when it opens the document, and `None` is
/// returned. Internal to docrs-wasm, not covered by semver.
```

```
/// A PAGEREF begins and ends in one paragraph: one still open when an end
/// comes in another paragraph was left unclosed, and that end is an outer
/// field's.
```

`crates/docrs/src/layout/model/build.rs`

```
/// Word shows nothing of a field, result included, while any enclosing
/// field is still in its code.
```

```
/// Word gives a value it computes the format of the run holding the
/// code's first character other than a space, or under `\* MERGEFORMAT`
/// the saved result's first run's (measured).
```

```
/// Close it at the paragraph's last piece, in place of the fields
/// nested in its result. One that ends inside an earlier field's result
/// (fields closed out of order) keeps its stored result.
```

```
/// Whether `code` is a property field whose saved result Word for Mac
/// keeps in a PDF, warning of one it was not measured on.
```

```
// No result: Word shows the value where the field ends.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// Fields layout computes, in order, none inside another.
```

```
/// `w:chapStyle`: Word prefixes a chapter number to every page number,
/// whatever its format.
```

`crates/docrs/src/pdf/preflight.rs`

```
// With no saved result such a field shows nothing.
```

```
// A contents is drawn as its entries; each entry's number is
// computed when it is a page reference field.
```

```
// Layout computes page fields in the body, headers and
// footers only; Word keeps a locked one's result.
```

```
// Word keeps a locked field's result, as the PDF does.
```

`crates/docrs/tests/pdf_gaps.rs`

```
/// Word was not measured on these: the PDF shows the current property, as
/// before, and `strict` refuses.
```
