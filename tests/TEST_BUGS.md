# Test bug index

Each retained test names the behavior it protects. A test should fail if the behavior in the right column breaks. Rust inventory: `cargo test --workspace -- --list` (1,830 tests). The 62 JavaScript declarations include 29 shared tests that run once for each WASM package; the 16 Python tests run separately.

## Rust

| Test | Specific regression caught |
| --- | --- |
| `tests::a_module_summary_is_one_line_comment_at_the_top` | The expected behavior stops holding: a module summary is one line comment at the top. |
| `tests::a_public_module_may_have_one_summary_line` | The expected behavior stops holding: a public module may have one summary line. |
| `tests::an_alias_names_what_a_re_export_shows` | The expected behavior stops holding: an alias names what a re export shows. |
| `tests::c_like_comments_skip_template_strings` | The expected behavior stops holding: c like comments skip template strings. |
| `tests::check_fails_on_new_comments_and_on_an_unlowered_baseline` | The expected behavior stops holding: check fails on new comments and on an unlowered baseline. |
| `tests::clap_help_is_allowed_only_on_derived_items` | The expected behavior stops holding: clap help is allowed only on derived items. |
| `tests::comment_markers_inside_literals_are_code` | The expected behavior stops holding: comment markers inside literals are code. |
| `tests::crate_visibility_and_private_types_are_not_public` | The expected behavior stops holding: crate visibility and private types are not public. |
| `tests::doc_comment_kinds_are_told_apart` | The expected behavior stops holding: doc comment kinds are told apart. |
| `tests::generated_files_and_version_pins_are_recognised` | The expected behavior stops holding: generated files and version pins are recognised. |
| `tests::hash_comments_skip_quotes_and_python_strings` | The expected behavior stops holding: hash comments skip quotes and python strings. |
| `tests::hidden_test_and_body_docs_are_not_public` | The expected behavior stops holding: hidden test and body docs are not public. |
| `tests::odd_input_does_not_panic` | An unterminated Rust character or escaped non-ASCII Python string makes the comment lexer misclassify the following comment. |
| `tests::private_modules_count_only_what_is_re_exported` | The expected behavior stops holding: private modules count only what is re exported. |
| `tests::public_items_fields_variants_and_methods_keep_their_docs` | The expected behavior stops holding: public items fields variants and methods keep their docs. |
| `tests::re_exports_resolve_by_path_and_skip_hidden_ones` | The expected behavior stops holding: re exports resolve by path and skip hidden ones. |
| `tests::shebangs_directives_and_generated_headers_are_narrow` | The expected behavior stops holding: shebangs directives and generated headers are narrow. |
| `tests::the_baseline_command_refuses_to_raise` | The expected behavior stops holding: the baseline command refuses to raise. |
| `tests::the_baseline_never_rises_and_round_trips` | The expected behavior stops holding: the baseline never rises and round trips. |
| `tests::the_tree_scan_counts_what_the_rules_disallow` | The expected behavior stops holding: the tree scan counts what the rules disallow. |
| `tests::use_lists_with_braces_are_one_statement` | The expected behavior stops holding: use lists with braces are one statement. |
| `tests::wasm_exports_keep_their_docs` | The expected behavior stops holding: wasm exports keep their docs. |
| `tests::wasm_structs_keep_docs_on_public_fields_only` | The expected behavior stops holding: wasm structs keep docs on public fields only. |
| `authoring::tests::next_id_reads_ids_as_python_isdigit_and_int` | The expected behavior stops holding: next id reads ids as python isdigit and int. |
| `authoring::tests::universal_measures_convert_like_python` | The expected behavior stops holding: universal measures convert like python. |
| `bookmarks::tests::names_follow_the_python_regex` | The expected behavior stops holding: names follow the python regex. |
| `bookmarks::tests::operands_follow_upstream` | Bookmark operands parse differently from upstream. |
| `bookmarks::tests::python_int_parsing` | Bookmark integer IDs accept or reject values differently from Python. |
| `clock::tests::serializes_like_st_datetime` | The expected behavior stops holding: serializes like st datetime. |
| `comments::tests::iter_w_is_descendant_or_self` | The expected behavior stops holding: iter w is descendant or self. |
| `comments::tests::st_datetime_matches_python_docx` | The expected behavior stops holding: st datetime matches python docx. |
| `composition::tests::fresh_bookmark_names_follow_word_grammar` | The expected behavior stops holding: fresh bookmark names follow word grammar. |
| `composition::tests::python_repr_quotes_like_python` | The expected behavior stops holding: python repr quotes like python. |
| `composition::tests::report_shape_sorts_and_dedups` | The expected behavior stops holding: report shape sorts and dedups. |
| `controls::tests::prefix_maps_and_step_qualification` | The expected behavior stops holding: prefix maps and step qualification. |
| `controls::tests::weekday_matches_python` | A control date resolves to a different weekday than Python. |
| `controls::xpath::tests::paths_predicates_and_values` | The expected behavior stops holding: paths predicates and values. |
| `coreprops::tests::w3cdtf_parsing_follows_upstream` | The expected behavior stops holding: w3cdtf parsing follows upstream. |
| `difflib::tests::matches_cpython_examples` | Diff opcodes diverge from the CPython examples. |
| `image::tests::layout_takes_a_zero_resolution_as_96_dpi` | The expected behavior stops holding: layout takes a zero resolution as 96 dpi. |
| `image::tests::python_rounding_ties_to_even` | The expected behavior stops holding: python rounding ties to even. |
| `image::tests::sha1_matches_known_vectors` | The expected behavior stops holding: sha1 matches known vectors. |
| `layout::anchor::tests::a_contour_runs_across_its_rows_slanted_edges_included` | The expected behavior stops holding: a contour runs across its rows slanted edges included. |
| `layout::anchor::tests::a_furniture_object_is_placed_without_its_effect_extent_which_only_its_bounds_hold` | The expected behavior stops holding: a furniture object is placed without its effect extent which only its bounds hold. |
| `layout::beside::tests::a_contour_narrows_each_line_by_its_polygon_across_it` | The expected behavior stops holding: a contour narrows each line by its polygon across it. |
| `layout::beside::tests::a_line_crossing_the_object_keeps_the_column_beside_it` | The expected behavior stops holding: a line crossing the object keeps the column beside it. |
| `layout::beside::tests::a_line_with_no_room_goes_below_a_box_or_steps_past_a_contour` | The expected behavior stops holding: a line with no room goes below a box or steps past a contour. |
| `layout::beside::tests::a_row_starts_in_the_first_stretch_its_first_word_fits` | The expected behavior stops holding: a row starts in the first stretch its first word fits. |
| `layout::beside::tests::wrap_text_names_the_sides_text_takes` | The expected behavior stops holding: wrap text names the sides text takes. |
| `layout::fields::tests::a_case_switch_applies_to_the_written_number` | The expected behavior stops holding: a case switch applies to the written number. |
| `layout::fields::tests::a_lock_holds_except_on_page_numbers_and_counts_in_headers_and_footers` | The expected behavior stops holding: a lock holds except on page numbers and counts in headers and footers. |
| `layout::fields::tests::a_pdf_shows_a_field_computed_only_where_layout_computes_it` | The expected behavior stops holding: a pdf shows a field computed only where layout computes it. |
| `layout::fields::tests::a_switch_written_against_a_word_is_read` | The expected behavior stops holding: a switch written against a word is read. |
| `layout::fields::tests::caps_and_first_cap_write_what_word_was_measured_to` | The expected behavior stops holding: caps and first cap write what word was measured to. |
| `layout::fields::tests::caps_is_uncertain_where_word_was_not_measured` | The expected behavior stops holding: caps is uncertain where word was not measured. |
| `layout::fields::tests::caps_on_a_page_number_lowers_nothing` | The expected behavior stops holding: caps on a page number lowers nothing. |
| `layout::fields::tests::dates_keep_their_stored_value_and_warn` | The expected behavior stops holding: dates keep their stored value and warn. |
| `layout::fields::tests::every_reference_to_a_property_shares_its_text` | The expected behavior stops holding: every reference to a property shares its text. |
| `layout::fields::tests::numbers_are_written_in_arabic_roman_and_letters` | The expected behavior stops holding: numbers are written in arabic roman and letters. |
| `layout::fields::tests::numbers_at_the_extremes_are_written_short` | The expected behavior stops holding: numbers at the extremes are written short. |
| `layout::fields::tests::numbers_past_letters_and_roman_numerals_are_written_as_word_writes_them` | The expected behavior stops holding: numbers past letters and roman numerals are written as word writes them. |
| `layout::fields::tests::page_fields_take_their_format_switch` | The expected behavior stops holding: page fields take their format switch. |
| `layout::fields::tests::page_references_warn_of_the_position_switch` | The expected behavior stops holding: page references warn of the position switch. |
| `layout::fields::tests::properties_are_read_and_nothing_else_is_computed` | The expected behavior stops holding: properties are read and nothing else is computed. |
| `layout::fields::tests::section_formats_in_dashes_and_two_digits_are_written` | The expected behavior stops holding: section formats in dashes and two digits are written. |
| `layout::flow::boxes::tests::a_fill_runs_through_the_gap_to_a_shaded_paragraph_that_joins` | The expected behavior stops holding: a fill runs through the gap to a shaded paragraph that joins. |
| `layout::flow::boxes::tests::a_group_draws_its_top_between_and_bottom_once_and_its_sides_throughout` | The expected behavior stops holding: a group draws its top between and bottom once and its sides throughout. |
| `layout::flow::boxes::tests::a_group_split_between_paragraphs_carries_on_with_between` | The expected behavior stops holding: a group split between paragraphs carries on with between. |
| `layout::flow::boxes::tests::a_part_finds_the_boxes_reaching_into_it_in_drawn_order` | The expected behavior stops holding: a part finds the boxes reaching into it in drawn order. |
| `layout::flow::boxes::tests::a_part_skips_the_boxes_ending_above_it` | The expected behavior stops holding: a part skips the boxes ending above it. |
| `layout::flow::boxes::tests::a_split_paragraph_draws_a_box_per_page_open_at_the_break` | The expected behavior stops holding: a split paragraph draws a box per page open at the break. |
| `layout::flow::boxes::tests::borders_add_to_the_height_of_a_header_or_cell` | The expected behavior stops holding: borders add to the height of a header or cell. |
| `layout::flow::boxes::tests::borders_take_their_width_and_space_beside_the_text` | The expected behavior stops holding: borders take their width and space beside the text. |
| `layout::flow::boxes::tests::different_borders_or_indents_keep_their_own_box` | The expected behavior stops holding: different borders or indents keep their own box. |
| `layout::flow::boxes::tests::equal_borders_join_into_one_group` | The expected behavior stops holding: equal borders join into one group. |
| `layout::flow::boxes::tests::side_lines_run_on_from_a_shaded_paragraph_to_an_unshaded_one_that_joins` | The expected behavior stops holding: side lines run on from a shaded paragraph to an unshaded one that joins. |
| `layout::flow::boxes::tests::side_lines_take_the_spacing_above_that_is_not_the_previous_paragraphs` | The expected behavior stops holding: side lines take the spacing above that is not the previous paragraphs. |
| `layout::flow::boxes::tests::the_box_sits_outside_the_indents_and_the_side_borders` | The expected behavior stops holding: the box sits outside the indents and the side borders. |
| `layout::flow::tests::a_bottom_aligned_merge_sits_on_its_last_row_s_bottom_margin` | The expected behavior stops holding: a bottom aligned merge sits on its last row s bottom margin. |
| `layout::flow::tests::a_cell_end_drops_the_after_of_a_contextual_paragraph_in_normal` | The expected behavior stops holding: a cell end drops the after of a contextual paragraph in normal. |
| `layout::flow::tests::a_centred_label_is_centred_with_its_suffix_space` | The expected behavior stops holding: a centred label is centred with its suffix space. |
| `layout::flow::tests::a_closing_line_fits_with_its_bottom_border` | The expected behavior stops holding: a closing line fits with its bottom border. |
| `layout::flow::tests::a_closing_mark_does_not_carry_a_word_that_is_already_past_the_margin` | The expected behavior stops holding: a closing mark does not carry a word that is already past the margin. |
| `layout::flow::tests::a_closing_mark_hangs_past_the_margin_when_the_word_before_it_fits` | The expected behavior stops holding: a closing mark hangs past the margin when the word before it fits. |
| `layout::flow::tests::a_column_counts_its_lines_twice_and_stops_just_past_the_most` | The expected behavior stops holding: a column counts its lines twice and stops just past the most. |
| `layout::flow::tests::a_custom_tab_stop_past_the_right_indent_holds_below_mode_15_and_to_the_column_in_it` | The expected behavior stops holding: a custom tab stop past the right indent holds below mode 15 and to the column in it. |
| `layout::flow::tests::a_decimal_tab_ends_the_text_before_the_point_at_the_stop` | The expected behavior stops holding: a decimal tab ends the text before the point at the stop. |
| `layout::flow::tests::a_failing_sink_stops_pagination` | The expected behavior stops holding: a failing sink stops pagination. |
| `layout::flow::tests::a_first_word_is_measured_no_further_than_past_the_most` | The expected behavior stops holding: a first word is measured no further than past the most. |
| `layout::flow::tests::a_header_taller_than_the_page_is_not_repeated` | The expected behavior stops holding: a header taller than the page is not repeated. |
| `layout::flow::tests::a_heading_moves_with_a_paragraph_ending_a_hair_past_the_body_bottom` | The expected behavior stops holding: a heading moves with a paragraph ending a hair past the body bottom. |
| `layout::flow::tests::a_heading_moves_with_a_row_ending_a_hair_past_the_body_bottom` | The expected behavior stops holding: a heading moves with a row ending a hair past the body bottom. |
| `layout::flow::tests::a_hidden_label_takes_no_height` | The expected behavior stops holding: a hidden label takes no height. |
| `layout::flow::tests::a_justified_line_counts_its_gaps_and_may_overrun` | The expected behavior stops holding: a justified line counts its gaps and may overrun. |
| `layout::flow::tests::a_justified_line_keeps_a_word_that_shrinks_its_spaces_less_than_breaking_stretches_them` | The expected behavior stops holding: a justified line keeps a word that shrinks its spaces less than breaking stretches them. |
| `layout::flow::tests::a_justified_line_spreads_its_slack_over_its_gaps` | The expected behavior stops holding: a justified line spreads its slack over its gaps. |
| `layout::flow::tests::a_justified_line_starting_or_ending_with_a_note_mark_widens_every_gap` | The expected behavior stops holding: a justified line starting or ending with a note mark widens every gap. |
| `layout::flow::tests::a_justified_lines_last_word_is_weighed_at_every_break_after_it` | The expected behavior stops holding: a justified lines last word is weighed at every break after it. |
| `layout::flow::tests::a_kept_heading_measures_kept_rows_to_a_page_only` | The expected behavior stops holding: a kept heading measures kept rows to a page only. |
| `layout::flow::tests::a_kept_paragraph_ending_a_hair_past_the_body_bottom_moves_whole` | The expected behavior stops holding: a kept paragraph ending a hair past the body bottom moves whole. |
| `layout::flow::tests::a_label_only_line_leaves_room_for_the_descent` | The expected behavior stops holding: a label only line leaves room for the descent. |
| `layout::flow::tests::a_left_aligned_line_keeps_its_start_width_and_slack` | The expected behavior stops holding: a left aligned line keeps its start width and slack. |
| `layout::flow::tests::a_left_tab_past_the_margin_ends_its_line_with_no_width` | The expected behavior stops holding: a left tab past the margin ends its line with no width. |
| `layout::flow::tests::a_line_below_single_spacing_fits_by_its_scaled_height` | The expected behavior stops holding: a line below single spacing fits by its scaled height. |
| `layout::flow::tests::a_line_break_ends_a_line_as_the_paragraph_end_does` | The expected behavior stops holding: a line break ends a line as the paragraph end does. |
| `layout::flow::tests::a_line_ending_a_hair_past_the_body_bottom_moves` | The expected behavior stops holding: a line ending a hair past the body bottom moves. |
| `layout::flow::tests::a_line_stacks_the_largest_ascent_on_the_largest_descent` | The expected behavior stops holding: a line stacks the largest ascent on the largest descent. |
| `layout::flow::tests::a_line_with_a_hanging_mark_is_spread_to_the_margin_and_the_mark_drawn_past_it` | The expected behavior stops holding: a line with a hanging mark is spread to the margin and the mark drawn past it. |
| `layout::flow::tests::a_list_item_keeps_its_auto_space_after_at_a_cell_end` | The expected behavior stops holding: a list item keeps its auto space after at a cell end. |
| `layout::flow::tests::a_list_item_s_dropped_automatic_space_after_covers_nothing` | The expected behavior stops holding: a list item s dropped automatic space after covers nothing. |
| `layout::flow::tests::a_list_item_starts_its_text_after_the_label` | The expected behavior stops holding: a list item starts its text after the label. |
| `layout::flow::tests::a_list_label_beside_an_object_starts_in_the_room_beside_it` | The expected behavior stops holding: a list label beside an object starts in the room beside it. |
| `layout::flow::tests::a_mark_before_a_line_break_hangs` | The expected behavior stops holding: a mark before a line break hangs. |
| `layout::flow::tests::a_mark_before_a_tab_hangs_and_the_tab_starts_the_next_line` | The expected behavior stops holding: a mark before a tab hangs and the tab starts the next line. |
| `layout::flow::tests::a_merge_leaves_its_first_row_one_line_and_grows_only_its_last` | The expected behavior stops holding: a merge leaves its first row one line and grows only its last. |
| `layout::flow::tests::a_mode_15_justified_mark_is_compressed_inside_the_margin_until_it_no_longer_fits` | The expected behavior stops holding: a mode 15 justified mark is compressed inside the margin until it no longer fits. |
| `layout::flow::tests::a_multiple_line_takes_the_largest_ascent_of_its_fonts_label_and_objects` | The expected behavior stops holding: a multiple line takes the largest ascent of its fonts label and objects. |
| `layout::flow::tests::a_nested_exact_row_that_does_not_fit_moves_whole` | The expected behavior stops holding: a nested exact row that does not fit moves whole. |
| `layout::flow::tests::a_nested_table_stops_its_rows_and_cells_just_past_the_most` | The expected behavior stops holding: a nested table stops its rows and cells just past the most. |
| `layout::flow::tests::a_page_break_keeps_the_space_before_less_the_previous_space_after` | The expected behavior stops holding: a page break keeps the space before less the previous space after. |
| `layout::flow::tests::a_picture_or_tab_not_fitting_after_leading_spaces_starts_the_next_line_below_mode_15` | The expected behavior stops holding: a picture or tab not fitting after leading spaces starts the next line below mode 15. |
| `layout::flow::tests::a_positional_tab_aligns_what_follows_between_the_margins_or_the_indents` | The expected behavior stops holding: a positional tab aligns what follows between the margins or the indents. |
| `layout::flow::tests::a_positional_tab_the_text_has_passed_starts_a_new_line_unless_it_is_right` | The expected behavior stops holding: a positional tab the text has passed starts a new line unless it is right. |
| `layout::flow::tests::a_removed_automatic_space_after_still_covers_14_points` | The expected behavior stops holding: a removed automatic space after still covers 14 points. |
| `layout::flow::tests::a_right_tab_moves_the_text_after_it_to_the_stop` | The expected behavior stops holding: a right tab moves the text after it to the stop. |
| `layout::flow::tests::a_right_tab_past_the_margin_ends_its_text_at_the_margin_in_mode_15` | The expected behavior stops holding: a right tab past the margin ends its text at the margin in mode 15. |
| `layout::flow::tests::a_row_after_a_header_past_the_page_bottom_is_not_split_there` | The expected behavior stops holding: a row after a header past the page bottom is not split there. |
| `layout::flow::tests::a_row_end_drops_the_before_of_a_contextual_paragraph_in_normal_below_it` | The expected behavior stops holding: a row end drops the before of a contextual paragraph in normal below it. |
| `layout::flow::tests::a_row_ending_a_hair_past_the_body_bottom_moves` | The expected behavior stops holding: a row ending a hair past the body bottom moves. |
| `layout::flow::tests::a_row_whose_height_fits_but_not_with_its_margins_moves_whole` | The expected behavior stops holding: a row whose height fits but not with its margins moves whole. |
| `layout::flow::tests::a_space_after_a_picture_wider_than_its_line_starts_the_next_below_mode_15` | The expected behavior stops holding: a space after a picture wider than its line starts the next below mode 15. |
| `layout::flow::tests::a_split_row_s_last_part_holds_its_height_inside_its_margins` | The expected behavior stops holding: a split row s last part holds its height inside its margins. |
| `layout::flow::tests::a_stop_at_the_right_indent_keeps_its_text_and_one_whose_text_does_not_fit_moves_on` | The expected behavior stops holding: a stop at the right indent keeps its text and one whose text does not fit moves on. |
| `layout::flow::tests::a_tab_moves_the_next_piece_to_its_stop` | The expected behavior stops holding: a tab moves the next piece to its stop. |
| `layout::flow::tests::a_tab_stop_past_the_room_beside_an_object_wraps` | The expected behavior stops holding: a tab stop past the room beside an object wraps. |
| `layout::flow::tests::a_widowed_paragraph_whose_border_does_not_fit_moves_whole` | The expected behavior stops holding: a widowed paragraph whose border does not fit moves whole. |
| `layout::flow::tests::an_at_least_height_bounds_the_content_and_the_cell_margins_go_outside_it` | The expected behavior stops holding: an at least height bounds the content and the cell margins go outside it. |
| `layout::flow::tests::an_empty_label_at_the_left_indent_takes_no_tab` | The expected behavior stops holding: an empty label at the left indent takes no tab. |
| `layout::flow::tests::an_exact_height_keeps_the_top_margin_inside_it_and_the_bottom_margin_below_it` | The expected behavior stops holding: an exact height keeps the top margin inside it and the bottom margin below it. |
| `layout::flow::tests::an_exact_row_that_does_not_fit_moves_whole` | The expected behavior stops holding: an exact row that does not fit moves whole. |
| `layout::flow::tests::an_object_with_only_spaces_on_its_line_is_alone` | The expected behavior stops holding: an object with only spaces on its line is alone. |
| `layout::flow::tests::breaking_stops_one_line_past_the_most` | The expected behavior stops holding: breaking stops one line past the most. |
| `layout::flow::tests::centred_and_right_aligned_lines_start_where_their_text_does` | The expected behavior stops holding: centred and right aligned lines start where their text does. |
| `layout::flow::tests::contextual_spacing_removes_only_its_own_share_of_a_collapsed_gap` | The expected behavior stops holding: contextual spacing removes only its own share of a collapsed gap. |
| `layout::flow::tests::each_line_rule_places_its_baseline` | The expected behavior stops holding: each line rule places its baseline. |
| `layout::flow::tests::each_row_of_a_merge_holds_its_at_least_height_inside_its_margins` | The expected behavior stops holding: each row of a merge holds its at least height inside its margins. |
| `layout::flow::tests::justified_lines_let_their_spaces_shrink` | The expected behavior stops holding: justified lines let their spaces shrink. |
| `layout::flow::tests::kept_rows_are_charged_once` | The expected behavior stops holding: kept rows are charged once. |
| `layout::flow::tests::layout_work_has_a_budget` | The expected behavior stops holding: layout work has a budget. |
| `layout::flow::tests::lines_have_a_budget` | The expected behavior stops holding: lines have a budget. |
| `layout::flow::tests::lines_in_table_cells_are_drawn_inside_their_cells` | The expected behavior stops holding: lines in table cells are drawn inside their cells. |
| `layout::flow::tests::lines_wrap_at_spaces_and_inside_overlong_words` | The expected behavior stops holding: lines wrap at spaces and inside overlong words. |
| `layout::flow::tests::only_a_single_mark_before_a_space_or_the_paragraph_end_hangs` | The expected behavior stops holding: only a single mark before a space or the paragraph end hangs. |
| `layout::flow::tests::overflow_punct_off_or_a_mode_15_unjustified_paragraph_keeps_marks_inside` | The expected behavior stops holding: overflow punct off or a mode 15 unjustified paragraph keeps marks inside. |
| `layout::flow::tests::repeated_header_rows_count_as_work` | The expected behavior stops holding: repeated header rows count as work. |
| `layout::flow::tests::space_before_is_dropped_at_the_top_of_a_page_but_the_first` | The expected behavior stops holding: space before is dropped at the top of a page but the first. |
| `layout::flow::tests::spaces_and_tabs_raise_only_a_line_of_nothing_else` | The expected behavior stops holding: spaces and tabs raise only a line of nothing else. |
| `layout::flow::tests::spaces_before_the_first_word_after_a_tab_do_not_shrink` | The expected behavior stops holding: spaces before the first word after a tab do not shrink. |
| `layout::flow::tests::text_after_a_tab_stop_past_the_right_indent_is_not_justified_and_a_label_keeps_its_tab` | The expected behavior stops holding: text after a tab stop past the right indent is not justified and a label keeps its tab. |
| `layout::flow::tests::the_extra_height_of_line_spacing_may_overflow_the_page` | The expected behavior stops holding: the extra height of line spacing may overflow the page. |
| `layout::flow::tests::the_gap_is_the_larger_spacing_and_contextual_spacing_removes_it` | The expected behavior stops holding: the gap is the larger spacing and contextual spacing removes it. |
| `layout::flow::tests::widow_control_keeps_two_lines_together` | The expected behavior stops holding: widow control keeps two lines together. |
| `layout::fonts::coverage::a_literal_u00ad_stays_its_own_code_in_a_symbol_font` | The expected behavior stops holding: a literal u00ad stays its own code in a symbol font. |
| `layout::fonts::coverage::an_east_asian_line_is_words` | The expected behavior stops holding: an east asian line is words. |
| `layout::fonts::coverage::common_document_fonts_are_measured` | The expected behavior stops holding: common document fonts are measured. |
| `layout::fonts::coverage::east_asian_glyphs_without_an_os2_table_take_the_taller_line` | The expected behavior stops holding: east asian glyphs without an os2 table take the taller line. |
| `layout::fonts::coverage::the_bundled_east_asian_faces_take_the_taller_line` | The expected behavior stops holding: the bundled east asian faces take the taller line. |
| `layout::fonts::font_set::a_declared_fallback_stands_in_for_a_family_found_nowhere` | The expected behavior stops holding: a declared fallback stands in for a family found nowhere. |
| `layout::fonts::font_set::a_face_keeps_its_glyphs_and_file` | The expected behavior stops holding: a face keeps its glyphs and file. |
| `layout::fonts::font_set::a_face_whose_licence_forbids_embedding_is_passed_over_for_a_pdf` | The expected behavior stops holding: a face whose licence forbids embedding is passed over for a pdf. |
| `layout::fonts::font_set::a_list_word_picks_by_class_is_missing_and_drawn_in_the_substitute` | The expected behavior stops holding: a list word picks by class is missing and drawn in the substitute. |
| `layout::fonts::font_set::a_list_word_picks_by_class_with_an_alias_or_its_own_font_is_not_missing` | The expected behavior stops holding: a list word picks by class with an alias or its own font is not missing. |
| `layout::fonts::font_set::a_style_passed_over_for_its_licence_is_drawn_from_another_and_noted` | The expected behavior stops holding: a style passed over for its licence is drawn from another and noted. |
| `layout::fonts::font_set::a_style_words_fonts_have_but_the_set_lacks_is_noted` | The expected behavior stops holding: a style words fonts have but the set lacks is noted. |
| `layout::fonts::font_set::a_substitute_ignores_aliases` | The expected behavior stops holding: a substitute ignores aliases. |
| `layout::fonts::font_set::a_supplied_family_comes_before_its_alias_and_metric_aliases_need_their_fonts` | The expected behavior stops holding: a supplied family comes before its alias and metric aliases need their fonts. |
| `layout::fonts::font_set::a_variable_font_answers_to_the_name_word_gives_it` | The expected behavior stops holding: a variable font answers to the name word gives it. |
| `layout::fonts::font_set::a_variable_font_is_accepted_and_flagged` | The expected behavior stops holding: a variable font is accepted and flagged. |
| `layout::fonts::font_set::aliases_apply_before_times_is_read_as_times_new_roman` | The expected behavior stops holding: aliases apply before times is read as times new roman. |
| `layout::fonts::font_set::an_alias_lays_a_family_out_in_another` | The expected behavior stops holding: an alias lays a family out in another. |
| `layout::fonts::font_set::an_alias_to_a_family_found_nowhere_is_ignored` | The expected behavior stops holding: an alias to a family found nowhere is ignored. |
| `layout::fonts::font_set::candidates_follow_words_order_and_end_at_a_font_word_has` | The expected behavior stops holding: candidates follow words order and end at a font word has. |
| `layout::fonts::font_set::embedded_and_supplied_faces_merge_per_style` | The expected behavior stops holding: embedded and supplied faces merge per style. |
| `layout::fonts::font_set::faces_are_found_by_family_full_and_postscript_name` | The expected behavior stops holding: faces are found by family full and postscript name. |
| `layout::fonts::font_set::fs_type_is_read_per_os2_version` | The expected behavior stops holding: fs type is read per os2 version. |
| `layout::fonts::font_set::invalid_bytes_are_refused_and_add_nothing` | The expected behavior stops holding: invalid bytes are refused and add nothing. |
| `layout::fonts::font_set::metric_aliases_match_words_fonts` | The expected behavior stops holding: metric aliases match words fonts. |
| `layout::fonts::font_set::names_no_font_has_are_read_as_word_reads_them` | The expected behavior stops holding: names no font has are read as word reads them. |
| `layout::fonts::font_set::only_the_bundled_helvetica_leaves_its_gap_out_of_the_hhea_ascent` | The expected behavior stops holding: only the bundled helvetica leaves its gap out of the hhea ascent. |
| `layout::fonts::font_set::otf_outlines_are_measured` | The expected behavior stops holding: otf outlines are measured. |
| `layout::fonts::font_set::parse_file_keeps_faces_a_font_set_refuses` | The expected behavior stops holding: parse file keeps faces a font set refuses. |
| `layout::fonts::font_set::script_offsets_are_read_from_os2_or_fall_back_to_arial_s` | The expected behavior stops holding: script offsets are read from os2 or fall back to arial s. |
| `layout::fonts::font_set::script_sizes_are_read_from_os2_or_fall_back_to_1331_of_2048` | The expected behavior stops holding: script sizes are read from os2 or fall back to 1331 of 2048. |
| `layout::fonts::font_set::unicode_platform_names_are_read` | The expected behavior stops holding: unicode platform names are read. |
| `layout::fonts::hostile::a_chain_of_ligatures_over_a_doubled_key_stays_small` | The expected behavior stops holding: a chain of ligatures over a doubled key stays small. |
| `layout::fonts::hostile::a_collection_sharing_one_full_cmap_stops_at_the_file_budget` | The expected behavior stops holding: a collection sharing one full cmap stops at the file budget. |
| `layout::fonts::hostile::a_collection_skips_its_inconsistent_face` | The expected behavior stops holding: a collection skips its inconsistent face. |
| `layout::fonts::hostile::a_face_s_ligatures_are_read_from_its_gsub` | The expected behavior stops holding: a face s ligatures are read from its gsub. |
| `layout::fonts::hostile::a_face_with_an_empty_hmtx_is_refused_before_its_cmap` | The expected behavior stops holding: a face with an empty hmtx is refused before its cmap. |
| `layout::fonts::hostile::a_fixpoint_over_long_rules_pays_for_every_glyph_it_reads` | The expected behavior stops holding: a fixpoint over long rules pays for every glyph it reads. |
| `layout::fonts::hostile::a_format_12_subtable_must_be_whole` | The expected behavior stops holding: a format 12 subtable must be whole. |
| `layout::fonts::hostile::a_format_4_glyph_index_must_stay_in_its_subtable` | The expected behavior stops holding: a format 4 glyph index must stay in its subtable. |
| `layout::fonts::hostile::a_format_4_subtable_must_be_whole` | The expected behavior stops holding: a format 4 subtable must be whole. |
| `layout::fonts::hostile::a_gpos_kern_feature_replaces_the_kern_table` | The expected behavior stops holding: a gpos kern feature replaces the kern table. |
| `layout::fonts::hostile::a_gsub_of_aliased_rules_keeps_few_and_ligates_quickly` | The expected behavior stops holding: a gsub of aliased rules keeps few and ligates quickly. |
| `layout::fonts::hostile::a_gsub_over_its_budget_ligates_nothing_and_the_face_still_reads` | The expected behavior stops holding: a gsub over its budget ligates nothing and the face still reads. |
| `layout::fonts::hostile::a_kern_pair_listed_twice_takes_its_first_value` | The expected behavior stops holding: a kern pair listed twice takes its first value. |
| `layout::fonts::hostile::a_ligature_past_the_font_s_glyphs_is_skipped` | The expected behavior stops holding: a ligature past the font s glyphs is skipped. |
| `layout::fonts::hostile::a_one_em_file_of_a_font_word_measures_taller_takes_the_measured_line` | The expected behavior stops holding: a one em file of a font word measures taller takes the measured line. |
| `layout::fonts::hostile::a_refused_face_is_charged_for_the_entries_it_read` | The expected behavior stops holding: a refused face is charged for the entries it read. |
| `layout::fonts::hostile::a_small_valid_font_reads` | The expected behavior stops holding: a small valid font reads. |
| `layout::fonts::hostile::a_supplied_abadi_takes_words_measured_line` | The expected behavior stops holding: a supplied abadi takes words measured line. |
| `layout::fonts::hostile::ebrima_bold_has_its_own_measured_line` | The expected behavior stops holding: ebrima bold has its own measured line. |
| `layout::fonts::hostile::format_4_segments_may_share_one_code_point` | The expected behavior stops holding: format 4 segments may share one code point. |
| `layout::fonts::hostile::inconsistent_format_12_groups_are_refused` | The expected behavior stops holding: inconsistent format 12 groups are refused. |
| `layout::fonts::hostile::inconsistent_format_4_segments_are_refused` | The expected behavior stops holding: inconsistent format 4 segments are refused. |
| `layout::fonts::hostile::overlapping_kern_subtables_are_read_quickly` | The expected behavior stops holding: overlapping kern subtables are read quickly. |
| `layout::fonts::hostile::repeated_format_12_groups_are_refused_quickly` | The expected behavior stops holding: repeated format 12 groups are refused quickly. |
| `layout::fonts::hostile::repeated_format_4_segments_are_refused_quickly` | The expected behavior stops holding: repeated format 4 segments are refused quickly. |
| `layout::fonts::hostile::the_bundled_calibri_ligates_from_a_small_table` | The expected behavior stops holding: the bundled calibri ligates from a small table. |
| `layout::fonts::hostile::words_own_times_new_roman_takes_the_system_copys_gap` | The expected behavior stops holding: words own times new roman takes the system copys gap. |
| `layout::fonts::tests::a_decoration_line_out_of_bounds_is_left_to_the_default` | The expected behavior stops holding: a decoration line out of bounds is left to the default. |
| `layout::fonts::tests::a_face_whose_symbols_were_not_measured_measures_its_own` | The expected behavior stops holding: a face whose symbols were not measured measures its own. |
| `layout::fonts::tests::a_fallback_symbol_takes_the_face_word_s_cascade_gives_it` | The expected behavior stops holding: a fallback symbol takes the face word s cascade gives it. |
| `layout::fonts::tests::deobfuscation_xors_the_first_32_bytes` | The expected behavior stops holding: deobfuscation xors the first 32 bytes. |
| `layout::fonts::tests::every_bundled_text_face_records_each_fallback_symbol_and_ms_gothic_has_them_all` | The expected behavior stops holding: every bundled text face records each fallback symbol and ms gothic has them all. |
| `layout::fonts::tests::the_bundled_table_reads` | The expected behavior stops holding: the bundled table reads. |
| `layout::gpos::tests::a_hostile_table_runs_out_of_budget_quickly` | The expected behavior stops holding: a hostile table runs out of budget quickly. |
| `layout::gpos::tests::both_pair_formats_through_extensions_add_up_and_a_lookups_first_subtable_wins` | The expected behavior stops holding: both pair formats through extensions add up and a lookups first subtable wins. |
| `layout::gpos::tests::latin_text_takes_the_latin_scripts_kerning_else_the_default_scripts` | The expected behavior stops holding: latin text takes the latin scripts kerning else the default scripts. |
| `layout::gpos::tests::offsets_past_the_table_are_skipped` | The expected behavior stops holding: offsets past the table are skipped. |
| `layout::gsub::tests::a_table_cut_short_reads_what_it_holds` | The expected behavior stops holding: a table cut short reads what it holds. |
| `layout::gsub::tests::ligature_lookups_of_the_wanted_features_are_read_through_extensions` | The expected behavior stops holding: ligature lookups of the wanted features are read through extensions. |
| `layout::gsub::tests::lookups_apply_in_turn_and_a_later_one_joins_an_earlier_ligature` | The expected behavior stops holding: lookups apply in turn and a later one joins an earlier ligature. |
| `layout::gsub::tests::only_ligatures_the_mapped_letters_reach_are_kept_up_to_the_cap` | The expected behavior stops holding: only ligatures the mapped letters reach are kept up to the cap. |
| `layout::model::build::tests::arial_scripts_from_8_to_26_points_are_shifted_by_word_s_table` | The expected behavior stops holding: arial scripts from 8 to 26 points are shifted by word s table. |
| `layout::model::build::tests::scripts_are_shifted_as_word_shifts_them` | The expected behavior stops holding: scripts are shifted as word shifts them. |
| `layout::model::cascade::tests::a_band_of_any_size_ends_at_the_table_s_last_row` | The expected behavior stops holding: a band of any size ends at the table s last row. |
| `layout::model::cascade::tests::a_band_of_two_rows_covers_both` | The expected behavior stops holding: a band of two rows covers both. |
| `layout::model::cascade::tests::any_attribute_sets_the_look_and_a_missing_one_is_on` | The expected behavior stops holding: any attribute sets the look and a missing one is on. |
| `layout::model::cascade::tests::bands_count_from_the_first_body_row_and_column` | The expected behavior stops holding: bands count from the first body row and column. |
| `layout::model::cascade::tests::every_leading_header_row_is_a_first_row_and_bands_start_below` | The expected behavior stops holding: every leading header row is a first row and bands start below. |
| `layout::model::cascade::tests::ungrouped_header_rows_are_each_a_first_row` | The expected behavior stops holding: ungrouped header rows are each a first row. |
| `layout::model::colour::tests::a_hex_colour_is_six_hex_digits` | The expected behavior stops holding: a hex colour is six hex digits. |
| `layout::model::colour::tests::a_pattern_moves_each_channel_by_its_share_rounded_half_up` | The expected behavior stops holding: a pattern moves each channel by its share rounded half up. |
| `layout::model::colour::tests::an_out_of_range_pattern_is_clamped_or_ignored` | The expected behavior stops holding: an out of range pattern is clamped or ignored. |
| `layout::model::colour::tests::given_tint_and_shade_word_applies_the_tint` | The expected behavior stops holding: given tint and shade word applies the tint. |
| `layout::model::colour::tests::other_theme_variants_are_within_one_unit_of_word` | The expected behavior stops holding: other theme variants are within one unit of word. |
| `layout::model::colour::tests::the_eighth_patterns_are_half_a_percent_more` | The expected behavior stops holding: the eighth patterns are half a percent more. |
| `layout::model::colour::tests::tint_and_shade_give_word_s_theme_variants` | The expected behavior stops holding: tint and shade give word s theme variants. |
| `layout::model::edges::tests::a_hairline_loses_to_a_sized_border_and_beats_none` | The expected behavior stops holding: a hairline loses to a sized border and beats none. |
| `layout::model::edges::tests::none_and_nil_yield` | The expected behavior stops holding: none and nil yield. |
| `layout::model::edges::tests::spans_and_merges_remove_inner_edges` | The expected behavior stops holding: spans and merges remove inner edges. |
| `layout::model::edges::tests::the_heavier_drawn_border_wins_then_the_earlier_style_then_the_darker_colour` | The expected behavior stops holding: the heavier drawn border wins then the earlier style then the darker colour. |
| `layout::model::math::tests::a_display_taller_than_sixteen_lines_is_one_line` | The expected behavior stops holding: a display taller than sixteen lines is one line. |
| `layout::model::math::tests::a_fraction_inside_a_radical_inside_a_subscript` | The expected behavior stops holding: a fraction inside a radical inside a subscript. |
| `layout::model::math::tests::a_hostile_math_table_is_not_read` | The expected behavior stops holding: a hostile math table is not read. |
| `layout::model::math::tests::a_math_table_gives_its_script_geometry` | The expected behavior stops holding: a math table gives its script geometry. |
| `layout::model::math::tests::accents_and_bars` | Math accents and overbars attach to the wrong glyph. |
| `layout::model::math::tests::boxes_group_characters_and_limits` | The expected behavior stops holding: boxes group characters and limits. |
| `layout::model::math::tests::brackets_that_only_group_are_not_drawn` | The expected behavior stops holding: brackets that only group are not drawn. |
| `layout::model::math::tests::character_properties_take_their_first_character` | The expected behavior stops holding: character properties take their first character. |
| `layout::model::math::tests::deep_nesting_reads_as_text` | The expected behavior stops holding: deep nesting reads as text. |
| `layout::model::math::tests::delimiters` | Math delimiters have the wrong size or order. |
| `layout::model::math::tests::displays_stack_as_word_does` | The expected behavior stops holding: displays stack as word does. |
| `layout::model::math::tests::fractions` | Math fraction numerators and denominators are misplaced. |
| `layout::model::math::tests::functions` | Math function names or arguments are laid out incorrectly. |
| `layout::model::math::tests::matrices_and_equation_arrays` | The expected behavior stops holding: matrices and equation arrays. |
| `layout::model::math::tests::n_ary_operators` | Summation and other n-ary operators are laid out incorrectly. |
| `layout::model::math::tests::operators_are_spaced_between_operands_only` | The expected behavior stops holding: operators are spaced between operands only. |
| `layout::model::math::tests::radicals` | Radicals lose contents or have the wrong extent. |
| `layout::model::math::tests::runs_keep_their_text_and_their_run` | The expected behavior stops holding: runs keep their text and their run. |
| `layout::model::math::tests::scripts_are_drawn_small_and_raised_without_their_marks` | The expected behavior stops holding: scripts are drawn small and raised without their marks. |
| `layout::model::math::tests::scripts_take_their_geometry_and_the_space_after_them_from_a_math_table` | The expected behavior stops holding: scripts take their geometry and the space after them from a math table. |
| `layout::model::math::tests::subscripts_and_superscripts` | Math scripts are misplaced or have the wrong size. |
| `layout::model::math::tests::unknown_elements_give_their_text_in_order_and_deletions_none` | The expected behavior stops holding: unknown elements give their text in order and deletions none. |
| `layout::model::numbering::tests::a_long_level_text_is_read_and_written_short` | The expected behavior stops holding: a long level text is read and written short. |
| `layout::model::numbering::tests::a_long_list_id_is_not_read` | The expected behavior stops holding: a long list id is not read. |
| `layout::model::numbering::tests::every_format_at_the_extremes_is_written_short` | The expected behavior stops holding: every format at the extremes is written short. |
| `layout::model::numbering::tests::letters_and_symbols_start_over_past_thirty_repeats` | The expected behavior stops holding: letters and symbols start over past thirty repeats. |
| `layout::model::numbering::tests::roman_numerals_run_to_32767_and_start_over` | The expected behavior stops holding: roman numerals run to 32767 and start over. |
| `layout::model::numbering::tests::zero_is_a_space_in_letters_and_roman_and_nothing_in_symbols` | The expected behavior stops holding: zero is a space in letters and roman and nothing in symbols. |
| `layout::model::object::tests::a_vml_shape_s_style_places_it` | The expected behavior stops holding: a vml shape s style places it. |
| `layout::model::object::tests::a_vml_shape_s_wrap_and_frames_are_read` | The expected behavior stops holding: a vml shape s wrap and frames are read. |
| `layout::model::styles::tests::a_formats_clear_tab_stop_keeps_the_table_styles_stop` | The expected behavior stops holding: a formats clear tab stop keeps the table styles stop. |
| `layout::model::styles::tests::a_resolved_table_style_shares_its_bases_formats` | The expected behavior stops holding: a resolved table style shares its bases formats. |
| `layout::model::styles::tests::derived_styles_share_their_bases_font_name_and_tab_stops` | The expected behavior stops holding: derived styles share their bases font name and tab stops. |
| `layout::model::styles::tests::font_names_are_read_up_to_255_bytes` | The expected behavior stops holding: font names are read up to 255 bytes. |
| `layout::model::tests::a_band_size_past_32_bits_reads_as_the_largest` | The expected behavior stops holding: a band size past 32 bits reads as the largest. |
| `layout::model::tests::a_bordered_table_and_its_text_sit_where_word_puts_them` | The expected behavior stops holding: a bordered table and its text sit where word puts them. |
| `layout::model::tests::a_cell_ending_left_of_its_start_takes_no_column` | The expected behavior stops holding: a cell ending left of its start takes no column. |
| `layout::model::tests::a_clear_tab_in_the_document_defaults_is_no_stop_and_removes_none` | The expected behavior stops holding: a clear tab in the document defaults is no stop and removes none. |
| `layout::model::tests::a_display_equation_is_a_line_of_its_own_aligned_by_its_jc` | The expected behavior stops holding: a display equation is a line of its own aligned by its jc. |
| `layout::model::tests::a_display_equation_is_as_tall_as_its_stack` | The expected behavior stops holding: a display equation is as tall as its stack. |
| `layout::model::tests::a_field_shown_beside_a_ligature_keeps_its_kerning` | The expected behavior stops holding: a field shown beside a ligature keeps its kerning. |
| `layout::model::tests::a_label_takes_the_height_of_the_face_drawing_it` | The expected behavior stops holding: a label takes the height of the face drawing it. |
| `layout::model::tests::a_ligature_across_a_field_s_edge_forms_again_over_the_value_shown` | The expected behavior stops holding: a ligature across a field s edge forms again over the value shown. |
| `layout::model::tests::a_ligature_forms_across_runs_that_differ_only_in_colour` | The expected behavior stops holding: a ligature forms across runs that differ only in colour. |
| `layout::model::tests::a_ligature_s_first_letter_takes_its_advance_and_the_rest_none` | The expected behavior stops holding: a ligature s first letter takes its advance and the rest none. |
| `layout::model::tests::a_list_suffix_is_a_tab_a_space_or_nothing` | The expected behavior stops holding: a list suffix is a tab a space or nothing. |
| `layout::model::tests::a_nested_table_as_wide_as_its_bordered_cell_keeps_its_columns` | The expected behavior stops holding: a nested table as wide as its bordered cell keeps its columns. |
| `layout::model::tests::a_nil_cell_margin_is_unset_and_a_nil_table_cell_margin_is_zero` | The expected behavior stops holding: a nil cell margin is unset and a nil table cell margin is zero. |
| `layout::model::tests::a_paragraph_keeps_64_tab_stops_shared_with_the_next_alike` | The expected behavior stops holding: a paragraph keeps 64 tab stops shared with the next alike. |
| `layout::model::tests::a_paragraph_style_s_list_level_indents_beneath_the_style` | The expected behavior stops holding: a paragraph style s list level indents beneath the style. |
| `layout::model::tests::a_paragraphs_fields_are_shown_in_one_pass_that_keeps_its_marks_in_place` | The expected behavior stops holding: a paragraphs fields are shown in one pass that keeps its marks in place. |
| `layout::model::tests::a_relationship_and_its_bookmarks_make_one_link_each_and_are_charged` | The expected behavior stops holding: a relationship and its bookmarks make one link each and are charged. |
| `layout::model::tests::a_row_exception_gives_its_row_table_borders_but_no_fill` | The expected behavior stops holding: a row exception gives its row table borders but no fill. |
| `layout::model::tests::a_script_is_set_small_and_raised_and_its_line_extent_moves_with_it` | The expected behavior stops holding: a script is set small and raised and its line extent moves with it. |
| `layout::model::tests::a_soft_hyphen_or_optional_break_inside_a_ligature_breaks_it` | The expected behavior stops holding: a soft hyphen or optional break inside a ligature breaks it. |
| `layout::model::tests::a_style_format_beats_a_row_exception_and_a_cell_nil_stops_both` | The expected behavior stops holding: a style format beats a row exception and a cell nil stops both. |
| `layout::model::tests::a_style_named_normal_without_w_default_is_the_default_paragraph_style` | The expected behavior stops holding: a style named normal without w default is the default paragraph style. |
| `layout::model::tests::a_style_s_none_turns_the_defaults_ligatures_off` | The expected behavior stops holding: a style s none turns the defaults ligatures off. |
| `layout::model::tests::a_synthesized_bold_label_s_suffix_space_is_not_widened` | The expected behavior stops holding: a synthesized bold label s suffix space is not widened. |
| `layout::model::tests::a_synthesized_bold_widens_each_glyph_by_a_fiftieth_of_its_size_and_leaves_spaces` | The expected behavior stops holding: a synthesized bold widens each glyph by a fiftieth of its size and leaves spaces. |
| `layout::model::tests::a_vertical_merge_keeps_its_first_cell_s_fill_and_alignment` | The expected behavior stops holding: a vertical merge keeps its first cell s fill and alignment. |
| `layout::model::tests::a_zero_size_border_is_drawn_at_the_thinnest_and_takes_no_room` | The expected behavior stops holding: a zero size border is drawn at the thinnest and takes no room. |
| `layout::model::tests::a_zero_size_cell_border_adds_nothing_to_the_row` | The expected behavior stops holding: a zero size cell border adds nothing to the row. |
| `layout::model::tests::a_zero_width_cell_after_a_deleted_one_takes_no_column` | The expected behavior stops holding: a zero width cell after a deleted one takes no column. |
| `layout::model::tests::an_equation_after_a_page_field_keeps_its_pieces_when_the_field_is_shown` | The expected behavior stops holding: an equation after a page field keeps its pieces when the field is shown. |
| `layout::model::tests::an_inline_equation_is_its_linear_text_where_it_stands` | The expected behavior stops holding: an inline equation is its linear text where it stands. |
| `layout::model::tests::any_letter_spacing_turns_ligatures_off` | The expected behavior stops holding: any letter spacing turns ligatures off. |
| `layout::model::tests::below_mode_15_ligatures_or_kerning_stop_a_closing_mark_hanging` | The expected behavior stops holding: below mode 15 ligatures or kerning stop a closing mark hanging. |
| `layout::model::tests::bookmarks_keep_the_piece_they_stand_before` | The expected behavior stops holding: bookmarks keep the piece they stand before. |
| `layout::model::tests::cells_past_the_grid_s_last_column_follow_the_cell_before` | The expected behavior stops holding: cells past the grid s last column follow the cell before. |
| `layout::model::tests::cells_sit_on_the_grid_and_the_table_on_its_indent` | The expected behavior stops holding: cells sit on the grid and the table on its indent. |
| `layout::model::tests::closing_marks_hang_under_east_asian_layout_by_the_runs_east_asian_language` | The expected behavior stops holding: closing marks hang under east asian layout by the runs east asian language. |
| `layout::model::tests::cnf_style_does_not_move_a_cell_into_a_format` | The expected behavior stops holding: cnf style does not move a cell into a format. |
| `layout::model::tests::conditional_formats_reach_cells_by_position_in_order` | The expected behavior stops holding: conditional formats reach cells by position in order. |
| `layout::model::tests::deleted_cells_add_no_grid_columns_past_word_s_63` | The expected behavior stops holding: deleted cells add no grid columns past word s 63. |
| `layout::model::tests::discretional_ligatures_join_times_new_roman_s_th_and_fi` | The expected behavior stops holding: discretional ligatures join times new roman s th and fi. |
| `layout::model::tests::distinct_link_targets_are_bounded_over_the_document` | The expected behavior stops holding: distinct link targets are bounded over the document. |
| `layout::model::tests::equations_use_cambria_math_only_when_it_is_supplied` | The expected behavior stops holding: equations use cambria math only when it is supplied. |
| `layout::model::tests::faces_without_the_features_are_unchanged` | The expected behavior stops holding: faces without the features are unchanged. |
| `layout::model::tests::header_rows_are_one_first_row_in_mode_15_unless_the_setting_says_not` | The expected behavior stops holding: header rows are one first row in mode 15 unless the setting says not. |
| `layout::model::tests::hyperlink_fields_are_charged` | The expected behavior stops holding: hyperlink fields are charged. |
| `layout::model::tests::kerning_runs_on_across_runs_of_the_same_look` | The expected behavior stops holding: kerning runs on across runs of the same look. |
| `layout::model::tests::kerning_starts_at_the_size_w_kern_gives` | The expected behavior stops holding: kerning starts at the size w kern gives. |
| `layout::model::tests::kerning_takes_gpos_pairs_in_mode_15_and_the_kern_table_below` | The expected behavior stops holding: kerning takes gpos pairs in mode 15 and the kern table below. |
| `layout::model::tests::kerning_takes_the_ligature_glyph_s_own_pairs` | The expected behavior stops holding: kerning takes the ligature glyph s own pairs. |
| `layout::model::tests::ligatures_need_mode_15_or_open_type_features` | The expected behavior stops holding: ligatures need mode 15 or open type features. |
| `layout::model::tests::list_label_characters_are_bounded_over_the_document` | The expected behavior stops holding: list label characters are bounded over the document. |
| `layout::model::tests::many_w_tabs_in_one_ppr_share_the_64` | The expected behavior stops holding: many w tabs in one ppr share the 64. |
| `layout::model::tests::merges_past_the_63rd_column_keep_their_own_look` | The expected behavior stops holding: merges past the 63rd column keep their own look. |
| `layout::model::tests::only_the_default_table_style_s_family_hangs_its_styled_margin_out` | The expected behavior stops holding: only the default table style s family hangs its styled margin out. |
| `layout::model::tests::only_the_levels_own_vanish_hides_a_label` | The expected behavior stops holding: only the levels own vanish hides a label. |
| `layout::model::tests::only_the_paragraph_style_named_normal_meets_a_table_edge` | The expected behavior stops holding: only the paragraph style named normal meets a table edge. |
| `layout::model::tests::outline_levels_follow_the_style_chain_and_built_in_heading_names` | The expected behavior stops holding: outline levels follow the style chain and built in heading names. |
| `layout::model::tests::overflow_punct_is_on_outside_tables_unless_the_paragraph_turns_it_off` | The expected behavior stops holding: overflow punct is on outside tables unless the paragraph turns it off. |
| `layout::model::tests::paragraph_shading_and_borders_come_from_the_style_and_direct_formatting` | The expected behavior stops holding: paragraph shading and borders come from the style and direct formatting. |
| `layout::model::tests::paragraphs_share_one_copy_of_the_default_style_id` | The expected behavior stops holding: paragraphs share one copy of the default style id. |
| `layout::model::tests::scripts_are_set_as_cambria_math_sets_them_whatever_font_draws_them` | The expected behavior stops holding: scripts are set as cambria math sets them whatever font draws them. |
| `layout::model::tests::sections_share_the_settings_note_number_format` | The expected behavior stops holding: sections share the settings note number format. |
| `layout::model::tests::small_capitals_and_their_spaces_are_four_fifths_rounded_to_a_half_point` | The expected behavior stops holding: small capitals and their spaces are four fifths rounded to a half point. |
| `layout::model::tests::start_and_end_and_indent_characters_win_over_left_and_right` | The expected behavior stops holding: start and end and indent characters win over left and right. |
| `layout::model::tests::table_rows_times_grid_columns_are_bounded_by_max_xml_nodes` | The expected behavior stops holding: table rows times grid columns are bounded by max xml nodes. |
| `layout::model::tests::the_default_paragraph_style_is_found_by_its_name_not_its_id` | The expected behavior stops holding: the default paragraph style is found by its name not its id. |
| `layout::model::tests::the_gutter_and_mirror_margins_place_the_margins_as_word_does` | The expected behavior stops holding: the gutter and mirror margins place the margins as word does. |
| `layout::model::tests::the_last_w_default_paragraph_style_wins_and_an_off_one_still_falls_back_to_normal` | The expected behavior stops holding: the last w default paragraph style wins and an off one still falls back to normal. |
| `layout::model::tests::without_a_look_the_table_shows_the_first_row_column_and_row_bands` | The expected behavior stops holding: without a look the table shows the first row column and row bands. |
| `layout::model::tests::without_the_override_setting_normal_s_size_and_left_alignment_give_way_to_the_table_style` | The expected behavior stops holding: without the override setting normal s size and left alignment give way to the table style. |
| `layout::note_tests::a_bottom_aligned_page_moves_its_paragraph_boxes_down_with_their_lines` | The expected behavior stops holding: a bottom aligned page moves its paragraph boxes down with their lines. |
| `layout::note_tests::a_bottom_border_stays_above_a_note_that_splits` | The expected behavior stops holding: a bottom border stays above a note that splits. |
| `layout::note_tests::a_centred_section_centres_its_body_above_the_notes_which_stay_at_the_foot` | The expected behavior stops holding: a centred section centres its body above the notes which stay at the foot. |
| `layout::note_tests::a_custom_mark_is_its_own_text_and_takes_no_number` | The expected behavior stops holding: a custom mark is its own text and takes no number. |
| `layout::note_tests::a_long_note_goes_on_under_the_continuation_separator_each_line_once` | The expected behavior stops holding: a long note goes on under the continuation separator each line once. |
| `layout::note_tests::a_note_mark_at_an_extreme_start_stays_short` | The expected behavior stops holding: a note mark at an extreme start stays short. |
| `layout::note_tests::a_note_split_over_many_pages_takes_work_by_its_lines` | The expected behavior stops holding: a note split over many pages takes work by its lines. |
| `layout::note_tests::a_note_taller_than_the_page_still_ends` | The expected behavior stops holding: a note taller than the page still ends. |
| `layout::note_tests::a_note_that_fits_sits_on_the_body_bottom_below_its_separator` | The expected behavior stops holding: a note that fits sits on the body bottom below its separator. |
| `layout::note_tests::a_note_whose_table_goes_on_to_the_next_page_is_reported_and_laid_out` | The expected behavior stops holding: a note whose table goes on to the next page is reported and laid out. |
| `layout::note_tests::a_paragraph_box_ends_above_the_footnote_area` | The expected behavior stops holding: a paragraph box ends above the footnote area. |
| `layout::note_tests::a_reference_in_a_table_cell_reserves_on_the_page_its_row_lands` | The expected behavior stops holding: a reference in a table cell reserves on the page its row lands. |
| `layout::note_tests::a_reference_line_that_fits_without_its_note_moves_with_it` | The expected behavior stops holding: a reference line that fits without its note moves with it. |
| `layout::note_tests::a_separator_s_spacing_takes_room_only_where_the_settings_list_it` | The expected behavior stops holding: a separator s spacing takes room only where the settings list it. |
| `layout::note_tests::a_splitting_cell_gives_up_its_cited_last_line_with_its_note` | The expected behavior stops holding: a splitting cell gives up its cited last line with its note. |
| `layout::note_tests::a_splitting_cell_gives_up_lines_until_its_note_starts` | The expected behavior stops holding: a splitting cell gives up lines until its note starts. |
| `layout::note_tests::a_splitting_cell_keeps_its_lines_when_their_note_fits` | The expected behavior stops holding: a splitting cell keeps its lines when their note fits. |
| `layout::note_tests::a_splitting_row_ends_at_the_line_whose_note_goes_on` | The expected behavior stops holding: a splitting row ends at the line whose note goes on. |
| `layout::note_tests::an_aligned_merge_a_note_breaks_across_pages_is_aligned_to_the_top` | The expected behavior stops holding: an aligned merge a note breaks across pages is aligned to the top. |
| `layout::note_tests::an_unlisted_separator_s_spacing_goes_above_its_line` | The expected behavior stops holding: an unlisted separator s spacing goes above its line. |
| `layout::note_tests::below_mode_15_a_separator_s_spacing_counts_only_above_a_note_going_on` | The expected behavior stops holding: below mode 15 a separator s spacing counts only above a note going on. |
| `layout::note_tests::below_mode_15_multiple_spacing_s_extra_and_space_after_run_into_the_notes` | The expected behavior stops holding: below mode 15 multiple spacing s extra and space after run into the notes. |
| `layout::note_tests::bordered_endnote_paragraphs_join_among_themselves_and_not_the_body` | The expected behavior stops holding: bordered endnote paragraphs join among themselves and not the body. |
| `layout::note_tests::endnotes_follow_the_last_block_numbered_in_roman` | The expected behavior stops holding: endnotes follow the last block numbered in roman. |
| `layout::note_tests::every_layout_stops_breaking_lines_just_past_the_budget` | The expected behavior stops holding: every layout stops breaking lines just past the budget. |
| `layout::note_tests::footnote_numbers_restart_on_each_page_when_settings_say_so` | The expected behavior stops holding: footnote numbers restart on each page when settings say so. |
| `layout::note_tests::in_mode_15_a_line_under_footnotes_stays_above_them_with_its_space_after` | The expected behavior stops holding: in mode 15 a line under footnotes stays above them with its space after. |
| `layout::note_tests::keep_lines_counts_the_space_after_above_footnotes` | The expected behavior stops holding: keep lines counts the space after above footnotes. |
| `layout::note_tests::keep_with_next_counts_multiple_spacing_s_extra_above_footnotes` | The expected behavior stops holding: keep with next counts multiple spacing s extra above footnotes. |
| `layout::note_tests::keep_with_next_counts_the_space_after_above_footnotes` | The expected behavior stops holding: keep with next counts the space after above footnotes. |
| `layout::note_tests::keep_with_next_counts_what_moves_the_next_paragraph` | The expected behavior stops holding: keep with next counts what moves the next paragraph. |
| `layout::note_tests::note_marks_start_over_and_write_0_as_in_word` | The expected behavior stops holding: note marks start over and write 0 as in word. |
| `layout::note_tests::notes_count_toward_the_work_budget` | The expected behavior stops holding: notes count toward the work budget. |
| `layout::note_tests::notes_move_the_pages_bookmarks_report` | The expected behavior stops holding: notes move the pages bookmarks report. |
| `layout::note_tests::notes_sit_on_the_body_bottom_a_tall_footer_raises` | The expected behavior stops holding: notes sit on the body bottom a tall footer raises. |
| `layout::note_tests::only_a_page_s_first_footnote_opens_without_automatic_space_before` | The expected behavior stops holding: only a page s first footnote opens without automatic space before. |
| `layout::note_tests::only_the_first_endnote_opens_without_automatic_space_before` | The expected behavior stops holding: only the first endnote opens without automatic space before. |
| `layout::note_tests::page_records_report_a_note_s_object_and_the_compatibility_mode` | The expected behavior stops holding: page records report a note s object and the compatibility mode. |
| `layout::note_tests::the_first_endnote_cited_opens_without_automatic_space_before` | The expected behavior stops holding: the first endnote cited opens without automatic space before. |
| `layout::note_tests::two_references_on_one_line_take_both_notes_in_order` | The expected behavior stops holding: two references on one line take both notes in order. |
| `layout::section_tests::a_blank_page_has_the_next_section_s_paper_and_no_section_counts_it` | The expected behavior stops holding: a blank page has the next section s paper and no section counts it. |
| `layout::section_tests::a_centred_or_bottom_aligned_section_moves_its_pages_body_down` | The expected behavior stops holding: a centred or bottom aligned section moves its pages body down. |
| `layout::section_tests::a_continuous_section_after_a_centred_one_s_empty_break_centres_the_whole_page` | The expected behavior stops holding: a continuous section after a centred one s empty break centres the whole page. |
| `layout::section_tests::a_continuous_section_on_other_paper_starts_a_page_as_in_word` | The expected behavior stops holding: a continuous section on other paper starts a page as in word. |
| `layout::section_tests::a_continuous_section_on_the_same_paper_stays_on_the_page` | The expected behavior stops holding: a continuous section on the same paper stays on the page. |
| `layout::section_tests::a_header_s_text_box_from_the_margin_follows_mirror_margins` | The expected behavior stops holding: a header s text box from the margin follows mirror margins. |
| `layout::section_tests::a_landscape_section_between_portrait_ones_has_its_own_paper` | The expected behavior stops holding: a landscape section between portrait ones has its own paper. |
| `layout::section_tests::a_page_number_at_an_extreme_start_stays_short` | The expected behavior stops holding: a page number at an extreme start stays short. |
| `layout::section_tests::a_section_s_first_paragraph_keeps_the_space_before_its_previous_after_left` | The expected behavior stops holding: a section s first paragraph keeps the space before its previous after left. |
| `layout::section_tests::an_odd_or_even_start_inserts_a_blank_page_when_the_number_needs_it` | The expected behavior stops holding: an odd or even start inserts a blank page when the number needs it. |
| `layout::section_tests::contents_entries_in_chapter_numbered_sections_keep_their_numbers` | The expected behavior stops holding: contents entries in chapter numbered sections keep their numbers. |
| `layout::section_tests::contents_numbers_past_roman_and_letters_are_written_as_word_writes_them` | The expected behavior stops holding: contents numbers past roman and letters are written as word writes them. |
| `layout::section_tests::contents_numbers_take_their_section_s_format_and_restart` | The expected behavior stops holding: contents numbers take their section s format and restart. |
| `layout::section_tests::mirror_margins_swap_on_pages_showing_an_even_number` | The expected behavior stops holding: mirror margins swap on pages showing an even number. |
| `layout::section_tests::page_references_and_page_counts_past_their_format_are_written_as_word_writes_them` | The expected behavior stops holding: page references and page counts past their format are written as word writes them. |
| `layout::section_tests::roman_front_matter_is_followed_by_decimal_pages_from_1` | The expected behavior stops holding: roman front matter is followed by decimal pages from 1. |
| `layout::story_tests::a_band_over_the_body_leaves_one_line_a_page` | The expected behavior stops holding: a band over the body leaves one line a page. |
| `layout::story_tests::a_comma_hangs_past_the_right_margin_under_east_asian_layout_as_in_word` | The expected behavior stops holding: a comma hangs past the right margin under east asian layout as in word. |
| `layout::story_tests::a_contents_refresh_keeps_numbers_that_do_not_settle_and_asks_word_to_update` | The expected behavior stops holding: a contents refresh keeps numbers that do not settle and asks word to update. |
| `layout::story_tests::a_contents_refresh_past_a_layout_bound_asks_word_to_update` | The expected behavior stops holding: a contents refresh past a layout bound asks word to update. |
| `layout::story_tests::a_contents_refresh_with_supplied_fonts_also_keeps_numbers_that_do_not_settle` | The expected behavior stops holding: a contents refresh with supplied fonts also keeps numbers that do not settle. |
| `layout::story_tests::a_continued_paragraph_s_object_is_placed_from_its_top_on_the_page` | The expected behavior stops holding: a continued paragraph s object is placed from its top on the page. |
| `layout::story_tests::a_continuous_section_restarts_numbering_from_the_next_page` | The expected behavior stops holding: a continuous section restarts numbering from the next page. |
| `layout::story_tests::a_contour_past_the_body_s_bottom_stops_its_first_line_there` | The expected behavior stops holding: a contour past the body s bottom stops its first line there. |
| `layout::story_tests::a_date_keeps_its_stored_value_and_warns` | The expected behavior stops holding: a date keeps its stored value and warns. |
| `layout::story_tests::a_field_ending_inside_an_earlier_field_keeps_its_stored_result` | The expected behavior stops holding: a field ending inside an earlier field keeps its stored result. |
| `layout::story_tests::a_footer_frame_after_a_table_or_beside_another_frame_stays_in_the_flow` | The expected behavior stops holding: a footer frame after a table or beside another frame stays in the flow. |
| `layout::story_tests::a_footer_frame_is_placed_from_the_paragraph_before_or_the_table_after` | The expected behavior stops holding: a footer frame is placed from the paragraph before or the table after. |
| `layout::story_tests::a_footer_frame_sits_beside_its_lines` | The expected behavior stops holding: a footer frame sits beside its lines. |
| `layout::story_tests::a_footer_object_s_effect_extent_ends_the_body_higher` | The expected behavior stops holding: a footer object s effect extent ends the body higher. |
| `layout::story_tests::a_footer_row_s_cell_margins_go_outside_its_at_least_height` | The expected behavior stops holding: a footer row s cell margins go outside its at least height. |
| `layout::story_tests::a_footer_s_wrapping_object_ends_the_body_above_it` | The expected behavior stops holding: a footer s wrapping object ends the body above it. |
| `layout::story_tests::a_footer_shows_page_3_of_12` | The expected behavior stops holding: a footer shows page 3 of 12. |
| `layout::story_tests::a_footer_taller_than_the_bottom_margin_pushes_the_body_up` | The expected behavior stops holding: a footer taller than the bottom margin pushes the body up. |
| `layout::story_tests::a_footer_that_wraps_at_ten_pages_settles_where_its_numbers_hold` | The expected behavior stops holding: a footer that wraps at ten pages settles where its numbers hold. |
| `layout::story_tests::a_header_object_s_effect_extent_widens_its_band` | The expected behavior stops holding: a header object s effect extent widens its band. |
| `layout::story_tests::a_header_opens_without_automatic_space_before` | The expected behavior stops holding: a header opens without automatic space before. |
| `layout::story_tests::a_header_s_and_footer_s_first_items_are_reported` | The expected behavior stops holding: a header s and footer s first items are reported. |
| `layout::story_tests::a_header_s_wrapping_object_starts_the_body_below_it` | The expected behavior stops holding: a header s wrapping object starts the body below it. |
| `layout::story_tests::a_header_s_wrapping_vml_picture_takes_room_as_word_wraps_it` | The expected behavior stops holding: a header s wrapping vml picture takes room as word wraps it. |
| `layout::story_tests::a_header_table_cell_s_object_is_reported_without_a_band` | The expected behavior stops holding: a header table cell s object is reported without a band. |
| `layout::story_tests::a_header_taller_than_the_top_margin_pushes_the_body_down` | The expected behavior stops holding: a header taller than the top margin pushes the body down. |
| `layout::story_tests::a_line_fills_both_sides_of_a_picture_in_turn` | The expected behavior stops holding: a line fills both sides of a picture in turn. |
| `layout::story_tests::a_line_moved_below_a_picture_still_fits_the_page` | The expected behavior stops holding: a line moved below a picture still fits the page. |
| `layout::story_tests::a_line_reports_its_left_width_and_right_edge` | The expected behavior stops holding: a line reports its left width and right edge. |
| `layout::story_tests::a_lone_unequal_column_moves_only_the_body_s_objects_from_the_column` | The expected behavior stops holding: a lone unequal column moves only the body s objects from the column. |
| `layout::story_tests::a_mode_15_footer_frame_before_a_moved_line_keeps_its_place` | The expected behavior stops holding: a mode 15 footer frame before a moved line keeps its place. |
| `layout::story_tests::a_mode_15_footer_frame_follows_its_moved_line` | The expected behavior stops holding: a mode 15 footer frame follows its moved line. |
| `layout::story_tests::a_mode_15_footer_frame_over_an_object_from_the_margin_keeps_its_first_layout` | The expected behavior stops holding: a mode 15 footer frame over an object from the margin keeps its first layout. |
| `layout::story_tests::a_mode_15_footer_grows_up_by_its_line_s_band` | The expected behavior stops holding: a mode 15 footer grows up by its line s band. |
| `layout::story_tests::a_mode_15_footer_is_placed_by_its_second_layout` | The expected behavior stops holding: a mode 15 footer is placed by its second layout. |
| `layout::story_tests::a_mode_15_footer_keeps_its_last_layout_that_moved_a_line` | The expected behavior stops holding: a mode 15 footer keeps its last layout that moved a line. |
| `layout::story_tests::a_mode_15_footer_kept_under_a_long_header_is_reported` | The expected behavior stops holding: a mode 15 footer kept under a long header is reported. |
| `layout::story_tests::a_mode_15_footer_line_keeps_its_space_before_below_the_band` | The expected behavior stops holding: a mode 15 footer line keeps its space before below the band. |
| `layout::story_tests::a_mode_15_footer_s_band_can_move_a_line_off_the_page` | The expected behavior stops holding: a mode 15 footer s band can move a line off the page. |
| `layout::story_tests::a_mode_15_footer_under_an_object_from_the_margin_and_a_long_header` | The expected behavior stops holding: a mode 15 footer under an object from the margin and a long header. |
| `layout::story_tests::a_mode_15_footer_under_an_object_from_the_margin_is_placed_as_from_the_page` | The expected behavior stops holding: a mode 15 footer under an object from the margin is placed as from the page. |
| `layout::story_tests::a_mode_15_header_s_later_line_steps_past_a_contour` | The expected behavior stops holding: a mode 15 header s later line steps past a contour. |
| `layout::story_tests::a_mode_15_header_s_line_steps_past_a_contour` | The expected behavior stops holding: a mode 15 header s line steps past a contour. |
| `layout::story_tests::a_mode_15_header_s_line_under_an_object_from_the_margin_is_reported` | The expected behavior stops holding: a mode 15 header s line under an object from the margin is reported. |
| `layout::story_tests::a_mode_15_header_s_lines_start_below_its_band` | The expected behavior stops holding: a mode 15 header s lines start below its band. |
| `layout::story_tests::a_moved_header_line_moves_the_margin_without_a_footer` | The expected behavior stops holding: a moved header line moves the margin without a footer. |
| `layout::story_tests::a_negative_margin_is_exact` | The expected behavior stops holding: a negative margin is exact. |
| `layout::story_tests::a_page_background_adds_empty_header_and_footer_paragraphs` | The expected behavior stops holding: a page background adds empty header and footer paragraphs. |
| `layout::story_tests::a_page_number_past_its_letters_or_numerals_warns_wherever_it_shows` | The expected behavior stops holding: a page number past its letters or numerals warns wherever it shows. |
| `layout::story_tests::a_page_number_takes_its_code_runs_size` | The expected behavior stops holding: a page number takes its code runs size. |
| `layout::story_tests::a_page_s_first_item_is_a_frame_or_a_floating_table` | The expected behavior stops holding: a page s first item is a frame or a floating table. |
| `layout::story_tests::a_paragraph_and_the_first_cell_below_it_drop_their_shared_contextual_spacing` | The expected behavior stops holding: a paragraph and the first cell below it drop their shared contextual spacing. |
| `layout::story_tests::a_paragraph_going_on_below_a_picture_takes_no_space_before_again` | The expected behavior stops holding: a paragraph going on below a picture takes no space before again. |
| `layout::story_tests::a_paragraph_naming_an_undefined_style_takes_the_default_one` | The expected behavior stops holding: a paragraph naming an undefined style takes the default one. |
| `layout::story_tests::a_paragraph_with_no_room_beside_a_picture_keeps_its_space_before` | The expected behavior stops holding: a paragraph with no room beside a picture keeps its space before. |
| `layout::story_tests::a_picture_beside_only_tabs_spaces_or_a_line_break_is_alone_on_its_line` | The expected behavior stops holding: a picture beside only tabs spaces or a line break is alone on its line. |
| `layout::story_tests::a_section_inherits_the_headers_it_does_not_name` | The expected behavior stops holding: a section inherits the headers it does not name. |
| `layout::story_tests::a_split_row_waits_for_a_page_with_room_for_its_line` | The expected behavior stops holding: a split row waits for a page with room for its line. |
| `layout::story_tests::a_story_ends_before_a_picture_past_half_the_page` | The expected behavior stops holding: a story ends before a picture past half the page. |
| `layout::story_tests::a_story_past_half_the_page_is_clipped_and_warned` | The expected behavior stops holding: a story past half the page is clipped and warned. |
| `layout::story_tests::a_table_across_a_picture_as_tall_as_the_page_stays_and_is_reported` | The expected behavior stops holding: a table across a picture as tall as the page stays and is reported. |
| `layout::story_tests::a_table_end_drops_the_before_of_a_contextual_paragraph_in_normal` | The expected behavior stops holding: a table end drops the before of a contextual paragraph in normal. |
| `layout::story_tests::a_table_naming_an_undefined_style_takes_the_default_one` | The expected behavior stops holding: a table naming an undefined style takes the default one. |
| `layout::story_tests::a_table_row_crossing_a_header_picture_starts_below_it` | The expected behavior stops holding: a table row crossing a header picture starts below it. |
| `layout::story_tests::a_table_s_later_pages_start_below_the_picture` | The expected behavior stops holding: a table s later pages start below the picture. |
| `layout::story_tests::a_top_and_bottom_object_in_a_side_margin_takes_no_room` | The expected behavior stops holding: a top and bottom object in a side margin takes no room. |
| `layout::story_tests::a_word_wider_than_the_room_beside_a_picture_goes_below_it` | The expected behavior stops holding: a word wider than the room beside a picture goes below it. |
| `layout::story_tests::an_absolutely_placed_vml_picture_with_no_wrap_takes_no_room` | The expected behavior stops holding: an absolutely placed vml picture with no wrap takes no room. |
| `layout::story_tests::an_exact_top_margin_places_objects_from_the_margin` | The expected behavior stops holding: an exact top margin places objects from the margin. |
| `layout::story_tests::an_object_from_the_margin_is_placed_below_a_long_header` | The expected behavior stops holding: an object from the margin is placed below a long header. |
| `layout::story_tests::an_object_s_wrap_polygon_is_reported_on_the_page` | The expected behavior stops holding: an object s wrap polygon is reported on the page. |
| `layout::story_tests::an_oversized_header_and_footer_leave_the_body_its_least_height` | The expected behavior stops holding: an oversized header and footer leave the body its least height. |
| `layout::story_tests::an_unsettled_footer_frame_stays_in_the_flow` | The expected behavior stops holding: an unsettled footer frame stays in the flow. |
| `layout::story_tests::below_mode_15_the_body_s_first_line_steps_past_a_header_s_contour` | The expected behavior stops holding: below mode 15 the body s first line steps past a header s contour. |
| `layout::story_tests::body_lines_crossing_a_header_picture_run_beside_it` | The expected behavior stops holding: body lines crossing a header picture run beside it. |
| `layout::story_tests::body_lines_run_beside_a_footer_picture_and_whole_on_the_next_page` | The expected behavior stops holding: body lines run beside a footer picture and whole on the next page. |
| `layout::story_tests::chained_bands_both_take_room` | The expected behavior stops holding: chained bands both take room. |
| `layout::story_tests::each_page_gives_what_ended_the_page_before` | The expected behavior stops holding: each page gives what ended the page before. |
| `layout::story_tests::each_page_shows_its_first_even_or_default_header` | The expected behavior stops holding: each page shows its first even or default header. |
| `layout::story_tests::empty_header_lines_stay_beside_a_contour_and_the_body_steps_past_it` | The expected behavior stops holding: empty header lines stay beside a contour and the body steps past it. |
| `layout::story_tests::fields_with_empty_results_side_by_side_each_show_their_value` | The expected behavior stops holding: fields with empty results side by side each show their value. |
| `layout::story_tests::letter_page_numbers_and_huge_starts_stay_small` | The expected behavior stops holding: letter page numbers and huge starts stay small. |
| `layout::story_tests::lines_beside_a_header_picture_run_to_a_lone_unequal_column_s_edge` | The expected behavior stops holding: lines beside a header picture run to a lone unequal column s edge. |
| `layout::story_tests::lines_narrowed_on_one_page_are_whole_on_the_next` | The expected behavior stops holding: lines narrowed on one page are whole on the next. |
| `layout::story_tests::number_formats_layout_does_not_write_show_arabic_and_warn` | The expected behavior stops holding: number formats layout does not write show arabic and warn. |
| `layout::story_tests::objects_from_the_margin_are_placed_below_a_long_header` | The expected behavior stops holding: objects from the margin are placed below a long header. |
| `layout::story_tests::only_pages_whose_header_holds_the_object_lose_room` | The expected behavior stops holding: only pages whose header holds the object lose room. |
| `layout::story_tests::page_numbers_take_their_format_switch_and_the_section_s_format` | The expected behavior stops holding: page numbers take their format switch and the section s format. |
| `layout::story_tests::page_numbers_that_change_their_own_layout_refuse` | The expected behavior stops holding: page numbers that change their own layout refuse. |
| `layout::story_tests::page_records_give_the_header_s_extent_and_its_object_s_band` | The expected behavior stops holding: page records give the header s extent and its object s band. |
| `layout::story_tests::page_references_and_body_page_fields_settle` | The expected behavior stops holding: page references and body page fields settle. |
| `layout::story_tests::placed_paragraphs_stay_the_body_s_with_stories_laid_out` | The expected behavior stops holding: placed paragraphs stay the body s with stories laid out. |
| `layout::story_tests::table_rows_under_a_contour_are_reported` | The expected behavior stops holding: table rows under a contour are reported. |
| `layout::story_tests::testing_lines_against_a_contour_is_charged_its_points` | The expected behavior stops holding: testing lines against a contour is charged its points. |
| `layout::story_tests::the_body_s_first_line_steps_by_its_single_height` | The expected behavior stops holding: the body s first line steps by its single height. |
| `layout::story_tests::widow_control_keeps_a_row_beside_a_picture_whole` | The expected behavior stops holding: widow control keeps a row beside a picture whole. |
| `layout::story_tests::with_no_header_or_footer_the_body_reaches_the_margins` | The expected behavior stops holding: with no header or footer the body reaches the margins. |
| `layout::story_tests::without_html_spacing_a_header_takes_its_written_space_before` | The expected behavior stops holding: without html spacing a header takes its written space before. |
| `layout::story_tests::without_html_spacing_a_page_break_before_keeps_its_whole_space_before` | The expected behavior stops holding: without html spacing a page break before keeps its whole space before. |
| `layout::story_tests::without_html_spacing_space_after_and_before_add_up` | The expected behavior stops holding: without html spacing space after and before add up. |
| `layout::symbols::tests::a_pdf_s_text_maps_only_symbol_fonts` | The expected behavior stops holding: a pdf s text maps only symbol fonts. |
| `layout::symbols::tests::symbol_fonts_stand_for_their_unicode_characters` | The expected behavior stops holding: symbol fonts stand for their unicode characters. |
| `layout::symbols::tests::word_s_pdf_carries_a_symbol_code_as_its_low_byte` | The expected behavior stops holding: word s pdf carries a symbol code as its low byte. |
| `layout::tests::bookmarks_are_keyed_by_story_and_node` | The expected behavior stops holding: bookmarks are keyed by story and node. |
| `layout::variation::tests::an_axis_whose_range_misses_its_default_is_dropped` | The expected behavior stops holding: an axis whose range misses its default is dropped. |
| `layout::variation::tests::italic_takes_the_ital_axis_else_slnt` | The expected behavior stops holding: italic takes the ital axis else slnt. |
| `layout::variation::tests::named_instances_must_fit_the_table` | The expected behavior stops holding: named instances must fit the table. |
| `layout::variation::tests::the_optical_size_stays_at_its_default_and_the_weight_follows_the_style` | The expected behavior stops holding: the optical size stays at its default and the weight follows the style. |
| `layout::variation::tests::the_weight_is_clamped_to_the_axis` | The expected behavior stops holding: the weight is clamped to the axis. |
| `layout::variation::tests::word_names_a_variable_font_by_its_default_optical_size` | The expected behavior stops holding: word names a variable font by its default optical size. |
| `markdown::ast::tests::a_parsed_block_is_56_bytes` | The expected behavior stops holding: a parsed block is 56 bytes. |
| `markdown::ast::tests::a_quote_chain_is_one_block_with_its_levels` | The expected behavior stops holding: a quote chain is one block with its levels. |
| `markdown::ast::tests::footnotes_and_front_matter_are_collected` | The expected behavior stops holding: footnotes and front matter are collected. |
| `markdown::ast::tests::inline_html_spans_nest` | The expected behavior stops holding: inline html spans nest. |
| `markdown::ast::tests::intraword_sub_and_superscripts` | The expected behavior stops holding: intraword sub and superscripts. |
| `markdown::ast::tests::page_breaks_and_toc_markers` | The expected behavior stops holding: page breaks and toc markers. |
| `markdown::ast::tests::pulldown_cmark_puts_a_padding_cell_after_its_row_s_line_end` | The expected behavior stops holding: pulldown cmark puts a padding cell after its row s line end. |
| `markdown::ast::tests::table_head_and_rows` | The expected behavior stops holding: table head and rows. |
| `markdown::ast::tests::table_rows_keep_only_the_cells_written` | The expected behavior stops holding: table rows keep only the cells written. |
| `markdown::ast::tests::task_markers_attach_to_their_item` | The expected behavior stops holding: task markers attach to their item. |
| `markdown::ast::tests::tight_and_loose_lists` | The expected behavior stops holding: tight and loose lists. |
| `markdown::frontmatter::tests::folded_scalars_and_toml` | The expected behavior stops holding: folded scalars and toml. |
| `markdown::frontmatter::tests::indentation_is_ascii_spaces_only` | The expected behavior stops holding: indentation is ascii spaces only. |
| `markdown::frontmatter::tests::toml_comments_and_escapes_keep_their_strings` | The expected behavior stops holding: toml comments and escapes keep their strings. |
| `markdown::frontmatter::tests::toml_keys_after_a_table_header_are_not_top_level` | The expected behavior stops holding: toml keys after a table header are not top level. |
| `markdown::frontmatter::tests::yaml_subset` | Supported front matter YAML parses incorrectly. |
| `markdown::html::tests::a_closed_empty_paragraph_keeps_its_page_break` | The expected behavior stops holding: a closed empty paragraph keeps its page break. |
| `markdown::html::tests::a_quoted_greater_than_stays_in_its_attribute` | The expected behavior stops holding: a quoted greater than stays in its attribute. |
| `markdown::html::tests::alignment_images_and_page_breaks` | The expected behavior stops holding: alignment images and page breaks. |
| `markdown::html::tests::colours_fonts_and_highlights` | The expected behavior stops holding: colours fonts and highlights. |
| `markdown::html::tests::empty_paragraphs_and_unknown_tags` | The expected behavior stops holding: empty paragraphs and unknown tags. |
| `markdown::html::tests::implied_end_tags_close_the_element_they_imply` | The expected behavior stops holding: implied end tags close the element they imply. |
| `markdown::html::tests::inline_markup_entities_and_implied_ends` | The expected behavior stops holding: inline markup entities and implied ends. |
| `markdown::html::tests::spans_and_editor_column_widths` | The expected behavior stops holding: spans and editor column widths. |
| `markdown::html::tests::tables_with_lists_in_cells` | The expected behavior stops holding: tables with lists in cells. |
| `markdown::html::tests::the_last_background_wins` | The expected behavior stops holding: the last background wins. |
| `markdown::math::tests::delimiters_environments_and_unknowns` | The expected behavior stops holding: delimiters environments and unknowns. |
| `markdown::math::tests::large_operators_take_limits_and_a_body` | The expected behavior stops holding: large operators take limits and a body. |
| `markdown::math::tests::scripts_fractions_and_roots` | The expected behavior stops holding: scripts fractions and roots. |
| `markdown::math::tests::symbols_functions_and_text` | The expected behavior stops holding: symbols functions and text. |
| `markdown::render::tests::bookmark_names_are_word_legal_and_unique` | The expected behavior stops holding: bookmark names are word legal and unique. |
| `markdown::render::tests::contents_numbers_are_left_to_word_past_the_layout_work_bound` | The expected behavior stops holding: contents numbers are left to word past the layout work bound. |
| `markdown::render::tests::decoding_helpers` | Markdown entity or escape decoding changes text incorrectly. |
| `markdown::render::tests::every_warning_code_has_a_redacted_message` | The expected behavior stops holding: every warning code has a redacted message. |
| `markdown::render::tests::slugs_follow_github` | Heading slugs diverge from GitHub slug rules. |
| `markdown::render::tests::the_output_section_shows_page_one_then_the_body_pages` | The expected behavior stops holding: the output section shows page one then the body pages. |
| `markdown::tiptap::tests::highlight_precedence_ignores_mark_order` | The expected behavior stops holding: highlight precedence ignores mark order. |
| `markdown::tiptap::tests::marks_nest_like_html_spans` | The expected behavior stops holding: marks nest like html spans. |
| `markdown::tiptap::tests::nesting_counts_brackets_outside_strings` | The expected behavior stops holding: nesting counts brackets outside strings. |
| `markdown::tiptap::tests::structure_is_checked` | Malformed TipTap document structure is accepted. |
| `normalize::tests::expansion_maps_back_to_one_source_char` | The expected behavior stops holding: expansion maps back to one source char. |
| `normalize::tests::normalize_text_matches_reference_rules` | The expected behavior stops holding: normalize text matches reference rules. |
| `oxml::tests::style_and_run_construction_follow_schema_order` | The expected behavior stops holding: style and run construction follow schema order. |
| `oxml::tests::twips_rounding_matches_python` | The expected behavior stops holding: twips rounding matches python. |
| `package::content_types::tests::lookup_is_case_insensitive` | The expected behavior stops holding: lookup is case insensitive. |
| `package::content_types::tests::splitext_semantics` | Package part extensions split incorrectly. |
| `package::content_types::tests::validates_declarations` | Invalid package content type declarations are accepted. |
| `package::names::tests::accepts_ordinary_and_escaped_names` | The expected behavior stops holding: accepts ordinary and escaped names. |
| `package::names::tests::drive_letter_is_a_python_letter` | The expected behavior stops holding: drive letter is a python letter. |
| `package::names::tests::refuses_noncanonical_names` | The expected behavior stops holding: refuses noncanonical names. |
| `package::rels::tests::duplicate_ids_and_modes_refuse` | The expected behavior stops holding: duplicate ids and modes refuse. |
| `package::rels::tests::rels_member_names` | Relationship part names are computed incorrectly. |
| `package::rels::tests::strict_and_transitional_types_match` | The expected behavior stops holding: strict and transitional types match. |
| `package::rels::tests::target_resolution_matches_posixpath` | The expected behavior stops holding: target resolution matches posixpath. |
| `package::units_tests::a_committed_tree_gives_the_replaced_trees_units_back` | The expected behavior stops holding: a committed tree gives the replaced trees units back. |
| `package::units_tests::a_copy_holding_a_parts_units_without_its_tree_reads_it` | The expected behavior stops holding: a copy holding a parts units without its tree reads it. |
| `package::units_tests::a_copy_is_charged_what_its_parts_record` | The expected behavior stops holding: a copy is charged what its parts record. |
| `package::units_tests::a_part_charged_at_open_is_not_charged_again_as_a_tree` | The expected behavior stops holding: a part charged at open is not charged again as a tree. |
| `package::units_tests::a_part_removed_and_added_again_gives_its_units_back` | The expected behavior stops holding: a part removed and added again gives its units back. |
| `package::units_tests::a_read_while_another_admits_the_part_succeeds` | The expected behavior stops holding: a read while another admits the part succeeds. |
| `package::units_tests::a_relationships_read_while_another_admits_them_succeeds` | The expected behavior stops holding: a relationships read while another admits them succeeds. |
| `package::units_tests::diagnosis_reports_relationships_past_the_limits` | The expected behavior stops holding: diagnosis reports relationships past the limits. |
| `package::units_tests::first_reads_on_threads_stay_within_the_total` | The expected behavior stops holding: first reads on threads stay within the total. |
| `package::units_tests::long_names_are_charged_as_text` | The expected behavior stops holding: long names are charged as text. |
| `package::units_tests::reachability_is_not_computed_from_unreadable_relationships` | The expected behavior stops holding: reachability is not computed from unreadable relationships. |
| `package::units_tests::relationships_and_content_types_are_charged_once` | The expected behavior stops holding: relationships and content types are charged once. |
| `package::units_tests::staged_relationships_past_the_limits_are_refused_before_the_commit` | The expected behavior stops holding: staged relationships past the limits are refused before the commit. |
| `package::units_tests::two_first_reads_of_one_part_on_threads_both_succeed` | The expected behavior stops holding: two first reads of one part on threads both succeed. |
| `pdf::boxes::tests::a_line_keeps_its_inner_edge_and_a_double_one_its_gap` | The expected behavior stops holding: a line keeps its inner edge and a double one its gap. |
| `pdf::boxes::tests::broken_lines_have_words_dashes` | The expected behavior stops holding: broken lines have words dashes. |
| `pdf::boxes::tests::lines_are_drawn_in_whole_device_units_as_word_draws_them` | The expected behavior stops holding: lines are drawn in whole device units as word draws them. |
| `pdf::chain::tests::marks_run_from_the_number_continuous_numbering_carries` | The expected behavior stops holding: marks run from the number continuous numbering carries. |
| `pdf::decorate::tests::a_large_wave_is_not_cut_by_its_band` | The expected behavior stops holding: a large wave is not cut by its band. |
| `pdf::decorate::tests::a_wave_is_written_only_across_the_page` | The expected behavior stops holding: a wave is written only across the page. |
| `pdf::decorate::tests::a_wave_stops_at_the_content_cap` | The expected behavior stops holding: a wave stops at the content cap. |
| `pdf::decorate::tests::auto_turns_white_below_word_s_luma` | The expected behavior stops holding: auto turns white below word s luma. |
| `pdf::decorate::tests::underline_shapes_follow_word_in_two_faces` | The expected behavior stops holding: underline shapes follow word in two faces. |
| `pdf::font::face::tests::a_ros_operator_makes_a_cff_font_cid_keyed` | The expected behavior stops holding: a ros operator makes a cff font cid keyed. |
| `pdf::font::face::tests::a_slant_sets_the_italic_angle` | The expected behavior stops holding: a slant sets the italic angle. |
| `pdf::font::face::tests::instances_are_named_as_adobe_tn_5902_names_them` | The expected behavior stops holding: instances are named as adobe tn 5902 names them. |
| `pdf::font::face::tests::the_weight_axis_sets_the_descriptor_weight` | The expected behavior stops holding: the weight axis sets the descriptor weight. |
| `pdf::font::program::tests::a_table_directory_its_header_cannot_count_is_refused` | The expected behavior stops holding: a table directory its header cannot count is refused. |
| `pdf::font::program::tests::checksums_pad_the_last_word_with_zeros` | The expected behavior stops holding: checksums pad the last word with zeros. |
| `pdf::font::shapes::tests::a_bold_fallback_symbol_is_filled_again_around_its_place_widening_by_word_s_extra_advance` | The expected behavior stops holding: a bold fallback symbol is filled again around its place widening by word s extra advance. |
| `pdf::font::shapes::tests::a_fallback_symbol_keeps_ms_gothic_s_place_at_its_advance_and_is_centred_at_another` | The expected behavior stops holding: a fallback symbol keeps ms gothic s place at its advance and is centred at another. |
| `pdf::font::shapes::tests::every_fallback_symbol_is_inked_within_its_advance_and_ms_gothic_s_line` | The expected behavior stops holding: every fallback symbol is inked within its advance and ms gothic s line. |
| `pdf::font::shapes::tests::glyphs_only_fill_so_they_take_their_text_s_colour` | The expected behavior stops holding: glyphs only fill so they take their text s colour. |
| `pdf::font::tests::a_program_that_cannot_be_read_gives_a_named_font_estimated_metrics` | The expected behavior stops holding: a program that cannot be read gives a named font estimated metrics. |
| `pdf::font::tests::only_the_first_allocation_of_a_file_is_held` | The expected behavior stops holding: only the first allocation of a file is held. |
| `pdf::font::to_unicode::tests::a_target_stops_at_512_bytes_on_a_whole_character` | The expected behavior stops holding: a target stops at 512 bytes on a whole character. |
| `pdf::font::to_unicode::tests::blocks_hold_at_most_100_entries` | The expected behavior stops holding: blocks hold at most 100 entries. |
| `pdf::font::to_unicode::tests::one_byte_codes_have_a_one_byte_codespace` | The expected behavior stops holding: one byte codes have a one byte codespace. |
| `pdf::font::to_unicode::tests::surrogate_pairs_and_clusters` | The expected behavior stops holding: surrogate pairs and clusters. |
| `pdf::font::unembedded::tests::win_ansi_codes_round_trip` | The expected behavior stops holding: win ansi codes round trip. |
| `pdf::image::jpeg::tests::a_hostile_jpeg_over_the_budget_is_refused_as_malformed` | The expected behavior stops holding: a hostile jpeg over the budget is refused as malformed. |
| `pdf::image::jpeg::tests::a_jpeg_over_the_budget_is_reduced_and_encoded_again` | The expected behavior stops holding: a jpeg over the budget is reduced and encoded again. |
| `pdf::image::jpeg::tests::baseline_jpegs_decode_as_a_reference_decoder_does` | The expected behavior stops holding: baseline jpegs decode as a reference decoder does. |
| `pdf::image::jpeg::tests::encoded_samples_decode_close_to_themselves` | The expected behavior stops holding: encoded samples decode close to themselves. |
| `pdf::image::jpeg::tests::ycck_decodes_to_its_stored_cmyk` | The expected behavior stops holding: ycck decodes to its stored cmyk. |
| `pdf::image::reduce::tests::a_reduced_canvas_holds_its_output_and_a_few_rows_whatever_its_shape` | The expected behavior stops holding: a reduced canvas holds its output and a few rows whatever its shape. |
| `pdf::image::reduce::tests::each_output_pixel_averages_the_area_it_covers` | The expected behavior stops holding: each output pixel averages the area it covers. |
| `pdf::image::reduce::tests::shares_cover_every_output_pixel_once` | The expected behavior stops holding: shares cover every output pixel once. |
| `pdf::image::reduce::tests::transparent_pixels_lend_no_colour` | The expected behavior stops holding: transparent pixels lend no colour. |
| `pdf::image::tests::a_failed_part_is_read_once_and_its_pixels_count` | The expected behavior stops holding: a failed part is read once and its pixels count. |
| `pdf::image::tests::a_picture_over_the_budget_is_shrunk_at_its_shape` | The expected behavior stops holding: a picture over the budget is shrunk at its shape. |
| `pdf::image::tests::budgets_are_checked_with_the_document_total` | The expected behavior stops holding: budgets are checked with the document total. |
| `pdf::image::tests::out_of_memory_names_what_was_being_reserved` | The expected behavior stops holding: out of memory names what was being reserved. |
| `pdf::image::tests::the_format_comes_from_the_bytes` | The expected behavior stops holding: the format comes from the bytes. |
| `pdf::meta::tests::dates_are_utc_pdf_dates` | The expected behavior stops holding: dates are utc pdf dates. |
| `pdf::nav::tests::parts_of_one_model_link_share_its_target` | The expected behavior stops holding: parts of one model link share its target. |
| `pdf::preflight::tests::links_to_one_bookmark_relationship_share_its_target` | The expected behavior stops holding: links to one bookmark relationship share its target. |
| `pdf::preflight::tests::note_references_are_matched_without_comparing_every_pair` | The expected behavior stops holding: note references are matched without comparing every pair. |
| `pdf::table::tests::a_grid_line_of_very_many_strokes_joins_into_one_run` | The expected behavior stops holding: a grid line of very many strokes joins into one run. |
| `pdf::table::tests::a_line_at_minus_zero_is_the_line_at_zero` | The expected behavior stops holding: a line at minus zero is the line at zero. |
| `pdf::table::tests::a_long_stroke_shows_again_where_a_stronger_one_over_it_ends` | The expected behavior stops holding: a long stroke shows again where a stronger one over it ends. |
| `pdf::table::tests::a_tables_bottom_and_the_next_tables_top_on_one_line_are_both_drawn` | The expected behavior stops holding: a tables bottom and the next tables top on one line are both drawn. |
| `pdf::table::tests::strokes_apart_stay_apart` | The expected behavior stops holding: strokes apart stay apart. |
| `pdf::table::tests::touching_strokes_join_and_a_row_s_bottom_meets_the_next_row_s_top_once` | The expected behavior stops holding: touching strokes join and a row s bottom meets the next row s top once. |
| `pdf::table::tests::where_strokes_overlap_the_stronger_border_is_drawn` | The expected behavior stops holding: where strokes overlap the stronger border is drawn. |
| `pdf::tests::navigation_adds_only_what_the_preflight_counted_fewer_of` | The expected behavior stops holding: navigation adds only what the preflight counted fewer of. |
| `pdf::writer::tests::a_failed_write_leaves_the_writer_usable` | The expected behavior stops holding: a failed write leaves the writer usable. |
| `pdf::writer::tests::a_stream_written_in_pieces_equals_one_written_whole` | The expected behavior stops holding: a stream written in pieces equals one written whole. |
| `pdf::writer::tests::an_open_stream_is_held_to_the_limit_when_it_finishes` | The expected behavior stops holding: an open stream is held to the limit when it finishes. |
| `pdf::writer::tests::arrays_are_written_as_objects` | The expected behavior stops holding: arrays are written as objects. |
| `pdf::writer::tests::content_stream_tokens` | PDF name, number, or hex content tokens are malformed. |
| `pdf::writer::tests::dict_keys_are_unique` | The expected behavior stops holding: dict keys are unique. |
| `pdf::writer::tests::names_escape_delimiters_space_and_hash` | The expected behavior stops holding: names escape delimiters space and hash. |
| `pdf::writer::tests::numbers_are_fixed_with_three_decimals_at_most` | The expected behavior stops holding: numbers are fixed with three decimals at most. |
| `pdf::writer::tests::raw_streams_keep_their_bytes` | The expected behavior stops holding: raw streams keep their bytes. |
| `pdf::writer::tests::scalars_and_conversions` | PDF boolean, integer, or null array items serialize incorrectly. |
| `pdf::writer::tests::streams_record_the_compressed_length` | The expected behavior stops holding: streams record the compressed length. |
| `pdf::writer::tests::streams_stay_open_while_other_objects_are_written` | The expected behavior stops holding: streams stay open while other objects are written. |
| `pdf::writer::tests::strings_are_literal_only_where_pdfdoc_is_ascii` | The expected behavior stops holding: strings are literal only where pdfdoc is ascii. |
| `pdf::writer::tests::unwritten_and_twice_written_objects_are_internal_errors` | The expected behavior stops holding: unwritten and twice written objects are internal errors. |
| `replace::tests::affix_decompositions_match_reference` | The expected behavior stops holding: affix decompositions match reference. |
| `revision::tests::isoformat_round_trips_python_forms` | The expected behavior stops holding: isoformat round trips python forms. |
| `revision::tests::python_reprs` | Revision string forms diverge from upstream Python. |
| `sections::tests::orientation_tokens_round_trip` | The expected behavior stops holding: orientation tokens round trip. |
| `styles::tests::babel_fish_round_trips_aliases` | The expected behavior stops holding: babel fish round trips aliases. |
| `styles::tests::python_int_accepts_whitespace_sign_and_underscores` | The expected behavior stops holding: python int accepts whitespace sign and underscores. |
| `styles::tests::style_ids_follow_python_docx` | The expected behavior stops holding: style ids follow python docx. |
| `txn::tests::a_kept_image_walk_matches_a_fresh_walk_after_any_edit` | The expected behavior stops holding: a kept image walk matches a fresh walk after any edit. |
| `txn::tests::failed_commit_leaves_package_unchanged` | The expected behavior stops holding: failed commit leaves package unchanged. |
| `txn::tests::partname_idx_follows_packuri` | The expected behavior stops holding: partname idx follows packuri. |
| `txn::tests::relate_to_after_removing_the_relationships_part_starts_again` | The expected behavior stops holding: relate to after removing the relationships part starts again. |
| `txn::tests::relate_to_refuses_an_empty_target` | The expected behavior stops holding: relate to refuses an empty target. |
| `txn::tests::relate_to_reuses_matches_and_fills_ids_freed_by_an_edit` | The expected behavior stops holding: relate to reuses matches and fills ids freed by an edit. |
| `unicode::tests::casefold_matches_python_expansions` | The expected behavior stops holding: casefold matches python expansions. |
| `unicode::tests::python_alpha_and_alnum_predicates` | The expected behavior stops holding: python alpha and alnum predicates. |
| `unicode::tests::python_decimal_digits` | Unicode decimal digit recognition diverges from Python. |
| `unicode::tests::python_space_predicate` | Unicode whitespace recognition diverges from Python. |
| `unicode::tests::scalar_index_maps_emoji_and_combining` | The expected behavior stops holding: scalar index maps emoji and combining. |
| `xml::chars::tests::char_rules` | XML character validation accepts invalid or rejects valid characters. |
| `xml::chars::tests::ncname_rules` | XML NCName validation accepts invalid or rejects valid names. |
| `xml::decode::tests::detects_utf16_with_and_without_bom` | The expected behavior stops holding: detects utf16 with and without bom. |
| `xml::decode::tests::legacy_single_byte_encodings` | The expected behavior stops holding: legacy single byte encodings. |
| `a_bundled_helvetica_script_leaves_word_s_line_gap_out_of_its_room` | The expected behavior stops holding: a bundled helvetica script leaves word s line gap out of its room. |
| `a_position_shifts_and_a_script_shrinks_in_every_font` | The expected behavior stops holding: a position shifts and a script shrinks in every font. |
| `a_script_is_the_font_s_os2_size_to_the_nearest_half_point` | The expected behavior stops holding: a script is the font s os2 size to the nearest half point. |
| `arial_s_script_table_follows_the_family_the_document_asks_for` | The expected behavior stops holding: arial s script table follows the family the document asks for. |
| `caps_spacing_scale_and_shading_are_kept` | The expected behavior stops holding: caps spacing scale and shading are kept. |
| `colours_resolve_through_the_theme_with_tint_and_shade` | The expected behavior stops holding: colours resolve through the theme with tint and shade. |
| `every_highlight_name_has_word_s_colour` | The expected behavior stops holding: every highlight name has word s colour. |
| `every_underline_value_is_read_with_its_colour` | The expected behavior stops holding: every underline value is read with its colour. |
| `hyperlinks_and_hyperlink_fields_name_their_targets` | The expected behavior stops holding: hyperlinks and hyperlink fields name their targets. |
| `super_and_subscript_are_word_s_script_size_and_shifted` | The expected behavior stops holding: super and subscript are word s script size and shifted. |
| `super_and_subscript_shift_within_half_a_point_of_word_s` | The expected behavior stops holding: super and subscript shift within half a point of word s. |
| `the_theme_has_three_entries_in_each_format_list` | The expected behavior stops holding: the theme has three entries in each format list. |
| `toggles_xor_through_styles_and_direct_formatting_is_absolute` | The expected behavior stops holding: toggles xor through styles and direct formatting is absolute. |
| `creates_missing_parent_directories` | The expected behavior stops holding: creates missing parent directories. |
| `failed_validation_never_touches_disk` | The expected behavior stops holding: failed validation never touches disk. |
| `injected_failures_preserve_existing_output_and_clean_up` | The expected behavior stops holding: injected failures preserve existing output and clean up. |
| `permissions_and_symlinks_are_preserved` | The expected behavior stops holding: permissions and symlinks are preserved. |
| `same_path_save_reads_before_writing` | The expected behavior stops holding: same path save reads before writing. |
| `add_paragraph_with_text_and_style` | The expected behavior stops holding: add paragraph with text and style. |
| `add_section_copies_sentinel_without_attributes` | The expected behavior stops holding: add section copies sentinel without attributes. |
| `handles_are_local_and_fresh` | The expected behavior stops holding: handles are local and fresh. |
| `headings_page_breaks_and_level_validation` | The expected behavior stops holding: headings page breaks and level validation. |
| `paragraph_editing_and_format` | The expected behavior stops holding: paragraph editing and format. |
| `pictures_dedupe_by_sha1_and_allocate_ids` | The expected behavior stops holding: pictures dedupe by sha1 and allocate ids. |
| `runs_text_breaks_and_fonts` | The expected behavior stops holding: runs text breaks and fonts. |
| `style_errors_change_nothing` | The expected behavior stops holding: style errors change nothing. |
| `styles_part_is_created_on_demand` | The expected behavior stops holding: styles part is created on demand. |
| `tables_cells_rows_and_columns` | The expected behavior stops holding: tables cells rows and columns. |
| `clearing_the_body_keeps_section_properties` | The expected behavior stops holding: clearing the body keeps section properties. |
| `comment_ranges_wrap_runs_in_order` | The expected behavior stops holding: comment ranges wrap runs in order. |
| `fonts_read_theme_colors_and_validate_first` | The expected behavior stops holding: fonts read theme colors and validate first. |
| `hanging_indents_and_flags_read_back` | The expected behavior stops holding: hanging indents and flags read back. |
| `hyperlink_address_retargets_and_clears_the_fragment` | The expected behavior stops holding: hyperlink address retargets and clears the fragment. |
| `images_from_a_path_keep_the_file_name` | The expected behavior stops holding: images from a path keep the file name. |
| `inline_shapes_resize_extent_and_transform` | The expected behavior stops holding: inline shapes resize extent and transform. |
| `inner_content_hyperlinks_and_page_break_fragments` | The expected behavior stops holding: inner content hyperlinks and page break fragments. |
| `line_spacing_rules_follow_upstream` | The expected behavior stops holding: line spacing rules follow upstream. |
| `merging_cells_spans_and_moves_content` | The expected behavior stops holding: merging cells spans and moves content. |
| `nested_tables_and_cell_paragraphs` | The expected behavior stops holding: nested tables and cell paragraphs. |
| `pictures_from_a_path_use_the_file_name` | The expected behavior stops holding: pictures from a path use the file name. |
| `style_objects_resolve_with_defaults` | The expected behavior stops holding: style objects resolve with defaults. |
| `tab_stops_stay_in_position_order` | The expected behavior stops holding: tab stops stay in position order. |
| `table_row_column_and_cell_properties` | The expected behavior stops holding: table row column and cell properties. |
| `value_types_follow_python_docx_shared` | The expected behavior stops holding: value types follow python docx shared. |
| `inserts_a_section_after_a_string_anchor_within_the_part_budget` | The expected behavior stops holding: inserts a section after a string anchor within the part budget. |
| `inserts_paragraphs_lists_and_tables` | The expected behavior stops holding: inserts paragraphs lists and tables. |
| `live_blocks_follow_their_element_across_index_shifts` | The expected behavior stops holding: live blocks follow their element across index shifts. |
| `refuses_cross_paragraph_targets_before_protection_atomically` | The expected behavior stops holding: refuses cross paragraph targets before protection atomically. |
| `refuses_foreign_historical_and_table_targets` | The expected behavior stops holding: refuses foreign historical and table targets. |
| `requires_an_author_when_tracked_and_validates_styles_first` | The expected behavior stops holding: requires an author when tracked and validates styles first. |
| `stale_spans_refuse_before_protection` | The expected behavior stops holding: stale spans refuse before protection. |
| `tables_are_padded_where_word_would_fuse_them` | The expected behavior stops holding: tables are padded where word would fuse them. |
| `tracked_delete_keeps_each_runs_formatting_inside_the_deletion` | The expected behavior stops holding: tracked delete keeps each runs formatting inside the deletion. |
| `tracked_delete_refusals_leave_documents_unchanged` | The expected behavior stops holding: tracked delete refusals leave documents unchanged. |
| `tracked_delete_selects_ranges_among_siblings` | The expected behavior stops holding: tracked delete selects ranges among siblings. |
| `tracked_replace_deletes_and_inserts_within_budget` | The expected behavior stops holding: tracked replace deletes and inserts within budget. |
| `tracked_rich_blocks_refuse_tables_and_validate_shapes` | The expected behavior stops holding: tracked rich blocks refuse tables and validate shapes. |
| `tracked_sections_stamp_runs_and_marks_with_deterministic_identity` | The expected behavior stops holding: tracked sections stamp runs and marks with deterministic identity. |
| `creates_a_bookmark_on_an_exact_span` | The expected behavior stops holding: creates a bookmark on an exact span. |
| `creation_refusals_are_atomic` | The expected behavior stops holding: creation refusals are atomic. |
| `current_view_text_and_rich_run_content` | The expected behavior stops holding: current view text and rich run content. |
| `deletes_markers_and_keeps_text` | The expected behavior stops holding: deletes markers and keeps text. |
| `deletion_honors_references_and_marker_hygiene` | The expected behavior stops holding: deletion honors references and marker hygiene. |
| `header_bookmarks_share_the_global_id_space` | The expected behavior stops holding: header bookmarks share the global id space. |
| `ids_are_unique_and_names_case_insensitive` | The expected behavior stops holding: ids are unique and names case insensitive. |
| `lists_bookmarks_with_their_wrapped_text` | The expected behavior stops holding: lists bookmarks with their wrapped text. |
| `comment_ids_past_the_signed_32_bit_range_reuse_the_lowest_gap` | The expected behavior stops holding: comment ids past the signed 32 bit range reuse the lowest gap. |
| `comment_refusals_change_nothing` | The expected behavior stops holding: comment refusals change nothing. |
| `deleting_a_parent_removes_the_thread_and_handles_go_stale` | The expected behavior stops holding: deleting a parent removes the thread and handles go stale. |
| `fixture_comment_properties` | Comment metadata from the fixture is read incorrectly. |
| `foreign_comment_handles_are_boundary_violations` | The expected behavior stops holding: foreign comment handles are boundary violations. |
| `historical_view_spans_cannot_anchor_comments` | The expected behavior stops holding: historical view spans cannot anchor comments. |
| `inspection_never_creates_a_comments_part` | The expected behavior stops holding: inspection never creates a comments part. |
| `multiple_comment_relationships_refuse_resolution_atomically` | The expected behavior stops holding: multiple comment relationships refuse resolution atomically. |
| `para_ids_refuse_to_reach_0x80000000` | The expected behavior stops holding: para ids refuse to reach 0x80000000. |
| `protection_gates_comment_mutators_but_not_reads` | The expected behavior stops holding: protection gates comment mutators but not reads. |
| `replies_get_their_own_anchor_triple_and_thread_link` | The expected behavior stops holding: replies get their own anchor triple and thread link. |
| `span_comment_creates_parts_and_identity` | The expected behavior stops holding: span comment creates parts and identity. |
| `span_comment_isolates_edge_runs` | The expected behavior stops holding: span comment isolates edge runs. |
| `a_permitted_restriction_redlines_without_acknowledging_for_the_caller` | The expected behavior stops holding: a permitted restriction redlines without acknowledging for the caller. |
| `a_protected_original_refuses_unless_the_caller_acknowledges` | The expected behavior stops holding: a protected original refuses unless the caller acknowledges. |
| `author_is_validated_before_anything_is_written` | The expected behavior stops holding: author is validated before anything is written. |
| `identical_inputs_leave_the_original_untouched` | The expected behavior stops holding: identical inputs leave the original untouched. |
| `a_source_without_styles_is_read_but_never_modified` | The expected behavior stops holding: a source without styles is read but never modified. |
| `appends_ten_thousand_separate_lists_in_linear_time` | The expected behavior stops holding: appends ten thousand separate lists in linear time. |
| `appends_with_a_page_break_and_optionally_the_source_letterhead` | The expected behavior stops holding: appends with a page break and optionally the source letterhead. |
| `arms_fields_and_reallocates_control_ids` | The expected behavior stops holding: arms fields and reallocates control ids. |
| `controls_endpoint_inclusion_and_ignores_count_with_an_end_anchor` | The expected behavior stops holding: controls endpoint inclusion and ignores count with an end anchor. |
| `copies_a_styled_range_adopting_the_house_look` | The expected behavior stops holding: copies a styled range adopting the house look. |
| `copies_images_as_new_deduplicated_parts` | The expected behavior stops holding: copies images as new deduplicated parts. |
| `destination_handles_stay_fresh_and_foreign_handles_refuse` | The expected behavior stops holding: destination handles stay fresh and foreign handles refuse. |
| `imported_lists_keep_the_order_when_the_cleanup_marker_precedes_the_nums` | The expected behavior stops holding: imported lists keep the order when the cleanup marker precedes the nums. |
| `imports_and_renames_styles` | The expected behavior stops holding: imports and renames styles. |
| `letterhead_refusal_after_the_body_compose_is_atomic` | The expected behavior stops holding: letterhead refusal after the body compose is atomic. |
| `modes_parse_upstream_tokens` | The expected behavior stops holding: modes parse upstream tokens. |
| `range_refusals_leave_the_destination_unchanged` | The expected behavior stops holding: range refusals leave the destination unchanged. |
| `recreates_external_hyperlinks` | Recreated hyperlinks lose their external target. |
| `refuses_content_composition_cannot_carry_atomically` | The expected behavior stops holding: refuses content composition cannot carry atomically. |
| `remaps_numbering_to_fresh_restarted_definitions` | The expected behavior stops holding: remaps numbering to fresh restarted definitions. |
| `renames_colliding_bookmarks_and_remaps_refs` | The expected behavior stops holding: renames colliding bookmarks and remaps refs. |
| `a_display_string_drops_a_stale_full_date` | The expected behavior stops holding: a display string drops a stale full date. |
| `checkbox_without_checked_state_gains_one_first` | The expected behavior stops holding: checkbox without checked state gains one first. |
| `checkboxes_flip_state_and_declared_glyph` | The expected behavior stops holding: checkboxes flip state and declared glyph. |
| `data_bound_controls_write_the_custom_xml_store` | The expected behavior stops holding: data bound controls write the custom xml store. |
| `dates_format_in_utc_and_stamp_full_date` | The expected behavior stops holding: dates format in utc and stamp full date. |
| `empty_controls_get_content_matching_their_level` | The expected behavior stops holding: empty controls get content matching their level. |
| `every_refusal_leaves_the_package_unchanged` | The expected behavior stops holding: every refusal leaves the package unchanged. |
| `handles_belong_to_their_document_and_survive_commits` | The expected behavior stops holding: handles belong to their document and survive commits. |
| `lists_the_placeholder_fixture_like_upstream` | The expected behavior stops holding: lists the placeholder fixture like upstream. |
| `protection_gates_form_fields_per_mode` | The expected behavior stops holding: protection gates form fields per mode. |
| `selection_refusals` | Invalid content-control selections are accepted or mutate the document. |
| `text_values_clear_placeholder_state_and_survive_reopen` | The expected behavior stops holding: text values clear placeholder state and survive reopen. |
| `unusable_bindings_refuse_without_touching_anything` | The expected behavior stops holding: unusable bindings refuse without touching anything. |
| `a_243_000_character_document_converts_under_serverless` | The expected behavior stops holding: a 243 000 character document converts under serverless. |
| `a_chain_of_quotes_indents_its_text_by_the_chain_s_depth` | The expected behavior stops holding: a chain of quotes indents its text by the chain s depth. |
| `a_paragraph_of_more_runs_than_the_room_is_refused_before_it_is_written` | The expected behavior stops holding: a paragraph of more runs than the room is refused before it is written. |
| `a_saved_archive_over_max_archive_bytes_is_refused_as_a_reopen_refuses_it` | The expected behavior stops holding: a saved archive over max archive bytes is refused as a reopen refuses it. |
| `a_source_is_refused_one_byte_past_its_profiles_cap` | The expected behavior stops holding: a source is refused one byte past its profiles cap. |
| `an_output_over_its_profile_is_refused_as_a_reopen_refuses_it` | The expected behavior stops holding: an output over its profile is refused as a reopen refuses it. |
| `deep_quote_chains_in_html_and_editor_json_convert_at_the_serverless_cap` | The expected behavior stops holding: deep quote chains in html and editor json convert at the serverless cap. |
| `deep_quotes_and_lists_at_the_serverless_cap_are_refused_while_built` | The expected behavior stops holding: deep quotes and lists at the serverless cap are refused while built. |
| `parts_made_from_templates_are_charged_the_nodes_they_keep` | The expected behavior stops holding: parts made from templates are charged the nodes they keep. |
| `parts_the_reference_drops_are_not_charged_as_entries` | The expected behavior stops holding: parts the reference drops are not charged as entries. |
| `production_sized_editor_sources_convert_under_both_profiles` | The expected behavior stops holding: production sized editor sources convert under both profiles. |
| `text_of_one_format_is_written_as_one_run_across_inlines` | The expected behavior stops holding: text of one format is written as one run across inlines. |
| `text_that_merges_into_one_run_is_counted_as_one_against_the_room` | The expected behavior stops holding: text that merges into one run is counted as one against the room. |
| `the_deepest_nesting_converts_under_each_profile_on_a_bounded_stack` | The expected behavior stops holding: the deepest nesting converts under each profile on a bounded stack. |
| `trusted_has_no_source_cap` | The expected behavior stops holding: trusted has no source cap. |
| `assigns_new_values_to_every_property` | The expected behavior stops holding: assigns new values to every property. |
| `default_part_is_created_on_first_write` | The expected behavior stops holding: default part is created on first write. |
| `reads_like_the_upstream_unit_fixture` | The expected behavior stops holding: reads like the upstream unit fixture. |
| `reads_the_known_core_properties` | The expected behavior stops holding: reads the known core properties. |
| `crates/docrs/tests/coreprops.rs::refusals_change_nothing` | Invalid core property edits partially change document bytes. |
| `stale_override_for_the_missing_part_is_replaced` | The expected behavior stops holding: stale override for the missing part is replaced. |
| `string_and_date_setters_write_upstream_xml` | The expected behavior stops holding: string and date setters write upstream xml. |
| `w3cdtf_forms` | Core property dates in W3CDTF forms parse incorrectly. |
| `drawing_handles_go_stale` | The expected behavior stops holding: drawing handles go stale. |
| `linked_and_non_picture_drawings` | The expected behavior stops holding: linked and non picture drawings. |
| `refuses_without_changes` | A refused drawing edit changes package bytes. |
| `swaps_bytes_without_sharing_the_part` | The expected behavior stops holding: swaps bytes without sharing the part. |
| `authors_a_date_field_without_computing_a_date` | The expected behavior stops holding: authors a date field without computing a date. |
| `authors_cross_references_in_three_kinds` | The expected behavior stops holding: authors cross references in three kinds. |
| `authors_page_and_count_fields_in_a_header` | The expected behavior stops holding: authors page and count fields in a header. |
| `caption_seq_name_keeps_python_alnum_characters` | The expected behavior stops holding: caption seq name keeps python alnum characters. |
| `captions_set_the_style_and_a_seq_field` | The expected behavior stops holding: captions set the style and a seq field. |
| `creates_the_settings_part_when_missing` | The expected behavior stops holding: creates the settings part when missing. |
| `fieldcode_parses_and_rewrites_like_upstream` | The expected behavior stops holding: fieldcode parses and rewrites like upstream. |
| `formula_identifiers_use_python_letters` | The expected behavior stops holding: formula identifiers use python letters. |
| `inserts_a_toc_complex_field_marked_dirty` | The expected behavior stops holding: inserts a toc complex field marked dirty. |
| `refuses_field_authoring_on_protected_documents` | The expected behavior stops holding: refuses field authoring on protected documents. |
| `refuses_unknown_bookmarks_and_kinds_atomically` | The expected behavior stops holding: refuses unknown bookmarks and kinds atomically. |
| `toc_refuses_bad_levels_history_and_non_body_anchors` | The expected behavior stops holding: toc refuses bad levels history and non body anchors. |
| `declares_uncomputed_categories_unresolved` | The expected behavior stops holding: declares uncomputed categories unresolved. |
| `direct_run_formatting_and_doc_defaults` | The expected behavior stops holding: direct run formatting and doc defaults. |
| `invalid_size_is_an_argument_error` | The expected behavior stops holding: invalid size is an argument error. |
| `no_styles_part_reads_bundled_defaults` | The expected behavior stops holding: no styles part reads bundled defaults. |
| `paragraph_and_span_targets` | The expected behavior stops holding: paragraph and span targets. |
| `rejects_unsupported_and_stale_targets` | The expected behavior stops holding: rejects unsupported and stale targets. |
| `style_chain_resolution` | Formatting fails to inherit through the style chain. |
| `toggles_xor_through_style_layers` | The expected behavior stops holding: toggles xor through style layers. |
| `characterizes_each_format_like_upstream` | The expected behavior stops holding: characterizes each format like upstream. |
| `malformed_streams_report_their_failure_reason` | The expected behavior stops holding: malformed streams report their failure reason. |
| `native_and_scaled_dimensions_follow_python_arithmetic` | The expected behavior stops holding: native and scaled dimensions follow python arithmetic. |
| `signature_order_and_offsets_match_upstream` | The expected behavior stops holding: signature order and offsets match upstream. |
| `corrupt_fixtures_refuse_with_their_ground_truth` | The expected behavior stops holding: corrupt fixtures refuse with their ground truth. |
| `edit_then_revert_is_verbatim` | The expected behavior stops holding: edit then revert is verbatim. |
| `every_clean_fixture_opens_and_no_op_save_is_byte_identical` | The expected behavior stops holding: every clean fixture opens and no op save is byte identical. |
| `every_xml_part_round_trips_semantically` | The expected behavior stops holding: every xml part round trips semantically. |
| `forced_reserialization_restores_all_parts` | The expected behavior stops holding: forced reserialization restores all parts. |
| `orphan_members_survive_a_changed_save` | The expected behavior stops holding: orphan members survive a changed save. |
| `single_part_edit_respects_changed_part_budget` | The expected behavior stops holding: single part edit respects changed part budget. |
| `a_body_row_taller_than_the_page_keeps_all_its_lines` | The expected behavior stops holding: a body row taller than the page keeps all its lines. |
| `a_cell_drops_its_contextual_space_after_only_before_its_style_to_its_right` | The expected behavior stops holding: a cell drops its contextual space after only before its style to its right. |
| `a_cell_drops_its_contextual_space_before_after_its_style_in_the_cell_to_its_left` | The expected behavior stops holding: a cell drops its contextual space before after its style in the cell to its left. |
| `a_cell_paragraph_s_mark_takes_no_room_and_a_lone_one_keeps_its_spacing` | The expected behavior stops holding: a cell paragraph s mark takes no room and a lone one keeps its spacing. |
| `a_cell_s_last_line_needs_room_for_its_space_after` | The expected behavior stops holding: a cell s last line needs room for its space after. |
| `a_cell_split_over_many_pages_takes_work_by_its_lines` | The expected behavior stops holding: a cell split over many pages takes work by its lines. |
| `a_chain_of_kept_rows_breaks_before_its_first_row` | The expected behavior stops holding: a chain of kept rows breaks before its first row. |
| `a_chain_of_kept_tables_moves_once` | The expected behavior stops holding: a chain of kept tables moves once. |
| `a_continued_part_keeps_its_first_paragraph_s_space_before` | The expected behavior stops holding: a continued part keeps its first paragraph s space before. |
| `a_continued_part_of_a_set_height_row_stays_above_the_bottom_margin` | The expected behavior stops holding: a continued part of a set height row stays above the bottom margin. |
| `a_conversion_refreshes_its_own_contents_only` | The expected behavior stops holding: a conversion refreshes its own contents only. |
| `a_cut_row_closes_on_its_page_and_opens_on_the_next_and_its_merge_keeps_its_fill` | The expected behavior stops holding: a cut row closes on its page and opens on the next and its merge keeps its fill. |
| `a_cut_rows_top_border_takes_its_height_on_the_next_page` | The expected behavior stops holding: a cut rows top border takes its height on the next page. |
| `a_field_nested_in_field_code_measures_nothing_of_its_result` | The expected behavior stops holding: a field nested in field code measures nothing of its result. |
| `a_header_row_taller_than_the_page_is_cut_and_not_repeated` | The expected behavior stops holding: a header row taller than the page is cut and not repeated. |
| `a_header_row_that_fits_repeats_on_every_page` | The expected behavior stops holding: a header row that fits repeats on every page. |
| `a_header_s_leader_characters_count_as_layout_work` | The expected behavior stops holding: a header s leader characters count as layout work. |
| `a_header_shared_by_many_sections_is_measured_once` | The expected behavior stops holding: a header shared by many sections is measured once. |
| `a_kept_chain_needs_a_cant_split_next_row_whole` | The expected behavior stops holding: a kept chain needs a cant split next row whole. |
| `a_kept_heading_before_rows_taller_than_a_page` | The expected behavior stops holding: a kept heading before rows taller than a page. |
| `a_kept_heading_goes_with_kept_rows_that_fit_on_a_page` | The expected behavior stops holding: a kept heading goes with kept rows that fit on a page. |
| `a_kept_heading_needs_a_cant_split_row_after_kept_rows_whole` | The expected behavior stops holding: a kept heading needs a cant split row after kept rows whole. |
| `a_kept_last_row_stays_with_the_paragraph_after_the_table` | The expected behavior stops holding: a kept last row stays with the paragraph after the table. |
| `a_large_part_under_many_font_keys_is_copied_once` | The expected behavior stops holding: a large part under many font keys is copied once. |
| `a_line_after_twips_spacing_is_drawn_where_word_draws_it` | The expected behavior stops holding: a line after twips spacing is drawn where word draws it. |
| `a_line_taller_than_the_page_takes_a_page_of_its_own_in_a_row` | The expected behavior stops holding: a line taller than the page takes a page of its own in a row. |
| `a_lone_unequal_column_sets_the_body_width` | The expected behavior stops holding: a lone unequal column sets the body width. |
| `a_merge_and_a_nested_table_s_closing_paragraph_add_no_height` | The expected behavior stops holding: a merge and a nested table s closing paragraph add no height. |
| `a_merge_from_a_header_row_into_the_body_keeps_its_content_in_repeats` | The expected behavior stops holding: a merge from a header row into the body keeps its content in repeats. |
| `a_merge_runs_on_across_the_page_break_into_its_last_row` | The expected behavior stops holding: a merge runs on across the page break into its last row. |
| `a_merge_s_last_row_split_over_a_page_holds_its_last_line` | The expected behavior stops holding: a merge s last row split over a page holds its last line. |
| `a_merged_cell_aligns_its_content_in_the_whole_merged_box` | The expected behavior stops holding: a merged cell aligns its content in the whole merged box. |
| `a_merged_cell_s_taller_first_line_does_not_hold_its_first_row` | The expected behavior stops holding: a merged cell s taller first line does not hold its first row. |
| `a_merged_line_hanging_over_a_row_at_the_page_bottom_keeps_its_height` | The expected behavior stops holding: a merged line hanging over a row at the page bottom keeps its height. |
| `a_merged_up_cell_s_own_paragraph_holds_its_row_open` | The expected behavior stops holding: a merged up cell s own paragraph holds its row open. |
| `a_nested_row_whose_line_moves_has_no_part_on_the_page_before` | The expected behavior stops holding: a nested row whose line moves has no part on the page before. |
| `a_nested_table_in_a_merge_s_first_cell_breaks_with_its_lines` | The expected behavior stops holding: a nested table in a merge s first cell breaks with its lines. |
| `a_nested_table_of_automatic_width_shrinks_to_its_cells_content` | The expected behavior stops holding: a nested table of automatic width shrinks to its cells content. |
| `a_nested_table_s_first_paragraph_keeps_the_row_holding_it` | The expected behavior stops holding: a nested table s first paragraph keeps the row holding it. |
| `a_nested_table_splits_with_the_cell_holding_it` | The expected behavior stops holding: a nested table splits with the cell holding it. |
| `a_package_with_no_styles_part_gets_words_built_in_spacing` | The expected behavior stops holding: a package with no styles part gets words built in spacing. |
| `a_package_with_no_table_style_hangs_no_margin_out` | The expected behavior stops holding: a package with no table style hangs no margin out. |
| `a_page_past_22_inches_keeps_its_size` | The expected behavior stops holding: a page past 22 inches keeps its size. |
| `a_paragraph_at_the_page_bottom_stays_where_word_keeps_it` | The expected behavior stops holding: a paragraph at the page bottom stays where word keeps it. |
| `a_paragraph_below_zero_size_header_rows_stays_where_word_keeps_it` | The expected behavior stops holding: a paragraph below zero size header rows stays where word keeps it. |
| `a_paragraph_chain_taller_than_a_page_moves_when_it_reaches_kept_rows` | The expected behavior stops holding: a paragraph chain taller than a page moves when it reaches kept rows. |
| `a_protected_document_is_refused_and_left_byte_for_byte` | The expected behavior stops holding: a protected document is refused and left byte for byte. |
| `a_row_ending_on_the_page_bottom_tie_leaves_its_earlier_lines_where_word_does` | The expected behavior stops holding: a row ending on the page bottom tie leaves its earlier lines where word does. |
| `a_row_over_three_pages_splits_on_each_its_cells_apart` | The expected behavior stops holding: a row over three pages splits on each its cells apart. |
| `a_row_s_set_height_moves_it_or_holds_its_continued_part` | The expected behavior stops holding: a row s set height moves it or holds its continued part. |
| `a_row_split_over_pages_takes_work_for_each_cell_on_each_page` | The expected behavior stops holding: a row split over pages takes work for each cell on each page. |
| `a_row_splits_only_where_every_cell_with_a_line_places_one` | The expected behavior stops holding: a row splits only where every cell with a line places one. |
| `a_row_that_moves_with_its_chain_starts_under_the_table_s_border` | The expected behavior stops holding: a row that moves with its chain starts under the table s border. |
| `a_running_merge_keeps_no_line_below_the_other_cells` | The expected behavior stops holding: a running merge keeps no line below the other cells. |
| `a_split_nested_row_goes_on_below_its_own_top_margin` | The expected behavior stops holding: a split nested row goes on below its own top margin. |
| `a_split_row_keeps_room_below_nested_lines_and_before_nested_tables` | The expected behavior stops holding: a split row keeps room below nested lines and before nested tables. |
| `a_split_row_keeps_room_for_a_paragraph_s_space_after` | The expected behavior stops holding: a split row keeps room for a paragraph s space after. |
| `a_split_row_keeps_room_for_its_widest_bottom_margin` | The expected behavior stops holding: a split row keeps room for its widest bottom margin. |
| `a_supplied_font_numbers_the_contents` | The expected behavior stops holding: a supplied font numbers the contents. |
| `a_synthesized_bold_glyph_is_as_wide_as_word_s` | The expected behavior stops holding: a synthesized bold glyph is as wide as word s. |
| `a_synthesized_bold_line_wraps_as_in_word` | The expected behavior stops holding: a synthesized bold line wraps as in word. |
| `a_tab_character_in_text_moves_to_the_next_stop` | The expected behavior stops holding: a tab character in text moves to the next stop. |
| `a_table_inside_a_chain_needs_its_kept_rows_only` | The expected behavior stops holding: a table inside a chain needs its kept rows only. |
| `a_table_keeps_with_what_follows_by_its_last_row` | The expected behavior stops holding: a table keeps with what follows by its last row. |
| `a_table_style_s_indent_and_conditional_margins_apply` | The expected behavior stops holding: a table style s indent and conditional margins apply. |
| `a_table_style_takes_a_later_base_s_margins_only_with_a_colour_scheme_mapping` | The expected behavior stops holding: a table style takes a later base s margins only with a colour scheme mapping. |
| `a_task_list_line_is_as_tall_as_words` | The expected behavior stops holding: a task list line is as tall as words. |
| `a_word_wider_than_its_cell_breaks_where_words_does` | The expected behavior stops holding: a word wider than its cell breaks where words does. |
| `a_zero_size_border_takes_no_room_as_in_word` | The expected behavior stops holding: a zero size border takes no room as in word. |
| `absent_or_empty_document_defaults_take_word_s` | The expected behavior stops holding: absent or empty document defaults take word s. |
| `an_aligned_merge_across_a_page_is_aligned_in_its_first_page_s_part` | The expected behavior stops holding: an aligned merge across a page is aligned in its first page s part. |
| `an_aligned_merge_taller_than_its_rows_starts_at_their_top` | The expected behavior stops holding: an aligned merge taller than its rows starts at their top. |
| `an_at_least_row_height_leaves_the_cell_margins_outside_it_as_in_word` | The expected behavior stops holding: an at least row height leaves the cell margins outside it as in word. |
| `an_east_asian_h_ansi_font_heightens_its_characters_lines` | The expected behavior stops holding: an east asian h ansi font heightens its characters lines. |
| `an_embedded_font_is_measured_before_the_bundled_table` | The expected behavior stops holding: an embedded font is measured before the bundled table. |
| `an_embedded_font_list_is_drawn_as_itself` | The expected behavior stops holding: an embedded font list is drawn as itself. |
| `an_exact_row_height_adds_the_bottom_cell_margin_below_it_as_in_word` | The expected behavior stops holding: an exact row height adds the bottom cell margin below it as in word. |
| `an_h_ansi_font_gives_its_characters_its_line` | The expected behavior stops holding: an h ansi font gives its characters its line. |
| `an_unclosed_entry_field_does_not_keep_the_contents_open` | The expected behavior stops holding: an unclosed entry field does not keep the contents open. |
| `cant_split_rows_move_whole_and_one_taller_than_the_page_is_cut` | The expected behavior stops holding: cant split rows move whole and one taller than the page is cut. |
| `cell_side_margins_and_the_table_edge_follow_word` | The expected behavior stops holding: cell side margins and the table edge follow word. |
| `cells_align_their_content_vertically_in_the_row` | The expected behavior stops holding: cells align their content vertically in the row. |
| `closing_marks_hang_at_the_margin_where_word_hangs_them` | The expected behavior stops holding: closing marks hang at the margin where word hangs them. |
| `contents_page_numbers_are_the_layout_s_on_every_contents_fixture` | The expected behavior stops holding: contents page numbers are the layout s on every contents fixture. |
| `conversions_appended_to_a_template_keep_its_sections` | The expected behavior stops holding: conversions appended to a template keep its sections. |
| `converted_math_is_laid_out_as_its_linear_text` | The expected behavior stops holding: converted math is laid out as its linear text. |
| `converted_tables_take_the_banded_template_s_header_fill_and_bands` | The expected behavior stops holding: converted tables take the banded template s header fill and bands. |
| `converted_tables_take_the_builtin_grid_style_s_borders_and_fills` | The expected behavior stops holding: converted tables take the builtin grid style s borders and fills. |
| `each_border_conflict_goes_to_word_s_ranking` | The expected behavior stops holding: each border conflict goes to word s ranking. |
| `each_line_rule_puts_the_baseline_where_word_does` | The expected behavior stops holding: each line rule puts the baseline where word does. |
| `embedded_fonts_share_one_budget_and_report_what_it_leaves_unread` | The expected behavior stops holding: embedded fonts share one budget and report what it leaves unread. |
| `exact_rows_keep_the_bottom_cell_margin_below_the_height_and_move_whole_as_in_word` | The expected behavior stops holding: exact rows keep the bottom cell margin below the height and move whole as in word. |
| `header_rows_go_with_a_kept_first_row` | The expected behavior stops holding: header rows go with a kept first row. |
| `header_rows_share_the_first_row_s_edges_only_when_grouped` | The expected behavior stops holding: header rows share the first row s edges only when grouped. |
| `keep_with_next_needs_no_more_than_the_lines_up_to_a_page_break` | The expected behavior stops holding: keep with next needs no more than the lines up to a page break. |
| `layout_with_an_empty_font_set_is_layout` | The expected behavior stops holding: layout with an empty font set is layout. |
| `leader_characters_count_as_layout_work` | The expected behavior stops holding: leader characters count as layout work. |
| `ligatures_measure_and_break_as_word_s` | The expected behavior stops holding: ligatures measure and break as word s. |
| `merges_aligned_in_nested_tables_are_measured_once_a_level` | The expected behavior stops holding: merges aligned in nested tables are measured once a level. |
| `missing_fonts_name_the_families_word_tries_for_them` | The expected behavior stops holding: missing fonts name the families word tries for them. |
| `non_finite_numbers_count_as_absent` | The expected behavior stops holding: non finite numbers count as absent. |
| `one_font_embedded_a_thousand_times_is_read_once` | The expected behavior stops holding: one font embedded a thousand times is read once. |
| `one_skrifa_measures_and_embeds` | The expected behavior stops holding: one skrifa measures and embeds. |
| `out_of_range_numbers_are_clamped_to_word_s_bounds` | The expected behavior stops holding: out of range numbers are clamped to word s bounds. |
| `paragraph_and_character_styles_inherit_from_bases_defined_later` | The expected behavior stops holding: paragraph and character styles inherit from bases defined later. |
| `placed_paragraphs_are_the_body_s_only` | The expected behavior stops holding: placed paragraphs are the body s only. |
| `refresh_leaves_entries_that_do_not_show_a_page_number` | The expected behavior stops holding: refresh leaves entries that do not show a page number. |
| `refresh_leaves_page_numbers_it_cannot_read_whole` | The expected behavior stops holding: refresh leaves page numbers it cannot read whole. |
| `refresh_rewrites_the_page_numbers_of_a_contents_word_wrote` | The expected behavior stops holding: refresh rewrites the page numbers of a contents word wrote. |
| `refresh_writes_roman_and_restarted_page_numbers` | The expected behavior stops holding: refresh writes roman and restarted page numbers. |
| `rows_kept_with_the_next_move_the_table_to_the_next_page` | The expected behavior stops holding: rows kept with the next move the table to the next page. |
| `space_in_lines_cascades_apart_from_the_points` | The expected behavior stops holding: space in lines cascades apart from the points. |
| `space_in_lines_is_hundredths_of_twelve_points` | The expected behavior stops holding: space in lines is hundredths of twelve points. |
| `spacing_and_margins_at_table_edges_match_word` | The expected behavior stops holding: spacing and margins at table edges match word. |
| `spans_and_merges_draw_no_inner_edges_and_tables_sit_where_aligned` | The expected behavior stops holding: spans and merges draw no inner edges and tables sit where aligned. |
| `split_and_aligned_rows_keep_the_cell_margins_outside_the_height_as_in_word` | The expected behavior stops holding: split and aligned rows keep the cell margins outside the height as in word. |
| `table_rows_add_their_borders_and_cells_drop_contextual_space_after` | The expected behavior stops holding: table rows add their borders and cells drop contextual space after. |
| `tables_nested_past_32_levels_keep_their_paragraphs` | The expected behavior stops holding: tables nested past 32 levels keep their paragraphs. |
| `text_broken_a_character_a_line_takes_at_most_a_line_a_unit` | The expected behavior stops holding: text broken a character a line takes at most a line a unit. |
| `the_cascade_follows_the_look_and_not_cnf_style` | The expected behavior stops holding: the cascade follows the look and not cnf style. |
| `the_inter_fixture_is_one_variable_face` | The expected behavior stops holding: the inter fixture is one variable face. |
| `the_space_kept_at_the_top_of_page_2_is_word_s` | The expected behavior stops holding: the space kept at the top of page 2 is word s. |
| `the_work_budget_bounds_a_row_split_over_many_pages` | The expected behavior stops holding: the work budget bounds a row split over many pages. |
| `toggles_take_the_nearest_style_in_a_chain_and_xor_across_levels` | The expected behavior stops holding: toggles take the nearest style in a chain and xor across levels. |
| `tracked_changes_refresh_the_cached_result_untracked` | The expected behavior stops holding: tracked changes refresh the cached result untracked. |
| `twips_spacing_and_line_heights_fill_the_page_in_word_units` | The expected behavior stops holding: twips spacing and line heights fill the page in word units. |
| `two_header_rows_repeat_on_every_page_of_a_200_row_table` | The expected behavior stops holding: two header rows repeat on every page of a 200 row table. |
| `widow_control_applies_unless_turned_off` | The expected behavior stops holding: widow control applies unless turned off. |
| `creates_styles_part_and_header_relationships_when_absent` | The expected behavior stops holding: creates styles part and header relationships when absent. |
| `foreign_and_stale_spans_are_refused` | The expected behavior stops holding: foreign and stale spans are refused. |
| `crates/docrs/tests/links.rs::refusals_leave_the_package_unchanged` | A rejected hyperlink insertion changes package bytes. |
| `reuses_a_matching_relationship` | The expected behavior stops holding: reuses a matching relationship. |
| `script_addresses_and_control_characters_are_refused` | The expected behavior stops holding: script addresses and control characters are refused. |
| `wraps_a_phrase_and_defines_the_style` | The expected behavior stops holding: wraps a phrase and defines the style. |
| `a_blank_document_held_to_max_entries_refuses_more_pictures_than_fit` | The expected behavior stops holding: a blank document held to max entries refuses more pictures than fit. |
| `a_body_look_needs_prose_to_go_by` | The expected behavior stops holding: a body look needs prose to go by. |
| `a_body_text_holding_only_steps_is_not_the_body` | The expected behavior stops holding: a body text holding only steps is not the body. |
| `a_body_text_style_the_template_writes_no_text_in_is_not_the_body` | The expected behavior stops holding: a body text style the template writes no text in is not the body. |
| `a_contents_marker_follows_the_front_matter_depth` | The expected behavior stops holding: a contents marker follows the front matter depth. |
| `a_contents_marker_keeps_the_update_request` | The expected behavior stops holding: a contents marker keeps the update request. |
| `a_cover_drawn_in_the_first_page_header_keeps_page_one` | The expected behavior stops holding: a cover drawn in the first page header keeps page one. |
| `a_first_paragraph_holding_only_a_sample_label_is_not_used` | The expected behavior stops holding: a first paragraph holding only a sample label is not used. |
| `a_first_paragraph_style_takes_the_body_look` | The expected behavior stops holding: a first paragraph style takes the body look. |
| `a_font_without_metrics_is_named_in_a_warning` | The expected behavior stops holding: a font without metrics is named in a warning. |
| `a_hand_formatted_sample_table_beats_an_empty_table_style` | The expected behavior stops holding: a hand formatted sample table beats an empty table style. |
| `a_heading_look_merges_into_the_style_font` | The expected behavior stops holding: a heading look merges into the style font. |
| `a_lifted_colour_keeps_its_value_beside_the_theme_colour` | The expected behavior stops holding: a lifted colour keeps its value beside the theme colour. |
| `a_missing_longer_role_does_not_hide_its_prefix` | The expected behavior stops holding: a missing longer role does not hide its prefix. |
| `a_missing_toc_heading_follows_heading_1` | The expected behavior stops holding: a missing toc heading follows heading 1. |
| `a_paragraph_after_a_list_gets_space_above` | The expected behavior stops holding: a paragraph after a list gets space above. |
| `a_paragraph_after_a_table_gets_space_above` | The expected behavior stops holding: a paragraph after a table gets space above. |
| `a_plain_word_template_gets_missing_styles_added` | The expected behavior stops holding: a plain word template gets missing styles added. |
| `a_reference_s_own_bullets_are_kept` | The expected behavior stops holding: a reference s own bullets are kept. |
| `a_table_heading_no_sample_header_is_in_is_passed_over` | The expected behavior stops holding: a table heading no sample header is in is passed over. |
| `added_toc_levels_follow_toc_1` | The expected behavior stops holding: added toc levels follow toc 1. |
| `alternating_row_fills_become_banding` | The expected behavior stops holding: alternating row fills become banding. |
| `an_oversized_footer_picture_is_reported_and_kept` | The expected behavior stops holding: an oversized footer picture is reported and kept. |
| `an_unused_first_paragraph_style_is_passed_over_for_the_body` | The expected behavior stops holding: an unused first paragraph style is passed over for the body. |
| `an_unused_heading_on_the_theme_font_follows_the_levels_in_use` | The expected behavior stops holding: an unused heading on the theme font follows the levels in use. |
| `an_unused_list_style_takes_the_sample_lists_font_and_size` | The expected behavior stops holding: an unused list style takes the sample lists font and size. |
| `append_keeps_the_existing_body` | The expected behavior stops holding: append keeps the existing body. |
| `autospaced_body_spacing_is_no_choice_the_prose_keeps` | The expected behavior stops holding: autospaced body spacing is no choice the prose keeps. |
| `ballot_boxes_carry_their_own_font` | The expected behavior stops holding: ballot boxes carry their own font. |
| `blank_table_cells_the_source_wrote_count_as_built_not_unwritten` | The expected behavior stops holding: blank table cells the source wrote count as built not unwritten. |
| `body_cells_centred_throughout_centre_the_table` | The expected behavior stops holding: body cells centred throughout centre the table. |
| `body_spacing_is_added_followed_and_left_alone` | The expected behavior stops holding: body spacing is added followed and left alone. |
| `branded_list_templates_keep_their_numbering` | The expected behavior stops holding: branded list templates keep their numbering. |
| `branding_shown_only_in_sample_content_is_lifted` | The expected behavior stops holding: branding shown only in sample content is lifted. |
| `bullet_lists_nest_through_levels` | The expected behavior stops holding: bullet lists nest through levels. |
| `code_blocks_keep_whitespace_tabs_and_lines` | The expected behavior stops holding: code blocks keep whitespace tabs and lines. |
| `content_after_the_toc_option_starts_a_new_page` | The content following an inserted TOC starts on the wrong page. |
| `contents_page_numbers_follow_text_filled_in_after_conversion` | The expected behavior stops holding: contents page numbers follow text filled in after conversion. |
| `conversions_are_deterministic` | The same Markdown and timestamp produce different document bytes. |
| `custom_bullet_styles_bound_to_numbering_are_the_lists` | The expected behavior stops holding: custom bullet styles bound to numbering are the lists. |
| `custom_properties_nothing_reads_leave_with_their_part` | The expected behavior stops holding: custom properties nothing reads leave with their part. |
| `deeply_nested_quotes_convert` | The expected behavior stops holding: deeply nested quotes convert. |
| `definition_lists_use_term_and_definition_styles` | The expected behavior stops holding: definition lists use term and definition styles. |
| `editor_html_maps_every_construct` | The expected behavior stops holding: editor html maps every construct. |
| `eight_thousand_distinct_pictures_convert_in_linear_time` | The expected behavior stops holding: eight thousand distinct pictures convert in linear time. |
| `eight_thousand_pictures_in_footnotes_convert_in_linear_time` | The expected behavior stops holding: eight thousand pictures in footnotes convert in linear time. |
| `empty_markdown_leaves_a_valid_empty_body` | The expected behavior stops holding: empty markdown leaves a valid empty body. |
| `every_contents_gets_page_numbers` | The expected behavior stops holding: every contents gets page numbers. |
| `every_v2_template_converts_cleanly` | The expected behavior stops holding: every v2 template converts cleanly. |
| `external_links_are_hyperlink_relationships` | The expected behavior stops holding: external links are hyperlink relationships. |
| `footnotes_become_word_footnotes` | The expected behavior stops holding: footnotes become word footnotes. |
| `forty_thousand_footnotes_convert_in_linear_time` | The expected behavior stops holding: forty thousand footnotes convert in linear time. |
| `forty_thousand_separate_ordered_lists_convert_in_linear_time` | The expected behavior stops holding: forty thousand separate ordered lists convert in linear time. |
| `front_matter_can_be_left_out` | The expected behavior stops holding: front matter can be left out. |
| `front_matter_renders_a_title_block_and_sets_properties` | The expected behavior stops holding: front matter renders a title block and sets properties. |
| `hand_formatted_table_text_goes_to_the_cell_styles` | The expected behavior stops holding: hand formatted table text goes to the cell styles. |
| `header_cells_keep_their_vertical_centring` | The expected behavior stops holding: header cells keep their vertical centring. |
| `header_cells_look_is_read_one_property_at_a_time` | The expected behavior stops holding: header cells look is read one property at a time. |
| `heading_offset_shifts_levels` | The expected behavior stops holding: heading offset shifts levels. |
| `headings_take_heading_styles_and_bookmarks` | The expected behavior stops holding: headings take heading styles and bookmarks. |
| `headings_take_the_look_the_template_shows` | The expected behavior stops holding: headings take the look the template shows. |
| `headings_without_text_get_no_contents_entry` | The expected behavior stops holding: headings without text get no contents entry. |
| `html_blocks_convert_and_unknown_tags_are_reported` | The expected behavior stops holding: html blocks convert and unknown tags are reported. |
| `images_embed_scale_caption_and_fall_back` | The expected behavior stops holding: images embed scale caption and fall back. |
| `images_larger_than_the_part_limit_are_left_out` | The expected behavior stops holding: images larger than the part limit are left out. |
| `inline_formatting_maps_to_run_properties` | The expected behavior stops holding: inline formatting maps to run properties. |
| `inspection_reports_what_a_conversion_takes` | The expected behavior stops holding: inspection reports what a conversion takes. |
| `internal_links_point_to_heading_bookmarks` | The expected behavior stops holding: internal links point to heading bookmarks. |
| `lifted_properties_are_written_in_schema_order` | The expected behavior stops holding: lifted properties are written in schema order. |
| `links_keep_only_web_mail_phone_and_relative_targets` | The expected behavior stops holding: links keep only web mail phone and relative targets. |
| `list_items_never_take_the_sample_body_style` | The expected behavior stops holding: list items never take the sample body style. |
| `local_images_stay_inside_the_resource_directory` | The expected behavior stops holding: local images stay inside the resource directory. |
| `loose_list_items_keep_continuation_paragraphs_indented` | The expected behavior stops holding: loose list items keep continuation paragraphs indented. |
| `malformed_images_become_warnings_and_zero_dpi_counts_as_96` | The expected behavior stops holding: malformed images become warnings and zero dpi counts as 96. |
| `math_becomes_word_equations` | The expected behavior stops holding: math becomes word equations. |
| `messy_editor_markdown_converts_without_loss` | The expected behavior stops holding: messy editor markdown converts without loss. |
| `nested_bullets_are_a_disc_a_white_bullet_and_a_square_then_alternate` | The expected behavior stops holding: nested bullets are a disc a white bullet and a square then alternate. |
| `new_lists_count_on_from_very_large_and_blank_ids` | The expected behavior stops holding: new lists count on from very large and blank ids. |
| `new_lists_in_a_template_without_nums_go_before_the_cleanup_marker` | The expected behavior stops holding: new lists in a template without nums go before the cleanup marker. |
| `new_lists_past_the_largest_id_are_refused_where_they_wrap` | The expected behavior stops holding: new lists past the largest id are refused where they wrap. |
| `new_lists_take_ids_after_the_highest_and_follow_the_last_num` | The expected behavior stops holding: new lists take ids after the highest and follow the last num. |
| `ordered_lists_start_where_written_and_restart` | The expected behavior stops holding: ordered lists start where written and restart. |
| `padding_a_short_row_writes_the_same_cells_as_writing_them_empty` | The expected behavior stops holding: padding a short row writes the same cells as writing them empty. |
| `page_number_footer_only_when_the_template_has_none` | The expected behavior stops holding: page number footer only when the template has none. |
| `page_one_shows_what_the_templates_page_one_shows` | The expected behavior stops holding: page one shows what the templates page one shows. |
| `paragraphs_use_first_paragraph_then_body_text` | The expected behavior stops holding: paragraphs use first paragraph then body text. |
| `pictures_wider_than_the_page_or_taller_than_half_of_it_are_reported` | The expected behavior stops holding: pictures wider than the page or taller than half of it are reported. |
| `placeholder_problems_refuse_without_changes` | The expected behavior stops holding: placeholder problems refuse without changes. |
| `placeholder_replaces_only_the_marker_paragraph` | The expected behavior stops holding: placeholder replaces only the marker paragraph. |
| `protected_references_need_acknowledgment` | The expected behavior stops holding: protected references need acknowledgment. |
| `quotes_nest_and_alerts_get_labels` | The expected behavior stops holding: quotes nest and alerts get labels. |
| `reference_styles_and_layout_are_used_unchanged` | The expected behavior stops holding: reference styles and layout are used unchanged. |
| `refreshing_right_page_numbers_leaves_the_package_as_it_was` | The expected behavior stops holding: refreshing right page numbers leaves the package as it was. |
| `rules_page_breaks_and_toc` | The expected behavior stops holding: rules page breaks and toc. |
| `sample_text_in_normal_without_w_default_is_the_unstyled_body` | The expected behavior stops holding: sample text in normal without w default is the unstyled body. |
| `smart_punctuation_is_optional` | The expected behavior stops holding: smart punctuation is optional. |
| `soft_breaks_join_and_hard_breaks_break` | The expected behavior stops holding: soft breaks join and hard breaks break. |
| `spacing_nobody_set_leaves_the_body_styles_own` | The expected behavior stops holding: spacing nobody set leaves the body styles own. |
| `starter_reference_has_every_role_style` | The expected behavior stops holding: starter reference has every role style. |
| `strict_mode_refuses_on_any_loss_and_changes_nothing` | The expected behavior stops holding: strict mode refuses on any loss and changes nothing. |
| `strict_style_policy_refuses_and_changes_nothing` | The expected behavior stops holding: strict style policy refuses and changes nothing. |
| `style_map_sends_roles_to_named_styles` | The expected behavior stops holding: style map sends roles to named styles. |
| `styles_a_conversion_adds_are_based_on_normal_without_w_default` | The expected behavior stops holding: styles a conversion adds are based on normal without w default. |
| `supplied_image_keys_match_with_or_without_dot_slash_and_escapes` | The expected behavior stops holding: supplied image keys match with or without dot slash and escapes. |
| `supplied_images_without_an_extension_get_one` | The expected behavior stops holding: supplied images without an extension get one. |
| `table_cells_take_the_templates_own_table_text_styles` | The expected behavior stops holding: table cells take the templates own table text styles. |
| `table_cells_the_source_did_not_write_are_bounded_by_max_xml_nodes` | The expected behavior stops holding: table cells the source did not write are bounded by max xml nodes. |
| `table_look_comes_from_typical_body_cells_with_row_lines` | The expected behavior stops holding: table look comes from typical body cells with row lines. |
| `tables_are_sized_in_twips_and_justified_breaks_do_not_stretch` | The expected behavior stops holding: tables are sized in twips and justified breaks do not stretch. |
| `tables_have_header_rows_alignment_widths_and_captions` | The expected behavior stops holding: tables have header rows alignment widths and captions. |
| `task_lists_get_ballot_boxes` | The expected behavior stops holding: task lists get ballot boxes. |
| `template_document_properties_do_not_ship` | The expected behavior stops holding: template document properties do not ship. |
| `template_sample_media_comments_and_custom_xml_do_not_ship` | The expected behavior stops holding: template sample media comments and custom xml do not ship. |
| `templates_with_stray_directory_data_are_refused_like_upstream` | The expected behavior stops holding: templates with stray directory data are refused like upstream. |
| `the_body_look_is_the_plurality_by_characters` | The expected behavior stops holding: the body look is the plurality by characters. |
| `the_body_look_is_weighed_by_characters_outside_tables` | The expected behavior stops holding: the body look is weighed by characters outside tables. |
| `the_body_spacing_follows_the_prose_in_normal` | The expected behavior stops holding: the body spacing follows the prose in normal. |
| `the_body_style_takes_the_look_the_template_shows` | The expected behavior stops holding: the body style takes the look the template shows. |
| `the_body_style_takes_the_spacing_the_prose_shows` | The expected behavior stops holding: the body style takes the spacing the prose shows. |
| `the_contents_title_comes_from_the_option_the_template_or_the_default` | The expected behavior stops holding: the contents title comes from the option the template or the default. |
| `the_reference_page_background_is_kept_as_it_is` | The expected behavior stops holding: the reference page background is kept as it is. |
| `the_space_above_a_paragraph_after_a_table_is_normal_s_without_w_default` | The expected behavior stops holding: the space above a paragraph after a table is normal s without w default. |
| `the_style_most_sample_tables_use_wins_over_the_converter_default_name` | The expected behavior stops holding: the style most sample tables use wins over the converter default name. |
| `toc_entries_show_computed_page_numbers` | The expected behavior stops holding: toc entries show computed page numbers. |
| `toc_page_numbers_ask_word_to_update` | The expected behavior stops holding: toc page numbers ask word to update. |
| `tolerated_reference_packages_convert` | The expected behavior stops holding: tolerated reference packages convert. |
| `twenty_thousand_distinct_links_convert_in_linear_time` | The expected behavior stops holding: twenty thousand distinct links convert in linear time. |
| `unicode_text_survives` | Unicode text is lost or changed during PDF writing. |
| `without_a_resource_directory_no_file_is_read` | The expected behavior stops holding: without a resource directory no file is read. |
| `a_long_row_over_many_short_rows_is_narrowed_cheaply` | The expected behavior stops holding: a long row over many short rows is narrowed cheaply. |
| `a_refused_conversion_leaves_the_document_unchanged` | The expected behavior stops holding: a refused conversion leaves the document unchanged. |
| `characters_xml_cannot_carry_are_dropped_with_a_warning` | The expected behavior stops holding: characters xml cannot carry are dropped with a warning. |
| `deep_equations_count_their_word_structure` | The expected behavior stops holding: deep equations count their word structure. |
| `front_matter_indented_with_non_ascii_spaces_converts` | The expected behavior stops holding: front matter indented with non ascii spaces converts. |
| `html_elements_browsers_do_not_display_are_dropped` | The expected behavior stops holding: html elements browsers do not display are dropped. |
| `inline_html_closing_across_emphasis_keeps_the_text` | The expected behavior stops holding: inline html closing across emphasis keeps the text. |
| `misnested_inline_html_never_panics_or_loses_text` | Misnested inline HTML drops text characters during Markdown conversion. |
| `nested_block_quotes_stop_at_the_cap` | The expected behavior stops holding: nested block quotes stop at the cap. |
| `nested_emphasis_stops_at_the_cap` | The expected behavior stops holding: nested emphasis stops at the cap. |
| `nested_html_elements_stop_at_the_cap` | The expected behavior stops holding: nested html elements stop at the cap. |
| `nested_images_and_links_stop_at_the_cap` | The expected behavior stops holding: nested images and links stop at the cap. |
| `nested_inline_html_stops_at_the_cap` | The expected behavior stops holding: nested inline html stops at the cap. |
| `nested_lists_stop_at_the_cap` | The expected behavior stops holding: nested lists stop at the cap. |
| `nested_math_groups_stop_at_the_cap` | The expected behavior stops holding: nested math groups stop at the cap. |
| `row_spans_and_ragged_rows_stay_within_word_columns` | The expected behavior stops holding: row spans and ragged rows stay within word columns. |
| `unclosed_inline_html_ends_with_its_block` | The expected behavior stops holding: unclosed inline html ends with its block. |
| `wide_colspans_are_cut_to_word_columns` | The expected behavior stops holding: wide colspans are cut to word columns. |
| `wide_markdown_tables_are_narrowed_too` | The expected behavior stops holding: wide markdown tables are narrowed too. |
| `creates_note_parts_bodies_and_marks` | The expected behavior stops holding: creates note parts bodies and marks. |
| `ids_follow_existing_notes` | The expected behavior stops holding: ids follow existing notes. |
| `crates/docrs/tests/notes.rs::refusals_leave_the_package_unchanged` | A rejected footnote or endnote insertion changes package bytes. |
| `stacked_marks_keep_insertion_order` | The expected behavior stops holding: stacked marks keep insertion order. |
| `applies_an_existing_definition_and_reopens` | The expected behavior stops holding: applies an existing definition and reopens. |
| `applies_list_styles_by_ui_name` | The expected behavior stops holding: applies list styles by ui name. |
| `creates_a_numbering_part_in_a_definitionless_document` | The expected behavior stops holding: creates a numbering part in a definitionless document. |
| `ensure_is_idempotent_and_kinds_differ` | The expected behavior stops holding: ensure is idempotent and kinds differ. |
| `protection_and_stale_targets_refuse_without_change` | The expected behavior stops holding: protection and stale targets refuse without change. |
| `reads_the_other_office_suite_remapped_definition` | The expected behavior stops holding: reads the other office suite remapped definition. |
| `refuses_restarting_missing_or_customized_definitions` | The expected behavior stops holding: refuses restarting missing or customized definitions. |
| `refuses_undefined_definitions_and_levels_atomically` | The expected behavior stops holding: refuses undefined definitions and levels atomically. |
| `reports_definitions_and_numbered_paragraphs` | The expected behavior stops holding: reports definitions and numbered paragraphs. |
| `reports_numbered_table_cells_with_addresses` | The expected behavior stops holding: reports numbered table cells with addresses. |
| `restarts_numbering_with_a_fresh_definition` | The expected behavior stops holding: restarts numbering with a fresh definition. |
| `case_folded_collision_with_a_live_part_is_still_refused` | The expected behavior stops holding: case folded collision with a live part is still refused. |
| `case_variant_of_a_removed_name_is_a_new_member` | The expected behavior stops holding: case variant of a removed name is a new member. |
| `readded_xml_part_keeps_its_content_type_override` | The expected behavior stops holding: readded xml part keeps its content type override. |
| `readding_identical_bytes_restores_the_original_archive` | The expected behavior stops holding: readding identical bytes restores the original archive. |
| `remove_commit_then_readd_in_a_later_transaction` | The expected behavior stops holding: remove commit then readd in a later transaction. |
| `remove_then_readd_in_one_transaction` | The expected behavior stops holding: remove then readd in one transaction. |
| `removed_name_is_refused_again_once_readded` | The expected behavior stops holding: removed name is refused again once readded. |
| `removed_staged_part_is_not_reported_removed_when_readded` | The expected behavior stops holding: removed staged part is not reported removed when readded. |
| `missing_content_type_and_duplicate_ids_still_refuse_at_scale` | The expected behavior stops holding: missing content type and duplicate ids still refuse at scale. |
| `twenty_thousand_chained_parts_open_under_trusted_limits` | The expected behavior stops holding: twenty thousand chained parts open under trusted limits. |
| `blocks_into_the_old_member_are_stale` | The expected behavior stops holding: blocks into the old member are stale. |
| `readding_a_member_starts_a_new_incarnation` | The expected behavior stops holding: readding a member starts a new incarnation. |
| `spans_into_the_old_member_are_stale` | The expected behavior stops holding: spans into the old member are stale. |
| `content_tokenizer_checks_colour_operands` | PDF color operators accept invalid operand types or counts. |
| `content_tokenizer_is_strict` | Malformed PDF content tokens are accepted. |
| `content_tokenizer_reads_inline_images` | PDF inline images are tokenized incorrectly. |
| `content_tokenizer_reads_operators_and_operands` | PDF drawing operators lose or reorder operands. |
| `empty_info_still_names_the_producer` | The expected behavior stops holding: empty info still names the producer. |
| `file_id_hashes_the_body` | The expected behavior stops holding: file id hashes the body. |
| `output_limit_stops_the_write` | The expected behavior stops holding: output limit stops the write. |
| `page_lists_and_sizes_are_checked` | The expected behavior stops holding: page lists and sizes are checked. |
| `qpdf_accepts_the_output` | The expected behavior stops holding: qpdf accepts the output. |
| `reader_checks_the_file_structure` | The expected behavior stops holding: reader checks the file structure. |
| `reader_checks_the_page_tree` | The expected behavior stops holding: reader checks the page tree. |
| `reader_checks_xref_entries_exactly` | The expected behavior stops holding: reader checks xref entries exactly. |
| `reader_decodes_only_the_ascii_part_of_pdfdocencoding` | The expected behavior stops holding: reader decodes only the ascii part of pdfdocencoding. |
| `reader_follows_prev` | The PDF reader ignores a previous cross-reference section. |
| `reader_inherits_page_attributes` | The expected behavior stops holding: reader inherits page attributes. |
| `reader_refuses_duplicate_keys` | The expected behavior stops holding: reader refuses duplicate keys. |
| `reader_refuses_integers_beyond_i64` | The expected behavior stops holding: reader refuses integers beyond i64. |
| `reader_refuses_reference_cycles` | The expected behavior stops holding: reader refuses reference cycles. |
| `reader_requires_exact_stream_lengths` | The expected behavior stops holding: reader requires exact stream lengths. |
| `reader_returns_raw_streams` | The expected behavior stops holding: reader returns raw streams. |
| `streams_have_their_written_length_and_inflate` | The expected behavior stops holding: streams have their written length and inflate. |
| `strings_are_literal_only_when_pdfdoc_and_ascii_agree` | The expected behavior stops holding: strings are literal only when pdfdoc and ascii agree. |
| `three_pages_read_back` | The expected behavior stops holding: three pages read back. |
| `xref_offsets_point_at_their_objects` | The expected behavior stops holding: xref offsets point at their objects. |
| `a_between_line_has_its_space_above_and_below_as_in_word` | The expected behavior stops holding: a between line has its space above and below as in word. |
| `a_code_block_is_filled_behind_its_text_to_the_outset` | The expected behavior stops holding: a code block is filled behind its text to the outset. |
| `a_fill_beside_a_side_line_starts_at_the_outset_and_the_line_ends_with_it` | The expected behavior stops holding: a fill beside a side line starts at the outset and the line ends with it. |
| `a_group_split_across_the_page_opens_at_the_break` | The expected behavior stops holding: a group split across the page opens at the break. |
| `a_page_background_is_not_painted` | The expected behavior stops holding: a page background is not painted. |
| `a_quote_has_its_line_left_of_its_space_and_through_its_spacing` | The expected behavior stops holding: a quote has its line left of its space and through its spacing. |
| `a_templates_bordered_title_and_heading_are_drawn_below_their_text` | The expected behavior stops holding: a templates bordered title and heading are drawn below their text. |
| `broken_styles_are_stroked_and_the_rest_filled` | The expected behavior stops holding: broken styles are stroked and the rest filled. |
| `equal_borders_share_one_box_and_different_ones_do_not` | The expected behavior stops holding: equal borders share one box and different ones do not. |
| `fills_are_behind_the_text_and_inside_the_lines` | The expected behavior stops holding: fills are behind the text and inside the lines. |
| `paragraph_fills_count_towards_the_content_cap` | The expected behavior stops holding: paragraph fills count towards the content cap. |
| `the_converters_rule_is_a_line_below_its_paragraph` | The expected behavior stops holding: the converters rule is a line below its paragraph. |
| `a_character_its_face_lacks_is_measured_and_drawn_by_the_next_face` | The expected behavior stops holding: a character its face lacks is measured and drawn by the next face. |
| `a_character_its_face_lacks_is_measured_by_the_next_face_at_each_looks_own_size` | The expected behavior stops holding: a character its face lacks is measured by the next face at each looks own size. |
| `a_common_symbol_its_face_lacks_is_measured_in_words_cascade_and_drawn_by_the_built_in_font` | The expected behavior stops holding: a common symbol its face lacks is measured in words cascade and drawn by the built in font. |
| `a_declared_fallback_draws_a_common_symbol_only_after_words_cascade` | The expected behavior stops holding: a declared fallback draws a common symbol only after words cascade. |
| `a_declared_fallback_draws_a_missing_family_and_says_so` | The expected behavior stops holding: a declared fallback draws a missing family and says so. |
| `a_font_claiming_an_east_asian_code_page_takes_words_line_under_strict` | The expected behavior stops holding: a font claiming an east asian code page takes words line under strict. |
| `a_font_list_whose_licence_forbids_embedding_says_so` | The expected behavior stops holding: a font list whose licence forbids embedding says so. |
| `a_font_that_forbids_subsetting_is_embedded_whole` | The expected behavior stops holding: a font that forbids subsetting is embedded whole. |
| `a_font_whose_licence_forbids_embedding_is_missing_for_a_pdf` | The expected behavior stops holding: a font whose licence forbids embedding is missing for a pdf. |
| `a_metric_alias_breaks_lines_as_words_font_does` | The expected behavior stops holding: a metric alias breaks lines as words font does. |
| `a_note_character_its_face_lacks_is_drawn_by_the_next_face_and_counted` | The expected behavior stops holding: a note character its face lacks is drawn by the next face and counted. |
| `a_note_mark_in_ms_gothic_is_measured_by_the_fallback_that_draws_it` | The expected behavior stops holding: a note mark in ms gothic is measured by the fallback that draws it. |
| `a_style_the_family_has_but_nobody_supplied_is_substituted` | The expected behavior stops holding: a style the family has but nobody supplied is substituted. |
| `a_style_whose_licence_forbids_embedding_is_drawn_from_another_and_says_so` | The expected behavior stops holding: a style whose licence forbids embedding is drawn from another and says so. |
| `a_supplied_cascade_face_of_colour_bitmaps_leaves_the_symbol_to_the_built_in_font` | The expected behavior stops holding: a supplied cascade face of colour bitmaps leaves the symbol to the built in font. |
| `a_supplied_courier_new_draws_its_own_white_bullet` | The expected behavior stops holding: a supplied courier new draws its own white bullet. |
| `a_supplied_face_of_words_cascade_draws_the_common_symbols_a_face_lacks` | The expected behavior stops holding: a supplied face of words cascade draws the common symbols a face lacks. |
| `a_supplied_font_draws_its_family_with_no_warning` | The expected behavior stops holding: a supplied font draws its family with no warning. |
| `a_supplied_ms_gothic_that_forbids_embedding_is_measured_by_the_fallback` | The expected behavior stops holding: a supplied ms gothic that forbids embedding is measured by the fallback. |
| `a_symbol_fonts_own_glyphs_extract_as_what_they_stand_for` | The expected behavior stops holding: a symbol fonts own glyphs extract as what they stand for. |
| `a_tab_leader_in_ms_gothic_takes_a_declared_fallback` | The expected behavior stops holding: a tab leader in ms gothic takes a declared fallback. |
| `a_tested_pair_declared_as_an_alias_is_silent_but_where_it_differs_from_words_font` | The expected behavior stops holding: a tested pair declared as an alias is silent but where it differs from words font. |
| `allow_unembedded_references_a_font_by_name_with_layouts_widths` | The expected behavior stops holding: allow unembedded references a font by name with layouts widths. |
| `an_east_asian_font_claiming_no_code_page_refuses_strict` | The expected behavior stops holding: an east asian font claiming no code page refuses strict. |
| `bulleted_and_task_lists_draw_their_symbols_with_no_warning_under_strict` | The expected behavior stops holding: bulleted and task lists draw their symbols with no warning under strict. |
| `contents_numbers_measure_a_symbol_the_bundled_family_lacks_in_words_cascade` | The expected behavior stops holding: contents numbers measure a symbol the bundled family lacks in words cascade. |
| `equations_and_field_results_draw_a_character_their_face_lacks_in_the_next_face` | The expected behavior stops holding: equations and field results draw a character their face lacks in the next face. |
| `more_than_255_distinct_symbols_start_another_built_in_font` | The expected behavior stops holding: more than 255 distinct symbols start another built in font. |
| `ms_gothic_boxes_and_spaces_need_no_font` | The expected behavior stops holding: ms gothic boxes and spaces need no font. |
| `ms_gothic_text_takes_a_declared_fallback_which_measures_it` | The expected behavior stops holding: ms gothic text takes a declared fallback which measures it. |
| `ms_gothic_text_without_its_font_is_never_drawn_as_boxes` | The expected behavior stops holding: ms gothic text without its font is never drawn as boxes. |
| `nested_bullets_draw_with_the_built_in_font_when_their_fonts_are_missing` | The expected behavior stops holding: nested bullets draw with the built in font when their fonts are missing. |
| `note_marks_are_counted_as_each_section_numbers_them` | The expected behavior stops holding: note marks are counted as each section numbers them. |
| `note_marks_from_an_extreme_start_are_drawn_short` | The expected behavior stops holding: note marks from an extreme start are drawn short. |
| `one_character_running_on_in_another_look_is_drawn_in_that_look` | The expected behavior stops holding: one character running on in another look is drawn in that look. |
| `other_symbols_warn_and_extract_as_what_they_stand_for` | The expected behavior stops holding: other symbols warn and extract as what they stand for. |
| `the_aptos_of_a_package_with_no_styles_part_is_refused_or_falls_back_as_sans` | The expected behavior stops holding: the aptos of a package with no styles part is refused or falls back as sans. |
| `the_refusal_names_every_missing_face` | The expected behavior stops holding: the refusal names every missing face. |
| `the_refusal_names_the_faces_of_notes_and_their_marks` | The expected behavior stops holding: the refusal names the faces of notes and their marks. |
| `times_is_a_metric_alias_and_trusted_output_stays_capped` | The expected behavior stops holding: times is a metric alias and trusted output stays capped. |
| `u_1680_in_ms_gothic_is_white_space_with_ink` | The expected behavior stops holding: u 1680 in ms gothic is white space with ink. |
| `a_cff_font_embeds_as_opentype` | The expected behavior stops holding: a cff font embeds as opentype. |
| `a_face_is_one_resource_per_instance` | The expected behavior stops holding: a face is one resource per instance. |
| `a_face_that_may_not_be_subset_is_embedded_whole` | The expected behavior stops holding: a face that may not be subset is embedded whole. |
| `a_font_without_outlines_is_refused_as_such` | The expected behavior stops holding: a font without outlines is refused as such. |
| `a_glyph_the_face_lacks_is_refused` | The expected behavior stops holding: a glyph the face lacks is refused. |
| `a_space_and_a_no_break_space_sharing_a_glyph_extract_apart` | The expected behavior stops holding: a space and a no break space sharing a glyph extract apart. |
| `a_subset_holds_the_used_glyphs_and_their_components` | The expected behavior stops holding: a subset holds the used glyphs and their components. |
| `a_variable_face_that_may_not_be_subset_keeps_every_glyph` | The expected behavior stops holding: a variable face that may not be subset keeps every glyph. |
| `a_variation_axis_whose_range_misses_its_default_is_ignored` | The expected behavior stops holding: a variation axis whose range misses its default is ignored. |
| `a_whole_cid_keyed_cff_font_is_refused` | The expected behavior stops holding: a whole cid keyed cff font is refused. |
| `inter_instances_and_a_static_font_extract_as_written` | The expected behavior stops holding: inter instances and a static font extract as written. |
| `overlapping_tables_in_a_whole_collection_face_are_refused` | The expected behavior stops holding: overlapping tables in a whole collection face are refused. |
| `restricted_and_bitmap_only_fonts_are_refused` | The expected behavior stops holding: restricted and bitmap only fonts are refused. |
| `a_computed_field_with_charformat_is_refused_under_strict` | The expected behavior stops holding: a computed field with charformat is refused under strict. |
| `a_continuous_section_takes_its_margins_on_the_same_page` | The expected behavior stops holding: a continuous section takes its margins on the same page. |
| `a_custom_property_name_matches_in_any_case_past_ascii` | The expected behavior stops holding: a custom property name matches in any case past ascii. |
| `a_face_that_draws_only_blanks_or_no_slot_is_not_needed` | The expected behavior stops holding: a face that draws only blanks or no slot is not needed. |
| `a_face_with_any_surely_drawn_character_is_surely_needed` | The expected behavior stops holding: a face with any surely drawn character is surely needed. |
| `a_font_list_draws_in_its_alt_name_and_refuses_naming_what_to_supply` | The expected behavior stops holding: a font list draws in its alt name and refuses naming what to supply. |
| `a_font_only_a_footer_s_page_field_uses_is_warned_of` | The expected behavior stops holding: a font only a footer s page field uses is warned of. |
| `a_line_never_breaks_after_a_literal_u00ad` | The expected behavior stops holding: a line never breaks after a literal u00ad. |
| `a_literal_u00ad_is_a_hyphen_drawn_everywhere` | The expected behavior stops holding: a literal u00ad is a hyphen drawn everywhere. |
| `a_no_break_hyphen_is_a_hyphen_its_line_never_breaks_at` | The expected behavior stops holding: a no break hyphen is a hyphen its line never breaks at. |
| `a_note_mark_written_by_two_faces_is_possibly_drawn_in_each` | The expected behavior stops holding: a note mark written by two faces is possibly drawn in each. |
| `a_note_separator_counts_only_with_notes` | The expected behavior stops holding: a note separator counts only with notes. |
| `a_page_field_in_one_face_is_surely_drawn` | The expected behavior stops holding: a page field in one face is surely drawn. |
| `a_page_number_past_its_letters_or_numerals_is_written_as_word_writes_it` | The expected behavior stops holding: a page number past its letters or numerals is written as word writes it. |
| `a_page_reference_to_page_zero_in_numerals_is_refused_under_strict` | The expected behavior stops holding: a page reference to page zero in numerals is refused under strict. |
| `a_picture_beside_text_under_balanced_byte_widths_is_warned_of` | The expected behavior stops holding: a picture beside text under balanced byte widths is warned of. |
| `a_property_field_s_format_it_is_not_written_in_warns` | The expected behavior stops holding: a property field s format it is not written in warns. |
| `a_property_field_takes_its_case_switches` | The expected behavior stops holding: a property field takes its case switches. |
| `a_property_longer_than_4096_bytes_keeps_its_saved_result` | The expected behavior stops holding: a property longer than 4096 bytes keeps its saved result. |
| `a_property_reading_as_the_past_format_text_keeps_its_case` | The expected behavior stops holding: a property reading as the past format text keeps its case. |
| `a_property_the_body_does_not_show_is_not_checked_or_measured` | The expected behavior stops holding: a property the body does not show is not checked or measured. |
| `a_property_the_document_lacks_keeps_the_saved_result_and_warns` | The expected behavior stops holding: a property the document lacks keeps the saved result and warns. |
| `a_referenced_note_and_its_separator_are_surely_drawn_and_another_note_is_not` | The expected behavior stops holding: a referenced note and its separator are surely drawn and another note is not. |
| `a_soft_hyphen_breaks_justified_underlined_and_linked_lines` | The expected behavior stops holding: a soft hyphen breaks justified underlined and linked lines. |
| `a_soft_hyphen_in_a_field_value_breaks_its_line` | The expected behavior stops holding: a soft hyphen in a field value breaks its line. |
| `a_soft_hyphen_in_a_list_label_draws_nothing` | The expected behavior stops holding: a soft hyphen in a list label draws nothing. |
| `a_soft_hyphen_shows_only_where_its_line_breaks_at_it` | The expected behavior stops holding: a soft hyphen shows only where its line breaks at it. |
| `a_soft_hyphen_whose_hyphen_does_not_fit_is_no_break` | The expected behavior stops holding: a soft hyphen whose hyphen does not fit is no break. |
| `a_start_out_of_range_is_refused_under_strict` | The expected behavior stops holding: a start out of range is refused under strict. |
| `a_supplied_alt_name_draws_a_theme_font` | The expected behavior stops holding: a supplied alt name draws a theme font. |
| `a_supplied_font_of_the_documents_own_name_comes_before_its_alt_name` | The expected behavior stops holding: a supplied font of the documents own name comes before its alt name. |
| `a_symbol_word_s_cascade_draws_needs_no_program` | The expected behavior stops holding: a symbol word s cascade draws needs no program. |
| `a_tab_leader_and_a_soft_hyphen_are_possibly_drawn` | The expected behavior stops holding: a tab leader and a soft hyphen are possibly drawn. |
| `a_theme_font_is_read_through_its_alt_name_as_a_direct_one` | The expected behavior stops holding: a theme font is read through its alt name as a direct one. |
| `a_theme_font_list_with_no_alt_name_names_the_substitute_it_is_drawn_in` | The expected behavior stops holding: a theme font list with no alt name names the substitute it is drawn in. |
| `a_theme_font_with_no_alt_name_is_read_as_a_direct_one` | The expected behavior stops holding: a theme font with no alt name is read as a direct one. |
| `a_theme_run_of_only_spaces_leaves_a_direct_run_s_candidates` | The expected behavior stops holding: a theme run of only spaces leaves a direct run s candidates. |
| `a_title_page_or_alignment_starting_mid_page_is_warned_of` | The expected behavior stops holding: a title page or alignment starting mid page is warned of. |
| `a_warning_only_painting_earned_counts_each_character_painted` | The expected behavior stops holding: a warning only painting earned counts each character painted. |
| `a_warning_only_painting_earned_quotes_what_was_painted` | The expected behavior stops holding: a warning only painting earned quotes what was painted. |
| `an_alias_on_the_documents_own_name_comes_before_what_word_reads_it_as` | The expected behavior stops holding: an alias on the documents own name comes before what word reads it as. |
| `an_empty_paragraph_measured_by_a_fallback_is_reported` | The expected behavior stops holding: an empty paragraph measured by a fallback is reported. |
| `an_endnote_s_or_a_nested_property_field_is_warned_of` | The expected behavior stops holding: an endnote s or a nested property field is warned of. |
| `an_even_first_page_surely_shows_the_even_header` | The expected behavior stops holding: an even first page surely shows the even header. |
| `an_even_page_section_leaves_a_blank_odd_page` | The expected behavior stops holding: an even page section leaves a blank odd page. |
| `an_odd_page_section_leaves_a_blank_page_with_its_paper` | The expected behavior stops holding: an odd page section leaves a blank page with its paper. |
| `an_unmeasured_body_property_field_shows_the_current_property_and_warns` | The expected behavior stops holding: an unmeasured body property field shows the current property and warns. |
| `body_property_fields_keep_their_saved_results` | The expected behavior stops holding: body property fields keep their saved results. |
| `docproperty_reads_a_built_in_name_never_a_custom_property` | The expected behavior stops holding: docproperty reads a built in name never a custom property. |
| `each_section_s_pages_take_its_paper_and_its_stories` | The expected behavior stops holding: each section s pages take its paper and its stories. |
| `every_fixture_font_draws_a_no_break_hyphen` | The expected behavior stops holding: every fixture font draws a no break hyphen. |
| `header_property_fields_show_the_current_properties_and_footnotes_the_saved` | The expected behavior stops holding: header property fields show the current properties and footnotes the saved. |
| `links_and_the_outline_use_each_page_s_own_height` | The expected behavior stops holding: links and the outline use each page s own height. |
| `list_and_converted_font_names_need_the_family_word_draws` | The expected behavior stops holding: list and converted font names need the family word draws. |
| `only_the_first_page_s_header_is_surely_shown` | The expected behavior stops holding: only the first page s header is surely shown. |
| `roman_front_matter_then_arabic_from_one` | The expected behavior stops holding: roman front matter then arabic from one. |
| `spaces_in_a_bundled_face_need_no_program` | The expected behavior stops holding: spaces in a bundled face need no program. |
| `the_property_text_one_document_shows_is_bounded` | The expected behavior stops holding: the property text one document shows is bounded. |
| `title_and_even_headers_carry_into_the_next_section` | The expected behavior stops holding: title and even headers carry into the next section. |
| `used_fonts_lists_every_face_a_pdf_asks_for` | The expected behavior stops holding: used fonts lists every face a pdf asks for. |
| `used_fonts_lists_the_stories_and_notes_too` | The expected behavior stops holding: used fonts lists the stories and notes too. |
| `used_fonts_name_the_families_word_tries_for_a_name_in_its_order` | The expected behavior stops holding: used fonts name the families word tries for a name in its order. |
| `word_s_error_text_needs_its_characters_only_where_it_is_shown` | The expected behavior stops holding: word s error text needs its characters only where it is shown. |
| `a_damaged_ancillary_chunk_is_skipped_and_a_critical_one_refused` | The expected behavior stops holding: a damaged ancillary chunk is skipped and a critical one refused. |
| `a_damaged_gif_is_a_typed_error` | The expected behavior stops holding: a damaged gif is a typed error. |
| `a_damaged_png_is_a_typed_error` | The expected behavior stops holding: a damaged png is a typed error. |
| `a_gif_with_an_empty_logical_screen_takes_its_frame_size` | The expected behavior stops holding: a gif with an empty logical screen takes its frame size. |
| `a_hostile_header_with_trusted_limits_fails_on_its_data` | The expected behavior stops holding: a hostile header with trusted limits fails on its data. |
| `a_jpeg_needs_its_components_and_scan_data` | The expected behavior stops holding: a jpeg needs its components and scan data. |
| `a_passed_through_palette_index_must_be_in_the_palette` | The expected behavior stops holding: a passed through palette index must be in the palette. |
| `a_passed_through_png_keeps_its_compressed_data` | The expected behavior stops holding: a passed through png keeps its compressed data. |
| `a_picture_too_wide_to_reduce_is_refused_from_its_header` | The expected behavior stops holding: a picture too wide to reduce is refused from its header. |
| `a_png_profile_or_animation_is_reported` | The expected behavior stops holding: a png profile or animation is reported. |
| `a_png_row_past_the_row_cap_is_unsupported` | The expected behavior stops holding: a png row past the row cap is unsupported. |
| `a_profiled_jpeg_warns_and_is_drawn_without_its_profile` | The expected behavior stops holding: a profiled jpeg warns and is drawn without its profile. |
| `a_reduced_picture_halves_exactly` | The expected behavior stops holding: a reduced picture halves exactly. |
| `a_tall_picture_is_reduced_down_its_rows` | The expected behavior stops holding: a tall picture is reduced down its rows. |
| `a_transparent_logo_png_keeps_its_edges` | The expected behavior stops holding: a transparent logo png keeps its edges. |
| `adobe_cmyk_and_ycck_jpegs_are_passed_through_with_inverted_decode` | The expected behavior stops holding: adobe cmyk and ycck jpegs are passed through with inverted decode. |
| `an_animated_gif_is_its_first_frame_with_a_warning` | The expected behavior stops holding: an animated gif is its first frame with a warning. |
| `an_rgba_png_with_every_pixel_opaque_has_no_mask` | The expected behavior stops holding: an rgba png with every pixel opaque has no mask. |
| `bit_field_masks_must_be_separate_runs` | The expected behavior stops holding: bit field masks must be separate runs. |
| `bmps_decode_bottom_up_and_top_down_at_every_depth` | The expected behavior stops holding: bmps decode bottom up and top down at every depth. |
| `bytes_after_the_zlib_stream_stay_out_of_the_pdf` | The expected behavior stops holding: bytes after the zlib stream stay out of the pdf. |
| `compressed_and_16_bit_bmps_are_unsupported` | The expected behavior stops holding: compressed and 16 bit bmps are unsupported. |
| `damaged_images_never_panic` | Damaged image data returns an internal error instead of a supported refusal. |
| `damaged_png_rows_never_panic` | A malformed PNG row returns an internal error instead of a supported refusal. |
| `decoded_planes_grow_with_the_data_not_the_header` | The expected behavior stops holding: decoded planes grow with the data not the header. |
| `each_part_is_one_xobject_and_the_document_budget_spans_them` | The expected behavior stops holding: each part is one xobject and the document budget spans them. |
| `every_png_colour_type_and_depth_decodes_or_passes_through` | The expected behavior stops holding: every png colour type and depth decodes or passes through. |
| `gif_decoding_stops_at_the_frame_last_pixel` | The expected behavior stops holding: gif decoding stops at the frame last pixel. |
| `gifs_decode_with_their_palette_interlace_and_transparency` | The expected behavior stops holding: gifs decode with their palette interlace and transparency. |
| `grey_rgb_and_progressive_jpegs_pass_through` | The expected behavior stops holding: grey rgb and progressive jpegs pass through. |
| `huge_dimensions_hit_the_budget_before_any_allocation` | The expected behavior stops holding: huge dimensions hit the budget before any allocation. |
| `jpegs_the_engine_does_not_draw_are_refused_as_unsupported` | The expected behavior stops holding: jpegs the engine does not draw are refused as unsupported. |
| `passed_through_png_data_must_end_with_the_last_row` | The expected behavior stops holding: passed through png data must end with the last row. |
| `pictures_over_the_budget_are_reduced_by_area_averaging` | The expected behavior stops holding: pictures over the budget are reduced by area averaging. |
| `pictures_past_four_times_the_budget_or_not_reducible_are_refused` | The expected behavior stops holding: pictures past four times the budget or not reducible are refused. |
| `png_transparency_becomes_a_soft_mask` | The expected behavior stops holding: png transparency becomes a soft mask. |
| `truncated_files_are_typed_errors_at_every_length` | The expected behavior stops holding: truncated files are typed errors at every length. |
| `a_deeper_heading_after_a_skip_and_a_shallower_one_after_it` | The expected behavior stops holding: a deeper heading after a skip and a shallower one after it. |
| `a_hyperlink_field_to_a_hash_name_goes_to_the_bookmark` | The expected behavior stops holding: a hyperlink field to a hash name goes to the bookmark. |
| `a_link_finds_its_bookmark_in_any_case_or_is_dropped_with_a_warning` | The expected behavior stops holding: a link finds its bookmark in any case or is dropped with a warning. |
| `a_link_going_on_to_the_next_line_reaches_the_margin_as_in_word` | The expected behavior stops holding: a link going on to the next line reaches the margin as in word. |
| `a_link_in_a_box_or_with_decorations_covers_its_text` | The expected behavior stops holding: a link in a box or with decorations covers its text. |
| `a_link_in_a_cell_covers_its_text_where_the_grid_puts_it` | The expected behavior stops holding: a link in a cell covers its text where the grid puts it. |
| `a_link_of_only_a_tab_covers_the_tab` | The expected behavior stops holding: a link of only a tab covers the tab. |
| `a_link_on_a_justified_line_covers_its_widened_spaces` | The expected behavior stops holding: a link on a justified line covers its widened spaces. |
| `a_link_only_navigation_drops_is_reported_and_refused_by_strict` | The expected behavior stops holding: a link only navigation drops is reported and refused by strict. |
| `a_page_beyond_the_document_is_an_internal_error` | The expected behavior stops holding: a page beyond the document is an internal error. |
| `a_repeated_header_row_s_link_is_counted_once` | The expected behavior stops holding: a repeated header row s link is counted once. |
| `a_wrapped_link_has_an_annotation_per_line_over_its_whole_text` | The expected behavior stops holding: a wrapped link has an annotation per line over its whole text. |
| `a_wrapped_link_s_lines_before_its_last_reach_the_margin` | The expected behavior stops holding: a wrapped link s lines before its last reach the margin. |
| `a_wrapped_link_with_overlapping_boxes_is_one_rect_per_line` | The expected behavior stops holding: a wrapped link with overlapping boxes is one rect per line. |
| `bookmarks_outside_paragraphs_go_to_the_next_paragraph` | The expected behavior stops holding: bookmarks outside paragraphs go to the next paragraph. |
| `contents_fields_jump_to_their_toc_bookmarks` | The expected behavior stops holding: contents fields jump to their toc bookmarks. |
| `destination_names_are_ascii_so_every_reader_sorts_them_alike` | The expected behavior stops holding: destination names are ascii so every reader sorts them alike. |
| `destinations_are_a_sorted_name_tree_whose_first_entry_wins` | The expected behavior stops holding: destinations are a sorted name tree whose first entry wins. |
| `every_other_scheme_is_skipped_and_never_becomes_an_action` | The expected behavior stops holding: every other scheme is skipped and never becomes an action. |
| `every_showcase_link_lands_on_its_text_and_resolves` | The expected behavior stops holding: every showcase link lands on its text and resolves. |
| `footnotes_hold_destinations_and_links_but_no_headings` | The expected behavior stops holding: footnotes hold destinations and links but no headings. |
| `link_rects_are_word_s` | The expected behavior stops holding: link rects are word s. |
| `links_and_the_outline_can_be_left_out` | The expected behavior stops holding: links and the outline can be left out. |
| `links_go_to_their_uris_and_destination_pages` | The expected behavior stops holding: links go to their uris and destination pages. |
| `many_destinations_split_into_leaves_with_limits` | The expected behavior stops holding: many destinations split into leaves with limits. |
| `no_navigation_adds_nothing_to_the_catalog` | The expected behavior stops holding: no navigation adds nothing to the catalog. |
| `parts_of_a_link_merge_only_on_one_line_when_they_touch` | The expected behavior stops holding: parts of a link merge only on one line when they touch. |
| `qpdf_accepts_links_and_the_outline` | The expected behavior stops holding: qpdf accepts links and the outline. |
| `the_new_codes_are_registered` | The expected behavior stops holding: the new codes are registered. |
| `the_outline_and_destinations_run_across_sections` | The expected behavior stops holding: the outline and destinations run across sections. |
| `the_outline_nests_headings_whatever_levels_they_skip` | The expected behavior stops holding: the outline nests headings whatever levels they skip. |
| `the_showcase_outline_is_its_heading_tree` | The expected behavior stops holding: the showcase outline is its heading tree. |
| `titles_are_utf16_when_not_ascii_and_have_no_controls` | The expected behavior stops holding: titles are utf16 when not ascii and have no controls. |
| `top_goes_to_page_one_and_a_missing_bookmark_warns_with_no_link` | The expected behavior stops holding: top goes to page one and a missing bookmark warns with no link. |
| `top_goes_to_page_one_s_text_area_without_a_bookmark` | The expected behavior stops holding: top goes to page one s text area without a bookmark. |
| `uris_are_seven_bit_ascii` | The expected behavior stops holding: uris are seven bit ascii. |
| `a_continuation_separator_after_a_tab_is_drawn_as_in_word` | The expected behavior stops holding: a continuation separator after a tab is drawn as in word. |
| `a_continuation_separator_is_drawn_and_counted_as_in_word` | The expected behavior stops holding: a continuation separator is drawn and counted as in word. |
| `a_continuation_separator_spaced_unlike_the_separator_warns_where_unmeasured` | The expected behavior stops holding: a continuation separator spaced unlike the separator warns where unmeasured. |
| `a_continuation_separator_takes_the_separator_s_spacing_as_in_word` | The expected behavior stops holding: a continuation separator takes the separator s spacing as in word. |
| `a_footnote_going_on_below_mode_15_warns_of_what_was_not_measured` | The expected behavior stops holding: a footnote going on below mode 15 warns of what was not measured. |
| `a_listed_separator_s_inherited_spacing_counts_as_in_word` | The expected behavior stops holding: a listed separator s inherited spacing counts as in word. |
| `a_long_note_is_drawn_where_word_draws_it` | The expected behavior stops holding: a long note is drawn where word draws it. |
| `a_note_going_on_at_a_section_s_end_is_finished_as_in_word` | The expected behavior stops holding: a note going on at a section s end is finished as in word. |
| `a_note_going_on_leaves_room_for_the_continuation_notice` | The expected behavior stops holding: a note going on leaves room for the continuation notice. |
| `a_note_whose_table_would_go_on_is_refused` | The expected behavior stops holding: a note whose table would go on is refused. |
| `a_separator_s_spacing_places_its_rule_as_in_word` | The expected behavior stops holding: a separator s spacing places its rule as in word. |
| `a_tab_aligns_the_separator_after_it` | The expected behavior stops holding: a tab aligns the separator after it. |
| `an_aligned_separator_is_placed_by_its_alignment` | The expected behavior stops holding: an aligned separator is placed by its alignment. |
| `an_endnote_above_footnotes_warns` | The expected behavior stops holding: an endnote above footnotes warns. |
| `an_unlisted_note_split_that_was_not_measured_warns` | The expected behavior stops holding: an unlisted note split that was not measured warns. |
| `an_unlisted_separator_s_own_spacing_warns_where_unmeasured` | The expected behavior stops holding: an unlisted separator s own spacing warns where unmeasured. |
| `an_unlisted_separator_s_spacing_takes_no_room_above_a_note_going_on` | The expected behavior stops holding: an unlisted separator s spacing takes no room above a note going on. |
| `below_mode_15_body_text_above_a_note_going_on_warns` | The expected behavior stops holding: below mode 15 body text above a note going on warns. |
| `below_mode_15_space_after_above_listed_footnotes_warns` | The expected behavior stops holding: below mode 15 space after above listed footnotes warns. |
| `endnotes_going_on_move_down_under_their_continuation_separator` | The expected behavior stops holding: endnotes going on move down under their continuation separator. |
| `notes_drawn_otherwise_are_reported` | The expected behavior stops holding: notes drawn otherwise are reported. |
| `space_after_above_a_note_going_on_is_kept_only_where_measured` | The expected behavior stops holding: space after above a note going on is kept only where measured. |
| `strict_draws_a_footnote_and_an_endnote` | The expected behavior stops holding: strict draws a footnote and an endnote. |
| `text_after_a_separator_follows_its_rule` | The expected behavior stops holding: text after a separator follows its rule. |
| `the_rule_is_as_thick_as_its_run_s_strikeout_on_word_s_grid` | The expected behavior stops holding: the rule is as thick as its run s strikeout on word s grid. |
| `unmeasured_endnotes_going_on_warn` | The expected behavior stops holding: unmeasured endnotes going on warn. |
| `unmeasured_separator_placements_warn` | The expected behavior stops holding: unmeasured separator placements warn. |
| `a_chart_is_drawn_from_its_picture_fallback` | The expected behavior stops holding: a chart is drawn from its picture fallback. |
| `a_crop_showing_almost_nothing_draws_nothing_and_fails_nothing` | The expected behavior stops holding: a crop showing almost nothing draws nothing and fails nothing. |
| `a_flipped_text_box_is_skipped` | The expected behavior stops holding: a flipped text box is skipped. |
| `a_font_only_a_header_s_text_box_uses_must_be_given` | The expected behavior stops holding: a font only a header s text box uses must be given. |
| `a_footer_paragraph_anchor_takes_the_footer_paragraph_s_top` | The expected behavior stops holding: a footer paragraph anchor takes the footer paragraph s top. |
| `a_footer_s_text_box_is_drawn_in_its_frame` | The expected behavior stops holding: a footer s text box is drawn in its frame. |
| `a_footnote_picture_reads_its_own_part_s_relationships` | The expected behavior stops holding: a footnote picture reads its own part s relationships. |
| `a_header_s_anchors_count_toward_the_content_cap` | The expected behavior stops holding: a header s anchors count toward the content cap. |
| `a_header_s_and_footer_s_wrapping_logos_take_room_from_the_body` | The expected behavior stops holding: a header s and footer s wrapping logos take room from the body. |
| `a_header_s_object_is_moved_onto_the_page_only_when_it_takes_room` | The expected behavior stops holding: a header s object is moved onto the page only when it takes room. |
| `a_header_s_text_box_counts_the_pages_and_warns_of_an_unplaced_reference` | The expected behavior stops holding: a header s text box counts the pages and warns of an unplaced reference. |
| `a_header_s_text_box_is_laid_out_in_its_frame` | The expected behavior stops holding: a header s text box is laid out in its frame. |
| `a_header_s_text_box_shows_each_page_s_number` | The expected behavior stops holding: a header s text box shows each page s number. |
| `a_mode_15_footer_s_line_starts_below_its_logo_which_grows_it_up` | The expected behavior stops holding: a mode 15 footer s line starts below its logo which grows it up. |
| `a_mode_15_header_s_line_starts_below_its_logo_which_stays` | The expected behavior stops holding: a mode 15 header s line starts below its logo which stays. |
| `a_package_with_no_styles_part_is_kerned_as_word_kerns_it` | The expected behavior stops holding: a package with no styles part is kerned as word kerns it. |
| `a_paragraph_anchor_follows_its_paragraph_down_a_centred_page` | The expected behavior stops holding: a paragraph anchor follows its paragraph down a centred page. |
| `a_picture_from_the_margin_is_drawn_below_a_long_header` | The expected behavior stops holding: a picture from the margin is drawn below a long header. |
| `a_picture_in_a_centred_cell_sits_on_its_line_there` | The expected behavior stops holding: a picture in a centred cell sits on its line there. |
| `a_picture_over_the_budget_is_reduced_with_a_note_strict_allows` | The expected behavior stops holding: a picture over the budget is reduced with a note strict allows. |
| `a_repeated_logo_is_one_xobject` | The expected behavior stops holding: a repeated logo is one xobject. |
| `a_shaded_box_covers_a_behind_text_picture_and_text_covers_the_box` | The expected behavior stops holding: a shaded box covers a behind text picture and text covers the box. |
| `a_text_box_clips_its_text_and_picture_and_sits_in_its_layer` | The expected behavior stops holding: a text box clips its text and picture and sits in its layer. |
| `a_title_page_background_covers_the_first_page_behind_its_text` | The expected behavior stops holding: a title page background covers the first page behind its text. |
| `an_anchor_is_drawn_with_the_line_that_holds_it` | The expected behavior stops holding: an anchor is drawn with the line that holds it. |
| `an_inline_box_holds_the_effect_extent_around_the_picture` | The expected behavior stops holding: an inline box holds the effect extent around the picture. |
| `an_inline_picture_sits_on_its_line_baseline_at_its_extent` | The expected behavior stops holding: an inline picture sits on its line baseline at its extent. |
| `an_over_full_box_starts_at_its_top_as_word_draws_it` | The expected behavior stops holding: an over full box starts at its top as word draws it. |
| `an_oversized_footer_picture_is_left_out_in_compatibility_mode` | The expected behavior stops holding: an oversized footer picture is left out in compatibility mode. |
| `anchored_pictures_are_placed_against_each_frame` | The expected behavior stops holding: anchored pictures are placed against each frame. |
| `anchored_pictures_follow_their_paragraph_line_and_character` | The expected behavior stops holding: anchored pictures follow their paragraph line and character. |
| `automatic_text_on_a_dark_box_fill_is_white_as_word_draws_it` | The expected behavior stops holding: automatic text on a dark box fill is white as word draws it. |
| `converted_markdown_and_html_pictures_are_drawn_on_their_lines` | The expected behavior stops holding: converted markdown and html pictures are drawn on their lines. |
| `crop_rotation_and_flips_follow_the_picture_properties` | The expected behavior stops holding: crop rotation and flips follow the picture properties. |
| `inside_and_outside_follow_the_number_the_page_shows` | The expected behavior stops holding: inside and outside follow the number the page shows. |
| `layers_put_behind_text_under_it_and_order_by_relative_height` | The expected behavior stops holding: layers put behind text under it and order by relative height. |
| `pictures_are_held_to_the_pixel_budgets` | The expected behavior stops holding: pictures are held to the pixel budgets. |
| `pictures_follow_their_cell_and_are_clipped_to_an_exact_line` | The expected behavior stops holding: pictures follow their cell and are clipped to an exact line. |
| `the_cover_page_draws_its_logo_centred_on_its_line` | The expected behavior stops holding: the cover page draws its logo centred on its line. |
| `the_letterhead_draws_its_first_page_logo_where_anchored_and_later_ones_in_the_header` | The expected behavior stops holding: the letterhead draws its first page logo where anchored and later ones in the header. |
| `unmeasured_cell_placements_and_balanced_widths_are_warned_of` | The expected behavior stops holding: unmeasured cell placements and balanced widths are warned of. |
| `what_a_picture_cannot_draw_is_a_placeholder_with_a_warning` | The expected behavior stops holding: what a picture cannot draw is a placeholder with a warning. |
| `a_bar_border_is_reported_and_between_is_drawn` | The expected behavior stops holding: a bar border is reported and between is drawn. |
| `a_converted_document_is_only_not_yet_drawn` | The expected behavior stops holding: a converted document is only not yet drawn. |
| `a_deleted_equation_is_not_reported` | The expected behavior stops holding: a deleted equation is not reported. |
| `a_header_s_text_box_layout_cannot_draw_as_word_does_is_skipped` | The expected behavior stops holding: a header s text box layout cannot draw as word does is skipped. |
| `a_header_s_text_box_without_wrapping_is_drawn_and_others_are_skipped` | The expected behavior stops holding: a header s text box without wrapping is drawn and others are skipped. |
| `a_link_on_a_shape_in_a_vml_group_is_checked` | The expected behavior stops holding: a link on a shape in a vml group is checked. |
| `a_note_reference_in_a_header_is_reported` | The expected behavior stops holding: a note reference in a header is reported. |
| `a_note_referenced_only_from_a_note_refuses` | The expected behavior stops holding: a note referenced only from a note refuses. |
| `a_style_border_survives_another_edge_cleared` | The expected behavior stops holding: a style border survives another edge cleared. |
| `a_vml_picture_naming_no_part_is_not_yet_drawn` | The expected behavior stops holding: a vml picture naming no part is not yet drawn. |
| `a_vml_rule_holding_a_text_box_or_picture_counts_as_them` | The expected behavior stops holding: a vml rule holding a text box or picture counts as them. |
| `book_fold_printing_is_reported` | The expected behavior stops holding: book fold printing is reported. |
| `constructs_set_through_styles_are_reported` | The expected behavior stops holding: constructs set through styles are reported. |
| `constructs_word_draws_are_not_skipped_silently` | The expected behavior stops holding: constructs word draws are not skipped silently. |
| `contents_fields_are_drawn_and_mirrored_indents_are_ignored` | The expected behavior stops holding: contents fields are drawn and mirrored indents are ignored. |
| `conversions_that_keep_a_template_s_sections_report_only_its_content` | The expected behavior stops holding: conversions that keep a template s sections report only its content. |
| `diagonal_cell_borders_and_patterned_cell_shading_are_reported` | The expected behavior stops holding: diagonal cell borders and patterned cell shading are reported. |
| `each_fixture_reports_its_code_and_count` | The expected behavior stops holding: each fixture reports its code and count. |
| `equations_are_counted_located_and_quoted_as_their_linear_text` | The expected behavior stops holding: equations are counted located and quoted as their linear text. |
| `errors_without_details_keep_their_json` | The expected behavior stops holding: errors without details keep their json. |
| `every_code_has_a_fixture` | The expected behavior stops holding: every code has a fixture. |
| `fields_and_drawing_links_are_classified` | The expected behavior stops holding: fields and drawing links are classified. |
| `layout_reports_a_header_s_wrap_outside_a_table` | The expected behavior stops holding: layout reports a header s wrap outside a table. |
| `many_pictures_and_links_scan_in_linear_time` | The expected behavior stops holding: many pictures and links scan in linear time. |
| `not_yet_drawn_refuses_even_without_strict` | The expected behavior stops holding: not yet drawn refuses even without strict. |
| `notes_the_layout_cannot_place_refuse_even_without_strict` | The expected behavior stops holding: notes the layout cannot place refuse even without strict. |
| `only_a_footer_frame_beside_its_lines_is_placed` | The expected behavior stops holding: only a footer frame beside its lines is placed. |
| `only_justified_vertical_page_alignment_is_reported` | The expected behavior stops holding: only justified vertical page alignment is reported. |
| `paragraph_boxes_in_bands_and_the_last_row_are_reported` | The expected behavior stops holding: paragraph boxes in bands and the last row are reported. |
| `preflight_reads_footer_frames_as_layout_does` | The expected behavior stops holding: preflight reads footer frames as layout does. |
| `redact_keeps_codes_and_counts_only` | The expected behavior stops holding: redact keeps codes and counts only. |
| `row_shading_vml_links_and_computed_hyperlinks_are_checked` | The expected behavior stops holding: row shading vml links and computed hyperlinks are checked. |
| `run_decorations_and_fills_are_drawn` | The expected behavior stops holding: run decorations and fills are drawn. |
| `scripts_that_need_shaping_are_flagged` | The expected behavior stops holding: scripts that need shaping are flagged. |
| `soft_hyphens_section_breaks_and_header_text_are_drawn` | The expected behavior stops holding: soft hyphens section breaks and header text are drawn. |
| `strict_refuses_a_linearized_equation` | The expected behavior stops holding: strict refuses a linearized equation. |
| `strict_refuses_any_warning_and_changes_nothing` | The expected behavior stops holding: strict refuses any warning and changes nothing. |
| `styles_without_document_defaults_and_a_theme_without_styles_are_not_reported` | The expected behavior stops holding: styles without document defaults and a theme without styles are not reported. |
| `table_layout_features_the_pdf_ignores_are_reported` | The expected behavior stops holding: table layout features the pdf ignores are reported. |
| `text_box_and_link_scheme_messages_quote_the_input` | The expected behavior stops holding: text box and link scheme messages quote the input. |
| `text_links_are_drawn_and_picture_links_are_not_yet` | The expected behavior stops holding: text links are drawn and picture links are not yet. |
| `the_converters_own_styles_are_drawn` | The expected behavior stops holding: the converters own styles are drawn. |
| `the_vml_horizontal_rule_is_not_a_shape` | The expected behavior stops holding: the vml horizontal rule is not a shape. |
| `a_break_between_rows_closes_and_opens_the_table_with_its_own_borders` | The expected behavior stops holding: a break between rows closes and opens the table with its own borders. |
| `a_cell_paragraph_fills_to_its_side_lines_and_not_above_a_between_line` | The expected behavior stops holding: a cell paragraph fills to its side lines and not above a between line. |
| `a_cell_paragraphs_box_is_clipped_to_its_cell` | The expected behavior stops holding: a cell paragraphs box is clipped to its cell. |
| `a_cell_paragraphs_shading_and_border_are_drawn_inside_the_cell_margins` | The expected behavior stops holding: a cell paragraphs shading and border are drawn inside the cell margins. |
| `a_deleted_cell_lets_the_rest_of_its_row_move_left_keeping_their_widths` | The expected behavior stops holding: a deleted cell lets the rest of its row move left keeping their widths. |
| `a_deleted_column_leaves_the_grid` | The expected behavior stops holding: a deleted column leaves the grid. |
| `a_deleted_header_row_is_not_repeated` | The expected behavior stops holding: a deleted header row is not repeated. |
| `a_deleted_row_vanishes_from_the_start_middle_and_end_of_its_table` | The expected behavior stops holding: a deleted row vanishes from the start middle and end of its table. |
| `a_deleted_rows_and_cells_bookmarks_go_to_the_next_paragraph` | The expected behavior stops holding: a deleted rows and cells bookmarks go to the next paragraph. |
| `a_deleted_rows_and_cells_borders_and_shading_are_not_reported` | The expected behavior stops holding: a deleted rows and cells borders and shading are not reported. |
| `a_double_meeting_an_unlike_border_warns` | The expected behavior stops holding: a double meeting an unlike border warns. |
| `a_header_merge_running_below_a_repeated_header_warns` | The expected behavior stops holding: a header merge running below a repeated header warns. |
| `a_header_row_is_painted_again_on_every_page_the_table_reaches` | The expected behavior stops holding: a header row is painted again on every page the table reaches. |
| `a_merge_whose_first_row_is_deleted_starts_at_the_next` | The expected behavior stops holding: a merge whose first row is deleted starts at the next. |
| `a_merged_cell_keeps_its_fill_across_a_page_and_no_line_inside` | The expected behavior stops holding: a merged cell keeps its fill across a page and no line inside. |
| `a_moved_row_shows_only_where_it_moved_to` | The expected behavior stops holding: a moved row shows only where it moved to. |
| `a_nested_table_is_drawn_in_its_cell_over_the_cells_fill` | The expected behavior stops holding: a nested table is drawn in its cell over the cells fill. |
| `a_nested_table_keeps_a_set_width_and_an_automatic_one_shrinks` | The expected behavior stops holding: a nested table keeps a set width and an automatic one shrinks. |
| `a_page_break_beside_a_merged_cells_hanging_line_warns` | The expected behavior stops holding: a page break beside a merged cells hanging line warns. |
| `a_paragraphs_border_or_shading_in_a_cell_is_reported` | The expected behavior stops holding: a paragraphs border or shading in a cell is reported. |
| `a_right_aligned_tables_right_line_ends_on_the_margin` | The expected behavior stops holding: a right aligned tables right line ends on the margin. |
| `a_row_cut_by_the_page_shows_the_tables_bottom_and_top_at_the_seam` | The expected behavior stops holding: a row cut by the page shows the tables bottom and top at the seam. |
| `a_row_cut_under_a_repeated_header_has_no_table_top_border_and_closes_after_its_text` | The expected behavior stops holding: a row cut under a repeated header has no table top border and closes after its text. |
| `a_row_of_deleted_cells_vanishes` | The expected behavior stops holding: a row of deleted cells vanishes. |
| `a_running_merge_left_no_line_warns` | The expected behavior stops holding: a running merge left no line warns. |
| `a_shaded_header_paragraphs_fill_is_under_its_text` | The expected behavior stops holding: a shaded header paragraphs fill is under its text. |
| `a_split_row_warns_only_when_its_nested_aligned_merge_is_cut` | The expected behavior stops holding: a split row warns only when its nested aligned merge is cut. |
| `a_split_set_height_row_warns_only_past_the_bottom_margin` | The expected behavior stops holding: a split set height row warns only past the bottom margin. |
| `a_style_drawn_as_a_single_line_is_reported` | The expected behavior stops holding: a style drawn as a single line is reported. |
| `a_table_whose_every_row_is_deleted_vanishes_nested_or_not` | The expected behavior stops holding: a table whose every row is deleted vanishes nested or not. |
| `a_tables_fill_in_a_header_is_under_the_headers_text` | The expected behavior stops holding: a tables fill in a header is under the headers text. |
| `a_tall_first_line_of_a_merge_does_not_stretch_its_first_row` | The expected behavior stops holding: a tall first line of a merge does not stretch its first row. |
| `a_zero_size_vertical_border_is_centred_on_its_grid_line` | The expected behavior stops holding: a zero size vertical border is centred on its grid line. |
| `an_aligned_merge_across_a_page_warns_only_when_word_was_not_measured` | The expected behavior stops holding: an aligned merge across a page warns only when word was not measured. |
| `an_inserted_row_is_kept` | The expected behavior stops holding: an inserted row is kept. |
| `cell_fills_are_behind_the_text_and_the_lines_over_it` | The expected behavior stops holding: cell fills are behind the text and the lines over it. |
| `cells_past_the_grid_after_a_deleted_one_follow_by_count` | The expected behavior stops holding: cells past the grid after a deleted one follow by count. |
| `every_border_style_is_drawn_on_its_side_of_the_grid_line` | The expected behavior stops holding: every border style is drawn on its side of the grid line. |
| `every_leading_header_row_takes_the_first_rows_look` | The expected behavior stops holding: every leading header row takes the first rows look. |
| `inner_and_right_lines_sit_half_the_left_border_right_of_their_grid_lines` | The expected behavior stops holding: inner and right lines sit half the left border right of their grid lines. |
| `no_closing_border_crosses_a_merges_hanging_line_or_a_cut_last_row` | The expected behavior stops holding: no closing border crosses a merges hanging line or a cut last row. |
| `spans_and_row_exceptions_draw_their_own_lines_and_text_reads_cell_by_cell` | The expected behavior stops holding: spans and row exceptions draw their own lines and text reads cell by cell. |
| `text_below_an_exact_height_row_warns` | The expected behavior stops holding: text below an exact height row warns. |
| `the_content_cap_counts_border_bytes_as_they_are_written` | The expected behavior stops holding: the content cap counts border bytes as they are written. |
| `the_content_cap_counts_the_table_layer` | The expected behavior stops holding: the content cap counts the table layer. |
| `two_doubles_open_into_each_other_where_they_meet` | The expected behavior stops holding: two doubles open into each other where they meet. |
| `two_hundred_aligned_merges_break_as_at_the_top_and_warn_where_unmeasured` | The expected behavior stops holding: two hundred aligned merges break as at the top and warn where unmeasured. |
| `a_bar_tab_is_a_rule_and_not_a_stop` | The expected behavior stops holding: a bar tab is a rule and not a stop. |
| `a_broken_link_after_a_page_number_is_counted_once_on_every_page` | The expected behavior stops holding: a broken link after a page number is counted once on every page. |
| `a_broken_link_in_a_header_and_a_footer_with_a_field_is_counted_once_each` | The expected behavior stops holding: a broken link in a header and a footer with a field is counted once each. |
| `a_cell_mark_taller_than_its_text_leaves_the_difference_unfilled` | The expected behavior stops holding: a cell mark taller than its text leaves the difference unfilled. |
| `a_decimal_tab_aligns_the_point` | The expected behavior stops holding: a decimal tab aligns the point. |
| `a_footer_that_wraps_at_ten_pages_is_drawn_on_all_ten` | The expected behavior stops holding: a footer that wraps at ten pages is drawn on all ten. |
| `a_header_no_page_shows_is_not_checked` | The expected behavior stops holding: a header no page shows is not checked. |
| `a_heavy_leader_is_a_plain_underscore_and_its_face_must_be_supplied` | The expected behavior stops holding: a heavy leader is a plain underscore and its face must be supplied. |
| `a_justified_line_ending_in_a_break_is_spread` | The expected behavior stops holding: a justified line ending in a break is spread. |
| `a_label_aligns_on_the_first_line_indent` | The expected behavior stops holding: a label aligns on the first line indent. |
| `a_layout_warning_the_preflight_gave_in_another_story_adds_its_story` | The expected behavior stops holding: a layout warning the preflight gave in another story adds its story. |
| `a_letter_list_starting_at_its_second_level_keeps_its_first_letter` | The expected behavior stops holding: a letter list starting at its second level keeps its first letter. |
| `a_ligature_is_drawn_once_and_reads_back_as_its_letters` | The expected behavior stops holding: a ligature is drawn once and reads back as its letters. |
| `a_list_label_at_an_extreme_start_stays_short` | The expected behavior stops holding: a list label at an extreme start stays short. |
| `a_list_label_past_its_format_starts_over_as_in_word` | The expected behavior stops holding: a list label past its format starts over as in word. |
| `a_locked_page_number_in_a_header_or_footer_is_computed` | The expected behavior stops holding: a locked page number in a header or footer is computed. |
| `a_missing_font_program_refuses_naming_every_family_and_style` | The expected behavior stops holding: a missing font program refuses naming every family and style. |
| `a_mixed_size_underline_is_one_line_near_words` | The expected behavior stops holding: a mixed size underline is one line near words. |
| `a_note_whose_table_goes_on_is_refused` | The expected behavior stops holding: a note whose table goes on is refused. |
| `a_page_field_and_a_bookmark_take_the_page_of_their_line` | The expected behavior stops holding: a page field and a bookmark take the page of their line. |
| `a_shown_footer_and_a_page_field_s_value_refuse_a_family_without_a_program` | The expected behavior stops holding: a shown footer and a page field s value refuse a family without a program. |
| `a_synthesized_bold_is_measured_wider` | The expected behavior stops holding: a synthesized bold is measured wider. |
| `a_tab_character_in_text_draws_as_a_tab_element_does` | The expected behavior stops holding: a tab character in text draws as a tab element does. |
| `at_least_spacing_fills_the_single_spaced_box_at_the_lines_bottom` | The expected behavior stops holding: at least spacing fills the single spaced box at the lines bottom. |
| `auto_text_is_white_on_a_dark_fill_and_hidden_text_is_not_drawn` | The expected behavior stops holding: auto text is white on a dark fill and hidden text is not drawn. |
| `each_page_draws_its_header_and_page_x_of_y_footer_as_word_does` | The expected behavior stops holding: each page draws its header and page x of y footer as word does. |
| `every_glyph_is_where_layout_placed_it` | The expected behavior stops holding: every glyph is where layout placed it. |
| `extracted_text_is_the_documents_per_page` | The expected behavior stops holding: extracted text is the documents per page. |
| `highlights_and_shading_fill_the_line_behind_the_text` | The expected behavior stops holding: highlights and shading fill the line behind the text. |
| `leaders_repeat_their_character_on_a_grid_from_the_page_edge` | The expected behavior stops holding: leaders repeat their character on a grid from the page edge. |
| `media_boxes_are_the_layouts_page_sizes` | The expected behavior stops holding: media boxes are the layouts page sizes. |
| `multiple_spacing_leaves_its_extra_below_a_fill_unfilled` | The expected behavior stops holding: multiple spacing leaves its extra below a fill unfilled. |
| `strict_accepts_page_fields_and_refuses_a_date` | The expected behavior stops holding: strict accepts page fields and refuses a date. |
| `strict_never_accepts_a_field_drawn_other_than_as_computed` | The expected behavior stops holding: strict never accepts a field drawn other than as computed. |
| `strict_refuses_any_warning_and_a_character_nothing_draws_always_refuses` | The expected behavior stops holding: strict refuses any warning and a character nothing draws always refuses. |
| `the_contents_numbers_drawn_are_the_pdf_s_pages_on_every_contents_fixture` | The expected behavior stops holding: the contents numbers drawn are the pdf s pages on every contents fixture. |
| `the_page_limit_and_the_output_limit_hold` | The expected behavior stops holding: the page limit and the output limit hold. |
| `the_preflight_reports_chapter_numbers_the_render_leaves_out` | The expected behavior stops holding: the preflight reports chapter numbers the render leaves out. |
| `trailing_tabs_and_no_break_spaces_are_decorated` | The expected behavior stops holding: trailing tabs and no break spaces are decorated. |
| `underlines_and_strikethrough_follow_the_face_metrics` | The expected behavior stops holding: underlines and strikethrough follow the face metrics. |
| `w_widths_equal_layouts_advances` | The expected behavior stops holding: w widths equal layouts advances. |
| `what_layout_changes_in_a_story_is_reported_with_its_page` | The expected behavior stops holding: what layout changes in a story is reported with its page. |
| `the_compatibility_page_names_only_documented_codes` | The expected behavior stops holding: the compatibility page names only documented codes. |
| `the_compatibility_page_says_why_strict_refuses_each_code` | The expected behavior stops holding: the compatibility page says why strict refuses each code. |
| `the_documented_note_codes_are_the_librarys` | The expected behavior stops holding: the documented note codes are the librarys. |
| `the_documented_warning_codes_are_the_librarys` | The expected behavior stops holding: the documented warning codes are the librarys. |
| `random_replacements_commit_fully_or_not_at_all` | The expected behavior stops holding: random replacements commit fully or not at all. |
| `arbitrary_namespace_prefixes_round_trip` | The expected behavior stops holding: arbitrary namespace prefixes round trip. |
| `malformed_relationships_never_panic` | Malformed relationships change package bytes on a no-op save or produce an unreadable edited package. |
| `mixed_edit_sequences_commit_fully_or_not_at_all` | The expected behavior stops holding: mixed edit sequences commit fully or not at all. |
| `normalization_maps_every_scalar_back_to_its_source` | The expected behavior stops holding: normalization maps every scalar back to its source. |
| `normalized_spans_map_to_whole_source_characters` | The expected behavior stops holding: normalized spans map to whole source characters. |
| `ensure_styles_part_refuses_only_when_it_would_create_the_part` | The expected behavior stops holding: ensure styles part refuses only when it would create the part. |
| `every_inherited_writer_honours_the_protection_matrix` | The expected behavior stops holding: every inherited writer honours the protection matrix. |
| `body_and_form_field_edits_follow_the_matrix` | The expected behavior stops holding: body and form field edits follow the matrix. |
| `other_modes_leave_tracking_as_it_is` | The expected behavior stops holding: other modes leave tracking as it is. |
| `tracked_changes_protection_keeps_tracking_already_on_and_turns_off_tracking_on` | The expected behavior stops holding: tracked changes protection keeps tracking already on and turns off tracking on. |
| `tracked_changes_protection_turns_tracking_on_in_schema_order` | The expected behavior stops holding: tracked changes protection turns tracking on in schema order. |
| `ambiguous_and_missing_targets_refuse_before_editing` | The expected behavior stops holding: ambiguous and missing targets refuse before editing. |
| `bookmarks_and_positional_markers_are_respected` | The expected behavior stops holding: bookmarks and positional markers are respected. |
| `foreign_spans_refuse_as_boundary_violations` | The expected behavior stops holding: foreign spans refuse as boundary violations. |
| `formatting_and_affix_localization` | The expected behavior stops holding: formatting and affix localization. |
| `historical_view_targets_are_inspection_only` | The expected behavior stops holding: historical view targets are inspection only. |
| `identical_text_is_an_unchanged_report_and_keeps_the_span` | The expected behavior stops holding: identical text is an unchanged report and keeps the span. |
| `injected_late_failures_leave_document_and_span_unchanged` | The expected behavior stops holding: injected late failures leave document and span unchanged. |
| `protection_gate_follows_the_matrix` | The expected behavior stops holding: protection gate follows the matrix. |
| `refusals_are_atomic` | The expected behavior stops holding: refusals are atomic. |
| `replace_all_reports_refusals_and_commits_the_rest_atomically` | The expected behavior stops holding: replace all reports refusals and commits the rest atomically. |
| `split_run_phrase_replacement_round_trips_with_exact_budget` | The expected behavior stops holding: split run phrase replacement round trips with exact budget. |
| `successful_edit_consumes_span_and_aliases` | The expected behavior stops holding: successful edit consumes span and aliases. |
| `tab_is_kept_when_the_change_lies_beside_it` | The expected behavior stops holding: tab is kept when the change lies beside it. |
| `unrelated_edits_keep_independent_spans_fresh_and_related_edits_stale_them` | The expected behavior stops holding: unrelated edits keep independent spans fresh and related edits stale them. |
| `a_failed_snapshot_refresh_leaves_document_and_snapshot_unchanged` | The expected behavior stops holding: a failed snapshot refresh leaves document and snapshot unchanged. |
| `author_filter_and_individual_resolution` | The expected behavior stops holding: author filter and individual resolution. |
| `closure_refusals_are_atomic` | The expected behavior stops holding: closure refusals are atomic. |
| `discard_drops_only_unreferenced_relationships` | The expected behavior stops holding: discard drops only unreferenced relationships. |
| `enumeration_matches_the_oracle_payload` | The expected behavior stops holding: enumeration matches the oracle payload. |
| `every_fixture_resolves_to_zero_markup_both_ways` | The expected behavior stops holding: every fixture resolves to zero markup both ways. |
| `exotic_types_are_counted_and_refused_by_name` | The expected behavior stops holding: exotic types are counted and refused by name. |
| `foreign_revisions_and_snapshots_are_boundary_violations` | The expected behavior stops holding: foreign revisions and snapshots are boundary violations. |
| `format_change_reject_restores_stored_properties` | The expected behavior stops holding: format change reject restores stored properties. |
| `large_documents_enumerate_and_resolve_promptly` | The expected behavior stops holding: large documents enumerate and resolve promptly. |
| `moves_resolve_as_pairs_from_either_site` | The expected behavior stops holding: moves resolve as pairs from either site. |
| `multiround_reject_all_restores_the_original` | The expected behavior stops holding: multiround reject all restores the original. |
| `paragraph_mark_resolution_joins_and_splits` | The expected behavior stops holding: paragraph mark resolution joins and splits. |
| `pending_revisions_survive_save_and_reopen_with_authorship` | The expected behavior stops holding: pending revisions survive save and reopen with authorship. |
| `protection_gates_resolution` | Protection fails to block revision resolution. |
| `row_revisions_keep_or_remove_rows` | The expected behavior stops holding: row revisions keep or remove rows. |
| `stale_snapshots_and_revisions_refuse_without_change` | The expected behavior stops holding: stale snapshots and revisions refuse without change. |
| `tracked_edit_algebra` | Tracked edits produce the wrong visible text after accept or reject. |
| `accept_all_on_multiround_matches_the_accepted_ground_truth` | The expected behavior stops holding: accept all on multiround matches the accepted ground truth. |
| `barriers_split_text_and_views_filter_revisions` | The expected behavior stops holding: barriers split text and views filter revisions. |
| `exact_search_assembles_fragmented_runs` | The expected behavior stops holding: exact search assembles fragmented runs. |
| `find_one_refuses_ambiguity_and_absence` | The expected behavior stops holding: find one refuses ambiguity and absence. |
| `fixture_story_parts_follow_upstream_order` | The expected behavior stops holding: fixture story parts follow upstream order. |
| `normalized_search_maps_expansions_back_to_source` | The expected behavior stops holding: normalized search maps expansions back to source. |
| `offsets_are_unicode_scalars` | The expected behavior stops holding: offsets are unicode scalars. |
| `outline_reports_blocks_and_blind_regions` | The expected behavior stops holding: outline reports blocks and blind regions. |
| `paragraph_boundaries_are_single_newlines` | The expected behavior stops holding: paragraph boundaries are single newlines. |
| `a_relinked_header_leaves_the_stories_before_saving` | The expected behavior stops holding: a relinked header leaves the stories before saving. |
| `a_relinked_header_leaves_the_stories_whatever_the_rels_member_case` | The expected behavior stops holding: a relinked header leaves the stories whatever the rels member case. |
| `definitions_are_inherited_and_created_on_the_first_section` | The expected behavior stops holding: definitions are inherited and created on the first section. |
| `even_and_odd_setting` | The expected behavior stops holding: even and odd setting. |
| `handles_from_another_document_refuse` | The expected behavior stops holding: handles from another document refuse. |
| `invalid_lengths_change_nothing` | The expected behavior stops holding: invalid lengths change nothing. |
| `page_setup_reads_and_writes_like_upstream` | The expected behavior stops holding: page setup reads and writes like upstream. |
| `removing_a_shared_reference_keeps_the_relationship` | The expected behavior stops holding: removing a shared reference keeps the relationship. |
| `section_inner_content_follows_the_section_boundaries` | The expected behavior stops holding: section inner content follows the section boundaries. |
| `unlinking_creates_a_definition_from_the_template` | The expected behavior stops holding: unlinking creates a definition from the template. |
| `babel_fish_maps_only_the_special_cases` | The expected behavior stops holding: babel fish maps only the special cases. |
| `base_and_next_paragraph_styles` | The expected behavior stops holding: base and next paragraph styles. |
| `latent_styles_defaults_and_exceptions` | The expected behavior stops holding: latent styles defaults and exceptions. |
| `no_styles_part_reads_the_bundled_default` | The expected behavior stops holding: no styles part reads the bundled default. |
| `style_display_properties` | Style display properties are read incorrectly. |
| `style_types_lookups_and_defaults` | The expected behavior stops holding: style types lookups and defaults. |
| `template_styles_match_the_oracle` | The expected behavior stops holding: template styles match the oracle. |
| `add_style_and_setters_write_upstream_xml` | The expected behavior stops holding: add style and setters write upstream xml. |
| `builtin_styles_use_the_python_docx_id_and_babel_fish` | The expected behavior stops holding: builtin styles use the python docx id and babel fish. |
| `delete_makes_the_handle_stale_and_leaves_others_fresh` | The expected behavior stops holding: delete makes the handle stale and leaves others fresh. |
| `latent_styles_add_set_delete` | The expected behavior stops holding: latent styles add set delete. |
| `missing_parts_and_elements_are_created_like_upstream` | The expected behavior stops holding: missing parts and elements are created like upstream. |
| `crates/docrs/tests/styles_write.rs::refusals_change_nothing` | A failed style edit partially changes document bytes. |
| `style_font_and_paragraph_format_read_back` | The expected behavior stops holding: style font and paragraph format read back. |
| `cell_wise_guards_refuse_atomically_and_leave_neighbours_editable` | The expected behavior stops holding: cell wise guards refuse atomically and leave neighbours editable. |
| `complex_and_tracked_templates_refuse_before_population` | The expected behavior stops holding: complex and tracked templates refuse before population. |
| `find_table_matches_one_physical_cell_and_refuses_ambiguity` | The expected behavior stops holding: find table matches one physical cell and refuses ambiguity. |
| `insert_row_copies_uniform_template_formatting_exactly` | The expected behavior stops holding: insert row copies uniform template formatting exactly. |
| `merged_grid_matches_python_docx_row_cells` | The expected behavior stops holding: merged grid matches python docx row cells. |
| `merged_rows_refuse_and_grid_span_rows_delete` | The expected behavior stops holding: merged rows refuse and grid span rows delete. |
| `protection_gates_every_table_mutation` | The expected behavior stops holding: protection gates every table mutation. |
| `row_operations_follow_python_docx_and_refuse_atomically` | The expected behavior stops holding: row operations follow python docx and refuse atomically. |
| `structure_refusals_leave_the_package_byte_identical` | The expected behavior stops holding: structure refusals leave the package byte identical. |
| `table_handles_are_document_bound_and_go_stale` | The expected behavior stops holding: table handles are document bound and go stale. |
| `tracked_update_authors_deletion_and_insertion_as_upstream` | The expected behavior stops holding: tracked update authors deletion and insertion as upstream. |
| `tracked_update_keeps_each_source_runs_formatting` | The expected behavior stops holding: tracked update keeps each source runs formatting. |
| `update_cell_argument_and_address_refusals` | The expected behavior stops holding: update cell argument and address refusals. |
| `update_cell_fills_an_empty_cell_untracked_and_tracked` | The expected behavior stops holding: update cell fills an empty cell untracked and tracked. |
| `update_cell_routes_through_replacement_with_exact_budget` | The expected behavior stops holding: update cell routes through replacement with exact budget. |
| `a_header_several_rows_deep_keeps_its_spans_and_the_resized_columns` | The expected behavior stops holding: a header several rows deep keeps its spans and the resized columns. |
| `a_partly_resized_table_keeps_the_widths_the_editor_set` | The expected behavior stops holding: a partly resized table keeps the widths the editor set. |
| `a_picture_standing_alone_aligns_its_paragraph_by_its_own_text_align` | The expected behavior stops holding: a picture standing alone aligns its paragraph by its own text align. |
| `a_rule_is_one_plain_line_from_every_source` | The expected behavior stops holding: a rule is one plain line from every source. |
| `a_table_of_contents_is_words_content_control` | The expected behavior stops holding: a table of contents is words content control. |
| `links_follow_the_scheme_policy_and_pictures_the_resource_policy` | The expected behavior stops holding: links follow the scheme policy and pictures the resource policy. |
| `lists_tables_images_and_breaks_map_from_hand_written_nodes` | The expected behavior stops holding: lists tables images and breaks map from hand written nodes. |
| `nesting_past_the_cap_is_refused_before_parsing` | The expected behavior stops holding: nesting past the cap is refused before parsing. |
| `nodes_the_html_only_hints_at_come_through_from_the_json` | The expected behavior stops holding: nodes the html only hints at come through from the json. |
| `the_editors_default_alignment_is_left_to_the_template` | The expected behavior stops holding: the editors default alignment is left to the template. |
| `the_json_renders_the_same_document_as_the_editors_html` | The expected behavior stops holding: the json renders the same document as the editors html. |
| `unknown_nodes_marks_and_attributes_are_reported_and_the_text_kept` | The expected behavior stops holding: unknown nodes marks and attributes are reported and the text kept. |
| `what_is_not_a_document_is_refused_with_nothing_changed` | The expected behavior stops holding: what is not a document is refused with nothing changed. |
| `wide_tables_are_narrowed_with_a_warning` | The expected behavior stops holding: wide tables are narrowed with a warning. |
| `append_of_fifty_thousand_levels` | The expected behavior stops holding: append of fifty thousand levels. |
| `deep_clone_of_fifty_thousand_levels` | The expected behavior stops holding: deep clone of fifty thousand levels. |
| `import_subtree_declares_free_prefixes_once_on_the_copy` | The expected behavior stops holding: import subtree declares free prefixes once on the copy. |
| `import_subtree_of_fifty_thousand_levels` | The expected behavior stops holding: import subtree of fifty thousand levels. |
| `import_subtree_skips_prefixes_declared_inside_the_subtree` | The expected behavior stops holding: import subtree skips prefixes declared inside the subtree. |
| `replace_canonicalizes_deep_run_properties` | The expected behavior stops holding: replace canonicalizes deep run properties. |
| `edit_preserves_scopes_prefixes_and_unknown_markup` | The expected behavior stops holding: edit preserves scopes prefixes and unknown markup. |
| `equivalence_is_prefix_insensitive_and_uri_sensitive` | The expected behavior stops holding: equivalence is prefix insensitive and uri sensitive. |
| `malformed_and_namespace_invalid_xml_is_refused` | The expected behavior stops holding: malformed and namespace invalid xml is refused. |
| `new_elements_take_in_scope_prefixes` | The expected behavior stops holding: new elements take in scope prefixes. |
| `qname_valued_attributes_compare_by_resolved_namespace` | The expected behavior stops holding: qname valued attributes compare by resolved namespace. |
| `relocation_that_would_change_prefix_meaning_refuses` | The expected behavior stops holding: relocation that would change prefix meaning refuses. |
| `text_node_budget_is_a_resource_limit` | The expected behavior stops holding: text node budget is a resource limit. |
| `utf16_part_is_rewritten_as_utf8_with_matching_declaration` | The expected behavior stops holding: utf16 part is rewritten as utf8 with matching declaration. |
| `whitespace_and_line_endings_follow_xml_normalization` | The expected behavior stops holding: whitespace and line endings follow xml normalization. |
| `a_contents_page_left_to_word_by_a_deep_theme` | The expected behavior stops holding: a contents page left to word by a deep theme. |
| `a_contents_page_left_to_word_past_the_line_budget` | The expected behavior stops holding: a contents page left to word past the line budget. |
| `a_header_relationships_part_over_the_budget_refuses_the_layout` | The expected behavior stops holding: a header relationships part over the budget refuses the layout. |
| `a_node_eight_attributes_and_sixteen_bytes_of_text_are_a_unit_each` | The expected behavior stops holding: a node eight attributes and sixteen bytes of text are a unit each. |
| `a_part_read_again_from_new_bytes_is_charged_once` | The expected behavior stops holding: a part read again from new bytes is charged once. |
| `a_theme_over_the_budget_refuses_the_layout` | The expected behavior stops holding: a theme over the budget refuses the layout. |
| `header_parts_each_under_the_node_cap_are_bounded_together` | The expected behavior stops holding: header parts each under the node cap are bounded together. |
| `relationship_and_content_type_parts_take_the_callers_limits` | The expected behavior stops holding: relationship and content type parts take the callers limits. |
| `a_file_over_the_archive_budget_is_refused_as_its_bytes_are` | The expected behavior stops holding: a file over the archive budget is refused as its bytes are. |
| `a_file_too_large_to_hold_is_a_read_failure` | The expected behavior stops holding: a file too large to hold is a read failure. |
| `a_member_reaching_past_the_end_of_the_archive_is_refused` | The expected behavior stops holding: a member reaching past the end of the archive is refused. |
| `budgets_are_resource_limits_not_malformed` | The expected behavior stops holding: budgets are resource limits not malformed. |
| `content_types_validated_before_other_members_inflate` | The expected behavior stops holding: content types validated before other members inflate. |
| `data_descriptors_must_agree` | The expected behavior stops holding: data descriptors must agree. |
| `directory_records_are_inert` | The expected behavior stops holding: directory records are inert. |
| `envelope_defects` | Malformed ZIP end records or directory counts are accepted. |
| `main_part_kind_and_xml_validity` | The expected behavior stops holding: main part kind and xml validity. |
| `member_metadata_defects` | Inconsistent ZIP member metadata is accepted. |
| `member_name_defects` | Invalid ZIP member names are accepted. |
| `part_names_are_read_up_to_1024_bytes_under_every_profile` | The expected behavior stops holding: part names are read up to 1024 bytes under every profile. |
| `prefixed_but_self_consistent_archive_refuses_last` | The expected behavior stops holding: prefixed but self consistent archive refuses last. |
| `relationship_graph_defects` | Broken package relationship graphs are accepted. |
| `stored_parts_are_read_in_place_from_the_one_copy_of_the_archive` | The expected behavior stops holding: stored parts are read in place from the one copy of the archive. |
| `word_tolerated_irregularities_open_only_on_request` | The expected behavior stops holding: word tolerated irregularities open only on request. |
| `fingerprint_tests::a_line_s_fingerprint_is_keyed_and_short` | The expected behavior stops holding: a line s fingerprint is keyed and short. |
| `fingerprint_tests::hmac_matches_rfc_4231` | The expected behavior stops holding: hmac matches rfc 4231. |
| `fingerprint_tests::normalising_drops_spacing_invisibles_and_leaders` | The expected behavior stops holding: normalising drops spacing invisibles and leaders. |
| `paragraphs::tests::contents_are_the_toc_field_and_content_control_paragraphs` | The expected behavior stops holding: contents are the toc field and content control paragraphs. |
| `paragraphs::tests::text_shows_what_word_draws` | The expected behavior stops holding: text shows what word draws. |
| `stories_tests::a_header_polygon_repeated_on_every_page_is_charged_on_each` | The expected behavior stops holding: a header polygon repeated on every page is charged on each. |
| `stories_tests::a_long_header_part_name_is_charged_on_every_page` | The expected behavior stops holding: a long header part name is charged on every page. |
| `stories_tests::a_page_is_refused_by_its_least_size_first` | The expected behavior stops holding: a page is refused by its least size first. |
| `stories_tests::a_page_prints_as_a_whole_value_would` | The expected behavior stops holding: a page prints as a whole value would. |
| `stories_tests::a_page_prints_pretty_without_being_parsed` | The expected behavior stops holding: a page prints pretty without being parsed. |
| `stories_tests::the_report_prints_as_one_value_would` | The expected behavior stops holding: the report prints as one value would. |
| `stream::tests::prints_what_a_whole_value_prints` | The expected behavior stops holding: prints what a whole value prints. |
| `a_closed_output_pipe_ends_outline_and_layout_with_exit_0` | The expected behavior stops holding: a closed output pipe ends outline and layout with exit 0. |
| `a_conversion_to_pdf_prints_the_pdf_s_warnings` | The expected behavior stops holding: a conversion to pdf prints the pdf s warnings. |
| `a_declared_fallback_leaves_words_layout_alone` | The expected behavior stops holding: a declared fallback leaves words layout alone. |
| `a_panic_is_an_internal_error` | A command line panic is exposed as a success or as the wrong error kind. |
| `a_supplied_font_measures_the_contents_numbers` | The expected behavior stops holding: a supplied font measures the contents numbers. |
| `an_unreadable_font_is_an_io_error` | The expected behavior stops holding: an unreadable font is an io error. |
| `append_reconciles_into_the_body_only` | The expected behavior stops holding: append reconciles into the body only. |
| `argument_errors_are_json_under_json` | The expected behavior stops holding: argument errors are json under json. |
| `composition_refusals_preserve_an_existing_output_file` | The expected behavior stops holding: composition refusals preserve an existing output file. |
| `each_convert_command_writes_pdf_with_format_pdf` | The expected behavior stops holding: each convert command writes pdf with format pdf. |
| `each_source_format_has_its_command` | The expected behavior stops holding: each source format has its command. |
| `fonts_lists_faces_and_the_directory_files_it_skips` | The expected behavior stops holding: fonts lists faces and the directory files it skips. |
| `from_markdown_converts_the_showcase_with_the_reference` | The expected behavior stops holding: from markdown converts the showcase with the reference. |
| `from_markdown_reads_stdin_and_fills_a_placeholder` | The expected behavior stops holding: from markdown reads stdin and fills a placeholder. |
| `from_markdown_refusals_keep_the_output_file` | The expected behavior stops holding: from markdown refusals keep the output file. |
| `from_markdown_sets_aside_package_quirks_word_tolerates` | The expected behavior stops holding: from markdown sets aside package quirks word tolerates. |
| `from_markdown_stops_reading_a_source_past_max_source_bytes` | The expected behavior stops holding: from markdown stops reading a source past max source bytes. |
| `layout_lines_continue_a_long_note_where_word_does` | The expected behavior stops holding: layout lines continue a long note where word does. |
| `layout_lines_ends_quietly_when_its_reader_stops` | The expected behavior stops holding: layout lines ends quietly when its reader stops. |
| `layout_lines_prints_one_json_object_a_line` | The expected behavior stops holding: layout lines prints one json object a line. |
| `layout_lines_puts_the_showcase_footnotes_where_word_does` | The expected behavior stops holding: layout lines puts the showcase footnotes where word does. |
| `layout_lines_shows_repeated_headers_and_continued_rows` | The expected behavior stops holding: layout lines shows repeated headers and continued rows. |
| `layout_stories_fingerprints_lines_without_text_or_salt` | The expected behavior stops holding: layout stories fingerprints lines without text or salt. |
| `layout_stories_refuses_a_short_or_missing_salt` | The expected behavior stops holding: layout stories refuses a short or missing salt. |
| `layout_stories_reports_each_page_s_header_footer_and_objects_without_text` | The expected behavior stops holding: layout stories reports each page s header footer and objects without text. |
| `markdown_reference_and_styles_commands` | The expected behavior stops holding: markdown reference and styles commands. |
| `pdf_falls_back_and_references_fonts_by_name_when_asked` | The expected behavior stops holding: pdf falls back and references fonts by name when asked. |
| `pdf_links_and_outline_can_be_left_out` | The expected behavior stops holding: pdf links and outline can be left out. |
| `pdf_preflight_prints_the_report` | The expected behavior stops holding: pdf preflight prints the report. |
| `pdf_refuses_to_write_over_its_input` | The expected behavior stops holding: pdf refuses to write over its input. |
| `pdf_replaces_a_named_pipe_output_without_blocking` | The expected behavior stops holding: pdf replaces a named pipe output without blocking. |
| `pdf_warns_of_an_aligned_merge_across_pages_and_strict_exits_3` | The expected behavior stops holding: pdf warns of an aligned merge across pages and strict exits 3. |
| `pdf_writes_the_document_with_the_fonts_given` | The expected behavior stops holding: pdf writes the document with the fonts given. |
| `refusal_preserves_an_existing_output_file` | The expected behavior stops holding: refusal preserves an existing output file. |
| `replace_all_reports_the_count_and_refuses_when_nothing_matches` | The expected behavior stops holding: replace all reports the count and refuses when nothing matches. |
| `replace_refuses_nth_with_all` | The expected behavior stops holding: replace refuses nth with all. |
| `replace_writes_only_the_intended_correction` | The expected behavior stops holding: replace writes only the intended correction. |
| `resolve_accepts_every_revision_like_the_ground_truth` | The expected behavior stops holding: resolve accepts every revision like the ground truth. |
| `same_path_save_and_corrupt_input` | The expected behavior stops holding: same path save and corrupt input. |
| `a_bullet_list_s_lines_fingerprint_as_its_pdf_s_text` | The expected behavior stops holding: a bullet list s lines fingerprint as its pdf s text. |
| `a_symbol_bullet_gets_word_s_fingerprint_and_a_staggered_row_joins` | The expected behavior stops holding: a symbol bullet gets word s fingerprint and a staggered row joins. |
| `baselines_match_words` | PDF fixture line baselines drift beyond Word measurements. |
| `loader::tests::representative_outputs_build_and_reopen` | The expected behavior stops holding: representative outputs build and reopen. |
| `report::tests::clipping_stops_on_a_character_boundary` | The expected behavior stops holding: clipping stops on a character boundary. |
| `synthetic::p5::tests::every_document_opens_and_names_are_unique` | The expected behavior stops holding: every document opens and names are unique. |
| `fonts::tests::a_collection_over_the_file_budget_loads_when_its_face_is_under_it` | The expected behavior stops holding: a collection over the file budget loads when its face is under it. |
| `fonts::tests::a_collection_s_faces_count_the_tables_they_read_once` | The expected behavior stops holding: a collection s faces count the tables they read once. |
| `fonts::tests::a_face_s_overlapping_tables_count_as_often_as_they_are_copied` | The expected behavior stops holding: a face s overlapping tables count as often as they are copied. |
| `fonts::tests::a_face_too_short_to_measure_counts_as_the_whole_collection` | The expected behavior stops holding: a face too short to measure counts as the whole collection. |
| `fonts::tests::a_set_loaded_under_default_budgets_is_checked_against_each_call_s` | The expected behavior stops holding: a set loaded under default budgets is checked against each call s. |
| `fonts::tests::faces_are_counted_per_file` | The expected behavior stops holding: faces are counted per file. |
| `fonts::tests::one_bad_file_refuses_the_set_and_names_it` | The expected behavior stops holding: one bad file refuses the set and names it. |
| `fonts::tests::sizes_are_refused_before_the_files_are_read` | The expected behavior stops holding: sizes are refused before the files are read. |
| `fonts::tests::the_registry_frees_by_id_and_never_reuses_one` | The expected behavior stops holding: the registry frees by id and never reuses one. |
| `pdf::tests::a_conversion_draws_its_document_as_a_pdf_and_may_leave_the_docx_out` | The expected behavior stops holding: a conversion draws its document as a pdf and may leave the docx out. |
| `pdf::tests::a_missing_font_refuses_naming_each_family_and_style` | The expected behavior stops holding: a missing font refuses naming each family and style. |
| `pdf::tests::the_smaller_page_cap_wins` | The expected behavior stops holding: the smaller page cap wins. |
| `pdf::tests::to_pdf_draws_the_bytes_docrs_pdf_writes` | The expected behavior stops holding: to pdf draws the bytes docrs pdf writes. |
| `tests::a_field_value_fills_literally_whatever_the_order` | The expected behavior stops holding: a field value fills literally whatever the order. |
| `tests::a_field_value_with_a_line_break_is_refused_by_name` | The expected behavior stops holding: a field value with a line break is refused by name. |
| `tests::a_reference_s_own_contents_is_neither_refreshed_nor_counted` | The expected behavior stops holding: a reference s own contents is neither refreshed nor counted. |
| `tests::contents_page_numbers_and_report_follow_the_fields_filled_in` | The expected behavior stops holding: contents page numbers and report follow the fields filled in. |
| `tests::converts_with_images_from_memory_and_the_given_time` | The expected behavior stops holding: converts with images from memory and the given time. |
| `tests::editor_html_redaction_and_serverless_limits` | The expected behavior stops holding: editor html redaction and serverless limits. |
| `tests::every_entry_point_applies_the_limits` | The expected behavior stops holding: every entry point applies the limits. |
| `tests::fills_fields_in_the_body_and_headers` | The expected behavior stops holding: fills fields in the body and headers. |
| `tests::inspection_reports_the_section_and_problems` | The expected behavior stops holding: inspection reports the section and problems. |
| `tests::options_select_placement_and_styles` | The expected behavior stops holding: options select placement and styles. |
| `tests::pdf_typings_name_the_keys_the_pdf_report_and_errors_carry` | The expected behavior stops holding: pdf typings name the keys the pdf report and errors carry. |
| `tests::serverless_budgets_the_text_fields_add` | The expected behavior stops holding: serverless budgets the text fields add. |
| `tests::serverless_limits_hold_without_a_reference` | The expected behavior stops holding: serverless limits hold without a reference. |
| `tests::strict_refusals_produce_nothing` | The expected behavior stops holding: strict refusals produce nothing. |
| `tests::supplied_fonts_measure_the_contents_numbers` | The expected behavior stops holding: supplied fonts measure the contents numbers. |
| `tests::the_clock_is_validated` | The expected behavior stops holding: the clock is validated. |
| `tests::tiptap_json_converts_like_the_editors_html` | The expected behavior stops holding: tiptap json converts like the editors html. |
| `tests::triple_braces_fill_like_double` | The expected behavior stops holding: triple braces fill like double. |
| `tests::typings_name_the_keys_the_reports_carry` | The expected behavior stops holding: typings name the keys the reports carry. |
| `crates/docrs/src/../README.md - ReadmeDoctests (line 14)` | The README example fails to compile or run. |
| `crates/docrs/src/../README.md - ReadmeDoctests (line 36)` | The second README example fails to compile or run. |

