"use strict";
// docrs-wasm: the conversions to .docx.
const runtime = require("./runtime.js");

const NAMES = [
  "fromHtml",
  "fromJson",
  "fromMarkdown",
  "fromTiptap",
  "inspectReference",
  "markdownStyles",
  "referenceDocument",
  "start",
  "version",
];

const { guarded, wasm } = runtime(NAMES);

// One assignment per name: Node reads the named exports of a CommonJS
// module from its source.
exports.fromHtml = guarded("fromHtml");
exports.fromJson = guarded("fromJson");
exports.fromMarkdown = guarded("fromMarkdown");
exports.fromTiptap = guarded("fromTiptap");
exports.inspectReference = guarded("inspectReference");
exports.markdownStyles = guarded("markdownStyles");
exports.referenceDocument = guarded("referenceDocument");
exports.start = guarded("start");
exports.version = guarded("version");

// For tests and diagnostics; not part of the documented interface.
Object.defineProperty(exports, "__wasm", { get: wasm });
