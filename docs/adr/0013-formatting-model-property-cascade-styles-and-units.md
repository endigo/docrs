# 0013. Formatting model: property cascade, styles and units

- Status: Accepted
- Date: 2026-12-03

## Context

Layout and preflight need one resolved formatting for each paragraph, run and cell.

## Decision

- Cascade: document defaults, table style, paragraph style chain, numbering level, direct; runs through the character style; toggles XOR across levels, direct is absolute; a style resets a toggle it sets (MS-OI29500 §2.1.258).
- Defaults without pPrDefault/rPrDefault are Word for Mac's (minor theme font, Aptos without one, 12 pt, kerned); undefined styles still lay out; built-in headings get outline levels.
- Table styles: conditional formats in Word's order (column bands over row bands), tblLook attributes override the bitmask and missing attributes read on, default 04A0; Word 2007's Normal exception unless the setting says otherwise; later bases ignored without clrSchemeMapping.
- Indents: character units from Normal's size; `w:start`/`w:end` over left/right; numbering indents between style and direct.
- Node ids are local to a part; loose bookmarks go to the next paragraph of the same story; DrawingML units (percent ×1000, polygon 21,600, rotation 60,000); z-index shifted to unsigned.

## Consequences

One resolved model serves layout and preflight, so both agree.

## Code

