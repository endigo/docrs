# 0018. Colours: theme, tints, highlights and automatic colour

- Status: Accepted
- Date: 2026-12-03

## Context

Colours must match Word's PDFs.

## Decision

- Theme colour slots in `w:themeColor` order; first scheme only; `sysClr` uses its cached `lastClr`; a theme colour wins over the cached value.
- Tint/shade per ECMA-376 §17.3.2.6 in HSL, tint only when both are given (MS-OI29500 §2.1.72); channels truncated, not rounded (43 of 70 fixtures exact, the rest one off).
- Highlights in the colours Word for Mac's PDF fills; automatic text is white when the fill's BT.601 luma is below 75/255.
- Pattern shading blends the pattern colour over the fill at its density, rounded half up; automatic pattern colour is black.
- Pattern densities are thousandths; `pct12`, `pct37`, `pct62` and `pct87` are 12.5, 37.5, 62.5 and 87.5 %.

## Consequences

Colours match Word's cached values within one unit.

## Code

- `crates/docrs/src/layout/model/colour.rs`: `Palette`, `HIGHLIGHTS`, `Rgb::dark`, `Rgb::over`, `Rgb::tinted`, `from_hsl`, `Palette::colour`, `shading`, `density`
- `crates/docrs/src/layout/model/theme.rs`: `read_scheme`
