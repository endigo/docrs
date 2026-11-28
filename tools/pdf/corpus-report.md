# Corpus pass: the PDF against Word

The 93 cases of the `pr-proof` branch's `corpus/` (84 conversions of `tools/pdf/corpus.tsv` and 9 PDF fixtures), each rendered with `docrs pdf` from its `input.docx` and compared with Word for Mac 16.115.2's `word.pdf` of the same file.

## How it was run

- Fonts, given with `--font-dir`: macOS's Arial, Times New Roman, Georgia, Courier New and Helvetica (the copies Word for Mac uses when both it and macOS have one); Word's Aptos, Calibri, Cambria, Consolas, Garamond, MS Gothic, Symbol and Wingdings; `tests/fixtures/fonts/inter`. Word's own `times.ttf` has no line gap, unlike macOS's, so supplying it moves Times lines (up to 50 pt in `pdf-memo-times-new-roman`).
- `pdflines.swift` on our PDF, then `linecompare.py` against `word.lines.json`; `rasterdiff.swift` per page.
- Lines are those with a letter or digit, pieces PDFKit splits off on one baseline joined. "Same break" also counts lines PDFKit merges differently (table cells without margins, equations), so it is a lower bound. Δ is in points, over lines with the same text on the same page.

## Rendering

- Permissive: all 93 exit 0. No `pdf_not_yet_drawn`.
- `--strict`: 69 exit 0, 24 exit 3: 21 `pdf_equation_linearized` (the `showcase-md` cases) and 4 `pdf_text_unsupported` (the `rtl-arabic` cases, one in both).
- Without Helvetica supplied, the 4 `sans-teal` cases are refused with `pdf_font_program_missing`.

## Agreement

- Documents: 93; with Word's page count: 93
- Word's lines: 5251; on Word's page: 5065; with the same break: 4848
- Documents with every line on Word's page: 70
- Documents with no matched baseline over 0.5 pt off: 42

## Fixed in this pass

| Cause | Cases | Before | After |
| -- | -- | -- | -- |
| A supplied Helvetica took its one-em `hhea`, not the 1.2007 em Word lays out | 4 | lines up to 129.5 pt off | 1.5 pt |
| `--strict` refused the converter's "No headings to list." contents as `pdf_field_cached` | 21 | 44 strict refusals | 24 |
| Symbol and Wingdings bullets extracted as private-use characters | every case with a bulleted list | U+F0B7, U+F0A7 | "•", "▪" |

## Open, ranked by cases touched

| # | Disagreement | Cases | Size | Note |
| -- | -- | -- | -- | -- |
| 1 | A line holding a ballot box (MS Gothic) is shorter than Word's, mostly below the baseline | 42 have such lines (`core-html`, `showcase-md`) | the lines after drift 0.5–2.4 pt; no `core-html` line outside `rtl-arabic` changes page | needs a Word measurement over sizes and fonts; one sample per template does not fix the rule |
| 2 | Equations are one line of text | 21 `showcase-md` | most of their unmatched lines; rasterdiff max about 0.8 | the beta's approximation |
| 3 | With contextual spacing, Word drops the space before in every cell of a row but the first | 12 (`banded-table-style`, `landscape-a4`, `multi-section-portrait-then-landscape`) | 2 pt in those cells, up to 5.9 pt in `nested-json` | row heights need a Word probe: one header row with a merge continuation keeps 2 pt that the plain form of the rule would remove |
| 4 | Right-to-left and Arabic text | 4 `rtl-arabic` | lines and left edges differ throughout | English only in v1 |
| 5 | A word broken inside a narrow cell keeps one more letter ("Mainla/nd", Word "Mainl/and") | 2 (`builtin-table-style-only.nested-json`, `paragraph-style.nested-json`) | those cells | |
| 6 | Header rows of a table are about 0.5 pt shorter each | 1 (`reference.nested-json`) | 2 pt by the fourth row | |
| 7 | A line break in compatibility mode 11 differs | 1 (`compat-word2003-legacy.showcase-md`) | the lines after it, 2.6 pt | known from the pictures work |
| 8 | Viewers show a hairline where two rows' fills abut, inside a filled vertically merged cell (Word shows none) | seen in `builtin-table-style-only.nested-json` | cosmetic, antialiasing | the fills abut exactly |

## Readers

`reference.showcase-md`, `letterhead-header-footer.showcase-md` and `sans-teal.core-html`:

