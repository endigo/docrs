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
- A style's tab `clear` removes no stop set beside it, and folding drops clears, which clear no stop of the table's own. A VML horizontal rule takes no width. Bookmarks left after a story or note do not carry over to the next.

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
