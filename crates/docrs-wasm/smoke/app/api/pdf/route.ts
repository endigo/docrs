export async function GET() {
  const { fromHtml, version } = await import("pdfrs-wasm");
  return Response.json({ version: version(), zip: fromHtml("<p>x</p>").docx[0] === 0x50 });
}
