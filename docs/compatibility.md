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
in [pdf-warnings.md](pdf-warnings.md).

### Fidelity

The corpus is 93 documents: 21 reference templates × 4 inputs (two Markdown,
editor HTML, TipTap JSON) and 9 PDF fixtures. Each was rendered from its
`.docx` with `docrs pdf` and compared line by line with the PDF Word for Mac
16.115.2 saves of the same file. Measured 2026-11-29 on `pdf/engine` at
`9257e92`.

| Measure | Result |
| -- | -- |
| Documents rendered | 93 of 93 |
| Documents rendered under `--strict` | 69 of 93; 24 refused by design (21 have equations, 4 right-to-left text, one both) |
| Documents with Word's page count | 93 of 93 |
| Word's lines on Word's page | 5,065 of 5,251 |
| Word's lines with the same break | 4,848 of 5,251, a lower bound |
| Documents with no matched baseline over 0.5 pt off | 83 of 93 |

A line counts when it has a letter or digit, and breaks the same when a line
of ours has the same letters and digits. Some lines that PDFKit, which reads
both PDFs, merges differently (table cells without margins, equations) count
as different. The [corpus report](../tools/pdf/corpus-report.md) has the
table of all 93 cases and the open disagreements, and
[tools/pdf](../tools/pdf/README.md) the method.

The figures hold with the fonts the report names, Word's own or the copies
Word for Mac uses, Word's Symbol and Wingdings among them: with macOS's
versions of those two, 50 documents instead of 83 have no matched baseline
over 0.5 pt off. A substituted font, a synthesized style or a fallback can
break lines differently, and is reported.

Underlines, borders, shading, tab leaders, tables, superscripts, equations,
links and footnote separators follow measurements of Word for Mac's own PDFs
(see the [CHANGELOG](../CHANGELOG.md)). Word for Windows uses other line
metrics for some fonts (Aptos, Times New Roman), so it can paginate
differently from both.

