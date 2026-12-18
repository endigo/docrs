const build = new URL(import.meta.url).search;
const pdfrs = await import(`./pdfrs/index.js${build}`);

let reference;
let fonts = null;
let images = {};

const plain = (error) => ({
  message: error?.message ?? String(error),
  code: error?.code ?? null,
  reason: error?.reason ?? null,
  details: error?.details ?? null,
  file: error?.file ?? null,
});

const handlers = {
  hello: () => ({ version: pdfrs.version() }),

  starter: () => ({ docx: pdfrs.referenceDocument() }),

  reference({ bytes }) {
    if (bytes === null) {
      reference = undefined;
      return { inspect: null };
    }
    const inspect = pdfrs.inspectReference(bytes);
    reference = bytes;
    return { inspect };
  },

  fonts({ files, aliases }) {
    const next = files.length === 0 ? null : pdfrs.loadFonts(files, { aliases });
    fonts?.free();
    fonts = next;
    return { faces: fonts?.faces ?? [] };
  },

  images({ files }) {
    images = Object.fromEntries(files.map(({ name, bytes }) => [name, bytes]));
    return {};
  },

  convert({ format, source, toc, pageNumbers, pdf: wantPdf }) {
    const started = performance.now();
    const options = { reference, images, toc, pageNumbers };
    const convert = format === "html" ? pdfrs.fromHtml : pdfrs.fromMarkdown;
    const needed = pdfrs.usedFonts({ [format]: source, ...options });
    let converted = null;
    let pdfError = null;
    if (wantPdf && (fonts !== null || needed.length === 0)) {
      try {
        converted = convert(source, { ...options, fonts: fonts ?? undefined, pdf: true });
      } catch (error) {
        pdfError = plain(error);
      }
    }
    converted ??= convert(source, options);
    const { docx, report, pdf = null, pdfReport = null } = converted;
    return { docx, report, pdf, pdfReport, pdfError, needed, ms: performance.now() - started };
  },
};

self.onmessage = ({ data: { id, kind, payload } }) => {
  try {
    const result = handlers[kind](payload ?? {});
    const transfer = [result?.docx, result?.pdf].filter(Boolean).map((bytes) => bytes.buffer);
    self.postMessage({ id, ok: true, result }, transfer);
  } catch (error) {
    self.postMessage({ id, ok: false, error: plain(error) });
  }
};

self.postMessage({ ready: true });
