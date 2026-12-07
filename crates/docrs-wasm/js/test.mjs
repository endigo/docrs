import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import timers from "node:timers/promises";
import { pathToFileURL } from "node:url";

import {
  EDITOR_HTML, LOGO, OVER_BUDGET, PNG, collect, compile, documentXml, isZip, load, namedExports, readBytes, require,
  root, templates, trappingFor, wasmOf,
} from "./test-support.mjs";

const packaged = load("pkg");
const { pkg, lib, name } = packaged;
const freshSize = wasmOf(lib).memory.buffer.byteLength;

test("every synthetic template converts the sample record of advice", () => {
  const markdown = readFileSync(join(templates, "record-of-advice.md"), "utf8");
  const names = readdirSync(join(templates, "v2")).filter((n) => n.endsWith(".docx"));
  assert.equal(names.length, 20);
  for (const name of names) {
    const reference = readBytes(join(templates, "v2", name));
    const { docx, report } = lib.fromMarkdown(markdown, {
      reference,
      toc: true,
      pageNumbers: true,
    });
    assert.ok(docx instanceof Uint8Array && isZip(docx), name);
    assert.deepEqual(report.warnings, [], name);
    assert.ok(report.counts.tables > 0, name);
    assert.equal(lib.markdownStyles(docx).length, 41, name);
  }
});

test("options are optional and the result is deterministic for a given time", () => {
  const first = lib.fromMarkdown("# Title\n\nText.\n", { now: 1_700_000_000_000 });
  const second = lib.fromMarkdown("# Title\n\nText.\n", { now: 1_700_000_000_000 });
  assert.deepEqual(first.docx, second.docx);
  assert.ok(isZip(lib.fromMarkdown("plain").docx));
  assert.ok(isZip(lib.fromMarkdown("plain", { toc: undefined, pageNumbers: null, reference: undefined }).docx));
});

test("fields fill {{Name}} merge fields", () => {
  const { docx, report } = lib.fromHtml("<p>Dear <strong>{{Cli</strong>ent}}, {{ Ref }}{{Other}}</p>", {
    fields: { Client: "Jo", Ref: "" },
  });
  assert.deepEqual(report.fields, { filled: 2, left: ["Other"], refused: [] });
  assert.equal(lib.fromHtml("<p>x</p>").report.fields, null);
  assert.ok(isZip(docx));
});

test("images come from memory", () => {
  const { report } = lib.fromMarkdown("![Chart](./img/chart.png)\n", {
    images: { "img/chart.png": PNG },
  });
  assert.equal(report.counts.images, 1);
  assert.deepEqual(report.warnings, []);
  const byUrl = lib.fromMarkdown("![Chart](https://cdn.example/a/chart.png?v=2)\n", {
    images: { "https://cdn.example/a/chart.png?v=2": PNG },
  }).report;
  assert.equal(byUrl.counts.images, 1);
  const { docx } = lib.fromMarkdown("![Chart](img-123)\n", { images: { "img-123": PNG } });
  assert.ok(Buffer.from(docx).includes("word/media/image1.png"));
  assert.ok(!Buffer.from(docx).includes("word/media/image1.\u0000"));
  assert.deepEqual(byUrl.warnings, []);
  const missing = lib.fromMarkdown("![Chart](other.png)\n").report;
  assert.equal(missing.warnings[0].code, "image_not_found");
});

test("refusals throw structured errors", () => {
  assert.throws(
    () => lib.fromMarkdown("![x](missing.png)\n", { strict: true }),
    (err) =>
      err instanceof Error &&
      err.refusal === true &&
      err.reason === "markdown_not_faithful" &&
      err.limit === null &&
      /missing\.png was not supplied/.test(err.message),
  );
  assert.throws(
    () => lib.fromMarkdown("x", { nonsense: true }),
    (err) => err.code === "invalid_argument" && err.reason === "invalid_options",
  );
  assert.throws(
    () => lib.fromMarkdown("x", { pagenumbers: true }),
    (err) => /unknown option "pagenumbers"/.test(err.message),
  );
  assert.throws(
    () => lib.fromMarkdown("x", { styles: { not_a_role: "Normal" } }),
    (err) => err.code === "invalid_argument",
  );
});

