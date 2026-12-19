const build = new URL(import.meta.url).search;

const [{ createEditor, connectScroll }, { preview }] = await Promise.all([
  import(`./editor.js${build}`),
  import(`./preview.js${build}`),
]);

const SAMPLES = {
  start: {
    title: "Get started with docrs",
    markdown: `# Get started with docrs

docrs turns Markdown, HTML and TipTap JSON into Word files and PDFs. This page runs it in your browser: edit the text and the preview follows. The examples below do the same from your own code.

| Use it from       | Install                               |
|:------------------|:--------------------------------------|
| Node.js and React | \`npm install docrs-wasm\`              |
| Node.js, with PDF | \`npm install pdfrs-wasm\`              |
| Rust              | \`cargo add docrs --features markdown\` |
| Go, PHP, shell    | \`cargo install docrs-cli --locked\`    |

## Node.js

Use Node.js 20.19 or newer in 20.x, or 22.12 or newer. The packages are ES modules.

\`\`\`js
import { writeFile } from "node:fs/promises";
import { fromMarkdown } from "docrs-wasm";

const { docx } = fromMarkdown("# Hello\\n\\nFrom **Node.js**.");
await writeFile("hello.docx", docx);
\`\`\`

For HTML, call \`fromHtml\`. For a TipTap editor, pass \`editor.getJSON()\` to \`fromJson\`.

## PDF in Node.js

PDF export is in beta. You supply the fonts: the default template uses Calibri and Cambria, and this example draws them with Carlito and Caladea, free from Google Fonts.

\`\`\`js
import { readFile, writeFile } from "node:fs/promises";
import { fromMarkdown, loadFonts } from "pdfrs-wasm";

const fonts = loadFonts(
  [
    await readFile("fonts/Carlito-Bold.ttf"),
    await readFile("fonts/Caladea-Regular.ttf"),
    await readFile("fonts/Caladea-Bold.ttf"),
  ],
  { aliases: { Calibri: "Carlito", Cambria: "Caladea" } },
);
const markdown = "# Hello\\n\\nFrom **Node.js**.";
const { pdf } = fromMarkdown(markdown, { fonts, pdf: true });
await writeFile("hello.pdf", pdf);
\`\`\`

## React

The npm packages run on Node.js, so convert on the server. Add a POST route at \`/api/docx\`, and mark \`docrs-wasm\` as an external package in your bundler:

\`\`\`js
import { fromMarkdown } from "docrs-wasm";

export async function POST(request) {
  const { docx } = fromMarkdown(await request.text());
  return new Response(docx);
}
\`\`\`

Then call the route from a component:

\`\`\`jsx
export function ExportButton({ markdown }) {
  async function download() {
    const response = await fetch("/api/docx", {
      method: "POST",
      body: markdown,
    });
    if (!response.ok) return alert("The export failed.");
    const link = document.createElement("a");
    link.href = URL.createObjectURL(await response.blob());
    link.download = "document.docx";
    link.click();
    URL.revokeObjectURL(link.href);
  }
  return <button onClick={download}>Download Word file</button>;
}
\`\`\`

## Rust

\`\`\`rust
use docrs::markdown::{convert, MarkdownOptions};

fn main() -> Result<(), docrs::Error> {
    let markdown = "# Hello\\n\\nFrom **Rust**.";
    let options = MarkdownOptions::default();
    let (document, _report) = convert(markdown, None, &options)?;
    document.save("hello.docx")?;
    Ok(())
}
\`\`\`

## Go

There is no Go package. Run the \`docrs\` command, which you can install with Cargo or download from the [releases page](https://github.com/endigo/docrs/releases).

\`\`\`go
package main

import (
	"log"
	"os"
	"os/exec"
	"strings"
)

func main() {
	cmd := exec.Command("docrs", "from-markdown", "-", "--out", "hello.docx")
	cmd.Stdin = strings.NewReader("# Hello\\n\\nFrom **Go**.")
	cmd.Stderr = os.Stderr
	if err := cmd.Run(); err != nil {
		log.Fatal(err)
	}
}
\`\`\`

## PHP

PHP uses the same \`docrs\` command:

\`\`\`php
<?php
file_put_contents('hello.md', "# Hello\\n\\nFrom **PHP**.");
exec('docrs from-markdown hello.md --out hello.docx', $output, $status);
if ($status !== 0) {
    throw new RuntimeException("docrs failed with exit code $status");
}
\`\`\`

## Use your own template

A Word file can supply the styles, margins, headers and footers:

- **Node.js:** pass its bytes as \`reference\`, as in \`fromMarkdown(text, { reference })\`.
- **Rust:** open it with \`Document::open_path\` and pass \`Some(template)\` to \`convert\`.
- **Go, PHP and the shell:** add \`--reference template.docx\` to the command.

To try a template here, open **Settings**. The full documentation is on [GitHub](https://github.com/endigo/docrs).
`,
    html: `<h1>Get started with docrs</h1>

<p>docrs turns Markdown, HTML and TipTap JSON into Word files and PDFs. This page runs it in your browser: edit the text and the preview follows. The examples below do the same from your own code.</p>

<table>
  <tr><th>Use it from</th><th>Install</th></tr>
  <tr><td>Node.js and React</td><td><code>npm install docrs-wasm</code></td></tr>
  <tr><td>Node.js, with PDF</td><td><code>npm install pdfrs-wasm</code></td></tr>
  <tr><td>Rust</td><td><code>cargo add docrs --features markdown</code></td></tr>
  <tr><td>Go, PHP, shell</td><td><code>cargo install docrs-cli --locked</code></td></tr>
</table>

<h2>Node.js</h2>

<p>Use Node.js 20.19 or newer in 20.x, or 22.12 or newer. The packages are ES modules.</p>

<pre><code class="language-js">import { writeFile } from "node:fs/promises";
import { fromMarkdown } from "docrs-wasm";

const { docx } = fromMarkdown("# Hello\\n\\nFrom **Node.js**.");
await writeFile("hello.docx", docx);</code></pre>

<p>For HTML, call <code>fromHtml</code>. For a TipTap editor, pass <code>editor.getJSON()</code> to <code>fromJson</code>.</p>

<h2>PDF in Node.js</h2>

<p>PDF export is in beta. You supply the fonts: the default template uses Calibri and Cambria, and this example draws them with Carlito and Caladea, free from Google Fonts.</p>

<pre><code class="language-js">import { readFile, writeFile } from "node:fs/promises";
import { fromMarkdown, loadFonts } from "pdfrs-wasm";

const fonts = loadFonts(
  [
    await readFile("fonts/Carlito-Bold.ttf"),
    await readFile("fonts/Caladea-Regular.ttf"),
    await readFile("fonts/Caladea-Bold.ttf"),
  ],
  { aliases: { Calibri: "Carlito", Cambria: "Caladea" } },
);
const markdown = "# Hello\\n\\nFrom **Node.js**.";
const { pdf } = fromMarkdown(markdown, { fonts, pdf: true });
await writeFile("hello.pdf", pdf);</code></pre>

<h2>React</h2>

<p>The npm packages run on Node.js, so convert on the server. Add a POST route at <code>/api/docx</code>, and mark <code>docrs-wasm</code> as an external package in your bundler:</p>

<pre><code class="language-js">import { fromMarkdown } from "docrs-wasm";

export async function POST(request) {
  const { docx } = fromMarkdown(await request.text());
  return new Response(docx);
}</code></pre>

<p>Then call the route from a component:</p>

<pre><code class="language-jsx">export function ExportButton({ markdown }) {
  async function download() {
    const response = await fetch("/api/docx", {
      method: "POST",
      body: markdown,
    });
    if (!response.ok) return alert("The export failed.");
    const link = document.createElement("a");
    link.href = URL.createObjectURL(await response.blob());
    link.download = "document.docx";
    link.click();
    URL.revokeObjectURL(link.href);
  }
  return &lt;button onClick={download}&gt;Download Word file&lt;/button&gt;;
}</code></pre>

<h2>Rust</h2>

<pre><code class="language-rust">use docrs::markdown::{convert, MarkdownOptions};

fn main() -&gt; Result&lt;(), docrs::Error&gt; {
    let markdown = "# Hello\\n\\nFrom **Rust**.";
    let options = MarkdownOptions::default();
    let (document, _report) = convert(markdown, None, &amp;options)?;
    document.save("hello.docx")?;
    Ok(())
}</code></pre>

<h2>Go</h2>

<p>There is no Go package. Run the <code>docrs</code> command, which you can install with Cargo or download from the <a href="https://github.com/endigo/docrs/releases">releases page</a>.</p>

<pre><code class="language-go">package main

import (
	"log"
	"os"
	"os/exec"
	"strings"
)

func main() {
	cmd := exec.Command("docrs", "from-markdown", "-", "--out", "hello.docx")
	cmd.Stdin = strings.NewReader("# Hello\\n\\nFrom **Go**.")
	cmd.Stderr = os.Stderr
	if err := cmd.Run(); err != nil {
		log.Fatal(err)
	}
}</code></pre>

<h2>PHP</h2>

<p>PHP uses the same <code>docrs</code> command:</p>

<pre><code class="language-php">&lt;?php
file_put_contents('hello.md', "# Hello\\n\\nFrom **PHP**.");
exec('docrs from-markdown hello.md --out hello.docx', $output, $status);
if ($status !== 0) {
    throw new RuntimeException("docrs failed with exit code $status");
}</code></pre>

<h2>Use your own template</h2>

<p>A Word file can supply the styles, margins, headers and footers:</p>

<ul>
  <li><strong>Node.js:</strong> pass its bytes as <code>reference</code>, as in <code>fromMarkdown(text, { reference })</code>.</li>
  <li><strong>Rust:</strong> open it with <code>Document::open_path</code> and pass <code>Some(template)</code> to <code>convert</code>.</li>
  <li><strong>Go, PHP and the shell:</strong> add <code>--reference template.docx</code> to the command.</li>
</ul>

<p>To try a template here, open <strong>Settings</strong>. The full documentation is on <a href="https://github.com/endigo/docrs">GitHub</a>.</p>
`,
  },
  book: {
    title: "A book from one sheet",
    markdown: `# A book from one sheet

All you need is a sheet of paper and a pair of scissors. The finished book has **eight pages**, counting the front and back covers.

## Choose your paper

Start with a sheet of plain copier paper. Thicker stock makes a stubborn spine.

| Sheet | Finished size | Good for     |
|:------|:--------------|:-------------|
| A3    | 105 × 148 mm  | Sketches     |
| A4    | 74 × 105 mm   | Pocket notes |
| A5    | 52 × 74 mm    | Tiny poems   |

## Fold and cut

1. Fold the sheet in half lengthwise and open it.
2. Fold it across the short way, then fold each end back to the centre crease.
3. Unfold the sheet. Cut along the long crease through the **middle two panels** only.

Fold lengthwise again. Push the ends together until the slit opens into a diamond, then a cross. Wrap the pages around one another.

> *Number the pages in pencil before you unfold the book to draw on it.*
`,
    html: `<h1>A book from one sheet</h1>
<p>All you need is a sheet of paper and a pair of scissors. The finished book has <strong>eight pages</strong>, counting the front and back covers.</p>

<h2>Choose your paper</h2>
<p>Start with a sheet of plain copier paper. Thicker stock makes a stubborn spine.</p>

<table>
  <tr><th>Sheet</th><th>Finished size</th><th>Good for</th></tr>
  <tr><td>A3</td><td>105 × 148 mm</td><td>Sketches</td></tr>
  <tr><td>A4</td><td>74 × 105 mm</td><td>Pocket notes</td></tr>
  <tr><td>A5</td><td>52 × 74 mm</td><td>Tiny poems</td></tr>
</table>

<h2>Fold and cut</h2>
<ol>
  <li>Fold the sheet in half lengthwise and open it.</li>
  <li>Fold it across the short way, then fold each end back to the centre crease.</li>
  <li>Unfold the sheet. Cut along the long crease through the <strong>middle two panels</strong> only.</li>
</ol>

<p>Fold lengthwise again. Push the ends together until the slit opens into a diamond, then a cross. Wrap the pages around one another.</p>

<blockquote><p><em>Number the pages in pencil before you unfold the book to draw on it.</em></p></blockquote>
`,
  },
  receipt: {
    title: "Receipt 2026-0412",
    markdown: `<p style="text-align: center"><span style="font-family: Carlito; font-size: 22px; font-weight: 700; color: #b4532a">Quarry Lane Bindery</span></p>
<p style="text-align: center"><span style="font-family: Carlito; font-size: 18px; color: #4b5563">Receipt from Quarry Lane Bindery</span><br><span style="font-family: Carlito; font-size: 13px; color: #6b7280">Receipt #2026-0412</span></p>
<p style="text-align: center"><span style="font-family: Carlito; font-size: 40px; font-weight: 700; color: #1f2937">£89.10</span></p>

| <span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">AMOUNT PAID</span> | <span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">DATE PAID</span> | <span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">PAYMENT METHOD</span> |
|:--|:--|:--|
| <span style="font-family: Carlito">£89.10</span> | <span style="font-family: Carlito">18 December 2026</span> | <span style="font-family: Carlito">Card ending 4821</span> |

<br><span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">SUMMARY</span>

| <span style="font-family: Carlito">Item</span> | <span style="font-family: Carlito">Amount</span> |
|:--|--:|
| <span style="font-family: Carlito">A5 sketchbook, linen cover</span> <span style="font-family: Carlito; color: #6b7280">× 2</span> | <span style="font-family: Carlito">£28.00</span> |
| <span style="font-family: Carlito">Bone folder</span> | <span style="font-family: Carlito">£6.50</span> |
| <span style="font-family: Carlito">Waxed linen thread, 25 m</span> <span style="font-family: Carlito; color: #6b7280">× 3</span> | <span style="font-family: Carlito">£9.60</span> |
| <span style="font-family: Carlito">Saturday bookbinding class</span> | <span style="font-family: Carlito">£45.00</span> |
| <span style="font-family: Carlito; color: #6b7280">VAT (20%, included)</span> | <span style="font-family: Carlito; color: #6b7280">£14.85</span> |
| <span style="font-family: Carlito">**Amount paid**</span> | <span style="font-family: Carlito">**£89.10**</span> |

<br><span style="font-family: Carlito; font-size: 13px; color: #6b7280">If you have any questions, contact us at hello@quarrylane.example or call 0117 496 0123.</span>
`,
    html: `<p style="text-align: center"><span style="font-family: Carlito; font-size: 22px; font-weight: 700; color: #b4532a">Quarry Lane Bindery</span></p>
<p style="text-align: center"><span style="font-family: Carlito; font-size: 18px; color: #4b5563">Receipt from Quarry Lane Bindery</span><br><span style="font-family: Carlito; font-size: 13px; color: #6b7280">Receipt #2026-0412</span></p>
<p style="text-align: center"><span style="font-family: Carlito; font-size: 40px; font-weight: 700; color: #1f2937">£89.10</span></p>

<table>
  <tr>
    <td><span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">AMOUNT PAID</span></td>
    <td><span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">DATE PAID</span></td>
    <td><span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">PAYMENT METHOD</span></td>
  </tr>
  <tr>
    <td><span style="font-family: Carlito; color: #1f2937">£89.10</span></td>
    <td><span style="font-family: Carlito; color: #1f2937">18 December 2026</span></td>
    <td><span style="font-family: Carlito; color: #1f2937">Card ending 4821</span></td>
  </tr>
</table>

<p><br><span style="font-family: Carlito; font-size: 11px; font-weight: 700; color: #6b7280">SUMMARY</span></p>

<table>
  <tr><td><span style="font-family: Carlito; color: #1f2937">A5 sketchbook, linen cover</span> <span style="font-family: Carlito; color: #6b7280">× 2</span></td><td style="text-align: right"><span style="font-family: Carlito; color: #1f2937">£28.00</span></td></tr>
  <tr><td><span style="font-family: Carlito; color: #1f2937">Bone folder</span></td><td style="text-align: right"><span style="font-family: Carlito; color: #1f2937">£6.50</span></td></tr>
  <tr><td><span style="font-family: Carlito; color: #1f2937">Waxed linen thread, 25 m</span> <span style="font-family: Carlito; color: #6b7280">× 3</span></td><td style="text-align: right"><span style="font-family: Carlito; color: #1f2937">£9.60</span></td></tr>
  <tr><td><span style="font-family: Carlito; color: #1f2937">Saturday bookbinding class</span></td><td style="text-align: right"><span style="font-family: Carlito; color: #1f2937">£45.00</span></td></tr>
  <tr><td><span style="font-family: Carlito; color: #6b7280">VAT (20%, included)</span></td><td style="text-align: right"><span style="font-family: Carlito; color: #6b7280">£14.85</span></td></tr>
  <tr><td><span style="font-family: Carlito; font-weight: 700; color: #1f2937">Amount paid</span></td><td style="text-align: right"><span style="font-family: Carlito; font-weight: 700; color: #1f2937">£89.10</span></td></tr>
</table>

<p><br><span style="font-family: Carlito; font-size: 13px; color: #6b7280">If you have any questions, contact us at hello@quarrylane.example or call 0117 496 0123.</span></p>
`,
  },
  till: {
    title: "Till receipt R-0412",
    template: "till-roll.docx",
    pageNumbers: false,
    markdown: `\`\`\`
          QUARRY LANE BINDERY
    14 Quarry Lane, Bristol BS1 4QA
           Tel 0117 496 0123
----------------------------------------
Receipt R-0412          18/12/2026 14:32
Till 2                     Served by Sam
----------------------------------------
A5 SKETCHBOOK LINEN                28.00
  2 @ 14.00
BONE FOLDER                         6.50
WAXED THREAD 25M                    9.60
  3 @ 3.20
BINDING CLASS SAT                  45.00
----------------------------------------
7 ITEMS                 TOTAL  GBP 89.10
========================================
CARD CONTACTLESS                   89.10
CARD NO.             **** **** **** 4821
AUTH CODE                         083145
CHANGE DUE                          0.00
----------------------------------------
VAT RATE         NET       VAT     GROSS
20%            74.25     14.85     89.10
----------------------------------------
     THANK YOU FOR SHOPPING WITH US
     Keep this receipt for returns
       within 30 days of purchase

         *** CUSTOMER COPY ***
\`\`\`
`,
    html: `<pre>
          QUARRY LANE BINDERY
    14 Quarry Lane, Bristol BS1 4QA
           Tel 0117 496 0123
----------------------------------------
Receipt R-0412          18/12/2026 14:32
Till 2                     Served by Sam
----------------------------------------
A5 SKETCHBOOK LINEN                28.00
  2 @ 14.00
BONE FOLDER                         6.50
WAXED THREAD 25M                    9.60
  3 @ 3.20
BINDING CLASS SAT                  45.00
----------------------------------------
7 ITEMS                 TOTAL  GBP 89.10
========================================
CARD CONTACTLESS                   89.10
CARD NO.             **** **** **** 4821
AUTH CODE                         083145
CHANGE DUE                          0.00
----------------------------------------
VAT RATE         NET       VAT     GROSS
20%            74.25     14.85     89.10
----------------------------------------
     THANK YOU FOR SHOPPING WITH US
     Keep this receipt for returns
       within 30 days of purchase

         *** CUSTOMER COPY ***
</pre>
`,
  },
  ticket: {
    title: "The Last Lamplighter",
    markdown: `<p style="text-align: center"><span style="font-family: Cousine; font-size: 15px; color: #8a3150">MOTH LANE PICTURE HOUSE</span></p>

<p style="text-align: center"><span style="font-size: 46px; font-weight: 700; color: #272046">The Last Lamplighter</span><br><span style="font-size: 21px; font-style: italic; color: #8a3150">Silent film with live piano by Iris Bell</span></p>

<p style="text-align: center"><span style="font-family: Carlito; font-size: 20px; font-weight: 700; color: #272046">Friday 12 March 2027 · 7.30 pm</span></p>

<table width="100%">
  <colgroup><col width="40%"><col width="30%"><col width="30%"></colgroup>
  <tr>
    <th colspan="2">Admit one · Adult</th>
    <th style="text-align: right">£12.00</th>
  </tr>
  <tr>
    <td><span style="font-family: Carlito; font-size: 13px; color: #8a3150">SECTION</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">Stalls</span></td>
    <td style="text-align: center"><span style="font-family: Carlito; font-size: 13px; color: #8a3150">ROW</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">D</span></td>
    <td style="text-align: right"><span style="font-family: Carlito; font-size: 13px; color: #8a3150">SEAT</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">14</span></td>
  </tr>
</table>

<br>**Moth Lane Picture House** · 6 Moth Lane, Bristol

Show this ticket on your phone or bring a printed copy. For step-free access to the stalls, use the blue door on Mill Yard.

**7.00 pm** · Doors open. Pick up a programme in the foyer.\\
**7.30 pm** · The lights go down for the first reel.\\
**8.45 pm** · Stay for a short chat with Iris at the piano.

*Please leave the slip attached for the usher.*

---

<p style="text-align: center"><span style="font-family: Cousine; font-size: 14px; color: #8a3150">BOX OFFICE COPY · ML-0312-D14</span><br><strong>The Last Lamplighter</strong> · 12 March · 7.30 pm<br>Stalls · D14 · Adult · £12.00</p>
`,
    html: `<p style="text-align: center"><span style="font-family: Cousine; font-size: 15px; color: #8a3150">MOTH LANE PICTURE HOUSE</span></p>

<p style="text-align: center"><span style="font-size: 46px; font-weight: 700; color: #272046">The Last Lamplighter</span><br><span style="font-size: 21px; font-style: italic; color: #8a3150">Silent film with live piano by Iris Bell</span></p>

<p style="text-align: center"><span style="font-family: Carlito; font-size: 20px; font-weight: 700; color: #272046">Friday 12 March 2027 · 7.30 pm</span></p>

<table width="100%">
  <colgroup><col width="40%"><col width="30%"><col width="30%"></colgroup>
  <tr>
    <th colspan="2">Admit one · Adult</th>
    <th style="text-align: right">£12.00</th>
  </tr>
  <tr>
    <td><span style="font-family: Carlito; font-size: 13px; color: #8a3150">SECTION</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">Stalls</span></td>
    <td style="text-align: center"><span style="font-family: Carlito; font-size: 13px; color: #8a3150">ROW</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">D</span></td>
    <td style="text-align: right"><span style="font-family: Carlito; font-size: 13px; color: #8a3150">SEAT</span><br><span style="font-size: 28px; font-weight: 700; color: #272046">14</span></td>
  </tr>
</table>

<p><br><strong>Moth Lane Picture House</strong> · 6 Moth Lane, Bristol</p>
<p>Show this ticket on your phone or bring a printed copy. For step-free access to the stalls, use the blue door on Mill Yard.</p>

<p><strong>7.00 pm</strong> · Doors open. Pick up a programme in the foyer.
<br><strong>7.30 pm</strong> · The lights go down for the first reel.
<br><strong>8.45 pm</strong> · Stay for a short chat with Iris at the piano.</p>

<p><em>Please leave the slip attached for the usher.</em></p>
<hr>

<p style="text-align: center"><span style="font-family: Cousine; font-size: 14px; color: #8a3150">BOX OFFICE COPY · ML-0312-D14</span><br><strong>The Last Lamplighter</strong> · 12 March · 7.30 pm<br>Stalls · D14 · Adult · £12.00</p>
`,
  },
  menu: {
    title: "Orchard supper",
    markdown: `<p style="text-align: center"><span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #42624e">THE COPPER QUINCE · BRISTOL</span></p>
<p style="text-align: center"><span style="font-size: 43px; font-style: italic; color: #672631">Orchard supper</span><br><span style="font-size: 18px; color: #42624e">Saturday 16 October 2027 · Three courses for £32</span></p>

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">TO START</span></p>

**Roast squash soup**
: Sage butter, toasted seeds and a slice of brown bread

**Smoked trout on toast**
: Pickled apple, horseradish cream and dill

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">FROM THE OVEN</span></p>

**Slow-roast pork shoulder**
: Cider gravy, crushed swede and a spoonful of crab apple jelly

**Leek and chestnut pie**
: A mustard pastry lid, buttered greens and a jug of onion gravy

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">PUDDING</span></p>

**Pear and ginger crumble**
: Warm vanilla custard served on the side

**Baked quince**
: Thick yoghurt, blossom honey and a crisp almond biscuit

---

<p style="text-align: center"><span style="font-size: 15px; font-style: italic; color: #42624e">Choose one dish from each course. Please tell us about any allergies when you order.</span></p>
`,
    html: `<p style="text-align: center"><span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #42624e">THE COPPER QUINCE · BRISTOL</span></p>
<p style="text-align: center"><span style="font-size: 43px; font-style: italic; color: #672631">Orchard supper</span><br><span style="font-size: 18px; color: #42624e">Saturday 16 October 2027 · Three courses for £32</span></p>

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">TO START</span></p>
<dl>
  <dt><strong>Roast squash soup</strong></dt>
  <dd>Sage butter, toasted seeds and a slice of brown bread</dd>
  <dt><strong>Smoked trout on toast</strong></dt>
  <dd>Pickled apple, horseradish cream and dill</dd>
</dl>

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">FROM THE OVEN</span></p>
<dl>
  <dt><strong>Slow-roast pork shoulder</strong></dt>
  <dd>Cider gravy, crushed swede and a spoonful of crab apple jelly</dd>
  <dt><strong>Leek and chestnut pie</strong></dt>
  <dd>A mustard pastry lid, buttered greens and a jug of onion gravy</dd>
</dl>

<p style="text-align: center"><span style="font-family: Carlito; font-weight: 700; font-size: 16px; color: #672631">PUDDING</span></p>
<dl>
  <dt><strong>Pear and ginger crumble</strong></dt>
  <dd>Warm vanilla custard served on the side</dd>
  <dt><strong>Baked quince</strong></dt>
  <dd>Thick yoghurt, blossom honey and a crisp almond biscuit</dd>
</dl>

<hr>
<p style="text-align: center"><span style="font-size: 15px; font-style: italic; color: #42624e">Choose one dish from each course. Please tell us about any allergies when you order.</span></p>
`,
  },
  recipe: {
    title: "Pear and ginger crumble",
    markdown: `<span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #42624e">THE COPPER QUINCE · KITCHEN NOTES</span>

# Pear and ginger crumble

<span style="font-family: Carlito; font-weight: 700; color: #672631; background-color: #f6e3cb"> Serves 4 </span> · 15 minutes to prepare · 30 minutes to bake · 5 minutes to rest

## Ingredients

- 4 firm, ripe pears (about 600 g)
- 1 tbsp lemon juice
- 2 pieces of stem ginger and 1 tbsp of syrup from the jar
- 100 g plain flour and a pinch of salt
- 75 g cold unsalted butter, cubed
- 50 g rolled oats and 50 g light brown sugar
- Warm vanilla custard, to serve

## Method

1. Heat the oven to **200°C (180°C fan)**. Set a shallow 20 cm baking dish on a tray to catch any drips.
2. Peel and core the pears. Cut them into thick slices and toss with the lemon juice in the dish. Chop the ginger finely and stir it through the pears with the syrup.
3. Rub the butter into the flour and salt with your fingertips. Stop while a few lumps are still the size of peas. Stir in the oats and sugar.
4. Scatter the crumbs over the fruit without pressing them down. Bake for **30 minutes**, until the top is golden and the juice bubbles at the edges.
5. Leave to stand for **5 minutes**. Spoon into bowls and serve with warm vanilla custard.

> *Squeeze a handful of topping in your palm, then break it up over the dish. Those bigger crumbs make the crunchiest bits.*
`,
    html: `<p><span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #42624e">THE COPPER QUINCE · KITCHEN NOTES</span></p>
<h1>Pear and ginger crumble</h1>
<p><span style="font-family: Carlito; font-weight: 700; color: #672631; background-color: #f6e3cb"> Serves 4 </span> · 15 minutes to prepare · 30 minutes to bake · 5 minutes to rest</p>

<h2>Ingredients</h2>
<ul>
  <li>4 firm, ripe pears (about 600 g)</li>
  <li>1 tbsp lemon juice</li>
  <li>2 pieces of stem ginger and 1 tbsp of syrup from the jar</li>
  <li>100 g plain flour and a pinch of salt</li>
  <li>75 g cold unsalted butter, cubed</li>
  <li>50 g rolled oats and 50 g light brown sugar</li>
  <li>Warm vanilla custard, to serve</li>
</ul>

<h2>Method</h2>
<ol>
  <li>Heat the oven to <strong>200°C (180°C fan)</strong>. Set a shallow 20 cm baking dish on a tray to catch any drips.</li>
  <li>Peel and core the pears. Cut them into thick slices and toss with the lemon juice in the dish. Chop the ginger finely and stir it through the pears with the syrup.</li>
  <li>Rub the butter into the flour and salt with your fingertips. Stop while a few lumps are still the size of peas. Stir in the oats and sugar.</li>
  <li>Scatter the crumbs over the fruit without pressing them down. Bake for <strong>30 minutes</strong>, until the top is golden and the juice bubbles at the edges.</li>
  <li>Leave to stand for <strong>5 minutes</strong>. Spoon into bowls and serve with warm vanilla custard.</li>
</ol>

<blockquote><p><em>Squeeze a handful of topping in your palm, then break it up over the dish. Those bigger crumbs make the crunchiest bits.</em></p></blockquote>
`,
  },
  agenda: {
    title: "Spring print fair",
    markdown: `<span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #12645e">QUARRY LANE BINDERY / PLANNING MEETING</span>

# Spring print fair

**Tuesday 9 March 2027** · 10.00–10.45 · Upstairs workroom

**Chair** Jo Vale · **Minutes** Kit Penn

We have 23 applications for 18 stalls. Today we’ll settle the floor plan and agree on a selection process for the stalls and waiting list.

## Running order

| Start | Item | Lead |
|:------|:-----|:----:|
| 10.00 | Check the hall plan against the measurements | Kit |
| 10.10 | Choose a spot for the printing press | Jo |
| 10.20 | Agree how to allocate stalls and rank the waiting list | Bea |
| 10.35 | Set a deadline for stallholders to reply | Kit |
| 10.40 | Read back decisions and assign jobs | Jo |

## Before we meet

- [x] **Kit** to measure the doorways and mark the sockets on the plan.
- [ ] **Bea** to bring the applications, sorted by printmaking technique.
- [ ] **Jo** to check how much room the press needs with the handle extended.

> [!NOTE]
> A class is using the ground floor until 10.30. Please use the stairs in the yard.
`,
    html: `<p><span style="font-family: Carlito; font-size: 14px; font-weight: 700; color: #12645e">QUARRY LANE BINDERY / PLANNING MEETING</span></p>

<h1>Spring print fair</h1>
<p><strong>Tuesday 9 March 2027</strong> · 10.00–10.45 · Upstairs workroom</p>
<p><strong>Chair</strong> Jo Vale · <strong>Minutes</strong> Kit Penn</p>
<p>We have 23 applications for 18 stalls. Today we’ll settle the floor plan and agree on a selection process for the stalls and waiting list.</p>

<h2>Running order</h2>
<table>
  <tr><th>Start</th><th>Item</th><th style="text-align: center">Lead</th></tr>
  <tr><td>10.00</td><td>Check the hall plan against the measurements</td><td style="text-align: center">Kit</td></tr>
  <tr><td>10.10</td><td>Choose a spot for the printing press</td><td style="text-align: center">Jo</td></tr>
  <tr><td>10.20</td><td>Agree how to allocate stalls and rank the waiting list</td><td style="text-align: center">Bea</td></tr>
  <tr><td>10.35</td><td>Set a deadline for stallholders to reply</td><td style="text-align: center">Kit</td></tr>
  <tr><td>10.40</td><td>Read back decisions and assign jobs</td><td style="text-align: center">Jo</td></tr>
</table>

<h2>Before we meet</h2>
<ul>
  <li>☒ <strong>Kit</strong> to measure the doorways and mark the sockets on the plan.</li>
  <li>☐ <strong>Bea</strong> to bring the applications, sorted by printmaking technique.</li>
  <li>☐ <strong>Jo</strong> to check how much room the press needs with the handle extended.</li>
</ul>

<blockquote>
  <p><strong>Note</strong></p>
  <p>A class is using the ground floor until 10.30. Please use the stairs in the yard.</p>
</blockquote>
`,
  },
};

