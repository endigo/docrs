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
- Kerning: GPOS `kern` alone when present, else `kern`; across same-format runs; Latin script.
- Symbol fonts read U+0020-00FF from U+F020-F0FF; fallback symbols follow Word's cascade (emoji font, Times New Roman/Arial by serif, Cambria Math, Segoe UI Symbol); a literal U+00AD draws as hyphen-minus.
- Synthetic bold adds 0.018 em per glyph (0.02 for fallback symbols); script sizes and shifts round to half points, with measured Arial shifts.
- Variable fonts: weight 700/400 and ital/slnt select the instance; opsz stays at default; family names get the STAT optical label.
- Metric aliases (Liberation) are verified equal except U+2010.

### Word-oracle and metrics tooling choices

- Font metrics: record Word's fallback symbols for every text face; keep kerning only among printable ASCII and typographic punctuation (most running text at a tenth of the size); skip UI, emoji and non-Latin script fonts except the families Word's symbol cascade and converted ballot boxes use; the regular face decides a family's line-height deviation; extra directories are searched after Word's own.
- Word is sandboxed: inputs and outputs are staged in its container.
- PDF line extraction takes baselines from the content stream's text matrix (the system renderer gives none): the commonest origin in the lower half of a box, lowest on a tie, since the renderer may merge lines.
- Raster comparison renders at 144 dpi and counts inked pixels (darker than 191/255) whose grey differs by more than 64; image checks compare at one pixel per point over white in sRGB with tolerance 2, profiled and CMYK cases expected to move.
- Measured script shifts are recorded with their sources; `scriptshifts.py` reads only Word's and docrs' PDFs.
- Generated settings parts keep CT_Settings schema order.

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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/fonts.rs`

```
//! Font metrics for layout: advance widths and Word for Mac's single line
//! height (hhea ascender + descender + line gap) per face.
//!
//! Three sources, best first: fonts embedded in the document
//! (`word/fonts/*.odttf`, read with [`Face::parse`]), the caller's
//! [`FontSet`], and the bundled table `font_metrics.bin` measured from the
//! fonts Word for Mac uses (`tools/layout/make_font_metrics.py`; numbers
//! only, no glyph data). A family found in none of them falls back to a
//! face of the same kind (serif, sans, monospace) and is reported.
```

```
/// A symbol font: characters U+0020-00FF are read from U+F020-F0FF.
```

```
/// Its PANOSE serif style is a serif one (`false`: a sans one), which
/// picks Word's face for a [`fallback_symbol`] it lacks.
```

```
/// Its glyphs are colour bitmaps (`sbix`, `CBDT`), which a PDF font
/// program does not draw.
```

```
/// The ascender plus the gap `hhea` itself gives; `line_gap` may be
/// Word's instead.
```

```
/// `top` of a line `thickness` thick, in font units, as `post` and
/// `OS/2` give them; `None` for a missing or empty line, one thicker
/// than [`MAX_STROKE`], or one whose top is outside `tops` (ems). The
/// default instance's values: `MVAR` deltas are not applied.
```

```
/// A taller one: its `OS/2` claims a Japanese, Chinese or Korean code
/// page, or it has no `OS/2` and maps Han, kana or Hangul (measured).
```

```
// Bits 17-21 of `ulCodePageRange1`.
```

```
// U+4E00, U+3042 and U+AC00 stand for the three scripts.
```

```
/// The bundled table's families whose fonts claim an East Asian code page,
/// which the table does not record.
```

```
/// The font file. An embedded font is read from its part through `txn`,
/// which must be over the document the face was laid out from. A keyed
/// font is deobfuscated into a copy of the part on every call, so a
/// writer reads each (part, key) once.
```

```
/// Code points kerning is kept between (printable ASCII and the
/// typographic quotes and dashes; as `tools/layout/make_font_metrics.py`).
```

```
/// The character whose glyph shows `ch`: a hyphen-minus for a literal
/// U+00AD, which Word for Mac draws as one (measured), but in a symbol
/// font, and for a no-break hyphen the face lacks. Word's own symbol
/// font files map Unicode too, so they are known by their names.
```

```
/// The height and ascent a run's line takes, in ems. For an East Asian
/// font, Word for Mac drops the line gap and adds 0.3 of the remaining
/// height, half above and half below.
```

```
/// Pair kerning between `KERN_CODEPOINTS`: the `GPOS` table's `kern`
/// feature, else the classic `kern` table. Word for Mac 16.115 takes `GPOS`
/// alone where it has the feature: Aptos's pairs its `kern` table lacks
/// (`g3b-k1`), none of Palatino Linotype's `kern`-only ones
/// (`rv179-k-palatino`).
```

```
/// The script size of Arial, Times New Roman, Georgia and Courier New
/// (1331/2048 em), for a face whose OS/2 table gives none.
```

```
/// Arial's superscript and subscript offsets, for a face without its own and
/// the bundled metrics.
```

```
/// The family Word for Mac lists a variable font under, when it is not the
/// family: the family and the default optical size's label.
```

```
/// OS/2 `fsType` as (embeddable, subsettable). Restricted licence (bit 1)
/// yields to editable or preview and print (bits 2, 3), as versions before
/// 3 allow; bitmap only (bit 9) and no subsetting (bit 8) exist from
/// version 2.
```

```
/// Names `ids` from a name table: Windows English, else Unicode, else
/// Macintosh Roman.
```

```
// The table's gap for the one-em Helvetica is Word's measured one,
// which `hhea` does not give. Other one-em faces' (Consolas, say)
// are `hhea`'s own.
```

```
// The table has no OS/2 script metrics; every measured Microsoft font's
// size is this.
```

```
/// How Word for Mac substitutes a font it does not have (measured): a font
/// the font table declares roman, or does not declare at all, is laid out
/// in Cambria; any other declared font in Calibri.
```

```
/// Families whose advances equal those of Word's font over every code point
/// both map but U+2010 (`metric_aliases_match_words_fonts`).
```

```
/// The code points where a metric alias's advance differs from Word's
/// font: Word's Arial and Times New Roman draw U+2010 HYPHEN wider than
/// their hyphen-minus; the Liberation fonts do not.
```

```
/// The bundled face whose line Word for Mac takes for a font file of its
/// family, style, units per em, ascender and descender: Word lays out with
/// its own copy, whose line it was measured at (Helvetica's one-em file
/// measures 1.2007 em; Word's own Times New Roman lacks the system copy's
/// gap; Abadi's 0.148 em gap is not taken). See tools/layout/README.md.
```

```
/// MS Gothic: a [`symbol_font`] for the ballot boxes the converter sets in
/// it, but a Unicode font, so its other text is drawn as any family's is.
```

```
/// The symbols a run's font may lack that Word draws from another face of
/// its cascade, which every face of the bundled table records.
```

```
/// The advance, in ems, Word for Mac adds to a fallback symbol of a bold
/// run drawn from another face (measured, 12 pt, its cascade's faces).
```

```
/// Word for Mac's cascade for a [`fallback_symbol`] the run's font lacks
/// (measured, Word 16.115): the emoji font, Times New Roman under a serif
/// font or Arial under a sans one, Cambria Math, then Segoe UI Symbol. The
/// first that has the symbol draws it.
```

```
/// Whether `ch` has no ink. U+1680, white space to Unicode, has.
```

```
/// Names Word resolves to another font.
```

```
/// The family Word draws a name no font is called as, when not the name
/// itself (Word for Mac 16): Arial, Courier New or Times New Roman before
/// `;`, `,` or `-` (a list, a PDF or PostScript name) is that family, and a
/// PDF converter's `*` name takes `kind`'s substitute.
```

```
/// Any other list: Word draws a font it picks by the font's class, which
/// differs between machines, so it is missing and drawn in `kind`'s
/// substitute.
```

```
/// The families that draw text set in `name`, in the order Word for Mac
/// tries them (measured, 16.115): `name` itself (supplied or aliased), the
/// font table's `alt` name (`w:altName`), then the family Word reads
/// `name` as, or for a list Word picks by class `kind`'s substitute.
/// Later members of a list are never tried. The first family Word has
/// ends the list: it is drawn in that family, supplied or not.
```

```
/// The slot to draw `wanted` from: it, else the nearest style the family
/// has (Word synthesizes the rest).
```

```
/// For a PDF, the declared fallbacks, `kind`'s first; none for a
/// symbol font.
```

```
/// Word's own symbol font files map Unicode too, so they are not marked
/// as symbol fonts by their tables.
```

```
/// Pair kerning between `KERN_CODEPOINTS`, in font units, sorted:
/// compatibility mode 15's, then the `kern` table's alone (the same
/// list when the face has no `GPOS` `kern` feature).
```

```
/// The pairs Word for Mac 16.115 kerns by: in compatibility mode 15, the
/// `GPOS` `kern` feature where the font has one, else its `kern` table;
/// below mode 15 the `kern` table alone (`rp-lato-m12`, `rp-kern-both`).
```

```
/// Pair kerning between `KERN_CODEPOINTS`, as [`Kerning`] orders it. In
/// mode 15 Word for Mac 16.115 takes `GPOS` alone where it has the feature:
/// Aptos's pairs its `kern` table lacks (`g3b-k1`), none of Palatino
/// Linotype's `kern`-only ones (`rv179-k-palatino`).
```

```
/// A bundled face's `kern`-table pair count saying its pairs are its mode
/// 15 ones.
```

`crates/docrs/src/layout/gpos.rs`

```
/// The `kern` feature's non-zero adjustments between pairs of `glyphs`
/// (sorted), in font units, lookups adding up; `None` when the table has
/// no `kern` feature for Latin text. Every feature and lookup index,
/// subtable and glyph looked up is charged to `budget`.
```

```
/// A subtable's adjustments, for pairs no earlier subtable of its lookup
/// gave one (format 1 only for the pairs it lists, format 2 for every pair
/// whose first glyph it covers).
```

`crates/docrs/src/layout/model/build.rs`

```
/// Word for Mac 16.115.2's superscript rise and subscript drop in Arial,
/// every half point from 8 to 26, which no rule from its metrics gives.
```

```
// Word for Mac moves a script by the OS/2 offset, but no further than
// keeps it within the full size's ascent or descent (measured to 0.5 pt).
```

```
/// Word for Mac rounds script sizes and shifts to the nearest half point
/// (halves up).
```

```
/// A name no font has, supplied or aliased, is read as Word for Mac
/// reads it, a theme font's too (measured): as the font table's
/// `w:altName` when a font has that, else as another family
/// ([`word_reads_as`]).
```

```
// A character of the `w:hAnsi` slot takes that font's line beside
// another `w:ascii` one (measured).
```

```
/// The piece of `ch` in `pen`'s look, else, when its face lacks the
/// glyph, in the first face that has one: another face of its family,
/// then Word's cascade for a fallback symbol, then a declared fallback.
/// That face measures it and its ascent and descent join the line. So does a declared fallback for MS
/// Gothic's text without its program; its symbols and spaces keep the
/// bundled measures.
```

```
// MS Gothic is a sans face; the painter asks the same.
```

```
// Word's cascade comes before a declared fallback.
```

```
/// `w:sym`'s character: `w:char`, in hex (U+F020-F0FF for a symbol font).
```

```
/// The advance Word for Mac adds to each glyph of a bold run set in a face
/// that is not bold, in ems (measured, 11 pt Liberation Serif).
```

```
/// The character a run's first one kerns with: the paragraph's last piece,
/// when it is a character of the same look and no field layout computes
/// starts or ends between them (its value replaces the text). Word for Mac
/// 16.115 kerns across runs of the same formatting (`g3b-k1`, runs of one
/// character).
```

```
/// Word for Mac 16.115.2's baselines, from its PDFs (0.24 pt grid), with
/// each font's metrics as `Face::with_script_metrics` takes them.
```

```
/// The measurements the rule misses, each by half a point.
```

```
/// Word for Mac's Arial PDF, `size:rise/drop`, whatever the paragraph
/// mark's font.
```

`crates/docrs/src/layout/model/look.rs`

```
/// Characters a run sets in its `w:ascii` font; the rest take `w:hAnsi`.
```

```
/// The character drawn for `ch` in a run of `size` points, and its size
/// (Word for Mac, measured: 9 pt small capitals at 11 pt).
```

`crates/docrs/src/layout/model/mod.rs`

```
/// What the text of a PDF or of `layout --lines` reads for a drawn `ch`: a
/// literal U+00AD is a hyphen-minus, as in Word for Mac's PDFs.
```

```
/// Named by the theme or the default: read as a direct name is, but a
/// face of its own beside a direct run of the same name.
```

```
// The Aptos such a package gets is a sans face, listed or not.
```

`crates/docrs/src/layout/model/theme.rs`

```
/// Not in the font table: Word substitutes as for a roman font.
```

```
/// The family a run read as `family` is drawn under with no fonts
/// supplied: a list Word picks by class takes the substitute.
```

`crates/docrs/src/layout/variation.rs`

```
//! Variable fonts: the `fvar` axes and named instances, and the one rule
//! that turns a run's weight and italic into axis values: layout measures
//! and the PDF writer embeds the same instance.
```

```
/// A run's style: bold is weight 700, else 400.
```

```
/// A font's `fvar`, without the axes whose range does not hold their default.
```

```
/// The instance `style` selects: `wght` set to the weight, and `ital`
/// (else `slnt`) to its italic end when the style is italic; every other
/// axis, `opsz` included, at its default. Word for Mac lays out at this
/// instance at every size (measured on Inter, Inter Italic and Fraunces,
/// 4–24 pt); it draws with an optical size but keeps these advances.
```

```
/// The name id of the `STAT` label Word for Mac appends to a variable
/// font's family: that of the default `opsz`, unless it is elidable
/// (measured: "Fraunces 9pt", "Literata 12pt", but "Inter").
```

```
// Formats 1 to 3 hold the value (format 2: its nominal value) at 8.
```

```
/// `STAT` axis value flag: the label is left out of a full name.
```

`tools/layout/make_font_metrics.py`

```
# Symbols a run's font may lack that Word draws from the next face of its
# cascade (layout/fonts.rs, FALLBACK_SYMBOLS); every text face records them.
```

```
# Kerning is kept between these (printable ASCII and the typographic
# quotes and dashes): nearly all of running text, at a tenth of the size.
```

```
# Converted ballot boxes are set in it, so it is kept despite SKIP_FAMILIES.
```

```
# Word for Mac draws a fallback symbol from these when the run's font and
# the faces before them lack it; they are kept despite the skips, and only
# that cascade measures them.
```

```
# System fonts that are user-interface, emoji or non-Latin script fonts;
# their Latin glyphs are not what a document using them is about.
```

```
# CJK, Indic, Thai and other script fonts: documents name them for that
# script, not for Latin text.
```

```
# The family's regular face decides whether its line height deviates.
```

```
# Extra directories (e.g. Liberation, a common leftover of another office suite)
# are searched after Word's own.
```

`tools/pdf/check.sh`

```
# Word is sandboxed: it reads and writes files in its own container.
```

`tools/pdf/checks/test_linecompare.py`

```
# us-letter.showcase-md page 3: two cells of one row, "tables" in Consolas 10 and
# "done" in Cambria 12, read as one line. The system PDF renderer reports the lower
# baseline for ours and the upper for Word's.
```

`tools/pdf/image_check.swift`

```
// Compares each image test PDF, rendered by the system PDF renderer at one pixel per point,
// with its source image decoded by the system image decoder, both over white in sRGB.
//
//   DOCRS_IMAGE_CASES=DIR cargo test -p docrs --test pdf_images
//   swift tools/pdf/image_check.swift DIR [TOLERANCE]
//
// Prints one line per case: the largest channel difference, the mean, and
// the share of pixels differing by more than TOLERANCE (default 2). Exits 1
// when a case other than a profiled or CMYK one, whose colours are
// expected to move, has such pixels.
```

`tools/pdf/make_stories_reference.py`

```
# CT_Settings puts evenAndOddHeaders after defaultTabStop and before
# characterSpacingControl.
```

`tools/pdf/pdflines.swift`

```
// Each page's text lines as JSON, in points from the top-left (tools/pdf/README.md).
// Baselines come from the content stream's text matrix, since the system PDF renderer gives none.
```

```
/// The line's baseline: the commonest text origin in the lower half of its
/// box, the lowest on a tie. Also every distinct origin in the box, since
/// The system PDF renderer can merge several lines into one.
```

`tools/pdf/rasterdiff.swift`

```
// Usage: rasterdiff OURS.pdf WORD.pdf [DIFF_PREFIX] (tools/pdf/README.md).
// Renders each page of both PDFs at 144 dpi with the system PDF renderer and prints, per
// page, the share of inked pixels (darker than 191 of 255 in either render)
// whose grey levels differ by more than 64 of 255. A different page count
// or page size is reported and exits 1. With DIFF_PREFIX, writes
// DIFF_PREFIX-N.png: ours in red, Word's in blue, both in black.
```

`tools/pdf/scriptshifts.py`

```
# Font: (hhea ascender, descender and line gap, OS/2 script size, superscript and
# subscript offsets, in 2048 units), {size: (Word's rise, Word's drop)}. Word for Mac
# 16.115.2's baselines, on its PDFs' 0.24 pt grid, from #52 round 2, #53's script-size
# PDF and the corpus.
```

```
# A reader for the PDFs Word and docrs write; not a general one.
```
