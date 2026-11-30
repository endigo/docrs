// Node tests of docrs-wasm beside test.mjs: nothing of PDF output or font
// sets is exported, accepted or typed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { compile, load, namedExports } from "./test-support.mjs";

const packaged = load("pkg");
const { pkg, lib } = packaged;

test("no PDF or font export exists", () => {
  assert.equal(packaged.name, "docrs-wasm");
  assert.deepEqual(namedExports(lib), [
    "fromHtml",
    "fromJson",
    "fromMarkdown",
    "fromTiptap",
    "inspectReference",
    "markdownStyles",
    "referenceDocument",
    "start",
    "version",
  ]);
  for (const file of ["docrs.d.ts", "docrs.js", "index.js", "runtime.js"]) {
    assert.doesNotMatch(readFileSync(join(pkg, file), "utf8"), /toPdf|usedFonts|loadFont|FontSet|FontCache|pdfReport/i, file);
  }
});

test("pdf, docx and fonts are unknown options, and errors have no details", () => {
  const unknown = (name) => (err) =>
    err.code === "invalid_argument" &&
    err.reason === "invalid_options" &&
    err.message === `unknown option "${name}"` &&
    !("details" in err);
  for (const [name, value] of [["pdf", true], ["pdf", undefined], ["docx", false], ["fonts", {}], ["fonts", undefined]]) {
    assert.throws(() => lib.fromHtml("<p>x</p>", { [name]: value }), unknown(name), name);
    assert.throws(() => lib.inspectReference(lib.referenceDocument(), { [name]: value }), unknown(name), name);
    assert.throws(() => lib.markdownStyles(undefined, undefined, { [name]: value }), unknown(name), name);
  }
});

const tsc = { skip: process.env.DOCRS_TSC ? false : "set DOCRS_TSC to a tsc binary" };

test("the typings compile against a consumer, without the DOM lib", tsc, () =>
  compile(
    packaged,
    "consumer",
    ["es2022"],
    `import { fromHtml, fromJson, fromMarkdown, fromTiptap, inspectReference, markdownStyles, referenceDocument, version, type DocumentCliError, type FromMarkdownOptions, type FromMarkdownResult, type MarkdownReport, type ReferenceInspection, type RoleStyle } from "docrs-wasm";
const options: FromMarkdownOptions = { reference: referenceDocument(), toc: true, limits: "serverless", fields: { a: "b" } };
const results: FromMarkdownResult[] = [fromMarkdown("# A", options), fromHtml("<p>x</p>"), fromJson({ type: "doc" }, options), fromTiptap("{}")];
const report: MarkdownReport = results[0].report;
const inspection: ReferenceInspection = inspectReference(new Uint8Array(4), options);
const roles: RoleStyle[] = markdownStyles(undefined, { code_block: "Normal" }, options);
const library: string = version();
declare const error: DocumentCliError;
// @ts-expect-error no PDF in docrs-wasm
fromHtml("<p>x</p>", { pdf: true });
// @ts-expect-error no font sets in docrs-wasm
fromMarkdown("# A", { fonts: undefined });
// @ts-expect-error errors carry no details
error.details;
// @ts-expect-error a conversion has no pdf
results[0].pdf;
void report; void inspection; void roles; void library;
`,
  ),
);

test("toPdf is not typed", tsc, async () => {
  await assert.rejects(
    compile(packaged, "no-pdf", ["es2022"], `import { toPdf } from "docrs-wasm";\nvoid toPdf;\n`),
    /has no exported member 'toPdf'/,
  );
});