const $ = (id) => document.getElementById(id);

const state = {
  format: "markdown",
  text: { markdown: SAMPLES.start.markdown, html: SAMPLES.start.html },
  names: { markdown: "", html: "" },
  sample: { markdown: "start", html: "start" },
  referenceName: null,
  sampleReference: null,
  fontFiles: [],
  faces: [],
  aliases: {},
  images: [],
  needed: [],
  pdfReport: null,
  urls: { docx: null, pdf: null },
  busy: false,
  again: false,
  ready: false,
};

const worker = new Worker(new URL(`./worker.js${build}`, import.meta.url), { type: "module" });
const pending = new Map();
let nextId = 0;
let resolveReady;
const ready = new Promise((resolve) => (resolveReady = resolve));

worker.onmessage = ({ data }) => {
  if (data.ready) return resolveReady();
  const call = pending.get(data.id);
  pending.delete(data.id);
  if (data.ok) call.resolve(data.result);
  else call.reject(Object.assign(new Error(data.error.message), data.error));
};

worker.onerror = (event) => {
  event.preventDefault();
  showError("The converter could not load", event.message || "Reload the page to try again.");
  $("convert-status").textContent = "The converter could not load.";
};

function call(kind, payload) {
  return ready.then(
    () =>
      new Promise((resolve, reject) => {
        const id = nextId++;
        pending.set(id, { resolve, reject });
        worker.postMessage({ id, kind, payload });
      }),
  );
}

