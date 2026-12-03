# 0001. Document protection matrix

- Status: Accepted
- Date: 2026-12-03

## Context

Word's Restrict Editing writes `w:documentProtection` into the settings part:
`w:edit` (`readOnly`, `comments`, `trackedChanges`, `forms`, or `none`),
`w:formatting` (limit formatting to a selection of styles) and
`w:enforcement`. docrs refuses a mutating operation with `document_protected`
when the declared restriction forbids its operation class (comment, form
field value, body content), unless the caller acknowledges protection. The
matrix was ported from the mirrored Python library, which shipped two cells
unmeasured and permissive: body content under `trackedChanges` and under
formatting-only protection.

Word for Mac 16.115 was measured on purpose-built documents (body text, a
legacy text form field, a plain-text content control) under each mode with
enforcement on and off. Every edit in the table was a keystroke; the object
model only placed the caret. The saved `document.xml` and `settings.xml` were
then read. Only a plain-text content control was measured: rich-text,
checkbox, dropdown, date and data-bound controls were not.

| Mode | Word reports | Type in body | Tracked | Bold (Cmd+B) | Apply an unlocked style | Content control | Legacy form field |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `readOnly` | allow only reading | no | | no | no | no | no |
| `comments` | allow only comments | no | | no | | no | no |
| `forms` | allow only form fields | no (the caret moves into the first field) | | no | | yes | filled in place |
| `trackedChanges` without `w:trackRevisions` | allow only revisions | yes | **no** | yes, untracked | yes¹ | yes, untracked | replaced as body text |
| `trackedChanges` with `w:trackRevisions` | allow only revisions | yes | yes (`w:ins`, `w:del`, `w:rPrChange`, `w:pPrChange`) | yes, tracked | yes, tracked | yes, tracked | replaced, tracked |
| formatting-only (`w:formatting="1"`) | no document protection | yes | no | **no** | yes | yes | replaced as body text |
| any mode, enforcement off | no document protection | yes | only if `w:trackRevisions` | yes | yes² | yes | replaced as body text |

A blank cell was not measured. Outside `forms`, Word selects a legacy form
field whole, so typing replaces it as body text.

¹ Measured only after an object-model step had turned tracking on, so the
style was applied as a tracked change (`w:pPrChange`); whether it is tracked
without that step was not measured.
² Measured with enforcement off for formatting-only and for `trackedChanges`
with `w:trackRevisions` only; not for `readOnly`, `comments` or `forms`.

What else was measured, with the object model's `protect` and `unprotect`
commands rather than the user interface where Word applied or removed the
protection:

- Under enforced `trackedChanges`, the user cannot turn Track Changes on or
  off.
- When Word applies Tracked changes protection itself, it writes
  `<w:trackRevisions/>` alongside
  `<w:documentProtection w:edit="trackedChanges" w:enforcement="1"/>`. For
  the other modes it writes no `w:trackRevisions`.
- Removing the protection in Word sets `w:enforcement="0"` and leaves
  `w:trackRevisions` on.
- Word saves `w:documentProtection` exactly as it read it in every mode.

## Decision

The matrix stays as it is, except for one cell, which now follows Word:

| Mode | Comment | Form field value | Body content |
| --- | --- | --- | --- |
| `readOnly` | refuse | refuse | refuse |
| `comments` | permit | refuse | refuse |
| `trackedChanges` | permit | **permit** (was refuse) | permit |
| `forms` | refuse | permit | refuse |
| formatting-only | permit | permit | permit |
| any other `w:edit` | refuse | refuse | refuse |

The rest of the rules are unchanged:

- Protection that is not enforced refuses nothing.
- Acknowledgment lifts every refusal.
- A refusal leaves the document unchanged.

`set_protection("trackedChanges")` also turns `w:trackRevisions` on, in
schema order, as Word does:

- Tracking that is already on is left as it is.
- Tracking switched off (`w:val` off) is switched on.
- Other modes leave `w:trackRevisions` as it is.
- docrs never removes protection, so it never removes `w:trackRevisions`
  either. That matches Word, which leaves tracking on when it removes the
  protection.

## Consequences

- Nothing that passed before is refused.
- Setting a content control's value under `trackedChanges` now succeeds.
- The settings part written for `trackedChanges` now differs from the
  mirrored Python library's. The ops parity cases affected record this as a
  deviation.

Two gaps remain, where docrs permits more than Word:

- Under `trackedChanges` with `w:trackRevisions`, body writers that are not
  tracked (most of them; `replace`, table and block edits take
  `tracked: true`) write untracked changes, and so does setting a content
  control's value, which has no tracked form: `set_protection("trackedChanges")`
  followed by `set_control_value` gives an untracked edit in a document that
  forces tracking. Word would make the same edit a tracked revision.
- Under formatting-only, direct formatting writers (paragraph alignment and
  formatting, run formatting, tab stops and the like) are not refused. Word
  refuses direct formatting there.

Not measured:

- the Comment class (the mirrored library's measurements are kept)
- locked styles (`w:locked`) under formatting-only
- changing a style definition under any mode
- content controls other than plain text under `trackedChanges`; a legacy
  form field there is not fillable in Word (it is replaced as body text), so
  the form field value permit does not cover one if a writer for them is
  added

## Code

- `crates/docrs/src/protection.rs`: `permits`, `refuse_if_protected`,
  `status`, `set_protection`
- `crates/docrs/src/sections.rs`: `SETTINGS_SEQ`, `insert_settings_child`
- `crates/docrs/src/controls.rs`: `Control::set_value`
- `crates/docrs/tests/protection_matrix.rs`,
  `crates/docrs/tests/protection_gate.rs`, `crates/docrs/tests/controls.rs`
- `tests/ops/m4-protection.json`,
  `tests/ops/m4-controls-protection-tracked.json`
