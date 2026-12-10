import runtime from "./runtime.js";

const HIGH_WATER = 128 << 20;

const GLUE = [
  "fontBitmapBytes",
  "fontLimits",
  "freeFonts",
  "fromHtml",
  "fromJson",
  "fromMarkdown",
  "fromTiptap",
  "inspectReference",
  "markdownStyles",
  "referenceDocument",
  "registerFonts",
  "start",
  "toPdf",
  "usedFonts",
  "version",
];

const { guarded, onInstance, instanceOf, wasm } = runtime(GLUE, { highWater: (used) => HIGH_WATER + (used.fontBytes ?? 0) });

function fontless(name, ...at) {
  const inner = guarded(name);
  const call = (...args) => {
    const fonts = at.map((i) => args[i]?.fonts).find((fonts) => fonts !== undefined && fonts !== null);
    if (fonts !== undefined) throw invalid("invalid_options", `${name} takes no fonts`);
    return inner(...args);
  };
  Object.defineProperty(call, "name", { value: name });
  return call;
}

function docrsError(message, fields) {
  return Object.assign(new Error(message), { refusal: false, limit: null, details: null, ...fields });
}

const invalid = (reason, message) => docrsError(message, { code: "invalid_argument", reason });

const tooLarge = (limit, allowed, observed) =>
  docrsError(`resource budget ${limit} exceeded: allowed ${allowed}, observed at least ${observed}`, {
    code: "resource_limit",
    reason: limit,
    limit: { limit, allowed, observed },
  });

const profiles = new Map();
function fontLimits(name, bitmapBytes) {
  if (name !== undefined && name !== null && typeof name !== "string") {
    throw invalid("invalid_options", 'limits must be "default" or "serverless"');
  }
  const key = name ?? "default";
  if (!profiles.has(key)) profiles.set(key, onInstance((used) => used.glue.fontLimits(key)));
  const limits = profiles.get(key);
  if (bitmapBytes === undefined) return limits;
  if (!(Number.isSafeInteger(bitmapBytes) && bitmapBytes >= 1 && bitmapBytes <= limits.maxBitmapBytes)) {
    throw invalid("invalid_options", `bitmapBytes must be a whole number of bytes from 1 to ${limits.maxBitmapBytes}`);
  }
  return { ...limits, bitmapBytes };
}

function checkSet(sizes, limits) {
  if (sizes.faces > limits.faces) throw tooLarge("max_font_faces", limits.faces, sizes.faces);
  if (sizes.largest > limits.fileBytes) throw tooLarge("max_font_file_bytes", limits.fileBytes, sizes.largest);
  if (sizes.collection > limits.collectionBytes) throw tooLarge("max_font_collection_bytes", limits.collectionBytes, sizes.collection);
  if (sizes.bytes > limits.setBytes) throw tooLarge("max_font_set_bytes", limits.setBytes, sizes.bytes);
}

const isCollection = (head) => head[0] === 0x74 && head[1] === 0x74 && head[2] === 0x63 && head[3] === 0x66;

const bitmapTableBytes = (file, whole) => onInstance((used) => used.glue.fontBitmapBytes(file, whole));

const measured = (files) =>
  files.map((file) => ({ bytes: file.byteLength, collection: isCollection(file), bitmap: bitmapTableBytes(file, true) }));

function sizesOf(files, bitmapAllowance) {
  const sizes = { faces: files.length, largest: 0, collection: 0, bytes: 0, all: 0 };
  let left = bitmapAllowance;
  for (const file of files) {
    const exempt = file.bitmap <= left ? file.bitmap : 0;
    left -= exempt;
    const held = Math.max(0, file.bytes - exempt);
    const kind = file.collection ? "collection" : "largest";
    sizes[kind] = Math.max(sizes[kind], held);
    sizes.bytes += held;
    sizes.all += file.bytes;
  }
  return sizes;
}

const alive = { sets: 0, bytes: 0 };

function release(tally) {
  if (tally.released) return;
  tally.released = true;
  alive.sets -= 1;
  alive.bytes -= tally.bytes;
}

function checkHandles(limits) {
  if (alive.sets >= limits.sets) throw tooLarge("max_font_sets", limits.sets, alive.sets + 1);
}

const handles = new WeakMap();

const idsOf = (used) => (used.fontIds ??= new WeakMap());

function register(used, files, options) {
  const registered = used.glue.registerFonts(files, options);
  const bytes = files.reduce((sum, file) => sum + file.byteLength, 0);
  (used.fontSets ??= new Map()).set(registered.id, bytes);
  used.fontBytes = (used.fontBytes ?? 0) + bytes;
  return registered;
}

