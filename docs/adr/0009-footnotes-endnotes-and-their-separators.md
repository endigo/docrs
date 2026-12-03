# 0009. Footnotes, endnotes and their separators

- Status: Accepted
- Date: 2026-12-03

## Context

Note placement drives page breaks. Word for Mac's separator and note spacing were measured with listed and unlisted separators in modes 12 to 15 (`an*`, corpus, `3e-orig`).

## Decision

- Footnotes sit on the body's bottom edge; a line moves on with notes that do not fit; the last note may continue under the continuation separator if one line fits; each page takes at least one line of a continuing note.
- Mode 15 keeps every line under footnotes whole with its space after; below 15 only lines citing a footnote.
- Separators: 2-inch rule cut at the right indent; listed vs unlisted separators placed differently; mode-15 listed continuation separator takes the separator's spacing; legacy unlisted spacing counts only above a continuing note; endnote separator space before ignored.
- The area's first note drops automatic space before; the first endnote placed is the first cited.
- Notes are read after the body so marks number in document order; `w:numStart` read as unsignedShort.
- Word never splits a note holding a table: such a split is laid out and reported.

## Consequences

Note pages match Word in measured configurations; others are warned (#195).

## Code

- `crates/docrs/src/layout/flow.rs`: `SEPARATOR_LENGTH`, `Breaker::separator`, `Sink::note_unplaced`, `place_para`, `chain_need`
- `crates/docrs/src/layout/flow/notes.rs`: `(module)`, `Laid`, `Separator::down`, `Notes`, `Notes::separator_height`, `admit`, `note_bottom`, `admit_line`, `Flow::report_split_tables`, `open_notes`, `draw_notes`
- `crates/docrs/src/layout/flow/split.rs`: `Flow::cuts_with_notes`
- `crates/docrs/src/layout/mod.rs`: `mark_characters`
- `crates/docrs/src/layout/model/build.rs`: `run`
- `crates/docrs/src/layout/model/mod.rs`: `Piece`
- `crates/docrs/src/layout/model/notes.rs`: `over`, `NoteStory`, `SeparatorSpacing`, `Builder::note_stories`, `take_spacing`, `drop_automatic_space_before`, `ignore_space_before`
- `crates/docrs/src/pdf/paint.rs`: `Painter::note_unplaced`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs/src/layout/flow.rs`

```
/// Word's note separator is a 2-inch rule, cut at the right indent; so is
/// the continuation separator in compatibility mode 15.
```

```
/// A note separator: a rule that advances like a word, so alignment
/// places it and text after it follows it. A separator that does not
/// fit after other content starts the next line. A `full` one runs
/// from indent to indent and moves nothing.
```

```
/// A note holding a table that goes on to the next page, which Word
/// would not do; it is laid out all the same.
```

```
// In mode 15 a line under footnotes also needs its paragraph's space
// after above them, which `total` does not count.
```

```
// In mode 15 lines under the page's footnotes need their full
// height above them; a paragraph that ends with these lines,
// or that moves whole, its space after too.
```

`crates/docrs/src/layout/flow/notes.rs`

```
//! Footnotes at the foot of each page, endnotes after the last block.
//!
//! A body line holding references needs its notes at the foot of its page,
//! below the separator when they are the page's first; when they don't fit,
//! the line moves on with them. The line's last note may instead start
//! here and go on under the continuation separator, when one of its lines
//! fits. The notes sit on the body's bottom edge (`w:pos` `pageBottom`), a
//! page whose note goes on keeping room for the continuation notice below.
//! In mode 15 every body line on a page with footnotes keeps its height and
//! its paragraph's space after above them.
//! Endnotes going on to another page move down under their continuation
//! separator without changing the page's lines.
```

```
/// A part of it keeps its last paragraph's space after on the page, as
/// measured with listed separators.
```

```
/// The automatic space before the note keeps below another note, a
/// continued one too; the area's first note drops it (Word for Mac,
/// `an13`, `an21`, `an22`).
```

```
/// How far down its share of the note area it starts. Word draws a
/// listed separator as its paragraph, spacing after and multiple
/// spacing's extra below the rule. An unlisted one keeps its own
/// spacing where the paragraph has it; inherited spacing goes above,
/// the line's single height ending on the notes.
```

```
/// Below compatibility mode 15, an unlisted separator's paragraph
/// spacing counts only above a note going on to the next page. The
/// corpus's reference and compat-word2003/2007 showcases need this; its
/// mode-15 showcases (builtin-table-style-only and seven more) need the
/// spacing.
```

```
/// The separator's height, its paragraph spacing included (Word for
/// Mac 16.115, corpus and Word checks) except an unlisted one's: the
/// separator's in mode 15, which takes its line's single height alone;
/// below mode 15, while the page's notes fit whole; and the continuation
/// separator's inherited spacing.
```

```
// A note that then does not go on keeps the whole notes' separator.
```

```
/// Where a line at `top` ends for the bottom margin and the notes on it,
/// unless mode 15 has footnotes above the line. Multiple spacing's extra may
/// run past them, but a line citing footnotes keeps it and its paragraph's
/// space after above them (Word for Mac 16.115).
```

```
// Mode 15 keeps every line under footnotes, cited or not, whole above
// them with its paragraph's space after.
```

```
/// Below mode 15 a line keeps its space after above the notes only when
/// it cites a footnote. With listed separators that is not measured for
/// a line's space after, nor under a note going on from the page before:
/// report a line that keeping it would have moved. Unlisted separators
/// were measured keeping it out, and `finish_notes` reports their pages
/// under a note going on.
```

```
/// Word never splits a note holding a table: report one going on.
```

```
// Each page takes at least one line of a note going on.
```

```
/// Before a section starting a new page, with a note still going on:
/// Word finishes a note that needs two or more pages on pages of its
/// own. One page's rest goes on the page an odd or even start leaves
/// blank; elsewhere that is not measured.
```

```
// A line taller than the page runs past its bottom, not its top.
```

```
/// Atop a further page of endnotes, their listed continuation separator;
/// the page keeps its lines, moved down by it (Word for Mac 16.115, mode
/// 15). An unlisted one is not measured and is not drawn.
```

`crates/docrs/src/layout/flow/split.rs`

```
/// Each cell's cut for a slice at `y` of `available` points, moved up until
/// the notes of what it keeps fit: each retry drops the deepest kept
/// line, until none is kept. When a note goes on to the next page, the
/// slice ends at the line citing it, as a paragraph's page does.
```

`crates/docrs/src/layout/mod.rs`

```
/// `pieces` by look, their characters at `origins` from `left`; a tab is
/// `\t`.
/// A note's mark, each character at its x: spread evenly over the mark's
/// width, which layout measured with the mark's number in document order.
```

`crates/docrs/src/layout/model/build.rs`

```
// A mark is drawn in one face: the one its first
// character takes.
```

`crates/docrs/src/layout/model/mod.rs`

```
/// The continuation separator below compatibility mode 15, which
/// spans the column wherever it stands.
```

`crates/docrs/src/layout/model/notes.rs`

```
// Word reads `w:numStart` as an unsignedShort (MS-OI29500).
```

```
/// The settings list the separators (`w:footnotePr`'s `w:footnote`), as
/// Word's own files do; Word places listed and unlisted ones apart.
```

```
/// Where a separator's space before and after and its line spacing come
/// from: Word places them differently.
```

```
/// Both notes parts, read after the body so the marks are numbered.
```

```
/// A listed footnote continuation separator takes the separator's space
/// before and after in mode 15 (Word for Mac, `3e-orig` Word checks).
```

```
/// The first endnote placed, like the first footnote of a page, opens
/// without automatic (HTML) space before; later ones keep it (Word for Mac,
/// `an03`, `an09`, `an14`).
```

```
/// Word for Mac ignores the endnote separator's space before.
```

`crates/docrs/src/pdf/paint.rs`

```
/// Word never splits a note holding a table across pages.
```