const styleName = ({ bold, italic }) =>
  bold && italic ? "Bold italic" : bold ? "Bold" : italic ? "Italic" : "Regular";

const lower = (name) => name.trim().toLowerCase();

const kilobytes = (bytes) => `${Math.max(1, Math.round(bytes / 1024)).toLocaleString("en")} KB`;

function element(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((child) => child !== null && child !== undefined));
  return node;
}

function setDownload(kind, bytes, type) {
  const link = $(`download-${kind}`);
  if (state.urls[kind]) URL.revokeObjectURL(state.urls[kind]);
  state.urls[kind] = bytes ? URL.createObjectURL(new Blob([bytes], { type })) : null;
  if (state.urls[kind]) {
    link.href = state.urls[kind];
    link.removeAttribute("aria-disabled");
  } else {
    link.removeAttribute("href");
    link.setAttribute("aria-disabled", "true");
  }
}

function showPreview(which) {
  if (which !== "pages") preview(null);
  for (const id of ["preview-loading", "preview-empty", "preview-fonts", "preview-error", "pages"]) {
    $(id).hidden = id !== which;
  }
}

function showError(title, message) {
  $("error-title").textContent = title;
  $("error-message").textContent = message;
  showPreview("preview-error");
}

const loadedFamilies = () => new Set(state.faces.map((face) => lower(face.family)));

