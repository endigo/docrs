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

## Consequences

Colours match Word's cached values within one unit.

## Code

- `crates/docrs/src/layout/model/colour.rs`: `Palette`, `HIGHLIGHTS`, `Rgb::dark`, `Rgb::over`, `Rgb::tinted`, `from_hsl`, `Palette::colour`, `shading`, `density`
- `crates/docrs/src/layout/model/theme.rs`: `read_scheme`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/model/colour.rs`

```
/// The theme's colour scheme, in `w:themeColor` order: dark 1, light 1,
/// dark 2, light 2, accents 1–6, hyperlink, followed hyperlink.
```

```
/// Word's `w:highlight` names, in the colours Word for Mac's PDF fills.
```

```
/// Whether Word for Mac draws automatic text white on this fill: its
/// BT.601 luma is below 75/255 (4A4A4A and C00000 white, 4C4C4C and
/// FF0000 black).
```

```
/// `permille` thousandths of `self` over `under`: Word moves each channel
/// toward `self` by its share rounded half up (`pct50` black on white is
/// 7F7F7F, `pct62` 606060).
```

```
/// ECMA-376 §17.3.2.6: in HSL, a tint moves luminance toward white
/// (`L·t + 1 − t`), a shade toward black (`L·s`), `t` and `s` in 0–1.
/// Given both, Word applies the tint only (MS-OI29500 §2.1.72).
```

```
// Truncating is within one unit of Word's cached values (rounding is
// further off): 43 of 70 in the fixtures match, the rest are one off.
```

```
/// The colour a property gives through attributes `[value, theme, tint,
/// shade]`; a theme colour wins over the value Word caches beside it.
```

```
// An automatic pattern colour is black.
```

```
/// A `w:shd` pattern's density in thousandths; `pct12`, `pct37`, `pct62` and
/// `pct87` are 12.5, 37.5, 62.5 and 87.5 %.
```

`crates/docrs/src/layout/model/text_box.rs`

```
/// Whether the style's `fontRef` colour, if any, is the one Word for Mac
/// gives automatic text on `fill`: white on a dark fill, else black
/// (`tb3-overfull-colour`). Which wins where they differ is unprobed.
```

`crates/docrs/src/layout/model/theme.rs`

```
/// The first colour scheme's slots: `a:srgbClr`, or `a:sysClr`'s cached
/// `lastClr`.
```