- `crates/docrs/src/layout/mod.rs`: `bookmarks_are_keyed_by_story_and_node`
- `crates/docrs/src/layout/model/build.rs`: `DEFAULT_SIZE`, `Builder::loose_bookmarks`, `Builder::vml`
- `crates/docrs/src/layout/model/cascade.rs`: `Part`, `DEFAULT_LOOK`, `TableLook::read`, `Position`, `TableLook::parts`
- `crates/docrs/src/layout/model/formatting.rs`: `(module)`, `Formatting`, `paragraph`, `para_props`, `Formatting::normal_gives_way`, `Formatting::char_unit`, `table`
- `crates/docrs/src/layout/model/mod.rs`: `build`, `StoryId`, `TabStop`, `hash`
- `crates/docrs/src/layout/model/notes.rs`: `note_blocks`
- `crates/docrs/src/layout/model/object.rs`: `WATERMARK_PREFIXES`, `PERCENT_UNIT`, `POLYGON_UNIT`, `ROTATION_UNIT`, `vml_placement`
- `crates/docrs/src/layout/model/props.rs`: `RPr::layer`, `indent`, `read_ppr`
- `crates/docrs/src/layout/model/styles.rs`: `TableStyle`, `read`, `Styles::word_paragraph_defaults`, `Styles::word_run_defaults`, `Styles::chain`, `table_style`, `table_look`, `style_ppr`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/mod.rs`

```
// Node ids are per part: a header paragraph can share one with a
// body paragraph.
```

`crates/docrs/src/layout/model/build.rs`

```
/// A run's size when nothing sets one.
```

```
/// Bookmarks outside a paragraph, at `node` or deleted inside it: they
/// go to the next paragraph's start.
```

```
/// A VML shape (`w:pict`, `w:object`) in the line or placed as an
/// anchored drawing; a horizontal rule takes no width.
```

`crates/docrs/src/layout/model/cascade.rs`

```
/// Conditional formats in the order Word applies them: horizontal then
/// vertical bands (Word for Mac 16.115 shows column bands over row bands),
/// first and last column, first and last row, then the corners.
```

```
/// A table without `w:tblLook` shows what Word's new tables do (`04A0`).
```

```
/// The attributes, else the `w:val` bitmask. Word for Mac 16.115 reads
/// no bitmask once any attribute is there, and takes a missing one as on.
```

```
/// The table's leading `w:tblHeader` rows: Word gives each of them the
/// first row's look, so with two or more the first row spans them...
```

```
/// ...when they are grouped (`differentiateMultirowTableHeaders`);
/// otherwise each is its own first row, edges included (Word for Mac
/// 16.115, `compat-word2007` corpus).
```

```
/// The formats that reach the cell at `at`, each with the cells it
/// covers; bands skip a shown first and last row or column. The first
/// row is every leading header row, and at least row 0.
```

`crates/docrs/src/layout/model/formatting.rs`

```
//! Effective paragraph, run and table formatting, resolved once for layout
//! and the PDF preflight alike.
```

```
/// `overrideTableStyleFontSizeAndJustification`: the standard's style
/// order in tables, without Word 2007's exception for Normal.
```

```
/// The leading header rows form one first row, as
/// `differentiateMultirowTableHeaders` says; else each is a first row of
/// its own. Without the setting Word for Mac 16.115 groups them in mode
/// 15, not in mode 12.
```

```
// Word for Mac lays out a paragraph whose style is not defined in the
// default one (`rb2-P20`, `hv20`).
```

```
// Numbering's indents sit between the style and direct formatting.
```

```
/// Word 2007's exception: an 11 or 12 point size, or left alignment,
/// that the paragraph has from the default paragraph style gives way to
/// the table style's.
```

```
/// The points in an indent's character: the default paragraph style's
/// font size (`g3a-i05`).
```

```
// Word for Mac lays out a table whose style is not defined in the
// default one (`hv23`).
```

`crates/docrs/src/layout/model/mod.rs`

```
//! The document as layout sees it: paragraphs with resolved formatting and
//! measured text, tables with their grids, and the page geometry.
//!
//! Formatting is resolved as Word does: document defaults, then the table
//! style (in tables), the paragraph style chain, the numbering level's
//! paragraph properties and direct formatting; run properties likewise
//! through the character style. Within one style chain the nearest value
//! wins; the toggle properties (bold, italic, caps, small caps, strike,
//! hidden) XOR across the document defaults and the table, paragraph and
//! character styles, and direct formatting is absolute.
```

```
/// Node ids are local to a part's tree. Headers and footers count from 1.
```

```
/// Positions are finite.
```

```
// Adding zero makes -0.0, equal to 0.0, hash alike.
```

`crates/docrs/src/layout/model/notes.rs`

```
// Bookmarks left after the story or note before do not carry over.
```

`crates/docrs/src/layout/model/object.rs`

```
/// Word names its watermark shapes with these prefixes.
```

```
/// `a:srcRect` and `wp14:pctPos*Offset` count in thousandths of a percent.
```

```
/// `wp:wrapPolygon` counts in 21,600ths of the extent.
```

```
/// `a:xfrm rot` counts in 60,000ths of a degree.
```

```
// z-index shifted to unsigned, so a higher one still draws above a lower one.
```

`crates/docrs/src/layout/model/props.rs`

```
/// Style layering: toggles XOR with `other`'s (a `false` changes
/// nothing), the rest is replaced.
```

```
/// An indent in points: its characters of `unit` points when set and not
/// zero, over its twips at any level (`g3a-i03`, `g3a-i04` G).
```

```
// Word for Mac 16.115 takes `w:start` and `w:end` over `w:left`
// and `w:right` (`g3a-i01`, `g3a-i02`).
```

`crates/docrs/src/layout/model/styles.rs`

```
/// Whole-table cell properties; Word reads no borders there
/// (MS-OI29500 §2.1.255).
```

```
// As Word does (measured): nothing is below to clear, so a
// `clear` removes no stop set beside it.
```

```
/// What Word for Mac 16.115 gives a document with no `w:pPrDefault`.
```

```
/// What Word for Mac 16.115 gives a document with no `w:rPrDefault`:
/// the theme's minor font (Aptos without one) 12 pt, kerned.
```

```
/// A style's properties with its `basedOn` chain, nearest first: Word
/// resets a toggle a style sets instead of XORing it (MS-OI29500
/// §2.1.258).
```

```
// Folding drops its clears: they clear no stop of the table's own.
```

```
// Word for Mac ignores a later base unless settings.xml has w:clrSchemeMapping.
```

```
/// A style's own paragraph properties. Word gives its built-in headings
/// their outline level even when the style does not state it.
```

`crates/docrs/src/layout/model/tests.rs`

```
// A `w:docDefaults` half left out takes Word's defaults; these take none.
```
