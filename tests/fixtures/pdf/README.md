# PDF fixtures

Small English documents for the PDF engine. `cases.tsv` gives each case's source, reference document, the font file layout measures with (`-`: the bundled table) and the converter's flags.

| Source | What it exercises |
| -- | -- |
| `sources/memo.md` | a prose memo over two pages, with headings, bold and hard line breaks |
| `sources/lists.md` | nested numbered and bullet lists; two separate ordered lists, the second restarting at 1 |
| `sources/table.md` | a table with a header row and right-aligned numbers |
| `sources/cover.md` | the `v2/cover-page-sections.docx` cover page (`--cover-page`) with a title block |
| `sources/toc.md` | a table of contents with 15 headings over five pages |
| `sources/stories.md` | prose over three pages in `references/stories.docx`: a first-page, an even and a default header, and a "Page X of Y" footer |

`decorations.docx` is the decoration sheet, in Inter: one line per underline style (the sample between `style: ` and ` end`), underline colours, mixed sizes and a superscript under one underline, single, double, raised and coloured strikethrough, every highlight colour, shading patterns and theme fills, theme colours with tint and shade, automatic colour on dark fills, and hidden text. `appearance.rs` builds it; `pdf_text.rs` checks its lines against Inter's `post` and `OS/2` metrics. `fill-in.docx` has fill-in lines: an underlined and a struck tab to a stop, underlined text ending in no-break spaces or ordinary spaces, and underlined spaces before a manual line break (not underlined, as trailing spaces).

`appearance.docx` has a run for each appearance property (theme colours with tint and shade, toggles through styles, every underline, every highlight, caps, spacing, scale, super- and subscript, raised and lowered text, shading and hyperlinks), each named for what it shows. `crates/docrs/tests/appearance.rs` builds it and checks it against the committed file.

The references set one family for headings and body:

- `references/arial.docx`, `times-new-roman.docx`, `aptos.docx` and `inter.docx` are written by `tools/pdf/make_references.py` from `docrs markdown-reference`. They set the theme's major and minor Latin fonts.
- `references/stories.docx` is `arial.docx` with headers and a footer, a distinct first page and distinct even pages, written by `tools/pdf/make_stories_reference.py`.
- Inter is in `../fonts/inter` (see `../fonts/PROVENANCE.md`). It is a variable font, as a public font library ships it. Layout measures its default (Regular) instance for every weight, while the PDF draws the instance a run's weight selects; wave 3 (the painter) closes this with one source of advances: layout's `FontBook` gives a face per (file, face, `Style`) whose advances are that instance's, chosen by the same Style-to-axis rule the PDF uses (`layout::variation::Fvar::variation`, which `FaceInfo::instance` calls), and a check that each CID's `/W` equals layout's advance for its glyph. The Inter snapshots will move then.

`page-top/` holds 14 small documents for the space a paragraph keeps at the top of a page that a page break starts (`crates/docrs/tests/layout.rs`, `the_space_kept_at_the_top_of_page_2_is_word_s`). Each is Letter with a 1 in top margin, in Arial 11 pt with single line spacing: three filler lines, a paragraph with some space after, then the case on page 2.

| Files | Case |
| -- | -- |
| `0-control-pbb-0-before` | `pageBreakBefore` with no space either side |
| `1-pbb-after-exceeds-before` | `pageBreakBefore`, 6 pt before after 18 pt after |
| `5-pbb-before-exceeds-after` | `pageBreakBefore`, 24 pt before after 5 pt after |
| `2-pbb-contextual` | `pageBreakBefore` between two paragraphs of one style with contextual spacing |
| `3-br-page-then-24-before` | a page break run (`w:br w:type="page"`), then 24 pt before |
| `4-section-next-page` | a next-page section break, then 24 pt before |
| `pbb-m14-*`, `pbb-m15-*` | case 5 in compatibility mode 14 or 15 |
| `section-m14-*`, `section-m15-*` | case 4 in compatibility mode 14 or 15 |

The numbered files have no `settings.xml`; `-fe` adds `w:useFELayout`, `-nofe` leaves it out. The test holds page 2's first baseline to Word's.

