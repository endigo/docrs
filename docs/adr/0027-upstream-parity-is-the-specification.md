# 0027. Upstream parity is the specification

- Status: Accepted
- Date: 2026-12-03

## Context

docrs is a function-by-function port of the upstream Python editing library (MIT), which builds on an upstream Python DOCX library, the upstream XML library and Python. Upstream reports, refusals and XML effects are the compatibility contract, including quirks of Python (`int()`, `round()`, `repr`, `str.casefold`, `strptime`, `posixpath`, `difflib`), of the upstream XML library (`.text`/`.tail`, `addnext`, `remove`, `deepcopy`) and of the schema order the DOCX library's `xmlchemy` uses. More than 400 comments named the upstream function, quirk or schema rule each Rust function reproduces.

docrs ports the editing contracts of an upstream Python library. Each contract test file states which upstream module or test it mirrors and that its expected values were frozen from the pinned oracle checkout; the live comparison runs in docrs-compat.

## Decision

- Each ported function reproduces its upstream counterpart exactly, quirks included, unless ADR 0026 records a deviation. Examples: later duplicate style ids win; a later successful W3CDTF template wins because upstream has no `break`; `xml:space` is kept only when an edge is whitespace; the upstream XML library moves an element's tail with it; Python's `$` matches before a trailing newline in bookmark-name checks; `int()` accepts underscores and Unicode digits.
- New children go in schema order, using the successor lists of upstream `xmlchemy`/`CT_*` `_tag_seq` (`CT_PPr`, `CT_RPr`, `CT_Style`, `CT_SectPr`, `CT_Settings`, `CT_NumPr`, `CT_Compat`, `CT_TblPrBase` and the border and margin elements).
- Default parts (styles, comments, header/footer, notes separators, the blank document) come from upstream's templates (MIT, see NOTICE.md). The blank document also carries docrs's bullet numbering.
- The function-to-upstream mapping below replaces the per-function comments. Use it to find the reference implementation when changing a function.

### Further upstream behaviour

- Further quirks kept: a `w:id` is a signed 32-bit decimal and past it the lowest gap is reused; a `w14:paraId` is non-zero and below 0x80000000; creating a missing part also drops a stale content-type `Override` for it, as upstream rewrites content types from the parts it holds; dates use Python's `weekday()` (Monday 0) and `datetime` range (years 1–9999, no leap seconds); Python dict semantics make a later key with the same fold win; a missing styles part is created from the default template wherever upstream evaluates `document.styles`, and lookups never create one.
- Release-gate property tests check that random mixed edit sequences commit fully or not at all, normalization maps stay aligned, and malformed relationships or arbitrary prefixes never panic. `DOCRS_MARKDOWN_EXPORT=<dir>` writes each Markdown test's output for inspection in Word.

### Module contracts

