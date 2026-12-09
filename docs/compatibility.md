# Compatibility with paper-docx

docrs ports the behaviour of the Python [paper-docx](https://github.com/paper-instruments/paper-docx) 0.2.1 (commit `3c0f9a5`). Every operation was checked against that version as a test oracle (`cargo run --release -p docrs-compat -- check --upstream-rev 3c0f9a5`). Where the two differ on purpose, this page says how.

## Intentional differences

| Area | paper-docx | docrs | Evidence |
| --- | --- | --- | --- |
| Unreachable members on save | dropped (graph rebuild) | preserved | parity `orphan-member`, `escaped-space-name`; `kernel.rs::orphan_members_survive_a_changed_save` |
| Member case differs from relationship | member renamed on save | original name kept | parity `rel-case-mismatch-target` |
| DOCTYPE in story parts | accepted by oxml parser | refused (`xml_dtd_prohibited`) | parity `document-internal-dtd` |
| XML depth > 256 | lxml `XMLSyntaxError` | `resource_limit(max_xml_depth)` | parity `xml-depth-257` |
| Raw exceptions on open (BadZipFile, KeyError, XMLSyntaxError, NotImplementedError) | leak as non-refusals | `malformed_package` with stable reason | 9 `classified` parity rows |
| QName-valued attribute values in equivalence | textual | resolved (`xsi:type`, `mc:*`, `Choice@Requires`) | `xml_preservation.rs::qname_valued_attributes_compare_by_resolved_namespace` |
| Non-Word main part (`.dotx` etc.) | `ValueError` | `invalid_argument(not_a_word_document)` | `zip_guard.rs::main_part_kind_and_xml_validity` |
| Inherited python-docx writers (authoring, sections, headers and footers, styles, core properties) on a document under Restrict Editing | edit regardless | refused (`document_protected`) unless protection is acknowledged, by the same matrix as every other writer | ops `m4-drawing-protected` `authoring-gated`; `protection_gate.rs` |
| `set_protection("trackedChanges")` | writes `w:documentProtection` only | also turns `w:trackRevisions` on, as Word does | ops `m4-protection` `twice` (deviation); `protection_matrix.rs` |
| Content control value under `trackedChanges` protection | refused (`document_protected`) | set, as Word permits | ops `m4-controls-protection-tracked` (deviation); `controls.rs::protection_gates_form_fields_per_mode`; [ADR 0001](adr/0001-document-protection-matrix.md) |
| Compare of an original under Restrict Editing that forbids body edits | redlines anyway (reports `document_protection_present`) | refused (`document_protected`) unless `CompareOptions::acknowledge_protection` (CLI `--acknowledge-protection`); the finding is still reported. `m6-parity` acknowledges to match upstream | `compare.rs::a_protected_original_refuses_unless_the_caller_acknowledges` |
| Compare `author` | written unvalidated | XML 1.0 text without control characters, at most 255 characters (`invalid_argument`) | `compare.rs::author_is_validated_before_anything_is_written` |
| Editing spans captured under `view=original`/`all` | allowed when no revision is involved | refused (`historical_view_target`) | `replace.rs::historical_view_targets_are_inspection_only` |
| Comment anchored on a span captured under `view=original`/`all` | anchored (deleted text included) | refused (`historical_view_target`) | `comments.rs::historical_view_spans_cannot_anchor_comments` |
| Detach-and-reinsert of a text node | span stays valid (same lxml identity) | span stale (structural generation) | `Signature::struct_gen` in `src/search.rs` (no dedicated test) |
| Unknown story root element | `ValueError` crash | `unsupported_structure(unrecognized_story_root)` | `src/story.rs` (no dedicated test) |
| XML encodings | any libxml2/iconv encoding | UTF-8, UTF-16, ASCII, ISO-8859-1, windows-1252; others refused | `xml/decode.rs` tests |
| Core property dates before year 1000 | written with `strftime("%Y")`: `0999` on macOS, `999` on Linux (then read back as `None`) | always four digits (`0999`) | ops `m7-inherited-coreprops-*` `dates-each` |
| `add_hyperlink` with a `javascript:`/`vbscript:` address or control characters | accepted | refused (`invalid_argument`: `script_address`, `address_control_character`) | `links.rs::script_addresses_and_control_characters_are_refused` |
| Office `[trash]` members, empty-stream directory entries | refused | refused by default; set aside with opt-in `Tolerance` (CLI: reference documents of `from-markdown`, `from-html`, `from-json`, `markdown-styles` and `markdown-inspect`; `--strict-package` to refuse) | `zip_guard.rs::word_tolerated_irregularities_open_only_on_request` |

## PDF export against Word for Mac

The PDF export (beta, experimental; not part of paper-docx) is measured
against Word for Mac 16.115, on the PDFs Word saves of the same `.docx`.
Usage is in the [README](../README.md#pdf-export-beta-experimental), the codes
in [pdf-warnings.md](pdf-warnings.md). It covers English (Latin) text in v1.

This section has three parts. [Drawn as Word draws it](#drawn-as-word-draws-it)
is what was measured to match, and how. [What `strict`
refuses](#what-strict-refuses) is every warning code, what raises it and why.
[Deferred without a warning](#deferred-without-a-warning) is what is known to
differ or was not measured, yet is drawn with no warning, so `strict` accepts
it.

### Drawn as Word draws it

#### The corpus

The corpus is 93 documents: 21 reference templates × 4 inputs (two Markdown,
editor HTML, TipTap JSON) and 9 PDF fixtures. Each was rendered from its
`.docx` with `docrs pdf` and compared line by line with the PDF Word for Mac
16.115.2 saves of the same file. Measured 2026-11-30 on `pdf/engine` at
`ba6e848`.

| Measure | Result |
| -- | -- |
| Documents rendered | 93 of 93 |
| Documents rendered under `--strict` | 69 of 93; 24 refused by design (21 have equations, 4 right-to-left text, one both) |
| Documents with Word's page count | 93 of 93 |
| Word's lines on Word's page | 5,065 of 5,251 |
| Word's lines with the same break | 4,892 of 5,251, a lower bound |
| Documents with no matched baseline over 0.5 pt off | 83 of 93 |

A line counts when it has a letter or digit, and breaks the same when a line
of ours has the same letters and digits. Some lines that the system PDF renderer, which reads
both PDFs, merges differently (table cells without margins, equations) count
as different. The [corpus report](../tools/pdf/corpus-report.md) has the
table of all 93 cases and the open disagreements, and
[tools/pdf](../tools/pdf/README.md) the method.

The figures hold with the fonts the report names, Word's own or the copies
Word for Mac uses, Word's Symbol and Wingdings among them: with macOS's
versions of those two, 50 documents instead of 83 have no matched baseline
over 0.5 pt off. A substituted font, a synthesized style or a fallback can
break lines differently, and is reported.

Word for Windows uses other line metrics for some fonts (Aptos, Times New
Roman), so it can paginate differently from both.

#### Measured rules

Beyond the corpus, each rule below was fitted to Word for Mac's own PDFs of
probe documents, one variable at a time, and is drawn without a warning.

| Construct | Evidence |
| -- | -- |
| Tab leaders | 309 of 310 leaders in 62 of Word's PDFs have the same first dot and count |
| Underlines, strikethrough, highlight, run shading | measured on Inter and Times New Roman; 156 of 160 corpus fills within 0.3 pt; the six dark and grey highlight colours are Word's |
| Synthesized bold and italic | stroke width, scale and shear measured on Word's PDFs |
| Superscripts and subscripts | the font's `OS/2` offset and size, in half points; Arial from 8 to 26 pt from a table of Word's values. 200 of Word's 210 corpus scripts matched (the rest are in `rtl-arabic`), the shift within 0.46 pt and the baseline within 0.6 pt |
| Paragraph borders and shading | positions and widths in Word's 1/300-inch steps, dashes in Word's lengths |
| Tables | border conflicts, widths and positions on the 1/300-inch grid, cell margins (5.4 pt from Table Normal, the table style's chain otherwise), conditional formats, rows split or moved at a page's foot, repeated header rows, vertical merges running through their rows, nested tables: fitted to Word probes of each case, among them a 60–70 row nested table broken between its rows (481 of 481 lines on Word's page, within 0.14 pt) |
| A centred or bottom-aligned vertically merged cell | aligned in the whole merged box; across a page, in its first page's part where that part ends between rows and holds all the content |
| A page break inside a row with a set height | the row splits, its part closes at the page's bottom and a continued part keeps the set height; a set height that does not fit moves the row |
| A row at a page's foot | it splits only where every cell with a line left places one, else moves whole; one at the top of a page splits all the same. Every cell takes the row's widest top and bottom margins; each line kept needs that bottom margin below it, a paragraph's last line its space after too, and widow control applies in mode 15 only. A merge going on below the row keeps no line ending below what the other cells keep; a nested table's lines need their own cell's bottom margin too |
| A nested table broken between its rows, or below header rows of its own | broken there without repeating its header rows |
| A nested table of set width in a cell with side margins, or with a cell to its right | kept at its width, reaching past the cell's text by the margin and borders (a fixed width equal to its cell's, in a row's first and last cells with 5.65 pt side margins: 278 of 278 lines on Word's page, with Word's break); a row split inside it continues on the next page below the nested cell's top margin as well as the outer one's |
| Two double table borders of one width | open into each other, each cell with its own inner box |
| Footnotes and endnotes | the separator rule's position (within 0.6 pt) and thickness (all 42 memo and showcase corpus PDFs); separator spacing where the settings list the separators and in mode 15, the footnote continuation separator then spaced as the footnote separator; continuation separators; a long note at a section's end finished on pages of its own |
| Fonts claiming a Japanese, Chinese or Korean code page | 1.3 times the `hhea` ascender plus descender, without the line gap: 26 families at 11 and 20 pt, within 0.25 pt (MS Gothic, Arial Unicode MS and Brush Script MT among them), and fonts with no `OS/2` table that have Han, kana or Hangul glyphs (AppleGothic, AppleMyungjo) |
| Greek and Cyrillic text | line breaks in Arial and Times New Roman |
| Headers and footers | first, even and default; `PAGE`, `NUMPAGES`, `SECTIONPAGES` and `PAGEREF` computed from the PDF's pages, a lock ignored on `PAGE` and `NUMPAGES` there only, as Word does; a `PAGEREF` to a page numbered 0 in letters or roman numerals is a space |
| A header's or footer's text box with no wrapping | placed by its anchor, its text inside its insets and half its outline, aligned top, middle or bottom with the last paragraph's space after counted, or top when the text does not fit, a box that fits its text sized to it, lines past a fixed box's bottom clipped, fill and outline drawn in front of or behind the header's text, automatic text white on a fill as dark as on dark shading (3 Word probes and a production letterhead: 45 lines within 0.25 pt) |
| A header's or footer's floating object wrapped top and bottom across the column, or square across the whole column | the body starts below it, its effect extent (`wp:effectExtent`) and its distance from text, or ends above them, when the object reaches across the body's top or bottom margin; positioned from the page, margins (from where the header leaves the body, below the top margin when the header runs past it, for header, body and footer objects, offsets and alignment, in modes 12 to 15; the top margin ends there too) or paragraph, and moved onto the page as Word moves it, one taller than the page to its top; an object that reaches past the body's bottom leaves one line on each page; one wholly in a side margin takes no room unless its distance from text or effect extent reaches the column, and one that does not wrap is not moved; only on the pages that show that story (21 of 29 Word probes, the body's first line within 0.2 pt; the other 8 are reported). In compatibility mode 15 a header line the band crosses, from above or partway down, starts at its bottom and the lines after it follow, for an object placed from the page or its paragraph (13 Word probes, every line within 0.25 pt); a footer's lines do the same, also inside a tight or through polygon, the footer laid out from the bottom margin (its height ends the body), then again from there (its height places it), and drawn from where that puts it, unless that layout moves no line where the one before did, which Word then keeps (14 Word probes, every line within 0.25 pt); an object placed from the margin moves a footer's lines too, and the footer is placed as for one from the page, keeping the layout before when the last moves a line under 1 pt; under a header past the top margin it is drawn from where its layout from the bottom margin puts it, and the body keeps the footer's own height (18 Word probes, every line within 0.23 pt); a footer frame first in the footer sits where the paragraph after it starts before its line moves, one after a paragraph below its moved line |
| A header or footer line with a picture reaching past half the page from the story's top | below compatibility mode 15, the story ends before that line and the rest takes no room (on A4, Word kept a line ending 417.65 pt down and left out one ending 426.5 pt down) |
| `TITLE`, `SUBJECT`, `AUTHOR`, `KEYWORDS`, `DOCPROPERTY` | the saved result in the body and footnotes, nothing for a field with none, the current property in headers and footers; measured on complex and `w:fldSimple` fields in body paragraphs and table cells, and a complex field in a footnote. `\* Caps` title-cases an all-capitals value. Estimates for a `.docx`'s contents page numbers use the current property in the body |
| List labels and note marks | letters past 780, chicago marks past 120 and roman numerals past 32,767 start over; 0 is a space in letters and roman numerals |
| A literal U+00AD in `w:t` | a visible hyphen with no break after it; `w:softHyphen` is a break point |
| A paragraph naming no style, with no paragraph style or several carrying `w:default` | the last paragraph style with `w:default` on, else the one named Normal in any case (not by its id, and despite `w:default="0"`); a table naming no style still takes a default table style only from `w:default`, and the default character and numbering styles give nothing, as in Word (32 probes, modes 12, 14 and 15) |
| A package with no styles part, or a styles part leaving out a half of `w:docDefaults` | Word's defaults for what is left out, below the styles': without `w:rPrDefault`, the theme's minor font (Aptos without a theme), 12 pt, kerned; without `w:pPrDefault`, 8 pt after and 278/240 line spacing. An empty half that is present gets none |
| Kerning (`w:kern`) | from the run's size up; between characters of a run and across runs of the same formatting, but not across the edge of a field layout computes. In compatibility mode 15, pairs from the font's `GPOS` `kern` feature for the Latin script's default language system (else the default script's), else from its `kern` table; below mode 15, from the `kern` table alone, so a font with only `GPOS` pairs is not kerned there (modes 12 and 14 and no mode measured); lookup flags, the second glyph's values and device or variation tables are not read, so a variable font kerns as its default instance. Ligatures (`w14:ligatures`) are not applied |
| A justified line in compatibility mode 15 | its spaces may shrink by up to a quarter of their width for its last word to fit; a word that fits only so stays when shrinking costs no more than breaking before it, the stretch measured against half the spaces' width. Measured in Arial, Calibri and Aptos, one line at a time: Word did not look ahead to later lines in the probes |
| A document below compatibility mode 15, one with no settings part or none naming a mode included | justified lines do not shrink their spaces; a left-aligned table hangs its first cell's left margin outside its indent, unless only a table style apart from the default table style sets that margin, or the package has no table style at all; a space after a picture wider than its line starts the next line; a picture, or a tab to a default stop, that does not fit after a line's leading spaces, there or at a paragraph's start, starts the next line, leaving the spaces a line of their own |
| A custom tab stop at or past the right indent | below compatibility mode 15, kept however far and whatever its alignment, the text after it running past the page's edge as in Word and wrapping only 22 in (1,584 pt) from the column's left edge (one probe: between 1,567 and 1,599 pt). In mode 15, a stop of any alignment up to the column's edge is kept; a left stop past it takes a line of its own, starting one after text or leading spaces but not after a list label, and the text after it the next line; a right, center or decimal stop past it ends its text at the right indent. A stop at the right indent counts as past it. A stop, custom or default, whose text does not fit goes to the next line with it; in mode 15 a right, center or decimal stop at the column's edge ends its text there. In both, a justified line carried past its right indent is not justified. Measured in the body and one table cell, in left-aligned, justified, centred and right-aligned paragraphs and list items |
| A heading kept with the next paragraph | moves with it where that paragraph moves whole (keep-lines, or three lines under widow control) or where its footnote moves it; a manual page break ends what it has to fit |
| Links, bookmarks and the outline | link rectangles and destinations at Word's offsets (2.16 pt) |
| Margins, gutter and paper | mirror margins (`w:mirrorMargins`) swap the left and right margins on pages showing an even number (the number shown, not the page's place), for the body, headers, footers, notes and objects positioned from the margins; the gutter is added to the left margin, the right with `w:rtlGutter`, or the top with `w:gutterAtTop`, which also stops the margins mirroring; with distinct even headers and no mirror margins the gutter goes to the other side on even pages, and with neither it stays on the same side of every page; the paper is `w:pgSz`'s width and height whatever `w:orient` says, as Word draws it (15 Word probes: every line's left edge and every object across the page within 0.5 pt); a negative top or bottom margin is exact, its absolute value, which no header or footer moves, and a page with no header (footer) starts (ends) its body at the top (bottom) margin, whatever the header (footer) distance (36 Word probes in modes 12, 14 and 15: every page's first body line as Word's); with a page background (`w:background`) every header the first section names ends with one more empty paragraph (a later section's does not), a page with no header shows an empty paragraph in the style named `header` and that one, and a page with no footer one in the style named `footer` (24 Word probes, within 0.34 pt) |

The [CHANGELOG](../CHANGELOG.md) gives each rule in full.

### What `strict` refuses

Two codes always refuse the export: `pdf_not_yet_drawn` (the engine does
not draw the construct, so a PDF would leave it out) and
`pdf_footnote_layout_unsupported` (the layout cannot place the notes as Word
does). Every other code is a warning: the PDF is written and the report says
what it left out or changed. `--strict` (`PdfOptions::strict`, `strict:
true`) refuses any warning with `pdf_not_faithful`, so a strict PDF has
nothing known to differ from Word beyond [the deferred
list](#deferred-without-a-warning).

A warning has one of four reasons: the construct is **not drawn** (left
out), **approximated** (drawn another way), **unmeasured** (drawn by the
nearest measured rule where Word was not measured, and the case can move a
line, a page break or the text shown), or **outside v1** (non-Latin
scripts). Unless a row says otherwise, `preflight` (`docrs pdf --preflight`)
finds it before drawing; "found by layout" means only a render reports it.

| Code | Reported for | Reason |
| -- | -- | -- |
| `pdf_not_yet_drawn` | VML pictures and horizontal rules; links on pictures and shapes; run borders (`w:bdr`) and bar borders; diagonal cell borders; fields other than page fields, contents, hyperlinks, dates, document properties, `MERGEFIELD` and `INCLUDEPICTURE` (`REF`, `SEQ`, …) and the `w:pgNum` page number | not drawn; always refused |
| `pdf_footnote_layout_unsupported` | footnotes beneath the text, footnote columns, endnotes at several section ends, a note table split across pages, a continuation notice with content, a note cited only from another note | not placed as Word places them; always refused |
| `pdf_chart_skipped`, `pdf_smartart_skipped`, `pdf_object_skipped` | charts, SmartArt, embedded objects | not drawn |
| `pdf_drawing_fallback_used` | a chart or SmartArt drawn as the picture the document keeps in its place | approximated |
| `pdf_shape_skipped`, `pdf_text_box_skipped`, `pdf_watermark_skipped` | shapes, text boxes, watermarks; a header's or footer's DrawingML text box with no wrapping, outside a table, unrotated and unflipped, with a plain fill and outline and horizontal text is drawn | not drawn |
| `pdf_columns_ignored` | several columns, laid out as one | approximated |
| `pdf_wrap_ignored` | text wrapping around floating objects, except a header's or footer's top-and-bottom or full-width square object across the body's top or bottom margin, and a header's tight or through object across the body's top: in the body, a tight or through wrap, and one in a header or footer table; found by layout, a header's or footer's object beside text or brought into the column only by its distance from text, a tight or through polygon leaving room beside it, one across the middle of the body, and from compatibility mode 15 a header's own lines under one placed from a margin, and a footer under a header past the top margin whose last layout moves none of its lines where the one before did | approximated |
| `pdf_equation_linearized` | equations, drawn as one line of linear text | approximated |
| `pdf_image_unsupported` | TIFF, EMF, WMF, SVG and other unread pictures, and a picture whose part is missing, drawn as a grey box with a cross | not drawn |
| `pdf_image_profile_ignored`, `pdf_image_animated` | a picture's colour profile; an animation, drawn as its first frame | approximated |
| `pdf_text_unsupported` | right-to-left, complex scripts, CJK, ruby, combining marks, emoji sequences the emoji font does not join: no shaping | outside v1 |
| `pdf_justification_unsupported` | distributed, kashida and Thai justification, drawn as ordinary justification | approximated |
| `pdf_revisions_flattened` | tracked changes and comments: the final text, no comments | approximated |
| `pdf_field_cached` | `DATE`, `TIME`, `PRINTDATE` (the saved value); a page field layout does not compute (`PAGE extra`, a bare `PAGEREF`), or in a note or separator; a contents entry whose number is plain text; a field without an end; a page reference to a bookmark layout does not place; a property field naming a property the document does not have as text, or setting one (the saved value); `MERGEFIELD` and `INCLUDEPICTURE` (the saved result, as Word shows them unmerged and not updated); a body property field marked `w:dirty`, in a document with `w:updateFields` (one with no `separate` included), or whose saved result is empty (the current property; one whose result spans paragraphs keeps what is saved); an endnote's property field, or one in another field's result (the saved result) | approximated, or unmeasured |
| `pdf_field_format_approximated` | a page number in words, as an ordinal or through a numeric picture, chapter numbers, a note number format the engine does not write, a page number past 780 in letters or 3999 in roman numerals (written as Word writes a formula field: repeated M to 32767, past that and past 780 letters Word's error text, which Word draws bold); a property field's number or date format (`\#`, `\@`, `\* Roman`, `CardText` …), a second case switch, or a case Word was not measured on (`\* Caps` on `well-known` or an all-capitals `O'NEIL`, a word starting with punctuation or a digit, `ß`); `\* CHARFORMAT` (drawn in its result's formatting); a contents number to a page numbered 0 in letters or roman numerals (a space); a list starting below 0 or past 2147483647, or a section numbering pages below 0 or from past 780 (the nearest number read; found by layout) | approximated, or unmeasured |
| `pdf_field_switch_ignored` | a page reference's `\p` (the page number, not "above" or "below"); another switch of a property field | approximated |
| `pdf_story_overflow` | a header or footer reaching past the middle of the page, cut off there: in mode 15 Word lays the whole story out and the body gives way, and the lines from half the page less 10 pt on are left out; below compatibility mode 15, a picture reaching past half the page in a header or footer table. Found by layout | approximated, or unmeasured |
| `pdf_decoration_approximated` | a paragraph, table or cell border style the PDF does not draw, drawn as a single line ("border", "table border"); cell or table shading in a pattern other than clear or solid, drawn as one colour ("table shading"); a double or triple table border meeting a border of another style or width, drawn crossing it ("table border join"); a paragraph's border or shading in a table cell, a table style's included, drawn around its text inside the cell's margins and clipped to the cell, measured in Word on boxes, side borders, joined paragraphs, indents and split rows, not in every combination ("paragraph border or shading in a table cell") | approximated, or unmeasured |
| `pdf_layout_feature_ignored` | page borders, line numbers, frames (but a footer's frame from the text with no wrap, placed beside its lines as Word places it), drop caps, floating tables, cell spacing, rotated text, mirrored indents, vertical justification, automatic hyphenation (ignored); book fold printing (`w:bookFoldPrinting` or `w:bookFoldRevPrinting`, which Word prints as booklet sheets of two pages: a PDF page per page); a positional tab (`w:ptab`), laid out as a tab stop at its alignment between the margins or the indents, with its leader, measured in Word on left, centred and right tabs, leaders, a table cell and text past the tab, not in every combination; see the next table for what layout finds | approximated, or unmeasured |
| `pdf_note_reference_dropped` | a note reference in a header or footer, or to a note the document does not have, left out with its mark | not drawn |
| `pdf_link_scheme_skipped` | a link with a scheme other than `http`, `https`, `mailto`, `tel` or a bookmark: its text without the link | not drawn |
| `pdf_link_target_missing` | a link to a bookmark the document does not have: its text without the link (Word writes a link that goes nowhere) | not drawn |
| `pdf_font_substituted` | a family or style drawn and measured in another (a declared fallback, an untested alias, another style of the family, a face whose licence forbids embedding), and an empty paragraph whose mark is measured by one (found when drawing) | approximated |
| `pdf_glyph_missing` | a character its font lacks, drawn and measured in a fallback; a check mark, cross, arrow, geometric shape or ballot box is measured in the face Word for Mac takes it from and drawn by that face or the built-in symbol font, with no warning: for these, Word for Mac's cascade comes first and a declared fallback serves only the characters it does not model; where Word draws a font's missing-glyph box (Open Sans's arrows, squares and circles, Cambria Bold's ⇒) the PDF draws the symbol (found when drawing; a refusal when nothing has it) | approximated |
| `pdf_symbol_substituted` | a Symbol, Wingdings or other symbol drawn as what it stands for in another font, or as a box (found when drawing) | approximated |
| `pdf_font_not_embedded` | with `--allow-unembedded`, a font referenced by name only (found when drawing) | approximated |

`pdf_layout_feature_ignored` subjects for cases Word was not measured on or a
layout feature not followed. Layout finds them, so only a render reports them,
except the last two, which `preflight` finds:

| Subject | Construct | Drawn |
| -- | -- | -- |
| merged cell alignment across pages | a centred or bottom-aligned vertically merged cell a page break cuts inside one of its rows, with content going on to the next page, nested in a cut row, or in a footnote or endnote | aligned to the top |
| merged cell line beside a page break | a row splitting where a running merge then keeps no line (the line moves on, as in Word, but the rows after it can sit a line lower than Word's), one more line of a running merge moved by widow control (mode 15), and a page break beside a merged cell's line hanging below the row | the row grows to hold the line and the closing border, or splits or moves |
| header cell merged into the rows below | a vertically merged cell running from a repeated header row into the rows below | drawn again over the next rows |
| text below an exact-height row | a line of text whose baseline is below a row of exact height, which Word clips (empty lines and descenders past the row do not warn) | drawn past the row, over what follows or past the bottom margin |
| a set row height past the bottom margin | a continued row part whose set height the bottom margin cuts | ended at the margin |
| title page or vertical alignment of a section starting mid-page | a section that starts on a page another opened, with its own title page header or footer, or a vertical alignment | by the section rules |
| a note separator's spacing, an indented continuation separator, an endnote continuation separator, an endnote continuation notice, an endnote above footnotes, space after above footnotes, body text above a note going on, a continuation notice's room, a split note's paragraph spacing, widow control in a split note | note separator spacing and placement Word was not measured on: below mode 15 where the settings list the separators; where they do not, spacing set on the endnote or continuation separator's own paragraph (zero included), on the footnote separator below mode 15, or inherited by the endnote separator; in mode 15, a footnote separator with spacing of its own whose line is not single, or with a note going on, or a note split where widow control would not break it; a continuation separator spaced unlike its separator, except a listed footnote one's space before and after in mode 15; a full-width continuation separator in an indented paragraph; one page of a note going on into the next section where no blank page takes it; a continuation notice, or a split note with paragraph spacing, below mode 15; in mode 15, an endnote paragraph on a page with footnotes; below mode 15, a note going on where the separator's line alone would leave room for more of it, a line with listed separators whose space after would not fit above the footnotes, body text under a note going on from the page before with unlisted separators (Word can fit one more line), and endnotes going on to another page with unlisted separators (no continuation separator), starting the page with a new note or a continuation notice | the nearest measured case |
| East Asian line height | a font with an `OS/2` table and Han, kana or Hangul glyphs that claims no East Asian code page (the ordinary line); PingFang, and fonts with CFF outlines and such glyphs (the taller line where the rule gives it) | as given |
| picture position in a table cell | a picture anchored in a cell other than by an offset from its column or character and from its paragraph or line | placed as in the body |
| spacing beside a picture under balanced byte widths | a paragraph with an inline picture and text in a document with `w:balanceSingleByteDoubleByteWidth`: with the six other Word 2003 East Asian settings (`w:spaceForUL`, `w:doNotLeaveBackslashAlone`, `w:ulTrailSpace`, `w:doNotExpandShiftReturn`, `w:adjustLineHeightInTable`, `w:useFELayout`) Word leaves 0.15 em more after the picture; with this setting alone, or those six without it, it does not. Warned whatever the other settings | without that space, so a line can break later than in Word |

### Deferred without a warning

These are drawn with no warning, so `strict` accepts them. Most differ from
Word by a sub-point distance or are unmeasured drawing details that move no
line. The nested-table rows and the two non-Latin rows are larger or can move
a line; they are listed here because a warning would refuse ordinary
documents.

| Construct | Difference |
| -- | -- |
| Table lines | a line between rows starting 0.48 pt early beside a merged column; column positions one 1/300 in (0.24 pt) step off; a horizontal line ending one step past the right line |
| Superscripts and subscripts | within 0.6 pt of Word's baseline (Baskerville Old Face among the gaps) |
| Underline shapes | measured in two faces (Inter, Times New Roman); other faces drawn by the same rule |
| Highlight and shading of trailing spaces | unmeasured |
| `w:between` borders at a page's top; borders of a paragraph with a hanging indent | unmeasured |
| Leader dots of a tab with character spacing | unmeasured (the dot count) |
| Pictures: stacking and cutting | the order of header and body pictures, a behind-text picture under shading, pictures in footnotes and in vertically aligned sections, and how a picture larger than its page is cut, unmeasured |
| Table border joins | a single border of 1.625 to 2.125 pt against a double of 0.5 pt; joins of double borders of one width beyond a one-row table; a double border closing a page; the borders where a nested table breaks between its rows (no closing or opening border is drawn at the cut, the page ending and starting with the inside line even where the top or bottom border differs): unmeasured, drawn by the measured rules |
| A nested table after a paragraph of its own paragraphs' style in a cell, that style spaced and its table style formatting the first column (the banded template) | the nested table starts 2–4 pt lower than in Word and the text after it 2 pt higher, every line on Word's page |
| A nested table of automatic width in a cell with side margins, or with a cell to its right | unmeasured: shrunk to fit inside the cell's margins and borders. If Word does not shrink it there, its columns are narrower than Word's by up to the cell's left margin and the borders, about 6 pt, so a line can break earlier and the rows below sit a line lower. The converters write set widths, drawn as Word draws them |
| Greek and Cyrillic text in fonts other than Arial and Times New Roman | drawn when the font has it; line breaks unmeasured |
| Other non-Latin text | v1 is English (Latin) only: scripts that need shaping are reported (`pdf_text_unsupported`); others a font covers are drawn unmeasured |
| PDF/A, tagged (accessible) PDF, encryption | not written |

## Known limitations

- **Block-level placeholder controls:** paper-docx only records `sdt` on atoms for inline controls. So for a block-level control showing placeholder text, a partial replacement is allowed and `w:showingPlcHdr` / `PlaceholderText` styling are not cleared. docrs keeps this behaviour for parity (`tests/cases/m3-structure-refusals.json`).
- **`diagnose`** mirrors paper-docx's shallow check: it reports `broken-rel.docx` as readable while `open` refuses it.
- **Markdown:** LaTeX outside the supported subset, SVG images and HTML outside the supported subset (unknown tags, reported by name; their text is kept) are not converted. Remote images are never fetched; local images are read only from the `resource_dir` the caller names (the CLI: the Markdown file's directory or `--resource-path`), never by an absolute, UNC or `file:` path or one leading out of it. A picture whose resolution is zero is sized at 96 dpi (`Image::layout_dimensions`); `Image::width` keeps upstream's `ZeroDivisionError` (`zero_division`). HTML browsers do not display (`head`, `title`, `style`, `script`, `template`, `noscript`, …) is dropped with its content (`html_element_skipped`). Tables are at most 63 columns, Word's limit: wider spans are cut back and cells past the last column are merged into it (`table_columns_clamped`). Sources nested deeper than 128 levels (`MAX_NESTING_DEPTH`) are refused (`resource_limit`, `markdown_nesting_too_deep`).
- **Table of contents page numbers** estimate Word for Mac's layout. Word for Windows uses other font metrics, so its numbers can differ for some fonts (Aptos, Times New Roman). Footnotes, endnotes and sections are laid out; floating objects take no room in the text, and several columns are laid out as one.
- **Platforms:** CI tests on Linux, macOS and Windows, and runs the independent loader check, in another office suite, on Linux.
