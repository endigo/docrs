const $ = id => document.getElementById(id);
const build = new URL(import.meta.url).search;
const sheet = $("sheet");
const pages = $("pages");
const field = $("page-input");
let library, documentTask, revision = 0;
let entries = [];
let page = 1, zoom = 100, width = 0, lastScroll = 0;

function controls() {
  const count = entries.length;
  $("page-number").hidden = !count;
  if (document.activeElement !== field) field.value = page;
  field.max = count;
  $("page-count").textContent = count;
  $("previous").disabled = !count || page <= 1;
  $("next").disabled = !count || page >= count;
  $("zoom").textContent = zoom + "%";
  $("zoom-out").disabled = !count || zoom <= 50;
  $("zoom-in").disabled = !count || zoom >= 250;
  $("zoom").disabled = !count;
}

function goTo(number) {
  if (!entries.length) return;
  page = Math.max(1, Math.min(number, entries.length));
  sheet.scrollTop = entries[page - 1].box.offsetTop;
  lastScroll = sheet.scrollTop;
  controls();
}

sheet.addEventListener("scroll", () => {
  if (!entries.length || lastScroll === sheet.scrollTop) return;
  lastScroll = sheet.scrollTop;
  const bottom = lastScroll + sheet.clientHeight >= sheet.scrollHeight - 1;
  const anchor = lastScroll + Math.min(sheet.clientHeight / 2, entries[page - 1].box.offsetHeight * 0.8);
  let current = page;
  if (bottom) current = entries.length;
  else {
    while (current > 1 && entries[current - 1].box.offsetTop > anchor) current--;
    while (current < entries.length && entries[current].box.offsetTop <= anchor) current++;
  }
  if (current !== page) {
    page = current;
    controls();
  }
});

const nearby = new Set();
const observer = new IntersectionObserver(changes => {
  for (const { target, isIntersecting } of changes) {
    const entry = entries[target.dataset.index];
    if (entry?.box !== target) continue;
    if (isIntersecting) {
      nearby.add(entry);
      paint(entry);
    } else {
      nearby.delete(entry);
      release(entry);
    }
  }
}, { root: sheet, rootMargin: "600px 0px" });

function release(entry) {
  entry.task?.cancel();
  entry.task = null;
  entry.box.replaceChildren();
  entry.source.cleanup();
}

async function paint(entry) {
  const { source, box } = entry;
  entry.task?.cancel();
  const scale = width / source.getViewport({ scale: 1 }).width;
  const bounds = source.getViewport({ scale });
  const density = Math.min(Math.max(2, devicePixelRatio), 4096 / Math.max(width, bounds.height));
  const viewport = source.getViewport({ scale: scale * density });
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(viewport.width);
  canvas.height = Math.ceil(viewport.height);
  canvas.setAttribute("aria-label", `Page ${source.pageNumber} of ${entries.length}`);
  const task = entry.task = source.render({ canvas, viewport });
  try {
    await task.promise;
    if (entry.task === task) box.replaceChildren(canvas);
  } catch (error) {
    if (entry.task !== task) return;
    console.warn(error);
    box.textContent = "Page unavailable. Download the PDF to view it.";
  }
}

function resize() {
  controls();
  if (!entries.length) return;
  const available = sheet.clientWidth - 2 * parseFloat(getComputedStyle(sheet).paddingLeft);
  const next = Math.max(1, Math.min(800, available) * zoom / 100);
  if (width === next) return;
  const box = entries[page - 1].box;
  const offset = width ? (sheet.scrollTop - box.offsetTop) / width : 0;
  width = next;
  pages.style.width = width + "px";
  sheet.scrollTop = box.offsetTop + offset * width;
  lastScroll = sheet.scrollTop;
  nearby.forEach(paint);
}

function clear() {
  observer.disconnect();
  nearby.forEach(release);
  nearby.clear();
  entries = [];
  documentTask?.destroy();
  documentTask = null;
  controls();
}

export async function preview(bytes) {
  const id = ++revision;
  clear();
  if (!bytes) {
    pages.replaceChildren();
    page = 1;
    return;
  }
  try {
    library ??= import(`./pdf.min.mjs${build}`);
    const { getDocument, GlobalWorkerOptions } = await library;
    if (id !== revision) return;
    GlobalWorkerOptions.workerSrc = `./pdf.worker.min.mjs${build}`;
    documentTask = getDocument({ data: bytes });
    const pdf = await documentTask.promise;
    if (id !== revision) return;
    const loaded = await Promise.all(Array.from({ length: pdf.numPages }, async (_, index) => {
      const source = await pdf.getPage(index + 1);
      const bounds = source.getViewport({ scale: 1 });
      const box = document.createElement("div");
      box.className = "pdf-page";
      box.dataset.index = index;
      box.style.aspectRatio = `${bounds.width} / ${bounds.height}`;
      return { box, source };
    }));
    if (id !== revision) return;
    entries = loaded;
    page = Math.min(page, entries.length);
    pages.replaceChildren(...entries.map(entry => entry.box));
    resize();
    entries.forEach(entry => observer.observe(entry.box));
    return true;
  } catch (error) {
    if (id !== revision) return;
    clear();
    console.warn(error);
    pages.textContent = "Preview unavailable. Download the PDF to view it.";
  }
}

field.onfocus = () => field.select();
field.onblur = () => {
  const number = field.valueAsNumber;
  if (Number.isInteger(number) && number !== page) goTo(number);
  field.value = page;
};
field.onkeydown = event => {
  if (event.key === "Escape") field.value = page;
  if (event.key === "Enter" || event.key === "Escape") field.blur();
};
$("previous").onclick = () => goTo(page - 1);
$("next").onclick = () => goTo(page + 1);
$("zoom-out").onclick = () => { zoom -= 10; resize(); };
$("zoom-in").onclick = () => { zoom += 10; resize(); };
$("zoom").onclick = () => { zoom = 100; resize(); };
new ResizeObserver(resize).observe(sheet);
controls();