function drawnWith(group) {
  const families = loadedFamilies();
  const drawn = state.pdfReport?.fonts?.find((font) => lower(font.requested_family) === lower(group.family));
  if (drawn && drawn.source !== "alias") return drawn.selected_family;
  const direct = group.candidates.find((candidate) => families.has(lower(candidate)));
  return direct && state.aliases[group.resolved] === undefined ? direct : null;
}

function renderNeeded() {
  const groups = new Map();
  for (const face of state.needed) {
    const group = groups.get(face.family) ?? { family: face.family, resolved: face.resolved, candidates: face.candidates, styles: [] };
    group.styles.push(styleName(face));
    groups.set(face.family, group);
  }
  const body = $("needed");
  body.replaceChildren();
  const uploaded = [...new Map(state.faces.map((face) => [lower(face.family), face.family])).values()];
  for (const group of groups.values()) {
    const name = element("th", { scope: "row", textContent: group.family });
    if (lower(group.resolved) !== lower(group.family)) {
      name.append(element("span", { className: "muted", textContent: ` read as ${group.resolved}` }));
    }
    const cell = element("td");
    const direct = drawnWith(group);
    if (direct) {
      cell.textContent = direct;
    } else {
      const select = element("select", { name: `alias-${group.resolved}` });
      select.setAttribute("aria-label", `Draw ${group.family} with`);
      select.append(element("option", { value: "", textContent: "Choose font" }));
      for (const family of uploaded) select.append(element("option", { value: family, textContent: family }));
      select.value = state.aliases[group.resolved] ?? "";
      select.disabled = uploaded.length === 0;
      select.classList.toggle("is-missing", select.value === "");
      select.addEventListener("change", () => {
        const family = select.value;
        updateFonts(({ files, aliases }) => {
          if (family) aliases[group.resolved] = family;
          else delete aliases[group.resolved];
          return { files, aliases };
        });
      });
      cell.append(select);
    }
    body.append(element("tr", {}, name, element("td", { textContent: group.styles.join(", ") }), cell));
  }
  $("needed-table").hidden = groups.size === 0;
}

