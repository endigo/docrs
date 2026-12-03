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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/error.rs`

```
/// A fixed internal bound on work, not a configured [`crate::Limits`]
/// budget.
```

```
/// A package member's name over the fixed bound every profile applies.
```

```
/// `max_layout_lines`: layout built more lines than the package's
/// `max_xml_units` allows.
```

```
/// `max_xml_nodes` passed by the table grid slots layout builds, not
/// by the nodes of a part.
```

```
/// `max_xml_nodes` passed by the table cells a conversion would build
/// beyond those its source wrote.
```

```
/// Memory for `what` could not be reserved: the input needs more than
/// this process has, which no budget names (no [`LimitExceeded`]).
```

`crates/docrs/src/layout/beside.rs`

```
/// The work the lanes may do: past it they leave lines the column.
```

`crates/docrs/src/layout/fields.rs`

```
/// The most times a letter or note symbol is repeated (zz…z, 780).
```

```
/// A longer property is not read, so its fields keep their saved results.
```

`crates/docrs/src/layout/flow.rs`

```
/// Leader characters narrower than this are not drawn: it bounds the
/// glyphs one tab draws.
```

```
/// A line under this tall is not moved down past an object it has no room
/// beside: it bounds the moves.
```

```
/// What a line laid out as a column counts against the line budget: it is
/// kept twice, as a line a row or page can split before and as an item to
/// draw, so it takes about twice a body line's memory. A nested table's line
/// counts once more for each table it is copied up into.
```

```
// Copied up a level, a nested line counts once more:
// counted before it is copied.
```

```
// A nested row's cells put their lines side by side. A sort takes
// room for half the items, so sorted ones are left as they are.
```

```
/// Pieces, lines, rows and sink calls, headers and footers included,
/// before pagination gives up.
```

```
/// What laying out takes: steps against `max_layout_work`, and the lines
/// it builds against the model's `max_lines`.
```

`crates/docrs/src/layout/flow/merge.rs`

```
/// These rows are laid out for their heights only, so tables nested
/// in them are not measured in turn.
```

`crates/docrs/src/layout/fonts.rs`

```
/// The thickest decoration line a face may ask for, in ems.
```

```
/// At most one mapping per Unicode code point.
```

```
/// Cmap entries and kern records one font file, or one document's embedded
/// fonts, may examine.
```

```
/// Faces read from one collection; the rest are left unread.
```

`crates/docrs/src/layout/furniture.rs`

```
/// Stories without live fields, laid out once per text width.
```

```
// Placing a contour, kept or not, and testing each line against it,
// walks its points.
```

`crates/docrs/src/layout/mod.rs`

```
/// Layout passes before [`settle`] refuses.
```

```
/// Whether `error` means contents page numbers are not estimated: the
/// document passes a bound of layout's, or its page numbers do not settle.
```

`crates/docrs/src/layout/model/build.rs`

```
/// Tables nested deeper are laid out as their paragraphs.
```

```
/// A new target's bytes are counted first; past the bound it is not
/// kept and the build fails.
```

```
/// Counts a table's grid slots, which its borders take memory for,
/// before they are resolved; past `max_xml_nodes` they are not and the
/// build fails.
```

```
/// Counts a property's text before it is copied into the pieces; past
/// the bound the field is not read and the build fails.
```

```
/// Counts a list label's characters before its pieces are made; past
/// the bound they are not and the build fails.
```

```
/// `stops` in order, shared by every paragraph with the same.
```

```
/// A table nested too deep: its paragraphs, and those of the tables in
/// it, as paragraphs of the enclosing cell.
```

`crates/docrs/src/layout/model/math.rs`

```
/// Nesting followed before the rest of an equation is read as its text.
```

```
/// A display stacked taller than this many text lines is laid out one
/// line tall, so that it stays on its page.
```

```
/// Text past [`MAX_DEPTH`]: the runs' text in document order.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// `w:pgNumType w:start` is kept within 0 and the largest 32-bit integer,
/// so page numbers stay small to write.
```

```
/// Word for Mac saves no PDF of a document numbering pages from further on.
```

```
/// Lines one pagination may build: the package's `max_xml_units`, as
/// text broken a character a line makes many lines of few units.
```

```
/// Bytes of property text one document's fields show.
```

```
/// Characters of list labels in one document: each is kept as a piece.
```

```
/// Bytes of a document's distinct link targets: each is kept, and a
/// bookmark joined to a relationship's target makes a new one.
```

```
/// `MAX_LABEL_TEXT` and `MAX_LINK_TEXT`, unbounded for trusted input.
```

```
/// What a part layout reads gives, `None` when it cannot be read; a budget
/// it passes refuses the layout instead of leaving the part out.
```

`crates/docrs/src/layout/model/numbering.rs`

```
/// Word keeps `w:start` and `w:startOverride` at 0 or more; the schema's
/// type is a 32-bit integer.
```

```
/// Characters read of a `w:lvlText` and kept of a list label; Word allows
/// 31 ([MS-OI29500] 17.9.11).
```

```
/// Bytes of a `w:numId` or `w:abstractNumId` read. Both are numbers, and
/// each list item copies and hashes them.
```

`crates/docrs/src/layout/model/props.rs`

```
/// Word clamps lengths to ±22 inches.
```

```
/// Word clamps font sizes to 1–1,638 points.
```

```
/// Line spacing in 240ths of a line or twips: 132 lines, or 22 inches.
```

```
/// Tab stops one paragraph sets, and clears: `cTabs` in [MS-DOC] 2.9.179.
```

```
/// Bytes of a font name read: Word's own are at most 31 characters, and
/// every style based on one shares it.
```

`crates/docrs/src/layout/model/styles.rs`

```
/// `None` for a style without properties, which reads as the defaults:
/// a large styles part costs what its nodes cost.
```

```
/// `default_para`'s chain, looked up once: its id is charged once.
```

```
/// Resolved once: its id may be long, and every unstyled table asks.
```

```
/// By `Part`, base styles' first.
/// Shared with the styles that set them, copied only where two do.
```

```
/// A band size is an `ST_DecimalNumber`, a 32-bit integer.
```

`crates/docrs/src/layout/model/table.rs`

```
// A block is large: a cell of one paragraph keeps one, not four.
```

```
/// Whether `tbl` has a border join Word was not measured to draw
/// ([`Edges::unmeasured_join`]), for the preflight, which lays nothing out.
/// As layout does, it counts the table's grid slots in `slots` and resolves
/// no borders past `max`, where layout fails.
```

`crates/docrs/src/limits.rs`

```
//! Explicit resource budgets.
//!
//! The upstream Python library removed its archive size and member-count ceilings after
//! Word was measured opening documents past all of them, so upstream refuses
//! nothing for size alone — except where the upstream XML library's own (non-`huge_tree`) parser
//! limits apply: element depth above 256 and single text nodes above
//! 10,000,000 bytes fail to parse there.
//!
//! This port holds whole packages in memory, so it bounds work explicitly.
//! Every budget failure is reported as [`crate::ErrorKind::ResourceLimit`]
//! naming the field below — a *policy* outcome distinct from malformed input.
//! [`Limits::default`] mirrors the upstream XML library's effective XML limits, sets generous
//! package ceilings and bounds what a package's XML takes once laid out,
//! the lines its text breaks into included, to about 2 GB (its other parts
//! are bounded by their bytes alone);
//! [`Limits::trusted`] is for local, trusted input.
//!
//! These defaults are a documented policy difference from upstream, not a
//! claim that larger documents are invalid.
```

```
/// XML read across the package's parts, in units weighted by the memory
/// they take once parsed and laid out (at most about 1.1 KB a unit): one
/// a node, one per 8 attributes and one per 16 bytes of text, comments,
/// processing instructions, attribute values and names past 32 bytes.
/// Parts are charged as they are first parsed. Layout also builds at
/// most this many lines (`max_layout_lines`), a line in a table cell,
/// header, footer, note or text box counting two, and a nested table's
/// once more for each table it is copied up into (a body line takes
/// about 0.2 KB, a cell's 0.4 KB, a nested cell's 0.9 KB).
```

```
// The writer does not emit ZIP64; stay strictly below its limits.
```

```
/// A profile for a serverless function with 512 MB of memory. The
/// crafted files measured at the cap peaked at 195 to 234 MB of process
/// memory in the WebAssembly build's `toPdf`, and real runs that convert,
/// load fonts and draw a PDF in one process at 208 to 305 MB; text broken
/// a character a line at 236 MB. Ordinary templates (well under 2 MB,
/// under 80,000 XML units) are far inside it.
```

```
// Also bounds each picture in the output, which is validated
// with these budgets.
```

```
// The in-memory tree costs a few hundred bytes per node.
```

`crates/docrs/src/markdown/ast.rs`

```
/// Whether the frame is a level of [`MAX_NESTING_DEPTH`]. The others
/// add at most one frame to a level: an item to its list, a row and
/// cell to their table, a paragraph or heading to its container.
```

`crates/docrs/src/markdown/html.rs`

```
// Every open element but the root is a level.
```

```
// Cells past the 63rd start past the last column whatever the spans
// before them do; moving them first keeps the grid at rows × 63 slots,
// not rows × cells.
```

`crates/docrs/src/markdown/math.rs`

```
/// Run `parse` `levels` nesting levels deeper. Each recursion (a group,
/// an argument, an operator's operand, an environment) counts the levels
/// its Word equation nests, so the cap also bounds the equation's XML.
/// Past [`MAX_NESTING_DEPTH`] nothing more is parsed.
```

```
/// One `{group}` or single-token argument: two levels, an element and
/// its argument container (`m:rad` / `m:e`).
```

```
// Inside the parentheses (`m:d` / `m:e`) one level more.
```

```
// `m:d` / `m:e`: one level besides the expression's own.
```

```
// A delimited matrix nests `m:d` / `m:e` / `m:m` / `m:mr` / `m:e`.
```

`crates/docrs/src/markdown/render.rs`

```
/// A short row or a span makes a few bytes of source ask for 63 cells.
/// Refuses `more` such cells when, at four nodes each, the document's
/// unwritten cells alone pass `max_xml_nodes`.
```

```
// Refused before the grid is built, where the spans already tell.
```

`crates/docrs/src/markdown/tiptap.rs`

```
/// The deepest nesting of arrays and objects in `source`. Cheap enough to run
/// before parsing, and the JSON crate refuses the same depth on its own.
```

`crates/docrs/src/package/mod.rs`

```
/// The `max_xml_units` the parts were charged, together, and the lock held
/// over a part's check, charge and record.
```

```
// Charged once, on the first read of the bytes it was opened with.
```

```
/// What every part but `part` is charged, read under [`Self::admit`]'s
/// lock so that a part being admitted is counted once.
```

```
/// Charges `part` its `units` against what every other part holds now,
/// once: a part that already records its units (another reader's, or
/// its relationships read without a tree) is not charged again.
```

`crates/docrs/src/package/units_tests.rs`

```
// What a copy taken between another reader's charge and its tree holds.
```

```
/// Whether `read` succeeds when it starts while another reader of `member`
/// has added its units to the total and not yet recorded them.
```

`crates/docrs/src/package/zip_read.rs`

```
/// Bytes of a member's name under every profile. Names are copied for each
/// object and location that refers to the part; Word's are a few dozen.
```

`crates/docrs/src/pdf/chain.rs`

```
/// Items quoted in a warning's message.
```

`crates/docrs/src/pdf/decorate.rs`

```
/// A wave from `from` to `to` about `y`, `height` from peak to trough,
/// clipped to the underline's extent and a band `band` high: whole half
/// waves, the last one cut by the clip. Only those on a page `page` wide
/// are written: a font's advance is unbounded, and so is the underline
/// under its glyph.
```

```
/// A font with a huge advance makes one glyph's underline millions of
/// points long; only the half waves on the page are written.
```

`crates/docrs/src/pdf/font/program.rs`

```
/// One face of a collection as a font file of its own. A directory whose
/// tables add up to more than the file is refused: its records overlap,
/// and copying each would multiply the file.
```

```
// 4096 tables or more overflow the header's 16-bit search fields.
```

`crates/docrs/src/pdf/image/gif.rs`

```
/// Passes each row of the frame's colour indices to `row` in stored order,
/// with its index, and returns where the data ends. Decoding stops at the
/// frame's last pixel, so the work is bounded by the pixels and the input,
/// whatever the codes after it.
```

```
/// Appends the indices of `code` to `out`, up to `total`; memory grows
/// with the data, not with the size the header claims.
```

`crates/docrs/src/pdf/image/mod.rs`

```
/// Media part `part`, holding `data`: read and written the first time,
/// within the per-image and per-document pixel budgets. A part that
/// fails is read once too: later calls return the same error.
```

```
/// How many times the per-image pixel budget a picture may have and still
/// be reduced to fit it, rather than refused.
```

```
/// The widest picture reduced: the reducer holds a share per source column
/// and two rows of sums per output column.
```

```
/// The widest picture a refusal suggests: one whose rows of 16-bit RGBA,
/// the widest pixels, a PNG decodes.
```

```
/// Checks a size read from a header, before anything is decoded, and
/// returns the size to draw it at: its own, or the largest at its shape
/// within the budget.
```

```
/// As [`Budget::check`], for an image that cannot be reduced as it
/// decodes, `why`: one over the budget is refused.
```

```
/// `plane` zero-extended to `len`, its capacity at most doubling and never
/// past `full`.
```

`crates/docrs/src/pdf/image/png.rs`

```
/// Deflate expands data at most about 1,032 times: data shorter than that
/// share of the rows cannot hold them, and is refused before anything is
/// allocated for them.
```

```
/// The longest row decoded, filter byte excluded: 4 MiB, which is 524,288
/// pixels of 16-bit RGBA and 4,194,304 of 8-bit grey.
```

```
/// Inflates and unfilters each row of every pass in turn, holding two rows
/// at a time; returns the decoder after the last row.
```

`crates/docrs/src/pdf/image/reduce.rs`

```
/// Grows the planes to hold the first `rows` rows, so that memory
/// follows the data read and not the size the header claims.
```

`crates/docrs/src/pdf/mod.rs`

```
/// Quoted input kept per warning, and its length.
```

`crates/docrs/src/pdf/paint.rs`

```
/// Content-stream bytes of the closed pages before compression, and
/// their cap: a leader draws many glyphs for one tab, and a header
/// anchors any number of pictures on every page.
```

```
/// A leader draws one glyph thousands of times.
```

```
/// Content streams compress well; uncompressed, they may be this many times
/// the output's byte cap.
```

`crates/docrs/src/pdf/picture.rs`

```
/// A crop side's bounds: all of the image cut off, or ten times its size
/// added.
```

```
/// The least share of the image a crop shows and still draws: one in ten
/// thousand. Less, and the image stretched over the picture would be
/// beyond what a content stream writes.
```

`crates/docrs/src/pdf/table.rs`

```
// Every look at a stroke's extent goes through `span`, so a test counts
// the work of finding runs by it.
```

```
/// Rows of an `exact` height can put very many strokes on one grid line,
/// so each must not be looked at again at every cut.
```

`crates/docrs/src/pdf/writer.rs`

```
/// A Flate stream written in pieces, compressed as they come. The writer
/// stays free for other objects until [`StreamWriter::finish`]; the data
/// is held to the budget left at this call, and the final write to the
/// limit itself.
```

```
/// Collects compressed bytes, failing once they pass the output budget.
```

`crates/docrs/src/xml/parse.rs`

```
/// Bytes of an element, prefix or attribute name counted as text: what is
/// past the first 32, so a short name costs nothing and a long one costs as
/// text does.
```

`crates/docrs/tests/layout.rs`

```
// Each page looks at the header's 3,000 paragraphs and items, 18
// million together, and draws the lines that fit, about 26; laying it
// out once per section would add 3,000 times its 21,000.
```

```
// Measured anew at every level above it, the innermost table would be
// laid out 2^24 times, past the layout budget.
```

```
// Each page places at least one line of the row, so the split ends.
```

```
// A row of 40 cells, each of 400 lines, under a header row of 40
// cells, splits over eight pages. It takes 150,428 units: each part
// looks at its own lines only, where looking at every line on each
// page would add over 128,000.
```

```
// 4,000 hyphens: about 250 units of text, 2,000 lines and more.
```

```
// Each part's boxes are charged too: a box a paragraph, about 12 steps
// a paragraph in all, 11 without them.
```

```
// A dot leader across a 22-inch page in 1-point text: about 5,400 dots
// a paragraph.
```

```
// A dot leader across a 1-point line on each of ten pages: about
// 1,600 dots a page.
```

```
// A cell of 400 lines splits its row over eight pages; each page
// looks at and draws every other cell of the row.
```

`crates/docrs/tests/markdown.rs`

```
/// `source` converted into the reference under the serverless budgets, which
/// allow 37,500 unwritten table cells.
```

`crates/docrs/tests/package_scale.rs`

```
//! Opening a package with tens of thousands of parts stays linear: the
//! relationship walk, content-type lookups and relationship-Id checks use
//! hashed lookups. This checks correctness only; it is no timing assertion.
```

`crates/docrs/tests/pdf_borders.rs`

```
// The content cap is 16 times the output cap: just above the text alone.
```

`crates/docrs/tests/pdf_gaps.rs`

```
// 1,200,000 bytes from one property of 4,000.
```

`crates/docrs/tests/pdf_pictures.rs`

```
// 4,000 anchors in one header paragraph, about 200 KB of content a
// page that compresses to little: ten pages are past 16 times a
// 100 KB output cap, though the output stays under it.
```

`crates/docrs/tests/pdf_preflight.rs`

```
// 8x the objects: linear work grows 8x plus a constant, quadratic 64x.
```

`crates/docrs/tests/xml_units.rs`

```
//! `max_xml_units` weighs what a part's tree holds and is charged across
//! the package, so many parts each under `max_xml_nodes` are still bounded.
```

```
// 1,800 header lines, each counting two lines of the budget.
```

```
/// The theme is parsed when layout first reads it; past the budget layout
/// refuses rather than measure in other fonts.
```

```
/// Each header's relationships part fits on its own when the package
/// opens; read for layout, they are charged together and refuse it.
```

```
/// A reference part layout reads only for the contents page that passes
/// any XML budget leaves the page numbers to Word.
```

```
/// A conversion whose layout builds more lines than the reference's
/// `max_xml_units` leaves the contents page numbers to Word.
```
