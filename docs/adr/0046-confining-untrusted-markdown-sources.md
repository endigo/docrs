# 0046. Confining untrusted Markdown sources

- Status: Accepted
- Date: 2026-12-03

## Context

The source decides which images and links the output carries.

Markdown, HTML, editor JSON, images and ZIP archives come from untrusted callers. Tests pin depth costs, decompression and LZW bombs, path handling and archive irregularities.

## Decision

- Links are kept only for `http`, `https`, `mailto`, `tel` and relative references. A colon before the first `/`, `?` or `#` starts some other scheme, and a leading `//` or `\\` names a network host. Neither is linked.
- Images come from the `images` map, then `data:` URIs, then files inside `resource_dir`. Remote URLs are never fetched, and nothing is read without `resource_dir` (or on WebAssembly). Absolute paths, drive and UNC prefixes, `file:` URLs and `..` above the directory are refused before the file system is asked. What is left is canonicalised and must stay inside the directory. "Missing" versus "outside" is decided from the nearest existing ancestor, so warnings never reveal whether a file outside exists. Warnings quote the reference as written.
- No picture larger than the document's `max_part_bytes` is taken. Whether a missing image reads as "missing" or "outside" comes from its nearest existing ancestor, so past a symbolic link leading out of the directory every path is "outside" and the warnings never reveal whether a file outside exists.

### Hostile input: no panics, no recursion, typed refusals, no file-system probing

- Nothing may panic; damaged inputs are drawn or refused with a typed error.
- Deep markup is walked without recursion; tests run on 2 MB threads so a recursive regression overflows loudly.
- Nesting depth is one budget shared by Markdown, HTML blocks, math and image descriptions; each construct's per-level cost is fixed (e.g. three elements per nested table, 42 roots fit).
- Image paths: `..` is refused before the file system is asked; linked directories do not reveal whether a file exists outside; warnings quote the reference as written, never a resolved path, OS error or data: URI; control characters are stripped from addresses; other URL schemes are the caller's to vet.
- Archives: a member lying about its size is malformed; an honest one over budget is a policy refusal; scratch members and directory entries Word opens are refused by default by the guarded reader (set aside only for reference documents); an unchanged save still writes a clean archive.
- Image bombs (LZW chains, 65,535^2 RGBA claims, tiny crop shares) are refused by budget before allocation.

## Consequences

Callers must point `resource_dir` only at directories whose every picture may ship.

Security properties are explicit and tested; comments in tests no longer carry them.

## Code

- crates/docrs/src/markdown/render.rs (safe_link_target, load_image, resolve_in).
- `crates/docrs/src/markdown/*`, `crates/docrs/src/package/*`, `crates/docrs/src/image.rs`, `crates/docrs/src/xml/*`
- tests: `markdown_parse.rs`, `markdown.rs`, `zip_guard.rs`, `xml_deep.rs`, `pdf_images.rs`, `pdf_pictures.rs`, `tiptap.rs`, `links.rs`