function unregister(used, id) {
  used.glue.freeFonts(id);
  used.fontBytes -= used.fontSets?.get(id) ?? 0;
  used.fontSets?.delete(id);
}

const collected = new FinalizationRegistry(({ ledger, tally }) => {
  release(tally);
  const holding = instanceOf(ledger.generation);
  if (holding !== null) unregister(holding, ledger.id);
});

class FontSet {
  constructor(files, options, faces, measures, used, id) {
    this.faces = Object.freeze(faces.map(Object.freeze));
    const bytes = files.reduce((sum, file) => sum + file.byteLength, 0);
    const tally = { bytes, released: false };
    const state = { files, options, measures, faces: faces.length, ledger: { generation: used.generation, id }, tally };
    alive.sets += 1;
    alive.bytes += bytes;
    handles.set(this, state);
    idsOf(used).set(this, id);
    collected.register(this, { ledger: state.ledger, tally }, state);
    Object.freeze(this);
  }

  free() {
    const state = handles.get(this);
    if (state === undefined || state.files === null) return;
    state.files = null;
    collected.unregister(state);
    release(state.tally);
    const holding = instanceOf(state.ledger.generation);
    if (holding !== null) {
      idsOf(holding).delete(this);
      onInstance((used) => unregister(used, state.ledger.id));
    }
  }
}

function fontsIn(used, fonts, profile) {
  const state = handles.get(fonts);
  if (state === undefined) {
    throw invalid("invalid_options", "fonts must be a font set from loadFonts or loadFontManifest");
  }
  if (state.files === null) {
    throw invalid("pdf_font_handle_disposed", "fonts: this font set was freed");
  }
  if (profile === undefined || typeof profile === "string") {
    const limits = fontLimits(profile, state.options?.bitmapBytes);
    checkSet({ ...sizesOf(state.measures, limits.bitmapBytes), faces: state.faces }, limits);
  }
  let id = idsOf(used).get(fonts);
  if (id === undefined) {
    id = register(used, state.files, state.options).id;
    idsOf(used).set(fonts, id);
    Object.assign(state.ledger, { generation: used.generation, id });
  }
  return id;
}

function converting(name) {
  const call = (source, options, ...rest) =>
    onInstance((used) => {
      const fonts = options?.fonts;
      if (fonts === undefined || fonts === null) return used.glue[name](source, options, ...rest);
      return used.glue[name](source, { ...options, fonts: fontsIn(used, fonts, options.limits ?? undefined) }, ...rest);
    });
  Object.defineProperty(call, "name", { value: name });
  return call;
}

function fontSet(files, options, { owned = false, accept } = {}) {
  const kept = options === undefined || options === null ? undefined : { ...options };
  const aliases = kept?.aliases;
  if (aliases !== undefined && aliases !== null) {
    if (Object.prototype.toString.call(aliases) !== "[object Object]") {
      throw invalid("invalid_options", "aliases must be an object of family names");
    }
    kept.aliases = { ...aliases };
  }
  const limits = fontLimits(kept?.limits, kept?.bitmapBytes);
  const measures = measured(files);
  const sizes = sizesOf(measures, limits.bitmapBytes);
  checkSet(sizes, limits);
  checkHandles(limits);
  const room = limits.sets * (limits.setBytes + limits.bitmapBytes);
  if (alive.bytes + sizes.all > room) throw tooLarge("max_font_live_bytes", room, alive.bytes + sizes.all);
  const copies = owned ? files : files.map((file) => new Uint8Array(file));
  return onInstance((used) => {
    const { id, faces, perFile } = register(used, copies, kept);
    try {
      accept?.(faces, perFile);
    } catch (error) {
      unregister(used, id);
      throw error;
    }
    return new FontSet(copies, kept, faces, measures, used, id);
  });
}

function loadFonts(files, options) {
  if (!Array.isArray(files) || !files.every((file) => file instanceof Uint8Array)) {
    throw invalid("invalid_argument", "files must be an array of Uint8Array");
  }
  return fontSet(files, options);
}

const caches = new WeakMap();

class FontCache {
  constructor(maxBytes) {
    caches.set(this, { files: new Map(), bytes: 0, maxBytes });
    Object.freeze(this);
  }
}

function createFontCache(options) {
  const maxBytes = options?.maxBytes ?? 64 << 20;
  if (!(Number.isSafeInteger(maxBytes) && maxBytes >= 0)) throw invalid("invalid_options", "maxBytes must be a whole number of bytes");
  return new FontCache(maxBytes);
}

