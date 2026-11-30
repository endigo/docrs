# PDF engine baselines

What the layout code decides today, recorded before the PDF engine changes `crates/docrs/src/layout`, and tools to compare our lines and pages with Word for Mac's.

## Layout snapshots (CI)

`crates/docrs-cli/tests/layout_snapshots.rs` runs `docrs --json layout` and compares the output with `tests/fixtures/layout/`:

| Snapshot | Document |
| -- | -- |
| `templates/*.json`, `templates/v2/*.json` | each reference template in `tests/fixtures/markdown/templates` (45) |
| `examples/*.json` | each DOCX in `examples/markdown` |
| `corpus/<case>.json` | each conversion in `corpus.tsv` (84) |
| `pdf/<case>.json` | each PDF fixture in `tests/fixtures/pdf/cases.tsv` |

A snapshot is the layout JSON without `schema_version`, with one paragraph per line: page, `y` (points from the page top, rounded to 0.01), whether it starts a bookmark (`heading`), a table row end, whether it belongs to a table of contents (`toc`: a TOC field or Table of Contents content control), and its first 40 characters as Word shows them (field results, not codes). It also holds the page count and the missing and embedded fonts. Layout reads only the bundled metrics table and the fonts named on the command line, so the output is the same on every machine.

A PR that should not move pagination leaves every snapshot unchanged. When a change is intended:

```
DOCRS_UPDATE_SNAPSHOTS=1 cargo test -p docrs-cli --test layout_snapshots
```

rewrites the snapshots, deletes those no document makes any more and rewrites the hashes in `corpus.tsv`. Review the diff.

## Corpus

`corpus.tsv` lists 84 conversions with the SHA-256 of each template and input: 21 templates (the 20 in `tests/fixtures/markdown/templates/v2` and `examples/markdown/reference.docx`) × 4 inputs. This is the shape of the October run in `tools/layout/README.md` (95.8% of 1,344 TOC entries), but that run's inputs were not kept. Its 54-entry demo is not in the repository, so the two corpora's figures are not comparable. The four inputs are the samples the tests convert:

- `examples/markdown/showcase.md` (Markdown, the CLI and determinism tests);
- `examples/markdown/memo.md` (Markdown);
- `tests/fixtures/markdown/tiptap/core.html` (editor HTML, `tests/tiptap.rs`);
- `tests/fixtures/markdown/tiptap/nested.json` (TipTap JSON, `tests/tiptap.rs`).

Each is converted with `--toc`.

```
tools/pdf/corpus.sh OUT_DIR
```

checks the hashes, converts and lays out each document, and writes `OUT_DIR/baseline.tsv`: each case's page count, then each bookmarked paragraph's page and text. It needs jq. The corpus snapshots under `tests/fixtures/layout/corpus` hold the same pages, so later PRs compare against those.

## Word oracle (macOS with Word; not in CI)

```
tools/pdf/check.sh OUT_DIR [--fixtures-only] [--word] [--png] [--update-fixtures]
```

OUT_DIR must be new or empty. With `--word`, Word must have no document open: the export closes the front document without saving.

