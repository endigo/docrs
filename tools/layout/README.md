# Layout metrics

`crates/docrs/src/layout` estimates where Word for Mac breaks lines and pages, so a converted document's table of contents can show page numbers without updating fields. Per font face it needs the advance width of each character, the vertical metrics (ascent, descent, line gap) and the pair kerning.

## Font metrics table

`make_font_metrics.py` writes `crates/docrs/src/layout/font_metrics.bin`. It contains:

- **units per em** for each face;
- **hhea ascender, descender and line gap**;
- **average character width**;
- **advance widths** for 390 code points: Basic Latin, Latin-1, Latin Extended-A, general punctuation, and the check marks, crosses, arrows, geometric shapes and ballot boxes of `FALLBACK_SYMBOLS`, which Word draws from another face when a run's font lacks them. Symbol fonts (Symbol, Wingdings 1–3, Webdings) get U+F020–F0FF instead, where bullet characters land. MS Gothic, the font converted ballot boxes are set in, is kept though it is otherwise skipped with the other East Asian fonts, and so are the faces of Word's cascade for those symbols (the macOS emoji font, Cambria Math, Segoe UI Symbol), which only that cascade measures;
- **PANOSE serif style** (serif or sans, when the font gives one), which picks Times New Roman or Arial in that cascade;
- **kerning pairs**, twice: for compatibility mode 15, from the `GPOS` table's `kern` feature (Latin script), else from the font's `kern` table; and from the `kern` table alone, which Word for Mac uses below mode 15 (stored only where the two differ). Both between printable ASCII, the no-break space, the typographic quotes and dashes, and the ellipsis (text faces only).

It contains numbers only. No font file, outline or glyph data is shipped. This follows the maintainer's decision of 2026-10-20: tables measured from the fonts references actually name, Microsoft fonts included, may be shipped; the fonts themselves may not. The table holds 418 faces of 210 families: 439 KB compressed.

Faces are read in Word for Mac's order of precedence:

1. system fonts (`/System/Library/Fonts/Supplemental`, `/System/Library/Fonts`, `/Library/Fonts`);
2. Word's own (`Microsoft Word.app/Contents/Resources/DFonts`);
3. Office cloud fonts already downloaded (`~/Library/Group Containers/UBF8T346G9.Office/FontCache/4/CloudFonts`);
4. any directories given on the command line. Liberation 2.1.5, under the SIL Open Font License, is passed this way, because reference documents made in another office suite name it.

Families Word measures at exactly Cambria's line height are ones it substitutes Cambria for (Liberation Mono, for example); they are left out of the table, so layout substitutes them too.

```
python3 tools/layout/make_font_metrics.py <liberation-fonts-ttf-2.1.5>
```

A machine rarely has every font the committed table was measured from (cloud fonts, Liberation), and a full run drops the faces it lacks. To add code points or faces, extend the committed table instead:

```
python3 tools/layout/make_font_metrics.py --patch <liberation-fonts-ttf-2.1.5>
```

Each committed face whose numbers this machine's copy reproduces exactly gains the new advances; any other keeps its own and records the new ones as unknown (0xFFFE), which layout measures as the face's average width without taking the face to lack them. New faces of Word's symbol cascade are appended. No committed number changes.

Word for Mac uses the system copy when both exist. Its Times New Roman, for example, has a line gap that Word's bundled copy lacks. Where Word's measured line height shows it uses another copy, that copy is taken instead. Symbol is the case in point: Word uses its bundled copy, not Apple's.

## Line heights

Word for Mac's single line height is the font's hhea `ascender + descender + lineGap`, times the font size. This was measured over 40 lines for Arial, Times New Roman, Courier New, Calibri, Cambria, Georgia, Aptos, Verdana, Segoe UI, Consolas, Tahoma and others, and matched to within 0.005 pt.

Word for Windows uses the OS/2 win metrics instead. So for fonts where the two differ (Aptos, Times New Roman), Windows paginates differently.

Some fonts don't follow the hhea rule. Helvetica measures 1.2007 em against an hhea total of 1.0, and several other Apple fonts deviate too. `line_heights.tsv` holds the line height Word was measured to use for every family in the table: one page (up to 14 lines) of 40 pt text per family, read back through AppleScript, about 0.001 em precise. Where that differs from the formula by more than 0.004 em, and no other copy of the font matches, the generator adjusts the face's line gap so the table gives the measured height. A family's measurement is its regular face's and applies to its other faces; a row with a style in its fourth column (`Ebrima` … `Bold`) is that face's own, measured from the baselines of Word's PDF of 40 pt lines. Faces of one family can differ: Ebrima Bold is 1.2758 em against the regular's 1.3577, and Abadi's regular and bold are 1.1591 em while its italics are 1.2813, all four with the same `hhea`.

A font file supplied to lay out or draw a document takes the table's line for its family and style when its units per em, ascender and descender match the table's face: Word lays out with its own copy, so the file's `hhea` gap does not count.

`make_font_metrics.py --patch --family NAME` adds the faces of a family this machine has (a cloud font once Word has downloaded it) to the committed table, and applies the per-style rows to the faces already there.

## Rules measured in Word for Mac

