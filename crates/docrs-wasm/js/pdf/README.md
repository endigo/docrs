# pdfrs-wasm

Markdown, rich-text editor HTML, TipTap JSON or Word (`.docx`) to PDF,
compiled to WebAssembly for Node.js. No native binaries, no external
converter, no office suite, no Word.

**Experimental**, a beta: the options, the report and the output may change
in any release. For Word output alone, use
[`docrs-wasm`](https://www.npmjs.com/package/docrs-wasm), which is a smaller
download, faster and stable.

```js
import { fromHtml, loadFonts } from "pdfrs-wasm";

const fonts = loadFonts([regular, bold]); // the font files the document draws with
const { pdf, pdfReport } = fromHtml(editorHtml, {
  reference: templateBytes, // Uint8Array of a .docx (optional)
  fonts,
  pdf: true,
  docx: false,              // leave it out to get the .docx too
});
```

## Node.js versions and module format

From 1.2.0, pdfrs-wasm is an ES module only, for Node.js 20.19 or newer
(within 20.x) or 22.12 or newer. `import` it, or `require()` it from
CommonJS: these versions load an ES module with `require()` unflagged, and
the named exports destructure as before
(`const { fromHtml } = require("pdfrs-wasm")`; Node 22.12 alone prints an
`ExperimentalWarning` for it). The default export holds the same
functions, as in 1.1 (`import pdfrs from "pdfrs-wasm"`). The WebAssembly module is
read and compiled synchronously while the package loads (no top-level
await), from files found through `import.meta.url`, which the output file
tracing of serverless platforms follows. On Node 18, or with a bundler
that cannot load an ES module, stay on pdfrs-wasm@1.1.

## Conversions

`fromMarkdown`, `fromHtml`, `fromJson` (`fromTiptap`), `inspectReference`,
`markdownStyles`, `referenceDocument` and `version` are those of
`docrs-wasm`: the same options, `.docx` and report, documented in
[its README](https://github.com/endigo/docrs/blob/main/crates/docrs-wasm/js/README.md).
This package adds the options `pdf`, `docx` and `fonts`, the functions
`toPdf`, `usedFonts`, `loadFonts`, `loadFontManifest` and `createFontCache`,
and `error.details`.

Errors are thrown as `Error`s with `code`, `reason`, `refusal`, `limit` and
`details`; a refusal produces nothing.

A panic is a bug in pdfrs-wasm, and the package recovers from one by
itself. The module is built to abort on a panic (WebAssembly has no
unwinding here): the call that hit it throws a `WebAssembly.RuntimeError`
(`unreachable`) with no `code`, the panic's message goes to
`console.error`, and the next call runs on a fresh instance of the module
(compiled once, when the package loads). There is nothing to reload and
nothing to retry: the same input would panic again. The instance that
panicked is left to the garbage collector with everything the call had
allocated; V8 frees it at its next full collection. Errors docrs reports
(an `Error` with a `code`) leave the instance in place.

## Fonts (experimental)

Contents page numbers are worked out by measuring the template's fonts: a
font it embeds, else the package's own metrics for common fonts, else a
substitute (listed in `report.toc.missing_fonts`, and in
`report.toc.missing_font_candidates` with the families that would measure
each, as `usedFonts` gives them). Load the font files your users upload once,
and pass the set to every conversion so the contents page numbers are
measured, and a PDF drawn, with them:

```js
import { loadFonts, loadFontManifest, fromHtml } from "pdfrs-wasm";

const brand = loadFonts([interVariable, interBoldItalic], { limits: "serverless" });
brand.faces; // [{ family: "Inter", bold: false, italic: false, variable: true, ... }, ...]
const { docx, report } = fromHtml(html, { reference, toc: true, fonts: brand, limits: "serverless" });
brand.free(); // when the tenant's fonts change
```

Load a set once and pass it to every conversion that needs it, across
requests: a conversion with a set it already holds copies nothing, while each
load copies every file twice (once for the set, once into WebAssembly
memory), and an emoji font such as Apple Color Emoji is 192 MB. A set loaded
for one request should be freed when the request ends: one left to garbage
collection holds its two copies until then.

`loadFonts` reads TTF, OTF, TTC and OTC files, variable fonts included
(measured at weight 400, or 700 for bold, as a PDF embeds them). CFF2, WOFF
and Type 1 are refused. `aliases` (`{ Arial: "Inter" }`, an option of both
loaders) lays one family out in another. One file it cannot read refuses them all,
with the file's index in `error.file`. The set keeps its own copy of the
bytes and outlives the module's instance: after a panic, or after the
package replaces an instance whose memory grew past 128 MiB, it is loaded
again into the next one when a call first uses it. `free()` releases it;
using it afterwards throws `pdf_font_handle_disposed`. A set that is never
freed is released once garbage collected, at best. Sets are never shared
or looked up by family: each conversion uses exactly the set it is given.
`inspectReference` and `markdownStyles` take no `fonts`.

Budgets, by `limits`. Sizes are checked before anything is copied, and
every call checks the set again against its own `limits`, so a set loaded
under the default budgets is refused by a `serverless` call it exceeds.
Live sets are the handles not yet freed or collected, counted across
instances: a reset frees no room.

| | default | serverless |
| -- | -- | -- |
| one face / the set | 32 / 64 MiB | 8 / 16 MiB |
| one collection | 48 MiB | 12 MiB |
| faces in a set | 64 | 24 |
| live sets | 64 | 8 |
| colour bitmap tables in a set (`bitmapBytes`) | 256 MiB | 0 |
| bytes of all live sets | 20 GiB | 128 MiB |

A face is a font file's length, or, for a face of a collection (`.ttc`,
`.otc`), the bytes it reads: its table directory and each table it lists,
as a copy of that face alone holds them. Each of a collection's faces
must fit `max_font_file_bytes`. The collection is still held whole: the
handle keeps a copy, and the instance keeps one that all its faces read
from (two for a moment while it is registered). So its length counts in
full towards the set and the live sets, and `max_font_collection_bytes`
caps it by its length before it is read.

A colour emoji font of pictures is mostly its `sbix` or `CBDT` table (with
`CBLC`): Apple Color Emoji is 192 MB, a single face of it cut to the 160 px
strike Word draws is 81 MB. Those tables are left out of the face, collection
and set budgets while all of the set's together fit `bitmapBytes`, taken file
by file in order; a file whose tables do not fit counts in full. Only
well-formed tables inside the file are left out (an `sbix` with its version
and strikes, a `CBDT` with a `CBLC` beside it), and only bytes no other table
lists: a table each face of a collection lists counts once. So the
default budgets load Apple Color Emoji. `serverless` leaves nothing out; pass
`bitmapBytes` (a whole number from 1 to 268,435,456; leave it out for the
profile's) to raise it for one set:

```js
const fonts = loadFonts([aptos, appleColorEmoji], { limits: "serverless", bitmapBytes: 200 << 20 });
fromHtml(html, { fonts, pdf: true, limits: "serverless" }); // checked with the set's bitmapBytes
```

The set keeps its `bitmapBytes`, and every call checks the set with it. A set
loaded without it is checked with the call's profile, so a `serverless` call
refuses an emoji font loaded under the default budgets. The bytes of all live
sets are capped at the live sets times the set budget plus `bitmapBytes`.
`loadFontManifest` takes `bitmapBytes` too, and reads a file's table
directory as it arrives. A set's files count toward the 128 MiB at which the
package replaces its instance only once, so a set larger than that is not
loaded again on every call.

`loadFontManifest(entries, options?)` builds a set from entries `{ id,
family, bold?, italic?, url | data }`. Each entry's file must hold its
`family` in the declared style (`font_face_mismatch` otherwise; a variable
face covers both weights). `data` is copied. A `url` must be a string and
https, and is fetched without its fragment and with `redirect: "error"`, so
a redirect fails the fetch (`font_fetch_failed`); a response that was
redirected anyway, by a `fetch` of your own, is refused
(`font_url_redirected`). Https alone does not stop a request to a host
you did not mean, so give only your own storage's URLs (signed URLs, for
example), never a URL a tenant typed. Each file and all of them together
are capped by the budgets above and by `maxBytes`, while they stream. A
declared `content-length` over both the face and the collection cap is
refused before the body is read; a response without a stream is otherwise
read whole and then capped, before anything is copied into WebAssembly
memory. `timeoutMs` (1 to 2,147,483,647,
default 30,000) bounds the fetches together and `signal` aborts them.
Every entry is fetched; errors name the entry's `id`, `family` and style.
Pass `fetch` to use your own.

Nothing is cached unless you pass a `cache` from `createFontCache({
maxBytes? })` (64 MiB by default, least recently used dropped first). It
keeps fetched files by entry `id`, never by URL, so an id must name one
file: make one cache per tenant, and give each file an id that changes with
its content (a tenant id and a content hash, for example).

## PDF (experimental)

A beta: the options, the report and the output may change in any release.
docrs draws the PDF with its own engine (no Word, no other office suite), placing
lines where the estimates that number the contents put them. It covers
English (Latin) text in v1. How close that
is to Word, and what is missing, is in
[compatibility](https://github.com/endigo/docrs/blob/main/docs/compatibility.md#pdf-export-against-word-for-mac).

Every conversion also draws its document as a PDF with `pdf`, and `toPdf`
draws a `.docx` as `docrs pdf` does:

```js
import { fromHtml, toPdf } from "pdfrs-wasm";

const { docx, report, pdf, pdfReport } = fromHtml(html, { reference, fonts, pdf: true });
const { pdf: only } = fromHtml(html, { reference, fonts, pdf: { strict: true }, docx: false });
const { pdf: again } = toPdf(docx, { fonts, limits: "serverless" });
// pdfReport: { schema_version: 1, pages, warnings: [{ code, subject, message, locations, count }],
//              fonts: [{ requested_family, bold, italic, selected_family, selected_bold, selected_italic, source, synthesized }] }
```

Without `pdf` a conversion's result and types are unchanged. `docx: false`
leaves the `.docx` out (and needs `pdf`). `pdf` takes `strict` (refuse with
`pdf_not_faithful` when the PDF would leave anything out or change it;
default: the conversion's `strict`) and the caps `maxPages`,
`maxOutputBytes`, `maxImagePixels` and `maxDocumentPixels`; `toPdf` takes
them as options of its own. A cap only ever lowers the `limits` profile's:

| | default | serverless |
| -- | -- | -- |
| pages | 2,000 | 500 |
| output bytes | 256 MiB | 32 MiB |
| decoded pixels per picture / per document | 32 M / 256 M | 4 M / 32 M |

A picture over the per-picture cap, up to four times as many pixels, is
reduced to fit it, and `report.notes` holds `pdf_image_downsampled` naming
its part and both sizes; `strict` does not refuse a note. A font drawn in
its font table `w:altName`, as Word draws it without the font, gives a
`pdf_font_alt_name_used` note naming both families, and upright text drawn
from an italic face a `pdf_font_upright_from_italic` note. A picture past
four times the cap, or an interlaced PNG or GIF, a progressive JPEG or a
picture wider than 65,535 pixels over it, refuses with `max_image_pixels`;
the message names its part, why it is not reduced and the size to shrink it
to, which `error.details.shrink_to` holds as `[width, height]`.

Each character is drawn in the face that measured it: a font the document
embeds, else one of `fonts`. A family and style with neither refuses with
`pdf_font_program_missing`, and `error.details.missing_fonts` lists each `{
family, bold, italic, resolved, candidates }` (as `usedFonts` gives them). Supply the files yourself: the package ships none.
A bold or italic the family lacks entirely is synthesized, as Word does. A
family supplied in italic faces alone draws its upright text in them, bold in
the bold italic, as Word does with only those faces installed; each such
style is a `pdf_font_upright_from_italic` note naming the face drawn (a
`pdf_font_substituted` warning, as before, where the bundled table has the
style), and `selected_bold` and `selected_italic` give the drawn face's style. Supply the
upright files to draw it upright. A
character its font lacks is drawn by another face of the family or its alias
if one has it; a common symbol (check marks, crosses, arrows, geometric
shapes and ballot boxes) by the face Word for Mac takes it from (an emoji
font, Times New Roman or Arial, Cambria Math or Segoe UI Symbol) if supplied
with outlines, else the built-in symbol font, measured in that face; an
emoji (skin-tone modifiers, flag letters and the keycap U+20E3 included)
by the emoji font alone: one supplied as Apple Color Emoji, or the
font that name is aliased to
(`aliases: { "Apple Color Emoji": "Noto Emoji" }`), measured in it and
listed in `report.fonts` with the source `symbols`; any other is refused
(`pdf_glyph_missing`). An emoji sequence (zero-width joiners, flags,
keycaps, skin tones) that the font's GSUB `ccmp` or, as in Apple Color Emoji,
its `morx` ligatures join is drawn and measured as one glyph; one it does not join is drawn in parts and raises
`pdf_text_unsupported`. A monochrome emoji font draws, and so does a colour
one of pictures (`sbix` such as Apple Color Emoji, or `CBDT`): each emoji is
its picture from the font's largest strike, over copyable text. COLR version 0
glyphs draw as vector layers from CPAL palette 0 with copyable text. Glyphs
with only COLR version 1 paint fall through to the next font or trigger
`pdf_glyph_missing`. Other bitmap-only fonts refuse in `loadFonts`. For a common
symbol, Word for Mac's cascade comes first; a declared fallback of the
command line and library serves only the characters it does not model.
Where Word draws a font's
missing-glyph box (Open Sans's arrows, squares and circles, Cambria Bold's
⇒), the PDF draws the symbol. A font whose licence
forbids embedding counts as missing. An alias is reported as
`pdf_font_substituted`, except the metric-compatible Liberation pairs (Arial
to Liberation Sans, Times New Roman and Times to Liberation Serif, Courier
New to Liberation Mono; a U+2010 hyphen drawn through them for Arial or
Times is still reported). The package has no options for fallbacks by kind,
unembedded fonts, or leaving out links and the outline, which the
[command line and library](https://github.com/endigo/docrs/blob/main/README.md#fonts) have.
`pdfReport.fonts` says what drew each family. Task-list boxes, bullets in
Symbol and Wingdings, and the common symbols above come from a built-in
symbol font.

### What is drawn, refused and approximated

Drawn: paragraphs and their formatting, headings, lists, tabs and leaders,
text decorations and colour, paragraph borders and shading, tables (styles,
merges, rows across pages, repeated headers), inline and anchored pictures
(JPEG, PNG, GIF, BMP), headers and footers with page numbers from the PDF's
own pages, footnotes and endnotes, equations (as a line of text), links,
bookmarks and an outline of the headings, several sections, document property
fields (`TITLE`, `AUTHOR`, `SUBJECT`, `KEYWORDS`, `DOCPROPERTY`; in the body
and footnotes they keep their saved results, as Word exports them, unless
marked dirty, set to update on open or saved empty, which warns) and soft and
no-break hyphens.

A PDF never silently leaves something out:

* **Always refused**, `pdf_not_yet_drawn` (`error.details.warnings` counts
  them): run and bar borders, diagonal cell borders, links on pictures and
  shapes, VML pictures and horizontal rules, the `w:pgNum` page number, and
  fields other than `PAGE`, `NUMPAGES`, `SECTIONPAGES`, `PAGEREF`, `TOC`,
  `HYPERLINK`, `DATE`, `TIME`, `PRINTDATE`, `TITLE`, `AUTHOR`, `SUBJECT`,
  `KEYWORDS`, `DOCPROPERTY`, `MERGEFIELD` and `INCLUDEPICTURE`.
* **Always refused**, `pdf_footnote_layout_unsupported`: footnotes beneath
  the text, footnote columns, endnotes at the ends of several sections, a
  note table that would continue on the next page, a continuation notice with
  content, and a note cited only from another note.
* **A warning** in `pdfReport.warnings`: charts, SmartArt, embedded objects,
  shapes, text boxes and watermarks are left out; columns become one; text
  does not wrap around floating pictures; TIFF, EMF, WMF and other unread
  pictures become a grey box; tracked changes show as accepted, without
  comments; date, merge and linked picture fields keep their saved result;
  positional tabs and paragraph borders or shading in a table cell are drawn
  as Word was measured to draw them, not in every combination; right-to-left,
  complex-script, CJK and combining-mark text may be drawn wrongly; some
  layout features (page borders, frames, drop caps, floating tables, …) are
  ignored. Every code is listed in
  [PDF warning codes](https://github.com/endigo/docrs/blob/main/docs/pdf-warnings.md).
* **`strict`** refuses any warning with `pdf_not_faithful`, so a document
  with equations or right-to-left or complex-script text is refused; without
  it the PDF is returned with the warnings.

### Fonts a document needs, and serverless use

`usedFonts` lists the faces a PDF of a document needs and its template does
not embed, so a server fetches only those from its font storage:

```js
usedFonts(docx);
// [{ family: "Inter", bold: false, italic: false, resolved: "Inter", candidates: ["Inter"], possible: false },
//  { family: "Inter", bold: true, ... }]
usedFonts({ html, reference, styles }); // or { markdown } or { json }, with the conversion's options
```

`usedFonts` reads the document without drawing it (a source is converted
first), headers, footers, notes and field values included, and sorts the faces
by family, then style. It is the library's `pdf::used_fonts` without the faces
the document embeds and those the built-in symbol font draws.

`family` is the font as the document names it, as in 1.1. `resolved` is the
family it is drawn under when `fonts` holds none of its candidates, and
`candidates` the families any of which, in `fonts`, draws it, in the order
the engine tries them, which is the order Word for Mac tries them:

1. the name itself, as you supply or alias it; Word never draws a list
   (`"Brand-SemiBold;Calibri"`) or a name it reads as another family
   (`"Arial-BoldMT"`, `"*Arial-Identity-H"`) by that name;
2. the font table's `w:altName` for that name;
3. the family Word reads the name as (`Arial`), or, for any other list,
   Word's substitute: Cambria, or Calibri when the font table declares the
   font sans or fixed-pitch.

A theme font (`w:asciiTheme`) is read as the same name set directly, so
its candidates are the same.

Word never draws a list's later members. A family Word has itself (Cambria,
Calibri, Arial, Georgia, ...) ends the list, since the run resolves to it
whether you supply it or not (a PDF still needs its file). `resolved` is the
`w:altName` or the family Word reads the name as when Word has that family,
else Word's substitute for a list Word picks by class, else `family`. A run in `"Brand-SemiBold;Calibri"` whose font table entry
has `w:altName` Cambria is drawn in Cambria, as Word draws it, so its
`resolved` is `"Cambria"` and its `candidates` are
`["Brand-SemiBold;Calibri", "Cambria"]`, named directly or by the theme;
without the `w:altName` its `resolved` is `"Cambria"` and its `candidates` are
`["Brand-SemiBold;Calibri", "Cambria"]`, or `"Calibri"` for a sans entry,
and a refusal names that substitute. A run in `"Brand"` whose
entry has `w:altName` Courier New resolves to Courier New, but its
`candidates` are `["Brand", "Courier New"]`: a supplied `Brand` draws it.
Fetch the first candidate you have, through your aliases. The 1.1 recipe, which fetches by
`family`, still fetches every font 1.1 drew.

`usedFonts` leaves out a face whose characters are only spaces or symbols
the built-in symbol font draws, and notes no drawn text references. `possible`
is `true` for a face pagination may not draw at all: one needed only for a
tab's leader, a soft hyphen's hyphen, a page field's or note mark's
characters when more than one face writes them, a note's continuation
separator, or a header or footer the first page does not show. `toPdf` still refuses without it, since fonts are
checked before the pages are laid out, so fetch it too.

`limits: "serverless"` sets budgets for a 512 MB function: the PDF caps
above, the [font budgets](#fonts-experimental), and 2 MiB of source and 12
MiB of reference and images per call. The XML of a `.docx` passed in, the
reference included, is budgeted across all its parts (`max_xml_units`: a unit a
node, per 8 attributes and per 16 bytes of text): 2,000,000 by default, about
3,000 pages of an ordinary document, and 200,000 with `serverless`, about 300
pages.

A call that draws a PDF leaves the instance's memory where its peak was,
like any other: the package replaces an instance past 128 MiB after the
call and loads font sets into the next one when a call first uses them.
Measured in Node 26: 130 pages of editor HTML with a 24-face set leave 40 MiB; 770 pages under the
default budgets leave 119 MiB.

## Bundlers and serverless functions

Mark `docrs-wasm` and `pdfrs-wasm` as external, runtime dependencies in your
bundler or framework, so the `.wasm` file is loaded from `node_modules`:
the package loads it from beside its entry through `import.meta.url`, and
bundlers do not copy that file. Output file tracing for serverless functions
copies `docrs_bg.wasm` with the package, as it follows `import.meta.url`.
Call it on the Node.js runtime. The handlers below are ES modules; CommonJS
server code can `require()` the package on the Node versions above.

Keep one font set per tenant for the life of the
process, and memoise the promise of `loadFontManifest`, not the set, so
concurrent cold requests fetch once and share one handle (each extra handle
counts against the live-set budget):

```ts
import { createFontCache, loadFontManifest, type FontManifestEntry, type FontSet } from "pdfrs-wasm";

const fontSets = new Map<string, Promise<FontSet>>();

function tenantFonts(tenant: string, entries: FontManifestEntry[]): Promise<FontSet> {
  let fonts = fontSets.get(tenant);
  if (!fonts) {
    fonts = loadFontManifest(entries, { cache: createFontCache(), limits: "serverless" });
    fonts.catch(() => fontSets.delete(tenant)); // retry after a failure
    fontSets.set(tenant, fonts);
  }
  return fonts;
}
// When a tenant's fonts change: (await fontSets.get(tenant))?.free(); fontSets.delete(tenant);
```

A PDF in the tenant's fonts (experimental): the manifest lists every face
the tenant uploaded, `usedFonts` says which ones the document draws, and
only those are fetched (over https, capped in bytes and time, and cached
by `id` across requests). The set is built for the request and freed after
it, so live sets never pile up; the cache keeps the bytes:

```ts
// a POST handler on the Node.js runtime
import { readFile } from "node:fs/promises";
import { createFontCache, fromHtml, loadFontManifest, usedFonts, type FontCache, type FontManifestEntry, type UsedFont } from "pdfrs-wasm";

const reference = new Uint8Array(await readFile("templates/advice.docx"));

// Your app: the signed-in user's tenant, from its own session (never a
// header or field the client sends), and the faces that tenant uploaded,
// each a signed https URL, with the families they stand in for
// (`{ Arial: "Inter" }`: documents asking for Arial are drawn in Inter).
declare function tenantOf(request: Request): Promise<string>;
declare function manifestOf(tenant: string): Promise<{ entries: FontManifestEntry[]; aliases: Record<string, string> }>;

// A 16 MiB cache for each of the 4 most recently served tenants: at most
// 64 MiB of font files kept between requests, however many tenants call.
const caches = new Map<string, FontCache>();
function cacheOf(tenant: string): FontCache {
  const cache = caches.get(tenant) ?? createFontCache({ maxBytes: 16 << 20 });
  caches.delete(tenant);
  caches.set(tenant, cache); // a Map iterates in insertion order: the oldest first
  if (caches.size > 4) caches.delete(caches.keys().next().value!);
  return cache;
}

// The engine's matching: names trimmed and in any case, a document's family
// read through `aliases` first, "Times" taken as "Times New Roman". It
// assumes each file holds the family its entry declares.
const key = (family: string) => {
  const name = family.trim().toLowerCase();
  return name === "times" ? "times new roman" : name;
};
// Of each face's candidates, the first the tenant has.
function needed(used: UsedFont[], entries: FontManifestEntry[], aliases: Record<string, string>) {
  const to = new Map(Object.entries(aliases).map(([from, family]) => [from.trim().toLowerCase(), key(family)]));
  const held = new Set(entries.map((entry) => key(entry.family)));
  const wanted = used.flatMap((face) => {
    const family = face.candidates
      .map((name) => to.get(name.trim().toLowerCase()) ?? key(name))
      .find((family) => held.has(family));
    return family === undefined ? [] : [{ family, italic: face.italic }];
  });
  // Both weights of a style: a variable file declared regular draws bold too.
  return (entry: FontManifestEntry) =>
    wanted.some((face) => face.family === key(entry.family) && face.italic === Boolean(entry.italic));
}

export async function POST(request: Request) {
  const tenant = await tenantOf(request);
  const html = await request.text();
  const options = { reference, limits: "serverless", redact: true } as const;
  const used = usedFonts({ html, ...options });
  const { entries, aliases } = await manifestOf(tenant);
  const fonts = await loadFontManifest(entries.filter(needed(used, entries, aliases)), {
    aliases, cache: cacheOf(tenant), limits: "serverless", timeoutMs: 10_000, signal: request.signal,
  });
  try {
    const { pdf } = fromHtml(html, { ...options, fonts, pdf: true, docx: false });
    return new Response(pdf.slice(), {
      headers: { "Content-Type": "application/pdf", "Content-Disposition": 'attachment; filename="advice.pdf"' },
    });
  } catch (error: any) {
    if (error.reason !== "pdf_font_program_missing") throw error;
    // A face the tenant never uploaded: ask for it by name.
    return Response.json({ missing: error.details.missing_fonts }, { status: 422 });
  } finally {
    fonts.free();
  }
}
```

The route leaves every other error as a 500: a construct the engine does
not draw yet (`pdf_not_yet_drawn`), a font that could not be fetched, a
budget.

A long-lived server (one process serving many exports) needs no wrapper
around the module: a panic throws in the request that hit it, and the next
request runs on a fresh instance.

MIT licensed; portions adapted from paper-docx (see `NOTICE.md`).