test("the deepest nesting a source may have converts on the default stack under each profile", () => {
  const emphasis = (depth, inner) => "*a ".repeat(depth) + inner + " a*".repeat(depth);
  const quotes = (depth) => "> ".repeat(depth) + "b [^1] c\n\n[^1]: " + emphasis(depth - 1, "n") + "\n";
  const inline = (depth) =>
    emphasis(depth, "b [^1] [l*i*](https://example.com) c") + "\n\n[^1]: " + emphasis(depth, "n [l](https://example.org) m") + "\n";
  const html = (depth) => "<blockquote>".repeat(depth) + "<p>x</p>" + "</blockquote>".repeat(depth);
  for (const limits of ["default", "serverless"]) {
    for (const [convert, deepest, deeper] of [
      [lib.fromMarkdown, quotes(128), quotes(129)],
      [lib.fromMarkdown, inline(126), inline(127)],
      [lib.fromHtml, html(127), html(128)],
    ]) {
      assert.ok(isZip(convert(deepest, { limits }).docx));
      assert.throws(() => convert(deeper, { limits }), (err) => err.reason === "markdown_nesting_too_deep");
    }
  }
});

test("reference packages Word tolerates are read unless strictPackage", () => {
  const reference = readBytes(join(templates, "docx-template-missing-pandoc-styles.docx"));
  const { referenceSetAside } = lib.fromMarkdown("# Advice\n", { reference });
  assert.equal(referenceSetAside.length, 2);
  assert.throws(
    () => lib.fromMarkdown("# Advice\n", { reference, strictPackage: true }),
    (err) => err.reason === "zip_directory_data",
  );
});

test("the starter reference document round-trips", () => {
  const reference = lib.referenceDocument();
  assert.ok(isZip(reference));
  const roles = lib.markdownStyles(reference);
  assert.ok(roles.every((role) => role.style !== null));
  const { report } = lib.fromMarkdown("```\ncode\n```\n", { reference });
  assert.equal(report.styles.code_block.name, "Source Code");
  assert.match(lib.version(), /^\d+\.\d+\.\d+/);
});

test("contents page numbers and report.toc follow the fields filled in", () => {
  const filler = "Filler text that takes a full line of the page body here.\n\n".repeat(56);
  const source = `# Intro\n\nDear {{Client}},\n\n${filler}# Late\n\nEnd.\n`;
  const latePage = (fields) => {
    const { docx, report } = lib.fromMarkdown(source, { toc: true, fields });
    const xml = documentXml(docx);
    const rest = xml.slice(xml.indexOf(" PAGEREF late "));
    const number = rest.slice(rest.indexOf("<w:t>") + 5);
    return [number.slice(0, number.indexOf("<")), report.toc.pages, report.toc.entries];
  };
  assert.deepEqual(latePage({}), ["3", 3, 2]);
  assert.deepEqual(latePage({ Client: "Jo Smith of a long merge value ".repeat(12) }), ["4", 4, 2]);
});

test("editor HTML maps colours, alignment, spans, widths, images and page breaks", () => {
  const { docx, report } = lib.fromHtml(EDITOR_HTML, { images: LOGO });
  assert.deepEqual(report.warnings, []);
  assert.equal(report.counts.images, 1);
  const xml = documentXml(docx);
  for (const needle of [
    '<w:color w:val="DC2626"/>',
    'w:ascii="Courier New"',
    'w:fill="BBF7D0"',
    '<w:jc w:val="center"/>',
    '<w:gridSpan w:val="2"/>',
    '<w:vMerge w:val="restart"/>',
    '<w:vMerge/>',
    '<wp:extent cx="1905000" cy="762000"/>',
    'descr="Logo"',
    '<w:br w:type="page"/>',
  ]) {
    assert.ok(xml.includes(needle), needle);
  }
  assert.ok(!xml.includes(">Logo<"));
});

test("redact keeps input text out of warnings and errors", () => {
  const { report } = lib.fromHtml('<p><img src="https://x.example/client-name.png"></p><p style="line-height: 2">t</p>', {
    redact: true,
  });
  const text = JSON.stringify(report.warnings);
  assert.ok(text.includes("remote_image_skipped") && text.includes("html_style_dropped"), text);
  assert.ok(!text.includes("client-name") && !text.includes("line-height"), text);
  assert.throws(
    () => lib.fromMarkdown("![x](client-secret.png)\n", { strict: true, redact: true }),
    (err) => err.code === "unsupported_structure" && !err.message.includes("client-secret"),
  );
});

