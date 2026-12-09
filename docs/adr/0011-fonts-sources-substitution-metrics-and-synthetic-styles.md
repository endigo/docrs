# 0011. Fonts: sources, substitution, metrics and synthetic styles

- Status: Accepted
- Date: 2026-12-03

## Context

Layout measures text with font metrics only. Which face measures a run, and the metrics Word actually uses, were measured on Word for Mac 16.115.

Tools under `tools/` generate the bundled font metrics and compare docrs' PDFs with Word's on macOS (not in CI).

## Decision

- Sources in order: fonts embedded in the document, the caller's FontSet (own, alias, PDF fallback), then the bundled metrics table built by `tools/layout/make_font_metrics.py`; else Word's substitute (Cambria for roman or undeclared, Calibri otherwise).
- Name resolution: name, `w:altName`, then the family Word reads it as (Arial/Courier New/Times New Roman before `;`, `,`, `-`); class-picked lists are missing; later list members never tried.
- Single line height is hhea ascender + descender + line gap, gap above the text; East Asian faces drop the gap and add 0.3; Word's own copies' measured lines override files (Helvetica, Times New Roman, Abadi).
- Kerning: in compatibility mode 15 a font's GPOS `kern` feature pairs alone when it has them, else its `kern` table; below mode 15, and with no mode set, the `kern` table alone (probes `rp-lato-m12`, `rp-kern-both`; #183). Pairs kern across runs of the same look; Latin script only.
- Symbol fonts read U+0020-00FF from U+F020-F0FF; fallback symbols follow Word's cascade (emoji font, Times New Roman/Arial by serif, Cambria Math, Segoe UI Symbol); a literal U+00AD draws as hyphen-minus.
- Synthetic bold adds 0.018 em per glyph (0.02 for fallback symbols); script sizes and shifts round to half points, with measured Arial shifts.
- Variable fonts: weight 700/400 and ital/slnt select the instance; opsz stays at default; family names get the STAT optical label.
- Metric aliases (Liberation) are verified equal except U+2010.
- A face is East Asian when its `OS/2` claims a Japanese, Chinese or Korean code page (`ulCodePageRange1` bits 17–21), or it has no `OS/2` and maps Han, kana or Hangul. A colour-bitmap face (`sbix`, `CBDT`) draws a glyph's PNG from its largest strike, as Word for Mac does at every size, over the glyph drawn from a blank TrueType copy of the face that carries the copyable text.
- A script moves by the OS/2 offset, but no further than keeps it within the full size's ascent or descent. Small capitals are measured (9 pt at 11 pt).
- Characters a run sets in its `w:ascii` font take that slot; the rest take `w:hAnsi`, and an `w:hAnsi` character takes that font's line beside another `w:ascii` one. A theme or default font name is read as a direct name, but is a face of its own beside a direct run of the same name.
- MS Gothic is a symbol font for the ballot boxes the converter sets in it and otherwise a Unicode sans face; a declared fallback draws its text when its program is missing.
- `fsType`: a restricted licence yields to editable or preview-and-print bits, as before version 3; bitmap-only and no-subsetting exist from version 2. Names are read Windows English, then Unicode, then Macintosh Roman.
- A variable font is laid out at the selected instance at every size (measured on Inter, Inter Italic and Fraunces, 4–24 pt); Word draws with an optical size but keeps these advances. An embedded obfuscated font is deobfuscated into a copy per call, so a writer reads each part and key once.

### Word-oracle and metrics tooling choices

- Font metrics: record Word's fallback symbols for every text face; keep kerning only among printable ASCII and typographic punctuation (most running text at a tenth of the size); skip UI, emoji and non-Latin script fonts except the families Word's symbol cascade and converted ballot boxes use; the regular face decides a family's line-height deviation; extra directories are searched after Word's own.
- Word is sandboxed: inputs and outputs are staged in its container.
- PDF line extraction takes baselines from the content stream's text matrix (the system renderer gives none): the commonest origin in the lower half of a box, lowest on a tie, since the renderer may merge lines.
- Raster comparison renders at 144 dpi and counts inked pixels (darker than 191/255) whose grey differs by more than 64; image checks compare at one pixel per point over white in sRGB with tolerance 2, profiled and CMYK cases expected to move.
- Measured script shifts are recorded with their sources; `scriptshifts.py` reads only Word's and docrs' PDFs.
- Generated settings parts keep CT_Settings schema order.
- Super- and subscript draw at 2/3 of the font size. Small capitals draw lower case as capitals at 80 % of the size, rounded to a half point, spaces included. A `words` underline marks the words and not the spaces between them. A run asks a variable face for its weight and italic; a static face ignores both.

## Consequences

Layout uses the metrics Word uses, so a PDF drawn with supplied fonts breaks lines as Word does. Unmeasured font classes are warned (#197).

Metrics and comparisons are reproducible from the tools; README files carry usage.

## Code

- `crates/docrs/src/layout/fonts.rs`: `(module)`, `Face`, `EastAsian`, `read`, `EAST_ASIAN_BUILTINS`, `FontFile::read`, `KERN_CODEPOINTS`, `Face::shown_as`, `Face::line_box`, `kerning`, `SCRIPT_SIZE`, `SCRIPT_OFFSETS`, `word_family`, `licence`, `names`, `read_table`, `FontKind`, `METRIC_ALIASES`, `Alias`, `word_measured_copy`, `unicode_symbol_font`, `FALLBACK_SYMBOLS`, `SYNTHETIC_BOLD_SYMBOL_ADVANCE`, `cascade`, `blank_in_symbol_font`, `word_reads_as`, `word_picks_by_class`, `candidates`, `pick`, `FontBook::fallbacks`, `coverage::a_literal_u00ad_stays_its_own_code_in_a_symbol_font`
- `crates/docrs/src/layout/gpos.rs`: `kerning`, `pairs`
- `crates/docrs/src/layout/model/build.rs`: `ARIAL_SHIFTS`, `os2_shift`, `half`, `Builder::font_named`, `measurer_of`, `Builder::char_piece`, `glyph_pen`, `sym_char`, `SYNTHETIC_BOLD_ADVANCE`, `kerned_from`, `tests::WORD`, `tests::HALF_A_POINT_OFF`, `tests::ARIAL`
- `crates/docrs/src/layout/model/look.rs`: `is_ascii_slot`, `Caps::apply`
- `crates/docrs/src/layout/model/mod.rs`: `read_as`, `RunFace`, `build`
- `crates/docrs/src/layout/model/theme.rs`: `FontTable::kind`, `FontTable::resolved`
- `crates/docrs/src/layout/variation.rs`: `(module)`, `Style::of`, `Fvar`, `Fvar::variation`, `optical_label`
- `tools/layout/make_font_metrics.py`: `FALLBACK_SYMBOLS`, `KERN_CODEPOINTS`, `BALLOT_BOX_FAMILIES`, `CASCADE_FAMILIES`, `SKIP_PREFIXES`, `SKIP_FAMILIES`
- `tools/pdf/check.sh`, `pdflines.swift` (`baselines`), `rasterdiff.swift`, `image_check.swift`, `scriptshifts.py`, `make_stories_reference.py`
- `tools/pdf/checks/test_linecompare.py`
