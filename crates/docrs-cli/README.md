# docrs-cli

The `docrs` command: find, replace, review, compare and compose Word (`.docx`) files without disturbing what you didn't touch, and convert Markdown, editor HTML or TipTap JSON to Word styled by a template. Built on the [docrs](https://crates.io/crates/docrs) library.

```bash
cargo install docrs-cli --locked
```

```bash
docrs diagnose input.docx
docrs find input.docx "payment terms" --normalized
docrs replace input.docx --find 'payment terms' --with 'payment schedule' --out output.docx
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
docrs roundtrip input.docx --out copy.docx    # byte-identical when unchanged
```

`docrs --help` lists every command and `docrs <command> --help` its options.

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

One JSON object: `schema` (`"docrs_layout_stories"`), `version` (`2`), `compatibility_mode` (the settings' `w:compatSetting compatibilityMode` as a number, or `null`), `line_fingerprints` (whether `--line-fingerprints` was given), `missing_fonts` (families measured with a substitute), `fonts_skipped` (how many `--font-dir` files were skipped) and `pages`. It holds numbers, part and story names, font family names, keyed fingerprints and the values listed here, never document text, object names or descriptions, the salt or file paths. Positions are points from the page's top-left corner, rounded to 0.01 pt.

Each page:

- `page` (physical page, from 1), `section` (from 0), `page_width`, `page_height`, `margins` (`top`, `bottom`, `header`, `footer` as `w:pgMar` gives them, and the page's `left` and `right`).
- `cause`: what ended the page before: `overflow` (the body ran out of room, or kept a paragraph or row with the next), `manual` (a page or column break; docrs lays out one column), `page_break_before`, `keep_lines` or `section`; `null` on the first page.
- `header`, `footer`: `null` when the page has none, otherwise `story` (`header1`, `footer2`…), `part` (`word/header1.xml`…), `room` (`top`, `bottom`: the height its lines take from the header or footer distance, paragraph spacing included, as it pushes the body) and `extent` (`room` with its banded objects and their distance from text).
- `body_without_objects` (the body area the header's and footer's lines leave), `body` (once their objects' bands are cleared) and `body_used` (the top of the body's first line or row part and the bottom of its last; `null` when the page has none).
- `first_item`: what holds the body's first line or row part, `null` when the page has none: `kind` (`paragraph`, `frame` for `w:framePr`, `table`, `floating_table` for `w:tblpPr`; docrs lays frames and floating tables out in the flow), `from_y` and `y` (a frame's `w:vAnchor` and `w:y`, a floating table's `w:vertAnchor` and `w:tblpY` in points, as written: `text`, `margin`, `page` or `other`, `null` when not written) and `text_box` (its paragraph anchors a text box). Look at it when `body_used.top` is above `margins.top`.
- `first_paragraph`, `last_paragraph`: the paragraphs of the body's first and last lines on the page: `top`, `bottom` (of that line), `in_table`, `continued` (the first started on an earlier page; the last goes on to the next), `space_before`, `space_after`, `keep_next`, `keep_lines`, `widow_control`, `page_break_before`. Whether the space before was kept at the page top shows as `first_paragraph.top` below `body.top`.
- `lines`: every story's lines in layout order: `story`, `top`, `height`, `space_after` (its paragraph's, on the paragraph's last line, else `null`), `in_table` (body lines in a table cell); with `--line-fingerprints`, also `letters` and `fingerprint`.
- With `--line-fingerprints`: `table_lines` (the body's table lines at each `top`, their texts joined across the row's cells, `letters` and `fingerprint`, as a PDF's text extraction reads a row) and `previous_last_line` (`letters` and `fingerprint` of the last body line before this page, `null` on the first).
- `objects`: every anchored object the PDF painter draws on the page, in any story, with `story` (`body`, `header1`, `footer1`, `footnotes`, `endnotes`…), `id` (`wp:docPr id`, or `null`), `kind` (`picture`, `text_box`, `rule`, `other`), `x`, `y`, `width`, `height`, `from` (`x` and `y`: the `relativeFrom` value, `page`, `margin`, `column`, `character`, `paragraph`, `line`, `leftMargin`, `rightMargin`, `topMargin`, `bottomMargin`, `insideMargin`, `outsideMargin`), `wrap` (`none`, `top_and_bottom`, `square`, `contour`), `distance` (`top`, `bottom`, `left`, `right`), `behind`, `keeps`, `nested` and `took_room`.
  - `keeps`: for a header's or footer's object, `band` (it keeps the body out of its height), `beside` (text would wrap beside it, which is not modelled) or `nothing`; `null` for the body's and notes', which take no room.
  - `nested`: a header's or footer's object anchored in a table cell or a text box, which the layout gives no band (`keeps` is `nothing`).
  - `took_room`: its band moved the body's top or bottom.

### Line fingerprints

`--line-fingerprints SALT_FILE` keys each line's fingerprint with the file's bytes, less one trailing line end; it needs at least 16 bytes and is refused otherwise (`salt_too_short`). Keep the salt with the report's reader, not with the report: without it a fingerprint cannot be checked against a guess.

A line's text is its list label, a space and its text (note reference marks as numbered). It is normalised by:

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

It reads each page's lines with PDFKit (`PDFSelection.selectionsByLine`), which joins a table row's cells into one line (compare with `table_lines`) and gives each line's glyph box, a little below the line top docrs reports.

## License

MIT. Upstream attribution is in `NOTICE.md`.