Each rule below was measured with synthetic documents (the measuring scripts are not included). It is implemented in `flow.rs`, `model.rs` or `fonts.rs`; most have a test in `flow.rs` or `tests/layout.rs` (kerning and the unknown-font substitution do not yet).

- **Lines mixing fonts:** the line is as tall as the largest ascent plus line gap, plus the largest descent. For example, Calibri with a Symbol bullet is 1.274 em, where each font alone is at most 1.225.
- **Multiple line spacing** (for example 259/240): each font's extra height, (multiple − 1) × its single height, adds to its own ascent.
- **List labels:** a label counts only its ascent, plus the extra height of the line's text font. The ascent is that of the face drawing the label's first character, which for a character the label's font lacks is the fallback's. A label hidden by its level's `w:vanish` counts nothing; a hidden paragraph mark (a style separator) keeps it.
- **Spaces and tabs:** a space or a tab, one with a leader too, in a larger font does not raise a line holding other text.
- **Computed fields:** a page number or count takes the format of the run holding its code's first character other than a space, or under `\* MERGEFORMAT` its saved result's first run's. A field without a `separate` mark takes its code's run too.
- **Bottom of the page:** a line fits when its single-spaced height fits; the extra from multiple spacing may overflow the bottom margin. The same holds for the last line a keep-with-next chain needs.
- **Widow control:** applies unless a paragraph turns it off. When the setting is absent, Word acts as if it were on. Inside a table row that splits across pages too.
- **Justified text:** each space may shrink by up to 0.2375 of its width for the line to fit (measured between 0.235 and 0.240). Left-aligned text gets no shrink.
- **Table rows:** each row is taller by its top border's width (the table top border, or the inside horizontal one); the last row also by the bottom border.
- **Paragraph mark in cells:** the mark adds nothing to a cell's line beside text, however large.
- **`w:hAnsi` line:** a character of the `w:hAnsi` slot takes that font's line.
- **Contextual spacing in cells:** a cell's last paragraph drops its space after before a paragraph of its style starting the cell to its right; the cell to the right drops its first paragraph's space before. The paragraph to the right need not have contextual spacing. Otherwise a cell's last paragraph keeps its space after, unless it is in the paragraph style named Normal (whether or not it is the default; an unstyled paragraph when no style is the default or named Normal): the end of a cell, of a row or of a table counts as a paragraph in that style, so a contextual paragraph in it drops its space after at the end of any cell, its space before at the top of the first cell of a row after the first, and its space before right after a table. A default paragraph style with another name does not count.
- **Contextual spacing into a table:** the paragraph before a table and the first paragraph of its first cell are neighbours: in the same contextual style the one drops its space after and the other its space before.
- **Automatic spacing in cells:** dropped at a cell's top and bottom, except a list item's automatic space after at a cell's end, which stays.
- **`nil` cell margins:** a `w:tcMar` side of type `nil`, direct or from a table style's conditional formatting, is unset and the table's margin applies; a `nil` `w:tblCellMar` side is 0.
- **Table style order:** a table style with table properties of its own that is based on a style defined later in `styles.xml` inherits nothing from it, and its unset cell margins are 0.
- **Kerning:** where `w:kern` turns it on at the run's size, kerning applies between neighbouring characters in the same face, of a run or of runs with the same formatting; by the `GPOS` pairs in compatibility mode 15, by the `kern` table's below it.
- **Unknown fonts:** a font the font table declares roman, or doesn't list, is laid out in Cambria; any other declared font in Calibri.

## Ground truth

Word for Mac is driven through AppleScript in three ways:

- **Per paragraph:** `information type active end page number` and `vertical position relative to page`, compared with `docrs layout <file> --json`. This is slow, about 15 minutes for 2,500 paragraphs, so it is used on ranges.
- **Start pages:** the document is exported to PDF and each paragraph's start page is found from the page texts (the system PDF renderer).
- **The table of contents:** Word updates the TOC (`update table of contents`), and its page numbers are compared entry by entry with the numbers the converter wrote. This is the accuracy measure.

Accuracy on 84 documents (21 reference templates × 4 inputs, 1,344 TOC entries), measured 2026-10-20:
- 95.8% of entries match Word exactly;
- no entry is more than one page off;
- every document with up to 6 entries matches exactly.

The remaining misses are in the 54-entry demo, where a row or line overflows the page bottom by less than a point after rounding drift.

That run's document list was not kept. `tools/pdf/corpus.tsv` is a manifest of the same shape (21 templates × 4 inputs, hashed) built from files in the repository, whose layout is snapshotted under `tests/fixtures/layout/corpus`; see `tools/pdf/README.md`.

## PDF line fingerprints

`pdf-line-fingerprints.swift` (macOS) prints each line of a PDF's text, its pieces on one baseline joined, as `page`, `top`, `height`, `x`, `width`, `letters` and a fingerprint keyed with a salt file, normalised as `docrs layout --stories --line-fingerprints` does (see `crates/docrs-cli/README.md`), to match Word's PDF of a document with docrs' layout without the text:

```bash
swift tools/layout/pdf-line-fingerprints.swift word.pdf salt.txt > word.jsonl
```
