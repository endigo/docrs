# 0014. List labels and numbering

- Status: Accepted
- Date: 2026-12-03

## Context

List labels change line height and indents.

## Decision

- Overridden levels restart on an instance's first use; a level with no item starts at its first symbol.
- Letters and symbols repeat past MAX_REPEATS; roman numerals in full up to 32,767; 0 is a space in letters and roman, nothing in symbols.
- Only the level's own `w:vanish` hides a label; a hidden label takes no height; a label is measured in the face drawing its first character; a soft hyphen in a label draws nothing.
- Labels centre with their suffix space at the label's size.
- A paragraph style's own list level indents beneath that style: walking the style chain eldest first, each style that names a num or level merges that level's properties before its own, once some style in the chain names a num; a direct `w:numPr` level applies above the style. An empty or hidden label at the left indent takes no tab. Measured on `p31-restart-indent` and `rv185-chain`, in compatibility modes 12 and 15 alike.

## Consequences

Labels match Word's measured output; unsupported formats are #208.

## Code

- `crates/docrs/src/layout/model/build.rs`: `paragraph`
- `crates/docrs/src/layout/model/mod.rs`: `Label`, `Label::lead`
- `crates/docrs/src/layout/model/numbering.rs`: `MAX_ROMAN`, `label`, `format_number`
- `crates/docrs/src/layout/model/formatting.rs`: `Formatting::numbered_chain`, `Formatting::merge_own_level`
- `crates/docrs/src/layout/flow.rs`: the label tab in the line opener

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/fields.rs`

```
/// Word for Mac writes a roman numeral up to here, repeating M (measured).
```

```
// Past 3999, Word repeats m: 4000 is mmmm.
```

`crates/docrs/src/layout/model/build.rs`

```
// Only the level's own `w:vanish` hides it: a hidden mark
// (a style separator) keeps it (`review-pr175` r02).
```

```
// A soft hyphen draws nothing in a label, which never breaks.
```

```
// Measured in the face drawing its first character, which
// may not be its own (`line-heights` lh15, lh37b).
```

`crates/docrs/src/layout/model/mod.rs`

```
/// `None`: hidden (`w:vanish`), so it takes no height either.
```

```
/// How far the label starts before the first-line indent. Word for Mac
/// centres the label with its suffix space, measured at the label's size.
```

`crates/docrs/src/layout/model/numbering.rs`

```
/// Word for Mac writes a roman numeral in full up to here (measured).
```

```
// On an instance's first use, the levels it overrides restart.
```

```
// A level with no item yet is not the value 0 Word writes
// empty: letters and symbols start at their first.
```

```
/// Word for Mac starts letters and note symbols over past [`MAX_REPEATS`]
/// repeats and roman numerals past [`MAX_ROMAN`]. It writes 0 as a space in
/// letters and roman numerals, and as nothing in symbols.
```

```
/// The `value`th of `cycle` symbols, written once more each time round:
/// y, z, aa, bb.
```

`crates/docrs/src/layout/flow.rs`

```
// An empty or hidden label at the left indent takes no tab
// (`p31-restart-indent`, `rv185-chain`).
```

```
// `p31-restart-indent` pe-left, pe-first and pb-p31.
```

`crates/docrs/src/layout/model/formatting.rs`

```
/// The style chain with each style's list level beneath that style; a style
/// adds one once some style names a num (`p31-restart-indent`, `rv185-chain`).
```

```
/// A direct `w:numPr`'s level, above the style.
```

`crates/docrs/src/layout/model/tests.rs`

```
// `p31-restart-indent` and `rv185-chain`, modes 12 and 15 alike.
```