## JavaScript

| File and test | Specific regression caught |
| --- | --- |
| `crates/docrs-wasm/js/test-docx.mjs: no PDF or font export exists` | Regression: no PDF or font export exists. |
| `crates/docrs-wasm/js/test-docx.mjs: pdf, docx and fonts are unknown options, and errors have no details` | Regression: pdf, docx and fonts are unknown options, and errors have no details. |
| `crates/docrs-wasm/js/test-docx.mjs: the typings compile against a consumer, without the DOM lib` | Regression: the typings compile against a consumer, without the DOM lib. |
| `crates/docrs-wasm/js/test-docx.mjs: toPdf is not typed` | Regression: toPdf is not typed. |
| `crates/docrs-wasm/js/test-pdf.mjs: the package is pdfrs-wasm and exports the PDF functions` | Regression: the package is pdfrs-wasm and exports the PDF functions. |
| `crates/docrs-wasm/js/test-pdf.mjs: inspectReference and markdownStyles refuse pdf and docx` | Regression: inspectReference and markdownStyles refuse pdf and docx. |
| `crates/docrs-wasm/js/test-pdf.mjs: a supplied font measures the contents numbers` | Regression: a supplied font measures the contents numbers. |
| `crates/docrs-wasm/js/test-pdf.mjs: one bad file refuses the whole set and is named` | Regression: one bad file refuses the whole set and is named. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font set survives the instance being replaced` | Regression: a font set survives the instance being replaced. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font set keeps its own copy of the files` | Regression: a font set keeps its own copy of the files. |
| `crates/docrs-wasm/js/test-pdf.mjs: a live font set keeps no replaced instance reachable` | Regression: a live font set keeps no replaced instance reachable. |
| `crates/docrs-wasm/js/test-pdf.mjs: two tenants' font sets never mix` | Regression: two tenants' font sets never mix. |
| `crates/docrs-wasm/js/test-pdf.mjs: a freed font set throws pdf_font_handle_disposed, after a reset too` | Regression: a freed font set throws pdf_font_handle_disposed, after a reset too. |
| `crates/docrs-wasm/js/test-pdf.mjs: a set loaded under default budgets is checked against each call's` | Regression: a set loaded under default budgets is checked against each call's. |
| `crates/docrs-wasm/js/test-pdf.mjs: a large call is followed by a fresh instance, and alternating tenants keep memory flat` | Regression: a large call is followed by a fresh instance, and alternating tenants keep memory flat. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest fetches over https only and names the entry in errors` | Regression: a font manifest fetches over https only and names the entry in errors. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest caps each file and the set in bytes` | Regression: a font manifest caps each file and the set in bytes. |
| `crates/docrs-wasm/js/test-pdf.mjs: a collection is capped by the bytes its faces read, and whole by its own cap` | Regression: a collection is capped by the bytes its faces read, and whole by its own cap. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest refuses too many fonts or font sets before fetching` | Regression: a font manifest refuses too many fonts or font sets before fetching. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest cancels a body it does not read, and types a failed read` | Regression: a font manifest cancels a body it does not read, and types a failed read. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest times out and honours an AbortSignal` | Regression: a font manifest times out and honours an AbortSignal. |
| `crates/docrs-wasm/js/test-pdf.mjs: a font manifest caches files by id in the caller's cache, never by URL` | Regression: a font manifest caches files by id in the caller's cache, never by URL. |
| `crates/docrs-wasm/js/test-pdf.mjs: a manifest's data is copied, and its file must hold the declared family and style` | Regression: a manifest's data is copied, and its file must hold the declared family and style. |
| `crates/docrs-wasm/js/test-pdf.mjs: toPdf and every conversion with pdf draw a PDF, with or without the docx` | Regression: toPdf and every conversion with pdf draw a PDF, with or without the docx. |
| `crates/docrs-wasm/js/test-pdf.mjs: usedFonts lists the faces a PDF needs, from a docx or a source and its options` | Regression: usedFonts lists the faces a PDF needs, from a docx or a source and its options. |
| `crates/docrs-wasm/js/test-pdf.mjs: a missing font refuses with each family and style in details, and the instance stays` | Regression: a missing font refuses with each family and style in details, and the instance stays. |
| `crates/docrs-wasm/js/test-pdf.mjs: two tenants' font sets draw their own PDFs in alternating calls, across a reset` | Regression: two tenants' font sets draw their own PDFs in alternating calls, across a reset. |
| `crates/docrs-wasm/js/test-pdf.mjs: a freed font set cannot draw a PDF, after a reset too` | Regression: a freed font set cannot draw a PDF, after a reset too. |
| `crates/docrs-wasm/js/test-pdf.mjs: the serverless profile caps a PDF, and an option's cap only lowers it` | Regression: the serverless profile caps a PDF, and an option's cap only lowers it. |
| `crates/docrs-wasm/js/test-pdf.mjs: a large PDF is followed by a fresh instance, and small PDFs after it keep memory flat and identical` | Regression: a large PDF is followed by a fresh instance, and small PDFs after it keep memory flat and identical. |
| `crates/docrs-wasm/js/test-pdf.mjs: the PDF passes qpdf --check and its text extracts` | Regression: the PDF passes qpdf --check and its text extracts. |
| `crates/docrs-wasm/js/test-pdf.mjs: the typings compile against a consumer` | Regression: the typings compile against a consumer. |
| `crates/docrs-wasm/js/test-pdf.mjs: the typings need no DOM lib` | Regression: the typings need no DOM lib. |
| `crates/docrs-wasm/js/test.mjs: every synthetic template converts the sample record of advice` | Regression: every synthetic template converts the sample record of advice. |
| `crates/docrs-wasm/js/test.mjs: options are optional and the result is deterministic for a given time` | Regression: options are optional and the result is deterministic for a given time. |
| `crates/docrs-wasm/js/test.mjs: fields fill {{Name}} merge fields` | Regression: fields fill {{Name}} merge fields. |
| `crates/docrs-wasm/js/test.mjs: images come from memory` | Regression: images come from memory. |
| `crates/docrs-wasm/js/test.mjs: refusals throw structured errors` | Regression: refusals throw structured errors. |
| `crates/docrs-wasm/js/test.mjs: the deepest nesting a source may have converts on the default stack under each profile` | Regression: the deepest nesting a source may have converts on the default stack under each profile. |
| `crates/docrs-wasm/js/test.mjs: reference packages Word tolerates are read unless strictPackage` | Regression: reference packages Word tolerates are read unless strictPackage. |
| `crates/docrs-wasm/js/test.mjs: the starter reference document round-trips` | Regression: the starter reference document round-trips. |
| `crates/docrs-wasm/js/test.mjs: contents page numbers and report.toc follow the fields filled in` | Regression: contents page numbers and report.toc follow the fields filled in. |
| `crates/docrs-wasm/js/test.mjs: editor HTML maps colours, alignment, spans, widths, images and page breaks` | Regression: editor HTML maps colours, alignment, spans, widths, images and page breaks. |
| `crates/docrs-wasm/js/test.mjs: redact keeps input text out of warnings and errors` | Regression: redact keeps input text out of warnings and errors. |
| `crates/docrs-wasm/js/test.mjs: the serverless preset bounds input and the reference` | Regression: the serverless preset bounds input and the reference. |
| `crates/docrs-wasm/js/test.mjs: inspectReference reports the section, lifted branding and problems` | Regression: inspectReference reports the section, lifted branding and problems. |
| `crates/docrs-wasm/js/test.mjs: the contents report shows computed page numbers unless tocNumbers is false` | Regression: the contents report shows computed page numbers unless tocNumbers is false. |
| `crates/docrs-wasm/js/test.mjs: headings without text get no contents entry` | Regression: headings without text get no contents entry. |
| `crates/docrs-wasm/js/test.mjs: oversized inputs are refused before they are copied in` | Regression: oversized inputs are refused before they are copied in. |
| `crates/docrs-wasm/js/test.mjs: markdownStyles takes the limits and strictPackage options` | Regression: markdownStyles takes the limits and strictPackage options. |
| `crates/docrs-wasm/js/test.mjs: now must be a time from 1970 to the year 9999 in milliseconds` | Regression: now must be a time from 1970 to the year 9999 in milliseconds. |
| `crates/docrs-wasm/js/test.mjs: TipTap JSON renders the same document as the editor's HTML` | Regression: TipTap JSON renders the same document as the editor's HTML. |
| `crates/docrs-wasm/js/test.mjs: TipTap JSON reports what has no Word equivalent and refuses what is not a document` | Regression: TipTap JSON reports what has no Word equivalent and refuses what is not a document. |
| `crates/docrs-wasm/js/test.mjs: a trap replaces the instance and the next call runs on a fresh one` | Regression: a trap replaces the instance and the next call runs on a fresh one. |
| `crates/docrs-wasm/js/test.mjs: an error docrs reports leaves the instance in place` | Regression: an error docrs reports leaves the instance in place. |
| `crates/docrs-wasm/js/test.mjs: any exception that unwinds through the module replaces the instance` | Regression: any exception that unwinds through the module replaces the instance. |
| `crates/docrs-wasm/js/test.mjs: a few hundred traps leave memory flat and the replaced instances unreachable` | Regression: a few hundred traps leave memory flat and the replaced instances unreachable. |
| `crates/docrs-wasm/js/test.mjs: the WebAssembly module stays within its 3.95 MB budget` | Regression: the WebAssembly module stays within its 3.95 MB budget. |
| `crates/docrs-wasm/js/test.mjs: the entry point exports every function the typings declare, to import and require() alike` | Regression: the entry point exports every function the typings declare, to import and require() alike. |
| `crates/docrs-wasm/js/test.mjs: the package is ESM-only, for Node 20.19+ and 22.12+` | Regression: the package is ESM-only, for Node 20.19+ and 22.12+. |
| `crates/docrs-wasm/js/test.mjs: CommonJS and ES module consumers load it by name, named or by default, and get the same instance` | Regression: CommonJS and ES module consumers load it by name, named or by default, and get the same instance. |
| `crates/docrs-wasm/js/test.mjs: the typings resolve named, namespace, default and type imports under NodeNext, Bundler and CommonJS` | Regression: the typings resolve named, namespace, default and type imports under NodeNext, Bundler and CommonJS. |