1. Runs `corpus.sh OUT_DIR` (not with `--fixtures-only`), then converts the PDF fixtures (`pdf-<case>.docx`) and lays them out (`.layout.json`). Inter cases pass `tests/fixtures/fonts/inter` to layout with `--font`.
2. With `--word`:
   - exports each DOCX to PDF through Word, one at a time (`tools/markdown/word2pdf.applescript`, staged in Word's sandbox container);
   - dumps Word's lines with `pdflines.swift` (`OUT_DIR/<case>.word.lines.json`);
   - records the docrs commit (and whether the tree was dirty), the Word version and build, the macOS version and build, and each installed font file (path, faces, size, SHA-256) whose family the documents name, in `OUT_DIR/environment.json` (`environment.py`). Paths under the home directory are written `~/…`, and no user or host name is recorded;
   - compares paragraph start pages (`compare.py`) and writes `OUT_DIR/summary.tsv` and `summary.md`.
3. `--png` renders Word's pages (`tools/markdown/pdfpages.swift`).
4. `--update-fixtures` copies the PDF fixtures' Word lines to `tests/fixtures/pdf/<case>/word.lines.json`, and `environment.json` to `tests/fixtures/pdf/environment.json`.

`python3 -I tools/pdf/compare.py OUT_DIR` reruns the comparison on an existing directory.

Word's PDFs and PNGs go to `target/pdf-oracle/` (ignored by git). They embed subsets of Microsoft fonts, so they are never committed. Only the fixtures' line geometry is committed.

Before a run, install Inter from `tests/fixtures/fonts/inter` (Font Book). Word downloads Aptos when a document uses it; `environment.json` shows whether it was there.

**Comparison.** Paragraphs are matched to Word's text in document order: each match starts after the previous one. Letters and digits only are compared (lower-cased), so line breaks, list labels on their own line, table cells Word splits or joins, and quote styles don't matter. A paragraph's first 24 of them (12 in a table cell) are looked for; the page of the first one found is Word's start page. Word's contents are left out of its text: the lines from the contents title to the first heading after the contents (the heading is told from its entries by counting them), and any other line ending in a dot leader and a number. Not compared, and counted by reason:

- `contents`: our contents paragraphs (`toc`; in older layout output, text ending in a tab and a page number);
- `empty`, `short`: fewer than 4 letters and digits;
- `table_cell`: a short paragraph in a table cell (before a row end, from the row's top down);
- `passed_over`: in Word's text, but before the previous match, so an earlier match jumped past it;
- `not_found`: nowhere in Word's text.

The share per document is agreeing paragraphs over compared ones, `n/a` when none was compared. The summary shows each document's `not_found` and `passed_over`, and warns about documents where over 20% of the paragraphs looked for are either.

**pdflines.** `swiftc -O tools/pdf/pdflines.swift -o pdflines && ./pdflines FILE.pdf` prints, per page, its size and its lines. Each line has its text, `x`, `top`, `width` and `height` (the system PDF renderer's line selection bounds), `baseline` and `page`. All values are points from the page's top-left corner, rounded to 0.01. The baseline comes from the content stream's text matrix: the commonest text origin in the lower half of the line's box, the lowest on a tie. It is null when the line's text is drawn from a form XObject. When several origins fall in the box, `baselines` lists them all, top down: the system PDF renderer sometimes merges lines into one (a `cupsfilter` page comes back as one 723 pt line).

`tools/pdf/checks/run.sh` checks `compare.py` and `linecompare.py` (unit tests) and `pdflines` (system text engine lines 20 pt apart, a paragraph at 0.8 line height, a `cupsfilter` page at a 12 pt pitch). It needs macOS, swiftc and jq.

## Corpus PDFs against Word (macOS; not in CI)

`corpus-report.md` holds the last run and its open disagreements. For each case of the `pr-proof` branch's `corpus/`, render `input.docx` with `docrs pdf` and put in one directory `<case>.ours.lines.json` (`pdflines` on that PDF), `<case>.word.lines.json` (the corpus's) and, if wanted, `<case>.raster.txt` (what `rasterdiff` prints). Then:

```
python3 -I tools/pdf/linecompare.py DIR
```

prints each case's pages, Word's lines on Word's page and with the same break, the worst baseline and left-edge differences, and rasterdiff's median and maximum.

## Superscript and subscript shifts against Word

```
python3 -I tools/pdf/scriptshifts.py
python3 -I tools/pdf/scriptshifts.py CORPUS NAME=DIR [NAME=DIR...]
```

The first applies `script()`'s rule to Word's measurements (the table in the file) and prints the ones it misses. The second compares the script runs of `CORPUS/<case>/word.pdf` (the `pr-proof` branch's `corpus/`) with those of each `DIR/<case>.pdf`, rendered by `docrs pdf`, and prints the residuals behind `corpus-report.md`; give two builds' directories as `before=` and `after=`. It reads the PDFs' content streams, so it needs no macOS tool. Equation scripts (Cambria Math) are left out.

## Images against the system PDF renderer (macOS; not in CI)

`crates/docrs/tests/pdf_images.rs` writes one page per image case, the image at its pixel size. To compare each page as the system PDF renderer draws it with its source as the system image decoder decodes it:

```
DOCRS_IMAGE_CASES=OUT cargo test -p docrs --test pdf_images
swift tools/pdf/image_check.swift OUT
```

Each line gives the largest channel difference, the mean and the share of pixels differing by more than 2 levels. A profiled or CMYK case may differ (the profile is not drawn); any other case that differs fails. `image_fixtures.swift` makes the encoder fixtures in `tests/fixtures/pdf/images` (`PROVENANCE.md` there).

## Raster comparison (macOS; not in CI)

```
swiftc -O tools/pdf/rasterdiff.swift -o rasterdiff && ./rasterdiff OURS.pdf WORD.pdf [DIFF_PREFIX]
```

renders each page of both PDFs at 144 dpi with the system PDF renderer and prints, per page, the share of inked pixels (darker than 191 of 255 in either render) whose grey levels differ by more than 64 of 255. A different page count or page size is printed as `mismatch` and the tool exits 1. With `DIFF_PREFIX` it writes `DIFF_PREFIX-N.png`: our ink in red, Word's in blue, both in black. It is a manual tool, not a test: glyph edges dominate the share, so it barely moves when decorations go missing.
