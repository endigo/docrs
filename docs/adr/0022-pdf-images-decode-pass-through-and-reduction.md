# 0022. PDF images: decode, pass-through and reduction

- Status: Accepted
- Date: 2026-12-03

## Context

Pictures must be drawn faithfully within memory budgets and without trusting headers or file names.

## Decision

- Format by signature, never file name. JPEG passed through (DCTDecode; Adobe CMYK inverted); PNG passed through when the Flate predictor reads it as is, validated as decoding would; GIF (first frame) and BMP decoded; decoded images become 8-bit colour plus soft mask.
- Over-budget pictures up to 4× are reduced by opacity-weighted area averaging as rows arrive; reduced JPEGs re-encoded baseline at quality 90 without chroma subsampling.
- Damaged ancillary PNG chunks are treated as absent, as common decoders and browsers do; truncated data reads as zeros and is marked; undelivered rows are transparent.
- Animations draw their first frame with a warning.
- BMP: uncompressed 1, 4 and 8-bit palette, 24-bit BGR and 32-bit BGRX or bit fields, either row order; a 32-bit image whose alpha is all zeros is opaque.
- GIF: a 0 × 0 logical screen is the frame's extent; a file cut short after the first frame is drawn as if it ended there; interlaced frames are not reduced while decoding.
- JPEG over the budget is reduced only when sequential with every component in its first scan; reduced CMYK stays decoded samples. Truncated entropy data reads as zeros and is marked.

## Consequences

Images render within budgets; unsupported formats and profiles are reported (#219, #222).

## Code

- `crates/docrs/src/pdf/image/bmp.rs`: `(module)`, `read`
- `crates/docrs/src/pdf/image/gif.rs`: `(module)`, `read`, `later_frame`
- `crates/docrs/src/pdf/image/jpeg.rs`: `decode`, `space`
- `crates/docrs/src/pdf/image/jpeg/decode.rs`: `(module)`, `Bits`
- `crates/docrs/src/pdf/image/jpeg/encode.rs`: `(module)`, `QUALITY`
- `crates/docrs/src/pdf/image/mod.rs`: `(module)`, `ANIMATED`, `Image`, `format`
- `crates/docrs/src/pdf/image/png.rs`: `(module)`, `read_chunks`, `check_rows`
- `crates/docrs/src/pdf/image/reduce.rs`: `(module)`, `Canvas::finish`, `Reducer`
