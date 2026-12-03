# 0027. Upstream parity is the specification

- Status: Accepted
- Date: 2026-12-03

## Context

docrs is a function-by-function port of the upstream Python library (MIT), which builds on the upstream Python library, the upstream XML library and Python. Upstream reports, refusals and XML effects are the compatibility contract, including quirks of Python (`int()`, `round()`, `repr`, `str.casefold`, `strptime`, `posixpath`, `difflib`), of the upstream XML library (`.text`/`.tail`, `addnext`, `remove`, `deepcopy`) and of the schema order the upstream Python library's `xmlchemy` uses. More than 400 comments named the upstream function, quirk or schema rule each Rust function reproduces.

docrs ports the editing contracts of an upstream Python library. Each contract test file states which upstream module or test it mirrors and that its expected values were frozen from the pinned oracle checkout; the live comparison runs in docrs-compat.

## Decision

- Each ported function reproduces its upstream counterpart exactly, quirks included, unless ADR 0026 records a deviation. Examples: later duplicate style ids win; a later successful W3CDTF template wins because upstream has no `break`; `xml:space` is kept only when an edge is whitespace; the upstream XML library moves an element's tail with it; Python's `$` matches before a trailing newline in bookmark-name checks; `int()` accepts underscores and Unicode digits.
- New children go in schema order, using the successor lists of upstream `xmlchemy`/`CT_*` `_tag_seq` (`CT_PPr`, `CT_RPr`, `CT_Style`, `CT_SectPr`, `CT_Settings`, `CT_NumPr`, `CT_Compat`, `CT_TblPrBase` and the border and margin elements).
- Default parts (styles, comments, header/footer, notes separators, the blank document) come from upstream's templates (MIT, see NOTICE.md). The blank document also carries docrs's bullet numbering.
- The function-to-upstream mapping below replaces the per-function comments. Use it to find the reference implementation when changing a function.

### Library contract tests freeze their expected values from the pinned upstream oracle

- Contract tests (`crates/docrs/tests/*.rs` for authoring, blocks, bookmarks, comments, controls, coreprops, fields, formatting, image, kernel, links, notes, numbering, revision, search, sections, styles, tableops, zip guard) hold literal expected values taken from the pinned oracle, not recomputed at test time.
- The upstream module or test each file mirrors is recorded once, in the docrs-compat case files (`tests/ops/*.json`, `tests/cases/*.json`, field `upstream`), not in each test's comments.
- The live cross-check stays in docrs-compat (`m2-parity`, `ops`, `cases`); the unit tests run without the oracle.
- Property-test case counts are raised for release checks through `DOCRS_PROPTEST_CASES`.

## Consequences

A behaviour change in a ported function needs an upstream oracle comparison, or an ADR 0026 entry. Rust names may differ from upstream names, and the mapping keeps the two traceable.

Tests run offline and fast. A change in upstream behaviour does not move a test until the oracle pin moves and the values are refrozen. Provenance is looked up in the case files, so test headers can go.

## Code