- `blocks`: operations compose whole paragraphs after an anchor; every selected paragraph shares one parent, and ranges crossing story regions, tables or content controls refuse. Tracked deletion moves the paragraph's runs into `w:del` (`w:t` → `w:delText`, `rPr` kept) and stamps the paragraph mark, so accepting a deletion or rejecting an insertion removes the paragraph.
- `bookmarks`: creation wraps an exact span; ids are unique across every story; deletion removes only the markers and refuses while a field or internal hyperlink still references the name.
- `composition`: reconciles styles (`match_by_name` or `import_renamed`), remaps numbering to fresh definitions, copies images with fresh relationships, recreates external hyperlinks, renames colliding bookmarks (remapping REF fields), reallocates content-control ids and pads adjacent tables. Every refusal is checked before the first staged write; the source is only read.
- `controls`: text controls get their runs replaced (placeholder state cleared), checkboxes flip `w14:checked` and their glyph, dropdowns validate against `w:listItem`, dates set `w:fullDate` with the display text; data-bound controls write the custom XML store Word re-syncs on open, then the visible surface.
- `difflib`: an exact port of Python 3.13 `SequenceMatcher` (no `isjunk`, `autojunk=True`) and `unified_diff`, because reports and compare redlines depend on which matching blocks it picks, including the popular-element heuristic for 200+ items.
- `drawing`: `replace_picture` keeps upstream's check order (no picture, linked picture, protection) and always writes a new image part, so drawings sharing the old part keep it.
- `fields`: inserted fields carry placeholder results and arm `w:updateFields`; docrs never computes a field value.
- `image`: formats are recognised by upstream's signatures, offsets and order, with its header walks, Python `round` (ties to even) and `int()` truncation; `upstream_exception` names the exception upstream raises.
- `normalize`: folds typographic punctuation and exotic spaces to ASCII, deletes soft hyphens, collapses Python whitespace and case-folds fully, for matching and anchor hashing only, with a map from each output character to its source scalar.
- `numbering`: applies existing definitions and list styles; only one canonical bullet and one decimal definition can be created (idempotent), plus level-0 restarts; everything else refuses.
- `diagnose`: classifies a file without failing (`docx`, `dotx`, `docm`, `dotm`, `xlsx`, `pptx`, `opc-unknown`, `not-a-zip`, `encrypted-or-legacy-binary`, `unsafe-archive`, `corrupt-zip`, `missing`, `resource-limit`).
- `revision`: enumerates every tracked change in every story; exotic kinds (table and cell properties, section and numbering changes, custom XML) are counted, never resolved. Accept and reject follow upstream; moves resolve in pairs; a table's last row takes the table with it; discarded content takes its comments, note bodies and unreferenced relationships; any change to the revision set makes snapshots stale.
- `sections`: `HeaderFooter` is a (section, kind, type) triple, not an element handle; unlinking adds a definition from upstream's template at the next free `word/header%d.xml`, linking removes the reference and relationship; `definition` follows prior sections and creates one on the first section when none exists.
- `styles_write`: adding operations create the default styles part (and `w:latentStyles`) when missing; lookups never create; `ensure_styles_part` creates it explicitly.
- `tableops`: guards are cell-wise (a merge or nested table elsewhere does not block plain cells); cell updates go through the replacement machinery, and tracked updates author `w:ins`/`w:del` as `Span.replace(tracked=True)`; rows are 0-based and columns are layout-grid columns, merged cells repeated per spanned column and vertical continuations resolved to the cell that starts the merge.
- `textdiff`: per-story unified diffs of `[kind] text` lines without block indices, so one insertion does not shift every later line; `pending_changes` diffs the `original` view against `current`.

### Function mapping

Where a Rust function ports one upstream function, this is its counterpart.