test("the serverless preset bounds input and the reference", () => {
  assert.throws(
    () => lib.fromMarkdown(OVER_BUDGET, { limits: "serverless" }),
    (err) => err.code === "resource_limit" && err.limit.limit === "max_source_bytes",
  );
  assert.ok(isZip(lib.fromMarkdown(OVER_BUDGET.slice(0, 1000), { limits: "serverless" }).docx));
  assert.throws(
    () => lib.fromMarkdown("a", { limits: "serverless", images: { a: new Uint8Array((12 << 20) + 1) } }),
    (err) => err.code === "resource_limit" && err.limit.limit === "max_input_bytes",
  );
  assert.throws(() => lib.fromMarkdown("a", { limits: "huge" }), (err) => err.code === "invalid_argument");
});

test("inspectReference reports the section, lifted branding and problems", () => {
  for (const name of readdirSync(join(templates, "v2")).filter((n) => n.endsWith(".docx"))) {
    const inspection = lib.inspectReference(readBytes(join(templates, "v2", name)), { pageNumbers: true });
    assert.equal(inspection.schema_version, 1, name);
    assert.equal(inspection.section.used, "last", name);
    assert.ok(inspection.section.text_width > 0, name);
    assert.ok(Array.isArray(inspection.problems), name);
  }
  const multi = lib.inspectReference(readBytes(join(templates, "v2", "multi-section-portrait-then-landscape.docx")));
  assert.equal(multi.section.page.orientation, "landscape");
  assert.ok(multi.problems.some((p) => p.code === "multiple_sections"));
  const legacy = lib.inspectReference(readBytes(join(templates, "v2", "compat-word2003-legacy.docx")));
  assert.ok(legacy.problems.some((p) => p.code === "old_compatibility_mode"));
});

test("the contents report shows computed page numbers unless tocNumbers is false", () => {
  const markdown = "# One\n\nText.\n\n\\newpage\n\n# Two\n\n\\newpage\n\n\\newpage\n\n# Three\n";
  const { report } = lib.fromMarkdown(markdown, { toc: true });
  assert.deepEqual(report.toc, { entries: 3, pages: 5, missing_fonts: [], missing_font_candidates: [], embedded_fonts: [], alt_name_fonts: [] });
  assert.equal(lib.fromMarkdown(markdown, { toc: true, tocNumbers: false }).report.toc, null);
});

test("headings without text get no contents entry", () => {
  const { report } = lib.fromHtml("<h2>A</h2><p>x</p><h1></h1><h2>B</h2><p>y</p>", { toc: true });
  assert.equal(report.toc.entries, 2);
});

test("oversized inputs are refused before they are copied in", () => {
  const big = new Uint8Array(512 << 20);
  const before = process.memoryUsage().rss;
  const tooBig = (err) => err.code === "resource_limit" && err.limit.limit === "max_archive_bytes";
  assert.throws(() => lib.fromMarkdown("x", { limits: "serverless", reference: big }), tooBig);
  assert.throws(() => lib.fromHtml("x", { limits: "serverless", reference: big }), tooBig);
  assert.throws(() => lib.inspectReference(big, { limits: "serverless" }), tooBig);
  assert.throws(() => lib.markdownStyles(big, undefined, { limits: "serverless" }), tooBig);
  assert.throws(
    () => lib.fromMarkdown("x", { limits: "serverless", images: { a: big } }),
    (err) => err.code === "resource_limit" && err.limit.limit === "max_input_bytes",
  );
  assert.ok(process.memoryUsage().rss - before < 256 << 20, "the reference was copied");
  assert.throws(
    () => lib.fromMarkdown(OVER_BUDGET, { limits: "serverless", redact: true }),
    (err) => err.limit.limit === "max_source_bytes",
  );
  assert.throws(() => lib.fromMarkdown(42), (err) => err.code === "invalid_argument" && err.reason === "invalid_source");
  assert.throws(() => lib.fromMarkdown("x", { limits: 1 }), (err) => err.reason === "invalid_options");
});

