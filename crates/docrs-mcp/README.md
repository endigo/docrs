# docrs-mcp

An [MCP](https://modelcontextprotocol.io) server that lets an agent build Word and PDF documents the way it edits code: add a piece, look at the page, change a line, look again, and check the result before handing it over. It runs on your computer over standard input and output, and needs no Word, office suite or network.

**Experimental:** tool names, options and results may change.

## Set up

Build it from this repository (Rust 1.92 or newer):

```bash
cargo install --path crates/docrs-mcp --locked
```

Then add it to your MCP client's configuration:

```json
{
  "mcpServers": {
    "docrs": {
      "command": "docrs-mcp",
      "args": ["--root", "/path/to/your/documents"]
    }
  }
}
```

`--root` is the only directory the server reads and writes (default: the directory it is started in). `--font-dir DIR` adds font files for PDFs.

## Tools

| Tool | What it does |
| -- | -- |
| `create_document` | Starts a document: makes a `.docx`, a PDF or both from Markdown, HTML or TipTap JSON, in the style of a Word template if you give one, and reports what was left out or changed |
| `read_document` | Gives the current text as numbered blocks (paragraphs, headings, tables) with their page and style, and the headers, footers and notes |
| `add_content` | Adds paragraphs, headings, lists, tables or pictures at the end, or before or after a block |
| `replace_text` | Changes words in place and keeps their formatting |
| `replace_content` | Replaces one or more blocks with new Markdown or HTML |
| `move_content` | Moves one or more blocks to another place, exactly as they are |
| `delete_content` | Deletes one or more blocks |
| `edit_table` | Sets a cell, adds a row or deletes a row |
| `undo_edit` | Takes back the last change, as many times as needed |
| `save_as` | Writes a Word file as a PDF, or a copy to work on |
| `view_pages` | Draws pages of a `.docx` or PDF as images, so the agent sees the result |
| `check_document` | Gives a verdict of pass, warn or fail: the file opens, heading levels, leftover placeholders, what a PDF leaves out, blank or nearly empty pages, text off the page, plus the texts and page limit you expect |
| `inspect_template` | Shows which styles, headers and footers a template supplies, and its problems |

## How editing works

- Every edit saves the Word file, redraws the PDF made from it and returns the blocks around the change and a picture of the page.
- A block is named by its text. When the text is missing or is in more than one place, nothing changes and the answer says where it was found.
- In HTML, colour, font and size go on a `<span>` around the text, and alignment on the paragraph, heading or cell. Other CSS is left out, and the answer says so.
- A table of contents follows the headings, page numbers included.
- **A PDF is edited through its Word version,** because a PDF holds no paragraphs. The server keeps that version for PDFs it made in the same session, even when only a PDF was asked for. A PDF from elsewhere, or from an earlier session, cannot be edited: edit its Word file and write the PDF again with `save_as`.
- `undo_edit` works within a session, up to 50 steps per document, and not past a change made by another program.

## Good to know

- **Your files:** the server does not replace or edit a file it did not make in the same session, unless the agent passes `overwrite: true`. `create_document` never replaces the source or the template. Links that lead out of `--root` are refused.
- **Pages:** a Word file is drawn by docrs. Word may break lines and pages slightly differently ([how close it is](../../docs/compatibility.md#pdf-export-against-word-for-mac)).
- **Fonts:** PDFs use the fonts installed on the computer. Carlito, Caladea and Cousine are built in and stand in for Calibri, Cambria and Courier New when those are missing; the report says so.
- **Checks:** a pass does not replace looking at the pages. A PDF made in the session is checked through its Word version. For any other PDF, `check_document` sees only the pages, not the text.

MIT licensed. The built-in fonts are under the SIL Open Font License 1.1 (`fonts/`).
