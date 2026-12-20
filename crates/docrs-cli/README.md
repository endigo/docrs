# docrs-cli

The `docrs` command: find, replace, review, compare and compose Word (`.docx`) files without disturbing what you didn't touch, and convert Markdown, editor HTML or TipTap JSON to Word styled by a template. Built on the [docrs](https://crates.io/crates/docrs) library.

```bash
cargo install docrs-cli --locked
```

```bash
docrs diagnose input.docx
docrs find input.docx "payment terms" --normalized
docrs replace input.docx --find 'payment terms' --with 'payment schedule' --out output.docx
docrs insert input.docx section.md --after 'Summary' --out output.docx
docrs move input.docx --from 'Timeline' --to 'Week 8' --before 'Prices' --out output.docx
docrs delete input.docx --from 'Old plans' --to 'Sell beans online' --out output.docx
docrs add-row input.docx 'November' '16,100' --after 'October' --out output.docx
docrs revisions input.docx
docrs resolve input.docx --accept --out output.docx
docrs compare original.docx revised.docx --author Reviewer --out redline.docx
docrs append base.docx addition.docx --out combined.docx
docrs from-markdown notes.md --reference template.docx --toc --out notes.docx
docrs from-html page.html --reference template.docx --out page.docx       # editor HTML
docrs from-json page.json --reference template.docx --out page.docx       # TipTap getJSON()
docrs markdown-styles template.docx
docrs markdown-inspect template.docx          # what a conversion takes from the template
docrs layout input.docx                       # estimated page of each paragraph
docrs layout input.docx --stories             # header, footer, body and anchored object extents (no text)
docrs pdf input.docx --out output.pdf --font-dir fonts   # PDF (beta, experimental); --strict refuses any warning
docrs pdf input.docx --out output.pdf --font-dir fonts --images pages   # and pages/page-1.png, page-2.png…
docrs roundtrip input.docx --out copy.docx    # byte-identical when unchanged
```

`docrs --help` lists every command and `docrs <command> --help` its options.

## Building a document in steps

A person or an agent can write a document piece by piece and look at it after each step:

```bash
docrs from-markdown summary.md --out offer.docx
docrs insert offer.docx prices.md --out offer.docx                  # at the end
docrs insert offer.docx - --from html --before 'Prices' --out offer.docx < scope.html
docrs replace offer.docx --find '5,500' --with '5,800' --out offer.docx
docrs outline offer.docx                                            # the text, block by block
docrs pdf offer.docx --out offer.pdf --images pages --font-dir fonts
```

- `insert`, `delete` and `move` work on blocks: the paragraphs and tables of the body. A block is named by text it holds, or by its number in `docrs outline`, as `'#12'`. The numbers change with each edit.
- Text in more than one place is refused, and the error lists the places. A block that is exactly the text wins over one that only holds it.
- New text takes the look of the text around it, and the styles the document has stay as they are. In HTML, colour, font and size go on a `<span>`, and alignment on the paragraph, heading or cell.
- `add-row` copies the format of the row above, or of the first body row below a heading row. `--table` chooses between tables that hold the same text.
- A table of contents docrs wrote follows the headings after `insert`, `delete` and `move`. Any other is left alone, with a warning.
- A section break stays in place, and so does half of a field, bookmark or comment: deleting or moving them is refused.
- To change a PDF, change its `.docx` and write the PDF again.
- A PDF needs the fonts the document names; a document made without `--reference` uses Calibri and Cambria. Without them, name others: `--font-dir fonts --fallback 'sans=Arial' --fallback 'serif=Georgia'`.

