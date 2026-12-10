import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import timers from "node:timers/promises";

import {
  EDITOR_HTML, OVER_BUDGET, collect, compile, documentXml, isZip, load, readBytes, require, root,
  trappingFor, wasmOf,
} from "./test-support.mjs";

const packaged = load("pkg-pdf");
const { lib } = packaged;
const trapping = trappingFor(lib);
const trapInside = () => lib.fromHtml("<p>x</p>", trapping);

test("inspectReference and markdownStyles refuse pdf and docx", () => {
  const refused = (err) => err.reason === "invalid_options" && /takes no pdf or docx/.test(err.message);
  assert.throws(() => lib.inspectReference(lib.fromMarkdown("x").docx, { pdf: true }), refused);
  assert.throws(() => lib.markdownStyles(undefined, undefined, { docx: false }), refused);
});

const fontFile = (path) => readBytes(join(root, "tests", "fixtures", "fonts", path));
const INTER = fontFile("inter/Inter[opsz,wght].ttf");
const SERIF = fontFile("liberation/LiberationSerif-Regular.ttf");
const INTER_REFERENCE = readBytes(join(root, "tests", "fixtures", "pdf", "references", "inter.docx"));
const WIDE =
  Array.from({ length: 8 }, (_, i) => `# Section ${i + 1}\n\n`).join(
    "Inter sets wider than the substitute Word uses when the font is missing, so each of these paragraphs wraps onto more lines and the later headings move to later pages.\n\n".repeat(6),
  ) + "End.\n";
const contents = (fonts, options = {}) => {
  const { docx, report } = lib.fromMarkdown(WIDE, { reference: INTER_REFERENCE, toc: true, fonts, ...options });
  const numbers = documentXml(docx)
    .split(" PAGEREF ")
    .slice(1)
    .map((rest) => rest.slice(rest.indexOf("<w:t>") + 5, rest.indexOf("</w:t>", rest.indexOf("<w:t>"))));
  return { numbers, missing: report.toc.missing_fonts };
};
const disposed = (err) => err.code === "invalid_argument" && err.reason === "pdf_font_handle_disposed";
const limited = (limit) => (err) => err.code === "resource_limit" && err.limit.limit === limit;

test("a supplied font measures the contents numbers", () => {
  const fonts = lib.loadFonts([INTER, SERIF]);
  assert.deepEqual(
    fonts.faces.map((face) => [face.family, face.variable]),
    [["Inter", true], ["Liberation Serif", false]],
  );
  assert.ok(Object.isFrozen(fonts) && Object.isFrozen(fonts.faces));
  const without = contents(undefined);
  const withInter = contents(fonts);
  assert.deepEqual(without.missing, ["Inter"]);
  assert.deepEqual(withInter.missing, []);
  assert.equal(without.numbers.length, 8);
  assert.notDeepEqual(withInter.numbers, without.numbers);
  const html = lib.fromHtml("<h1>A</h1><p>x</p>", { reference: INTER_REFERENCE, toc: true, fonts }).report.toc;
  const json = lib.fromJson('{"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"A"}]}]}', {
    reference: INTER_REFERENCE,
    toc: true,
    fonts,
  }).report.toc;
  const tiptap = lib.fromTiptap('{"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"A"}]}]}', {
    reference: INTER_REFERENCE,
    toc: true,
    fonts,
  }).report.toc;
  for (const toc of [html, json, tiptap]) assert.deepEqual(toc.missing_fonts, []);
  assert.deepEqual(lib.fromMarkdown("# A\n", { toc: true }).report.toc.missing_fonts, []);
  fonts.free();
});

test("one bad file refuses the whole set and is named", () => {
  assert.throws(
    () => lib.loadFonts([INTER, new Uint8Array([1, 2, 3, 4])]),
    (err) => err.code === "invalid_argument" && err.reason === "font_format_unsupported" && err.file === 1 && /^fonts\[1\]: /.test(err.message),
  );
  assert.throws(() => lib.loadFonts(INTER), (err) => err.code === "invalid_argument");
  assert.throws(() => lib.loadFonts([INTER], { limits: "huge" }), (err) => err.code === "invalid_argument");
  assert.throws(() => lib.loadFonts([INTER], { nonsense: 1 }), (err) => err.reason === "invalid_options");
  assert.throws(
    () => lib.fromMarkdown("x", { fonts: { faces: [], free() {} } }),
    (err) => err.code === "invalid_argument" && err.reason === "invalid_options",
  );
  for (const aliases of ["Inter", ["Inter"], new Map([["Brand", "Inter"]])]) {
    assert.throws(() => lib.loadFonts([SERIF], { aliases }), (err) => err.reason === "invalid_options");
  }
  const fonts = lib.loadFonts([SERIF]);
  assert.throws(() => lib.inspectReference(INTER_REFERENCE, { fonts }), (err) => /inspectReference takes no fonts/.test(err.message));
  assert.throws(() => lib.markdownStyles(undefined, undefined, { fonts }), (err) => /markdownStyles takes no fonts/.test(err.message));
  fonts.free();
});

test("a font set survives the instance being replaced", () => {
  const fonts = lib.loadFonts([INTER]);
  const before = contents(fonts);
  const instance = wasmOf(lib);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.notEqual(wasmOf(lib), instance);
  assert.deepEqual(contents(fonts), before);
  assert.deepEqual(before.missing, []);
  fonts.free();
});

test("a font set keeps its own copy of the files", () => {
  const file = Buffer.from(SERIF);
  const fonts = lib.loadFonts([file]);
  file.fill(0);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts }).docx), "registered again from its own copy");
  fonts.free();
});

test("a live font set keeps no replaced instance reachable", async () => {
  const fonts = lib.loadFonts([SERIF]);
  const replaced = new WeakRef(wasmOf(lib).memory);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts }).docx));
  await timers.setImmediate();
  collect();
  await timers.setImmediate();
  collect();
  assert.equal(replaced.deref(), undefined);
  fonts.free();
});

test("two tenants' font sets never mix", () => {
  const inter = lib.loadFonts([INTER]);
  const serif = lib.loadFonts([SERIF]);
  for (let round = 0; round < 3; round++) {
    assert.deepEqual(contents(serif).missing, ["Inter"]);
    assert.deepEqual(contents(inter).missing, []);
    assert.deepEqual(contents(serif).missing, ["Inter"]);
    if (round === 1) assert.throws(trapInside, WebAssembly.RuntimeError);
  }
  inter.free();
  assert.throws(() => contents(inter), disposed);
  assert.deepEqual(contents(serif).missing, ["Inter"]);
  serif.free();
});

test("a freed font set throws pdf_font_handle_disposed, after a reset too", () => {
  const fonts = lib.loadFonts([SERIF]);
  fonts.free();
  fonts.free();
  assert.throws(() => contents(fonts), disposed);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.throws(() => lib.fromHtml("<p>x</p>", { fonts }), disposed);
  assert.equal(fonts.faces[0].family, "Liberation Serif");
});

test("a set loaded under default budgets is checked against each call's", () => {
  assert.throws(trapInside, WebAssembly.RuntimeError);
  const many = lib.loadFonts(Array(25).fill(SERIF));
  assert.equal(many.faces.length, 25);
  assert.ok(isZip(lib.fromMarkdown("x", { fonts: many }).docx));
  assert.throws(() => lib.fromMarkdown("x", { fonts: many, limits: "serverless" }), limited("max_font_faces"));
  assert.throws(() => lib.loadFonts(Array(25).fill(SERIF), { limits: "serverless" }), limited("max_font_faces"));
  assert.throws(() => lib.loadFonts([new Uint8Array((8 << 20) + 1)], { limits: "serverless" }), limited("max_font_file_bytes"));
  assert.throws(
    () => lib.loadFonts([new Uint8Array(6 << 20), new Uint8Array(6 << 20), new Uint8Array(6 << 20)], { limits: "serverless" }),
    limited("max_font_set_bytes"),
  );
  many.free();
  const sets = Array.from({ length: 8 }, () => lib.loadFonts([SERIF], { limits: "serverless" }));
  assert.throws(() => lib.loadFonts([SERIF], { limits: "serverless" }), limited("max_font_sets"));
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.throws(() => lib.loadFonts([SERIF], { limits: "serverless" }), limited("max_font_sets"));
  for (const set of sets) assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts: set, limits: "serverless" }).docx));
  sets.pop().free();
  sets.push(lib.loadFonts([SERIF], { limits: "serverless" }));
  assert.throws(trapInside, WebAssembly.RuntimeError);
  for (const set of sets) assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts: set, limits: "serverless" }).docx));
  const more = Array.from({ length: 12 }, () => lib.loadFonts([SERIF]));
  assert.throws(trapInside, WebAssembly.RuntimeError);
  for (const set of [...sets, ...more]) assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts: set }).docx));
  for (const set of [...sets, ...more]) set.free();
  assert.throws(() => lib.loadFonts([SERIF], { limits: 1 }), (err) => err.reason === "invalid_options");
});

