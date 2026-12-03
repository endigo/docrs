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

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/pdf/image/bmp.rs`

```
//! Windows bitmaps without compression: 1, 4 and 8 bits through a palette,
//! 24-bit BGR and 32-bit BGRX or bit fields, bottom-up or top-down.
```

```
// Many 32-bit writers leave an alpha channel of zeros: those are opaque.
```

`crates/docrs/src/pdf/image/gif.rs`

```
//! GIF (GIF89a): the first frame, on the logical screen, with its
//! transparent colour as alpha. Later frames are only counted. A frame
//! over the pixel budget is reduced as its rows decode, unless it is
//! interlaced.
```

```
// A logical screen of 0 × 0, seen in the wild, is the frame's extent.
```

```
/// Whether another image follows; a file cut short after the first frame
/// is drawn as if it ended there.
```

`crates/docrs/src/pdf/image/jpeg.rs`

```
//! JPEG, passed through as `DCTDecode` once its frame header is read. One
//! over the pixel budget is decoded, reduced and encoded again when it is
//! sequential and its first scan holds every component; reduced CMYK is
//! kept as decoded samples.
```

```
// Adobe's four-component JPEGs store CMYK inverted; DCTDecode undoes
// YCCK (transform 2) itself, as the marker asks.
```

`crates/docrs/src/pdf/image/jpeg/decode.rs`

```
//! Sequential Huffman-coded JPEG (ITU T.81), decoded one row of MCUs at a
//! time into a [`Canvas`].
```

```
/// The entropy-coded data, read bit by bit; past a marker it reads zeros,
/// and taking any of them marks the data as ending early.
```

`crates/docrs/src/pdf/image/jpeg/encode.rs`

```
//! Baseline JPEG of grey or RGB samples: YCbCr without chroma subsampling,
//! the example tables of ITU T.81 Annex K scaled to a quality.
```

```
/// The quality reduced pictures are encoded at, on the usual 1 to 100 scale
/// of the Annex K tables (50 the tables as they are, 100 all ones).
```

`crates/docrs/src/pdf/image/mod.rs`

```
//! Pictures as image XObjects. JPEG is passed through; PNG is passed through
//! when PDF can read its data as it is, and decoded otherwise; GIF and BMP
//! are decoded. Decoded images become 8-bit colour plus a soft mask. A
//! picture over the pixel budget, up to [`REDUCIBLE`] times it, is reduced
//! to fit as it decodes; a reduced JPEG is encoded as a JPEG again.
```

```
/// An animation, drawn as its first frame.
```

```
/// Adobe's CMYK JPEGs store each value inverted.
```

```
/// The format by its signature; never by a file name.
```

`crates/docrs/src/pdf/image/png.rs`

```
//! PNG (ISO/IEC 15948). Passed through when PDF's Flate predictor reads the
//! data as it is: 8-bit grey, RGB or palette, no transparency, not
//! interlaced. Everything else is decoded into 8-bit colour plus alpha;
//! one over the pixel budget is reduced as its rows decode, unless it is
//! interlaced.
```

```
// As a reference PNG decoder and browsers do: a damaged ancillary chunk is
// treated as absent.
```

```
/// Checks the passed-through data as decoding would, without keeping it:
/// every row with a known filter, every index in the palette, and nothing
/// after the last row. Returns the length of the zlib stream, so the PDF
/// holds no more than the image.
```

`crates/docrs/src/pdf/image/reduce.rs`

```
//! Decoded pixels in display order, kept whole or reduced by area
//! averaging as the rows arrive. A reduced picture holds its output, two
//! output rows of sums, one output row and a share per source column.
```

```
/// The image, every row not delivered left transparent.
```

```
/// Area averaging over two output rows of sums: for each output pixel, the
/// covered area, the opacity times area, and each colour times opacity
/// times area, so that transparent pixels lend no colour.
```
