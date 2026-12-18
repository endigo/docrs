const build = new URL(import.meta.url).search;

const [{ createEditor, connectScroll }, { preview }] = await Promise.all([
  import(`./editor.js${build}`),
  import(`./preview.js${build}`),
]);

const SAMPLES = {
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
};

const $ = (id) => document.getElementById(id);

const state = {
  format: "markdown",
  text: { ...SAMPLES },
  names: { markdown: "", html: "" },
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
}

for (const tab of document.querySelectorAll(".tab")) {
  tab.addEventListener("click", () => selectFormat(tab.dataset.format));
  tab.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    selectFormat(state.format === "markdown" ? "html" : "markdown", true);
  });
}

function updateName() {
  const name = state.names[state.format];
  const fallback = state.text[state.format] === SAMPLES[state.format] ? "A book from one sheet" : "Untitled";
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
  $("sample-label").textContent = text === SAMPLES[state.format] ? "Start blank" : "Load sample";
  const count = text.split("\n").length;
  $("stats").textContent = `${count} ${count === 1 ? "line" : "lines"} · ${text.length.toLocaleString()} characters`;
}

const editor = createEditor($("source"), text => {
  state.text[state.format] = text;
  updateStats();
  schedule();
});

const scrollSync = connectScroll(editor.view, $("sheet"), $("pages"));

$("sample").addEventListener("click", () => {
  const current = state.text[state.format];
  const sample = SAMPLES[state.format];
  if (current && current !== sample && !confirm("Replace your current text with the sample?")) return;
  state.names[state.format] = $("filename").value = "";
  editor.replace(current === sample ? "" : sample);
});

$("source-file").addEventListener("change", async (event) => {
  const [file] = event.target.files;
  if (!file) return;
  const format = /\.html?$/i.test(file.name) ? "html" : "markdown";
  const text = await file.text();
  event.target.value = "";
  state.names[format] = file.name.replace(/\.[^.]+$/, "");
  selectFormat(format);
  editor.replace(text);
});

async function setReference(bytes, name) {
  try {
    const { inspect } = await call("reference", { bytes });
    state.referenceName = name;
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
