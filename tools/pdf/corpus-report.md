# Corpus pass: the PDF against Word

The 93 cases of the `pr-proof` branch's `corpus/` (84 conversions of `tools/pdf/corpus.tsv` and 9 PDF fixtures), each rendered with `docrs pdf` from its `input.docx` and compared with Word for Mac 16.115.2's `word.pdf` of the same file.

## How it was run

- Last run 2026-11-30 on `pdf/engine` at `ba6e848` (after #127), with this branch's nested-table change (no corpus document has a nested table): the figures below, unchanged since #121.
- Fonts, given with `--font-dir`: macOS's Arial, Times New Roman, Georgia, Courier New and Helvetica (the copies Word for Mac uses when both it and macOS have one); Word's Aptos, Calibri, Cambria, Consolas, Garamond, MS Gothic, Symbol and Wingdings; `tests/fixtures/fonts/inter`. Word's own `times.ttf` has no line gap, unlike macOS's, so supplying it moves Times lines (up to 50 pt in `pdf-memo-times-new-roman`).
- With macOS's Symbol and Wingdings in place of Word's, 50 documents instead of 83 have no matched baseline over 0.5 pt off (a run in #87's review).
- `pdflines.swift` on our PDF, then `linecompare.py` against `word.lines.json`; `rasterdiff.swift` per page.
- Lines are those with a letter or digit, pieces the system PDF renderer splits off on one baseline joined. "Same break" also counts lines it merges differently (table cells without margins, equations), so it is a lower bound. Δ is in points, over lines with the same text on the same page; where the system PDF renderer merges text on several baselines into one line, it is taken at the baseline picked for Word's.

The figures assume Word's own Symbol and Wingdings are supplied.

## Rendering

- Permissive: all 93 exit 0. No `pdf_not_yet_drawn`.
- `--strict`: 69 exit 0, 24 exit 3: 21 `pdf_equation_linearized` (the `showcase-md` cases) and 4 `pdf_text_unsupported` (the `rtl-arabic` cases, one in both); one equation case is also refused for `pdf_layout_feature_ignored`.
- Without Helvetica supplied, the 4 `sans-teal` cases are refused with `pdf_font_program_missing`.

## Agreement

- Documents: 93; with Word's page count: 93
- Word's lines: 5251; on Word's page: 5065; with the same break: 4892
- Documents with every line on Word's page: 70
- Documents with no matched baseline over 0.5 pt off: 83

## Fixed in this pass

| Cause | Cases | Before | After |
| -- | -- | -- | -- |
| A supplied Helvetica took its one-em `hhea`, not the 1.2007 em Word lays out | 4 (`sans-teal`) | lines up to 129.5 pt off | 1.5 pt |
| `--strict` refused the converter's "No headings to list." contents as `pdf_field_cached` | 21 (`nested-json`) | 44 strict refusals | 24 |
| Symbol and Wingdings bullets extracted as private-use characters | every case with a bulleted list | U+F0B7, U+F0A7 | "•", "▪" |
| A line holding a ballot box (MS Gothic) was shorter than Word's: Word adds 0.3 of the font's height, half above and half below | 42 (`core-html`, `showcase-md`) | the lines after drifted 0.5–2.4 pt | the blocks around the boxes within 0.25 pt |
| Multiple spacing's extra had to clear the footnotes under a line citing none; the short box lines hid it | 4 `showcase-md` | one line each on Word's next page once the boxes were right | on Word's page |
| A cell of inline code alone was shorter than Word's: its paragraph mark did not count | 3 `showcase-md` | rows 1.7 pt short | within 0.5 pt; later traced by Word probes to the cell's neighbour, not its mark (#121) |
| A word up to 0.01 pt wider than its cell stayed on the line; Word breaks it | 2 (`paragraph-style` and `reference` `nested-json`) | "Mainlan/d", "To/ta/l" | Word's "Mai/nla/nd", "T/ot/al" |
| A cell with margins narrower than half its side border gave that half to text | 4 `builtin-table-style-only` | "Mainla/nd" | Word's "Mainl/and" |
| Text in a table with side borders sat half a border left of Word's: Word centres a border on its grid line, we draw it to the right of ours | 8 (`builtin-table-style-only`, `direct-formatted-table`) | left edges up to 0.36 pt off | 0.11 pt |
| Superscripts and subscripts were shifted by a fixed share of the size; Word takes the font's OS/2 offset, no further than its ascent or descent | 21 documents had a superscript over 0.6 pt off (`paragraph-style`, `reference`, `sans-teal`, `serif-navy`, `us-letter` among them) | up to 2.3 pt, the script only | 200 of Word's 210 scripts matched (the rest in `rtl-arabic`), each within 0.6 pt; superscript median 0.50 → 0.10 pt |

The 2.3 pt reported for a cell of `us-letter.showcase-md` ("tables done") was the comparison, not the layout: the system PDF renderer reads the two cells as one line and reported the other cell's baseline for each PDF. Both baselines are within 0.1 pt of Word's.

#83, merged during this pass, removed the table drift the first run showed (contextual spacing across cells and merged-cell row heights, 2–6 pt).

## Open, ranked by cases touched

Outside these, `memo-md`, `nested-json` and PDF-fixture cases have every matched baseline within 0.9 pt. The ballot-box rule is measured on MS Gothic at the corpus's body sizes only; other East Asian fonts and Latin text in MS Gothic are unmeasured.

| # | Disagreement | Cases | Size | Note |
| -- | -- | -- | -- | -- |
| 1 | Equations are one line of text | 21 `showcase-md` | most of their unmatched lines; rasterdiff max about 0.8 | the beta's approximation |
| 2 | Right-to-left and Arabic text | 4 `rtl-arabic` | lines and left edges differ throughout | English only in v1 |
| 3 | A line break in compatibility mode 11 differs: "sits" after a 432 pt picture fits the line here, Word moves it on | 1 (`compat-word2003-legacy.showcase-md`) | the lines after it, 2.6 pt | one line in one document: the mode and five legacy flags differ from `compat-word2007`, which agrees; `strict` refuses it (`pdf_layout_feature_ignored`, spacing beside a picture under balanced byte widths) |
| 4 | The system PDF renderer shows a hairline where two rows' fills abut inside a filled vertically merged cell (Word's PDF shows none) | seen in `builtin-table-style-only.nested-json` | cosmetic, antialiasing | the fills abut exactly |

Unmeasured: whether small text under a larger paragraph mark holds the mark's height outside table cells. No body or footnote paragraph of the corpus has one, and its one-paragraph headers that do end too far above the body to show it. `builtin-table-style-only.showcase-md`'s same-break count is lower than its lines: the system PDF renderer reads four rows of the narrow table cell by cell where it reads Word's as one line.

## Readers

`reference.showcase-md`, `letterhead-header-footer.showcase-md` and `sans-teal.core-html`:

| Reader | Result |
| -- | -- |
| `qpdf --check` | no errors (also on all 93) |
| System PDF renderer (macOS) | opens and renders; pages 6, 6, 2; links 16, 16, 3; outline items 9, 9, 2 |
| `pdftotext` | no warnings (also on all 93); no private-use characters; as many "•" as Word's PDF |
| `pdffonts` | every font embedded, subset, with `ToUnicode` |

Notes: all-capitals formatting extracts as written ("Table of Contents"; Word's PDF gives "TABLE OF CONTENTS"); equations extract as their linear text; the PDFs are untagged. Browser PDF viewers and Acrobat were not checked.

## Cases

| Case | Exit | Strict | Warnings (strict refusal codes) | Pages ours/Word | Lines on Word's page | Same break | Worst baseline Δ | Worst left Δ | Rasterdiff p50/max |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| banded-table-style.core-html | 0 | 0 |  | 2/2 | 33/33 | 33/33 | 0.22 | 0.11 | 0.04/0.06 |
| banded-table-style.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 0.18 | 0.11 | 0.02/0.03 |
| banded-table-style.nested-json | 0 | 0 |  | 2/2 | 77/77 | 77/77 | 0.19 | 0.11 | 0.01/0.02 |
| banded-table-style.showcase-md | 0 | 3 | equation_linearized | 6/6 | 110/118 | 106/118 | 0.56 | 0.11 | 0.09/0.83 |
| builtin-table-style-only.core-html | 0 | 0 |  | 2/2 | 33/33 | 33/33 | 0.22 | 0.05 | 0.04/0.07 |
| builtin-table-style-only.memo-md | 0 | 0 |  | 2/2 | 21/21 | 21/21 | 0.20 | 0.07 | 0.03/0.05 |
| builtin-table-style-only.nested-json | 0 | 0 |  | 2/2 | 65/65 | 65/65 | 0.13 | 0.10 | 0.02/0.02 |
| builtin-table-style-only.showcase-md | 0 | 3 | equation_linearized | 6/6 | 106/114 | 102/114 | 0.56 | 0.11 | 0.10/0.83 |
| compat-word2003-legacy.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 0.31 | 0.07 | 0.05/0.08 |
| compat-word2003-legacy.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.26 | 0.00 | 0.08/0.14 |
| compat-word2003-legacy.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 0.28 | 0.12 | 0.10/0.16 |
| compat-word2003-legacy.showcase-md | 0 | 3 | equation_linearized, layout_feature_ignored | 6/6 | 97/105 | 92/105 | 2.64 | 0.00 | 0.15/0.81 |
| compat-word2007.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 0.31 | 0.07 | 0.04/0.06 |
| compat-word2007.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.26 | 0.00 | 0.05/0.08 |
| compat-word2007.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 0.28 | 0.12 | 0.09/0.16 |
| compat-word2007.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/106 | 94/106 | 0.50 | 0.00 | 0.11/0.81 |
| cover-page-sections.core-html | 0 | 0 |  | 2/2 | 29/29 | 29/29 | 0.22 | 0.12 | 0.10/0.19 |
| cover-page-sections.memo-md | 0 | 0 |  | 2/2 | 17/17 | 17/17 | 0.19 | 0.12 | 0.04/0.06 |
| cover-page-sections.nested-json | 0 | 0 |  | 2/2 | 65/65 | 65/65 | 0.13 | 0.12 | 0.06/0.10 |
| cover-page-sections.showcase-md | 0 | 3 | equation_linearized | 6/6 | 109/117 | 105/117 | 0.56 | 0.12 | 0.11/0.80 |
| direct-formatted-table.core-html | 0 | 0 |  | 2/2 | 33/33 | 33/33 | 0.25 | 0.10 | 0.03/0.04 |
| direct-formatted-table.memo-md | 0 | 0 |  | 2/2 | 21/21 | 21/21 | 0.15 | 0.10 | 0.02/0.02 |
| direct-formatted-table.nested-json | 0 | 0 |  | 2/2 | 86/86 | 86/86 | 0.15 | 0.10 | 0.02/0.03 |
| direct-formatted-table.showcase-md | 0 | 3 | equation_linearized | 5/5 | 113/120 | 109/120 | 0.31 | 0.10 | 0.06/0.80 |
| direct-run-formatting.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 0.22 | 0.12 | 0.09/0.16 |
| direct-run-formatting.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.33 | 0.12 | 0.03/0.05 |
| direct-run-formatting.nested-json | 0 | 0 |  | 2/2 | 69/69 | 69/69 | 0.18 | 0.12 | 0.08/0.14 |
| direct-run-formatting.showcase-md | 0 | 3 | equation_linearized | 6/6 | 97/105 | 92/105 | 0.31 | 0.12 | 0.09/0.81 |
| landscape-a4.core-html | 0 | 0 |  | 3/3 | 33/33 | 33/33 | 0.15 | 0.09 | 0.05/0.31 |
| landscape-a4.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 0.19 | 0.06 | 0.22/0.43 |
| landscape-a4.nested-json | 0 | 0 |  | 2/2 | 44/44 | 44/44 | 0.13 | 0.11 | 0.12/0.22 |
| landscape-a4.showcase-md | 0 | 3 | equation_linearized | 7/7 | 105/112 | 101/112 | 0.25 | 0.06 | 0.23/0.83 |
| letterhead-header-footer.core-html | 0 | 0 |  | 2/2 | 32/32 | 32/32 | 0.28 | 0.10 | 0.13/0.23 |
| letterhead-header-footer.memo-md | 0 | 0 |  | 2/2 | 20/20 | 20/20 | 0.20 | 0.06 | 0.06/0.09 |
| letterhead-header-footer.nested-json | 0 | 0 |  | 2/2 | 51/51 | 51/51 | 0.17 | 0.10 | 0.10/0.18 |
| letterhead-header-footer.showcase-md | 0 | 3 | equation_linearized | 6/6 | 119/127 | 115/127 | 0.22 | 0.06 | 0.12/0.40 |
| list-paragraph-bullets.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.23 | 0.12 | 0.10/0.19 |
| list-paragraph-bullets.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.03/0.06 |
| list-paragraph-bullets.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.05/0.10 |
| list-paragraph-bullets.showcase-md | 0 | 3 | equation_linearized | 5/5 | 99/107 | 95/107 | 0.56 | 0.12 | 0.07/0.83 |
| localised-style-ids-de.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.22 | 0.12 | 0.10/0.19 |
| localised-style-ids-de.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.04/0.06 |
| localised-style-ids-de.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.06/0.10 |
| localised-style-ids-de.showcase-md | 0 | 3 | equation_linearized | 6/6 | 99/107 | 95/107 | 0.56 | 0.12 | 0.14/0.83 |
| multi-section-portrait-then-landscape.core-html | 0 | 0 |  | 3/3 | 33/33 | 33/33 | 0.22 | 0.11 | 0.03/0.10 |
| multi-section-portrait-then-landscape.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 0.18 | 0.11 | 0.06/0.08 |
| multi-section-portrait-then-landscape.nested-json | 0 | 0 |  | 2/2 | 45/45 | 45/45 | 0.19 | 0.11 | 0.10/0.19 |
| multi-section-portrait-then-landscape.showcase-md | 0 | 3 | equation_linearized | 7/7 | 106/114 | 102/114 | 0.31 | 0.11 | 0.14/0.85 |
| normal-only.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.27 | 0.12 | 0.13/0.21 |
| normal-only.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.34 | 0.12 | 0.22/0.31 |
| normal-only.nested-json | 0 | 0 |  | 2/2 | 68/68 | 68/68 | 0.19 | 0.12 | 0.06/0.10 |
| normal-only.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/105 | 94/105 | 0.59 | 0.12 | 0.16/0.78 |
| numbered-headings.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.25 | 0.12 | 0.10/0.15 |
| numbered-headings.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.15 | 0.12 | 0.05/0.07 |
| numbered-headings.nested-json | 0 | 0 |  | 2/2 | 67/67 | 67/67 | 0.15 | 0.12 | 0.08/0.09 |
| numbered-headings.showcase-md | 0 | 3 | equation_linearized | 5/5 | 98/105 | 94/105 | 0.31 | 0.12 | 0.06/0.78 |
| outline-level-headings.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.18 | 0.12 | 0.15/0.28 |
| outline-level-headings.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.25 | 0.12 | 0.04/0.06 |
| outline-level-headings.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.13 | 0.12 | 0.06/0.10 |
| outline-level-headings.showcase-md | 0 | 3 | equation_linearized | 6/6 | 99/107 | 95/107 | 0.56 | 0.12 | 0.11/0.83 |
| paragraph-style.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.28 | 0.12 | 0.16/0.32 |
| paragraph-style.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.16 | 0.12 | 0.03/0.06 |
| paragraph-style.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.21 | 0.12 | 0.09/0.18 |
| paragraph-style.showcase-md | 0 | 3 | equation_linearized | 6/6 | 98/106 | 94/106 | 0.57 | 0.12 | 0.19/0.86 |
| pdf-cover-page | 0 | 0 |  | 2/2 | 12/12 | 12/12 | 0.19 | 0.01 | 0.09/0.17 |
| pdf-lists-arial | 0 | 0 |  | 1/1 | 32/32 | 32/32 | 0.13 | 0.00 | 0.16/0.16 |
| pdf-memo-aptos | 0 | 0 |  | 2/2 | 46/46 | 46/46 | 0.16 | 0.00 | 0.07/0.09 |
| pdf-memo-arial | 0 | 0 |  | 2/2 | 47/47 | 47/47 | 0.19 | 0.00 | 0.17/0.22 |
| pdf-memo-inter | 0 | 0 |  | 2/2 | 49/49 | 49/49 | 0.26 | 0.00 | 0.50/0.52 |
| pdf-memo-times-new-roman | 0 | 0 |  | 2/2 | 44/44 | 44/44 | 0.30 | 0.00 | 0.28/0.35 |
| pdf-table-times-new-roman | 0 | 0 |  | 1/1 | 15/15 | 15/15 | 0.13 | 0.00 | 0.19/0.19 |
| pdf-toc-arial | 0 | 0 |  | 5/5 | 151/151 | 151/151 | 0.22 | 0.00 | 0.13/0.19 |
| pdf-toc-inter | 0 | 0 |  | 5/5 | 151/151 | 151/151 | 0.26 | 0.00 | 0.52/0.58 |
| reference.core-html | 0 | 0 |  | 2/2 | 31/31 | 31/31 | 0.28 | 0.05 | 0.15/0.28 |
| reference.memo-md | 0 | 0 |  | 2/2 | 19/19 | 19/19 | 0.19 | 0.05 | 0.16/0.20 |
| reference.nested-json | 0 | 0 |  | 2/2 | 63/63 | 63/63 | 0.20 | 0.12 | 0.10/0.14 |
| reference.showcase-md | 0 | 3 | equation_linearized | 6/6 | 111/118 | 107/118 | 0.33 | 0.05 | 0.11/0.72 |
| rtl-arabic.core-html | 0 | 3 | text_unsupported | 2/2 | 34/40 | 20/40 | 0.17 | 424.09 | 0.78/0.79 |
| rtl-arabic.memo-md | 0 | 3 | text_unsupported | 2/2 | 19/22 | 8/22 | 0.11 | 408.53 | 0.80/0.82 |
| rtl-arabic.nested-json | 0 | 3 | text_unsupported | 2/2 | 73/73 | 62/73 | 0.12 | 352.48 | 0.92/1.00 |
| rtl-arabic.showcase-md | 0 | 3 | text_unsupported, equation_linearized | 6/6 | 119/143 | 64/143 | 0.45 | 425.20 | 0.84/0.96 |
| sans-teal.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.27 | 0.12 | 0.05/0.09 |
| sans-teal.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.20 | 0.12 | 0.02/0.04 |
| sans-teal.nested-json | 0 | 0 |  | 2/2 | 67/67 | 67/67 | 0.20 | 0.12 | 0.04/0.06 |
| sans-teal.showcase-md | 0 | 3 | equation_linearized | 5/5 | 98/105 | 94/105 | 0.27 | 0.12 | 0.07/0.65 |
| serif-navy.core-html | 0 | 0 |  | 2/2 | 27/27 | 27/27 | 0.25 | 0.12 | 0.09/0.18 |
| serif-navy.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.19 | 0.12 | 0.04/0.09 |
| serif-navy.nested-json | 0 | 0 |  | 2/2 | 71/71 | 71/71 | 0.21 | 0.12 | 0.05/0.09 |
| serif-navy.showcase-md | 0 | 3 | equation_linearized | 5/5 | 99/106 | 95/106 | 0.28 | 0.12 | 0.04/0.77 |
| us-letter.core-html | 0 | 0 |  | 2/2 | 28/28 | 28/28 | 0.24 | 0.12 | 0.23/0.25 |
| us-letter.memo-md | 0 | 0 |  | 2/2 | 15/15 | 15/15 | 0.17 | 0.12 | 0.11/0.17 |
| us-letter.nested-json | 0 | 0 |  | 2/2 | 66/66 | 66/66 | 0.16 | 0.12 | 0.16/0.21 |
| us-letter.showcase-md | 0 | 3 | equation_linearized | 6/6 | 100/108 | 96/108 | 0.52 | 0.12 | 0.05/0.83 |

