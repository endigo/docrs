# 0021. PDF fonts and character drawing chain

- Status: Accepted
- Date: 2026-12-03

## Context

Each character must be drawn in the face that measured it, extract as written, and never be silently dropped.

## Decision

- The chain is decided once for the check and the painter: measuring face with an embeddable program, then the next face of the chain, the built-in symbol font, a font referenced by name (`allow_unembedded`), else refusal (`pdf_glyph_missing`, `pdf_font_program_missing`).
- Every character pagination may write (field values, note marks over 1,000 numbers) is decided up front; spaces need no program.
- Embedded faces become Type0/Identity-H subsets with a ToUnicode CMap (UTF-16BE, 100-entry blocks, 512-byte strings); TrueType CIDs per (glyph, text); subset tags from a hash; all embedded fonts symbolic.
- The built-in Type 3 font draws the converter's bullets, task boxes and fallback symbols from Word's font outlines; glyphs are filled (d1), never stroked; 255 codes per font.
- Unembedded fonts are WinAnsi TrueType with the measuring face's widths.
- Symbol and Wingdings codes map to Unicode by tables checked against Word's fonts; text carries what Word's PDFs carry.

## Consequences

No silent glyph loss; text extracts as written. CFF extraction and variable descriptors are #217 and #218.

## Code

- `crates/docrs/src/layout/symbols.rs`: `meaning`, `word_pdf_text`, `SYMBOL`, `WINGDINGS`
- `crates/docrs/src/pdf/chain.rs`: `(module)`, `Chain::count_line_boxes`, `Chain::count_empty_line`, `Chain::decide_fields`, `Chain::count_mark`, `decide`, `Chain::symbol`, `symbol`, `shape`, `own_shape`, `MARK_RUN`, `mark_runs`, `each_drawn_para`, `Glyph`
- `crates/docrs/src/pdf/font/face.rs`: `FaceInfo::instance_name`, `postscript`, `cid_keyed`
- `crates/docrs/src/pdf/font/mod.rs`: `face`, `FontResources`, `FontResources::add_face`, `FontResources::named`, `write`, `Resource::tag`, `FIXED_PITCH`
- `crates/docrs/src/pdf/font/program.rs`: `embed`, `CHECKSUM_MAGIC`
- `crates/docrs/src/pdf/font/shapes.rs`: `(module)`, `SIDE_BEARING`, `Shape::of`, `Shape::outline`, `Shape::fit`, `Shape::bold_ink`, `Shape::offsets`, `Shape::procedure`, `gothic`, `outline_line`, `Shapes`, `tests::glyphs_only_fill_so_they_take_their_text_s_colour`
- `crates/docrs/src/pdf/font/to_unicode.rs`: `BLOCK`, `cmap`, `utf16`
- `crates/docrs/src/pdf/font/unembedded.rs`: `(module)`, `Unembedded::base_font`, `Unembedded::descriptor`
- `crates/docrs/src/pdf/mod.rs`: `add_one_of`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`.github/dependabot.yml`

```
# the font-reading crate moves only with the font-subsetting crate: the PDF embeds with the font-reading crate that
# the font-subsetting crate depends on, and Cargo.lock may hold only one
# (crates/docrs/tests/layout.rs, one_skrifa_measures_and_embeds). Patch
# releases stay automatic; move the minor version by hand when the font-subsetting crate
# does.
```

`Cargo.toml`

```
# Layout measures variable fonts with it; the font-subsetting crate embeds with the same
# version, so exactly one font-reading crate may be in Cargo.lock (tests/layout.rs).
```

`crates/docrs/src/layout/symbols.rs`

```
/// The character `ch`, set in `family`, stands for: Symbol and Wingdings
/// codes (U+0020-00FF, or U+F020-F0FF) through their tables, any other
/// character as itself; `None` for a code of another symbol font, a
/// private-use code of a text font, or a table without an entry.
```

```
/// The character Word for Mac's PDFs carry for `ch` drawn in `family`: a
/// symbol-encoded font's code as its low byte, but Symbol's bullet as `•`
/// (probe `lb02`).
```

```
/// Symbol's codes U+0020-00FF, from the Adobe Glyph List names of Word's
/// Symbol font, with its private-use extenders as their Unicode pieces.
```

```
/// Wingdings codes U+0020-00FF (Unicode L2/11-052), checked against the
/// glyph names of Word's Wingdings font; 0: no Unicode character.
```

`crates/docrs/src/pdf/chain.rs`