function renderFontFiles() {
  const list = $("font-list");
  list.replaceChildren(
    ...state.fontFiles.map((file) => {
      const remove = element("button", { type: "button", className: "btn btn--quiet btn--small", textContent: "Remove" });
      remove.setAttribute("aria-label", `Remove ${file.name}`);
      remove.addEventListener("click", () => {
        updateFonts(({ files, aliases }) => ({ files: files.filter((kept) => kept !== file), aliases }));
      });
      return element("li", {}, element("span", { className: "files__name", textContent: file.name }), element("span", { className: "num muted", textContent: kilobytes(file.bytes.byteLength) }), remove);
    }),
  );
  $("fonts-clear").hidden = state.fontFiles.length === 0;
  const families = [...new Set(state.faces.map((face) => face.family))];
  $("fonts-status").hidden = state.fontFiles.length === 0 && state.faces.length === 12;
  const faces = state.faces.length === 1 ? "1 face" : `${state.faces.length} faces`;
  $("fonts-status").textContent =
    state.faces.length === 0 ? "No fonts loaded." : `${faces} from ${families.join(", ")}.`;
}

function renderImages() {
  $("image-list").replaceChildren(
    ...state.images.map((image, index) => {
      const remove = element("button", { type: "button", className: "btn btn--quiet btn--small", textContent: "Remove" });
      remove.setAttribute("aria-label", `Remove ${image.name}`);
      remove.addEventListener("click", () => {
        state.images.splice(index, 1);
        sendImages();
      });
      return element("li", {}, element("code", { className: "files__name", textContent: image.name }), element("span", { className: "num muted", textContent: kilobytes(image.bytes.byteLength) }), remove);
    }),
  );
  $("images-clear").hidden = state.images.length === 0;
}