- Every module that ports upstream behaviour, in particular crates/docrs/src/{authoring,blocks,bookmarks,comments,commentops,composition,compare,controls,coreprops,difflib,fields,formatting,image,links,notes,numbering,oxml,replace,revision,search,sections,story,styles,styles_write,tableops,tracked,txn,wml}.rs and crates/docrs/src/package/{mod,rels,save,zip_read}.rs.
- `crates/docrs/tests/*.rs` (contract test files listed above)
- `crates/docrs-compat/src/m2.rs`, `opsrun.rs`, `cases.rs`
- `crates/docrs/tests/properties.rs`: `proptest_config`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-wasm/js/test.mjs`

```
// The page numbers and entries themselves are proved natively
// (crates/docrs/tests/markdown.rs); here only the report crosses the boundary.
```

`crates/docrs/src/authoring.rs`

```
/// upstream XML `parent.insert(0, child)`: before the first non-text child, i.e.
/// after the parent's leading text.
```

```
/// upstream XML `parent.remove(element)`: the element and its tail text go.
```

```
/// xmlchemy `_remove_<tag>`: every direct `w:local` child.
```

```
/// `./*[not(self::w:<keep>)]` removal (`clear_content`).
```

```
/// `CT_Style` child order (upstream `CT_Style._tag_seq`).
```

```
/// The element whose `w:pPr` / `w:rPr` a `ParagraphFormat` or `Font`
/// edits: a paragraph or run (`insert(0, …)`, upstream `CT_P` / `CT_R`) or a
/// style definition (schema order, upstream `CT_Style`).
```

```
/// `get_or_add_pPr` for `host`.
```

```
/// `get_or_add_rPr` for `host`.
```

```
/// `insert_element_before(*successors)` for a new `w:local` child.
```

```
/// Upstream `CT_R.text`.
```

```
/// Upstream `CT_P.text` (runs and hyperlink runs).
```

```
/// `ST_TwipsMeasure.to_xml` (XsdUnsignedLong validation on the EMU value).
```

```
/// `ST_SignedTwipsMeasure.to_xml` (XsdInt validation on the EMU value).
```

```
/// `ST_TwipsMeasure.convert_from_xml` → EMU.
```

```
/// Python `float(text)`: surrounding whitespace, `_` between digits,
/// `inf`/`nan` spellings.
```

```
/// Upstream `StoryPart.get_style_id(style_or_name, style_type)`: `None` for
/// `None` or the default style of the type. Like upstream (which evaluates
/// `DocumentPart.styles` first), the styles part is created from the default
/// template when missing, even for `None`.
```

```
/// `CT_R.text = text` (`clear_content` + `_RunContentAppender`).
```

```
/// `CT_R.style = style_id`.
```

```
/// `CT_P.style = style_id`.
```

```
/// Upstream `Paragraph.add_run(text, style)` within a transaction.
```

```
/// `paragraph.add_run(text)` + `paragraph.style = style` for a new paragraph.
```

```
/// `CT_Body.add_p()` (before `w:sectPr`).
```

```
/// `ImageParts._add_image_part(image)`: a new part at the next
/// `word/media/image%d.<ext>`.
```

```
/// [`add_image_part`] with an explicit extension (`Image.ext` is the file
/// name's extension for an image loaded from a path).
```

```
/// `ImageParts.get_or_add_image_part`: reuse a part with the same SHA-1.
/// Returns the part and whether it already existed.
```

```
/// `StoryPart.next_id`: one more than the largest all-digit `@id`.
```

```
/// `CT_Inline.new_pic_inline(shape_id, rId, filename, cx, cy)` built under
/// `scope` (detached).
```

```
/// Upstream `Run.add_picture` (`StoryPart.new_pic_inline` + `add_drawing`).
```

```
/// [`add_picture_in`] with an explicit file name (`Image.from_file(path)`
/// names the picture after the file's base name).
```

```
// Upstream names the picture after the reused part's `Image`, which is
// `image.<ext>` for a part loaded from the package; a fresh part keeps
// the file name it was created from.
```

```
/// `Document._block_width`: page width minus left and right margins of the
/// last section (8.5in / 1in defaults for missing or zero values).
```

```
/// `CT_Tbl.new_tbl(rows, cols, width)` (`_tbl_xml`): `width // cols` per
/// column, in twips, on every `w:gridCol` and `w:tcW`.
```

```
// Upstream parses a text template with `remove_blank_text`, which keeps
// the indentation of an element that ends up with no children.
```

```
// `w:type` defaults to "textWrapping": assigning the default writes nothing.
```

```
/// `CT_Tc.width = emu` (`w:tcPr/w:tcW` with `w:type="dxa"`).
```

```
/// `CT_Row.add_tc()` (`<w:tc><w:p/></w:tc>` appended).
```

```
/// Upstream `Table._cells`: the layout grid with spans repeated.
```

```
/// `CT_PPr.jc_val = value` (after `get_or_add_pPr`).
```

```
/// CT_OnOff `val`: `True` is the default (no attribute), `False` is `"0"`.
```

```
/// `CT_OnOff.val` of `element` (`True` when `w:val` is absent).
```

```
/// OptionalAttribute assignment: `None` removes, else sets.
```

```
/// `CT_PPr.spacing_line = value` (EMU; `None` removes).
```

```
/// `CT_PPr.spacing_lineRule = value` (XML token; `None` removes).
```

```
/// Upstream `ParagraphFormat` setters on `element` (`w:p` or `w:style`),
/// applied in [`ParagraphFormat`] field order.
```

```
// `if pPr.spacing_lineRule != AT_LEAST: … = EXACTLY`
```

```
// `Emu(value * Twips(240))`: int() truncation of the float.
```

```
/// `ST_SignedTwipsMeasure.convert_from_xml` → EMU (`int(round(float(s)))`
/// twips, or a universal measure).
```

```
/// `CT_PPr.spacing_lineRule` (MULTIPLE when only `w:line` is present).
```

```
/// Upstream `ParagraphFormat` getters for `element` (`w:p` or `w:style`).
```

```
/// Upstream `Font` setter for one change on `r` (`w:r` or `w:style`).
```

```
// `CT_RPr._new_color`: `<w:color w:val="000000"/>`.
```

```
/// `ST_HpsMeasure.convert_from_xml` → EMU.
```

```
// `Pt(int(s) / 2.0)` = `int(points * 12700)`.
```

```
/// Upstream `Font` getters for `element` (`w:r` or `w:style`).
```

```
/// `StoryPart.get_style(style_id, style_type)` on a read-only snapshot.
```

```
/// `_element.add_p()`: before `w:sectPr` in the body, appended elsewhere.
```

```
/// `CT_Tbl.new_tbl(rows, cols, width)` + `_element._insert_tbl(tbl)`.
```

```
/// Python `int(text, 16)`: whitespace, a sign, an optional `0x` prefix and
/// `_` between digits.
```

```
/// `CT_Row.get_or_add_trPr()`: after `w:tblPrEx`, else first.
```

```
/// Merge geometry over one table (upstream `CT_Tc` positional helpers).
```

```
/// `CT_Tc._span_dimensions`.
```

```
/// `CT_Tc.iter_block_items()`: direct `w:p`, `w:tbl`, `w:sdt` children.
```

```
/// `CT_Tc._move_content_to(other_tc)`.
```

```
// `_is_empty`
```

```
// `other_tc._remove_trailing_empty_p()`
```

```
/// `CT_Tc.width` (dxa only).
```

```
/// `CT_TcPr.grid_span = value`.
```

```
/// `CT_Tc.vMerge = value`.
```

```
// `continue` is the attribute default and is not written.
```

```
/// `CT_Tc._span_to_width` / `_swallow_next_tc` / `_grow_to`.
```

```
// `_add_width_of`
```

```
// `spPr.cx = value`: get_or_add_xfrm, then get_or_add_ext.
```

```
/// `CT_TabStops.insert_tab_in_order(pos, align, leader)`.
```

```
// `./w:r/w:lastRenderedPageBreak | ./w:hyperlink/w:r/w:lastRenderedPageBreak`
```

```
// `(./w:r)[last()]/w:lastRenderedPageBreak[not(following-sibling::*[inner])]`
```

```
// `del self.rels[rId]` raises for a missing relationship.
```

`crates/docrs/src/blocks.rs`

```
//! Anchor-relative block operations and clause-level redlines (upstream
//! `blocks.py`, MIT; see `NOTICE.md`).
//!
//! Operations compose whole paragraphs: insert a section or a typed block
//! list after an anchor, tracked-delete a paragraph range, tracked-replace a
//! range. Every selected paragraph must share one parent element; ranges
//! crossing story regions, tables or content controls refuse.
//!
//! Tracked deletion moves the paragraph's own runs into `w:del` (retagging
//! `w:t` → `w:delText`), keeping each run's `rPr`; tracked insert/delete also
//! stamp the paragraph mark (`w:pPr/w:rPr/w:ins|w:del`), so accepting a
//! deletion removes the paragraph and rejecting an insertion removes it.
//!
//! Every operation validates first and stages its writes in a [`Txn`].
```

```
/// Upstream `search._validate_xml_characters`.
```

```
/// Upstream `_validate_tracked_identity` (the date is typed in Rust).
```

```
/// Upstream `_refuse_cell_anchor`.
```

```
/// Upstream `_field_open_flags`: complex-field state before and after the
/// block containing `element` (a top-level content control is measured
/// among the body children).
```

```
/// Upstream `_refuse_paragraph_in_open_field`.
```

```
/// Upstream `_validate_deletable_paragraph`.
```

```
/// Upstream `_paragraph_visible_text`.
```

```
/// `CT_RunTrackChange.new(tag, id, author, date)`.
```

```
/// Upstream `_stamp_paragraph_mark`.
```

```
/// Detach `node` and its tail text (the upstream XML library moves an element with its tail).
```

```
/// Upstream `_wrap_paragraph_content_as_insertion`.
```

```
/// Upstream `_mark_paragraph_deleted`; returns the deleted visible text.
```

```
/// Upstream `_insert_after`: each node after the previous (upstream XML `addnext`).
```

```
/// Upstream `_new_paragraph`.
```

```
/// Upstream `_select_paragraph_range`: (story, part, selected paragraphs).
```

```
/// Upstream `_validate_rich_blocks`.
```

```
/// upstream `ST_TwipsMeasure` → EMU.
```

```
/// Upstream `_new_table` width rule: last section's page width minus its
/// left and right margins, else 6 inches.
```

```
// Upstream converts in order and stops at the first missing value.
```

```
/// Upstream `_new_rich_paragraph`.
```

```
// Upstream touches `document.styles` only when validating a style.
```

`crates/docrs/src/bookmarks.rs`

```
//! Bookmark enumeration, creation and deletion — upstream `bookmarks.py`.
//!
//! Creation wraps an exact [`Span`]; ids are unique across every story;
//! deletion removes only the markers — never the text — and refuses while a
//! field instruction (or an internal hyperlink) still references the name.
//!
//! Adapted from the upstream Python library (MIT); see `NOTICE.md`.
```

```
/// Python `int(text)` for decimal strings (whitespace, sign, `_`
/// separators and Unicode decimal digits accepted).
```

```
/// Upstream `_revision_scope`: revision wrappers around `node`, outermost
/// first.
```

```
/// Word's bookmark-name rule (upstream `_NAME_RE`,
/// `^[^\W\d_][\w]{0,39}$` on a Python `str`, where `$` also matches before
/// one trailing newline).
```

```
/// Upstream `_revision_wrapper_between`.
```

```
/// Bookmark identifiers of a formula field (`= ...`), read with Python's
/// character classes (upstream `_fieldcode`'s `str.isalpha`/`isalnum`).
```

```
/// Upstream `bookmark_operands(instruction, implicit_names=names)`.
```

```
// Tokenized first: an unterminated quoted operand refuses in a formula too.
```

```
/// Upstream `_iter_field_instructions`: concatenated instruction text per
/// complex field.
```

`crates/docrs/src/commentops.rs`

```
/// Upstream `_preflight_comment_add`.
```

```
/// Upstream `_preflight_comment_range` (the protection gate included).
```

```
/// Upstream `_validate_para_id`: an 8-digit hex id, upper-cased.
```

```
/// Upstream `_last_paragraph`: the last `w:p` anywhere inside the comment.
```

```
/// Upstream `_ensure_para_id`.
```

```
// A w14:paraId is non-zero and below 0x80000000.
```

```
/// Upstream `_comments_extended_root`.
```

```
/// The validating half of `_comments_extended_root(create=False)`.
```

```
/// Upstream `_xml_part_root`.
```

```
/// Upstream `_ensure_comment_identity`.
```

```
/// Upstream `_preflight_comments_extended_write`.
```

```
/// Upstream `_retarget_comment_identity`.
```

```
/// Upstream `_remove_comment_identity_rows`.
```

```
/// Upstream `_migrate_comment_extension`.
```

```
/// Upstream `_entry_for(create=False)`.
```

```
/// Upstream `_entry_for(create=True)`.
```

```
/// Upstream `require_comment_owner`: the comment's element in the live
/// comments part.
```

```
/// Upstream `_anchor_elements`: (start, end, reference run) in the body.
```

```
/// Validate `text`/`author`/`initials` for a new comment (upstream
/// `_validate_xml_characters` and the `author is required` check).
```

```
/// Upstream `_validate_xml_characters`.
```

```
/// A detached reference run (`CT_R._new_comment_reference_run`).
```

```
/// Insert `commentRangeStart` before `first`, then `commentRangeEnd` and a
/// reference run after `last` (upstream `insert_comment_range_*`).
```

```
/// `comment` and, transitively, its replies (comment ids are unique after
/// `preflight_comment_add`).
```

`crates/docrs/src/comments.rs`

```
/// Upstream `templates/default-comments.xml` (MIT; see `NOTICE.md`).
```

```
/// upstream `ST_DateTime.convert_from_xml` (never fails: unparseable
/// values become the Unix epoch, UTC).
```

```
/// `DocumentPart._comments_part`: the related comments part, or a new
/// `word/comments.xml` from the default template.
```

```
/// `CT_Comments._next_available_comment_id`.
```

```
// `w:id` is a signed 32-bit decimal; past it, reuse the lowest gap.
```

```
/// `_RunContentAppender.append_to_run_from_text`.
```

```
/// `Paragraph.add_run(text)`.
```

```
/// `CT_Comments.add_comment` plus the attribute writes of
/// `Comments.add_comment`.
```

```
/// Append a comment paragraph (`Comment.add_paragraph(text)` with the
/// default `CommentText` style) and migrate thread state.
```

```
/// Stage upstream `Comments.add_comment(text, author, initials)`: the new
/// comment (part created on demand) with its identity rows. `date` is the
/// `ST_DateTime` value (`None` → now). Returns (part, element, id).
```

```
/// Upstream `Span._isolate_edge_runs`.
```

`crates/docrs/src/compare.rs`

```
/// upstream XML `.text`: leading character data.
```

```
// the upstream XML library indexes element children only; text nodes are tails.
```

```
/// Canonical story form for semantically inert run splitting.
```

```
/// Upstream `_next_revision_id` over the finished stories and `working`.
```

```
/// Upstream `_next_id`: max of the shared counter and the attached scan.
```

```
/// Upstream `blocks._wrap_paragraph_content_as_insertion`.
```

```
/// Upstream `_token_regions`: `\S+|\s+` tokens diffed without autojunk.
```

```
/// Upstream `_paragraph_span`.
```

```
// Upstream `_numbering_ids`: definitions from `list_numbering`, and any
// failure (missing part, unresolvable paragraph numbering) means none.
```

`crates/docrs/src/composition.rs`

```
//! Cross-document composition (upstream `docx.composition`, the upstream Python library
//! 0.2.1, MIT; behavior re-implemented in Rust).
//!
//! [`insert_blocks_from`] copies a block range of a source document's body
//! after a destination anchor; [`append_document`] appends a whole source
//! body (optionally with its letterhead). Both reconcile styles
//! (`match_by_name` or `import_renamed`), remap numbering to fresh
//! definitions, copy images as parts with fresh relationships, recreate
//! external hyperlinks, rename colliding bookmarks (remapping REF-style
//! fields), reallocate content-control ids and pad adjacent tables, and
//! return a [`CompositionReport`].
//!
//! Every refusal condition is checked before the first staged write; all
//! writes go to one [`Txn`] committed as the last step, so a refusal leaves
//! the destination unchanged. The source is only read (`&Document`).
```

```
/// Python `repr()` of a string (quote choice and escapes of control
/// characters), used in finding details that upstream formats with `!r`.
```

```
/// Insertion-ordered string map with Python `dict` semantics.
```

```
/// The report while it is being built (dict insertion order matters for
/// case-insensitive rename lookups).
```

```
/// the upstream Python library's default styles, read when the source has no styles
/// part (upstream would create that part on the source).
```

```
/// upstream `rels.get(rId)` (the last record wins for duplicates).
```

```
/// Body children the upstream XML library iterates (elements, comments, PIs), `w:sectPr`
/// excluded.
```

```
/// upstream `document.sections`: `./w:body/w:p/w:pPr/w:sectPr |
/// ./w:body/w:sectPr` in document order.
```

```
/// Upstream `_refuse_unsupported_content`.
```

```
/// Upstream `_refuse_malformed_numeric_ids` over `(tree, root)` pairs.
```

```
/// Upstream `bookmarks._iter_field_instructions`: (concatenated
/// instruction, `w:instrText` nodes) per complex field closed under `root`.
```

```
/// Upstream `_preflight_bookmark_references`.
```

```
/// Upstream `_preflight_relationships`: every relationship-valued attribute
/// must be a remappable embedded image or external hyperlink.
```

```
/// Upstream `_refuse_unloadable_media`: every image must be one this
/// package can re-embed.
```

```
/// Upstream `_style_definitions`: `w:style` children by id and by
/// (casefolded name, type).
```

```
/// Upstream `_expand_style_chain`: breadth-first over basedOn/link/next.
```

```
/// Upstream `_normalized_style_bytes`: the definition without `styleId` and
/// rsid attributes, as a canonical string (prefixes, namespaces, attribute
/// order, text, comments and PIs; blank text between elements ignored, as
/// the upstream Python library parses with `remove_blank_text`).
```

```
/// Ordered int-keyed index (Python dict of int → element).
```

```
/// Upstream `_validated_numbering_graph`.
```

```
/// Upstream `_fresh_bookmark_name`: a Word-legal name of at most 40
/// characters not used (casefolded) in `existing`.
```

```
/// Upstream `_chained_source_definitions`: the source style ids
/// `elements` reach, in chain order, with their definitions.
```

```
/// Upstream `_preflight_numbering`: validate both graphs and allocate
/// every remap.
```

```
/// Upstream `_reconcile_styles` over the source style ids `wanted` (what
/// `chained_source_definitions` found for the copied elements): returns
/// the imported definitions (in the destination styles part).
```

```
/// Upstream `_remap_numbering` over clone sets of possibly different
/// destination parts.
```

```
/// Upstream `_copy_media`: images become (deduplicated) destination
/// image parts related from `part`.
```

```
/// Upstream `_recreate_hyperlinks`.
```

```
/// Upstream `_reconcile_bookmarks`.
```

```
/// Upstream `_reallocate_sdt_ids`.
```

```
/// Upstream `_compose` (body range after `anchor` in the main story).
```

```
/// The destination definition for a header/footer slot of the last
/// section, created from the template when the slot is linked (the upstream Python library
/// `is_linked_to_previous = False`).
```

```
/// Upstream `_copy_letterhead`.
```

```
/// Upstream `_defined_header_footer`: the definition Word shows for the
/// last source section's slot (walking linked sections backwards).
```

```
/// The letterhead slots `_copy_letterhead` carries, in upstream order.
```

```
/// `ST_OnOff` with the upstream Python library's `CT_OnOff` default (`True` when absent).
```

```
/// `Settings.odd_and_even_pages_header_footer`.
```

```
/// `Settings.odd_and_even_pages_header_footer = value`.
```

```
// `val = True` equals the attribute default, which the upstream Python library removes.
```

```
/// `CT_SectPr.titlePg_val`.
```

```
/// `for child in list(root): root.remove(child)` with the upstream XML library semantics: every
/// child node and its tail go; the leading text stays.
```

```
/// Upstream `_pad_adjacent_tables`.
```

```
/// Upstream `_remap_styleref_fields`.
```

```
/// Upstream `_remap_field_refs`: REF-style instructions and hyperlink
/// anchors inside the copied range that point at renamed bookmarks.
```

```
/// Upstream `_body_block_for_paragraph`: the top-level body block (a
/// paragraph or content control) containing `paragraph`.
```

```
/// Upstream `_source_range`: the physical slice of source body children
/// between the adjusted endpoints.
```

```
/// Upstream's private `_copy_letterhead` alone, with a fresh report (its
/// tests call it directly to reach letterheads inherited from earlier source
/// sections, which `append_document` refuses through the body preflight).
/// A test hook, not part of the stable API.
```

`crates/docrs/src/controls.rs`

```
//! Content controls (structured document tags) — upstream `controls.py`.
//!
//! Enumerate a document's controls by tag/alias, read their values and set
//! them type-correctly: text controls get their runs replaced (placeholder
//! state cleared), checkboxes flip `w14:checked` *and* their glyph,
//! dropdowns validate against their `w:listItem` choices, dates set
//! `w:fullDate` alongside the display text. Data-bound controls
//! (`w:dataBinding`) write the custom XML store Word re-syncs on open, then
//! update the visible surface. Every write is staged in one transaction and
//! committed only after every check passed.
//!
//! Adapted from the upstream Python library (MIT); see `NOTICE.md`.
```

```
/// Python `repr` of a string (single quotes unless the text holds one).
```

```
/// UTC calendar fields of a date stamp (upstream `_utc_date_stamp`).
```

```
/// Monday = 0 (Python `weekday()`).
```

```
// 1970-01-01 was a Thursday (weekday 3).
```

```
/// Upstream `_control_type`.
```

```
/// Upstream `_iter_sdts`: pre-order over first-choice children.
```

```
/// Upstream `_validate_ownership`.
```

```
/// Upstream `_validate_span_surface_edit`.
```

```
/// Upstream `_refuse_locked_control_content`.
```

```
/// Upstream `_refuse_control_write_restrictions`.
```

```
/// The `_refuse_control_surface` check of `links.py` and `notes.py`: every
/// control around the span must be an unlocked, unbound rich-text surface.
/// `what` names the inserted markup in the plain-text refusal.
```

```
/// Python `int(raw, 16)`: optional sign, optional `0x`, `_` separators,
/// surrounding whitespace.
```

```
/// Upstream `_declared_checkbox_state`: the declared glyph and font.
```

```
/// Upstream `_format_declared_date`.
```

```
/// Upstream `_control_level`.
```

```
/// upstream XML `parent.remove(node)`: the node leaves together with its tail (the
/// character data that follows it).
```

```
/// The text nodes directly following `node` (its the upstream XML library tail).
```

```
/// Upstream `Control._set_text`: replace the control's content with one run
/// of `text`, keeping the first run's formatting (block controls keep one
/// paragraph with its `w:pPr`).
```

```
/// `[\w.-]` of a Python `str` regex.
```

```
/// Length of `[A-Za-z_][\w.-]*` at `chars[at..]`.
```

```
/// Upstream `_prefix_map` (the `xmlns(?::prefix)?\s*=\s*['"]uri['"]` scan).
```

```
/// Upstream `_binding_namespaces`.
```

```
/// Upstream `_evaluate_store_xpath`.
```

```
/// `re.search(r"(^|/)[A-Za-z_][\w.-]*:", xpath)`.
```

```
/// `re.sub(r"(^|/)([A-Za-z_][\w.-]*)", r"\1_:\2", xpath)`.
```

```
/// Upstream `_eval_store_xpath` (with the default-namespace retry).
```

```
/// Upstream `_write_bound_store`: write `value` into the custom XML item the
/// binding names (staged in `txn`).
```

`crates/docrs/src/coreprops.rs`

```
/// A field of a `strptime` template: alternatives tried in order, each a
/// sequence of character classes (Python `_strptime` regexes).
```

```
/// `re.match` of `tokens` at the start of `text` (backtracking into
/// earlier alternatives only when a later token fails; no end anchor).
/// Records the field values and the consumed length.
```

```
// Python compiles the format with re.IGNORECASE.
```

```
/// `datetime.strptime(text, template)` for the four W3CDTF templates;
/// `None` on `ValueError`.
```

```
// "unconverted data remains" is a ValueError.
```

```
// `datetime(...)` rejects year 0 and leap seconds (60/61).
```

```
// Every template is tried; a later success wins (no `break` upstream).
```

```
// `([+-])(\d\d):(\d\d)` matched at the start; the sign is inverted.
```

```
// `datetime + timedelta` overflows outside years 1..=9999.
```

```
/// Text characters the upstream XML library accepts (XML 1.0 `Char`).
```

```
/// Python `str(datetime)` of an aware UTC instant.
```

```
/// The XML text a change writes, validated like the upstream setter.
```

```
/// `_get_or_add` + `.text = value` (+ the `xsi:type` of created/modified).
```

```
// ZeroOrOne with no successors: appended.
```

```
/// `CT_CoreProperties.new()` followed by `CorePropertiesPart.default`'s
/// assignments.
```

```
/// Upstream `OpcPackage._core_properties_part` inside `txn`.
```

```
// A stale `Override` for the missing part (Word leaves them behind)
// would become ambiguous next to the new one; the upstream Python library rewrites the
// content types from the parts it holds, so it keeps exactly one.
```

`crates/docrs/src/difflib.rs`

```
//! A faithful port of Python 3.13 `difflib.SequenceMatcher` (no `isjunk`,
//! `autojunk=True`) and `unified_diff`, used by text diffs and compare.
//!
//! Exactness matters: upstream reports and compare redlines are defined by
//! which matching blocks this algorithm picks, including its "popular
//! element" junk heuristic for sequences of 200+ items and the order in
//! which longest matches are extended.
```

```
// Popular elements leave b2j but are not "junk": `bjunk` is empty
// without `isjunk`, so upstream's junk-extension passes never match.
```

```
// difflib docs: SequenceMatcher(None, "abxcd", "abcd").get_matching_blocks()
```

`crates/docrs/src/document.rs`

```
/// The blank-document package: upstream `templates/default.docx` (MIT) with
/// docrs's bullet numbering; see `NOTICE.md`.
```

`crates/docrs/src/drawing.rs`

```
//! DrawingML drawings (upstream `docx/drawing/__init__.py`, MIT; see
//! `NOTICE.md`): picture detection, the embedded image, and picture
//! replacement.
//!
//! A [`Drawing`] is a live handle on one `w:drawing` element (document
//! identity, member, node id, freshness evidence) like the authoring
//! handles. [`Drawing::replace_picture`] keeps upstream's checks and their
//! order — no picture (`invalid_argument`), linked picture
//! (`unsupported_structure`), then the body-content protection gate — and
//! always writes a new image part, so other drawings sharing the old part
//! keep it; the old relationship stays behind.
```

`crates/docrs/src/fields.rs`

```
//! Field authoring — formulas, never values (upstream `fields.py` and
//! `_fieldcode.py`, MIT; see `NOTICE.md`).
//!
//! Authors PAGE/NUMPAGES/DATE simple fields, REF/PAGEREF cross-references,
//! SEQ captions and the TOC complex field. Every inserted field carries
//! placeholder result text and arms `w:updateFields`: this crate never
//! computes a field's value.
```

```
/// Upstream `_set_update_fields_on_open` (creates the settings part if
/// needed).
```

```
/// Upstream `_simple_field`.
```

```
/// Bookmark names as upstream `list_bookmarks` reports them (every
/// `w:bookmarkStart` in every story; a malformed id is upstream's raw
/// `ValueError`).
```

```
// Python dict semantics: a later key with the same fold wins.
```

`crates/docrs/src/formatting.rs`

```
/// Last default paragraph style (`_default_style_id`): raw `w:type` and
/// `w:default` in `("1", "true", "on")`.
```

`crates/docrs/src/image.rs`

```
//! Image characterization (upstream `docx/image/*`, the upstream Python library, MIT; see
//! `NOTICE.md`).
//!
//! [`Image::from_blob`] recognizes BMP, GIF, JPEG (JFIF and Exif), PNG and
//! TIFF by the same signatures, at the same offsets and in the same order as
//! upstream `docx.image.SIGNATURES`, and reads pixel size and resolution with
//! the same header walks (`bmp.py`, `gif.py`, `jpeg.py`, `png.py`,
//! `tiff.py`), including Python's `round` (ties to even) and `int()`
//! truncation in the derived values.
//!
//! Failures are [`crate::ErrorKind::InvalidArgument`] (the caller supplied
//! unusable image bytes) with a stable reason; [`upstream_exception`] names
//! the exception class upstream raises for the same input.
```

```
/// Python `round()` for floats (ties to even), then `int()`.
```

```
// The platform's base name, as `os.path.basename` (`ntpath` on Windows).
```

```
/// `os.path.splitext(filename)[1][1:]` (leading dots do not start an
/// extension).
```

```
/// Resolution assumed for an image whose header gives none usable (BMP's
/// zero pixels per metre, and [`Image::layout_dimensions`]).
```

```
/// Upstream `scaled_dimensions` over the native size `native_width` and
/// `native_height` give.
```

```
/// Upstream `SIGNATURES`, checked in order against the first 32 bytes.
```

```
/// Upstream `StreamReader`: reads at `base_offset + base + offset`.
```

```
/// `_MarkerFinder.next(start)`: `(marker_code, segment_offset)`.
```

```
// `stream.read(segment_length - 8)`: a negative count reads
// the rest of the stream.
```

```
/// `_TiffParser._dpi`.
```

`crates/docrs/src/links.rs`

```
//! Hyperlinks on existing text — upstream `links.py`, plus the span edge-run
//! isolation (`Span._isolate_edge_runs`) shared with bookmarks and notes.
//!
//! Adapted from the upstream Python library (MIT); see `NOTICE.md`.
```

```
/// Upstream `require_span_owner`.
```

```
/// `Span._validate_fresh` against the live tree.
```

```
/// Move `node` (with its upstream XML library tail) to the end of `parent`.
```

```
/// upstream XML `copy.deepcopy(element)` appended to `parent` (the tail is copied
/// too).
```

```
/// Upstream `Span._isolate_edge_runs` on a staged tree: split the boundary
/// runs so the span's runs hold exactly its text. Returns the span's new
/// `(start_offset, end_offset)`.
```

```
/// Next element/comment/PI sibling (upstream XML `getnext`).
```

```
/// upstream `styles.add_style("Hyperlink", CHARACTER, builtin=True)`
/// when the styles part lacks it (creating the styles part if needed).
```

`crates/docrs/src/markdown/render.rs`

```
/// Paragraph properties written in `CT_PPr` order.
```

```
/// Run properties written in `CT_RPr` order.
```

```
/// `CT_Compat` child order.
```

```
// CT_Settings: compat precedes docVars, rsids, mathPr, … .
```

```
// Header/footer references lead the section properties.
```

```
/// The largest extent a drawing may have (`ST_PositiveCoordinate`).
```

`crates/docrs/src/markdown/styles.rs`

```
/// `CT_TcBorders`, `CT_TblBorders` and `CT_PBdr` child order, strict and
/// transitional names together.
```

```
/// `CT_TcMar` and `CT_TblCellMar` child order.
```

```
// CT_TblPrBase order: tblStyleRowBandSize precedes tblBorders, shd and tblCellMar.
```

`crates/docrs/src/normalize.rs`

```
//! Search normalization with source mapping (upstream `_normalize.py` and
//! `search._normalized_with_map`).
//!
//! Normalization folds typographic punctuation and exotic spaces to ASCII,
//! deletes soft hyphens, collapses every run of Python whitespace to one
//! ASCII space and applies Python's full case folding (`ß → ss`). It is used
//! only for matching and anchor hashing; document text is never rewritten.
//!
//! [`normalized_with_map`] returns, for every normalized character, the
//! scalar index of the source character it came from, so expansions such as
//! `ß → ss` map both output characters back to one source position.
```

```
/// Upstream `NORMALIZE_CHARS` translation (`None` deletes the character).
```

`crates/docrs/src/notes.rs`

```
//! Footnotes and endnotes, including the note body and the reference mark —
//! upstream `notes.py`.
//!
//! Adapted from the upstream Python library (MIT); see `NOTICE.md`.
```

```
/// Upstream `_ensure_notes_part`: the related notes part, or a new
/// `word/{footnotes,endnotes}.xml` from the separator template.
```

```
/// Upstream `_next_note_id`: one past the highest non-separator id among
/// the root's direct note children.
```

`crates/docrs/src/numbering.rs`

```
//! Numbering enumeration, application and minimal authoring (upstream
//! `numbering.py`, MIT; see `NOTICE.md`).
//!
//! Applies *existing* numbering definitions and list styles to paragraphs and
//! reports what a document defines and uses. Exactly two canonical
//! definitions — one bullet, one decimal — can be created on demand
//! ([`ensure_bullet_definition`] / [`ensure_decimal_definition`], idempotent),
//! plus level-0 restarts ([`restart_numbering`]). Everything else refuses.
//!
//! Every mutation validates first and stages its writes in a [`Txn`]; a
//! refusal leaves the document unchanged.
```

```
/// `int(value)` with upstream's raw `TypeError`/`ValueError` mapped to
/// `invalid_argument`.
```

```
/// upstream XML `anchor.addnext(node)`: `node` goes after `anchor` *and its tail*.
```

```
/// upstream XML `anchor.addprevious(node)`.
```

```
/// Copy the element tree of `fragment` (well-formed XML) into `tree` as new
/// detached nodes scoped for insertion under `scope` (the upstream Python library
/// `parse_xml` of a template). Namespace prefixes come from the destination
/// scope; whitespace-only text between elements is dropped like the upstream Python library
/// `remove_blank_text`.
```

```
/// The styles part as upstream `document.styles` sees it: the related
/// part, or (when missing) the default template the upstream Python library would create.
```

```
/// The package has no styles part (upstream would create one on access).
```

```
/// `CT_Styles.get_by_name`: any `w:name` child with the value.
```

```
/// upstream `styles[key]` (UI name, then deprecated style-id lookup).
```

```
/// UI names of every style (upstream `{style.name for style in styles}`).
```

```
/// `CT_Style.type` parsed (`None` when the attribute is absent).
```

```
/// `CT_Styles.default_for(PARAGRAPH)`: the last explicit paragraph style
/// with `w:default` on.
```

```
/// upstream `get_style_id(style_name, PARAGRAPH)`.
```

```
/// Upstream `blocks._validated_style_id`.
```

```
/// `CT_P.style = value` exactly as the upstream Python library does it: reuse the first
/// `w:pStyle` (or add one in schema order); `None` removes every `w:pStyle`.
```

```
/// Upstream `_definitions`.
```

```
/// Upstream `_effective_paragraph_numbering`: `(numId, ilvl)` after
/// paragraph-style inheritance, `None` for unnumbered or numId 0.
```

```
/// Upstream `_selected_descendants`.
```

```
/// Upstream `_table_cell_address`: `(row, grid column, paragraph-in-cell)`.
```

```
/// `CT_NumPr` child order.
```

```
/// The numId `style_name` binds through its `basedOn` chain (numId 0 reads
/// as no binding).
```

```
/// Prefix- and attribute-order-independent structure signature (upstream
/// `_structural_signature`).
```

```
/// Upstream `_next_free_ids`.
```

```
/// Upstream `_ensure_definition` inside a transaction.
```

```
// Schema order: abstractNum* before num*.
```

`crates/docrs/src/oxml.rs`

```
//! Schema-aware WordprocessingML construction helpers (the behavior of
//! the upstream Python library's `oxml` layer that authoring operations rely on).
//!
//! Children are inserted in schema order using the same successor lists as
//! upstream `xmlchemy` (`insert_element_before`): a new child goes before the
//! first existing child named in its successor list, else at the end. Every
//! new element takes a prefix already in scope for its namespace (or declares
//! one on itself), so construction never disturbs existing namespace scopes.
```

```
// `_add_t` inserts before nothing in particular: append after rPr.
```

`crates/docrs/src/p1_xpath.rs`

```
/// Python type name the upstream XML library returns for a non-node-set result.
```

`crates/docrs/src/package/content_types.rs`

```
//! `[Content_Types].xml` validation and lookup (upstream
//! `_zipguard._parse_content_types`, `pkgreader._ContentTypeMap`).
```

`crates/docrs/src/package/diagnose.rs`

```
//! Typed triage of a file before opening it (upstream `diagnose`).
//!
//! Returns a [`PackageDiagnosis`] instead of failing, so untrusted input can
//! be classified first. `kind` names what the file is (`docx`, `dotx`,
//! `docm`, `dotm`, `xlsx`, `pptx`, `opc-unknown`, `not-a-zip`,
//! `encrypted-or-legacy-binary`, `unsafe-archive`, `corrupt-zip`, `missing`,
//! and the port-specific `resource-limit`).
```

`crates/docrs/src/package/diff.rs`

```
//! Part-by-part package comparison (upstream `diff_package`).
```

`crates/docrs/src/package/mod.rs`

```
/// Validate content types and the relationship graph (upstream
/// `PackageReader.from_file`), then eagerly parse the XML part kinds
/// upstream parses on open.
```

```
// Depth-first walk mirroring `_walk_phys_parts`.
```

`crates/docrs/src/package/names.rs`

```
//! OPC part-name legality for ZIP member names (upstream
//! `_zipguard._validate_member_name`).
```

`crates/docrs/src/package/rels.rs`

```
//! Relationship parts (upstream `pkgreader._validate_relationship_records`,
//! `_SerializedRelationships`, `_rels.py`, `PackURI`).
```

```
/// Python `posixpath.normpath` for an absolute path.
```

```
/// Part name the single internal `rel_type` relationship among `rels`
/// targets (upstream `part_related_by`); several make it ambiguous.
```

`crates/docrs/src/package/save.rs`

```
/// Resolve a symlink chain without requiring the final target to exist
/// (Python `os.path.realpath`, non-strict).
```

`crates/docrs/src/package/zip_read.rs`

```
/// Python `zipfile.MAX_EXTRACT_VERSION`.
```

```
/// Name after Python's sanitization (NUL truncation, Unicode-path field).
```

```
/// Python `ZipInfo._decodeExtra`: ZIP64 sizes and the Unicode path field.
```

```
/// Python `_sanitize_filename` on POSIX: truncate at the first NUL.
```

`crates/docrs/src/parts.rs`

```
//! On-demand creation of standard parts, as the upstream Python library does when an
//! operation touches a part the package lacks (templates from upstream
//! `src/docx/templates`, MIT; see `NOTICE.md`).
```

`crates/docrs/src/replace.rs`

```
/// Upstream `_validate_writable_text`.
```

```
/// Canonical form of an element subtree (stands in for upstream XML `c14n`).
```

```
/// Upstream `_tracked_layering_context`: the enclosing insertion of each
/// atom and whether the span extends the author's own insertion.
```

```
/// Upstream `Span._narrow_to_change`.
```

```
/// Upstream `Span._replace` (untracked), as a pure plan.
```

```
/// Upstream `_tracked_layering_context`.
```

```
/// Upstream `Span._tracked_replace`, as a plan.
```

`crates/docrs/src/revision.rs`

```
//! Revision enumeration and resolution (upstream `revision.py`, MIT; see
//! `NOTICE.md`).
//!
//! [`Document::revisions`] enumerates every tracked change across every
//! story part: insertions, deletions, moves, run/paragraph/paragraph-mark
//! format changes, table-row markers and the exotic remainder (table/cell
//! property changes, section and numbering changes, custom-XML ranges),
//! which are counted but never resolved.
//!
//! Resolution follows upstream exactly: accepting applies a change
//! (insertions unwrap, deletions disappear), rejecting undoes it (insertions
//! disappear, deleted text returns as live `w:t`); moves resolve as paired
//! units; paragraph-mark revisions join or remove paragraphs; row markers keep
//! or remove rows (a table's last row takes the table with it). Every
//! dependency a resolution can touch is validated first, and all writes are
//! staged in one [`Txn`], so a refusal leaves the document and every handle
//! unchanged. Discarded content takes its comments (anchors, bodies,
//! `commentsExtended`, `commentsIds`, `commentsExtensible` rows), note bodies
//! and now-unreferenced relationships with it.
//!
//! A [`Revisions`] snapshot and its [`Revision`] items carry freshness
//! evidence (document identity plus the identity signature of every
//! enumerable revision); any change to the revision set makes them stale.
```

```
/// Upstream `_REVISION_TYPES` (tag → type), by `w:` local name.
```

```
/// Upstream `_MARKUP_SCAN_TAGS` beyond the enumerated types.
```

```
/// Whether `id` is an element upstream `Document.revisions` enumerates.
```

```
/// Whether `id` is any revision markup (upstream `_MARKUP_SCAN_TAGS`).
```

```
/// Upstream `_revision_type_of`.
```

```
/// upstream XML `element.iter(*tags)`: descendant-or-self `w:` elements named in `tags`.
```

```
/// upstream XML `len(element)`: element, comment and PI children.
```

```
/// Python `repr` of a string (simple quoting rules).
```

```
/// Python `repr` of a list of strings.
```

```
/// `_parse_hh_mm_ss_ff`: `HH[:?MM[:?SS[{.,}f+]]]`.
```

```
/// Upstream `_parse_date`.
```

```
/// Upstream `_is_paragraph_mark_revision`.
```

```
/// Upstream `_iter_revision_nodes` (pre-order over first-choice children).
```

```
/// Upstream `_enumerate_revisions`.
```

```
/// Upstream `_is_in_story`.
```

```
/// Upstream `_related_xml_root`: the single related live-XML part or a
/// refusal for an ambiguous/opaque one.
```

```
/// Upstream `_move_units`.
```

```
/// Upstream `_validate_moves`.
```

```
/// Upstream `_comment_id` / `_note_id` (malformed → refusal).
```

```
/// Upstream `_validate_comment_marker_ids`.
```

```
/// Upstream `_next_paragraph_sibling`.
```

```
/// Upstream `_validate_paragraph_mark_joins`.
```

```
/// Upstream `_resolution_discard_roots`.
```

```
/// Upstream `_validate_destructive_closure`.
```

```
/// Upstream `_refuse_unaccounted_markup` (`enumerated` is the current
/// revision enumeration, taken before any mutation).
```

```
/// Upstream `_validate_note_cleanup_graph`.
```

```
/// Upstream `_validate_cleanup_dependencies`.
```

```
/// Upstream `_validate_comment_cleanup_graph`.
```

```
/// Upstream `_preflight_resolution` (`enumerated`: the caller's freshness
/// enumeration of the same trees).
```

```
/// Upstream `_discard_element`: detach a subtree and prune what only it used.
```

```
/// Upstream `_resolve_one`.
```

`crates/docrs/src/search.rs`

```
/// Upstream `_collect_block_atoms` (field depth shared across a story).
```

```
/// Every atom of one story, in document order (upstream `_story_atoms`).
```

```
/// Upstream `_include_atom`.
```

```
// Stable: unranked keep document order after ranked ones.
```

`crates/docrs/src/sections.rs`

```
//! Sections, headers and footers (upstream upstream `section.py`,
//! `oxml/section.py`, `parts/hdrftr.py`, `parts/document.py`,
//! `settings.py` / `oxml/settings.py`; MIT, see `NOTICE.md`).
//!
//! [`Section`] is a live handle on a `w:sectPr` of the main document
//! (`Document::sections`, upstream `Sections`). Page setup is read with
//! [`Section::setup`] and written with [`Section::set`], a batch of
//! [`SectionChange`]s applied in order exactly like the upstream setters.
//!
//! [`HeaderFooter`] mirrors upstream `_Header` / `_Footer`: it is a
//! (section, header-or-footer, type) triple, not an element handle.
//! `is_linked_to_previous` reports whether the section has its own
//! definition; assigning `false` adds a definition part (from upstream's
//! `default-header.xml` / `default-footer.xml` at the next free
//! `word/header%d.xml` / `word/footer%d.xml`), assigning `true` removes the
//! reference and drops the relationship. Content access goes through
//! [`HeaderFooter::definition`] (upstream `_get_or_add_definition`, which
//! follows prior sections and creates a definition on the first section
//! when none exists) and [`crate::authoring::BlockContainer`].
//!
//! Every write validates first, stages in a [`Txn`] and commits last.
```

```
/// `./preceding::w:sectPr[1]`: the nearest `w:sectPr` before `sect` in
/// document order that is not an ancestor.
```

```
/// `w:{role}Reference` with `w:type` and `r:id`, inserted before the first
/// `CT_SectPr._tag_seq` child (after existing references).
```

```
/// `DocumentPart.add_header_part()` / `add_footer_part()` + reference.
```

```
/// The part a reference's `r:id` targets (`related_parts[rId]`).
```

```
/// `CT_Settings` child order from `w:documentProtection` on (with
/// namespaces; `m:mathPr` and `sl:schemaLibrary` are not `w:`).
```

```
// p-based section: the paragraph holding the sectPr and the p/tbl
// before it; body-based: the p/tbl before the sectPr.
```

```
/// `CT_Settings` child order from `w:trackRevisions` on (with
```

`crates/docrs/src/story.rs`

```
/// Ancestors of `element` from its parent up to and including `root`
/// (upstream `_container_elements`).
```

```
/// Upstream `_iter_block_elements`: the single definition of block identity.
```

```
// Text boxes are walked depth-first right after their paragraph.
```

`crates/docrs/src/styles.rs`

```
/// The default styles part (upstream `templates/default-styles.xml`).
```

```
/// Python `int(text)` for `ST_DecimalNumber` (surrounding whitespace, sign
/// and digit-group underscores allowed).
```

```
/// `CT_OnOff` child value: absent → `None`; present without `w:val` → true.
```

```
/// First `w:style` with `w:styleId == style_id` (`CT_Styles.get_by_id`).
```

```
/// First `w:style` whose `w:name/@w:val` is `internal_name`
/// (`CT_Styles.get_by_name`).
```

```
/// `w:styleId` → element, later duplicates winning (upstream
/// `formatting._styles_index`).
```

`crates/docrs/src/styles_write.rs`

```
//! Writing the style collection (upstream `styles/styles.py`
//! `add_style`, `styles/style.py` setters and `delete`, `styles/latent.py`
//! and `oxml/styles.py`; MIT, see `NOTICE.md`).
//!
//! [`StyleRef`] and [`LatentStyleRef`] are live handles on a `w:style` /
//! `w:lsdException` element of the styles part (document identity, member,
//! node id and freshness evidence, like the authoring handles). Every
//! mutation re-validates its handle, validates its arguments, stages in a
//! [`Txn`] and commits last, so a refusal leaves the document unchanged.
//!
//! Like upstream `document.styles`, the operations that add something
//! ([`Document::add_style`], [`Document::add_latent_style`],
//! [`Document::set_latent_defaults`]) create the default styles part when
//! the document has none, and the latent-style operations add
//! `w:latentStyles` when missing (upstream `get_or_add_latentStyles`).
//! Lookups ([`Document::style`], [`Document::latent_style`]) never create
//! anything; [`Document::ensure_styles_part`] creates the part explicitly.
```

```
/// xmlchemy `_add_<tag>`: a new `w:local` child in `CT_Style` order.
```

```
/// `XsdInt` validation (`ST_DecimalNumber`).
```

```
/// `ST_OnOff.convert_to_xml` (`XsdBoolean`): `"1"` / `"0"`.
```

```
/// The styles part inside `txn` (created from the default template, as
/// upstream `DocumentPart._styles_part`).
```

```
// A stale `Override` for the missing part (Word leaves them behind)
// would become ambiguous next to the new one; the upstream Python library rewrites
// the content types from its parts and keeps exactly one.
```

```
/// `CT_Styles.get_or_add_latentStyles` (before the first `w:style`).
```

```
/// Upstream `Styles.__getitem__` element lookup: by internal name, else (the
/// deprecated path) by style id.
```

```
/// `w:type` of a style element (`BaseStyle.type`: paragraph when absent).
```

```
// `name_val`: remove, then add a new `w:name` when not None.
```

```
/// `semiHidden_val` / `locked_val` / `unhideWhenUsed_val` / `qFormat_val`
/// setters: remove the child, then add a new one when `value` is true
/// (with `val` set, i.e. no attribute, when `set_val`).
```

```
// `style_name in self` (BabelFish applied again by __contains__).
```

`crates/docrs/src/tableops.rs`

```
//! Narrow, guarded table operations (upstream `tableops.py`).
//!
//! Guards are cell-wise: an operation refuses when the cells or rows it
//! actually touches participate in a merge or hold a nested table — a merged
//! header row elsewhere does not block edits to plain data cells. Cell
//! updates route through the replacement machinery (`replace.rs`), so
//! formatting inheritance and refusal atomicity are the same as for body
//! text; tracked cell updates author `w:ins`/`w:del` exactly as upstream
//! `Span.replace(tracked=True)` does for a cell's text.
//!
//! Tables are addressed through a live [`Table`] handle from
//! [`find_table`]: document identity, the `w:tbl` element and freshness
//! evidence (story root, parent, structural generation). Row and cell
//! addresses are the upstream Python library's: 0-based rows, layout-grid columns, merged
//! cells repeated per spanned grid column and vertically continued cells
//! resolved to the cell that starts the merge.
```

```
// the upstream Python library raises a plain ValueError for these shapes.
```

```
/// `CT_Tc.grid_span` (default 1).
```

```
/// `CT_Tc.vMerge`: `None` without `w:vMerge`; its `w:val` defaults to
/// `continue`.
```

```
/// `CT_Row.grid_before`.
```

```
/// `CT_Row.grid_after`.
```

```
/// `CT_Row.tc_at_grid_offset`.
```

```
/// `CT_Tc._tc_above`.
```

```
/// `_Row.cells`: the `w:tc` for each populated layout-grid cell (spans
/// repeated, vertical continuations resolved upward).
```

```
/// `_Cell.text`.
```

```
/// `[[cell.text for cell in row.cells] for row in table.rows]`.
```

```
/// `_refuse_row_op`.
```

```
/// `_cell_at`: (`w:tc`, owning `w:tr`).
```

```
// `paragraph.add_run(new_text)`.
```

```
/// Upstream `Span._replace(tracked=True)`.
```

```
// Upstream validates, then narrows the span to the changed interval.
```

```
// Run content after the matched node moves behind the revision, each
// moved node with its upstream XML library tail.
```

```
/// `_refuse_tracked_template_row`: revision markup at row level (not
/// inside any cell).
```

```
/// `_copied_cell_template_rpr`: the one proved direct `w:rPr` of a plain
/// template cell (or `None`), refusing complex cells.
```

```
// `paragraph.clear()`: every element child except pPr (with tails).
```

`crates/docrs/src/textdiff.rs`

```
//! Human-readable semantic text diff (upstream `_textdiff.py`).
//!
//! Per-story unified diffs of `[kind] text` block lines (no block index in
//! the label, so one insertion does not shift every later line).
//! [`pending_changes`] diffs one document's `original` view against its
//! `current` view: what accepting every revision would change.
```

`crates/docrs/src/tracked.rs`

```
/// Upstream `_next_revision_id`: one above the highest revision id in any
/// story (staged trees take precedence over live ones).
```

```
/// Upstream `_pieces_in_range`.
```

```
/// Upstream `_hollowed_bookmarks(atoms, end_offset)`: names of the
/// bookmarks whose every text node the edit empties.
```

```
/// Upstream `_set_preserved_text`: the element's text, with `xml:space`
/// kept only when an edge is whitespace.
```

```
/// Upstream `blocks._stamp_paragraph_mark`: a `w:local` revision on the
/// paragraph mark (`w:pPr/w:rPr`).
```

```
/// Upstream `blocks._named_bookmarks_in`: names of non-point, non-`_GoBack`
/// bookmarks with a marker in `paragraph`.
```

```
/// Upstream `CT_RunTrackChange.add_tracked_run`.
```

`crates/docrs/src/txn.rs`

```
/// upstream `default_content_types`: `(extension, content type)` pairs it
/// writes as `Default` entries.
```

```
/// Claim the lowest unused `rIdN`.
```

```
/// `PackURI.idx`: trailing number of `[a-zA-Z]+[1-9][0-9]*` at the start of
/// the extension-less file name.
```

```
/// A part with the SHA-1 `sha1` reached by an `IMAGE` relationship, the
/// first in the walk's order.
```

```
/// The reference implementation's next image part number: the lowest
/// that no part reached by an `IMAGE` relationship carries.
```

`crates/docrs/src/wml.rs`

```
// the upstream XML library's nsmap never contains the implicit `xml` binding.
```

```
/// upstream XML `element.text = value`: replace the character data before the first
/// child node (creating or removing the text node as needed).
```

`crates/docrs/tests/atomic_save.rs`

```
//! Atomic save and late-failure behavior (upstream
//! `test_audit_late_failure_atomicity.py` save cases, `patch_save` docs).
```

`crates/docrs/tests/authoring.rs`

```
//! Inherited the upstream Python library authoring API: XML effects frozen from the pinned
//! oracle, refusal atomicity and live-handle freshness.
```

`crates/docrs/tests/authoring_more.rs`

```
//! The rest of the inherited authoring API (P7): paragraph format with line
//! spacing rules, fonts with theme colors, tab stops, inline-shape sizes,
//! tables (merge, rows, columns, cells, nested tables), comment ranges,
//! pictures from a path, inner content and style objects. XML expectations
//! were checked against the pinned oracle through the `m7-inherited-*` ops
//! cases; every refusal is checked for atomicity with `patch_bytes`.
```

`crates/docrs/tests/blocks.rs`

```
//! Block-operation contracts (upstream `blocks.py`): section and rich block
//! insertion, tracked paragraph delete/replace, anchor authority, refusal
//! atomicity and the changed-part budget. Expected values are frozen from
//! the pinned oracle.
```

`crates/docrs/tests/bookmarks.rs`

```
//! Bookmarks (upstream `bookmarks.py`): listing, exact-span creation with
//! edge-run isolation, reference-aware deletion, refusal atomicity and span
//! freshness. Expected values are frozen from the pinned oracle (see
//! `tests/ops/m4-bookmarks-*.json`).
```

`crates/docrs/tests/comments.rs`

```
//! M5 comment contracts (oracle-independent; expected values frozen from
//! the pinned upstream oracle): authoring, threads, resolution, deletion,
//! refusal atomicity and comment-handle freshness.
```

`crates/docrs/tests/composition.rs`

```
//! Composition contracts (upstream `composition.py`): range selection,
//! style/numbering/media/hyperlink/bookmark reconciliation, letterheads,
//! refusal atomicity, source immutability and handle freshness. Expected
//! values are frozen from the pinned oracle (the matching ops cases in
//! `tests/ops/m7-composition-*.json` compare them live).
```

`crates/docrs/tests/controls.rs`

```
//! Content controls (upstream `controls.py`): enumeration, typed setters,
//! data binding, refusal atomicity and handle ownership. Expected values are
//! frozen from the pinned oracle (see `tests/ops/m4-controls-*.json`).
```

`crates/docrs/tests/coreprops.rs`

```
//! Core properties (`opc/coreprops.py`, `oxml/coreprops.py`): the upstream test runner
//! `doc-coreprops` scenarios and `tests/opc/test_coreprops.py` assertions,
//! with XML frozen from the pinned oracle; refusal atomicity.
```

```
// tests/opc/test_coreprops.py: it_can_change_the_{string,date}_property_values
```

```
// it_knows_the_revision_number
```

`crates/docrs/tests/drawing.rs`

```
//! `Drawing.has_picture` / `image` / `replace_picture` regressions
//! (upstream `tests/paper/test_missing_apis.py::DescribePictureReplace` and
//! the protection matrix row "picture"), oracle-independent.
```

```
/// `_bmp(r, g, b)` from upstream `test_missing_apis.py`.
```

`crates/docrs/tests/fields.rs`

```
//! Field authoring contracts (upstream `fields.py`, `_fieldcode.py`):
//! placeholders, update-on-open, TOC structure, self-consistency with the
//! in-field guard, refusal atomicity. Expected values are frozen from the
//! pinned oracle.
```

`crates/docrs/tests/formatting.rs`

```
//! Effective-format resolver (upstream `formatting.py`): the observable
//! assertions of `tests/paper/test_formatting.py` and the formatting
//! regressions, with values frozen from the pinned oracle.
```

```
// Frozen from the oracle (which adds the default styles part first).
```

`crates/docrs/tests/image.rs`

```
//! Image characterization regressions (expected values frozen from the
//! pinned oracle, `docx.image.image.Image.from_blob`). Inputs are tiny
//! images generated from code (see `tests/ops/m4-image-characterize.json`).
```

`crates/docrs/tests/kernel.rs`

```
//! M1 preservation-kernel contracts over the frozen upstream corpus
//! (upstream `test_kernel.py`, `test_manifest.py`, `test_audit_package.py`).
```

`crates/docrs/tests/links.rs`

```
//! Hyperlinks (upstream `links.py`): wrapping, relationships on the owning
//! story part, the Hyperlink character style, refusal atomicity and span
//! ownership/freshness. Expected values are frozen from the pinned oracle
//! (see `tests/ops/m4-links-*.json`).
```

`crates/docrs/tests/markdown.rs`

```
//! Markdown → DOCX, one feature per test. Every conversion is exported
//! (patch-saved), reopened through the guarded reader and inspected from
//! the reopened package. With `DOCRS_MARKDOWN_EXPORT=<dir>` each
//! exported file is also written there (`<test>.docx`) for inspection in
//! Word, another office suite or a Markdown converter (`tools/markdown_check.sh`).
```

`crates/docrs/tests/notes.rs`

```
//! Footnotes and endnotes (upstream `notes.py`): part creation, ids, marks,
//! stacking order, refusal atomicity and span reuse. Expected values are
//! frozen from the pinned oracle (see `tests/ops/m4-notes-*.json`).
```

`crates/docrs/tests/numbering.rs`

```
//! Numbering contracts (upstream `numbering.py`): report shape, application,
//! canonical authoring, restarts, refusal atomicity. Expected values are
//! frozen from the pinned oracle.
```

```
// Frozen from the oracle: minimal.docx defines numIds 1..=9.
```

`crates/docrs/tests/properties.rs`

```
// DOCRS_PROPTEST_CASES overrides the default (e.g. 400 for release checks).
```

`crates/docrs/tests/properties_release.rs`

```
//! Release-gate properties (M7): random mixed edit sequences commit fully or
//! not at all, normalization source maps stay aligned, malformed
//! relationships and arbitrary namespace prefixes never panic and never
//! break round trips.
```

`crates/docrs/tests/protection_matrix.rs`

```
/// `CT_Settings` children in schema order.
```

`crates/docrs/tests/revision.rs`

```
//! M5 revision contracts (oracle-independent; expected values frozen from
//! the pinned upstream oracle): enumeration, accept/reject algebra, paired
//! moves, closure refusals, refusal atomicity and handle freshness.
```

`crates/docrs/tests/search.rs`

```
//! M2 read/locate regressions (values frozen from the pinned oracle; the
//! full cross-check is `docrs-compat m2-parity`).
```

`crates/docrs/tests/sections.rs`

```
//! Sections, headers/footers and the even/odd setting (upstream
//! `section.py`, `parts/hdrftr.py`, `settings.py`): page setup, definition
//! creation from the bundled templates, reference removal, refusal
//! atomicity and handle freshness. XML expectations were checked against the
//! pinned oracle through the `m7-inherited-*` ops cases.
```

`crates/docrs/tests/styles.rs`

```
//! Style collection read API (upstream `styles` package): the read-side
//! scenarios of the inherited the upstream test runner features `sty-style-props`,
//! `sty-access-latent-styles`, `sty-latent-props` and `doc-styles`, with
//! values frozen from the pinned oracle.
```

```
// Frozen from the oracle over the upstream minimal fixture.
```

`crates/docrs/tests/styles_write.rs`

```
//! Style writing (`styles/styles.py` add_style, `styles/style.py` setters
//! and delete, `styles/latent.py`): XML frozen from the pinned oracle,
//! refusal atomicity and handle freshness.
```

```
// Frozen from the oracle (same calls on the same XML).
```

`crates/docrs/tests/tableops.rs`

```
//! Table operations (upstream `tableops.py`): oracle-independent
//! regressions with expected values frozen from the pinned oracle, refusal
//! atomicity (the package is byte-identical after every refusal) and live
//! table-handle freshness.
```

```
/// The upstream `_doc_with_simple_table()` shape.
```

```
// Frozen from the oracle: `[[c.text for c in row.cells] for row in rows]`.
```

```
// Frozen from the oracle (`update_cell(..., tracked=True)`).
```
