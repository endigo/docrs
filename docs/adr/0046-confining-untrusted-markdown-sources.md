# 0046. Confining untrusted Markdown sources

- Status: Accepted
- Date: 2026-12-03

## Context

The source decides which images and links the output carries.

Markdown, HTML, editor JSON, images and ZIP archives come from untrusted callers. Tests pin depth costs, decompression and LZW bombs, path handling and archive irregularities.

## Decision

- Links are kept only for `http`, `https`, `mailto`, `tel` and relative references. A colon before the first `/`, `?` or `#` starts some other scheme, and a leading `//` or `\\` names a network host. Neither is linked.
- Images come from the `images` map, then `data:` URIs, then files inside `resource_dir`. Remote URLs are never fetched, and nothing is read without `resource_dir` (or on WebAssembly). Absolute paths, drive and UNC prefixes, `file:` URLs and `..` above the directory are refused before the file system is asked. What is left is canonicalised and must stay inside the directory. "Missing" versus "outside" is decided from the nearest existing ancestor, so warnings never reveal whether a file outside exists. Warnings quote the reference as written.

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
- `crates/docrs/src/markdown/*`, `crates/docrs/src/package/*`, `crates/docrs/src/image/*`, `crates/docrs/src/xml/*`
- tests: `markdown_parse.rs`, `markdown.rs`, `zip_guard.rs`, `xml_deep.rs`, `pdf_images.rs`, `pdf_pictures.rs`, `tiptap.rs`, `links.rs`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/markdown/mod.rs`

```
//!
//! Untrusted input: the source decides which images and links the output
//! carries, so the conversion confines both. Local images are read only
//! from [`MarkdownOptions::resource_dir`] (by default nothing is read from
//! disk), and no picture larger than the document's
//! [`Limits::max_part_bytes`](crate::Limits) is taken. Links keep their
//! target only for `http`, `https`, `mailto`, `tel`, `#fragment` and
//! relative references; any other scheme (`javascript:`, `file:`, …) keeps
//! the text without the link (`link_scheme_skipped`). Warnings quote the
```

`crates/docrs/src/markdown/render.rs`

```
/// Whether a hyperlink may point at `target` (as [`link_target`] wrote
/// it): an `http`, `https`, `mailto` or `tel` URL, or a relative reference.
/// A colon before the first `/`, `?` or `#` starts some other scheme
/// (`javascript:`, `file:`, `C:`), and a leading `//` or `\\` names a
/// network host; neither is linked.
```

```
/// The picture bytes a reference names, and the file name its media part
/// may take: `images` first, then a `data:` URI, then a file inside
/// `resource_dir` (see [`resolve_in`]); remote URLs are never fetched.
/// Warnings quote the reference as written, never a resolved path or an
/// operating system error.
```

```
// No file system: only images supplied in `images` exist.
```

```
/// The file `reference` names inside `dir`. Absolute paths, drive and UNC
/// prefixes, `file:` URLs and a `..` that climbs above `dir` are refused
/// before the file system is asked, so nothing outside answers whether it
/// exists; what is left is canonicalised and must lie inside `dir` with
/// symbolic links resolved.
```

```
// Whether the answer is "missing" or "outside" comes from the nearest
// ancestor that exists: past a symbolic link leading out of `dir`,
// every path is "outside", so the two warnings never tell whether a
// file outside exists.
```

`crates/docrs/tests/links.rs`

```
// Other schemes are the caller's to vet.
```

`crates/docrs/tests/markdown.rs`

```
// Symbolic links are a Unix-only case; the source is immutable elsewhere.
```

```
// A linked directory leading out: an existing and a missing file
// behind it read alike, so the link is no probe for files outside.
```

```
// `../nope.png` is refused before the file system is asked, so a
// missing file outside reads the same as an existing one.
```

```
// Warnings quote the reference as written: no resolved path, no
// operating system error.
```

```
// The data: URI is not quoted.
```

```
// Control characters in the address are stripped.
```

`crates/docrs/tests/markdown_parse.rs`

```
//! Markdown, HTML and math parsing under hostile input: misnested and
//! unclosed inline HTML, non-ASCII front matter indentation, nesting past
//! [`MAX_NESTING_DEPTH`], tables wider than Word's 63 columns and HTML
//! elements browsers do not display. Nothing may panic or overflow the
//! stack (test threads have 2 MB, so a recursive regression fails loudly),
//! refusals are typed, and text is not lost.
```

```
// An image's description may hold images; the innermost is a link.
```

```
// Tables in cells nest three elements (and three Word elements) a
// level: the deepest that fits still reopens under the default limits.
```

```
// An HTML block in Markdown nests inside the Markdown around it.
```

```
// Math nests on top of the Markdown around it.
```

```
// A root nests two equation elements and its group one more level:
// 42 roots fit, 43 do not, and the deepest equation reopens under the
// default XML depth limit.
```

```
// Operators taking operators without braces count too; braces must
// balance for the parser to read `$…$` as math.
```

```
// Cells past the 63rd move into it before the grid is laid out. Laying
// out the raw rows first cost rows × cells slots: 30 million here.
```

```
// Reopening under the default limits is the proof the XML is clean.
```

`crates/docrs/tests/pdf_images.rs`

```
/// A 1 × 1 GIF whose LZW data fills the table with KwKwK codes, then repeats
/// the longest code for 4 MiB: each code would walk a 4,000-link chain.
```

```
// 65,535 × 65,535 RGBA claims 17 GB of planes; the data holds one row,
// then enough junk to pass the deflate-ratio check.
```

```
/// Damaged images never panic: they are drawn, or refused with a typed
/// error.
```

`crates/docrs/tests/pdf_pictures.rs`

```
// A share of 1e-12 would stretch the image some 1e14 points wide.
```

`crates/docrs/tests/tiptap.rs`

```
// A quote is two levels (the node and its content); the document, the
// paragraph and its text make the rest.
```

`crates/docrs/tests/xml_deep.rs`

```
//! Tree copies and canonical forms walk deep markup without recursion: 50k
//! levels under `Limits::trusted()` must not overflow a 2 MB test-thread
//! stack.
```

`crates/docrs/tests/zip_guard.rs`

```
//! Hostile-archive regressions for the package guard (upstream
//! `test_audit_zip_preflight.py`, `test_practical_opc_hardening.py`,
//! `test_word_part_name_legality.py`, `test_word_prefix_collisions.py`
//! behaviors, re-expressed as byte-level cases).
```

```
// Office's `[trash]` scratch member and a directory entry holding an
// empty compressed stream: Word opens both, the guarded reader (like
// upstream) refuses both by default.
```

```
// Even an unchanged save writes a clean archive the strict reader opens.
```

```
// Real data in a directory entry stays refused, and a scratch member's
// ZIP record is still validated before it is dropped.
```

```
// A member that *lies* about its size is malformed, but one that honestly
// exceeds the total budget is a policy outcome.
```