```
//! How each character is drawn, decided once for the check before painting
//! and the painter alike: in the face that measured it when that face has
//! the glyph in a program the PDF may embed; else in the next face of the
//! chain, the built-in symbol font, a font referenced by name
//! (`allow_unembedded`), or not at all (a refusal naming what is missing).
```

```
/// Every face layout measured, as an empty line takes its height too.
```

```
/// An empty paragraph is as tall as its mark's face, which draws no
/// character to report a substitute by.
```

```
/// Decides every character `para`'s live fields can show, in the face
/// the layout writes it in, since pagination writes their values. Only
/// painting counts what they show.
```

```
/// Decides every character a mark of `note`'s kind can show, since
/// pagination numbers the marks; counts those of the mark layout
/// measures.
```

```
// A substitute is not a symbol font; the run's code stays its own.
```

```
// A space inks nothing, so it needs no program.
```

```
/// A character of a symbol font drawn without its program, a bullet in
/// Courier New the converter writes, or a space with no font: the
/// built-in font draws the converter's own shapes; another symbol is
/// drawn as what it stands for by a declared fallback, else as a box
/// (`pdf_symbol_substituted`).
/// MS Gothic's other text takes a declared fallback, else nothing here.
```

```
// Word sets the space in the family's own width.
```

```
// Layout gives the body's characters such a face; this is for
// what it does not measure one by one, as a tab's leader.
```

```
// A fallback symbol is measured in the face of Word's cascade.
```

```
/// The converter's own shape for `drawn` set in `run`'s family, which the
/// built-in font draws: a list bullet in Symbol or Wingdings, or a label's
/// `o` or ◦ in Courier New, a fallback symbol in MS Gothic, and a space in
/// MS Gothic or a family with no font.
```

```
/// Consecutive numbers that show every character a longer run of a note
/// format shows (roman numerals reach `m` at 1000).
```

```
/// Each section's numbering with every number its marks can run from, once
/// per format: its own start and, unless it restarts each section, the
/// number the section before ran from, which carries over (onto its first
/// page, for one that restarts each page).
```

```
/// Every paragraph a PDF draws: the body, the headers and footers some
/// page shows with their text boxes, and the notes the body references with
/// their separators, with whether it is surely drawn: a header or footer
/// only the first page is sure to show, a continuation separator never.
```

```
/// Drawn wherever the paragraph is: not a tab's leader nor a soft
/// hyphen's hyphen, which only some line breaks draw.
```

`crates/docrs/src/pdf/font/face.rs`

```
/// Adobe Technical Note #5902: a named instance's own name, else the
/// family prefix (letters and digits) with the instance's subfamily
/// after a hyphen, else with each axis value after an underscore.
```

```
/// A PostScript name: printable ASCII without delimiters, at most 63 bytes.
```

```
/// A CFF table whose Top DICT has a `ROS` operator (12 30): its charset
/// maps glyph ids to CIDs that need not equal them.
```

`crates/docrs/src/pdf/font/mod.rs`

```
//! Fonts: each face a document draws with becomes a `Type0` font with
//! `Identity-H`, holding a subset of the glyphs it drew and a `ToUnicode`
//! CMap so the text extracts as it was written. The built-in symbol font
//! is a `Type3` font, and a face drawn without its program a simple
//! `TrueType` font referenced by name.
```

```
/// Each file's own allocation (held by `files`, so its address stays
/// its own), by address and length.
```

```
/// Face `index` of a font file at the instance `style` selects (`None`:
/// the default instance), as layout measured it. The face
/// must read as layout reads fonts (`font_malformed`,
/// `font_cmap_invalid`, `font_too_large`, …), and its licence must allow
/// embedding (`pdf_font_embedding_restricted`). A file is read once. The
/// first allocation of each content is kept and recognised by address;
/// another copy is hashed on every call, so the painter should pass the
/// `FontSet`'s own `Arc`.
```

```
/// The CID that draws glyph `glyph` of `face` and extracts as `text`.
/// A TrueType face gives each (glyph, text) pair its own CID, so a space
/// and a no-break space sharing a glyph extract apart. A CFF face's CID
/// is its glyph id in the embedded program, so a glyph drawn for two
/// texts extracts as the first.
```

```
/// The index of `family` in a style, referenced by name and measured
/// by `face` ([`PdfFont::Named`]); `program` (the face's file and
/// index) gives its descriptor, else one estimated from `face`.
```

```
// ISO 32000-1 9.7.6.1: a Type0 font over a CIDFontType0 font is
// named after it and its CMap.
```

