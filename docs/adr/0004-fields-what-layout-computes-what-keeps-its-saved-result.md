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
- A computed value takes the format of the run holding the code's first non-space character, or under `\* MERGEFORMAT` the saved result's first run's. A field with no result shows its value where it ends; nothing of a field shows while an enclosing field is still in its code.
- `w:chapStyle` makes Word prefix a chapter number to every page number; such entries, and those in a format layout does not write, keep their numbers on a contents refresh. The settled refresh used by the WebAssembly package leaves unestimated page numbers as stored and arms `w:updateFields`.
- Measured `Caps` cases: `o'neil` becomes `O'neil` and `JEAN-PAUL` stays as written; a word that starts with punctuation or a digit, changes length in the other case or has a letter after a hyphen is unmeasured and warned of.
- A PAGEREF begins and ends in one paragraph; an end in another paragraph belongs to an outer field.

## Consequences

Output matches Word's PDFs for measured fields; everything else is visibly cached. Format gaps are #188, #189, #190 and #225; page numbers past roman 3999 and letters 780 follow Word since #152 was closed.

## Code

- `crates/docrs/src/layout/fields.rs`: `(module)`, `NumberFormat::write`, `write`, `apply`, `words`, `instruction`, `cached`, `lock_holds`, `saved_in_body`, `UNMEASURED_PROPERTY`, `Unmeasured`, `mark_fields`, `BUILT_IN`, `Properties`, `properties`, `on_one_line`, `value_chars`, `feeds_back`, `show_para`
- `crates/docrs/src/layout/mod.rs`: `show_body_properties`, `settle`, `write_page_numbers`, `drop_unclosed_page_refs`
- `crates/docrs/src/layout/model/build.rs`: `FieldPart`, `Field`, `LiveField::close`, `Builder::saved_property`, `run`
- `crates/docrs/src/layout/model/mod.rs`: `Para`, `Section`
- `crates/docrs/src/pdf/preflight.rs`: `field`