test("markdownStyles takes the limits and strictPackage options", () => {
  const reference = readBytes(join(templates, "docx-template-missing-pandoc-styles.docx"));
  assert.equal(lib.markdownStyles(reference, undefined, { limits: "serverless" }).length, 41);
  assert.throws(
    () => lib.markdownStyles(reference, undefined, { strictPackage: true }),
    (err) => err.reason === "zip_directory_data",
  );
  const mapped = lib.markdownStyles(undefined, { code_block: "Normal" }, { styles: { code_block: "Title" } });
  assert.equal(mapped.find((role) => role.role === "code_block").style.name, "Normal");
  assert.throws(() => lib.markdownStyles(undefined, undefined, { limits: "huge" }), (err) => err.code === "invalid_argument");
});

test("now must be a time from 1970 to the year 9999 in milliseconds", () => {
  for (const now of [NaN, Infinity, -Infinity, -1, 253402300800000, 1e300]) {
    assert.throws(
      () => lib.fromMarkdown("x", { now }),
      (err) => err instanceof Error && err.code === "invalid_argument" && err.reason === "invalid_options",
      String(now),
    );
  }
  assert.throws(() => lib.fromMarkdown("x", { now: "today" }), (err) => err.reason === "invalid_options");
  assert.ok(isZip(lib.fromMarkdown("x", { now: 0 }).docx));
  assert.ok(isZip(lib.fromMarkdown("x", { now: 253402300799999 }).docx));
});

const tiptap = (name) => readFileSync(join(root, "tests", "fixtures", "markdown", "tiptap", name), "utf8");

test("TipTap JSON renders the same document as the editor's HTML", () => {
  const options = { images: { "https://store.example/logo.png?token=t": PNG, "https://store.example/seal.png?token=s": PNG }, now: 1_700_000_000_000 };
  const fromText = lib.fromJson(tiptap("core.json"), options);
  const fromObject = lib.fromJson(JSON.parse(tiptap("core.json")), options);
  const fromHtml = lib.fromHtml(tiptap("core.html"), options);
  assert.deepEqual(fromText.report.warnings, []);
  assert.deepEqual(fromText.report.counts, fromHtml.report.counts);
  assert.equal(documentXml(fromText.docx), documentXml(fromHtml.docx));
  assert.deepEqual(fromObject.docx, fromText.docx);
  assert.deepEqual(lib.fromTiptap(tiptap("core.json"), options).docx, fromText.docx);
  const xml = documentXml(fromText.docx);
  for (const needle of ['<w:color w:val="DC2626"/>', 'w:fill="BBF7D0"', '<w:highlight w:val="yellow"/>', '<w:jc w:val="both"/>', '<w:gridSpan w:val="2"/>', 'descr="Logo"']) {
    assert.ok(xml.includes(needle), needle);
  }
});

test("TipTap JSON reports what has no Word equivalent and refuses what is not a document", () => {
  const { docx, report } = lib.fromJson(tiptap("extras.json"));
  const xml = documentXml(docx);
  assert.ok(xml.includes("@Jane") && xml.includes(":rocket:") && xml.includes("<m:oMath"), xml);
  assert.deepEqual(report.warnings.map((w) => w.code), ["tiptap_node_dropped"]);
  assert.ok(report.warnings[0].message.includes("emoji"));
  assert.throws(
    () => lib.fromJson('{"type":"paragraph"}'),
    (err) => err.code === "invalid_argument" && err.reason === "tiptap_json_invalid",
  );
  assert.throws(() => lib.fromJson("{not json"), (err) => err.reason === "tiptap_json_invalid");
  assert.throws(() => lib.fromJson(42), (err) => err.reason === "invalid_source");
  assert.throws(
    () => lib.fromJson(OVER_BUDGET, { limits: "serverless" }),
    (err) => err.code === "resource_limit" && err.limit.limit === "max_source_bytes",
  );
});


const trapping = trappingFor(lib);
const trapInside = () => lib.fromHtml("<p>x</p>", trapping);
const sample = () => lib.fromHtml(EDITOR_HTML, { images: LOGO, now: 1_700_000_000_000 }).docx;

