# 0002. Word for Mac 16.115 is the layout oracle, and measurements carry their provenance

- Status: Accepted
- Date: 2026-12-03

## Context

Layout estimates where Word breaks lines and pages without rendering, first for table-of-contents page numbers and now for PDF export. Many behaviours were settled by probing Word for Mac 16.115 with fixture documents; others were never measured.

Many tests encode values measured in Word for Mac 16.115 PDFs. Comments named the probe documents (`bw01`, `g3b-j1`, `lh14`, `mm03`, ...) and the measured numbers until #229 removed them.

Layout and PDF tests assert positions, page breaks, line heights, borders and fills. The numbers come from Word for Mac 16.115(.2) PDFs of named probe documents (e.g. `bl01`-`bl15`, `kn01`-`kn34`, `q1`-`q7`, `r1`-`r7`, `tb1`-`tb3`, `hw12`, `yq04`, `pr-proof/pr68/word`) or are derived from page geometry (lines per page, body height). Comments next to the assertions carried the probe id, the measured value, Word's 0.24 pt device grid and the arithmetic.

## Decision

- Word for Mac 16.115 is the reference: a behaviour is implemented as Word was measured to do it, citing the probe or fixture.
- Where Word was not measured, layout picks a plausible rule and reports the construct (a layout warning or a preflight subject) instead of claiming fidelity.
- The layout module's public doc describes the scope of the estimate; gaps in scope (columns, frames) are tracked as issues.

### Test provenance: fixture ids and Word measurements

- Expected values in layout and PDF tests come from Word for Mac 16.115 output for named fixtures.
- The probes behind each test file are listed in this ADR's fixture index; the per-test mapping is in git history before #229 and in the sweep ledger. Comments do not carry them.
- A test that changes a measured expectation must cite a new measurement.

### Layout and PDF expectations are Word for Mac 16.115 measurements, cited by probe

- Word for Mac 16.115 is the reference; a test's expected value is either a measured Word value or derived from page geometry.
- A new or changed measured expectation names its probe in the fixture index, and may also name it in the test name or the assertion message, not in a comment.
- Word's 0.24 pt (1/300 inch) grid is the tolerance unit; known residuals (e.g. 0.07 pt on first lines, side bearing in text x) are stated as tolerances.
- Spec quirks the tests pin (MS-OI29500 toggle reset, `numStart` read as unsignedShort, list start clamped at 0, absent `docDefaults` halves taking Word defaults, Word 2007 as the default compatibility mode, page size clamped to 22 inches) are part of the layout ADRs of `crates/docrs/src/layout` and only cited here.
- Fixture regeneration uses `DOCRS_UPDATE_SNAPSHOTS=1`.

### Fixture index

The Word for Mac 16.115 probes and fixtures whose measurements each test or module's expected values come from.

