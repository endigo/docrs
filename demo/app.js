const build = new URL(import.meta.url).search;

const SAMPLES = {
  markdown: `# Project brief

This document was written in Markdown and converted in your browser. Its styles, page size, headers and footers come from the reference document.

## What carries over

- Headings, **bold**, *italic* and \`inline code\`
- Numbered and bulleted lists
  1. nested items take the template's numbering
  2. and its indents
- Links, such as [the docrs repository](https://github.com/endigo/docrs)

## A table

| Item      | Quantity | Unit price |
|:----------|---------:|-----------:|
| Paper, A4 |       12 |       4.50 |
| Toner     |        2 |      38.00 |
| Binders   |       30 |       1.20 |

> A quotation takes the template's Block Text style.

Footnotes are numbered as Word numbers them.[^1]

[^1]: This one sits at the foot of its page.
`,
  html: `<h1>Project brief</h1>
<p>This document was written as editor HTML and converted in your browser. Its styles, page size, headers and footers come from the reference document.</p>
<h2>What carries over</h2>
<ul>
  <li>Headings, <strong>bold</strong>, <em>italic</em> and <code>inline code</code></li>
  <li><span style="color: #a3195b">Text colours</span> and <mark>highlights</mark></li>
  <li>Links, such as <a href="https://github.com/endigo/docrs">the docrs repository</a></li>
</ul>
<p style="text-align: center">A centred paragraph keeps its alignment.</p>
<h2>A table</h2>
<table>
  <tr><th>Item</th><th>Quantity</th><th>Unit price</th></tr>
  <tr><td>Paper, A4</td><td>12</td><td>4.50</td></tr>
  <tr><td>Toner</td><td>2</td><td>38.00</td></tr>
  <tr><td>Binders</td><td>30</td><td>1.20</td></tr>
</table>
<blockquote><p>A quotation takes the template's Block Text style.</p></blockquote>
`,
};

const $ = (id) => document.getElementById(id);

const state = {
  format: "markdown",
  text: { ...SAMPLES },
  referenceName: null,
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
  for (const id of ["preview-loading", "preview-fonts", "preview-error", "pdf-frame"]) {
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
      select.append(element("option", { value: "", textContent: uploaded.length ? "Missing: pick a font" : "Missing" }));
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
  const faces = state.faces.length === 1 ? "1 face" : `${state.faces.length} faces`;
  $("fonts-status").textContent =
    state.faces.length === 0 ? "No fonts yet." : `${faces} of ${families.join(", ")}.`;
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
  $("convert-status").textContent = "Converting.";
  try {
    const result = await call("convert", {
      format: state.format,
      source: state.text[state.format],
      toc: $("opt-toc").checked,
      pageNumbers: $("opt-pages").checked,
      pdf: true,
    });
    state.needed = result.needed;
    state.pdfReport = result.pdfReport;
    setDownload("docx", result.docx, "application/vnd.openxmlformats-officedocument.wordprocessingml.document");
    setDownload("pdf", result.pdf, "application/pdf");
    const time = `${Math.round(result.ms).toLocaleString("en")} ms`;
    if (result.pdf) {
      $("pdf-frame").src = `${state.urls.pdf}#toolbar=0&navpanes=0&view=FitH`;
      showPreview("pdf-frame");
      const pages = result.pdfReport.pages;
      $("convert-status").textContent = `Converted in ${time}. ${pages} ${pages === 1 ? "page" : "pages"}.`;
    } else if (!result.pdfError || result.pdfError.reason === "pdf_font_program_missing") {
      const families = loadedFamilies();
      renderMissing(
        result.pdfError?.details?.missing_fonts ??
          result.needed.filter((face) => !face.candidates.some((candidate) => families.has(lower(candidate)))),
      );
      showPreview("preview-fonts");
      $("convert-status").textContent = `Word document ready in ${time}. The PDF needs fonts.`;
    } else {
      showError("The PDF could not be drawn", `${result.pdfError.message} The .docx is ready to download.`);
      $("convert-status").textContent = `Word document ready in ${time}. No PDF.`;
    }
    renderReport(result.report, result.pdfReport, result.pdfError);
    renderNeeded();
  } catch (error) {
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

let timer;
function schedule(delay = 300) {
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
  for (const tab of document.querySelectorAll(".tab")) {
    const selected = tab.dataset.format === format;
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    if (selected && focus) tab.focus();
  }
  $("source").setAttribute("aria-labelledby", `tab-${format}`);
  $("source").value = state.text[format];
  schedule(0);
}

for (const tab of document.querySelectorAll(".tab")) {
  tab.addEventListener("click", () => selectFormat(tab.dataset.format));
  tab.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    selectFormat(state.format === "markdown" ? "html" : "markdown", true);
  });
}

$("source").addEventListener("input", () => {
  state.text[state.format] = $("source").value;
  schedule();
});

$("sample").addEventListener("click", () => {
  state.text[state.format] = SAMPLES[state.format];
  $("source").value = SAMPLES[state.format];
  schedule(0);
});

$("source-file").addEventListener("change", async (event) => {
  const [file] = event.target.files;
  if (!file) return;
  const format = /\.html?$/i.test(file.name) ? "html" : "markdown";
  state.text[format] = await file.text();
  event.target.value = "";
  selectFormat(format);
});

async function setReference(bytes, name) {
  try {
    const { inspect } = await call("reference", { bytes });
    state.referenceName = name;
    $("reference-status").textContent = name ? `Using ${name}.` : "Using the starter template.";
    $("reference-problems").replaceChildren(
      ...(inspect?.problems ?? []).map((problem) => element("li", { textContent: problem.message })),
    );
    $("reference-clear").hidden = name === null;
    schedule(0);
  } catch (error) {
    $("reference-status").textContent = `${name} was not used: ${error.message}`;
  }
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

$("source").value = state.text.markdown;
renderFontFiles();
renderImages();

call("hello").then(({ version }) => {
  $("version").textContent = version;
  state.ready = true;
  convert();
});