| Reader | Result |
| -- | -- |
| `qpdf --check` | no errors (also on all 93) |
| PDFKit | opens and renders; pages 6, 6, 2; links 16, 16, 3; outline items 9, 9, 2 |
| `pdftotext` (Poppler) | no warnings (also on all 93); no private-use characters; as many "•" as Word's PDF |
| `pdffonts` | every font embedded, subset, with `ToUnicode` |

Notes: all-capitals formatting extracts as written ("Table of Contents"; Word's PDF gives "TABLE OF CONTENTS"); equations extract as their linear text; the PDFs are untagged. Chrome, Acrobat and Firefox were not checked.

## Cases

| Case | Exit | Strict | Warnings (strict refusal codes) | Pages ours/Word | Lines on Word's page | Same break | Worst baseline Δ | Worst left Δ | Rasterdiff p50/max |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| banded-table-style.core-html | 0 | 0 |  | 2/2 | 33/33 | 33/33 | 1.38 | 0.11 | 0.10/0.18 |
| banded-table-style.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 2.03 | 0.11 | 0.04/0.07 |
| banded-table-style.nested-json | 0 | 0 |  | 2/2 | 77/77 | 77/77 | 5.91 | 0.11 | 0.06/0.10 |
| banded-table-style.showcase-md | 0 | 3 | equation_linearized | 6/6 | 110/118 | 106/118 | 1.99 | 0.11 | 0.15/0.83 |
| builtin-table-style-only.core-html | 0 | 0 |  | 2/2 | 33/33 | 25/33 | 0.80 | 0.55 | 0.11/0.20 |
| builtin-table-style-only.memo-md | 0 | 0 |  | 2/2 | 21/21 | 21/21 | 0.20 | 0.48 | 0.05/0.09 |
| builtin-table-style-only.nested-json | 0 | 0 |  | 2/2 | 65/65 | 36/65 | 0.13 | 32.60 | 0.04/0.07 |
| builtin-table-style-only.showcase-md | 0 | 3 | equation_linearized | 6/6 | 106/114 | 102/114 | 0.84 | 0.61 | 0.15/0.83 |
| compat-word2003-legacy.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 2.23 | 0.07 | 0.39/0.76 |
| compat-word2003-legacy.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.26 | 0.00 | 0.08/0.14 |
| compat-word2003-legacy.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 1.95 | 0.12 | 0.38/0.73 |
| compat-word2003-legacy.showcase-md | 0 | 3 | equation_linearized | 6/6 | 97/105 | 92/105 | 2.64 | 0.00 | 0.15/0.81 |
| compat-word2007.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 2.23 | 0.07 | 0.39/0.75 |
| compat-word2007.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.26 | 0.00 | 0.05/0.08 |
| compat-word2007.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 1.95 | 0.12 | 0.38/0.73 |
| compat-word2007.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/106 | 94/106 | 2.25 | 0.00 | 0.15/0.81 |
| cover-page-sections.core-html | 0 | 0 |  | 2/2 | 29/29 | 29/29 | 0.81 | 0.12 | 0.32/0.62 |
| cover-page-sections.memo-md | 0 | 0 |  | 2/2 | 17/17 | 17/17 | 0.19 | 0.12 | 0.05/0.09 |
| cover-page-sections.nested-json | 0 | 0 |  | 2/2 | 65/65 | 65/65 | 0.13 | 0.12 | 0.06/0.10 |
| cover-page-sections.showcase-md | 0 | 3 | equation_linearized | 6/6 | 109/117 | 105/117 | 0.84 | 0.12 | 0.15/0.80 |
| direct-formatted-table.core-html | 0 | 0 |  | 2/2 | 33/33 | 33/33 | 1.87 | 0.35 | 0.19/0.35 |
| direct-formatted-table.memo-md | 0 | 0 |  | 2/2 | 21/21 | 21/21 | 0.15 | 0.35 | 0.03/0.05 |
| direct-formatted-table.nested-json | 0 | 0 |  | 2/2 | 86/86 | 86/86 | 0.15 | 0.35 | 0.04/0.04 |
| direct-formatted-table.showcase-md | 0 | 3 | equation_linearized | 5/5 | 113/120 | 109/120 | 1.95 | 0.35 | 0.12/0.80 |
| direct-run-formatting.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 2.18 | 0.12 | 0.38/0.75 |
| direct-run-formatting.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.33 | 0.12 | 0.03/0.05 |
| direct-run-formatting.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 0.18 | 0.12 | 0.08/0.14 |
| direct-run-formatting.showcase-md | 0 | 3 | equation_linearized | 6/6 | 97/105 | 92/105 | 2.11 | 0.12 | 0.10/0.81 |
| landscape-a4.core-html | 0 | 0 |  | 3/3 | 33/33 | 33/33 | 1.42 | 0.09 | 0.18/0.31 |
| landscape-a4.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 1.97 | 0.06 | 0.24/0.43 |
| landscape-a4.nested-json | 0 | 0 |  | 2/2 | 44/44 | 44/44 | 3.90 | 0.11 | 0.16/0.22 |
| landscape-a4.showcase-md | 0 | 3 | equation_linearized | 7/7 | 105/112 | 101/112 | 1.90 | 0.06 | 0.23/0.83 |
| letterhead-header-footer.core-html | 0 | 0 |  | 2/2 | 32/32 | 32/32 | 0.82 | 0.10 | 0.25/0.48 |
| letterhead-header-footer.memo-md | 0 | 0 |  | 2/2 | 20/20 | 20/20 | 0.20 | 0.06 | 0.06/0.09 |
| letterhead-header-footer.nested-json | 0 | 0 |  | 2/2 | 51/51 | 51/51 | 0.17 | 0.10 | 0.10/0.18 |
| letterhead-header-footer.showcase-md | 0 | 3 | equation_linearized | 6/6 | 119/127 | 115/127 | 0.72 | 0.06 | 0.14/0.40 |
| list-paragraph-bullets.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.81 | 0.12 | 0.32/0.64 |
| list-paragraph-bullets.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.05/0.09 |
| list-paragraph-bullets.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.05/0.10 |
| list-paragraph-bullets.showcase-md | 0 | 3 | equation_linearized | 5/5 | 99/107 | 95/107 | 0.83 | 0.12 | 0.12/0.83 |
| localised-style-ids-de.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.81 | 0.12 | 0.32/0.63 |
| localised-style-ids-de.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.05/0.09 |
| localised-style-ids-de.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.06/0.10 |
| localised-style-ids-de.showcase-md | 0 | 3 | equation_linearized | 6/6 | 99/107 | 95/107 | 0.84 | 0.12 | 0.18/0.83 |
| multi-section-portrait-then-landscape.core-html | 0 | 0 |  | 3/3 | 33/33 | 33/33 | 1.87 | 0.11 | 0.10/0.15 |
| multi-section-portrait-then-landscape.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 2.03 | 0.11 | 0.07/0.08 |
| multi-section-portrait-then-landscape.nested-json | 0 | 0 |  | 2/2 | 45/45 | 45/45 | 4.02 | 0.11 | 0.14/0.19 |
| multi-section-portrait-then-landscape.showcase-md | 0 | 3 | equation_linearized | 7/7 | 106/114 | 102/114 | 2.04 | 0.11 | 0.14/0.85 |
| normal-only.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 2.43 | 0.12 | 0.48/0.76 |
| normal-only.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.34 | 0.12 | 0.23/0.31 |
| normal-only.nested-json | 0 | 0 |  | 2/2 | 68/68 | 68/68 | 0.19 | 0.12 | 0.06/0.10 |
| normal-only.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/105 | 94/105 | 2.43 | 0.12 | 0.17/0.78 |
| numbered-headings.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 1.90 | 0.12 | 0.41/0.77 |
| numbered-headings.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.15 | 0.12 | 0.05/0.07 |
| numbered-headings.nested-json | 0 | 0 |  | 2/2 | 67/67 | 67/67 | 0.15 | 0.12 | 0.08/0.09 |
| numbered-headings.showcase-md | 0 | 3 | equation_linearized | 5/5 | 98/105 | 94/105 | 1.95 | 0.12 | 0.13/0.78 |
| outline-level-headings.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.81 | 0.12 | 0.32/0.63 |
| outline-level-headings.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.25 | 0.12 | 0.05/0.09 |
| outline-level-headings.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.06/0.10 |
| outline-level-headings.showcase-md | 0 | 3 | equation_linearized | 6/6 | 99/107 | 95/107 | 0.84 | 0.12 | 0.11/0.83 |
| paragraph-style.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 1.73 | 0.12 | 0.39/0.78 |
| paragraph-style.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.16 | 0.12 | 0.04/0.08 |
| paragraph-style.nested-json | 0 | 0 |  | 2/2 | 63/63 | 59/63 | 0.21 | 0.12 | 0.09/0.19 |
| paragraph-style.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/106 | 94/106 | 0.89 | 0.12 | 0.44/0.86 |
| pdf-cover-page | 0 | 0 |  | 2/2 | 12/12 | 12/12 | 0.19 | 0.01 | 0.09/0.17 |
| pdf-lists-arial | 0 | 0 |  | 1/1 | 32/32 | 32/32 | 0.13 | 0.00 | 0.16/0.16 |
| pdf-memo-aptos | 0 | 0 |  | 2/2 | 46/46 | 46/46 | 0.16 | 0.00 | 0.07/0.09 |
| pdf-memo-arial | 0 | 0 |  | 2/2 | 47/47 | 47/47 | 0.19 | 0.00 | 0.17/0.22 |
| pdf-memo-inter | 0 | 0 |  | 2/2 | 49/49 | 49/49 | 0.26 | 0.00 | 0.50/0.52 |
| pdf-memo-times-new-roman | 0 | 0 |  | 2/2 | 44/44 | 44/44 | 0.30 | 0.00 | 0.28/0.35 |
| pdf-table-times-new-roman | 0 | 0 |  | 1/1 | 15/15 | 15/15 | 0.13 | 0.00 | 0.19/0.19 |
| pdf-toc-arial | 0 | 0 |  | 5/5 | 151/151 | 151/151 | 0.22 | 0.00 | 0.13/0.19 |
| pdf-toc-inter | 0 | 0 |  | 5/5 | 151/151 | 151/151 | 0.26 | 0.00 | 0.52/0.58 |
| reference.core-html | 0 | 0 |  | 2/2 | 31/31 | 31/31 | 2.09 | 0.05 | 0.41/0.78 |
| reference.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 0.19 | 0.05 | 0.16/0.20 |
| reference.nested-json | 0 | 0 |  | 2/2 | 63/63 | 60/63 | 2.00 | 0.12 | 0.40/0.73 |
| reference.showcase-md | 0 | 3 | equation_linearized | 6/6 | 111/118 | 107/118 | 2.09 | 0.05 | 0.14/0.72 |
| rtl-arabic.core-html | 0 | 3 | text_unsupported | 2/2 | 34/40 | 20/40 | 2.32 | 424.09 | 0.88/0.97 |
| rtl-arabic.memo-md | 0 | 3 | text_unsupported | 2/2 | 19/22 | 8/22 | 0.11 | 408.53 | 0.80/0.82 |
| rtl-arabic.nested-json | 0 | 3 | text_unsupported | 2/2 | 73/73 | 62/73 | 0.12 | 352.48 | 0.92/1.00 |
| rtl-arabic.showcase-md | 0 | 3 | text_unsupported, equation_linearized | 6/6 | 119/143 | 64/143 | 2.19 | 425.20 | 0.84/0.96 |
| sans-teal.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 1.46 | 0.12 | 0.37/0.74 |
| sans-teal.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.20 | 0.12 | 0.02/0.03 |
| sans-teal.nested-json | 0 | 0 |  | 2/2 | 67/67 | 67/67 | 0.20 | 0.12 | 0.04/0.06 |
| sans-teal.showcase-md | 0 | 3 | equation_linearized | 5/5 | 98/105 | 94/105 | 1.29 | 0.12 | 0.10/0.65 |
| serif-navy.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 1.87 | 0.12 | 0.38/0.76 |
| serif-navy.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.06/0.11 |
| serif-navy.nested-json | 0 | 0 |  | 2/2 | 71/71 | 71/71 | 0.21 | 0.12 | 0.05/0.09 |
| serif-navy.showcase-md | 0 | 3 | equation_linearized | 5/5 | 99/106 | 95/106 | 1.86 | 0.12 | 0.04/0.77 |
| us-letter.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 2.14 | 0.12 | 0.50/0.79 |
| us-letter.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.17 | 0.12 | 0.13/0.17 |
| us-letter.nested-json | 0 | 0 |  | 2/2 | 66/66 | 66/66 | 0.16 | 0.12 | 0.16/0.21 |
| us-letter.showcase-md | 0 | 3 | equation_linearized | 6/6 | 100/108 | 96/108 | 1.35 | 0.12 | 0.09/0.83 |

