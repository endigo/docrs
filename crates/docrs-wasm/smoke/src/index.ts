import type { DocumentCliError } from "docrs-wasm";

const docrs = await import("docrs-wasm");
const pdfrs = await import("pdfrs-wasm");

const isZip = (bytes: Uint8Array) => bytes[0] === 0x50 && bytes[1] === 0x4b;
for (const lib of [docrs, pdfrs]) {
  if (!isZip(lib.fromHtml("<p>x</p>").docx) || !isZip(lib.referenceDocument())) throw new Error("not a .docx");
}
try {
  docrs.fromMarkdown("x", JSON.parse('{ "nonsense": true }'));
  throw new Error("an unknown option was accepted");
} catch (error) {
  if ((error as DocumentCliError).code !== "invalid_argument") throw error;
}
console.log(JSON.stringify({ docrs: docrs.version(), pdfrs: pdfrs.version() }));