test("a trap replaces the instance and the next call runs on a fresh one", () => {
  const baseline = sample();
  const poisoned = wasmOf(lib);
  assert.ok(poisoned.memory.buffer.byteLength > freshSize, "the conversion grew the memory");
  assert.throws(trapInside, (err) => err instanceof WebAssembly.RuntimeError && err.code === undefined);
  assert.notEqual(wasmOf(lib), poisoned);
  assert.equal(wasmOf(lib).memory.buffer.byteLength, freshSize);
  assert.deepEqual(sample(), baseline);
  for (const call of [
    () => lib.fromMarkdown("x", trapping),
    () => lib.fromJson('{"type":"doc"}', trapping),
    () => lib.fromTiptap('{"type":"doc"}', trapping),
    () => lib.inspectReference(new Uint8Array(4), trapping),
    () => lib.markdownStyles(undefined, undefined, trapping),
  ]) {
    const before = wasmOf(lib);
    assert.throws(call, WebAssembly.RuntimeError);
    assert.notEqual(wasmOf(lib), before);
  }
  const marked = wasmOf(lib);
  assert.throws(() => marked.__wbindgen_malloc(0xfffffff0, 1), WebAssembly.RuntimeError);
  assert.notEqual(wasmOf(lib), marked);
  assert.deepEqual(sample(), baseline);
});

test("an error docrs reports leaves the instance in place", () => {
  const instance = wasmOf(lib);
  assert.throws(() => lib.fromMarkdown("x", { nonsense: true }), (err) => err.code === "invalid_argument");
  assert.throws(() => lib.fromMarkdown("![x](missing.png)\n", { strict: true }), (err) => err.refusal === true);
  assert.throws(() => lib.fromMarkdown(OVER_BUDGET, { limits: "serverless" }), (err) => err.code === "resource_limit");
  assert.throws(() => lib.inspectReference(new Uint8Array([1, 2, 3, 4])), (err) => err.code === "malformed_package");
  assert.equal(wasmOf(lib), instance);
});

test("any exception that unwinds through the module replaces the instance", () => {
  const recurse = () => recurse() + 1;
  const boom = new Error("boom");
  for (const [getter, expected] of [
    [recurse, (err) => err instanceof RangeError && /call stack/.test(err.message)],
    [() => { throw boom; }, (err) => err === boom],
  ]) {
    const before = wasmOf(lib);
    assert.throws(() => lib.fromHtml("<p>x</p>", { images: { get "a.png"() { return getter(); } } }), expected);
    assert.notEqual(wasmOf(lib), before);
  }
  assert.ok(isZip(lib.fromHtml("<p>x</p>").docx));
});

test("a few hundred traps leave memory flat and the replaced instances unreachable", async () => {
  const baseline = sample();
  const replaced = [];
  for (let i = 0; i < 300; i++) {
    replaced.push(new WeakRef(wasmOf(lib).memory));
    assert.throws(trapInside, WebAssembly.RuntimeError);
    assert.equal(wasmOf(lib).memory.buffer.byteLength, freshSize, `trap ${i}`);
  }
  assert.deepEqual(sample(), baseline);
  await timers.setImmediate();
  collect();
  await timers.setImmediate();
  collect();
  const alive = replaced.filter((ref) => ref.deref() !== undefined).length;
  assert.ok(alive <= 3, `${alive} of ${replaced.length} replaced instances are still reachable`);
});

test("the WebAssembly module stays within its 3.95 MB budget", () => {
  const wasm = readFileSync(join(pkg, "docrs_bg.wasm"));
  const gzip = require("node:zlib").gzipSync(wasm, { level: 9 }).length;
  assert.ok(wasm.length <= 3_950_000, `docrs_bg.wasm is ${wasm.length} bytes (${gzip} gzipped)`);
});