function renderReport(report, pdfReport, pdfError) {
  const rows = [];
  for (const warning of report?.warnings ?? []) {
    rows.push([warning.line ? `Line ${warning.line}` : "Word", warning.code, warning.message]);
  }
  for (const note of report?.notes ?? []) rows.push(["Word", note.code, note.message]);
  for (const warning of pdfReport?.warnings ?? []) {
    rows.push([warning.count > 1 ? `PDF, ${warning.count} times` : "PDF", warning.code, warning.message]);
  }
  for (const note of pdfReport?.notes ?? []) rows.push(["PDF", note.code, note.message]);
  if (pdfError && pdfError.reason !== "pdf_font_program_missing") rows.push(["PDF", pdfError.reason ?? pdfError.code ?? "internal_error", pdfError.message]);
  $("report-rows").replaceChildren(
    ...rows.map(([where, code, message]) =>
      element("tr", {}, element("td", { textContent: where }), element("td", {}, element("code", { textContent: code })), element("td", { textContent: message })),
    ),
  );
  $("report-count").textContent = `(${rows.length})`;
  $("report").hidden = rows.length === 0;
  $("view-report").hidden = rows.length === 0;
  $("view-report").textContent = `Report (${rows.length})`;
}

function renderMissing(missing) {
  const families = new Map();
  for (const face of missing) {
    const family = families.get(face.family) ?? { styles: [], others: face.candidates.slice(1) };
    family.styles.push(styleName(face).toLowerCase());
    families.set(face.family, family);
  }
  $("missing").replaceChildren(
    ...[...families].map(([name, { styles, others }]) =>
      element("li", {}, element("strong", { textContent: name }), `: ${styles.join(", ")}`, others.length ? element("span", { className: "muted", textContent: `, or ${others.join(", ")}` }) : null),
    ),
  );
}

