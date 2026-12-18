# Web demo

A static page that converts Markdown or HTML to Word (`.docx`) and PDF in the
browser, with a live preview of the generated PDF. CodeMirror handles editing and
PDF.js shows a continuous document, rendering only pages near the viewport.
Scrolling either pane moves the other. When explicit page breaks match the
PDF, the editor lines up each page with its source. Otherwise it uses relative
scroll position. The site serves all assets locally and
`pdfrs-wasm` converts files in a Web Worker. Documents never leave the device.

`starter.docx` is a restyled copy of the library reference document. It uses
Carlito, Caladea and Cousine from Google Fonts. The demo bundles these fonts
for PDF generation, plus Inter and IBM Plex Mono for the interface. Word may
substitute fonts that aren't installed on the reader's computer. Use Settings
to add your own Word template, fonts and pictures.

It is published to GitHub Pages by `.github/workflows/pages.yml` on every push
to `main` that touches the library, the WebAssembly crate or this directory.

## Build and run it locally

`build.sh` assembles the site from a built `pdfrs-wasm` package. The page
uses the package's own `index.js`, `docrs.js` and `docrs_bg.wasm`, with
`runtime.js` from this directory in place of the package's Node.js runtime.
It fetches the WebAssembly module instead of reading it from disk.

```sh
npm ci --prefix demo --ignore-scripts
crates/docrs-wasm/build.sh --pdf-only
demo/build.sh crates/docrs-wasm/pkg-pdf /tmp/docrs-demo
python3 -m http.server 8000 -d /tmp/docrs-demo
```

To work on the page without building the crate, use a published package of
the same major version:

```sh
npm ci --prefix demo --ignore-scripts
mkdir -p /tmp/pdfrs && (cd /tmp/pdfrs && npm pack pdfrs-wasm && tar xzf pdfrs-wasm-*.tgz)
demo/build.sh /tmp/pdfrs/package /tmp/docrs-demo
```

`tokens.css` and `base.css` hold the page's colours, fonts and base rules.
`style.css` defines the layout.