A font whose `OS/2` claims a Japanese, Chinese or Korean code page takes 1.3
times its `hhea` ascender plus descender as its line, without the line gap, as
in Word for Mac: measured with Latin text in 26 families at 11 and 20 pt,
within 0.25 pt. MS Gothic, Arial Unicode MS and Brush Script MT are among
them. So does a font with no `OS/2` table that has Han, kana or Hangul glyphs
(AppleGothic, AppleMyungjo, measured at the same sizes). A font that has an
`OS/2` table and such glyphs but claims no such code page takes the ordinary
line; Word was not measured on one (`pdf_layout_feature_ignored`, "East Asian
line height"; the preflight does not report it). PingFang, and fonts with CFF
outlines and such glyphs, were not measured: those that would take the taller
line do, with the same warning.

### Known gaps

| Construct | In the PDF |
| -- | -- |
| Several columns | one column (`pdf_columns_ignored`) |
| Text boxes, shapes, watermarks | left out (`pdf_text_box_skipped`, `pdf_shape_skipped`, `pdf_watermark_skipped`) |
| Charts, SmartArt, embedded objects | left out, or the picture the document keeps for them (`pdf_chart_skipped`, `pdf_smartart_skipped`, `pdf_object_skipped`, `pdf_drawing_fallback_used`) |
| Text wrapping around floating objects | none (`pdf_wrap_ignored`) |
| Right-to-left, complex scripts, CJK, ruby, combining marks, emoji sequences | no shaping; may be drawn wrongly (`pdf_text_unsupported`) |
| Other non-Latin text (Greek, Cyrillic) | drawn when a font has it, without a warning; checked against Word for line breaks in Arial and Times New Roman only |
| TIFF, EMF, WMF, SVG and other unread pictures | grey box (`pdf_image_unsupported`) |
| Tracked changes and comments | final text, no comments (`pdf_revisions_flattened`) |
| `DATE`, `TIME`, `PRINTDATE` | saved value (`pdf_field_cached`) |
| A document property field with a number or date format (`\#`, `\@`, `\* Roman`, `CardText` …), two case switches, or a case Word was not measured on (`\* Caps` on `well-known` or an all-capitals `O'NEIL`, a word starting with punctuation or a digit, `ß`) | the property without it, or cased by the measured rule (`pdf_field_format_approximated`) |
| `TITLE`, `SUBJECT`, `AUTHOR`, `KEYWORDS` and `DOCPROPERTY` in the body and footnotes | saved result, and nothing for a field with none, as Word for Mac exports it, without a warning; headers and footers show the current property. Measured on complex and `w:fldSimple` fields in body paragraphs and table cells, and a complex field in a footnote; the rule is also applied to endnotes and to a field inside another field's result, which were not measured (`pdf_field_cached`, "unmeasured document property"). Estimates for a `.docx`'s contents page numbers use the current property in the body |
| A body `TITLE`, `SUBJECT`, `AUTHOR` or `DOCPROPERTY` marked `w:dirty`, in a document with `w:updateFields` (one with no `separate` included), or whose saved result is empty | current property (`pdf_field_cached`; a result spanning paragraphs stays as saved): what Word shows is unmeasured. docrs sets `w:updateFields` when it inserts a field (page, date, reference, caption, contents) or composes content holding one, and for some converted contents |
| A list starting below 0 or past 2147483647, or a section numbering pages below 0 or from past 780 (Word for Mac saves no PDF of the latter) | the nearest number read (`pdf_field_format_approximated`); the preflight does not report it |
| Equations | one line of linear text (`pdf_equation_linearized`) |
| Page borders, line numbers, frames, drop caps, floating tables, cell spacing, rotated text, mirrored indents, vertical justification, automatic hyphenation | ignored (`pdf_layout_feature_ignored`) |
| VML pictures and horizontal rules, links on pictures and shapes | refused (`pdf_not_yet_drawn`) |
| Positional tabs, run and bar borders, diagonal cell borders, paragraph borders or shading in a table cell | refused (`pdf_not_yet_drawn`) |
| A centred or bottom-aligned vertically merged cell a page break cuts inside one of its rows, with content going on to the next page, nested in a cut row, or in a footnote or endnote | aligned to the top (`pdf_layout_feature_ignored`); the preflight does not report it. Between rows with all its content on the first page, it is aligned in that page's part, as Word does |
| A double or triple table border meeting a border of another style or width (two doubles of one width are drawn as Word draws them) | drawn crossing it (`pdf_decoration_approximated`, "table border join") |
| Unmeasured: a single border of 1.625 to 2.125 pt against a double of 0.5 pt; joins of double borders of one width beyond a one-row table, and a double border closing a page | drawn by the measured rules, without a warning |
| A page break inside a row with a set height (one whose set height does not fit moves instead, as Word does) | the row splits, its part closes at the page's bottom and a continued part keeps the set height, as Word does; where the bottom margin cuts that height, which Word was not measured on, it ends at the margin (`pdf_layout_feature_ignored`, "a set row height past the bottom margin"; the preflight does not report it) |
| A row at a page's foot where a cell with a line left can place none there, a paragraph's first line alone counting as none under mode 15's widow control | the row moves whole to the next page, as Word does; one at the top of a page splits all the same, the other cells going on alone |
| A nested table broken between its rows, or below header rows of its own | broken there without repeating its header rows, as Word does; no closing or opening border is drawn at the cut, the page ending and starting with the inside line even where the top or bottom border differs (Word's borders at the cut are unmeasured) |
| A nested table after a paragraph of its own paragraphs' style in a cell, that style spaced and its table style formatting the first column (the banded template) | the nested table starts 2–4 pt lower than in Word and the text after it 2 pt higher, every line on Word's page. Without a warning |
| A package with no styles part, or a styles part leaving out a half of `w:docDefaults` | Word's measured defaults for what is left out, below the styles': without `w:rPrDefault`, the theme's minor font (Aptos without a theme), 12 pt, kerned; without `w:pPrDefault`, 8 pt after and 278/240 line spacing. An empty half that is present gets none |
| A document below compatibility mode 15, one with no settings part or none naming a mode included | as Word lays it out in Compatibility Mode: justified lines do not shrink their spaces, and a left-aligned table hangs its first cell's left margin outside its indent, unless only a table style apart from the default table style sets that margin, or the package has no table style at all. A space after a picture wider than its line starts the next line, taking a line of its own when the next word does not fit after it. A picture or a tab that does not fit after a line's leading spaces, there or at a paragraph's start, starts the next line, leaving the spaces a line of their own |
| A table row's cells with differing top or bottom margins, and a row splitting at a page's foot | as Word does: every cell takes the row's widest top margin and widest bottom margin; each line kept at a page's foot needs that bottom margin below it, and a paragraph's last line its space after as well, the part closing below the margin; the last line moves on when only the space after a cell's last paragraph does not fit (a vertical merge's text is not held to that space). Widow control applies in mode 15 and not below. A part that starts with a paragraph keeps its space before less the space after above it, as Word does |
| A header or footer line with a picture that reaches past half the page from the story's top | below compatibility mode 15, the story ends before that line and the rest takes no room, as Word does (on A4, Word kept a line ending 417.65 pt down and left out one ending 426.5 pt down), without a warning. A picture that far down in a header or footer table is unmeasured and reported (`pdf_story_overflow`). In mode 15 Word lays the whole story out and the body gives way, which is not followed: the lines from half the page less 10 pt on are left out and reported |
| Unmeasured: a title page with its own header or footer, or a vertical alignment, of a section starting on a page another opened | drawn by the section rules (`pdf_layout_feature_ignored`, "title page or vertical alignment of a section starting mid-page"; the preflight does not report it) |
| A row splitting at a page's foot inside a vertical merge or a nested table | as Word does: a merge going on below the row keeps no line ending below what the other cells keep, even if it then keeps none, one ending in the row keeps what fits; a nested table's lines need their own cell's bottom margin as well as the outer one, and a paragraph before a nested table its space after |
| Such a row where the running merge then keeps no line | the line moves on, as in Word, but the rows after it can sit a line lower than Word's, which reflows the merge into them (`pdf_layout_feature_ignored`, "merged cell line beside a page break"; the preflight does not report it). The same warning where widow control (mode 15, unmeasured) moves one line more of a running merge |
| Unmeasured: a page break beside a merged cell's line hanging below the row | the row the page ends with grows to hold the line and the closing border, or splits or moves to the next page (`pdf_layout_feature_ignored`, "merged cell line beside a page break"); the preflight does not report it |
| Unmeasured: a nested table in a cell with side margins, or with a cell to its right | no wider than its cell: an automatic width shrinks, another's last column gives up what borders push past the cell (a fixed one as wide as a cell with default margins matches Word). Without a warning |
| A row of exact height with a line of text whose baseline is below the row (Word clips it) | drawn past the row, over what follows or past the bottom margin (`pdf_layout_feature_ignored`, "text below an exact-height row"); the preflight does not report it. Empty lines and descenders past the row do not warn |
| A vertically merged cell running from a repeated header row into the rows below | drawn again over the next rows (`pdf_layout_feature_ignored`, "header cell merged into the rows below"); the preflight does not report it |
| `TITLE`, `AUTHOR`, `SUBJECT`, `KEYWORDS`, `DOCPROPERTY` naming a property the document does not have as text, or setting one | saved value (`pdf_field_cached`) |
| Fields other than page fields, contents, hyperlinks, dates and document properties (`REF`, `SEQ`, `MERGEFIELD`, …), and the `w:pgNum` page number | refused (`pdf_not_yet_drawn`) |
| Note separator spacing: in a compatibility mode below 15 where the settings list the separators; where they do not, any spacing set on the paragraph itself (zero included) on an endnote or continuation separator, or on the footnote separator below mode 15, inherited spacing on an endnote separator, or, in mode 15, a footnote separator setting its own spacing whose line is not single or with a note going on, or a note split where widow control would not break it; below mode 15, a note going on where the separator's line alone would leave room for more of it; a full-width continuation separator in an indented paragraph; one page of a note going on into the next section where no blank page takes it; a continuation notice, or a split note with paragraph spacing, below compatibility mode 15; in mode 15, an endnote paragraph on a page with footnotes; below mode 15, with listed separators, a line on a page with footnotes whose space after would not fit above them; below mode 15, with unlisted separators, body text on a page under a note going on from the page before (Word can fit one more line); endnotes going on to another page with unlisted separators (no continuation separator is drawn), below mode 15, starting the page with a new note or with a continuation notice | drawn as the nearest measured case (`pdf_layout_feature_ignored`, found by layout; the preflight does not report it) |
| Footnotes beneath the text, footnote columns, endnotes at several section ends, a note table split across pages, a continuation notice with content, a note cited only from another note | refused (`pdf_footnote_layout_unsupported`) |
| A picture anchored in a table cell other than by an offset from its column or character and from its paragraph or line | placed as in the body (`pdf_layout_feature_ignored`, "picture position in a table cell") |
| A paragraph with an inline picture and text in a document with `w:balanceSingleByteDoubleByteWidth`. With the other Word 2003 East Asian settings (`w:spaceForUL`, `w:doNotLeaveBackslashAlone`, `w:ulTrailSpace`, `w:doNotExpandShiftReturn`, `w:adjustLineHeightInTable`, `w:useFELayout`) Word for Mac leaves 0.15 em more after the picture; with this setting alone, or those six without it, it does not | without that space, so a line can break later than in Word (`pdf_layout_feature_ignored`, whatever the other settings) |
| A computed field with `\* CHARFORMAT`, which Word writes in its instruction's formatting | in its result's formatting (`pdf_field_format_approximated`) |
| `PAGEREF` and contents numbers to a page numbered 0 in letters or roman numerals | a space, as Word for Mac writes a header's `PAGEREF`; the others are unmeasured (`pdf_field_format_approximated`) |
| Sub-point differences seen in Word: a table line between rows starting 0.48 pt early beside a merged column, column positions one 1/300 in step off, a horizontal line ending one step past the right line; superscripts and subscripts within 0.6 pt | drawn so, without a warning |
| Unmeasured, drawn by the nearest measured rule without a warning: `w:between` borders at a page top and the borders of hanging indents; underline shapes beyond the two faces measured, highlight of trailing spaces; leader dots of a tab with character spacing; the order of header and body pictures, a behind-text picture under shading, pictures in footnotes and vertically aligned sections, and how a picture larger than its page is cut | drawn |
| PDF/A, tagged (accessible) PDF, encryption | not written |

## Known limitations

- **Block-level placeholder controls:** paper-docx only records `sdt` on atoms for inline controls. So for a block-level control showing placeholder text, a partial replacement is allowed and `w:showingPlcHdr` / `PlaceholderText` styling are not cleared. docrs keeps this behaviour for parity (`tests/cases/m3-structure-refusals.json`).
- **`diagnose`** mirrors paper-docx's shallow check: it reports `broken-rel.docx` as readable while `open` refuses it.
- **Markdown:** LaTeX outside the supported subset, SVG images and HTML outside the supported subset (unknown tags, reported by name; their text is kept) are not converted. Remote images are never fetched; local images are read only from the `resource_dir` the caller names (the CLI: the Markdown file's directory or `--resource-path`), never by an absolute, UNC or `file:` path or one leading out of it. A picture whose resolution is zero is sized at 96 dpi (`Image::layout_dimensions`); `Image::width` keeps upstream's `ZeroDivisionError` (`zero_division`). HTML browsers do not display (`head`, `title`, `style`, `script`, `template`, `noscript`, …) is dropped with its content (`html_element_skipped`). Tables are at most 63 columns, Word's limit: wider spans are cut back and cells past the last column are merged into it (`table_columns_clamped`). Sources nested deeper than 128 levels (`MAX_NESTING_DEPTH`) are refused (`resource_limit`, `markdown_nesting_too_deep`).
- **Table of contents page numbers** estimate Word for Mac's layout. Word for Windows uses other font metrics, so its numbers can differ for some fonts (Aptos, Times New Roman). Footnotes, endnotes and sections are laid out; floating objects take no room in the text, and several columns are laid out as one.
- **Platforms:** CI tests on Linux, macOS and Windows, and runs the independent LibreOffice loader check on Linux.