function remember(cache, id, bytes) {
  if (cache.files.has(id) || bytes.byteLength > cache.maxBytes) return;
  cache.files.set(id, bytes);
  cache.bytes += bytes.byteLength;
  for (const [old, oldBytes] of cache.files) {
    if (cache.bytes <= cache.maxBytes) break;
    cache.files.delete(old);
    cache.bytes -= oldBytes.byteLength;
  }
}

function recall(cache, id) {
  const bytes = cache?.files.get(id);
  if (bytes !== undefined) {
    cache.files.delete(id);
    cache.files.set(id, bytes);
  }
  return bytes;
}

const named = (entry, error) =>
  Object.assign(error, {
    message: `font ${JSON.stringify(entry.id)} (${entry.family}, ${entry.style}): ${error.message}`,
    id: entry.id,
    family: entry.family,
    style: entry.style,
  });

const MANIFEST_OPTIONS = ["fetch", "signal", "timeoutMs", "maxBytes", "limits", "bitmapBytes", "aliases", "cache"];
const MAX_TIMEOUT_MS = 2 ** 31 - 1;

function entryOf(entry, at) {
  const where = `entries[${at}]`;
  if (entry === null || typeof entry !== "object") throw invalid("invalid_options", `${where} must be an object`);
  const { id, family, bold, italic, url, data } = entry;
  if (typeof id !== "string" || id === "") throw invalid("invalid_options", `${where}.id must be a non-empty string`);
  if (typeof family !== "string" || family === "") throw invalid("invalid_options", `${where}.family must be a non-empty string`);
  if ((url === undefined) === (data === undefined)) throw invalid("invalid_options", `${where} needs exactly one of url and data`);
  if (data !== undefined && !(data instanceof Uint8Array)) throw invalid("invalid_options", `${where}.data must be a Uint8Array`);
  const style = bold && italic ? "bold italic" : bold ? "bold" : italic ? "italic" : "regular";
  const read = { id, family, bold: Boolean(bold), italic: Boolean(italic), style, data, url: undefined };
  if (url !== undefined) {
    if (typeof url !== "string") throw named(read, invalid("font_url_invalid", "url must be a string"));
    let parsed;
    try {
      parsed = new URL(url);
    } catch {
      throw named(read, invalid("font_url_invalid", "url is not a URL"));
    }
    if (parsed.protocol !== "https:") throw named(read, invalid("font_url_not_https", "fonts are fetched over https only"));
    parsed.hash = "";
    read.url = parsed.href;
  }
  return read;
}

const DIRECTORY_BYTES = 1 << 20;

function checkFile(cap, head, size, bitmap) {
  const held = Math.max(0, size - Math.min(bitmap ?? cap.bitmap, cap.bitmap));
  const [limit, allowed] = isCollection(head) ? ["max_font_collection_bytes", cap.collection] : ["max_font_file_bytes", cap.file];
  if (held > allowed) throw tooLarge(limit, allowed, held);
  if (size > cap.most) throw tooLarge(limit, cap.most, size);
}

const setMost = (cap) => Math.min(cap.most, cap.set + cap.bitmap);

function checkSpent(cap, spent) {
  if (spent.held > cap.set) throw tooLarge("max_font_set_bytes", cap.set, spent.held);
  if (spent.bytes > setMost(cap)) throw tooLarge("max_font_set_bytes", setMost(cap), spent.bytes);
}

const roomFor = (cap, spent) => setMost(cap) - spent.bytes - spent.reserved;

function joined(chunks, size) {
  if (chunks.length === 1) return chunks[0];
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.byteLength;
  }
  return bytes;
}

function growing(most) {
  let buffer = new Uint8Array(0);
  let size = 0;
  return (part) => {
    if (size === 0) buffer = part;
    else {
      if (size + part.byteLength > buffer.byteLength) {
        const grown = new Uint8Array(Math.min(most, Math.max(2 * buffer.byteLength, size + part.byteLength)));
        grown.set(buffer.subarray(0, size));
        buffer = grown;
      }
      buffer.set(part, size);
    }
    size += part.byteLength;
    return buffer.subarray(0, size);
  };
}

function received() {
  let whole = null;
  const chunks = [];
  let size = 0;
  return {
    reserve(length) {
      whole = new Uint8Array(length);
      whole.set(joined(chunks.splice(0), size));
    },
    add(chunk) {
      if (whole !== null && size + chunk.byteLength > whole.byteLength) {
        chunks.push(whole.subarray(0, size));
        whole = null;
      }
      if (whole === null) chunks.push(chunk);
      else whole.set(chunk, size);
      size += chunk.byteLength;
    },
    bytes: () => (whole === null ? joined(chunks, size) : size === whole.byteLength ? whole : whole.slice(0, size)),
  };
}