const declared = [...readFileSync(join(pkg, "docrs.d.ts"), "utf8").matchAll(/^export function (\w+)\(/gm)]
  .map((m) => m[1])
  .filter((name, at, names) => names.indexOf(name) === at)
  .sort();

test("the entry point exports every function the typings declare, to import and require() alike", async () => {
  assert.ok(declared.includes("fromHtml") && declared.includes("fromJson"));
  assert.deepEqual(namedExports(lib), declared);
  assert.equal(lib.__esModule, true);
  const esm = await import(pathToFileURL(require.resolve(pkg)).href);
  assert.deepEqual(Object.keys(esm).sort(), [...declared, "default"].sort());
  assert.equal(esm.fromHtml, lib.fromHtml, "require() and import share one module");
  assert.deepEqual(Object.keys(esm.default).sort(), declared);
  for (const key of declared) assert.equal(esm.default[key], esm[key], key);
});

test("the package is ESM-only, for Node 20.19+ and 22.12+", () => {
  const manifest = JSON.parse(readFileSync(join(pkg, "package.json"), "utf8"));
  assert.equal(manifest.type, "module");
  assert.deepEqual(manifest.exports["."], { types: "./docrs.d.ts", default: "./index.js" });
  assert.equal(manifest.engines.node, ">=20.19 <21 || >=22.12");
  for (const file of ["index.js", "runtime.js"]) {
    assert.doesNotMatch(readFileSync(join(pkg, file), "utf8"), /\b(module\.exports|exports\.\w+\s*=)/, file);
  }
});

function consumerWithPackage(files) {
  const dir = mkdtempSync(join(tmpdir(), `docrs-consumer-`));
  mkdirSync(join(dir, "node_modules"));
  symlinkSync(pkg, join(dir, "node_modules", name), "dir");
  for (const [file, source] of Object.entries(files)) writeFileSync(join(dir, file), source);
  return dir;
}

test("CommonJS and ES module consumers load it by name, named or by default, and get the same instance", () => {
  const check = `
    const names = Object.keys(lib).filter((key) => key !== "default" && key !== "__esModule").sort();
    const { docx } = lib.fromHtml("<p>x</p>");
    out({
      names,
      defaults: Object.keys(docrs).sort(),
      zip: docx[0] === 0x50 && docx[1] === 0x4b,
      version: docrs.version(),
      same: other.fromHtml === lib.fromHtml && docrs.fromHtml === lib.fromHtml,
    });
  `;
  const out = "const out = (value) => process.stdout.write(JSON.stringify(value));";
  const dir = consumerWithPackage({
    "package.json": JSON.stringify({ name: "consumer", private: true }),
    "required.cjs": `${out}
      const lib = require(${JSON.stringify(name)});
      const { fromHtml } = require(${JSON.stringify(name)});
      if (fromHtml !== lib.fromHtml) throw new Error("two module instances");
      const interop = (m) => (m && m.__esModule ? m : { default: m });
      import(${JSON.stringify(name)}).then((other) => {
        const docrs = other.default;
        if (interop(lib).default !== docrs) throw new Error("esModuleInterop misses the default export");
        ${check}
      });`,
    "imported.mjs": `${out}
      import docrs, * as lib from ${JSON.stringify(name)};
      import { createRequire } from "node:module";
      const other = createRequire(import.meta.url)(${JSON.stringify(name)});
      ${check}`,
  });
  for (const script of ["required.cjs", "imported.mjs"]) {
    const result = JSON.parse(execFileSync(process.execPath, [join(dir, script)], { cwd: dir, encoding: "utf8" }));
    assert.deepEqual(result, { names: declared, defaults: declared, zip: true, version: lib.version(), same: true }, script);
  }
});

test("the typings resolve named, namespace, default and type imports under NodeNext, Bundler and CommonJS", { skip: process.env.DOCRS_TSC ? false : "set DOCRS_TSC to a tsc binary" }, async () => {
  const source = `import docrs from ${JSON.stringify(name)};
import * as namespace from ${JSON.stringify(name)};
import { fromHtml, version } from ${JSON.stringify(name)};
import type { DocumentCliError } from ${JSON.stringify(name)};
declare const error: DocumentCliError;
const code: string = error.code;
const v: string = version();
const bytes: Uint8Array = fromHtml("<p>x</p>").docx;
const same: typeof fromHtml = docrs.fromHtml;
const also: typeof fromHtml = namespace.default.fromHtml;
// @ts-expect-error the default export holds the functions, not itself
docrs.default;
void v; void bytes; void same; void also; void code;
`;
  const consumers = {
    "nodenext-module": { packageType: "module" },
    "nodenext-commonjs": { packageType: "commonjs" },
    bundler: { compilerOptions: { module: "preserve", moduleResolution: "bundler" } },
    "commonjs-interop": { compilerOptions: { module: "commonjs", moduleResolution: "node10", esModuleInterop: true } },
  };
  for (const [consumer, options] of Object.entries(consumers)) {
    await compile(packaged, `consumer-${consumer}`, ["es2022"], source, options);
  }
});
