# Web demo

A static page that converts Markdown or HTML to Word (`.docx`) and PDF in the
browser, with a reference document, fonts and pictures the visitor uploads.
Nothing is sent anywhere: `pdfrs-wasm` runs in a Web Worker on the page.

It is published to GitHub Pages by `.github/workflows/pages.yml` on every push
to `main` that touches the library, the WebAssembly crate or this directory.

## Build and run it locally

`build.sh` assembles the site from a built `pdfrs-wasm` package. The page
uses the package's own `index.js`, `docrs.js` and `docrs_bg.wasm`, with
`runtime.js` from this directory in place of the package's Node.js runtime:
it fetches the WebAssembly module instead of reading it from disk.

```sh
crates/docrs-wasm/build.sh --pdf-only
demo/build.sh crates/docrs-wasm/pkg-pdf /tmp/docrs-demo
python3 -m http.server 8000 -d /tmp/docrs-demo
```

To work on the page without building the crate, use a published package of
the same major version:

```sh
mkdir -p /tmp/pdfrs && (cd /tmp/pdfrs && npm pack pdfrs-wasm && tar xzf pdfrs-wasm-*.tgz)
demo/build.sh /tmp/pdfrs/package /tmp/docrs-demo
```

`tokens.css` and `base.css` hold the page's colours, type scale and base rules;
`style.css` the layout.