async function convert() {
  if (!state.ready) return;
  if (state.busy) {
    state.again = true;
    return;
  }
  state.busy = true;
  const revision = edits;
  $("convert-status").textContent = "Converting…";
  try {
    if (!state.text[state.format].trim()) {
      showPreview("preview-empty");
      $("convert-status").textContent = "Waiting for text";
      state.needed = [];
      renderNeeded();
      renderReport(null, null, null);
      return;
    }
    const result = await call("convert", {
      format: state.format,
      source: state.text[state.format],
      toc: $("opt-toc").checked,
      pageNumbers: $("opt-pages").checked,
      pdf: true,
    });
    if (revision !== edits) return;
    state.needed = result.needed;
    state.pdfReport = result.pdfReport;
    setDownload("docx", result.docx, "application/vnd.openxmlformats-officedocument.wordprocessingml.document");
    setDownload("pdf", result.pdf, "application/pdf");
    const time = `${Math.round(result.ms).toLocaleString("en")} ms`;
    if (result.pdf) {
      showPreview("pages");
      preview(result.pdf).then(ready => {
        if (ready && revision === edits) scrollSync.refresh();
      });
      $("convert-status").textContent = `Converted in ${time}`;
    } else if (!result.pdfError || result.pdfError.reason === "pdf_font_program_missing") {
      const families = loadedFamilies();
      renderMissing(
        result.pdfError?.details?.missing_fonts ??
          result.needed.filter((face) => !face.candidates.some((candidate) => families.has(lower(candidate)))),
      );
      showPreview("preview-fonts");
      $("convert-status").textContent = `PDF needs fonts`;
    } else {
      showError("The PDF could not be drawn", `${result.pdfError.message} The .docx is ready to download.`);
      $("convert-status").textContent = `DOCX ready`;
    }
    renderReport(result.report, result.pdfReport, result.pdfError);
    renderNeeded();
  } catch (error) {
    if (revision !== edits) return;
    setDownload("docx", null);
    setDownload("pdf", null);
    showError("The document could not be converted", error.message);
    $("convert-status").textContent = "Conversion failed.";
    renderReport(null, null, null);
  } finally {
    state.busy = false;
    if (state.again) {
      state.again = false;
      convert();
    }
  }
}

let timer, edits = 0;
function schedule(delay = 300) {
  scrollSync.pause();
  edits++;
  if (state.ready) $("convert-status").textContent = "Updating…";
  for (const kind of ["pdf", "docx"]) setDownload(kind, null);
  clearTimeout(timer);
  timer = setTimeout(convert, delay);
}

let fontQueue = Promise.resolve();

function updateFonts(change) {
  fontQueue = fontQueue.then(async () => {
    const next = change({ files: [...state.fontFiles], aliases: { ...state.aliases } });
    try {
      let { faces } = await call("fonts", { files: next.files.map((file) => file.bytes), aliases: next.aliases });
      const families = new Set(faces.map((face) => lower(face.family)));
      const kept = Object.fromEntries(Object.entries(next.aliases).filter(([, family]) => families.has(lower(family))));
      if (Object.keys(kept).length !== Object.keys(next.aliases).length) {
        ({ faces } = await call("fonts", { files: next.files.map((file) => file.bytes), aliases: kept }));
      }
      state.fontFiles = next.files;
      state.aliases = kept;
      state.faces = faces;
      renderFontFiles();
    } catch (error) {
      const file = Number.isInteger(error.file) ? next.files[error.file]?.name : null;
      renderFontFiles();
      $("fonts-status").hidden = false;
      $("fonts-status").textContent = file ? `${file}: ${error.message}` : error.message;
    } finally {
      renderNeeded();
      schedule(0);
    }
  });
}

async function sendImages() {
  await call("images", { files: state.images });
  renderImages();
  schedule(0);
}

const readFiles = (input) =>
  Promise.all([...input.files].map(async (file) => ({ name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) })));

function selectFormat(format, focus = false) {
  state.format = format;
  $("filename").value = state.names[format];
  for (const tab of document.querySelectorAll(".tab")) {
    const selected = tab.dataset.format === format;
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    if (selected && focus) tab.focus();
  }
  $("source").setAttribute("aria-labelledby", `tab-${format}`);
  editor.load(format, state.text[format]);
  updateStats();
  schedule(0);
  followSample();
}