`docrs pdf --json` prints the PDF report; its `fonts` lists each family and style the document asks for (`requested_family`, `bold`, `italic`) and the face that drew it: `selected_family`, `selected_bold` and `selected_italic` (that face's own style), `source` and `synthesized`. A family given in italic faces alone draws its upright text in them, as Word does with only those faces installed; each such style is a `pdf_font_upright_from_italic` note naming the face drawn (a `pdf_font_substituted` warning, as before, where the bundled table has the style), and a conversion's contents page numbers give a `font_upright_from_italic` note; `--strict` refuses neither note. Supply the upright font files to draw it upright ([pdf-warnings.md](../../docs/pdf-warnings.md)).

`from-markdown`, `from-html` and `from-json` read images only from the source file's directory (standard input: the current directory) or `--resource-path`; absolute, UNC and `file:` paths and paths leading out of it are refused with a warning.

**Output and exit codes:**

- `--json` prints machine-readable reports (`schema_version: 1`). Errors are printed as JSON on stdout too, `{"schema_version": 1, "error": {"code", "reason", "message", "refusal", "limit"}}`, including argument errors (`--json` anywhere on the command line). `--help` and `--version` print text and exit 0.
- Exit codes:

  | Code | Meaning |
  | -- | -- |
  | 0 | success |
  | 2 | invalid argument |
  | 3 | refusal (ambiguous, not found, protected, unsupported structure, boundary, relationship policy, malformed package) |
  | 4 | resource limit |
  | 5 | I/O |
  | 70 | internal error (a bug; a panic is reported as code `internal`, reason `internal_panic`) |

- `find` exits 3 when nothing matches. `replace` exits 3 when it replaces nothing, `--all` included (no match: `target_not_found`; every match refused: the first refusal), and writes no output. Its report gives `replaced_count` and `refused_count`.
- Outputs are written atomically, and `--out` may be the input file. A refusal leaves every file unchanged.

## `layout --stories` (experimental)

One JSON object: `schema` (`"docrs_layout_stories"`), `version` (`2`), `compatibility_mode` (the settings' `w:compatSetting compatibilityMode` as a number, or `null`), `line_fingerprints` (whether `--line-fingerprints` was given), `missing_fonts` (families measured with a substitute), `fonts_skipped` (how many `--font-dir` files were skipped) and `pages`. It holds numbers, part and story names, font family names (`part` and `missing_fonts` as the file writes them), keyed fingerprints and the values listed here, never document text, object names or descriptions, the salt or file paths. Positions are points from the page's top-left corner, rounded to 0.01 pt. The report keeps at most 256 MiB of pages as compact JSON, a header's or footer's part name and objects counted again on every page, under every limits profile (`--trusted` included); past that it is refused with `max_stories_bytes` (exit code 4), naming the page.

Each page:

- `page` (physical page, from 1), `section` (from 0), `page_width`, `page_height`, `margins` (`top`, `bottom`, `header`, `footer` as `w:pgMar` gives them, a negative `top` or `bottom` being exact, and the page's `left` and `right`).
- `cause`: what ended the page before: `overflow` (the body ran out of room, or kept a paragraph or row with the next), `manual` (a page or column break; docrs lays out one column), `page_break_before`, `keep_lines` or `section`; `null` on the first page.
- `header`, `footer`: `null` when the page has none, otherwise `story` (`header1`, `footer2`…), `part` (`word/header1.xml`…; with a page background, `w:background`, a page with no header or footer of its own shows the empty one Word lays out there, whose `part` is the document's main part), `room` (`top`, `bottom`: the height its lines take from the header or footer distance, paragraph spacing included, as it pushes the body), `extent` (`room` with its banded objects, their effect extents and their distance from text) and `first_item` (its first line or row part on the page, as the body's below).
- `body_without_objects` (the body area the header's and footer's lines leave), `body` (once their objects' bands are cleared) and `body_used` (the top of the body's first line or row part and the bottom of its last; `null` when the page has none).
- `first_item`: what holds the body's first line or row part, `null` when the page has none: `kind` (`paragraph`, `frame` for `w:framePr`, `table`, `floating_table` for `w:tblpPr`; docrs lays frames and floating tables out in the flow, but for a footer's frame from the text with no wrap, which it places beside the footer's lines as Word does), its placement as written, each `null` when not written or not a frame or floating table:
  - `from_y` and `from_x` (a frame's `w:vAnchor` and `w:hAnchor`, a floating table's `w:vertAnchor` and `w:horzAnchor`: `text`, `margin`, `page` or `other`);
  - `y` and `x` in points (`w:y` and `w:x`, or `w:tblpY` and `w:tblpX`);
  - `y_align` (`w:yAlign` or `w:tblpYSpec`: `inline`, `top`, `center`, `bottom`, `inside`, `outside` or `other`) and `x_align` (`w:xAlign` or `w:tblpXSpec`: `left`, `center`, `right`, `inside`, `outside` or `other`);
  - `wrap` (a frame's `w:wrap`: `auto`, `notBeside`, `around`, `tight`, `through`, `none` or `other`);

  and `text_box` (its paragraph anchors a text box). Look at it when `body_used.top` is above `margins.top`.
- `first_paragraph`, `last_paragraph`: the paragraphs of the body's first and last lines on the page: `top`, `bottom` (of that line), `in_table`, `continued` (the first started on an earlier page; the last goes on to the next), `space_before`, `space_after`, `keep_next`, `keep_lines`, `widow_control`, `page_break_before`. Whether the space before was kept at the page top shows as `first_paragraph.top` below `body.top`.
- `lines`: every story's lines in layout order: `story`, `top`, `height`, `x` (where its label or text starts), `width` (from `x` to the end of its last character that is not a space as laid out, before a justified line is spread: such a line is drawn out to `right`), `right` (its paragraph's right indent edge), `space_after` (its paragraph's, on the paragraph's last line, else `null`), `in_table` (body lines in a table cell); with `--line-fingerprints`, also `letters`, `fingerprint` and, when the line holds a symbol font's character, `word_fingerprint` (see below).
- With `--line-fingerprints`: `table_lines` (the body's table lines joined across a row as the PDF tool joins pieces: lines whose boxes share at least half the smaller height, in x order; `top` (the highest), `letters`, `fingerprint` and `word_fingerprint`) and `previous_last_line` (`letters`, `fingerprint` and `word_fingerprint` of the last body line before this page, `null` on the first).
- `objects`: every anchored object the PDF painter draws on the page, in any story, with `story` (`body`, `header1`, `footer1`, `footnotes`, `endnotes`…), `id` (`wp:docPr id`, or `null`), `kind` (`picture`, `text_box`, `rule`, `other`), `x`, `y`, `width`, `height`, `from` (`x` and `y`: the `relativeFrom` value, `page`, `margin`, `column`, `character`, `paragraph`, `line`, `leftMargin`, `rightMargin`, `topMargin`, `bottomMargin`, `insideMargin`, `outsideMargin`), `wrap` (`none`, `top_and_bottom`, `square`, `contour`), `wrap_text` (`wrapText`: `bothSides`, `left`, `right`, `largest` or `other`; `null` when not written), `polygon` (`wp:wrapPolygon`'s points as `[x, y]` on the page, scaled to the object's frame; empty without one), `distance` (`top`, `bottom`, `left`, `right`), `behind`, `keeps`, `nested` and `took_room`.
  - `keeps`: for a header's or footer's object, `band` (it keeps the body out of its height), `contour` (lines step past its wrap polygon, or run beside it when it leaves a side of the column), `beside` (the body's lines run beside it) or `nothing`; `null` for the body's and notes', which take no room.
  - `nested`: a header's or footer's object anchored in a table cell or a text box, which the layout gives no band (`keeps` is `nothing`).
  - `took_room`: its band moved the body's top or bottom.

### Line fingerprints

`--line-fingerprints SALT_FILE` keys each line's fingerprint with the file's bytes, less one trailing line end; it needs at least 16 bytes and is refused otherwise (`salt_too_short`). The salt stays with whoever runs the two tools and is never sent with their outputs: with it, anyone holding an output can test guesses at a short line's text.

A line's text is its list label, a space and its text (note reference marks as numbered), as a PDF's text carries them. A Symbol, Wingdings or Webdings code (a list bullet, mostly) is carried differently by the two PDFs:

- `fingerprint`: as docrs' PDFs carry it, the Unicode character it stands for (U+F0B7 in Symbol is `•`, U+F0A7 in Wingdings `▪`, U+F076 in Wingdings `❖`);
- `word_fingerprint`, given only when it differs: as Word for Mac's PDFs carry it, the code's low byte, but Symbol's bullet U+F0B7 as `•` (U+F0A7 in Wingdings is `§`, U+F076 `v`; measured on Word's bullet library).

Match a Word PDF line with either. The text is normalised by:

1. dropping soft hyphens (U+00AD) and U+200B, U+200C, U+200D, U+2060 and U+FEFF;
2. dropping every white space character (Unicode `White_Space`: spaces, tabs, no-break spaces, line ends);
3. writing U+2010 and U+2011 as `-` and the ligatures U+FB00 to U+FB06 as their letters;
4. dropping runs of three or more of the same `.`, `·`, `-` or `_` (tab leaders and ellipses).

A hyphen at a line end is kept. `letters` counts the Unicode scalar values left; `fingerprint` is the first 16 hex digits of HMAC-SHA-256 of their UTF-8 with the salt as key, `null` when no letter is left.

`tools/layout/pdf-line-fingerprints.swift` (macOS) fingerprints a PDF's lines the same way, so Word's PDF of a document can be matched line by line with docrs' layout:

```bash
docrs layout --stories --line-fingerprints salt.txt --font-dir fonts input.docx > docrs.json
swift tools/layout/pdf-line-fingerprints.swift word.pdf salt.txt > word.jsonl
```

It reads each page's text in pieces with the system PDF renderer, which gives each piece's glyph box, a little below the line top docrs reports. A piece is not always a whole line: a list label before a tab can come apart from its text, and a table row comes back joined or cell by cell, depending on the gap between the cells. The tool therefore joins the pieces on one baseline into one line in x order, with `top`, `height`, `x` and `width` around them all, and, when it joined several, lists each one under `pieces` (`x`, `width`, `letters`, `fingerprint`). To compare:

- a line outside a table with the `lines` that are not `in_table`;
- a table row with `table_lines`, which joins the body's table lines by the tool's rule, on docrs' line boxes;
- the `pieces` of a row whose cells start well apart (by more than half a line) with the `in_table` lines one by one.

## License

MIT. Upstream attribution is in `NOTICE.md`.
