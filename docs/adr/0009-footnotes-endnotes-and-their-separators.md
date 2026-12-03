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
- Before a section starting a new page with a note still going on, Word finishes a note needing two or more pages on pages of its own; one page's rest goes on the page an odd or even start leaves blank, and other cases are unmeasured. A line taller than the page runs past its bottom, not its top.
- Atop a further page of endnotes a listed continuation separator moves that page's lines down (mode 15); an unlisted one is unmeasured and not drawn.
- A table cell's cut moves up, dropping its deepest kept line each retry, until the notes of what it keeps fit; with a note going on, the slice ends at the line citing it.
- A note mark is drawn in the face of its first character, its characters spread evenly over the width measured with the mark's number in document order.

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