## Python

| File and test | Specific regression caught |
| --- | --- |
| `tools/pdf/checks/test_compare.py: Compare.test_a_heading_is_not_matched_to_its_contents_entry` | Regression: a heading is not matched to its contents entry. |
| `tools/pdf/checks/test_compare.py: Compare.test_a_long_contents_entry_word_wraps_is_left_out` | Regression: a long contents entry word wraps is left out. |
| `tools/pdf/checks/test_compare.py: Compare.test_table_cells_split_into_lines_are_found` | Regression: table cells split into lines are found. |
| `tools/pdf/checks/test_compare.py: Compare.test_a_list_label_on_its_own_line_is_skipped` | Regression: a list label on its own line is skipped. |
| `tools/pdf/checks/test_compare.py: Compare.test_matches_follow_document_order` | Regression: matches follow document order. |
| `tools/pdf/checks/test_compare.py: Compare.test_paragraphs_a_forward_jump_passes_over_are_counted` | Regression: paragraphs a forward jump passes over are counted. |
| `tools/pdf/checks/test_compare.py: Compare.test_unmatched_paragraphs_have_reasons` | Regression: unmatched paragraphs have reasons. |
| `tools/pdf/checks/test_compare.py: Compare.test_a_document_with_nothing_compared_scores_nothing` | Regression: a document with nothing compared scores nothing. |
| `tools/pdf/checks/test_compare.py: Compare.test_a_document_mostly_not_found_is_warned_about` | Regression: a document mostly not found is warned about. |
| `tools/pdf/checks/test_compare.py: Compare.test_older_layout_output_without_the_toc_flag_still_skips_entries` | Regression: older layout output without the toc flag still skips entries. |
| `tools/pdf/checks/test_environment.py: HomeRelative.test_paths_under_home_start_with_a_tilde` | Regression: paths under home start with a tilde. |
| `tools/pdf/checks/test_environment.py: HomeRelative.test_other_paths_are_kept` | Regression: other paths are kept. |
| `tools/pdf/checks/test_linecompare.py: LineCompare.test_cells_read_in_another_order_still_match_by_position` | Regression: cells read in another order still match by position. |
| `tools/pdf/checks/test_linecompare.py: LineCompare.test_a_different_break_and_a_line_on_another_page_are_counted` | Regression: a different break and a line on another page are counted. |
| `tools/pdf/checks/test_linecompare.py: LineCompare.test_pieces_of_a_split_line_are_one_line` | Regression: pieces of a split line are one line. |
| `tools/pdf/checks/test_linecompare.py: LineCompare.test_a_merged_line_is_compared_baseline_by_baseline` | Regression: a merged line is compared baseline by baseline. |