const blackPng = (side) => {
  const { deflateSync, crc32 } = require("node:zlib");
  const chunk = (type, data) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "latin1");
    data.copy(out, 8);
    out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(side, 0);
  header.writeUInt32BE(side, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const rows = Buffer.alloc(side * (side * 3 + 1));
  const png = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows, { level: 0 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  return new Uint8Array(png);
};

test("a large call is followed by a fresh instance, and alternating tenants keep memory flat", () => {
  const inter = lib.loadFonts([INTER]);
  const serif = lib.loadFonts([SERIF]);
  const picture = blackPng(1500);
  const images = Object.fromEntries(Array.from({ length: 24 }, (_, i) => [`p${i}.png`, picture]));
  const large = Object.keys(images).map((name) => `![](${name})\n\n`).join("");
  const instance = wasmOf(lib);
  assert.equal(lib.fromMarkdown(large, { images, fonts: inter }).report.counts.images, 24);
  assert.notEqual(wasmOf(lib), instance, "the instance past the high-water mark was replaced");
  assert.ok(wasmOf(lib).memory.buffer.byteLength < 32 << 20);
  const failing = { images, strict: true };
  const before = wasmOf(lib);
  assert.throws(() => lib.fromMarkdown(`${large}![x](missing.png)\n`, failing), (err) => err.refusal === true);
  assert.notEqual(wasmOf(lib), before, "a refusal past the high-water mark replaces the instance too");
  const small = (i) => {
    const fonts = i % 2 ? inter : serif;
    if (i % 100 !== 99) return lib.fromHtml(`<p>Call ${i}</p>`, { fonts });
    const { report } = lib.fromMarkdown(WIDE, { reference: INTER_REFERENCE, toc: true, fonts });
    assert.deepEqual(report.toc.missing_fonts, [], `call ${i}`);
  };
  for (let i = 0; i < 100; i++) small(i);
  const settled = { wasm: wasmOf(lib).memory.buffer.byteLength, rss: process.memoryUsage().rss };
  for (let i = 100; i < 1000; i++) small(i);
  assert.equal(wasmOf(lib).memory.buffer.byteLength, settled.wasm);
  assert.ok(process.memoryUsage().rss - settled.rss < 64 << 20, "resident memory grew over 1,000 calls");
  inter.free();
  serif.free();
});

const server = (files, { delay = 0, headers = {} } = {}) => {
  const asked = [];
  const fetch = async (url, { signal }) => {
    asked.push(url);
    if (delay) await timers.setTimeout(delay, undefined, { signal });
    if (!(url in files)) return new Response("missing", { status: 404 });
    return new Response(files[url], { headers });
  };
  return { fetch, asked };
};
const entry = (id, url, extra = {}) => ({ id, family: "Inter", url, ...extra });

test("a font manifest fetches over https only and names the entry in errors", async () => {
  const { fetch, asked } = server({ "https://fonts.example/inter.ttf": INTER, "https://fonts.example/serif.ttf": SERIF });
  const fonts = await lib.loadFontManifest(
    [entry("m1-inter", "https://fonts.example/inter.ttf"), { id: "m1-serif", family: "Liberation Serif", data: SERIF }],
    { fetch },
  );
  assert.deepEqual(asked, ["https://fonts.example/inter.ttf"]);
  assert.deepEqual(contents(fonts).missing, []);
  fonts.free();
  for (const url of ["http://fonts.example/inter.ttf", "file:///etc/passwd", "data:font/ttf;base64,AA=="]) {
    await assert.rejects(
      lib.loadFontManifest([entry("m1-plain", url, { bold: true })], { fetch }),
      (err) => err.reason === "font_url_not_https" && err.id === "m1-plain" && err.family === "Inter" && err.style === "bold",
    );
  }
  await assert.rejects(lib.loadFontManifest([entry("m1-bad", "not a url")], { fetch }), (err) => err.reason === "font_url_invalid");
  let reads = 0;
  const shifty = { toString: () => (reads++ ? "http://internal.example/a.ttf" : "https://fonts.example/inter.ttf") };
  await assert.rejects(lib.loadFontManifest([entry("m1-object", shifty)], { fetch }), (err) => err.reason === "font_url_invalid" && err.id === "m1-object");
  assert.equal(reads, 0);
  assert.equal(asked.length, 1);
  const inits = [];
  const redirecting = (to, flag) => async (url, init) => {
    inits.push(init);
    const response = new Response(INTER);
    Object.defineProperty(response, "url", { value: to });
    if (flag) Object.defineProperty(response, "redirected", { value: true });
    return response;
  };
  for (const fetch of [
    redirecting("http://fonts.example/inter.ttf"),
    redirecting("https://169.254.169.254/latest"),
    redirecting("", true),
  ]) {
    await assert.rejects(
      lib.loadFontManifest([entry("m1-redirect", "https://fonts.example/inter.ttf")], { fetch }),
      (err) => err.reason === "font_url_redirected" && err.id === "m1-redirect",
    );
  }
  assert.ok(inits.every((init) => init.redirect === "error"));
  const asks = [];
  const plain = async (url) => {
    asks.push(url);
    return Object.defineProperty(new Response(INTER), "url", { value: "https://fonts.example/inter.ttf" });
  };
  const versioned = await lib.loadFontManifest([entry("m1-fragment", "https://fonts.example/inter.ttf#v2")], { fetch: plain });
  assert.deepEqual(asks, ["https://fonts.example/inter.ttf"]);
  versioned.free();
  await assert.rejects(
    lib.loadFontManifest([entry("m1-404", "https://fonts.example/none.ttf", { italic: true })], { fetch }),
    (err) => err.code === "io" && err.reason === "font_fetch_failed" && /"m1-404" \(Inter, italic\)/.test(err.message),
  );
  const broken = server({ "https://fonts.example/broken.ttf": new Uint8Array([1, 2, 3, 4]) });
  await assert.rejects(
    lib.loadFontManifest([entry("m1-ok", "https://fonts.example/inter.ttf"), entry("m1-broken", "https://fonts.example/broken.ttf", { bold: true, italic: true })], {
      fetch: async (url, init) => (url.includes("broken") ? broken.fetch(url, init) : fetch(url, init)),
    }),
    (err) => err.reason === "font_format_unsupported" && err.id === "m1-broken" && err.style === "bold italic",
  );
  await assert.rejects(lib.loadFontManifest([{ id: "x", family: "X" }]), (err) => err.reason === "invalid_options");
  await assert.rejects(lib.loadFontManifest([], { nonsense: 1 }), (err) => err.reason === "invalid_options");
});

test("a font manifest caps each file and the set in bytes", async () => {
  const { fetch } = server({ "https://fonts.example/inter.ttf": INTER, "https://fonts.example/serif.ttf": SERIF });
  await assert.rejects(
    lib.loadFontManifest([entry("m2-inter", "https://fonts.example/inter.ttf")], { fetch, maxBytes: 100_000 }),
    (err) => limited("max_font_file_bytes")(err) && err.id === "m2-inter" && err.limit.allowed === 100_000,
  );
  const declared = server({ "https://fonts.example/inter.ttf": INTER }, { headers: { "content-length": String(64 << 20) } });
  await assert.rejects(
    lib.loadFontManifest([entry("m2-declared", "https://fonts.example/inter.ttf")], { fetch: declared.fetch, limits: "serverless" }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.observed === 64 << 20,
  );
  const buffered = (headers) => async () => ({ ok: true, status: 200, headers: new Headers(headers), arrayBuffer: async () => INTER.slice().buffer });
  await assert.rejects(
    lib.loadFontManifest([entry("m2-buffered", "https://fonts.example/inter.ttf")], { fetch: buffered({}), maxBytes: 1000 }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.observed === INTER.length,
  );
  await assert.rejects(
    lib.loadFontManifest([entry("m2-declared-buffered", "https://fonts.example/inter.ttf")], {
      fetch: buffered({ "content-length": String(INTER.length) }),
      maxBytes: 1000,
    }),
    (err) => limited("max_font_file_bytes")(err),
  );
  let read = false;
  const oversized = async () => ({
    ok: true,
    status: 200,
    headers: new Headers({ "content-length": String(13 << 20) }),
    arrayBuffer: async () => {
      read = true;
      return INTER.slice().buffer;
    },
  });
  await assert.rejects(
    lib.loadFontManifest([entry("m2-oversized", "https://fonts.example/inter.ttf")], { fetch: oversized, limits: "serverless" }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.observed === 13 << 20,
  );
  assert.equal(read, false);
  const whole = await lib.loadFontManifest([entry("m2-whole", "https://fonts.example/inter.ttf")], { fetch: buffered({}) });
  whole.free();
  await assert.rejects(
    lib.loadFontManifest([entry("m2-a", "https://fonts.example/inter.ttf"), entry("m2-b", "https://fonts.example/serif.ttf")], {
      fetch,
      maxBytes: INTER.length + 1000,
    }),
    limited("max_font_set_bytes"),
  );
});

function collection(ttf, faces, padding) {
  const view = new DataView(ttf.buffer, ttf.byteOffset, ttf.byteLength);
  const tables = view.getUint16(4);
  const directory = 12 + 16 * tables;
  const header = 12 + 4 * faces;
  const data = header + faces * directory;
  const out = new Uint8Array(data + ttf.byteLength + padding);
  const write = new DataView(out.buffer);
  out.set([0x74, 0x74, 0x63, 0x66, 0, 1, 0, 0]);
  write.setUint32(8, faces);
  for (let face = 0; face < faces; face += 1) {
    const at = header + face * directory;
    write.setUint32(12 + 4 * face, at);
    out.set(ttf.subarray(0, directory), at);
    for (let table = 0; table < tables; table += 1) {
      const record = at + 12 + 16 * table + 8;
      write.setUint32(record, write.getUint32(record) + data);
    }
  }
  out.set(ttf, data);
  return out;
}

test("a collection is capped by the bytes its faces read, and whole by its own cap", async () => {
  const large = collection(SERIF, 2, 9 << 20);
  assert.ok(large.byteLength > 8 << 20);
  const fonts = lib.loadFonts([large], { limits: "serverless" });
  assert.deepEqual(
    fonts.faces.map((face) => face.family),
    ["Liberation Serif", "Liberation Serif"],
  );
  assert.ok(isZip(lib.fromMarkdown("x", { fonts, limits: "serverless" }).docx));
  fonts.free();
  assert.throws(() => lib.loadFonts([collection(SERIF, 1, 12 << 20)], { limits: "serverless" }), limited("max_font_collection_bytes"));
  assert.throws(() => lib.loadFonts([large, new Uint8Array(7 << 20)], { limits: "serverless" }), limited("max_font_set_bytes"));
  const serif = { id: "m7-serif", family: "Liberation Serif", url: "https://fonts.example/serif.ttc" };
  const { fetch } = server({ "https://fonts.example/serif.ttc": large });
  const fetched = await lib.loadFontManifest([serif], { fetch, limits: "serverless" });
  assert.equal(fetched.faces.length, 2);
  fetched.free();
  await assert.rejects(
    lib.loadFontManifest([serif], { fetch, maxBytes: large.byteLength - 1 }),
    (err) => limited("max_font_collection_bytes")(err) && err.limit.allowed === large.byteLength - 1,
  );
  const declared = server({ "https://fonts.example/serif.ttf": SERIF }, { headers: { "content-length": String(10 << 20) } });
  await assert.rejects(
    lib.loadFontManifest([{ ...serif, url: "https://fonts.example/serif.ttf" }], { fetch: declared.fetch, limits: "serverless" }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.observed === 10 << 20,
  );
});

test("a font manifest refuses too many fonts or font sets before fetching", async () => {
  const { fetch, asked } = server({});
  const many = Array.from({ length: 25 }, (_, i) => entry(`m6-${i}`, `https://fonts.example/${i}.ttf`));
  await assert.rejects(lib.loadFontManifest(many, { fetch, limits: "serverless" }), limited("max_font_faces"));
  const held = Array.from({ length: 8 }, () => lib.loadFonts([SERIF]));
  await assert.rejects(lib.loadFontManifest(many.slice(0, 1), { fetch, limits: "serverless" }), limited("max_font_sets"));
  held.forEach((fonts) => fonts.free());
  assert.deepEqual(asked, []);
});

test("a font manifest cancels a body it does not read, and types a failed read", async () => {
  let cancelled = 0;
  const body = (start) => new ReadableStream({ start, cancel: () => void cancelled++ });
  const answers = [
    () => new Response(body(), { status: 404 }),
    () => Object.defineProperty(new Response(body()), "redirected", { value: true }),
  ];
  for (const answer of answers) {
    await assert.rejects(lib.loadFontManifest([entry("m7", "https://fonts.example/a.ttf")], { fetch: async () => answer() }), (err) => err.id === "m7");
  }
  assert.equal(cancelled, answers.length);
  const reset = async () => new Response(body((stream) => stream.error(new TypeError("terminated"))));
  await assert.rejects(
    lib.loadFontManifest([entry("m7-reset", "https://fonts.example/a.ttf")], { fetch: reset }),
    (err) => err.code === "io" && err.reason === "font_fetch_failed" && err.refusal === false && err.cause.message === "terminated",
  );
});

test("a font manifest times out and honours an AbortSignal", async () => {
  const slow = server({ "https://fonts.example/inter.ttf": INTER }, { delay: 5_000 });
  const started = Date.now();
  await assert.rejects(
    lib.loadFontManifest([entry("m3-slow", "https://fonts.example/inter.ttf")], { fetch: slow.fetch, timeoutMs: 50 }),
    (err) => err.code === "io" && err.reason === "font_fetch_timeout" && err.id === "m3-slow",
  );
  assert.ok(Date.now() - started < 2_000);
  for (const timeoutMs of [2 ** 31, 1e10, Infinity, 0, -1, NaN]) {
    await assert.rejects(
      lib.loadFontManifest([entry("m3-long", "https://fonts.example/inter.ttf")], { fetch: slow.fetch, timeoutMs }),
      (err) => err.reason === "invalid_options",
      String(timeoutMs),
    );
  }
  const deaf = () => new Promise(() => {});
  await assert.rejects(
    lib.loadFontManifest([entry("m3-deaf", "https://fonts.example/inter.ttf")], { fetch: deaf, timeoutMs: 50 }),
    (err) => err.reason === "font_fetch_timeout",
  );
  const controller = new AbortController();
  const reason = new Error("tenant left");
  setTimeout(() => controller.abort(reason), 20);
  await assert.rejects(
    lib.loadFontManifest([entry("m3-abort", "https://fonts.example/inter.ttf")], { fetch: slow.fetch, signal: controller.signal }),
    (err) => err === reason,
  );
  await assert.rejects(
    lib.loadFontManifest([entry("m3-aborted", "https://fonts.example/inter.ttf")], { fetch: slow.fetch, signal: AbortSignal.abort(reason) }),
    (err) => err === reason,
  );
});

test("a font manifest caches files by id in the caller's cache, never by URL", async () => {
  const { fetch, asked } = server({ "https://a.example/inter.ttf": INTER, "https://b.example/inter.ttf": INTER });
  const cache = lib.createFontCache();
  const one = await lib.loadFontManifest(
    [entry("m4-inter", "https://a.example/inter.ttf"), entry("m4-inter", "https://b.example/inter.ttf")],
    { fetch, cache },
  );
  assert.deepEqual(asked, ["https://a.example/inter.ttf"]);
  assert.equal(one.faces.length, 1);
  const again = await lib.loadFontManifest([entry("m4-inter", "https://b.example/inter.ttf")], { fetch, cache });
  assert.equal(asked.length, 1);
  const two = await lib.loadFontManifest(
    [entry("m4-x", "https://a.example/inter.ttf"), entry("m4-y", "https://a.example/inter.ttf")],
    { fetch, cache },
  );
  assert.deepEqual(asked.slice(1), ["https://a.example/inter.ttf", "https://a.example/inter.ttf"]);
  assert.equal(two.faces.length, 2);
  const other = await lib.loadFontManifest([entry("m4-inter", "https://b.example/inter.ttf")], { fetch, cache: lib.createFontCache() });
  const uncached = await lib.loadFontManifest([entry("m4-inter", "https://b.example/inter.ttf")], { fetch });
  assert.deepEqual(asked.slice(3), ["https://b.example/inter.ttf", "https://b.example/inter.ttf"]);
  const small = lib.createFontCache({ maxBytes: 1000 });
  await lib.loadFontManifest([entry("m4-small", "https://a.example/inter.ttf")], { fetch, cache: small });
  await lib.loadFontManifest([entry("m4-small", "https://a.example/inter.ttf")], { fetch, cache: small });
  assert.equal(asked.length, 7, "a file over the cache's size is not kept");
  await assert.rejects(lib.loadFontManifest([], { cache: new Map() }), (err) => err.reason === "invalid_options");
  assert.throws(() => lib.createFontCache({ maxBytes: -1 }), (err) => err.reason === "invalid_options");
  for (const set of [one, again, two, other, uncached]) set.free();
});

test("a manifest's data is copied, and its file must hold the declared family and style", async () => {
  const data = Buffer.from(SERIF);
  const fonts = await lib.loadFontManifest([{ id: "m5-serif", family: "Liberation Serif", data }]);
  data.fill(0);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.ok(isZip(lib.fromHtml("<p>x</p>", { fonts }).docx), "registered again from its own copy");
  fonts.free();
  for (const [declared, style] of [[{ family: "Arial" }, "regular"], [{ family: "Liberation Serif", bold: true, italic: true }, "bold italic"]]) {
    await assert.rejects(
      lib.loadFontManifest([{ id: "m5-wrong", ...declared, data: SERIF }]),
      (err) => err.reason === "font_face_mismatch" && err.id === "m5-wrong" && err.style === style && /Liberation Serif/.test(err.message),
    );
  }
  const bold = await lib.loadFontManifest([{ id: "m5-inter-bold", family: "inter", bold: true, data: INTER }]);
  bold.free();
  await assert.rejects(
    lib.loadFontManifest([{ id: "m5-inter-italic", family: "Inter", italic: true, data: INTER }]),
    (err) => err.reason === "font_face_mismatch",
  );
});

const NOW = 1_700_000_000_000;
const ADVICE =
  "<h1>Statement of Advice</h1><p>Prepared for <strong>Jo Citizen</strong> on 28 November 2026.</p>" +
  "<ol><li><p>Consolidate your super into one fund.</p></li><li><p>Increase your contributions.</p></li></ol>" +
  '<p><span style="font-family: &quot;Times New Roman&quot;">This advice is general in nature.</span></p>';
const ADVICE_JSON = JSON.stringify({
  type: "doc",
  content: [
    { type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Statement of Advice" }] },
    { type: "paragraph", content: [{ type: "text", text: "Prepared for " }, { type: "text", marks: [{ type: "bold" }], text: "Jo Citizen" }] },
  ],
});
const SERIF_ALIAS = { "Times New Roman": "Liberation Serif" };
const tenantFonts = () => lib.loadFonts([INTER, SERIF], { aliases: SERIF_ALIAS });
const isPdf = (bytes) => bytes instanceof Uint8Array && Buffer.from(bytes.subarray(0, 5)).toString("latin1") === "%PDF-";
const face = (family, bold = false, italic = false) => ({ family, bold, italic, resolved: family, candidates: [family], possible: false });
const ADVICE_FACES = [face("Inter"), face("Inter", true), face("Times New Roman")];
const sorted = (result) => Object.keys(result).sort();

test("toPdf and every conversion with pdf draw a PDF, with or without the docx", () => {
  const fonts = tenantFonts();
  const options = { reference: INTER_REFERENCE, fonts, now: NOW };
  const plain = lib.fromHtml(ADVICE, options);
  assert.deepEqual(sorted(plain), ["docx", "referenceSetAside", "report"]);
  const both = lib.fromHtml(ADVICE, { ...options, pdf: true });
  assert.deepEqual(sorted(both), ["docx", "pdf", "pdfReport", "referenceSetAside", "report"]);
  assert.deepEqual(both.docx, plain.docx);
  assert.deepEqual(both.report, plain.report);
  assert.ok(isPdf(both.pdf));
  const used = (requested_family, bold, selected_family, source) =>
    ({
      requested_family,
      bold,
      italic: false,
      selected_family,
      selected_bold: bold,
      selected_italic: false,
      source,
      synthesized: false,
    });
  assert.deepEqual(both.pdfReport, {
    schema_version: 1,
    warnings: [],
    notes: [],
    pages: 1,
    fonts: [
      used("Inter", true, "Inter", "supplied"),
      used("Inter", false, "Inter", "supplied"),
      used("Times New Roman", false, "Liberation Serif", "alias"),
    ],
  });
  const only = lib.fromHtml(ADVICE, { ...options, pdf: { strict: true }, docx: false });
  assert.deepEqual(sorted(only), ["pdf", "pdfReport", "referenceSetAside", "report"]);
  assert.deepEqual(only.pdf, both.pdf);
  const drawn = lib.toPdf(plain.docx, { fonts });
  assert.deepEqual(sorted(drawn), ["pdf", "pdfReport", "referenceSetAside"]);
  assert.deepEqual(drawn.pdfReport, both.pdfReport);
  for (const result of [
    lib.fromMarkdown("# Advice\n\nFor **Jo**.\n", { ...options, pdf: true }),
    lib.fromJson(JSON.parse(ADVICE_JSON), { ...options, pdf: true, docx: false }),
    lib.fromTiptap(ADVICE_JSON, { ...options, pdf: true }),
  ]) {
    assert.ok(isPdf(result.pdf));
    assert.equal(result.pdfReport.pages, 1);
  }
  const invalid = (err) => err.code === "invalid_argument" && err.reason === "invalid_options";
  assert.throws(() => lib.fromHtml(ADVICE, { ...options, docx: false }), invalid);
  assert.throws(() => lib.fromHtml(ADVICE, { ...options, pdf: false, docx: false }), invalid);
  assert.throws(() => lib.fromHtml(ADVICE, { ...options, pdf: { nonsense: 1 } }), invalid);
  assert.throws(() => lib.fromHtml(ADVICE, { ...options, pdf: { maxPages: -1 } }), invalid);
  assert.throws(() => lib.toPdf(plain.docx, { nonsense: 1 }), (err) => /unknown option "nonsense"/.test(err.message));
  assert.throws(() => lib.toPdf("not bytes", { fonts }), invalid);
  fonts.free();
});

test("usedFonts lists the faces a PDF needs, from a docx or a source and its options", () => {
  const { docx } = lib.fromHtml(ADVICE, { reference: INTER_REFERENCE });
  assert.deepEqual(lib.usedFonts(docx), ADVICE_FACES);
  assert.deepEqual(lib.usedFonts({ html: ADVICE, reference: INTER_REFERENCE }), ADVICE_FACES);
  assert.deepEqual(lib.usedFonts({ json: JSON.parse(ADVICE_JSON), reference: INTER_REFERENCE }), [face("Inter"), face("Inter", true)]);
  assert.deepEqual(lib.usedFonts({ markdown: "plain *text*\n", limits: "serverless" }), [face("Cambria"), face("Cambria", false, true)]);
  const fonts = tenantFonts();
  const refused = (pattern) => (err) => err.code === "invalid_argument" && pattern.test(err.message);
  assert.throws(() => lib.usedFonts(docx, { fonts }), refused(/takes no fonts/));
  assert.throws(() => lib.usedFonts({ html: ADVICE, fonts }), refused(/takes no fonts/));
  assert.throws(() => lib.usedFonts({ html: ADVICE, pdf: true }), refused(/no fonts, pdf or docx/));
  assert.throws(() => lib.usedFonts({ html: ADVICE, markdown: "x" }), refused(/exactly one of html, json and markdown/));
  assert.throws(() => lib.usedFonts({ html: ADVICE }, {}), refused(/inside its object/));
  assert.throws(() => lib.usedFonts(docx, { nonsense: true }), refused(/unknown option/));
  assert.throws(() => lib.usedFonts({ html: OVER_BUDGET, limits: "serverless" }), limited("max_source_bytes"));
  fonts.free();
});

test("a missing font refuses with each family and style in details, and the instance stays", () => {
  const serif = lib.loadFonts([SERIF]);
  const instance = wasmOf(lib);
  const missing = (faces) => (err) =>
    err.refusal === true &&
    err.reason === "pdf_font_program_missing" &&
    assert.deepEqual(err.details.missing_fonts, faces.map(({ possible, ...missing }) => missing)) === undefined;
  assert.throws(() => lib.fromHtml(ADVICE, { reference: INTER_REFERENCE, fonts: serif, pdf: true }), missing(ADVICE_FACES));
  const { docx } = lib.fromHtml(ADVICE, { reference: INTER_REFERENCE });
  assert.throws(() => lib.toPdf(docx), missing(ADVICE_FACES));
  assert.throws(() => lib.toPdf(docx, { fonts: serif, redact: true }), missing(ADVICE_FACES));
  assert.equal(wasmOf(lib), instance, "a refusal leaves the instance in place");
  assert.ok(isPdf(lib.toPdf(docx, { fonts: lib.loadFonts([INTER, SERIF], { aliases: SERIF_ALIAS }) }).pdf));
  serif.free();
});

test("two tenants' font sets draw their own PDFs in alternating calls, across a reset", () => {
  const serif = tenantFonts();
  const sans = lib.loadFonts([INTER], { aliases: { "Times New Roman": "Inter" } });
  const draw = (fonts) => lib.fromHtml(ADVICE, { reference: INTER_REFERENCE, fonts, pdf: true, docx: false, now: NOW }).pdf;
  const first = { serif: draw(serif), sans: draw(sans) };
  assert.notDeepEqual(first.serif, first.sans);
  for (let round = 0; round < 4; round++) {
    assert.deepEqual(draw(sans), first.sans);
    assert.deepEqual(draw(serif), first.serif);
    if (round === 1) assert.throws(trapInside, WebAssembly.RuntimeError);
  }
  serif.free();
  assert.throws(() => draw(serif), disposed);
  assert.deepEqual(draw(sans), first.sans);
  sans.free();
});

test("a freed font set cannot draw a PDF, after a reset too", () => {
  const fonts = tenantFonts();
  const { docx } = lib.fromHtml(ADVICE, { reference: INTER_REFERENCE });
  assert.ok(isPdf(lib.toPdf(docx, { fonts }).pdf));
  fonts.free();
  assert.throws(() => lib.toPdf(docx, { fonts }), disposed);
  assert.throws(trapInside, WebAssembly.RuntimeError);
  assert.throws(() => lib.toPdf(docx, { fonts }), disposed);
  assert.throws(() => lib.fromHtml(ADVICE, { reference: INTER_REFERENCE, fonts, pdf: true }), disposed);
});

const SECTION =
  "<h2>Section</h2>" +
  "<p>Prepared for <strong>Jo Citizen</strong>, this advice sets out our recommendations on superannuation, insurance and the home loan, and the reasons for them, in the detail the law requires.</p>".repeat(12);
const sections = (count) => SECTION.repeat(count);

test("the serverless profile caps a PDF, and an option's cap only lowers it", () => {
  const fonts = tenantFonts();
  const draw = (source, options) => lib.fromHtml(source, { reference: INTER_REFERENCE, fonts, pdf: options, docx: false, ...options.call });
  assert.throws(() => draw(sections(3), { maxPages: 1 }), (err) => limited("max_pdf_pages")(err) && err.limit.allowed === 1);
  assert.throws(() => draw(sections(3), { maxOutputBytes: 1000 }), limited("max_pdf_content_bytes"));
  const serverless = { fonts, limits: "serverless", maxPages: 100_000 };
  const { docx } = lib.fromHtml("<p>x</p>".repeat(16_000), { reference: INTER_REFERENCE });
  assert.throws(() => lib.toPdf(docx, serverless), (err) => limited("max_pdf_pages")(err) && err.limit.allowed === 500);
  assert.ok(lib.toPdf(docx, { fonts, maxPages: 100_000 }).pdfReport.pages > 500);
  const { docx: long } = lib.fromHtml(sections(560), { reference: INTER_REFERENCE });
  assert.throws(() => lib.toPdf(long, serverless), (err) => limited("max_xml_units")(err) && err.limit.allowed === 200_000);
  const many = lib.loadFonts(Array(25).fill(SERIF));
  assert.throws(() => lib.toPdf(docx, { fonts: many, limits: "serverless" }), limited("max_font_faces"));
  assert.throws(() => lib.fromHtml(ADVICE, { fonts: many, pdf: true, limits: "serverless" }), limited("max_font_faces"));
  many.free();
  fonts.free();
});

test("a large PDF is followed by a fresh instance, and small PDFs after it keep memory flat and identical", () => {
  const fonts = [tenantFonts(), lib.loadFonts([INTER], { aliases: { "Times New Roman": "Inter" } })];
  const small = (i) => lib.fromHtml(ADVICE, { reference: INTER_REFERENCE, fonts: fonts[i % 2], pdf: true, docx: false, now: NOW }).pdf;
  const before = [small(0), small(1)];
  const instance = wasmOf(lib);
  const large = lib.fromHtml(sections(1000), { reference: INTER_REFERENCE, fonts: fonts[0], pdf: true, docx: false });
  assert.ok(large.pdfReport.pages > 900);
  assert.notEqual(wasmOf(lib), instance, "the instance past the high-water mark was replaced");
  assert.ok(wasmOf(lib).memory.buffer.byteLength < 32 << 20);
  for (let i = 0; i < 50; i++) assert.deepEqual(small(i), before[i % 2], `call ${i}`);
  const settled = { wasm: wasmOf(lib).memory.buffer.byteLength, rss: process.memoryUsage().rss };
  for (let i = 50; i < 500; i++) assert.deepEqual(small(i), before[i % 2], `call ${i}`);
  assert.equal(wasmOf(lib).memory.buffer.byteLength, settled.wasm);
  assert.ok(process.memoryUsage().rss - settled.rss < 64 << 20, "resident memory grew over 500 PDFs");
  for (const set of fonts) set.free();
});

const { execFileSync } = require("node:child_process");
const has = (tool) => {
  try {
    execFileSync("which", [tool], { stdio: "pipe" });
    return true;
  } catch {
    return false;
  }
};
const PDFKIT_TEXT = `import PDFKit
let pdf = PDFDocument(url: URL(fileURLWithPath: CommandLine.arguments[1]))!
print(pdf.pageCount)
print(pdf.string ?? "")
`;
const reader = { skip: has("qpdf") || process.env.CI ? false : "needs qpdf" };

test("the PDF passes qpdf --check and its text extracts", reader, async () => {
  const { mkdtempSync, writeFileSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const dir = mkdtempSync(join(tmpdir(), "docrs-pdf-"));
  const fonts = tenantFonts();
  const file = join(dir, "advice.pdf");
  writeFileSync(file, lib.fromHtml(ADVICE, { reference: INTER_REFERENCE, fonts, pdf: true }).pdf);
  fonts.free();
  assert.match(execFileSync("qpdf", ["--check", file], { encoding: "utf8" }), /No syntax or stream encoding errors found/);
  if (process.platform !== "darwin" || !has("swift")) return;
  writeFileSync(join(dir, "text.swift"), PDFKIT_TEXT);
  const [pages, ...text] = execFileSync("swift", [join(dir, "text.swift"), file], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).split("\n");
  assert.equal(pages, "1");
  const extracted = text.join(" ").replace(/\s+/g, " ");
  for (const line of ["Statement of Advice", "Prepared for Jo Citizen on 28 November 2026.", "Consolidate your super into one fund.", "This advice is general in nature."]) {
    assert.ok(extracted.includes(line), `${line} in ${extracted}`);
  }
});

const tsc = { skip: process.env.DOCRS_TSC ? false : "set DOCRS_TSC to a tsc binary" };

test("the typings compile against a consumer", tsc, () =>
  compile(
    packaged,
    "consumer",
    ["es2022", "dom"],
    `import { createFontCache, fromHtml, fromJson, fromMarkdown, fromTiptap, inspectReference, loadFontManifest, loadFonts, markdownStyles, toPdf, usedFonts, type FontSet, type FromMarkdownOptions, type FromMarkdownPdfResult, type FromMarkdownResult, type PdfConversionOptions, type PdfOutput, type PdfReport, type ToPdfResult, type UsedFont } from "pdfrs-wasm";
const fonts: FontSet = loadFonts([new Uint8Array(4)], { limits: "serverless", aliases: { Brand: "Inter" } });
loadFonts([new Uint8Array(4)], { limits: "serverless", bitmapBytes: 200 << 20 });
const family: string = fonts.faces[0].family;
const plain: FromMarkdownResult = fromMarkdown("# A", { fonts, toc: true });
fromHtml("<p>x</p>", { fonts });
fromJson({ type: "doc" }, { fonts });
fromTiptap("{}", { fonts });
inspectReference(new Uint8Array(4), { limits: "serverless" });
// @ts-expect-error a conversion without pdf has no pdf
plain.pdf;
const typed: FromMarkdownOptions = { strict: true };
const viaVariable: Uint8Array = fromHtml("<p>x</p>", typed).docx;
function wrapper(html: string, options?: FromMarkdownOptions): Uint8Array {
  return fromHtml(html, options).docx;
}
const returned: FromMarkdownResult = null as unknown as ReturnType<typeof fromMarkdown>;
const off: Uint8Array = fromJson({ type: "doc" }, { pdf: false }).docx;
// @ts-expect-error docx: false needs pdf
fromHtml("<p>x</p>", { docx: false });
const conversion: PdfConversionOptions = { pdf: true };
// @ts-expect-error a PdfConversionOptions conversion may have no docx
fromHtml("<p>x</p>", conversion).docx;
function exportPdf(html: string, options?: PdfConversionOptions) {
  // @ts-expect-error options that may carry pdf, or be undefined, do not pick the plain overload
  return fromHtml(html, options);
}
declare const mixed: FromMarkdownOptions | PdfConversionOptions;
// @ts-expect-error a union that may carry pdf does not pick the plain overload
fromHtml("<p>x</p>", mixed);
declare const mine: FromMarkdownOptions & { pdf?: boolean };
// @ts-expect-error an options type with pdf?: boolean does not pick the plain overload
fromMarkdown("# A", mine);
void viaVariable; void wrapper; void exportPdf; void returned; void off;
const both: FromMarkdownResult & PdfOutput = fromHtml("<p>x</p>", { fonts, pdf: true });
const report: PdfReport = both.pdfReport;
const pages: number = report.pages;
const bytes: Uint8Array = fromMarkdown("# A", { pdf: { strict: true, maxPages: 50 } }).pdf;
const only: FromMarkdownPdfResult = fromJson({ type: "doc" }, { pdf: true, docx: false });
// @ts-expect-error a PDF-only conversion has no docx
only.docx;
fromTiptap("{}", { pdf: true }).pdf;
declare const maybe: boolean;
const either = fromHtml("<p>x</p>", { pdf: maybe });
// @ts-expect-error pdf may be off
either.pdf;
const drawn: ToPdfResult = toPdf(new Uint8Array(4), { fonts, strict: true, limits: "serverless", maxOutputBytes: 1 << 20 });
// @ts-expect-error toPdf has no docx
drawn.docx;
const used: UsedFont[] = usedFonts({ html: "<p>x</p>", reference: new Uint8Array(4) });
const fetched: string[] = used.flatMap((face) => [face.family, face.resolved, ...face.candidates]);
const possible: boolean[] = used.map((face) => face.possible);
usedFonts(new Uint8Array(4), { limits: "serverless" });
// @ts-expect-error usedFonts needs a source
usedFonts({ reference: new Uint8Array(4) });
// @ts-expect-error usedFonts takes no fonts
usedFonts({ html: "<p>x</p>", fonts });
void bytes; void pages; void used; void fetched; void possible;
// @ts-expect-error only a handle from loadFonts or loadFontManifest
fromMarkdown("x", { fonts: { faces: [], free() {} } });
// @ts-expect-error inspectReference takes no fonts
inspectReference(new Uint8Array(4), { fonts });
// @ts-expect-error markdownStyles takes no fonts
markdownStyles(undefined, undefined, { fonts });
// @ts-expect-error inspectReference draws no PDF
inspectReference(new Uint8Array(4), { pdf: true });
// @ts-expect-error markdownStyles returns no docx to leave out
markdownStyles(undefined, undefined, { docx: false });
// @ts-expect-error an entry has a url or data
loadFontManifest([{ id: "a", family: "Inter" }]);
// @ts-expect-error a cache comes from createFontCache
loadFontManifest([], { cache: new Map() });
const cache = createFontCache({ maxBytes: 1 << 20 });
async function manifest(signal: AbortSignal): Promise<FontSet> {
  return loadFontManifest([{ id: "a", family: "Inter", bold: true, url: "https://x.example/a.ttf" }, { id: "b", family: "Inter", data: new Uint8Array(4) }], { signal, cache, timeoutMs: 1000, maxBytes: 1 << 20, fetch: (url, init) => fetch(url, init) });
}
loadFontManifest([], { fetch, signal: AbortSignal.timeout(10) });
fonts.free();
void family; void manifest;
`,
  ),
);

test("the typings need no DOM lib", tsc, () =>
  compile(
    packaged,
    "plain",
    ["es2022"],
    `import { fromMarkdown, loadFontManifest, loadFonts } from "pdfrs-wasm";
const fonts = loadFonts([new Uint8Array(4)]);
fromMarkdown("# A", { fonts });
void loadFontManifest([{ id: "b", family: "Inter", data: new Uint8Array(4) }], { timeoutMs: 1000 });
`,
  ),
);

test("zero-width characters no font maps draw nothing, in text and alone in a cell (#306)", () => {
  const html = (ch) => `<p>Signed${ch}here</p><table><tr><td><p>Signed</p></td><td><p>${ch}</p></td></tr></table>`;
  const families = [...new Set(lib.usedFonts({ html: html("") }).map((f) => f.family))];
  const fonts = lib.loadFonts([SERIF], { aliases: Object.fromEntries(families.map((f) => [f, "Liberation Serif"])) });
  const raised = (report) => [...report.warnings, ...report.notes].map((w) => [w.code, w.message]);
  const plain = raised(lib.fromHtml(html(""), { fonts, pdf: true, docx: false }).pdfReport);
  for (const ch of ["\u200b", "\u2060", "\ufeff", "\u200c", "\u200d"]) {
    const { pdf, pdfReport } = lib.fromHtml(html(ch), { fonts, pdf: true, docx: false });
    assert.ok(isPdf(pdf), ch);
    assert.deepEqual(raised(pdfReport), plain, ch);
  }
  fonts.free();
});

const EMOJI = fontFile("noto-emoji/NotoEmoji-Regular.ttf");

const withColr = (font, glyphs) => {
  const colr = [0, 0, 0, glyphs, 0, 0, 0, 14, 0, 0, 0, 0, 0, 0];
  for (let glyph = 1; glyph <= glyphs; glyph++) colr.push(0, glyph, 0, 0, 0, 0);
  const offset = Math.ceil(font.length / 4) * 4;
  const out = new Uint8Array(offset + colr.length);
  out.set(font);
  out.set(colr, offset);
  const view = new DataView(out.buffer);
  for (let record = 12; record < 12 + 16 * view.getUint16(4); record += 16) {
    if (Buffer.from(out.subarray(record, record + 4)).toString("latin1") !== "gasp") continue;
    out.set(Buffer.from("COLR", "latin1"), record);
    view.setUint32(record + 8, offset);
    view.setUint32(record + 12, colr.length);
  }
  return out;
};

test("an emoji the run's font lacks is drawn by an aliased emoji font, never blank from a COLR one (#309, #310)", () => {
  const html = "<p>✅ Fees were discussed \u{1F534}</p>";
  const families = [...new Set(lib.usedFonts({ html }).map((f) => f.family))];
  const body = Object.fromEntries(families.map((f) => [f, "Liberation Serif"]));
  const aliases = { ...body, "Apple Color Emoji": "Noto Emoji" };
  const glyphMissing = (err) => err.reason === "pdf_glyph_missing" && err.message.includes("U+2705");
  const plain = lib.loadFonts([SERIF, EMOJI], { aliases: body });
  assert.throws(() => lib.fromHtml(html, { fonts: plain, pdf: true, docx: false }), glyphMissing);
  const fonts = lib.loadFonts([SERIF, EMOJI], { aliases });
  const raised = (report) => [...report.warnings, ...report.notes].map((w) => [w.code, w.message]);
  const without = lib.fromHtml("<p> Fees were discussed </p>", { fonts, pdf: true, docx: false }).pdfReport;
  const { pdf, pdfReport } = lib.fromHtml(html, { fonts, pdf: true, docx: false });
  assert.ok(isPdf(pdf));
  assert.deepEqual(raised(pdfReport), raised(without));
  assert.ok(pdfReport.fonts.some((f) => f.selected_family === "Noto Emoji" && f.source === "symbols"));
  const colour = lib.loadFonts([SERIF, withColr(EMOJI, 13)], { aliases });
  assert.throws(() => lib.fromHtml(html, { fonts: colour, pdf: true, docx: false }), glyphMissing);
  for (const set of [plain, fonts, colour]) set.free();
});

const LOGO = readBytes(join(root, "tests", "fixtures", "pdf", "images", "logo.png"));

const retabled = (font, replacements) => {
  let out = Buffer.from(font);
  for (const [from, to, data] of replacements) {
    const offset = Math.ceil(out.length / 4) * 4;
    if (data) out = Buffer.concat([out, Buffer.alloc(offset - out.length), data]);
    const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
    for (let record = 12; record < 12 + 16 * view.getUint16(4); record += 16) {
      if (out.toString("latin1", record, record + 4) !== from) continue;
      out.write(to, record, "latin1");
      if (data) {
        view.setUint32(record + 8, offset);
        view.setUint32(record + 12, data.length);
      }
    }
  }
  return new Uint8Array(out);
};

const glyphCount = (font) => {
  const view = new DataView(font.buffer, font.byteOffset, font.byteLength);
  for (let record = 12; record < 12 + 16 * view.getUint16(4); record += 16) {
    if (Buffer.from(font.subarray(record, record + 4)).toString("latin1") === "maxp") {
      return view.getUint16(view.getUint32(record + 8) + 4);
    }
  }
  throw new Error("no maxp");
};

const be = (bits, ...values) => Buffer.concat(values.map((value) => {
  const out = Buffer.alloc(bits / 8);
  out[`writeUInt${bits}BE`](value);
  return out;
}));

const withSbix = (font) => {
  const glyphs = glyphCount(font);
  const record = Buffer.concat([be(16, 0, 0), Buffer.from("png "), LOGO]);
  const offsets = Array.from({ length: glyphs + 1 }, (_, n) => 4 + 4 * (glyphs + 1) + n * record.length);
  const strike = Buffer.concat([be(16, 32, 72), be(32, ...offsets), ...Array(glyphs).fill(record)]);
  return retabled(font, [["gasp", "sbix", Buffer.concat([be(16, 1, 1), be(32, 1, 12), strike])]]);
};

const withCbdt = (font) => {
  const glyphs = glyphCount(font);
  const image = Buffer.concat([Buffer.from([32, 48, 0, 26, 48]), be(32, LOGO.length), LOGO]);
  const cbdt = Buffer.concat([be(16, 3, 0), ...Array(glyphs).fill(image)]);
  const offsets = Array.from({ length: glyphs + 1 }, (_, n) => n * image.length);
  const size = Buffer.concat([be(32, 56, 0, 1, 0), Buffer.alloc(24), be(16, 0, glyphs - 1), Buffer.from([32, 32, 32, 1])]);
  const sub = Buffer.concat([be(16, 0, glyphs - 1), be(32, 8), be(16, 1, 17), be(32, 4), be(32, ...offsets)]);
  const cblc = Buffer.concat([be(16, 3, 0), be(32, 1), size, sub]);
  return retabled(font, [["gasp", "CBDT", cbdt], ["post", "CBLC", cblc], ["glyf", "glyx"]]);
};

test("an sbix or CBDT emoji font loads, and its emoji draw as an interpolated masked picture with copyable text", () => {
  const families = [...new Set(lib.usedFonts({ html: "<p>a</p>" }).map((f) => f.family))];
  const body = Object.fromEntries(families.map((f) => [f, "Liberation Serif"]));
  const aliases = { ...body, "Apple Color Emoji": "Noto Emoji" };
  const raised = (report) => [...report.warnings, ...report.notes].map((w) => w.code).sort();
  for (const [table, emoji] of [["sbix", withSbix(EMOJI)], ["CBDT", withCbdt(EMOJI)]]) {
    const fonts = lib.loadFonts([SERIF, emoji], { aliases });
    const without = lib.fromHtml("<p>Fees discussed</p>", { fonts, pdf: true, docx: false }).pdfReport;
    const { pdf, pdfReport } = lib.fromHtml("<p>Fees \u{2705}\u{FE0F} discussed \u{2705}</p>", { fonts, pdf: true, docx: false });
    assert.ok(isPdf(pdf), table);
    assert.deepEqual(raised(pdfReport), raised(without), table);
    const text = Buffer.from(pdf).toString("latin1");
    assert.equal(text.match(/\/Subtype \/Image/g)?.length, 2, `${table}: one picture and its mask`);
    assert.match(text, /\/Interpolate true/, table);
    assert.match(text, /\/SMask \d+ 0 R/, table);
    fonts.free();
  }
});

test("skin tones, flags and keycaps draw from the aliased emoji font, and an emoji with U+FE0F alone raises nothing (#312)", () => {
  const families = [...new Set(lib.usedFonts({ html: "<p>a</p>" }).map((f) => f.family))];
  const body = Object.fromEntries(families.map((f) => [f, "Liberation Serif"]));
  const plain = lib.loadFonts([SERIF, EMOJI], { aliases: body });
  const fonts = lib.loadFonts([SERIF, EMOJI], { aliases: { ...body, "Apple Color Emoji": "Noto Emoji" } });
  const draw = (text) => lib.fromHtml(`<p>Fees ${text} discussed</p>`, { fonts, pdf: true, docx: false });
  const raised = (report) => [...report.warnings, ...report.notes].map((w) => w.code).sort();
  const without = raised(draw("").pdfReport);
  for (const text of ["\u{1F44D}\u{1F3FD}", "\u{1F1FA}\u{1F1F8}", "1\u{FE0F}\u{20E3}", "\u{1F469}\u{200D}\u{1F4BB}"]) {
    const { pdf, pdfReport } = draw(text);
    assert.ok(isPdf(pdf), text);
    const added = raised(pdfReport).filter((code) => !without.includes(code));
    assert.deepEqual([...new Set(added)], ["pdf_text_unsupported"], text);
    assert.throws(
      () => lib.fromHtml(`<p>${text}</p>`, { fonts: plain, pdf: true, docx: false }),
      (err) => err.reason === "pdf_glyph_missing",
      text,
    );
  }
  const { pdf, pdfReport } = draw("\u{2705}\u{FE0F} \u{26A0}\u{FE0F}");
  assert.ok(isPdf(pdf));
  assert.deepEqual(raised(pdfReport), without);
  for (const set of [plain, fonts]) set.free();
});

const grown = (font, extra) => {
  const out = new Uint8Array(font.length + extra);
  out.set(font);
  const view = new DataView(out.buffer);
  for (let record = 12; record < 12 + 16 * view.getUint16(4); record += 16) {
    if (view.getUint32(record + 8) + view.getUint32(record + 12) === font.length) {
      view.setUint32(record + 12, view.getUint32(record + 12) + extra);
    }
  }
  return out;
};
const padded = (font, length) => {
  const out = new Uint8Array(length);
  out.set(font);
  return out;
};
const emojiAliases = () => {
  const families = [...new Set(lib.usedFonts({ html: "<p>a</p>" }).map((f) => f.family))];
  return { ...Object.fromEntries(families.map((f) => [f, "Liberation Serif"])), "Apple Color Emoji": "Noto Emoji" };
};
const pictures = (fonts, options = {}) => {
  const { pdf } = lib.fromHtml("<p>Fees \u{2705} discussed</p>", { fonts, pdf: true, docx: false, ...options });
  return Buffer.from(pdf).toString("latin1").match(/\/Subtype \/Image/g)?.length;
};

test("a colour bitmap font over the file or collection budget loads under default, and a plain font that size still refuses", () => {
  const aliases = emojiAliases();
  const face = grown(withSbix(EMOJI), 33 << 20);
  assert.ok(face.length > 32 << 20);
  const single = lib.loadFonts([SERIF, face], { aliases });
  assert.equal(pictures(single), 2);
  single.free();
  assert.throws(
    () => lib.loadFonts([padded(EMOJI, face.length)]),
    (err) => limited("max_font_file_bytes")(err) && err.limit.allowed === 32 << 20 && err.limit.observed === face.length,
  );
  const both = collection(grown(withSbix(EMOJI), 49 << 20), 2, 0);
  assert.ok(both.length > 48 << 20);
  const collected = lib.loadFonts([SERIF, both], { aliases });
  assert.equal(pictures(collected), 2);
  collected.free();
  const plain = padded(collection(EMOJI, 2, 0), both.length);
  assert.throws(
    () => lib.loadFonts([plain]),
    (err) => limited("max_font_collection_bytes")(err) && err.limit.allowed === 48 << 20 && err.limit.observed === both.length,
  );
});

test("serverless refuses a colour bitmap font unless it is loaded with bitmapBytes, a whole number up to the default's", async () => {
  const aliases = emojiAliases();
  const colour = grown(withSbix(EMOJI), 9 << 20);
  const serverless = { limits: "serverless", aliases };
  assert.throws(() => lib.loadFonts([SERIF, colour], serverless), limited("max_font_file_bytes"));
  const raised = lib.loadFonts([SERIF, colour], { ...serverless, bitmapBytes: 10 << 20 });
  assert.equal(pictures(raised, { limits: "serverless" }), 2);
  raised.free();
  const unraised = lib.loadFonts([SERIF, colour], { aliases });
  assert.throws(() => pictures(unraised, { limits: "serverless" }), limited("max_font_file_bytes"));
  unraised.free();
  const invalidOptions = (err) => err.reason === "invalid_options" && /bitmapBytes/.test(err.message);
  for (const bitmapBytes of [null, 0, -1, 1.5, "1", Number.NaN, (256 << 20) + 1]) {
    assert.throws(() => lib.loadFonts([SERIF], { limits: "serverless", bitmapBytes }), invalidOptions, String(bitmapBytes));
    await assert.rejects(lib.loadFontManifest([], { bitmapBytes }), invalidOptions, String(bitmapBytes));
  }
  lib.loadFonts([SERIF], { limits: "serverless", bitmapBytes: 256 << 20 }).free();
  const url = "https://fonts.example/emoji.ttf";
  const emoji = { id: "m8-emoji", family: "Noto Emoji", url };
  const declared = server({ [url]: colour }, { headers: { "content-length": String(colour.length) } });
  await assert.rejects(lib.loadFontManifest([emoji], { fetch: declared.fetch, limits: "serverless" }), limited("max_font_file_bytes"));
  for (const fetch of [declared.fetch, server({ [url]: colour }).fetch]) {
    const fetched = await lib.loadFontManifest([emoji], { fetch, limits: "serverless", bitmapBytes: 10 << 20 });
    fetched.free();
  }
  await assert.rejects(
    lib.loadFontManifest([emoji], { fetch: declared.fetch, bitmapBytes: 10 << 20, maxBytes: colour.length - 1 }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.allowed === colour.length - 1,
  );
  const longer = server({ [url]: colour }, { headers: { "content-length": "16000000" } });
  await assert.rejects(
    lib.loadFontManifest([emoji], { fetch: longer.fetch, limits: "serverless", bitmapBytes: 10 << 20, maxBytes: 15_000_000 }),
    (err) => limited("max_font_file_bytes")(err) && err.limit.allowed === 15_000_000 && err.limit.observed === 16_000_000,
  );
  const known = await lib.loadFontManifest([{ id: "m8-data", family: "Noto Emoji", data: colour }], { limits: "serverless", bitmapBytes: 10 << 20 });
  known.free();
});

const recorded = (font, records, length) => {
  const view = new DataView(font.buffer, font.byteOffset, font.byteLength);
  const tables = view.getUint16(4);
  const shift = 16 * records.length;
  const out = new Uint8Array(Math.max(length, font.length + shift));
  out.set(font.subarray(0, 12 + 16 * tables));
  out.set(font.subarray(12 + 16 * tables), 12 + 16 * tables + shift);
  const write = new DataView(out.buffer);
  write.setUint16(4, tables + records.length);
  for (let table = 0; table < tables; table += 1) write.setUint32(12 + 16 * table + 8, view.getUint32(12 + 16 * table + 8) + shift);
  records.forEach(([tag, offset, size], at) => {
    const record = 12 + 16 * (tables + at);
    out.set(Buffer.from(tag, "latin1"), record);
    write.setUint32(record + 8, offset);
    write.setUint32(record + 12, size);
  });
  return out;
};

test("bitmap records over the directory, overlapping, past the end or malformed leave nothing out of the budgets", () => {
  const MiB = 1 << 20;
  const over = (err) => limited("max_font_file_bytes")(err) && err.limit.allowed === 32 * MiB && err.limit.observed === 40 * MiB;
  const cases = {
    whole: [["sbix", 0, 40 * MiB]],
    staggered: [0, 1, 2, 3].map((at) => ["sbix", at, 10 * MiB]),
    "past the end": [["sbix", 40 * MiB + 1000, 40 * MiB]],
    "CBDT past the end": [["CBDT", 40 * MiB + 1000, 40 * MiB], ["CBLC", 0, 0]],
    "lone CBDT": [["CBDT", MiB, 39 * MiB]],
    "zero-filled sbix": [["sbix", MiB, 39 * MiB]],
  };
  for (const [name, records] of Object.entries(cases)) {
    const hostile = recorded(SERIF, records, 40 * MiB);
    assert.throws(() => lib.loadFonts([hostile]), over, name);
  }
  const whole = recorded(SERIF, cases.whole, 40 * MiB);
  assert.throws(() => lib.loadFonts(Array(6).fill(whole)), over);
});

test("a small font claiming more bitmap bytes than it holds does not let a manifest fetch past the set budget", async () => {
  const claiming = recorded(SERIF, [["sbix", 0, 256 << 20]], 0);
  const plain = padded(SERIF, 30 << 20);
  const urls = [1, 2, 3].map((n) => `https://fonts.example/plain-${n}.ttf`);
  const chunked = async () => {
    let at = 0;
    const body = new ReadableStream({
      pull(controller) {
        if (at >= plain.length) return controller.close();
        controller.enqueue(plain.slice(at, (at += 1 << 20)));
      },
    });
    return new Response(body);
  };
  const entries = [
    { id: "m9-claim", family: "Liberation Serif", data: claiming },
    ...urls.map((url, n) => ({ id: `m9-${n}`, family: "Liberation Serif", url })),
  ];
  await assert.rejects(
    lib.loadFontManifest(entries, { fetch: chunked }),
    (err) => limited("max_font_set_bytes")(err) && err.limit.allowed === 64 << 20 && err.limit.observed <= 66 << 20,
  );
});

test("declared content lengths reserve memory only within what the set may still receive", async () => {
  const count = 32;
  const declared = 300 << 20;
  let delivered = 0;
  let allDelivered;
  const started = new Promise((resolve) => (allDelivered = resolve));
  let release;
  const released = new Promise((resolve) => (release = resolve));
  const fetch = async () => {
    let sent = false;
    const body = new ReadableStream({
      async pull(controller) {
        if (sent) {
          await released;
          return controller.close();
        }
        sent = true;
        controller.enqueue(Uint8Array.from([0x74, 0x74, 0x63, 0x66, 0, 1, 0, 0]));
        if ((delivered += 1) === count) allDelivered();
      },
    });
    return new Response(body, { headers: { "content-length": String(declared) } });
  };
  const before = process.memoryUsage().arrayBuffers;
  const entries = Array.from({ length: count }, (_, n) => ({ id: `m10-${n}`, family: "Emoji", url: `https://fonts.example/${n}.ttc` }));
  const loading = lib.loadFontManifest(entries, { fetch });
  loading.catch(() => {});
  await started;
  await new Promise((resolve) => setImmediate(resolve));
  const reserved = process.memoryUsage().arrayBuffers - before;
  release();
  await assert.rejects(loading);
  assert.ok(reserved <= declared + (8 << 20), `reserved ${reserved}`);

  const split = (sizes) => {
    const parts = [];
    for (let at = 0, n = 0; at < SERIF.length; n += 1) {
      const size = sizes[n % sizes.length];
      parts.push(SERIF.slice(at, (at += size)));
    }
    return parts;
  };
  const patterns = {
    "1,000-byte chunks": split([1000]),
    "an empty first chunk": [new Uint8Array(0), ...split([1000])],
    "several empty chunks, first and in between": [new Uint8Array(0), new Uint8Array(0), ...split([2, 0, 3, 0, 1000])],
  };
  for (const [name, parts] of Object.entries(patterns)) {
    const chunked = async () => {
      const queue = [...parts];
      const body = new ReadableStream({
        pull(controller) {
          if (queue.length === 0) return controller.close();
          controller.enqueue(queue.shift());
        },
      });
      return new Response(body, { headers: { "content-length": String(SERIF.length) } });
    };
    const fonts = await lib.loadFontManifest([{ id: "m10-serif", family: "Liberation Serif", url: "https://fonts.example/serif.ttf" }], { fetch: chunked });
    assert.equal(fonts.faces.length, 1, name);
    fonts.free();
  }
});

test("a font set larger than the high-water mark is not loaded again on every call", () => {
  const fonts = lib.loadFonts([SERIF, grown(withSbix(EMOJI), 129 << 20)], { aliases: emojiAliases() });
  const instance = wasmOf(lib);
  for (let call = 0; call < 3; call++) assert.equal(pictures(fonts), 2);
  assert.equal(wasmOf(lib), instance);
  fonts.free();
  assert.notEqual(wasmOf(lib), instance, "freeing it leaves the instance past the mark, which is replaced");
});

const probe = process.env.DOCRS_EMOJI_PROBE;

test(
  "the colour emoji probe drawn through the package equals the command line's PDF",
  { skip: probe ? false : "set DOCRS_EMOJI_PROBE to a folder of emoji.docx, cli.pdf and fonts/ in the command line's order" },
  () => {
    const files = readdirSync(join(probe, "fonts")).sort().map((name) => readBytes(join(probe, "fonts", name)));
    const fonts = lib.loadFonts(files);
    const { pdf } = lib.toPdf(readBytes(join(probe, "emoji.docx")), { fonts });
    assert.equal(Buffer.compare(pdf, readBytes(join(probe, "cli.pdf"))), 0);
    fonts.free();
  },
);
