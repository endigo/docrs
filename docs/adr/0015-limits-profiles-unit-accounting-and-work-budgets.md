# 0015. Limits profiles, unit accounting and work budgets

- Status: Accepted
- Date: 2026-12-03

## Context

The upstream Python library removed its size and member-count ceilings after Word was measured opening documents beyond all of them. Its only effective limits are the upstream XML library's own: element depth 256 and text nodes of 10,000,000 bytes. docrs holds whole packages in memory and also runs in a 512 MB serverless WebAssembly function, so it has to bound work explicitly. Comments throughout the crate recorded why each budget has its value and how work is charged against it.

Hostile or huge documents must not exhaust memory or time. Every unbounded quantity in layout has a cap, chosen from Word's own limits or memory per item.

PDF export must be bounded in memory, output size and work for hostile input.

Layout, preflight and package opening are bounded by budgets (`max_layout_lines`, layout work, `max_xml_units`, output caps). Tests derive expected unit counts from the fixture (e.g. 3,000 sections sharing a 3,000-paragraph header, 2^24 nested re-measures, 400-line cells over eight pages, leader dots per page) and comments carried that derivation.

## Decision

- `Limits::default` mirrors the upstream XML library's effective XML limits, sets generous package ceilings, and bounds laid-out XML to about 2 GB. `Limits::trusted` keeps only structural format limits. `Limits::serverless` targets 512 MB of memory. Crafted files at the cap measured 195 to 234 MB of process memory in the WebAssembly `toPdf`. Real convert, load-fonts and draw runs measured 208 to 305 MB, and text broken one character per line measured 236 MB. Ordinary templates (under 2 MB and under 80,000 XML units) are far inside the cap.
- `max_xml_units` weighs XML by its memory once parsed and laid out (at most about 1.1 KB a unit): one unit per node, one per 8 attributes, and one per 16 bytes of text, comments, PIs, attribute values and names past their first 32 bytes. A short name costs nothing. Layout lines are capped from the same budget (`max_layout_lines`). A line costs about 0.2 KB in the body, 0.4 KB in a cell and 0.9 KB in a nested cell. Cell, header, footer, note and text-box lines count twice.
- Budgets are reused for derived work: table grid slots and unwritten Markdown cells (four nodes each) count against `max_xml_nodes`. `max_part_bytes` also bounds each output picture. The output cap stays below ZIP64 because the writer never emits ZIP64.
- Some fixed work bounds apply under every profile, such as the 1,024-byte part name (Word's names are a few dozen bytes, and names are copied for each object that refers to the part). These are reported apart from configured budgets. An allocation failure is reported as `resource_limit` with reason `out_of_memory` and no `LimitExceeded`.
- Units are charged once per part, on the first read of its original bytes. A package-wide lock covers each part's check, charge and record, so concurrent readers and clones never charge a part twice.
- Markdown, HTML, editor JSON and math nesting count the levels the Word output nests, so `MAX_NESTING_DEPTH` also bounds the XML. Editor JSON depth is measured before parsing.
- Further fixed bounds: a list label keeps at most 31 characters of `w:lvlText` (MS-OI29500 17.9.11); a crop shows at least one ten-thousandth of its image and adds at most ten times its size; a line shorter than a minimum height is not moved down past an object it has no room beside; a part that fails to decode fails the same way on every later read.

### Layout and parse limits profile

- Work: MAX_LAYOUT_WORK 200,000,000 steps; line budget from `max_xml_units` with column lines weighted twice (KEPT_LINE) and nested copies counted again; 8 settle passes.
- Text caps: property text 1,000,000 bytes per document and 4,096 per property, list label text 1,000,000, link targets 4,000,000, labels 255 characters, ids 255 bytes, font names 255 bytes, tab stops 64.
- Word clamps: lengths ±22 in, font sizes 1-1,638 pt, line spacing 31,680, page start 0..i32::MAX, start overrides 0..i32::MAX; Word for Mac saves no PDF of a document whose page numbering starts past 780.
- Structure: table depth 32 (deeper flattened), math depth 64 and display height 16 lines, grid slots against `max_xml_nodes`, 64 faces per collection, one cmap mapping per code point and 4× that per file budget, decoration thickness 0.2 em.
- Budgets are charged before allocation; passing one refuses the layout rather than dropping a part; caps are lifted for trusted input; TOC numbers are left to Word when a bound is passed.
- Memory: shared tab stops, styles without properties as None, formats shared until two styles set one, blocks shrunk to fit, field-free stories laid out once per width.

### PDF limits profile

- Pixel budgets per image and per document, checked from the header before decoding; images up to 4× the budget reduced, beyond refused; widest reduced 65,535 px; PNG rows at most 4 MiB; Deflate ratio bound 1,033.
- Output byte cap enforced while writing; uncompressed content at most 16× the output cap; page border bytes capped as written.
- Font programs: overlapping collection directories refused; 4,096-table limit.
- Message samples: 10 locations and 5 quoted items per warning; waves written only on the page; last glyph cached for leaders.
- Memory grows with data read, never with header claims.

### Work and size budgets are tested by counted units, not timings

- Budget tests assert counted work units or refusals, never wall-clock time; scale tests check correctness only.
- Linearity is checked by growing input 8x and bounding growth (linear 8x plus constant vs quadratic 64x).
- A budget refusal of a reference part leaves contents page numbers to Word instead of failing the conversion; an over-budget theme refuses layout rather than measuring with other fonts.
- Header/footer copies, boxes and leader dots are charged per page they are laid out on.
- The content-stream cap is 16 times the output cap.
The derivation of each expected count goes into the assertion message or a named helper.

## Consequences

New derived structures have to pick a budget to charge, or add one. Memory figures should be re-measured when the profile changes.

Layout cost is bounded for any input; limits refuse with typed errors instead of degrading silently.

Exports are bounded for any input; budgets refuse with typed errors.

Budget regressions fail deterministically on any machine. Derivations are visible in failure output.

## Code

- crates/docrs/src/limits.rs (Limits::default, serverless, trusted)
- crates/docrs/src/error.rs (work_bound, part_name, layout_lines, grid_slots, unwritten_cells, out_of_memory)
- crates/docrs/src/xml/parse.rs (charged_name, parse_counted)
- crates/docrs/src/package/mod.rs (UnitsRead, admit, charged_besides, relationships_at)
- crates/docrs/src/package/zip_read.rs (MAX_PART_NAME)
- crates/docrs/src/markdown/{ast,html,math,tiptap,render}.rs (nesting and unwritten-cell accounting)
- crates/docrs/src/package/units_tests.rs.
- `crates/docrs/src/layout/beside.rs`: `Lanes`
- `crates/docrs/src/layout/fields.rs`: `MAX_REPEATS`, `MAX_PROPERTY_BYTES`
- `crates/docrs/src/layout/flow.rs`: `MIN_LEADER_ADVANCE`, `MIN_SKIP`, `KEPT_LINE`, `cell_layout`, `MAX_LAYOUT_WORK`, `Work`
- `crates/docrs/src/layout/flow/merge.rs`: `Merges`
- `crates/docrs/src/layout/fonts.rs`: `MAX_STROKE`, `MAX_MAPPINGS`, `FILE_BUDGET`, `MAX_COLLECTION_FACES`
- `crates/docrs/src/layout/furniture.rs`: `Furniture`, `lay_out_at`
- `crates/docrs/src/layout/mod.rs`: `MAX_PASSES`, `leaves_toc_to_word`
- `crates/docrs/src/layout/model/build.rs`: `MAX_TABLE_DEPTH`, `Builder::link`, `Builder::charge_grid`, `Builder::shows`, `Builder::charge_label`, `Builder::shared_tabs`, `Builder::flattened`
- `crates/docrs/src/layout/model/math.rs`: `MAX_DEPTH`, `MAX_LEVELS`, `Line::plain`
- `crates/docrs/src/layout/model/mod.rs`: `MAX_PAGE_START`, `MAX_PAGE_START_WORD_EXPORTS`, `Model`, `MAX_PROPERTY_TEXT`, `MAX_LABEL_TEXT`, `MAX_LINK_TEXT`, `Builder`, `readable`
- `crates/docrs/src/layout/model/numbering.rs`: `MAX_START`, `MAX_LABEL`, `MAX_ID`
- `crates/docrs/src/layout/model/props.rs`: `MAX_LENGTH`, `FONT_SIZES`, `MAX_LINE`, `MAX_TABS`, `MAX_FONT_NAME`
- `crates/docrs/src/layout/model/styles.rs`: `StyleDef`, `Styles`, `TableStyle`
- `crates/docrs/src/layout/model/table.rs`: `cell`, `unmeasured_join`
- `crates/docrs/src/pdf/chain.rs`: `MAX_ITEMS`
- `crates/docrs/src/pdf/decorate.rs`: `wave`
- `crates/docrs/src/pdf/font/program.rs`: `standalone`
- `crates/docrs/src/pdf/image/gif.rs`: `decompress`, `Lzw::emit`
- `crates/docrs/src/pdf/image/mod.rs`: `ImageResources::add`, `REDUCIBLE`, `MAX_REDUCED_WIDTH`, `WIDEST_SUGGESTED`, `Budget::check`, `Budget::check_whole`, `grow`
- `crates/docrs/src/pdf/image/png.rs`: `MAX_DEFLATE_RATIO`, `MAX_ROW_BYTES`, `each_row`
- `crates/docrs/src/pdf/image/reduce.rs`: `Canvas::cover`
- `crates/docrs/src/pdf/mod.rs`: `MAX_SAMPLES`
- `crates/docrs/src/pdf/paint.rs`: `Painter`, `MAX_CONTENT_RATIO`
- `crates/docrs/src/pdf/picture.rs`: `CROP_SIDE`, `MIN_SHOWN`
- `crates/docrs/src/pdf/table.rs`: `tests::a_grid_line_of_very_many_strokes_joins_into_one_run`
- `crates/docrs/src/pdf/writer.rs`: `Writer::begin_stream`, `Bounded`
- `crates/docrs/src/limits.rs`, `crates/docrs/src/layout/*` (budgets under test)
- tests: `layout.rs` (`least_work`, `set_test_layout_work`), `xml_units.rs`, `package_scale.rs`, `pdf_preflight.rs` (`work`), `pdf_pictures.rs`, `pdf_borders.rs`, `pdf_gaps.rs`, `markdown.rs` (`insert_serverless`)
