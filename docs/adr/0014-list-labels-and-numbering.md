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