async function readCapped(response, cap, spent) {
  const declared = Number(response.headers?.get?.("content-length"));
  if (declared > cap.most) throw tooLarge("max_font_file_bytes", cap.most, declared);
  if (declared > Math.max(cap.file, cap.collection) + cap.bitmap) throw tooLarge("max_font_file_bytes", cap.file, declared);
  const streamed = Boolean(response.body?.getReader);
  const expected = streamed && Number.isSafeInteger(declared) ? declared : 0;
  const file = received();
  const grow = growing(DIRECTORY_BYTES);
  let size = 0;
  let prefix = new Uint8Array(0);
  let bitmap;
  let held = 0;
  let reserved = 0;
  let decided = false;
  const take = (chunk) => {
    size += chunk.byteLength;
    if (bitmap === undefined) {
      prefix = grow(chunk.subarray(0, DIRECTORY_BYTES - prefix.byteLength));
      bitmap = bitmapTableBytes(prefix, false) ?? (prefix.byteLength >= DIRECTORY_BYTES ? 0 : undefined);
    }
    const length = Number.isFinite(declared) ? Math.max(size, declared) : size;
    if (prefix.byteLength >= 4) checkFile(cap, prefix, length, bitmap);
    const now = Math.max(0, size - Math.min(bitmap ?? cap.bitmap, cap.bitmap));
    const used = Math.min(reserved, chunk.byteLength);
    reserved -= used;
    spent.reserved -= used;
    spent.bytes += chunk.byteLength;
    spent.held += now - held;
    held = now;
    checkSpent(cap, spent);
    file.add(chunk);
    if (!decided && prefix.byteLength >= 4) {
      decided = true;
      if (expected > size && expected - size <= roomFor(cap, spent)) {
        reserved = expected - size;
        spent.reserved += reserved;
        file.reserve(expected);
      }
    }
  };
  try {
    if (streamed) {
      const reader = response.body.getReader();
      try {
        for (let read = await reader.read(); !read.done; read = await reader.read()) take(read.value);
      } finally {
        reader.cancel().catch(() => {});
      }
    } else {
      take(new Uint8Array(await response.arrayBuffer()));
    }
    return file.bytes();
  } finally {
    spent.reserved -= reserved;
  }
}

function abortable(promise, signal) {
  promise.catch(() => {});
  if (signal.aborted) return Promise.reject(signal.reason);
  return new Promise((resolve, reject) => {
    const abort = () => reject(signal.reason);
    signal.addEventListener("abort", abort, { once: true });
    promise.then(resolve, reject).finally(() => signal.removeEventListener("abort", abort));
  });
}

const fetchFailed = (message, cause) => docrsError(message, { code: "io", reason: "font_fetch_failed", cause });

async function fetchFont(entry, fetching, signal, cap, spent) {
  let response;
  try {
    response = await abortable(Promise.resolve().then(() => fetching(entry.url, { signal, redirect: "error" })), signal);
    if (response.redirected || (response.url && response.url !== entry.url)) {
      throw invalid("font_url_redirected", "fonts are not fetched through redirects");
    }
    if (!response.ok) throw fetchFailed(`fetch failed with HTTP ${response.status}`);
    return await abortable(readCapped(response, cap, spent), signal);
  } catch (error) {
    response?.body?.cancel?.()?.catch(() => {});
    if (signal.aborted) throw signal.reason;
    throw error?.refusal === undefined ? fetchFailed(`fetch failed: ${error?.message ?? error}`, error) : error;
  }
}

const timedOut = (timeoutMs) =>
  docrsError(`fetching fonts took longer than ${timeoutMs} ms`, { code: "io", reason: "font_fetch_timeout" });

async function filesOf(entries, { fetching, signal, timeoutMs, cap, cache }) {
  const controller = new AbortController();
  const timeout = timedOut(timeoutMs);
  const timer = setTimeout(() => controller.abort(timeout), timeoutMs);
  const forward = () => controller.abort(signal.reason);
  if (signal?.aborted) forward();
  signal?.addEventListener("abort", forward, { once: true });
  const spent = { bytes: 0, held: 0, reserved: 0 };
  const one = async (entry) => {
    const known = entry.data ?? recall(cache, entry.id);
    if (known === undefined) return fetchFont(entry, fetching, controller.signal, cap, spent);
    const bitmap = bitmapTableBytes(known, true);
    checkFile(cap, known, known.byteLength, bitmap);
    spent.bytes += known.byteLength;
    spent.held += Math.max(0, known.byteLength - Math.min(bitmap, cap.bitmap));
    checkSpent(cap, spent);
    return entry.data === undefined ? known : new Uint8Array(known);
  };
  try {
    return await Promise.all(
      entries.map((entry) =>
        one(entry).catch((error) => {
          if (controller.signal.aborted && error === controller.signal.reason) {
            if (error !== timeout) throw error;
            error = timedOut(timeoutMs);
          } else if (!(error instanceof Error)) {
            error = docrsError(String(error), { code: "io", reason: "font_fetch_failed" });
          }
          const failure = named(entry, error);
          controller.abort(failure);
          throw failure;
        }),
      ),
    );
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", forward);
  }
}