| Test | Word for Mac 16.115 fixtures and probes |
| --- | --- |
| `crates/docrs-cli/tests/cli.rs` | `pr68` |
| `crates/docrs/src/layout/beside.rs` | `bw01`, `bw02`, `bw11`, `bw12`, `bw05–bw08`, `rv05`, `rv06`, `bw09`, `bw13` |
| `crates/docrs/src/layout/flow.rs` | `review-pr175`, `g3b-j1`, `rv179-j-both-over`, `y1-after-picture`, `y2-tab-after-spaces`, `y3-tab-past-margin`, `y4-tab-past-margin-mode15`, `z1`, `z2–mode15`, `pr128`, `g3a-t01–g3a-t03`, `rv176-x`, `g3a-t04`, `p29-page-bottom`, `review-pr184` |
| `crates/docrs/src/layout/fonts.rs` | `rv179-k-palatino`, `rp-kern-both-m12`, `rp-lato-m12` |
| `crates/docrs/src/layout/model/object.rs` | `hl27`, `hv01–hv07` |
| `crates/docrs/src/layout/model/tests.rs` | `g3b-k1`, `t0–t6`, `review-pr175`, `mm01–mm13`, `g3a-i01–g3a-i05`, `rp-kern-both-m12` |
| `crates/docrs/src/layout/note_tests.rs` | `an03`, `an09`, `an14`, `an02`, `an08`, `an13`, `an21`, `w5-head-keeplines`, `w6-head-widow3`, `w7-head-note`, `pr68-flag`, `pr68` |
| `crates/docrs/src/layout/section_tests.rs` | `mm03`, `mm08` |
| `crates/docrs/src/layout/story_tests.rs` | `h1`, `f1`, `ff01–ff03`, `fp04`, `fr01–fr03`, `fr05`, `fr06`, `fr07`, `fr04`, `fr08`, `leftovers-f1–f3`, `pr124`, `hm01–hm10`, `nq03`, `hm11–hm16`, `bq07`, `bq08`, `hm45–hm57`, `bq01–bq09`, `bq02`, `hw01–hw17`, `bw01`, `ha01–ha21`, `hm02`, `hm04`, `ee05`, `xe04`, `tq04`, `yq02`, `yq01`, `rv06`, `ee10`, `hw12`, `hc01`, `hc04`, `hcp07`, `hcp08`, `hcp11`, `hcp01`, `hcp06`, `hcp04`, `tt01`, `tt07`, `tr03`, `tr07`, `an06`, `an12`, `an19`, `an23`, `hcp10`, `bw09`, `bw24`, `ha09`, `ha19`, `ha20`, `e06`, `ee06`, `xe02`, `e01`, `e07`, `t2p01–t2p05`, `yq04`, `fb03`, `yq05`, `fp02`, `fp03`, `fb01`, `fb02`, `fb05`, `fb06`, `rq01`, `rq06`, `rq04`, `mq01–mq03`, `mq01`, `mq02`, `mq03`, `fp05`, `mq04`, `mp01`, `mp07`, `hw11`, `w10-continuous`, `mp01–mp06`, `hw01`, `hl01–hl03`, `hv10`, `hv13`, `hl20–hl22`, `hl25`, `hl26`, `hv01`, `hv04`, `hv23`, `bw02`, `bw11`, `bw12`, `bw22`, `bw05`, `bw07`, `rv07`, `bw15`, `rv01`, `rv02`, `rv03`, `rv05`, `review-pr175`, `rv178-col-objects-504`, `cw01` |
| `crates/docrs/src/pdf/decorate.rs` | `pr65` |
| `crates/docrs/tests/layout.rs` | `bl01–bl15`, `rv178-lines-m12`, `cw00–cw05`, `rv178-col-two-listed`, `p1-cell-mark-contextual`, `p5-corpus-code-cell`, `q1-cell-contextual-columns`, `m14`, `m15`, `w1-tables`, `w2-cut-height`, `v2-set-short`, `w8-lines`, `p4-hansi-line-height`, `p2-keep-next-page-break`, `r1-row-split-cells`, `r2–r4`, `r7c–r7e`, `p1-docdefaults-ppr-only`, `s5-cellafter`, `q1–q3`, `q6-spaceafter`, `q7`, `q3`, `leftovers-t1`, `review-pr169-b` |
| `crates/docrs/tests/pdf_borders.rs` | `hm58`, `hm59` |
| `crates/docrs/tests/pdf_notes.rs` | `pr68` |
| `crates/docrs/tests/pdf_pictures.rs` | `t2p05`, `mp04`, `leftovers-f1`, `w1-tables`, `w8-lines`, `hw12`, `hw22`, `yq04`, `ha01`, `e02`, `e04`, `tb1-frame`, `tb2-autofit-layers`, `tb3-overfull-colour` |
| `crates/docrs/tests/pdf_preflight.rs` | `ff01–ff03`, `fr08`, `fr04`, `r2–r4` |
| `crates/docrs/tests/pdf_text.rs` | `pr65` |

## Consequences

Fidelity claims stay honest: a PDF or TOC that may differ from Word says so. New probes turn warnings into measured rules; each such change removes a warning and cites its fixture.

The fixture index keeps each test file's probes findable; the per-test measurement notes are in git history before #229 and in the sweep ledger.

Expected values stay traceable without comments; a failing assertion prints its source. Unmeasured cases are not asserted as Word's: they are warned of (ADR 0023).

## Code

