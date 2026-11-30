// docrs-wasm: the conversions to .docx.
import runtime from "./runtime.js";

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

export const fromHtml = guarded("fromHtml");
export const fromJson = guarded("fromJson");
export const fromMarkdown = guarded("fromMarkdown");
export const fromTiptap = guarded("fromTiptap");
export const inspectReference = guarded("inspectReference");
export const markdownStyles = guarded("markdownStyles");
export const referenceDocument = guarded("referenceDocument");
export const start = guarded("start");
export const version = guarded("version");

export default {
  fromHtml,
  fromJson,
  fromMarkdown,
  fromTiptap,
  inspectReference,
  markdownStyles,
  referenceDocument,
  start,
  version,
};

// For tests; a symbol, not an export, so the namespace holds the documented names only.
Object.defineProperty(version, Symbol.for("docrs.wasm"), { get: wasm });
