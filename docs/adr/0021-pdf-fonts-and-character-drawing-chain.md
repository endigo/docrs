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
- An instance's PostScript name follows Adobe Technical Note #5902 (the instance's own name, else the family prefix with the subfamily, else with each axis value), printable ASCII without delimiters, at most 63 bytes. A face that forbids subsetting is embedded whole at its own glyph ids when no instance has to be made. A CFF table with `ROS` maps glyph ids to CIDs through its charset.
- Every paragraph a PDF may draw is checked: the body, the headers and footers some page shows with their text boxes, and the referenced notes with their separators; a header or footer only the first page is sure to show, a continuation separator never. An empty paragraph is as tall as its mark's face. Characters only some line breaks draw (a leader, a soft hyphen's hyphen) are not surely drawn.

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
