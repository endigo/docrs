# 0062. The MCP server confines files and draws pages in a child process

- Status: Accepted
- Date: 2026-12-19

## Context

`docrs-mcp` lets an agent create documents and look at them. The agent chooses the paths, may act on text it read elsewhere, and may open a PDF from anyone. The PDF renderer can take unbounded time or memory on a hostile file, and needs a newer Rust than the library.

## Decision

- Every path is resolved, links included, and must lie inside `--root`. An existing file is replaced only when this session wrote it or the call passes `overwrite`; the source and the template never are.
- Files are written only after every output of the call has been made.
- Pages are drawn by the same program started again as a child process, which is stopped after 30 seconds.
- The server is a crate of its own with its own minimum Rust version. `docrs` and `docrs-cli` do not depend on the renderer.
- Carlito, Caladea and Cousine are built in, so a PDF can be made without installed fonts. Installed fonts are preferred.

## Consequences

A renderer crash or hang fails one call, not the session. The child's memory is not capped. Pages can differ between computers with different fonts; the report names each substitution.

## Code

- `crates/docrs-mcp/src/paths.rs`: `Workspace`
- `crates/docrs-mcp/src/render.rs`: `worker`, `pages`
- `crates/docrs-mcp/src/fonts.rs`: `Fonts::for_used`