| Rust | Upstream counterpart |
| --- | --- |
| **`authoring.rs`** | |
| `insert_first` | upstream XML `parent.insert(0, child)` |
| `remove` | upstream XML `parent.remove(element)` |
| `remove_all` | xmlchemy `_remove_<tag>` |
| `clear_except` | `./*[not(self::w:<keep>)]` removal (`clear_content`) |
| `STYLE_SEQ` | `CT_Style` child order (upstream `CT_Style._tag_seq`) |
| `Host` | The element whose `w:pPr` / `w:rPr` a `ParagraphFormat` or `Font` edits |
| `host_ppr` | `get_or_add_pPr` for `host` |
| `host_rpr` | `get_or_add_rPr` for `host` |
| `add_w` | `insert_element_before(*successors)` for a new `w:local` child |
| `run_text` | `CT_R.text` |
| `paragraph_text` | `CT_P.text` (runs and hyperlink runs) |
| `twips_measure` | `ST_TwipsMeasure.to_xml` (XsdUnsignedLong validation on the EMU value) |
| `signed_twips_measure` | `ST_SignedTwipsMeasure.to_xml` (XsdInt validation on the EMU value) |
| `parse_twips_measure` | `ST_TwipsMeasure.convert_from_xml` → EMU |
| `py_float` | Python `float(text)` |
| `resolve_style_id` | `StoryPart.get_style_id(style_or_name, style_type)` |
| `set_run_text` | `CT_R.text = text` (`clear_content` + `_RunContentAppender`) |
| `set_run_style` | `CT_R.style = style_id` |
| `set_paragraph_style_id` | `CT_P.style = style_id` |
| `add_run_in` | `Paragraph.add_run(text, style)` within a transaction |
| `fill_paragraph` | `paragraph.add_run(text)` + `paragraph.style = style` for a new paragraph |
| `add_body_paragraph` | `CT_Body.add_p()` (before `w:sectPr`) |
| `add_image_part` | `ImageParts._add_image_part(image)` |
| `get_or_add_image_part` | `ImageParts.get_or_add_image_part` |
| `next_id` | `StoryPart.next_id` |
| `new_pic_inline` | `CT_Inline.new_pic_inline(shape_id, rId, filename, cx, cy)` built under `scope` (detached) |
| `add_picture_in` | `Run.add_picture` (`StoryPart.new_pic_inline` + `add_drawing`) |
| `block_width` | `Document._block_width` |
| `new_tbl` | `CT_Tbl.new_tbl(rows, cols, width)` (`_tbl_xml`) |
| `set_cell_width` | `CT_Tc.width = emu` (`w:tcPr/w:tcW` with `w:type="dxa"`) |
| `add_tc` | `CT_Row.add_tc()` (`<w:tc><w:p/></w:tc>` appended) |
| `table_cells` | `Table._cells` |
| `set_alignment_xml` | `CT_PPr.jc_val = value` (after `get_or_add_pPr`) |
| `on_off_val` | `CT_OnOff.val` of `element` (`True` when `w:val` is absent) |
| `set_spacing_line` | `CT_PPr.spacing_line = value` (EMU |
| `set_spacing_line_rule` | `CT_PPr.spacing_lineRule = value` (XML token |
| `apply_format` | `ParagraphFormat` setters on `element` (`w:p` or `w:style`), applied in … |
| `parse_signed_twips` | `ST_SignedTwipsMeasure.convert_from_xml` → EMU (`int(round(float(s)))` twips, or a universal … |
| `spacing_line_rule` | `CT_PPr.spacing_lineRule` (MULTIPLE when only `w:line` is present) |
| `read_format` | `ParagraphFormat` getters for `element` (`w:p` or `w:style`) |
| `apply_font` | `Font` setter for one change on `r` (`w:r` or `w:style`) |
| `parse_hps_measure` | `ST_HpsMeasure.convert_from_xml` → EMU |
| `read_font` | `Font` getters for `element` (`w:r` or `w:style`) |
| `style_of` | `StoryPart.get_style(style_id, style_type)` on a read-only snapshot |
| `add_container_paragraph` | `_element.add_p()` |
| `add_container_table` | `CT_Tbl.new_tbl(rows, cols, width)` + `_element._insert_tbl(tbl)` |
| `py_int_hex` | Python `int(text, 16)` |
| `get_or_add_trpr` | `CT_Row.get_or_add_trPr()` |
| `MergeGeometry` | Merge geometry over one table (upstream `CT_Tc` positional helpers) |
| `MergeGeometry::span_dimensions` | `CT_Tc._span_dimensions` |
| `tc_block_items` | `CT_Tc.iter_block_items()` |
| `move_content_to` | `CT_Tc._move_content_to(other_tc)` |
| `tc_width` | `CT_Tc.width` (dxa only) |
| `set_grid_span` | `CT_TcPr.grid_span = value` |
| `set_v_merge` | `CT_Tc.vMerge = value` |
| `grow_to` | `CT_Tc._span_to_width` / `_swallow_next_tc` / `_grow_to` |
| `insert_tab_in_order` | `CT_TabStops.insert_tab_in_order(pos, align, leader)` |
| **`blocks.rs`** | |
| `(module)` | Anchor-relative block operations and clause-level redlines (upstream `blocks.py`, MIT |
| `validate_xml_characters` | `search._validate_xml_characters` |
| `validate_tracked_identity` | `_validate_tracked_identity` (the date is typed in Rust) |
| `refuse_cell_anchor` | `_refuse_cell_anchor` |
| `field_open_flags` | `_field_open_flags` |
| `refuse_paragraph_in_open_field` | `_refuse_paragraph_in_open_field` |
| `validate_deletable_paragraph` | `_validate_deletable_paragraph` |
| `paragraph_visible_text` | `_paragraph_visible_text` |
| `new_track_change` | `CT_RunTrackChange.new(tag, id, author, date)` |
| `stamp_paragraph_mark` | `_stamp_paragraph_mark` |
| `wrap_paragraph_content_as_insertion` | `_wrap_paragraph_content_as_insertion` |
| `mark_paragraph_deleted` | `_mark_paragraph_deleted` |
| `insert_after` | `_insert_after` |
| `new_paragraph` | `_new_paragraph` |
| `select_paragraph_range` | `_select_paragraph_range` |
| `validate_rich_blocks` | `_validate_rich_blocks` |
| `twips_measure_emu` | upstream `ST_TwipsMeasure` → EMU |
| `section_text_width` | `_new_table` width rule |
| `new_rich_paragraph` | `_new_rich_paragraph` |
| **`bookmarks.rs`** | |
| `(module)` | Bookmark enumeration, creation and deletion — upstream `bookmarks.py` |
| `py_int` | Python `int(text)` for decimal strings (whitespace, sign, `_` separators and Unicode decimal digits … |
| `revision_scope` | `_revision_scope` |
| `is_word_legal_name` | Word's bookmark-name rule (upstream `_NAME_RE`, `^[^\W\d_][\w]{0,39}$` on a Python `str`, where `$` … |
| `revision_wrapper_between` | `_revision_wrapper_between` |
| `formula_operands` | Bookmark identifiers of a formula field (`= ...`), read with Python's character classes (upstream … |
| `bookmark_operands` | `bookmark_operands(instruction, implicit_names=names)` |
| `field_instructions` | `_iter_field_instructions` |
| **`commentops.rs`** | |
| `preflight_comment_add` | `_preflight_comment_add` |
| `preflight_comment_range` | `_preflight_comment_range` (the protection gate included) |
| `validate_para_id` | `_validate_para_id` |
| `last_paragraph` | `_last_paragraph` |
| `ensure_para_id` | `_ensure_para_id` |
| `comments_extended_root` | `_comments_extended_root` |
| `xml_part_root` | `_xml_part_root` |
| `ensure_comment_identity` | `_ensure_comment_identity` |
| `preflight_comments_extended_write` | `_preflight_comments_extended_write` |
| `retarget_comment_identity` | `_retarget_comment_identity` |
| `remove_comment_identity_rows` | `_remove_comment_identity_rows` |
| `migrate_comment_extension` | `_migrate_comment_extension` |
| `entry_for` | `_entry_for(create=False)` |
| `entry_for_create` | `_entry_for(create=True)` |
| `comment_element` | `require_comment_owner` |
| `anchor_elements` | `_anchor_elements` |
| `validate_comment_arguments` | Validate `text`/`author`/`initials` for a new comment (upstream `_validate_xml_characters` and the … |
| `validate_xml_characters` | `_validate_xml_characters` |
| `mark_comment_range` | Insert `commentRangeStart` before `first`, then `commentRangeEnd` and a reference run after `last` … |
| `thread_ids_to_delete` | `comment` and, transitively, its replies (comment ids are unique after `preflight_comment_add`) |
| **`comments.rs`** | |
| `DEFAULT_COMMENTS` | `templates/default-comments.xml` (MIT |
| `st_datetime` | upstream `ST_DateTime.convert_from_xml` (never fails |
| `ensure_comments_part` | `DocumentPart._comments_part` |
| `next_comment_id` | `CT_Comments._next_available_comment_id` |
| `append_run_text` | `_RunContentAppender.append_to_run_from_text` |
| `add_run` | `Paragraph.add_run(text)` |
| `new_comment_element` | `CT_Comments.add_comment` plus the attribute writes of `Comments.add_comment` |
| `stage_add_comment` | Stage upstream `Comments.add_comment(text, author, initials)` |
| `isolate_edge_runs` | `Span._isolate_edge_runs` |
| **`compare.rs`** | |
| `leading` | upstream XML `.text` |
| `Ctx::scan_next_id` | `_next_revision_id` over the finished stories and `working` |
| `Ctx::next_id` | `_next_id` |
| `wrap_paragraph_content_as_insertion` | `blocks._wrap_paragraph_content_as_insertion` |
| `token_regions` | `_token_regions` |
| `paragraph_span` | `_paragraph_span` |
| **`composition.rs`** | |
| `(module)` | Cross-document composition (upstream `docx.composition`, the upstream Python library 0.2.1, MIT |
| `py_repr` | Python `repr()` of a string (quote choice and escapes of control characters), used in finding … |
| `OrderedMap` | Insertion-ordered string map with Python `dict` semantics |
| `rel_by_id` | upstream `rels.get(rId)` (the last record wins for duplicates) |
| `section_properties` | upstream `document.sections` |
| `refuse_unsupported_content` | `_refuse_unsupported_content` |
| `refuse_malformed_numeric_ids` | `_refuse_malformed_numeric_ids` over `(tree, root)` pairs |
| `iter_field_instructions` | `bookmarks._iter_field_instructions` |
| `preflight_bookmark_references` | `_preflight_bookmark_references` |
| `preflight_relationships` | `_preflight_relationships` |
| `refuse_unloadable_media` | `_refuse_unloadable_media` |
| `StyleDefs` | `_style_definitions` |
| `expand_style_chain` | `_expand_style_chain` |
| `normalized_style` | `_normalized_style_bytes` |
| `Indexed` | Ordered int-keyed index (Python dict of int → element) |
| `validated_numbering_graph` | `_validated_numbering_graph` |
| `fresh_bookmark_name` | `_fresh_bookmark_name` |
| `Composer::chained_source_definitions` | `_chained_source_definitions` |
| `Composer::preflight_numbering` | `_preflight_numbering` |
| `Composer::reconcile_styles` | `_reconcile_styles` over the source style ids `wanted` (what `chained_source_definitions` … |
| `Composer::remap_numbering` | `_remap_numbering` over clone sets of possibly different destination parts |
| `Composer::copy_media` | `_copy_media` |
| `Composer::recreate_hyperlinks` | `_recreate_hyperlinks` |
| `Composer::reconcile_bookmarks` | `_reconcile_bookmarks` |
| `Composer::reallocate_sdt_ids` | `_reallocate_sdt_ids` |
| `Composer::compose` | `_compose` (body range after `anchor` in the main story) |
| `Composer::copy_letterhead` | `_copy_letterhead` |
| `Composer::defined_header_footer` | `_defined_header_footer` |
| `SLOTS` | The letterhead slots `_copy_letterhead` carries, in upstream order |
| `on_off_val` | `ST_OnOff` with the upstream Python library's `CT_OnOff` default (`True` when absent) |
| `even_and_odd` | `Settings.odd_and_even_pages_header_footer` |
| `set_even_and_odd` | `Settings.odd_and_even_pages_header_footer = value` |
| `title_pg` | `CT_SectPr.titlePg_val` |
| `clear_children` | `for child in list(root)` |
| `pad_adjacent_tables` | `_pad_adjacent_tables` |
| `remap_styleref_fields` | `_remap_styleref_fields` |
| `remap_field_refs` | `_remap_field_refs` |
| `body_block_for_paragraph` | `_body_block_for_paragraph` |
| `source_range` | `_source_range` |
| `copy_letterhead` | Upstream's private `_copy_letterhead` alone, with a fresh report (its tests call it directly to … |
| **`controls.rs`** | |
| `(module)` | Content controls (structured document tags) — upstream `controls.py` |
| `py_repr` | Python `repr` of a string (single quotes unless the text holds one) |
| `Stamp` | UTC calendar fields of a date stamp (upstream `_utc_date_stamp`) |
| `control_type` | `_control_type` |
| `iter_sdts` | `_iter_sdts` |
| `Control::validate_ownership` | `_validate_ownership` |
| `validate_span_surface_edit` | `_validate_span_surface_edit` |
| `refuse_locked_control_content` | `_refuse_locked_control_content` |
| `refuse_control_write_restrictions` | `_refuse_control_write_restrictions` |
| `py_int_hex` | Python `int(raw, 16)` |
| `declared_checkbox_state` | `_declared_checkbox_state` |
| `format_declared_date` | `_format_declared_date` |
| `Level` | `_control_level` |
| `remove_with_tail` | upstream XML `parent.remove(node)` |
| `set_text` | `Control._set_text` |
| `is_name_tail` | `[\w.-]` of a Python `str` regex |
| `prefix_map` | `_prefix_map` (the `xmlns(?::prefix)?\s*=\s*['"]uri['"]` scan) |
| `binding_namespaces` | `_binding_namespaces` |
| `evaluate_store_xpath` | `_evaluate_store_xpath` |
| `has_prefixed_step` | `re.search(r"(^\|/)[A-Za-z_][\w.-]*:", xpath)` |
| `qualify_steps` | `re.sub(r"(^\|/)([A-Za-z_][\w.-]*)", r"\1_:\2", xpath)` |
| `eval_store_xpath` | `_eval_store_xpath` (with the default-namespace retry) |
| `write_bound_store` | `_write_bound_store` |
| **`coreprops.rs`** | |
| `Alternatives` | A field of a `strptime` template |
| `match_tokens` | `re.match` of `tokens` at the start of `text` (backtracking into earlier alternatives only when a … |
| `strptime` | `datetime.strptime(text, template)` for the four W3CDTF templates |
| `py_str_datetime` | Python `str(datetime)` of an aware UTC instant |
| `rendered` | The XML text a change writes, validated like the upstream setter |
| `write` | `_get_or_add` + `.text = value` (+ the `xsi:type` of created/modified) |
| `default_part` | `CT_CoreProperties.new()` followed by `CorePropertiesPart.default`'s assignments |
| `ensure_part` | `OpcPackage._core_properties_part` inside `txn` |
| **`difflib.rs`** | |
| `(module)` | A faithful port of Python 3.13 `difflib.SequenceMatcher` (no `isjunk`, `autojunk=True`) and … |
| **`document.rs`** | |
| `DEFAULT_DOCX` | The blank-document package |
| **`drawing.rs`** | |
| `(module)` | DrawingML drawings (upstream `docx/drawing/__init__.py`, MIT |
| **`fields.rs`** | |
| `(module)` | Field authoring — formulas, never values (upstream `fields.py` and `_fieldcode.py`, MIT |
| `set_update_fields_on_open` | `_set_update_fields_on_open` (creates the settings part if needed) |
| `simple_field` | `_simple_field` |
| `bookmark_names` | Bookmark names as upstream `list_bookmarks` reports them (every `w:bookmarkStart` in every story |
| **`image.rs`** | |
| `(module)` | Image characterization (upstream `docx/image/*`, the upstream Python library, MIT |
| `py_round` | Python `round()` for floats (ties to even), then `int()` |
| `py_splitext_ext` | `os.path.splitext(filename)[1][1:]` (leading dots do not start an extension) |
| `scale` | `scaled_dimensions` over the native size `native_width` and `native_height` give |
| `detect` | `SIGNATURES`, checked in order against the first 32 bytes |
| `Reader` | `StreamReader` |
| `next_marker` | `_MarkerFinder.next(start)` |
| `Tiff::dpi` | `_TiffParser._dpi` |
| **`links.rs`** | |
| `(module)` | Hyperlinks on existing text — upstream `links.py`, plus the span edge-run isolation … |
| `require_span_owner` | `require_span_owner` |
| `validate_span_fresh` | `Span._validate_fresh` against the live tree |
| `append_copy` | upstream XML `copy.deepcopy(element)` appended to `parent` (the tail is copied too) |
| `isolate_edge_runs` | `Span._isolate_edge_runs` on a staged tree |
| `ensure_hyperlink_style` | upstream `styles.add_style("Hyperlink", CHARACTER, builtin=True)` when the styles part lacks it … |
| **`markdown/render.rs`** | |
| `COMPAT_SEQ` | `CT_Compat` child order |
| **`markdown/styles.rs`** | |
| `BORDERS_SEQ` | `CT_TcBorders`, `CT_TblBorders` and `CT_PBdr` child order, strict and transitional names together |
| `MARGINS_SEQ` | `CT_TcMar` and `CT_TblCellMar` child order |
| **`normalize.rs`** | |
| `(module)` | Search normalization with source mapping (upstream `_normalize.py` and … |
| `translate` | `NORMALIZE_CHARS` translation (`None` deletes the character) |
| **`notes.rs`** | |
| `(module)` | Footnotes and endnotes, including the note body and the reference mark — upstream `notes.py` |
| `ensure_notes_part` | `_ensure_notes_part` |
| `next_note_id` | `_next_note_id` |
| **`numbering.rs`** | |
| `(module)` | Numbering enumeration, application and minimal authoring (upstream `numbering.py`, MIT |
| `require_int` | `int(value)` with upstream's raw `TypeError`/`ValueError` mapped to `invalid_argument` |
| `add_next` | upstream XML `anchor.addnext(node)` |
| `add_previous` | upstream XML `anchor.addprevious(node)` |
| `StylesView::get_by_name` | `CT_Styles.get_by_name` |
| `StylesView::lookup` | upstream `styles[key]` (UI name, then deprecated style-id lookup) |
| `StylesView::ui_names` | UI names of every style (upstream `{style.name for style in styles}`) |
| `StylesView::raw_type` | `CT_Style.type` parsed (`None` when the attribute is absent) |
| `StylesView::default_paragraph_style` | `CT_Styles.default_for(PARAGRAPH)` |
| `StylesView::paragraph_style_id` | upstream `get_style_id(style_name, PARAGRAPH)` |
| `validated_style_id` | `blocks._validated_style_id` |
| `set_p_style` | `CT_P.style = value` exactly as the upstream Python library does it |
| `definitions` | `_definitions` |
| `effective_numbering` | `_effective_paragraph_numbering` |
| `selected_descendants` | `_selected_descendants` |
| `table_cell_address` | `_table_cell_address` |
| `NUMPR_SEQ` | `CT_NumPr` child order |
| `Signature` | Prefix- and attribute-order-independent structure signature (upstream `_structural_signature`) |
| `next_free_ids` | `_next_free_ids` |
| `ensure_definition_in` | `_ensure_definition` inside a transaction |
| **`oxml.rs`** | |
| `(module)` | Schema-aware WordprocessingML construction helpers (the behavior of the upstream Python library's `oxml` layer that … |
| **`p1_xpath.rs`** | |
| `XValue::python_type` | Python type name the upstream XML library returns for a non-node-set result |
| **`package/content_types.rs`** | |
| `(module)` | `[Content_Types].xml` validation and lookup (upstream `_zipguard._parse_content_types` … |
| **`package/diagnose.rs`** | |
| `(module)` | Typed triage of a file before opening it (upstream `diagnose`) |
| **`package/diff.rs`** | |
| `(module)` | Part-by-part package comparison (upstream `diff_package`) |
| **`package/mod.rs`** | |
| `Package::load_graph` | Validate content types and the relationship graph (upstream `PackageReader.from_file`), then … |
| **`package/names.rs`** | |
| `(module)` | OPC part-name legality for ZIP member names (upstream `_zipguard._validate_member_name`) |
| **`package/rels.rs`** | |
| `(module)` | Relationship parts (upstream `pkgreader._validate_relationship_records` … |
| `normpath` | Python `posixpath.normpath` for an absolute path |
| `single_target` | Part name the single internal `rel_type` relationship among `rels` targets (upstream … |
| **`package/save.rs`** | |
| `resolve_link` | Resolve a symlink chain without requiring the final target to exist (Python `os.path.realpath` … |
| **`package/zip_read.rs`** | |
| `MAX_EXTRACT_VERSION` | Python `zipfile.MAX_EXTRACT_VERSION` |
| `decode_extra` | Python `ZipInfo._decodeExtra` |
| `sanitize` | Python `_sanitize_filename` on POSIX |
| **`parts.rs`** | |
| `(module)` | On-demand creation of standard parts, as the upstream Python library does when an operation touches a part the … |
| **`replace.rs`** | |
| `validate_writable_text` | `_validate_writable_text` |
| `Layering` | `_tracked_layering_context` |
| `narrow_to_change` | `Span._narrow_to_change` |
| `plan_replace` | `Span._replace` (untracked), as a pure plan |
| `tracked_layering_context` | `_tracked_layering_context` |
| `plan_tracked` | `Span._tracked_replace`, as a plan |
| **`revision.rs`** | |
| `(module)` | Revision enumeration and resolution (upstream `revision.py`, MIT |
| `base_revision_type` | `_REVISION_TYPES` (tag → type), by `w:` local name |
| `EXTRA_SCAN_TAGS` | `_MARKUP_SCAN_TAGS` beyond the enumerated types |
| `is_revision_tag` | Whether `id` is an element upstream `Document.revisions` enumerates |
| `is_scan_tag` | Whether `id` is any revision markup (upstream `_MARKUP_SCAN_TAGS`) |
| `revision_type_of` | `_revision_type_of` |
| `iter_w` | upstream XML `element.iter(*tags)` |
| `lxml_len` | upstream XML `len(element)` |
| `py_repr` | Python `repr` of a string (simple quoting rules) |
| `py_list` | Python `repr` of a list of strings |
| `parse_hh_mm_ss_ff` | `_parse_hh_mm_ss_ff` |
| `parse_date` | `_parse_date` |
| `is_paragraph_mark` | `_is_paragraph_mark_revision` |
| `iter_revision_nodes` | `_iter_revision_nodes` (pre-order over first-choice children) |
| `enumerate` | `_enumerate_revisions` |
| `Ctx::is_in_story` | `_is_in_story` |
| `related_xml_part` | `_related_xml_root` |
| `move_units` | `_move_units` |
| `validate_moves` | `_validate_moves` |
| `marker_id` | `_comment_id` / `_note_id` (malformed → refusal) |
| `validate_comment_marker_ids` | `_validate_comment_marker_ids` |
| `next_paragraph_sibling` | `_next_paragraph_sibling` |
| `validate_paragraph_mark_joins` | `_validate_paragraph_mark_joins` |
| `discard_roots` | `_resolution_discard_roots` |
| `validate_destructive_closure` | `_validate_destructive_closure` |
| `refuse_unaccounted_markup` | `_refuse_unaccounted_markup` (`enumerated` is the current revision enumeration, taken … |
| `validate_note_cleanup_graph` | `_validate_note_cleanup_graph` |
| `validate_cleanup_dependencies` | `_validate_cleanup_dependencies` |
| `validate_comment_cleanup_graph` | `_validate_comment_cleanup_graph` |
| `preflight` | `_preflight_resolution` (`enumerated` |
| `discard_element` | `_discard_element` |
| `resolve_one` | `_resolve_one` |
| **`search.rs`** | |
| `collect_block_atoms` | `_collect_block_atoms` (field depth shared across a story) |
| `story_atoms` | Every atom of one story, in document order (upstream `_story_atoms`) |
| `include_atom` | `_include_atom` |
| **`sections.rs`** | |
| `(module)` | Sections, headers and footers (upstream upstream `section.py`, `oxml/section.py` … |
| `preceding_sect_pr` | `./preceding::w:sectPr[1]` |
| `add_reference` | `w:{role}Reference` with `w:type` and `r:id`, inserted before the first `CT_SectPr._tag_seq` child … |
| `add_definition` | `DocumentPart.add_header_part()` / `add_footer_part()` + reference |
| `SETTINGS_SEQ` | `CT_Settings` child order from `w:trackRevisions` on (with |
| **`story.rs`** | |
| `container_elements` | Ancestors of `element` from its parent up to and including `root` (upstream `_container_elements`) |
| `iter_block_elements` | `_iter_block_elements` |
| **`styles.rs`** | |
| `DEFAULT_STYLES` | The default styles part (upstream `templates/default-styles.xml`) |
| `py_int` | Python `int(text)` for `ST_DecimalNumber` (surrounding whitespace, sign and digit-group underscores … |
| `on_off_child` | `CT_OnOff` child value |
| `styles_index` | `w:styleId` → element, later duplicates winning (upstream `formatting._styles_index`) |
| **`styles_write.rs`** | |
| `(module)` | Writing the style collection (upstream `styles/styles.py` `add_style`, `styles/style.py` setters … |
| `add_style_child` | xmlchemy `_add_<tag>` |
| `decimal_number` | `XsdInt` validation (`ST_DecimalNumber`) |
| `on_off_xml` | `ST_OnOff.convert_to_xml` (`XsdBoolean`) |
| `txn_styles_part` | The styles part inside `txn` (created from the default template, as upstream … |
| `get_or_add_latent` | `CT_Styles.get_or_add_latentStyles` (before the first `w:style`) |
| `find_style` | `Styles.__getitem__` element lookup |
| `style_type_of` | `w:type` of a style element (`BaseStyle.type` |
| `toggle` | `semiHidden_val` / `locked_val` / `unhideWhenUsed_val` / `qFormat_val` setters |
| **`tableops.rs`** | |
| `(module)` | Narrow, guarded table operations (upstream `tableops.py`) |
| `grid_span` | `CT_Tc.grid_span` (default 1) |
| `v_merge` | `CT_Tc.vMerge` |
| `grid_before` | `CT_Row.grid_before` |
| `grid_after` | `CT_Row.grid_after` |
| `tc_at_grid_offset` | `CT_Row.tc_at_grid_offset` |
| `tc_above` | `CT_Tc._tc_above` |
| `row_cells` | `_Row.cells` |
| `cell_text` | `_Cell.text` |
| `grid_texts` | `[[cell.text for cell in row.cells] for row in table.rows]` |
| `refuse_row_op` | `_refuse_row_op` |
| `cell_at` | `_cell_at` |
| `tracked_replace` | `Span._replace(tracked=True)` |
| `refuse_tracked_template_row` | `_refuse_tracked_template_row` |
| `copied_cell_template_rpr` | `_copied_cell_template_rpr` |
| **`textdiff.rs`** | |
| `(module)` | Human-readable semantic text diff (upstream `_textdiff.py`) |
| **`tracked.rs`** | |
| `next_revision_id` | `_next_revision_id` |
| `pieces_in_range` | `_pieces_in_range` |
| `hollowed_bookmarks` | `_hollowed_bookmarks(atoms, end_offset)` |
| `set_preserved_text` | `_set_preserved_text` |
| `stamp_paragraph_mark` | `blocks._stamp_paragraph_mark` |
| `named_bookmarks_in` | `blocks._named_bookmarks_in` |
| `add_tracked_run` | `CT_RunTrackChange.add_tracked_run` |
| **`txn.rs`** | |
| `DEFAULT_CONTENT_TYPES` | upstream `default_content_types` |
| `partname_idx` | `PackURI.idx` |
| **`wml.rs`** | |
| `set_leading_text` | upstream XML `element.text = value` |
| **`crates/docrs/tests/protection_matrix.rs`** | |
| `CT_SETTINGS` | `CT_Settings` children in schema order |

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