function checkFaces(entries, faces, perFile) {
  let at = 0;
  entries.forEach((entry, file) => {
    const own = faces.slice(at, (at += perFile[file]));
    const fits = (face) =>
      face.family.toLowerCase() === entry.family.toLowerCase() &&
      face.italic === entry.italic &&
      (face.variable || face.bold === entry.bold);
    if (!own.some(fits)) {
      const held = own.map((face) => `${face.family}${face.bold ? " bold" : ""}${face.italic ? " italic" : ""}`).join(", ");
      throw named(entry, invalid("font_face_mismatch", `the file holds ${held}`));
    }
  });
}

async function loadFontManifest(entries, options = {}) {
  if (!Array.isArray(entries)) throw invalid("invalid_options", "entries must be an array");
  for (const key of Object.keys(options ?? {})) {
    if (!MANIFEST_OPTIONS.includes(key)) throw invalid("invalid_options", `unknown option ${JSON.stringify(key)}`);
  }
  const { fetch: fetching = globalThis.fetch, signal, timeoutMs = 30_000, maxBytes, limits, bitmapBytes, aliases, cache } = options ?? {};
  const read = entries.map(entryOf);
  if (!(Number.isFinite(timeoutMs) && timeoutMs > 0 && timeoutMs <= MAX_TIMEOUT_MS)) {
    throw invalid("invalid_options", `timeoutMs must be a number of milliseconds from 1 to ${MAX_TIMEOUT_MS}`);
  }
  if (maxBytes !== undefined && !(Number.isSafeInteger(maxBytes) && maxBytes >= 0)) {
    throw invalid("invalid_options", "maxBytes must be a whole number of bytes");
  }
  const store = cache === undefined || cache === null ? undefined : caches.get(cache);
  if (cache != null && store === undefined) throw invalid("invalid_options", "cache must come from createFontCache");
  const budget = fontLimits(limits, bitmapBytes);
  const most = (bytes) => Math.min(bytes, maxBytes ?? Infinity);
  const cap = {
    file: most(budget.fileBytes),
    collection: most(budget.collectionBytes),
    set: most(budget.setBytes),
    bitmap: budget.bitmapBytes,
    most: maxBytes ?? Infinity,
  };
  const wanted = [];
  const ids = new Set();
  for (const entry of read) {
    if (!ids.has(entry.id)) wanted.push(entry);
    ids.add(entry.id);
  }
  checkSet({ faces: wanted.length, largest: 0, collection: 0, bytes: 0 }, budget);
  checkHandles(budget);
  const files = await filesOf(wanted, { fetching, signal, timeoutMs, cap, cache: store });
  let fonts;
  try {
    fonts = fontSet(files, { limits, bitmapBytes, aliases }, { owned: true, accept: (faces, perFile) => checkFaces(wanted, faces, perFile) });
  } catch (error) {
    throw Number.isInteger(error.file) ? named(wanted[error.file], error) : error;
  }
  if (store !== undefined) {
    wanted.forEach((entry, at) => {
      if (entry.url !== undefined) remember(store, entry.id, files[at]);
    });
  }
  return fonts;
}

export { createFontCache, loadFontManifest, loadFonts };
export const fromHtml = converting("fromHtml");
export const fromJson = converting("fromJson");
export const fromMarkdown = converting("fromMarkdown");
export const fromTiptap = converting("fromTiptap");
export const inspectReference = fontless("inspectReference", 1);
export const markdownStyles = fontless("markdownStyles", 2);
export const referenceDocument = guarded("referenceDocument");
export const start = guarded("start");
export const toPdf = converting("toPdf");
export const usedFonts = fontless("usedFonts", 0, 1);
export const version = guarded("version");

export default {
  createFontCache,
  fromHtml,
  fromJson,
  fromMarkdown,
  fromTiptap,
  inspectReference,
  loadFontManifest,
  loadFonts,
  markdownStyles,
  referenceDocument,
  start,
  toPdf,
  usedFonts,
  version,
};

Object.defineProperty(version, Symbol.for("docrs.wasm"), { get: wasm });