- `crates/docrs/src/layout/flow.rs`: `Flow::doubt_table`
- `crates/docrs/src/layout/flow/notes.rs`: `Separator::measured`, `Flow::doubt`
- `crates/docrs/src/layout/mod.rs`: `anchor`
- `crates/docrs/src/layout/beside.rs`: `a_line_crossing_the_object_keeps_the_column_beside_it`, `wrap_text_names_the_sides_text_takes`, `a_contour_narrows_each_line_by_its_polygon_across_it`, `tests::a_line_with_no_room_goes_below_a_box_or_steps_past_a_contour`, `a_row_starts_in_the_first_stretch_its_first_word_fits`
- `crates/docrs/src/layout/fields.rs`: `tests::caps_and_first_cap_write_what_word_was_measured_to`, `tests::a_pdf_shows_a_field_computed_only_where_layout_computes_it`
- `crates/docrs/src/layout/flow.rs`: `tests::spaces_and_tabs_raise_only_a_line_of_nothing_else`, `tests::a_hidden_label_takes_no_height`, `a_justified_line_keeps_a_word_that_shrinks_its_spaces_less_than_breaking_stretches_them`, `a_justified_lines_last_word_is_weighed_at_every_break_after_it`, `a_picture_or_tab_not_fitting_after_leading_spaces_starts_the_next_line_below_mode_15`, `a_custom_tab_stop_past_the_right_indent_holds_below_mode_15_and_to_the_column_in_it`, `text_after_a_tab_stop_past_the_right_indent_is_not_justified_and_a_label_keeps_its_tab`, `a_stop_at_the_right_indent_keeps_its_text_and_one_whose_text_does_not_fit_moves_on`
- `crates/docrs/src/layout/fonts.rs`: `the_bundled_table_reads`, `a_fallback_symbol_takes_the_face_word_s_cascade_gives_it`, `coverage::an_east_asian_line_is_words`, `hostile::a_supplied_abadi_takes_words_measured_line`, `hostile::ebrima_bold_has_its_own_measured_line`, `a_gpos_kern_feature_replaces_the_kern_table`
- `crates/docrs/src/layout/model/cascade.rs`: `any_attribute_sets_the_look_and_a_missing_one_is_on`
- `crates/docrs/src/layout/model/colour.rs`: `tint_and_shade_give_word_s_theme_variants`, `other_theme_variants_are_within_one_unit_of_word`, `a_pattern_moves_each_channel_by_its_share_rounded_half_up`
- `crates/docrs/src/layout/model/edges.rs`: `the_heavier_drawn_border_wins_then_the_earlier_style_then_the_darker_colour`
- `crates/docrs/src/layout/model/object.rs`: `tests::a_vml_shape_s_style_places_it`, `a_vml_shape_s_style_places_it`, `tests::a_vml_shape_s_wrap_and_frames_are_read`
- `crates/docrs/src/layout/model/tests.rs`: `conditional_formats_reach_cells_by_position_in_order`, `a_row_exception_gives_its_row_table_borders_but_no_fill`, `kerning_runs_on_across_runs_of_the_same_look`, `kerning_starts_at_the_size_w_kern_gives`, `only_the_default_table_style_s_family_hangs_its_styled_margin_out`, `a_bordered_table_and_its_text_sit_where_word_puts_them`, `a_label_takes_the_height_of_the_face_drawing_it`, `only_the_levels_own_vanish_hides_a_label`, `header_rows_are_one_first_row_in_mode_15_unless_the_setting_says_not`, `a_nested_table_as_wide_as_its_bordered_cell_keeps_its_columns`, `margins`, `the_gutter_and_mirror_margins_place_the_margins_as_word_does`, `a_style_named_normal_without_w_default_is_the_default_paragraph_style`, `the_default_paragraph_style_is_found_by_its_name_not_its_id`, `the_last_w_default_paragraph_style_wins_and_an_off_one_still_falls_back_to_normal`, `start_and_end_and_indent_characters_win_over_left_and_right`
- `crates/docrs/src/layout/note_tests.rs`: `keep_with_next_counts_multiple_spacing_s_extra_above_footnotes`, `only_the_first_endnote_opens_without_automatic_space_before`, `only_a_page_s_first_footnote_opens_without_automatic_space_before`, `a_note_mark_at_an_extreme_start_stays_short`, `note_marks_start_over_and_write_0_as_in_word`, `keep_with_next_counts_what_moves_the_next_paragraph`, `a_splitting_row_ends_at_the_line_whose_note_goes_on`
- `crates/docrs/src/layout/section_tests.rs`: `mirrored_lines`, `mirror_margins_swap_on_pages_showing_an_even_number`
- `crates/docrs/src/layout/story_tests.rs`: `Doc`, `a_footer_frame_sits_beside_its_lines`, `a_footer_frame_is_placed_from_the_paragraph_before_or_the_table_after`, `a_story_past_half_the_page_is_clipped_and_warned`, `a_story_ends_before_a_picture_past_half_the_page`, `a_negative_margin_is_exact`, `an_exact_top_margin_places_objects_from_the_margin`, `with_no_header_or_footer_the_body_reaches_the_margins`, `NAMED_STYLES`, `a_page_background_adds_empty_header_and_footer_paragraphs`, `a_header_s_wrapping_object_starts_the_body_below_it`, `a_mode_15_header_s_lines_start_below_its_band`, `a_header_object_s_effect_extent_widens_its_band`, `a_footer_object_s_effect_extent_ends_the_body_higher`, `header_picture`, `a_mode_15_header_s_line_steps_past_a_contour`, `a_mode_15_header_s_later_line_steps_past_a_contour`, `below_mode_15_the_body_s_first_line_steps_past_a_header_s_contour`, `the_body_s_first_line_steps_by_its_single_height`, `a_header_opens_without_automatic_space_before`, `without_html_spacing_a_header_takes_its_written_space_before`, `without_html_spacing_space_after_and_before_add_up`, `without_html_spacing_a_page_break_before_keeps_its_whole_space_before`, `empty_header_lines_stay_beside_a_contour_and_the_body_steps_past_it`, `a_mode_15_header_s_line_under_an_object_from_the_margin_is_reported`, `a_top_and_bottom_object_in_a_side_margin_takes_no_room`, `a_band_over_the_body_leaves_one_line_a_page`, `a_footer_s_wrapping_object_ends_the_body_above_it`, `an_object_from_the_margin_is_placed_below_a_long_header`, `a_mode_15_footer_grows_up_by_its_line_s_band`, `a_mode_15_footer_frame_before_a_moved_line_keeps_its_place`, `a_mode_15_footer_is_placed_by_its_second_layout`, `a_mode_15_footer_keeps_its_last_layout_that_moved_a_line`, `a_mode_15_footer_s_band_can_move_a_line_off_the_page`, `a_mode_15_footer_line_keeps_its_space_before_below_the_band`, `a_mode_15_footer_under_an_object_from_the_margin_is_placed_as_from_the_page`, `a_mode_15_footer_frame_over_an_object_from_the_margin_keeps_its_first_layout`, `a_mode_15_footer_kept_under_a_long_header_is_reported`, `a_mode_15_footer_under_an_object_from_the_margin_and_a_long_header`, `only_pages_whose_header_holds_the_object_lose_room`, `a_continuous_section_restarts_numbering_from_the_next_page`, `objects_from_the_margin_are_placed_below_a_long_header`, `a_moved_header_line_moves_the_margin_without_a_footer`, `page_records_give_the_header_s_extent_and_its_object_s_band`, `a_picture_beside_only_tabs_spaces_or_a_line_break_is_alone_on_its_line`, `a_paragraph_naming_an_undefined_style_takes_the_default_one`, `vml_picture`, `an_absolutely_placed_vml_picture_with_no_wrap_takes_no_room`, `a_header_s_wrapping_vml_picture_takes_room_as_word_wraps_it`, `a_table_naming_an_undefined_style_takes_the_default_one`, `body_lines_crossing_a_header_picture_run_beside_it`, `body_lines_run_beside_a_footer_picture_and_whole_on_the_next_page`, `a_line_fills_both_sides_of_a_picture_in_turn`, `a_table_row_crossing_a_header_picture_starts_below_it`, `a_table_across_a_picture_as_tall_as_the_page_stays_and_is_reported`, `a_paragraph_with_no_room_beside_a_picture_keeps_its_space_before`, `a_page_number_takes_its_code_runs_size`, `a_lone_unequal_column_moves_only_the_body_s_objects_from_the_column`, `lines_beside_a_header_picture_run_to_a_lone_unequal_column_s_edge`
- `crates/docrs/src/pdf/boxes.rs`: `lines_are_drawn_in_whole_device_units_as_word_draws_them`, `broken_lines_have_words_dashes`
- `crates/docrs/src/pdf/decorate.rs`: `tests::underline_shapes_follow_word_in_two_faces`, `underline_shapes_follow_word_in_two_faces`
- `crates/docrs/tests/layout.rs`, `pdf_borders.rs`, `pdf_notes.rs`, `pdf_pictures.rs`, `pdf_tables.rs`, `pdf_text.rs`, `pdf_links.rs`, `pdf_gaps.rs`, `pdf_preflight.rs`, `pdf_chain.rs`, `appearance.rs`, `markdown.rs`
- `crates/docrs-cli/tests/layout_word_baselines.rs`: `BaselineCheck`, `baseline_residuals`
- `crates/docrs-cli/tests/cli.rs`
- `crates/docrs-wasm/js/test-pdf.mjs`
