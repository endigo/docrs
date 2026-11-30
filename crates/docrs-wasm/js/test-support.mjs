// What the package tests share. The package under test is the built one in
// DOCRS_WASM_PKG, or the default each test file passes to `load`.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import v8 from "node:v8";
import vm from "node:vm";

export const here = dirname(fileURLToPath(import.meta.url));
export const root = join(here, "..", "..", "..");
export const require = createRequire(import.meta.url);

export function load(built) {
  const pkg = process.env.DOCRS_WASM_PKG ?? join(here, "..", built);
  return { pkg, lib: require(pkg), name: require(join(pkg, "package.json")).name };
}

export const wasmOf = (lib) => lib.version[Symbol.for("docrs.wasm")];

// require() of an ES module with a default export adds `__esModule`, as Node does for interop.
export const namedExports = (lib) => Object.keys(lib).filter((key) => key !== "default" && key !== "__esModule").sort();

export const templates = join(root, "tests", "fixtures", "markdown", "templates");
export const readBytes = (path) => new Uint8Array(readFileSync(path));
export const isZip = (bytes) => bytes[0] === 0x50 && bytes[1] === 0x4b;

// A 3×2 PNG at 150 dpi.
export const PNG = Uint8Array.from(
  Buffer.from(
    "89504e470d0a1a0a0000000d49484452000000030000000208020000001216f14d0000000970485973000017120000171201679fd2520000000b49444154789c6360800100000a00017f80745e0000000049454e44ae426082",
    "hex",
  ),
);

export const LOGO = { "https://store.example/logo.png?token=t": PNG };
// A source one byte over the serverless budget (384 KiB).
export const OVER_BUDGET = "x".repeat((384 << 10) + 1);

// The editor HTML contract (the shapes a rich-text editor emits), synthetic.
export const EDITOR_HTML =
  '<h2 style="text-align: center;">Advice</h2>' +
  '<p><span style="color: #dc2626;">red</span> <span style="font-family: &quot;Courier New&quot;, monospace;">mono</span> ' +
  '<mark data-color="#bbf7d0" style="background-color: #bbf7d0; color: inherit;">green</mark></p><p></p>' +
  '<table style="width: 520px;"><colgroup><col style="width: 240px;"><col style="width: 140px;"><col style="width: 140px;"></colgroup><tbody>' +
  '<tr><th colwidth="240"><p>Product</p></th><th colspan="2" colwidth="140,140"><p>Both</p></th></tr>' +
  '<tr><td rowspan="2" colwidth="240"><p>Two rows</p></td><td colwidth="140"><p style="text-align: right;">$1</p></td><td colwidth="140"><p>x</p></td></tr>' +
  '<tr><td colwidth="140"><p>y</p></td><td colwidth="140"><p>z</p></td></tr></tbody></table>' +
  '<div data-image-align="right" style="text-align: right;"><img src="https://store.example/logo.png?token=t" alt="Logo" width="200" height="80"></div>' +
  '<div data-page-break="" class="rich-text-page-break not-prose"></div><h2>After</h2>';

export const documentXml = (docx) => {
  const { inflateRawSync } = require("node:zlib");
  const buf = Buffer.from(docx);
  let at = buf.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  const entries = buf.readUInt16LE(at + 10);
  let p = buf.readUInt32LE(at + 16);
  for (let i = 0; i < entries; i++) {
    const method = buf.readUInt16LE(p + 10);
    const size = buf.readUInt32LE(p + 20);
    const nameLen = buf.readUInt16LE(p + 28);
    const extra = buf.readUInt16LE(p + 30);
    const comment = buf.readUInt16LE(p + 32);
    const local = buf.readUInt32LE(p + 42);
    const name = buf.toString("utf8", p + 46, p + 46 + nameLen);
    if (name === "word/document.xml") {
      const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28);
      const data = buf.subarray(start, start + size);
      return (method === 8 ? inflateRawSync(data) : data).toString("utf8");
    }
    p += 46 + nameLen + extra + comment;
  }
  throw new Error("no word/document.xml");
};

// A trap the way a panic ends (the allocator asked for more than the address
// space holds), raised inside a call while the conversion reads the options.
export const trappingFor = (lib) => ({
  images: {
    get "a.png"() {
      wasmOf(lib).__wbindgen_malloc(0xfffffff0, 1);
      return PNG;
    },
  },
});

v8.setFlagsFromString("--expose-gc");
export const collect = vm.runInNewContext("gc");

// A consumer project around the installed package: `lib` its TypeScript libs.
export async function compile({ pkg, name: packageName }, name, lib, source, { packageType, compilerOptions } = {}) {
  const dir = mkdtempSync(join(tmpdir(), `docrs-${name}-`));
  mkdirSync(join(dir, "node_modules"));
  symlinkSync(pkg, join(dir, "node_modules", packageName), "dir");
  writeFileSync(
    join(dir, "tsconfig.json"),
    JSON.stringify({
      compilerOptions: { strict: true, noEmit: true, module: "nodenext", moduleResolution: "nodenext", target: "es2022", lib, types: [], ...compilerOptions },
      files: ["consumer.ts"],
    }),
  );
  if (packageType !== undefined) {
    writeFileSync(join(dir, "package.json"), JSON.stringify({ name: "consumer", private: true, type: packageType }));
  }
  writeFileSync(join(dir, "consumer.ts"), source);
  try {
    execFileSync(process.env.DOCRS_TSC, ["-p", dir], { stdio: "pipe" });
  } catch (err) {
    assert.fail(`${name}: ${err.stdout}`);
  }
}

const tsc = { skip: process.env.DOCRS_TSC ? false : "set DOCRS_TSC to a tsc binary" };
