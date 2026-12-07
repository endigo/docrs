# PDF warning codes (experimental)

A PDF report (`PdfReport`, `docrs pdf --json`, `pdfReport` in Node) lists
what the PDF leaves out or changes: one warning per code and subject, with a
message, a count and the first ten locations. Two codes always refuse the
export: `pdf_not_yet_drawn` and `pdf_footnote_layout_unsupported`. Every
other code lets the PDF be written, unless `strict` is set, which refuses
any warning with `pdf_not_faithful`. What raises each code, and why, is in
[compatibility.md](compatibility.md#what-strict-refuses).

The table is `docrs::pdf::WARNING_CODES`.

| Code | Meaning |
| -- | -- |
| `pdf_not_yet_drawn` | the PDF engine does not draw this yet; a PDF would leave it out |
| `pdf_chart_skipped` | a chart is left out of the PDF |
| `pdf_smartart_skipped` | a SmartArt graphic is left out of the PDF |
| `pdf_object_skipped` | an embedded object (OLE object, ActiveX control, imported document) is left out of the PDF |
| `pdf_shape_skipped` | a drawn shape is left out of the PDF |
| `pdf_text_box_skipped` | a text box is left out of the PDF with the text inside it |
| `pdf_watermark_skipped` | a watermark is left out of the PDF |
| `pdf_columns_ignored` | a section with several columns is laid out in one column |
| `pdf_wrap_ignored` | text does not wrap around a floating object |
| `pdf_drawing_fallback_used` | a chart or SmartArt graphic is drawn as the picture its document keeps in its place |
| `pdf_equation_linearized` | an equation is drawn as a line of text |
| `pdf_image_unsupported` | an image in a format the PDF engine does not draw (TIFF, EMF, WMF, a compressed bitmap, …) is left out of the PDF |
| `pdf_image_profile_ignored` | an image's embedded colour profile is ignored: its colours are drawn as plain RGB, grey or CMYK |
| `pdf_image_animated` | an animated image is drawn as its first frame |
| `pdf_text_unsupported` | text that needs more than Latin script (right-to-left, complex scripts, CJK, ruby, combining marks, emoji sequences) may be drawn wrongly |
| `pdf_layout_feature_ignored` | a layout feature (page borders, line numbers, frames, drop caps, floating tables, cell spacing, rotated text, vertical page justification, automatic hyphenation, book fold printing, a merged cell's vertical alignment across pages, note separator placement Word was not measured on, a header's merged cell running into the rows below a repeated header, the clipping of text below an exact-height row, a page break beside a merged cell's hanging line, the line height of a font with Han, kana or Hangul glyphs that claims no East Asian code page, a picture's position in a table cell, the wider space Word leaves beside a picture under balanced single and double byte widths), or is drawn where Word was not measured (a row's set height cut by the bottom margin after a page break, a title page or vertical alignment of a section starting mid-page, the line height of PingFang or of a font with CFF outlines and East Asian glyphs, a positional tab laid out as a tab stop at its alignment) is ignored or approximated |
| `pdf_revisions_flattened` | tracked changes and comments are not shown: the PDF shows the text as if every change were accepted |
| `pdf_field_cached` | a field shows the result saved in the document, not the one Word would compute (a merge field and a linked picture field included), or a body document property field shows the current property where what Word shows is unmeasured, or an endnote's property field or one inside another field's result shows a saved result Word was not measured to keep |
| `pdf_decoration_approximated` | a border style the PDF does not draw is drawn as a single line, a double or triple table border meets an unlike one in a join not drawn as Word draws it, or a paragraph border or shading in a table cell is drawn where Word was not measured in every case |
| `pdf_field_switch_ignored` | a field switch is ignored: a page reference's \p shows the page number, not "above" or "below" |
| `pdf_field_format_approximated` | a page number asked in words, as an ordinal or through a numeric picture, or a note number in a format the PDF engine does not write, is shown in arabic digits; a page number past 780 in letters or 3999 in roman numerals is written as Word writes a formula field (repeated M to 32767, past that and past 780 letters Word's error text, which Word draws bold), unmeasured on page numbers; a document property is shown without such a format; a page reference or contents number to a page numbered 0 in letters or roman numerals is a space, as Word writes such a page number, measured for a header's reference only; a list or page number start out of range is drawn as the nearest number read; a field's \* CHARFORMAT is ignored |
| `pdf_story_overflow` | a header or footer reaching past the middle of the page is cut off, or below compatibility mode 15 holds a table with a picture reaching that far |
| `pdf_justification_unsupported` | distributed, kashida or Thai justification is drawn as ordinary justification |
| `pdf_footnote_layout_unsupported` | footnotes or endnotes placed beneath the text, in columns or at section ends, or a note's table split across pages: the PDF engine cannot place them as Word does |
| `pdf_note_reference_dropped` | a note reference in a header or footer, or to a note the document does not have, is left out with its mark |
| `pdf_link_scheme_skipped` | a link uses a scheme other than http, https, mailto, tel or a bookmark; its text is kept without the link |
| `pdf_link_target_missing` | a link goes to a bookmark the document does not have; its text is kept without the link |
| `pdf_font_substituted` | a font or style was drawn and measured with another one, so lines may break differently than in Word |
| `pdf_glyph_missing` | a character its font lacks was drawn and measured with a fallback font |
| `pdf_symbol_substituted` | a symbol was drawn as the character it stands for in another font, or as a box |
| `pdf_font_not_embedded` | a font is referenced by name and not embedded; viewers without it substitute another |

A picture reported as `pdf_image_unsupported` is drawn as a grey box with a
cross.

A family supplied in italic faces alone draws its upright text in them, and
its bold in the bold italic, as Word for Mac does with only those faces
installed. When the bundled table has that family's upright style, or a
licence forbids embedding it, this is the `pdf_font_substituted` warning with
subject `style`, as before. Otherwise, for a family the bundled table does
not know or for faces the document embeds, each family and style drawn so is
a `pdf_font_upright_from_italic` note naming the face drawn, as `Brand
Regular (drawn in Brand Italic)`, which `strict` does not refuse. Supply the
upright font files to draw it upright. The report's `fonts` gives each face
drawn (`selected_family`, `selected_bold`, `selected_italic`; for `symbols`,
`selected_bold` is `false` when `synthesized` is). A conversion's contents
page numbers give a `font_upright_from_italic` note for each such face that
measures text, a paragraph mark with no text aside, and
`Layout::upright_from_italic` lists the same faces.

## Notes

A report's `notes` (`notes` in `docrs pdf --json` and in Node; `note:`
lines on the command line) list what the PDF changes without changing what
a reader sees enough to refuse: no check refuses a note, `strict` included.
They are tallied as warnings are.

| Code | Meaning |
| -- | -- |
| `pdf_image_downsampled` | a picture over the per-image pixel budget is drawn with fewer pixels, the most at its shape the budget allows, at the size and place Word draws it |
| `pdf_font_alt_name_used` | a font neither the document nor the supplied fonts have is drawn and measured in its font table altName, as Word draws it without that font; with the font, Word breaks lines differently |
| `pdf_font_upright_from_italic` | a family with italic faces alone draws its upright text in an italic face, as Word draws it; supply the upright font files to draw it upright |

A picture of more pixels than `max_image_pixels`, up to four times as many,
is reduced to the most pixels at its shape the budget allows, each pixel
the average of the area it covers, transparency included. A JPEG is
encoded again as a baseline JPEG at quality 90 (CMYK is kept as decoded
samples); any other picture is compressed losslessly, its rows behind
PNG's Paeth predictor. Word for Mac embeds pictures at their own size, so
the PDF differs from Word's only in the picture's pixel count: its size
and place on the page are the same. The picture's own pixels count toward
`max_document_pixels`, which bounds the decoding work a document asks for.

A picture past four times the budget is refused with `max_image_pixels`,
its `allowed` four times the budget. One over the budget that cannot be
reduced as it decodes is refused with `max_image_pixels` too, its `allowed`
the budget and its message naming why: an interlaced PNG or GIF, a
progressive JPEG, a JPEG whose first scan lacks a component, or a picture
wider than 65,535 pixels. A reduced JPEG whose data ends before its last
row, or whose MCU has more than ten blocks, is unreadable
(`pdf_image_unsupported`).

## Errors that are not warnings

A refusal exits 3 on the command line, a resource limit 4 and an invalid
argument 2.

| Reason | Kind | When |
| -- | -- | -- |
| `pdf_not_faithful` | refusal | `strict` is set and the report has a warning |
| `pdf_font_program_missing` | refusal | no font program that may be embedded for a family and style, a font whose licence (`fsType`) forbids embedding counting as missing; `details.missing_fonts` lists every one, with the name the document gives it (`family`), the family it resolves to (`resolved`) and the families that would draw it (`candidates`) |
| `pdf_glyph_missing` | refusal | no font in the chain has a character (when a fallback has it, a warning instead; a check mark, cross, arrow, geometric shape or ballot box is measured in Word's face for it and drawn, with no warning) |
| `pdf_page_size` | refusal | a page side outside 3 to 14,400 pt |
| `pdf_layout_not_converged` | refusal | page numbers and page breaks do not settle |
| `max_pdf_pages`, `max_output_bytes`, `max_pdf_content_bytes`, `max_image_pixels`, `max_document_pixels`, `max_layout_work`, `max_layout_lines`, `max_property_text`, `max_label_text`, `max_link_text`, `max_part_name_bytes`, `max_xml_nodes` (also the table grid slots layout builds: rows times grid columns and one), `max_xml_units` | resource limit | a budget is passed |
| `pdf_font_embedding_unsupported` | invalid argument | a CID-keyed CFF font whose licence forbids subsetting, which would have to be embedded whole |
| `pdf_font_embedding_restricted`, `pdf_font_no_outlines` | invalid argument | the font embedder's own checks of a licence that forbids embedding and of a font without outlines; a render passes such fonts over or rejects them before it gets there |