for (const tab of document.querySelectorAll(".tab")) {
  tab.addEventListener("click", () => selectFormat(tab.dataset.format));
  tab.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    selectFormat(state.format === "markdown" ? "html" : "markdown", true);
  });
}

function currentSample() {
  const text = state.text[state.format];
  if (!text) return "blank";
  return Object.keys(SAMPLES).find((key) => SAMPLES[key][state.format] === text) ?? "";
}

function updateName() {
  const name = state.names[state.format];
  const fallback = SAMPLES[currentSample()]?.title ?? "Untitled";
  $("filename").placeholder = fallback;
  const base = (name.trim() || fallback).replace(/[\\/:*?"<>|]/g, "-").replace(/\.(docx|pdf)$/i, "");
  for (const kind of ["docx", "pdf"]) $(`download-${kind}`).download = `${base || fallback}.${kind}`;
}

$("filename").addEventListener("input", event => {
  state.names[state.format] = event.target.value;
  updateName();
});
$("filename").addEventListener("keydown", event => {
  if (event.key === "Enter") event.target.blur();
});

function updateStats() {
  updateName();
  const text = state.text[state.format];
  $("sample").value = currentSample();
  const count = text.split("\n").length;
  $("stats").textContent = `${count} ${count === 1 ? "line" : "lines"} · ${text.length.toLocaleString()} characters`;
}

const editor = createEditor($("source"), text => {
  state.text[state.format] = text;
  updateStats();
  schedule();
});

const scrollSync = connectScroll(editor.view, $("sheet"), $("pages"));

$("sample").addEventListener("change", (event) => {
  const choice = event.target.value;
  if (currentSample() === "" && !confirm("Replace your text?")) {
    event.target.value = "";
    return;
  }
  state.names[state.format] = $("filename").value = "";
  state.sample[state.format] = choice;
  editor.replace(SAMPLES[choice]?.[state.format] ?? "");
  followSample();
});

$("source-file").addEventListener("change", async (event) => {
  const [file] = event.target.files;
  if (!file) return;
  const format = /\.html?$/i.test(file.name) ? "html" : "markdown";
  const text = await file.text();
  event.target.value = "";
  state.names[format] = file.name.replace(/\.[^.]+$/, "");
  state.sample[format] = null;
  selectFormat(format);
  editor.replace(text);
});

async function setReference(bytes, name, sample = false) {
  try {
    const { inspect } = await call("reference", { bytes });
    state.referenceName = name;
    state.sampleReference = sample ? name : null;
    $("reference-status").textContent = name ? `Using ${name}.` : "Using the default template.";
    $("reference-problems").replaceChildren(
      ...(inspect?.problems ?? []).map((problem) => element("li", { textContent: problem.message })),
    );
    $("reference-clear").hidden = name === null;
    schedule(0);
  } catch (error) {
    $("reference-status").textContent = `${name} was not used: ${error.message}`;
  }
}

let sampleQueue = Promise.resolve();

function followSample() {
  sampleQueue = sampleQueue.then(async () => {
    if (state.referenceName && !state.sampleReference) return;
    const { template = null, pageNumbers = true } = SAMPLES[state.sample[state.format]] ?? {};
    if (template === state.sampleReference) return;
    $("opt-pages").checked = pageNumbers;
    if (!template) return setReference(null, null);
    const response = await fetch(new URL(template + build, import.meta.url)).catch(() => null);
    if (response?.ok) await setReference(new Uint8Array(await response.arrayBuffer()), template, true);
    else $("reference-status").textContent = `${template} could not be loaded.`;
  });
}

$("reference-file").addEventListener("change", async (event) => {
  const [file] = await readFiles(event.target);
  event.target.value = "";
  if (file) setReference(file.bytes, file.name);
});

$("reference-clear").addEventListener("click", () => setReference(null, null));

$("starter").addEventListener("click", async () => {
  const { docx } = await call("starter");
  const url = URL.createObjectURL(new Blob([docx], { type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document" }));
  element("a", { href: url, download: "docrs-reference.docx" }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
});

for (const input of document.querySelectorAll(".font-input")) {
  input.addEventListener("change", async (event) => {
    const added = await readFiles(event.target);
    event.target.value = "";
    const names = new Set(added.map((file) => file.name));
    updateFonts(({ files, aliases }) => ({ files: [...files.filter((file) => !names.has(file.name)), ...added], aliases }));
  });
}

$("fonts-clear").addEventListener("click", () => updateFonts(() => ({ files: [], aliases: {} })));

$("image-files").addEventListener("change", async (event) => {
  const added = await readFiles(event.target);
  event.target.value = "";
  const names = new Set(added.map((file) => file.name));
  state.images = [...state.images.filter((image) => !names.has(image.name)), ...added];
  sendImages();
});

$("images-clear").addEventListener("click", () => {
  state.images = [];
  sendImages();
});

for (const id of ["opt-toc", "opt-pages"]) $(id).addEventListener("change", () => schedule(0));

for (const kind of ["docx", "pdf"]) {
  $(`download-${kind}`).addEventListener("click", (event) => {
    if (!state.urls[kind]) event.preventDefault();
  });
}

$("view-report").onclick = () => {
  $("options").showModal();
  $("report").open = true;
  $("report").querySelector("summary").focus();
};
$("settings").onclick = () => $("options").showModal();
$("dismiss").onclick = () => $("options").close();
$("choose-fonts").onclick = () => {
  $("options").showModal();
  $("font-files").focus();
};
$("options").onclick = event => {
  if (event.target === $("options")) $("options").close();
};

function expandPreview(expanded) {
  document.body.classList.toggle("expanded", expanded);
  const button = $("expand");
  button.setAttribute("aria-pressed", expanded);
  button.title = expanded ? "Exit expanded preview" : "Expand preview";
  button.setAttribute("aria-label", button.title);
  button.querySelector("path").setAttribute("d", expanded
    ? "M3 9h6V3m6 0v6h6m0 6h-6v6m-6 0v-6H3"
    : "M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6");
}

$("expand").onclick = () => expandPreview(!document.body.classList.contains("expanded"));
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && document.body.classList.contains("expanded") && !$("options").open) expandPreview(false);
});

editor.load("markdown", state.text.markdown);
updateStats();
renderImages();

call("hello").then(({ version, faces }) => {
  $("version").textContent = "v" + version;
  state.faces = faces;
  renderFontFiles();
  state.ready = true;
  clearTimeout(timer);
  convert();
});