```
/// Six capitals from a hash of the face, its instance and its glyphs,
/// so different subsets of one font get different names (ISO 32000-1 9.6.4).
```

```
/// Font descriptor flags (ISO 32000-1 Table 123). Every embedded font is
/// symbolic: its glyphs are reached by CID, not a standard encoding.
```

`crates/docrs/src/pdf/font/program.rs`

```
/// The subset of `remapper`'s glyphs (and the glyphs they are built from)
/// at `variation`. A face that forbids subsetting keeps every glyph at its
/// own id, and is embedded as it is when no instance has to be made.
```

```
/// OpenType `head.checkSumAdjustment`: this minus the whole file's checksum.
```

`crates/docrs/src/pdf/font/shapes.rs`

```
//! The built-in symbol font: a Type 3 font with the shapes of the
//! converter's bullets and ballot boxes and of the symbols a run's font may
//! lack, placed and sized as Word's fonts draw them, and a box for any
//! other symbol nothing else draws.
```

```
/// The least ink-free margin a fitted fallback symbol keeps on each side,
/// in thousandths of an em.
```

```
/// The converter's shape for `meaning`: its list bullets (Symbol's •,
/// Wingdings' ▪, Courier New's o and ◦) and its task-list boxes.
```

```
/// The glyph's bounding box and outline in thousandths of an em, from
/// the glyphs of Word for Mac's fonts: Symbol U+F0B7, Wingdings U+F0A7,
/// Courier New `o` and U+25E6, MS Gothic U+2610-2612.
```

```
/// The scale and shift that fit a fallback symbol's shape to its
/// advance: none at MS Gothic's own; else centred, and shrunk to keep
/// [`SIDE_BEARING`] on each side.
```

```
/// The ink a bold fallback symbol adds across and up, in thousandths of
/// an em: Word for Mac's extra advance.
```

```
/// Where the shape is filled: once, or, emboldened, around a circle of
/// half [`Shape::bold_ink`] moved right by as much, so the ink widens
/// into the extra advance.
```

```
/// The glyph procedure: `d1`, then at each of its [`Shape::offsets`]
/// its closed paths filled even-odd and the outlines of its lines filled
/// nonzero. A `d1` glyph takes the colour of its text (ISO 32000-1,
/// 9.6.5); a stroke here would take the stroking colour in some viewers,
/// and text rendering modes do not apply to it (9.3.6), so a bold one is
/// filled again, not stroked.
```

```
/// MS Gothic's glyph of fallback symbol `ch`, from its bounding box and
/// stroke widths (Word for Mac's copy).
```

```
/// The outline of the polyline through `points`, `half` to each side: a
/// rectangle per segment and a disc per join, all counterclockwise, so a
/// nonzero fill covers their union.
```

```
/// The codes drawn with the built-in fonts: each shape and the text it
/// extracts as gets one, from 1, and every 255 codes start a font of their
/// own.
```

```
/// Viewers differ on the colour a stroke takes in a `d1` glyph.
```

`crates/docrs/src/pdf/font/to_unicode.rs`

```
/// ISO 32000-1 9.10.3 caps a `beginbfchar` block at 100 entries.
```

```
/// Entries in code order, each code `bytes` long (1 or 2); empty texts
/// are left out. Text is UTF-16BE, so a supplementary character is a
/// surrogate pair and a cluster maps to all of its characters.
```

```
/// `text` in UTF-16BE, cut after the last whole character that fits a
/// CMap destination string (512 bytes, Adobe Technical Note #5014).
```

`crates/docrs/src/pdf/font/unembedded.rs`

```
//! Fonts referenced by name and not embedded (`allow_unembedded`): simple
//! TrueType fonts in `WinAnsiEncoding` whose `/Widths` are the measuring
//! face's advances, so a viewer that has the font draws each glyph where
//! layout placed it, and one that lacks it substitutes.
```

```
/// ISO 32000-1 9.6.3: a TrueType font's name with its spaces removed,
/// then a comma and its style.
```

```
/// The face's own descriptor values, else estimates from its metrics.
```

`crates/docrs/src/pdf/mod.rs`

```
/// Characters some of which pagination draws, as a page field's digits or
/// a note's mark: surely drawn only when one face draws them all.
```

`crates/docrs/tests/layout.rs`

```
/// Layout measures variable fonts with the font-reading crate and the PDF writer embeds
/// them with the font-subsetting crate's: the advances agree only while both link the same
/// copy.
```
