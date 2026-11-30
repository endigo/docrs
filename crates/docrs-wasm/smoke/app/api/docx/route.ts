export async function GET() {
  const { fromHtml, version } = await import("docrs-wasm");
  return Response.json({ version: version(), zip: fromHtml("<p>x</p>").docx[0] === 0x50 });
}
