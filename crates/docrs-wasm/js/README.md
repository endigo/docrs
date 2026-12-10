# docrs-wasm

Markdown, rich-text editor HTML or TipTap JSON to Word (`.docx`) with a
reference document, compiled to WebAssembly for Node.js. Your template supplies every style, the lists'
numbering, page setup, headers, footers and branding; the Markdown supplies
the body. No native binaries, no external converter, no office suite.

For PDF, use [`pdfrs-wasm`](https://www.npmjs.com/package/pdfrs-wasm)
(experimental): the same conversions, drawn as PDF. It draws emoji a font
lacks from an emoji font aliased as Apple Color Emoji
(`loadFonts(files, { aliases: { "Apple Color Emoji": "Noto Emoji" } })`),
as monochrome glyphs, colour pictures (`sbix`, `CBDT`) or COLR version 0
vector layers. Glyphs with only COLR version 1 paint fall through to the next
font or trigger `pdf_glyph_missing`. `docrs-wasm` itself loads no fonts:
font files, colour emoji fonts such as Apple Color Emoji (192 MB) included,
load through `pdfrs-wasm`'s `loadFonts`, whose default budgets take them;
with `limits: "serverless"`, pass it `bitmapBytes` to raise the budget for
colour picture tables. Load the set once and reuse it across requests.

```js
import { fromMarkdown } from "docrs-wasm";

const { docx, report } = fromMarkdown(markdown, {
  reference: templateBytes, // Uint8Array of a .docx (optional)
  toc: true,
  pageNumbers: true,
  images: { "chart.png": chartBytes }, // images the Markdown refers to
});
// docx: Uint8Array of the .docx; report: counts, styles used, warnings
```

With `toc`, `report.toc.missing_fonts` lists the fonts its page numbers
were measured with a substitute for, and `report.toc.missing_font_candidates`
gives each `{ name, candidates }`: the families any of which, supplied,
measures it, in the order Word for Mac tries them. A font no font has that
was measured in its font table `w:altName`, as Word draws it without the
font, is in `report.toc.alt_name_fonts` as `{ name, stand_in, candidates }`
instead, and `report.notes` holds a `font_alt_name_used` note naming both.
A family given in italic faces alone, whose upright text is measured in an
italic face as Word draws it, gives a `font_upright_from_italic` note per
face; `strict` does not refuse a note. `pdfrs-wasm`'s
`usedFonts` gives a PDF's faces the same way, with `family` the name the
document gives (as in 1.1) and `resolved` the family it is drawn under.

Editor HTML (TipTap's `getHTML()` and similar) takes the same options:

```js
import { fromHtml } from "docrs-wasm";

const { docx, report } = fromHtml(editorHtml, {
  reference: templateBytes,
  images: { [signedUrl]: imageBytes }, // keyed by the img src as written
  limits: "serverless", // budgets for a 512 MB function
  redact: true,         // warnings, notes and errors quote nothing from the input
});
```

It keeps the editor's text colours, highlight colours, fonts, paragraph and
cell alignment, column widths (a resized column keeps its width and the
rest share what is left), merged cells (`colspan`/`rowspan`), picture
sizes and alignment, and page breaks. CSS it cannot map is reported
(`html_style_dropped`).

`fields` fills `{{Name}}` merge fields once converted, in the body,
headers, footers and text boxes (Word may split a field across runs):

```js
const { docx, report } = fromHtml(editorHtml, {
  reference: templateBytes,
  fields: { "Client Name": "Jo Smith", "Adviser": "" }, // "" blanks one
});
// report.fields: { filled: 2, left: ["Other"], refused: [] }
```

`filled` counts replacements, so a field used twice counts twice. Fields
not named are left as they are, and `{{{Name}}}` fills like `{{Name}}`. A
value is text within one paragraph: one with a line break, tab, `{{` or
`}}` is refused.

A TipTap document converts from its JSON directly, without `getHTML()` in
between, with the same options:

```js
import { fromJson } from "docrs-wasm";

const { docx, report } = fromJson(editor.getJSON(), { reference: templateBytes });
// also takes the JSON as a string
```

(`fromTiptap`, the name in 0.3.0, is the same function and stays as an
alias.)

It maps the nodes and marks of Tiptap 3's own extensions (headings and
paragraphs with `textAlign`, bold, italic, underline, strike, code,
subscript, superscript, links, highlights, text styles, bullet, ordered and
task lists, quotes, code blocks, rules, hard breaks, images (aligned by
their own `textAlign`), tables with
spans and `colwidth`, inline and block math, details, mentions, YouTube
links, a table of contents and page breaks) to the same document the HTML
gives. Node, mark and attribute types with no Word equivalent are reported
(`tiptap_node_dropped`, `tiptap_mark_dropped`, `tiptap_attribute_dropped`);
their text is kept. A source that is not a `doc` node is refused
(`tiptap_json_invalid`). The node-by-node table is
[docs/tiptap.md](https://github.com/endigo/docrs/blob/main/docs/tiptap.md).

Also exported: `inspectReference(reference, options?)` (what a conversion
will take from a template: role styles, lifted branding, the section kept,
headers and footers, compatibility mode, plain-language problems),
`markdownStyles(reference?, styles?, options?)` (which style each element
takes), `referenceDocument()` (a starter template to restyle in Word) and
`version()`. Errors are thrown as `Error`s with `code`, `reason`, `refusal`
and `limit`; a refusal produces nothing.

`limits` applies to every function that takes options. Inputs over budget
are refused by their size before they are copied into WebAssembly memory:
the source text (`max_source_bytes`: 4 MiB by default, 2 MiB with
`serverless`; a string is sized by its UTF-16 length first, and exactly in
bytes once copied), the reference document (`max_archive_bytes`: 512 MiB by
default, 8 MiB with `serverless`) and, with `serverless`, 12 MiB of
reference and images together. `serverless` also holds each part
of the output to 12 MiB. The XML a `.docx` given to a call holds, the reference
included, is budgeted across all its parts (`max_xml_units`: a unit a node, per 8
attributes and per 16 bytes of text): 2,000,000 by default, about 3,000 pages of
an ordinary document, and 200,000 with `serverless`, about 300 pages. `now` must be a finite number
of milliseconds from 0 to the end of the year 9999. A conversion whose
output would exceed the budgets is refused while it is built, with
`resource_limit` and a budget it passes (the one a reopen of the output
gives, when it passes only one). An output archive over
`max_archive_bytes` is refused.

Peak resident memory (MB of 10^6 bytes) of a Node.js process calling
`fromMarkdown`, `fromHtml` or `fromTiptap` on the worst measured sources,
refused or not:

| source shape | serverless 1 MiB | serverless 2 MiB | default 1 MiB | default 2 MiB | default 4 MiB |
|---|--:|--:|--:|--:|--:|
| Plain paragraphs | 206 | 280 | 486 | 765 | 681 |
| Links | 195 | 243 | 727 | 597 | 954 |
| Pictures | 185 | 173 | 254 | 381 | 636 |
| Footnotes | 177 | 195 | 477 | 579 | 617 |
| Nested lists and quotes | 226 | 306 | 916 | 849 | 947 |
| Tables | 187 | 272 | 570 | 802 | 609 |
| Short styled runs | 215 | 312 | 721 | 505 | 579 |
| Flat lists | 202 | 259 | 870 | 875 | 701 |

The default profile's worst case is about 950 MB (short Markdown links
with URLs, refused), so a small serverless function should convert with
`limits: "serverless"`, whose worst is about 320 MB (short styled Markdown
runs, refused).

A panic is a bug in docrs-wasm, and the package recovers from one by
itself. The module is built to abort on a panic (WebAssembly has no
unwinding here): the call that hit it throws a `WebAssembly.RuntimeError`
(`unreachable`) with no `code`, the panic's message goes to
`console.error`, and the next call runs on a fresh instance of the module
(compiled once, when the package loads). There is nothing to reload and
nothing to retry: the same input would panic again. The instance that
panicked is left to the garbage collector with everything the call had
allocated; V8 frees it at its next full collection. Errors docrs reports
(an `Error` with a `code`) leave the instance in place.

## Node.js versions and module format

From 1.2.0, docrs-wasm is an ES module only, for Node.js 20.19 or newer
(within 20.x) or 22.12 or newer. `import` it, or `require()` it from
CommonJS: these versions load an ES module with `require()` unflagged, and
the named exports destructure as before
(`const { fromMarkdown } = require("docrs-wasm")`; Node 22.12 alone prints an
`ExperimentalWarning` for it). The default export holds the same
functions, as in 1.1 (`import docrs from "docrs-wasm"`). The WebAssembly module is
read and compiled synchronously while the package loads (no top-level
await), from files found through `import.meta.url`, which the output file
tracing of serverless platforms follows. On Node 18, or with a bundler
that cannot load an ES module, stay on docrs-wasm@1.1.

## Bundlers and serverless functions

Mark `docrs-wasm` and `pdfrs-wasm` as external, runtime dependencies in your
bundler or framework, so the `.wasm` file is loaded from `node_modules`:
the package loads it from beside its entry through `import.meta.url`, and
bundlers do not copy that file. Output file tracing for serverless functions
copies `docrs_bg.wasm` with the package, as it follows `import.meta.url`.
Call it on the Node.js runtime. The handlers below are ES modules; CommonJS
server code can `require()` the package on the Node versions above.

```ts
// a POST handler on the Node.js runtime
import { fromMarkdown } from "docrs-wasm";

export async function POST(request: Request) {
  const form = await request.formData();
  const markdown = String(form.get("markdown") ?? "");
  const template = form.get("template");
  const reference =
    template instanceof File ? new Uint8Array(await template.arrayBuffer()) : undefined;
  const { docx } = fromMarkdown(markdown, { reference });
  return new Response(docx.slice(), {
    headers: {
      "Content-Type":
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      "Content-Disposition": 'attachment; filename="document.docx"',
    },
  });
}
```

For a TipTap editor, post `editor.getJSON()` as the request body and hand
it to `fromJson`. A long-lived server (one process serving many exports)
needs no wrapper around the module: a panic throws in the request that hit
it, and the next request runs on a fresh instance.

```ts
// a POST handler on the Node.js runtime
import { readFile } from "node:fs/promises";
import { fromJson } from "docrs-wasm";

const reference = new Uint8Array(await readFile("templates/letter.docx"));

export async function POST(request: Request) {
  const document = await request.json(); // editor.getJSON() from the client
  const { docx, report } = fromJson(document, { reference, limits: "serverless", redact: true });
  return new Response(docx.slice(), {
    headers: {
      "Content-Type":
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      "Content-Disposition": 'attachment; filename="document.docx"',
    },
  });
}
```

MIT licensed; portions adapted from paper-docx (see `NOTICE.md`).