`hanging/` holds 9 generated documents for a closing punctuation mark at the right margin (`crates/docrs/tests/layout.rs`, `closing_marks_hang_at_the_margin_where_word_hangs_them`). Each row is a small label paragraph, then a body paragraph whose first line ends in `consideration` and a mark, at a width just over or under the margin. `a2-m12-v3-fe-zh` has 252 rows (fonts, sizes, alignments and marks, mode 12, `w:useFELayout`, `w:eastAsia="zh-CN"`), `a3-j-m15-fe-zh` 26 justified rows in mode 15, and the `a3-l-*` files 4 rows each under one East Asian language setting (document default, or a run's). `word.tsv` gives, per file, one digit per row: 1 when Word kept `consideration` and its mark on the first line, 0 when it carried them over. For the justified mode-15 file a third column gives the right edge of each row's first line in Word's PDF; the test holds the drawn line end to it within 0.35 pt. Word for Mac 16.115 made the lines.

`bottom/` holds 3 generated documents for a paragraph at the page bottom (`crates/docrs/tests/layout.rs`, `a_paragraph_at_the_page_bottom_stays_where_word_keeps_it`), all in compatibility mode 15. Each case is a section whose bottom margin leaves a measured room under exact filler lines for one test paragraph, followed by a marker paragraph. `b3-m15` has 23 cases of a one-line Calibri Light 11 paragraph at `w:line` 235 or 200 auto with 0.1 pt before; `b1-hr-m15` 72 cases of an empty paragraph with 6 pt before and after and a 1, 2 or 6 pt mark, with and without a bottom border (single, size 6, space 1); `pb120u-m15` 11 cases of a one-line paragraph citing a one-line footnote, whose separator paragraph has `w:line` 120 auto and is not listed in `w:footnotePr`. `word.tsv` gives, per file, one digit per case: 1 when Word kept the test paragraph on its page, 0 when it moved it. Word for Mac 16.115 made the pages.

`cells/` holds 12 generated documents for spacing and margins at table edges (`crates/docrs/tests/layout.rs`, `spacing_and_margins_at_table_edges_match_word`). Each case is a label paragraph `Knn`, a table and what surrounds it, then a label `Znn`. `c1-auto-m15` has cells ending in automatic space after, with and without numbering; `c1-p34-m15` and `c5-ctx-m15` contextual paragraphs before, inside and after tables; `c3-ind-m15` cell margins of type `nil` and `dxa` from a table style's first row, a cell and the table. The `r*` files probe which style counts as Normal (`r1`: a default style named Normal under another id; `r2`: no default style; `r3`: two default styles; `r8`: a default style with another name beside a style named Normal, and contextual paragraphs at the top of later rows), contextual spacing into tables, nested tables and page breaks (`r4`, `r5`), automatic space after in list cells (`r6`) and `nil` margins on every side (`r7`); four of their cases that docrs does not match on main either are left out. `word.tsv` gives, per case, Word's distance from the top of `Knn` to the top of `Znn` (`gap`), each line's page offset and top up to `Znn` when the case crosses a page (`tops`, the top from `Knn` on its page), or the x of each cell line between them (`x`); the test holds docrs to each within 0.35 pt. Word for Mac 16.115 made the lines.

`ligatures/` holds 10 generated documents for `w14:ligatures` (`crates/docrs/tests/layout.rs`, `ligatures_measure_and_break_as_word_s`). Each row is a small label paragraph, then a line of sample words (`office affluent fifty flight ...`). `b-m15-eotf` has 99 `v` rows (Calibri, Calibri Bold, Aptos, Times New Roman, Candara, Constantia and faces without the features, under every ligature value), 30 `k` rows (kerning and letter spacing) and 10 `f` rows (a line just under, between and over the ligated and the plain width), in compatibility mode 15 with `enableOpenTypeFeatures`; `b-m14` and `b-m14-eotf` are the same rows in mode 14 without and with it. The `b2-*` files hold 11 rows each in modes 12 and 15: run languages, and a ligature split across runs that differ in nothing, in colour, in bold or in ligature value. `p43-fit` is a one-line numbered Calibri 10 paragraph (kerning, `standardContextual`, mode 15 with `enableOpenTypeFeatures`) whose right edge falls under the ligated width, at a quarter, half and three quarters between it and the plain width, 0.7 pt under the plain width, and past it; each row also comes plain. `rb-run-boundary` (Calibri 20, mode 15) splits `office` six times into `of` and `fice` runs that differ in nothing, colour, underline, strike, highlight, shading, language, `noProof`, italic, kerning, position, size or an empty character style, with each property also on a whole line. `rf-line-end-fe` (mode 12 with `enableOpenTypeFeatures`, `useFELayout`, an East Asian language) ends a Calibri 24 line in `staff`, `staff zz`, `staff,` or `staff, zz` with the right edge under, between and over the ligated and the plain width. `rg-hang-ligating` has the same settings, with the line ending in `stand,` (no ligature on the line), in `stand,` after `office`, or in `staff,`, and its right edge 0.3 pt past the line's width without the mark. `word.tsv` gives, per row, the words on Word's first line and its width. The test holds docrs to both, within 0.35 pt, with the bundled metrics; a letter-spaced line is compared less its spacing, which docrs adds once more at the line end than Word does. Word for Mac 16.115 made the lines.

`<case>/word.lines.json` is Word's line geometry for the case, and `environment.json` the Word, macOS and font files it was made with (`tools/pdf/check.sh OUT_DIR --fixtures-only --word --update-fixtures`). Word's PDFs themselves are not committed.

`one-page.pdf`, `font-line.pdf` and `image-logo.pdf` are the PDF writer's golden files (`crates/docrs/tests/pdf.rs`, `pdf_fonts.rs` and `pdf_images.rs`): an empty page, a line of Liberation Serif embedded as a subset, and `images/logo.png` with its soft mask.

`images/` holds images from real encoders (`images/PROVENANCE.md`).

`word-links.docx` is the links test document of PR #54 as Word for Mac saved it (Arial 11 pt, 6 pt space after): links to a bookmark in two cases, to a missing bookmark and to `_top`, over three pages. Word's PDF of it (`pr-proof` branch, `pr54/word-links.pdf`) gives the link rectangles `crates/docrs/tests/pdf_links.rs` holds ours to.

`word-links-wrapped.docx` is the Word check of PR #74 (`pr-proof` branch, `pr74/word/`): `links.md` in `templates/v2/numbered-headings.docx`, A4 in Arial. Word for Mac 16.115.2's PDF of it gives the rectangles of a link that wraps from mid-line, a mid-line link on a non-last line and a link on its paragraph's last line, which `pdf_links.rs` holds ours to.
