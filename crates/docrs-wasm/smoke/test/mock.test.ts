import { expect, test, vi } from "vitest";

vi.mock("docrs-wasm", async (importOriginal) => ({
  ...(await importOriginal<typeof import("docrs-wasm")>()),
  version: () => "mocked",
}));
vi.mock("pdfrs-wasm", async (importOriginal) => ({
  ...(await importOriginal<typeof import("pdfrs-wasm")>()),
  version: () => "mocked",
}));

test.each(["docrs-wasm", "pdfrs-wasm"])("%s mocks over its original exports", async (name) => {
  const lib: typeof import("docrs-wasm") = await import(name);
  expect(lib.version()).toBe("mocked");
  expect(lib.fromHtml("<p>x</p>").docx.subarray(0, 2)).toEqual(new Uint8Array([0x50, 0x4b]));
  expect(lib.referenceDocument().subarray(0, 2)).toEqual(new Uint8Array([0x50, 0x4b]));
});
