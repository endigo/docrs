# 0002. Word for Mac 16.115 is the layout oracle, and measurements carry their provenance

- Status: Accepted
- Date: 2026-12-03

## Context

Layout estimates where Word breaks lines and pages without rendering, first for table-of-contents page numbers and now for PDF export. Many behaviours were settled by probing Word for Mac 16.115 with fixture documents; others were never measured.

Many tests encode values measured in Word for Mac 16.115 PDFs. Comments name the probe documents (`bw01`, `g3b-j1`, `lh14`, `mm03`, ...) and the measured numbers.

Layout and PDF tests assert positions, page breaks, line heights, borders and fills. The numbers come from Word for Mac 16.115(.2) PDFs of named probe documents (e.g. `bl01`-`bl15`, `kn01`-`kn34`, `q1`-`q7`, `r1`-`r7`, `tb1`-`tb3`, `hw12`, `yq04`, `pr-proof/pr68/word`) or are derived from page geometry (lines per page, body height). Comments next to the assertions carried the probe id, the measured value, Word's 0.24 pt device grid and the arithmetic.

## Decision

- Word for Mac 16.115 is the reference: a behaviour is implemented as Word was measured to do it, citing the probe or fixture.
- Where Word was not measured, layout picks a plausible rule and reports the construct (a layout warning or a preflight subject) instead of claiming fidelity.
- The layout module's public doc describes the scope of the estimate; gaps in scope (columns, frames) are tracked as issues.

### Test provenance: fixture ids and Word measurements

- Expected values in layout and PDF tests come from Word for Mac 16.115 output for named fixtures.
- The fixture id travels with the test: in the test name, an assertion message, or a fixture table, instead of a comment.
- A test that changes a measured expectation must cite a new measurement.

### Layout and PDF expectations are Word for Mac 16.115 measurements, cited by probe

- Word for Mac 16.115 is the reference; a test's expected value is either a measured Word value or derived from page geometry.
- The probe id and measured value travel with the assertion: in the test name, a `const` table, or the assertion message (`assert_eq!(x, 101.28, "Word 16.115 page-top probe m15")`), not a comment.
- Word's 0.24 pt (1/300 inch) grid is the tolerance unit; known residuals (e.g. 0.07 pt on first lines, side bearing in text x) are stated as tolerances.
- Spec quirks the tests pin (MS-OI29500 toggle reset, `numStart` read as unsignedShort, list start clamped at 0, absent `docDefaults` halves taking Word defaults, Word 2007 as the default compatibility mode, page size clamped to 22 inches) are part of the layout ADRs of `crates/docrs/src/layout` and only cited here.
- Fixture regeneration uses `DOCRS_UPDATE_SNAPSHOTS=1`.

## Consequences

Fidelity claims stay honest: a PDF or TOC that may differ from Word says so. New probes turn warnings into measured rules; each such change removes a warning and cites its fixture.

Deleting the comments must not lose provenance: the cleanup moves fixture ids into test names or assertion messages, or into this ADR's table.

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
- `crates/docrs-cli/tests/layout_snapshots.rs`: `BaselineCheck`, `baseline_residuals`
- `crates/docrs-cli/tests/cli.rs`
- `crates/docrs-wasm/js/test-pdf.mjs`

## Source comments

The code comments this record replaces, as they read before they were deleted.

`crates/docrs-cli/tests/cli.rs`

```
// Word for Mac 16.115 draws them on page 2 at these baselines
// (pr-proof/corpus/reference.showcase-md).
```

```
// Word for Mac 16.115's PDF of the same DOCX (pr-proof/pr68/word).
```

`crates/docrs-cli/tests/layout_snapshots.rs`

```
//! `docrs layout --json` against `tests/fixtures/layout/`, and the PDF
//! fixtures' baselines against Word's (tools/pdf/README.md).
```

```
// Only a row's first cell matches Word's line, which joins the row.
// Word's header row is 0.54 pt taller, which moves every line below it.
```

```
// Every page: "Introduction" keeps 24 pt before less 5 pt after at the
// top of page 2 (`pageBreakBefore`, compatibility mode 14).
```

```
/// Our baseline less Word's for each line with text, headers and footers
/// included.
/// Word's line is the nearest on the page with the same text, the same
/// after a list label, or starting with it (Word joins a row's cells).
```

`crates/docrs-wasm/js/test-pdf.mjs`

```
// Inter sets wider than Calibri, which measures a missing font: with Inter
// supplied the later headings move to later pages.
```

`crates/docrs/src/layout/beside.rs`

```
// `bw01`, `bw02`: the picture from 380 (371 with distL) to 530.
```

```
// `bw11`, `bw12`: half a point of overlap narrows a line, none does not.
```

```
// `bw05` to `bw08`: the picture from 241 to 359.
```

```
// From 72 to 84.65 its left edge reaches 355.35, less distL 9.
```

```
/// `rv05`, `rv06`: with no room for its first word, a paragraph's first
/// line goes below a square picture with its space before, or down by
/// its height and space before past a contour.
```

```
// `bw09`: a 25 pt stretch holds a 22.6 pt word, not a 26 pt one.
```

```
// `bw13`: the indents hold within the stretch.
```

`crates/docrs/src/layout/fields.rs`

```
/// Word for Mac's PDF export of header property fields.
```

```
/// The preflight and layout read a field alike: each probe of the
/// PR 73 review.
```

`crates/docrs/src/layout/flow.rs`

```
/// Report what `table` draws here that Word clips or was not measured
/// on.
```

```
/// Word for Mac 16.115 (`line-heights` lh06 to lh08, `review-pr175`
/// r08): a space or a tab, with a leader too, in a taller font does not
/// raise a 7 pt line, which stays 8.54.
```

```
/// Word for Mac 16.115 (`line-heights` lh14): a label hidden by
/// `w:vanish` takes no height; its tab still moves the text.
```

```
// `g3b-j1` (Arial 10, mode 15): fourteen words in 316.86 points with
// 2.78-point spaces, the last "in", then " of" or " budget"; the
// room is that line less `over`. Each row as Word for Mac 16.115
// breaks it.
```

```
// "of": 3.87 over keeps it; at 4.67 breaking before it stretches
// the spaces less than keeping it shrinks them.
```

```
// "budget": the spaces give up at most a quarter (24% kept, 26% not).
```

```
// 15.56 over: keeping "in" would shrink the spaces more than moving
// it too stretches them (e0.40).
```

```
// Fourteen 20-point words and 3-point spaces (319 points), then
// `tail`; the room is 330 less `over`. With " of" (11 points) the
// stretch of breaking before it against the shrink of keeping it is
// 1.92 at 3.95 over (moved) and 2.10 at 3.75 (kept), either side of
// Word's 1.94 to 2.01.
```

```
// `rv179-j-both-over`: " of" keeps 1 point over; " a" would fit by
// shrinking a fifth, more than breaking after "of" shrinks.
```

```
// `y1-after-picture` cases F, K and L: a 36.4 pt picture on a 25.6 pt
// line, the default tab stop past the line.
```

```
// `y2-tab-after-spaces` cases N and Q: at a paragraph's start and
// after a line break.
```

```
// `y3-tab-past-margin` and `y4-tab-past-margin-mode15`: a 30 pt
// column, the stop 10 pt past it.
```

```
// `z1` and `z2-mode15` (pr128), a 30 pt column of 1 pt characters.
```

```
// A, B: below mode 15 the words stay at the stop, in order.
```

```
// G: and wrap at 22 in.
```

```
// N: in mode 15, a left stop past the right indent inside the column.
```

```
// F, K, L: a right, center or decimal stop there is kept too.
```

```
// O: in mode 15 a bullet and a tab to a stop past the column share a
// line, and the text takes the next.
```

```
// `g3a-t01` to `g3a-t03`: a 100 pt column, a heading 95 wide, then a
// tab and 10 or 15 pt of text that does not fit: below mode 15 it
// runs on, in mode 15 it moves on with the tab.
```

```
// Inside the margin, below mode 15 too.
```

```
// A default stop too (`rv176-x` H): 65 wide, the stop at 72.
```

```
// `g3a-t04`: at a right indent inside the column, in both modes the
// text runs on to the column's edge.
```

```
/// Word for Mac 16.115, modes 12 and 15 (`p29-page-bottom` S and T,
/// `review-pr184` U: it keeps 0.000098 pt past and moves 0.000146).
```

```
/// A heading kept with a 3-line widow-controlled paragraph whose last
/// line ends `over` past the body bottom (`p29-page-bottom` K9 to K11).
```

```
/// A kept-together paragraph moves whole (below mode 15).
```

```
/// A one-row table (`review-pr184` R, modes 12 and 15).
```

`crates/docrs/src/layout/flow/notes.rs`

```
/// Whether Word was measured counting and placing it this way: a listed
/// one with spacing in mode 15; an unlisted one where it sets no spacing
/// itself, not even to zero, or as the footnote separator in mode 15
/// with a line no taller than single and no note going on.
```

```
/// Report what this page draws that Word was not measured on.
```

`crates/docrs/src/layout/fonts.rs`

```
// Aptos kerns "ll" and "sa" by GPOS pairs its kern table lacks.
```

```
// Word for Mac 16.115, 12 pt, one symbol a line.
```

```
/// `hhea` ascender, descender and line gap of fonts Word ships, and the
/// line Word for Mac 16.115 gives each at 11 pt.
```

```
// AppleGothic and AppleMyungjo have Han and Hangul and no `OS/2`.
```

```
/// Word for Mac 16.115 (`line-heights` lh32 to lh35): a supplied Abadi
/// takes Word's measured line, not its `hhea` gap of 303 units.
```

```
/// Word for Mac 16.115 (`line-heights` lh30, lh31): Ebrima Bold's line
/// is its own, not the regular face's.
```

```
// `rv179-k-palatino`: Word for Mac applies none of the `kern` table's
// pairs when GPOS has the feature.
```

```
// Aptos kerns "ll" and "sa" by GPOS pairs its kern table lacks, in
// mode 15 only.
```

```
// `rv179-k-palatino`: in mode 15 Word for Mac applies none of the
// `kern` table's pairs when GPOS has the feature; below it, only them
// (`rp-kern-both-m12`).
```

```
// `rp-lato-m12`: a font with `GPOS` pairs and no `kern` table is not
// kerned below mode 15.
```

`crates/docrs/src/layout/mod.rs`

```
//! Page layout estimation: where Word for Mac breaks lines and pages, from
//! font metrics and the document's formatting, without rendering. Used to
//! write the page numbers of a table of contents.
//!
//! The estimate covers paragraphs (line breaking with tabs, indents, list
//! labels and line spacing), paragraph spacing with contextual spacing,
//! page breaks, keep-with-next, keep-lines, widow/orphan control, tables
//! (rows as tall as their tallest cell, split between lines, repeated
//! header rows), inline pictures, each page's header and footer (first,
//! even or default), which push the body down when taller than the margin,
//! footnotes at the foot of their page, endnotes after the last block,
//! and sections with their own page setup, start (next, even or odd page,
//! continuous) and page numbering. Page numbers, page counts, page
//! references and document properties are computed; other fields show
//! their stored result. Floating objects take no room, except a header's
//! or footer's that wraps text across the body's top or bottom; columns
//! are not modelled.
```

```
/// Internal to docrs-wasm.
```

```
/// [`refresh_toc_page_numbers`], measuring with `fonts`. Internal to
/// docrs-wasm, not covered by semver.
```

```
/// [`refresh_toc_page_numbers_if_settled`], measuring with `fonts`. Internal
/// to docrs-wasm, not covered by semver.
```

`crates/docrs/src/layout/model/cascade.rs`

```
// Word's cascade.docx table 3: the bitmask is ignored, and every
// attribute left out reads as 1, noHBand and noVBand included.
```

`crates/docrs/src/layout/model/colour.rs`

```
// Word's Accent 1 lighter 80, 60 and 40 %, darker 25 and 50 %.
```

```
// Values Word cached in the fixtures (Office 2007 theme); MS-OI29500
// §2.1.72 gives C0504D shade BF as 943634.
```

```
// Word for Mac 16.115, black on white.
```

`crates/docrs/src/layout/model/edges.rs`

```
// A double 4 weighs 12: it beats a single 8 and, as Word draws
// it, a single 12 of the same weight, but not a single 18.
```

`crates/docrs/src/layout/model/object.rs`

```
/// The production headers `rb2-P23` and `hl27` (Word for Mac 16.115):
/// what VML's `style` and `w10:wrap` give an anchored picture.
```

```
// hl27: 9 pt beside the picture, as Word wraps the lines at 72 + 200 + 9.
```

```
/// `hv01` to `hv07` (Word for Mac 16.115): wrap types, frames, alignment,
/// distances and units.
```

`crates/docrs/src/layout/model/tests.rs`

```
// Word reads no whole-table cell borders from a style (MS-OI29500
// §2.1.255), but keeps its alignment.
```

```
// Word for Mac draws no fill from the exception's w:shd.
```

```
// `g3b-k1` "kern2 split": Word for Mac 16.115 kerns a line set one
// character a run as the same line in one run.
```

```
// `g3b-k1` "kern28": 12 pt text under a 14 pt threshold is not kerned.
```

```
// Below mode 15 the first cell's left margin hangs outside the indent.
```

```
/// `t0`-`t6` (Word for Mac 16.115): below mode 15, a cell margin from a
/// table style apart from the default one does not hang out.
```

```
/// Where Word for Mac 16.115 puts a 0.5-point bordered table's left line
/// and first cell's text, from the body's left edge.
```

```
// Mode 15, 5.4-point margin: Word's line at 0, text at 5.76 (quantised).
```

```
// Below 15 the margin as written hangs out: line -5.76, text 0.
```

```
// With no margin, nothing but the line hangs out: line -0.24, text 0.24.
```

```
// A double border takes its drawn 1.5 points.
```

```
/// Word for Mac 16.115 (`line-heights` lh15, lh37b): a label is measured
/// in the face that draws it, not in a font that lacks its character.
```

```
/// Word for Mac 16.115: `w:vanish` on the level hides the label
/// (`line-heights` lh14); on the paragraph mark only, as a style separator
/// writes it, the label is drawn (`review-pr175` r02).
```

```
// Word for Mac 16.115: the first row's bottom rule is only under the
// last header row in mode 15, and under each in mode 12.
```

```
// Autofit and fixed, as Word for Mac 16.115 draws them.
```

```
/// Left, right and top margins of a page showing an odd and an even number,
/// with the `mm` probes' margins: left 90, right 36, top 72, gutter 54.
```

```
// Word for Mac 16.115, probes `mm01` to `mm13`.
```

```
// def01: Word for Mac sets the unstyled paragraph, and one in a table cell, in Normal.
```

```
// def02a, def02d, def02b, def02c, def02e: 16 pt is the style named Normal.
```

```
// def03b, def03c, def03a, def02g; a style off by w:default="0" and a character style named
// Normal are passed over.
```

```
// `g3a-i01` to `g3a-i05`: a character is Normal's 14 pt, not the
// defaults' 10 or the paragraph's own 18.
```

```
// `rp-kern-both-m12`, `-m14`, `-m15`, `-none`: Word for Mac 16.115's
// widths of 12 pt kerned lines. Below mode 15, or with no mode, they are
// the `kern` table's; in mode 15 the `GPOS` feature's, which Aptos has
// more pairs in and Palatino Linotype other ones.
```

`crates/docrs/src/layout/note_tests.rs`

```
/// `heading_2line_15spaced_nowidow` and `heading_5line_15spaced` (Word for
/// Mac 16.115): the last line taken with the heading fits above the notes
/// but its 1.5 spacing does not, and Word moves the heading with it.
```

```
/// `an03`, `an09`, `an14`: the first endnote opens without automatic (HTML)
/// space before; the later ones keep it.
```

```
/// `an02`, `an08`, `an13`, `an21`: the first footnote of a page opens without
/// automatic (HTML) space before; the later ones keep it.
```

```
/// Word reads `w:numStart` as an unsignedShort: a larger start is kept at
/// 65535, which a format past its longest mark counts over from.
```

```
/// Word for Mac's note marks past each format's longest, and its 0.
```

```
/// `w5-head-keeplines`, `w6-head-widow3` and `w7-head-note` (Word for Mac
/// 16.115): a heading moves with a paragraph that moves whole, or that its
/// own note moves.
```

```
// As Word lays out pr68-flag.docx (pr-proof/pr68/word): the cell's
// lines below the citing line wait for the page after the note's
// continuation, and the cell beside keeps its line.
```

`crates/docrs/src/layout/section_tests.rs`

```
/// Each line's page, story and left edge with mirror margins: left 90,
/// right 36, gutter 54, as in the `mm` probes.
```

```
/// Word for Mac 16.115 (`mm03`, `mm08`): the gutter is on the inside, and
/// the number a page shows makes it odd or even.
```

`crates/docrs/src/layout/story_tests.rs`

```
/// Part stem (`h1`, `f1`…), its paragraphs. Stems starting with `h`
/// are headers.
```

```
/// `ff01` to `ff03`, `fp04`, `fr01` to `fr03`, `fr05` and `fr06` (Word for
/// Mac 16.115): a footer's frame from the text with no wrap takes no room.
/// It is placed its `w:y` below where the paragraph before it ends with its
/// space after, or where the block after it starts; frames in a row with
/// the same `w:framePr` are one. Across the page: `w:x` from the page
/// (ff01), or right-aligned in the margins (fp02).
```

```
/// `fr05`, `fr07`: a frame after a paragraph with space after is placed
/// below that space, not from the next paragraph's space before; one
/// before a table from the table's top.
```

```
/// `fr04`, `fr08`: where Word places a frame first in a footer whose next
/// paragraph has space before, or one with a written width, is not settled:
/// both stay in the flow, the first reported by layout, the second by
/// preflight.
```

```
// Word for Mac draws a header's lines while their top is less than half
// the page less 10 pt below the header distance (36 pt here): on Letter
// (792 pt) tops up to 384 of 386, 33 lines; on A4 (841.9 pt) up to 408
// of 410.95, 35 lines. The body starts below the last.
```

```
// A footer keeps its first lines the same way, measured from its top,
// and ends 36 pt above the paper's edge.
```

```
/// `leftovers-f1` to `f3` and `pr124` (Word for Mac 16.115): below
/// compatibility mode 15, a story ends before a picture line reaching past
/// half the page (396 points here), and the picture takes no room.
```

```
// S1 ends 36 points above the paper's edge and the body keeps its page,
// as Word lays it out: no warning.
```

```
/// `hm01` to `hm10` (Word for Mac 16.115, compatibility modes 12, 14 and
/// 15): a negative top or bottom margin is exact. The body keeps its
/// absolute value however tall the header or footer, and without one.
```

```
/// `nq03` (Word for Mac 16.115): under an exact top margin an object placed
/// from the margin is placed from it, not from below a header that runs
/// past it; `layout --stories` reports the margins as `w:pgMar` gives them.
```

```
/// `hm11` to `hm16` (Word for Mac 16.115, modes 12, 14 and 15): with no
/// header (footer) the body starts (ends) at the top (bottom) margin,
/// even where the header (footer) distance is past it. An empty header
/// still pushes it.
```

```
/// Styles whose header and footer styles Word finds by name, not id, and
/// a style with the id `Header` (`Footer`) Word passes over (`bq07`,
/// `bq08`).
```

```
/// `hm45` to `hm57` and `bq01` to `bq09` (Word for Mac 16.115, modes 12 to
/// 15): with a page background, a header the first section names ends
/// with an empty paragraph more, a later section's does not; a page with no
/// header shows an empty paragraph in the style named `header` and that
/// one, and a page with no footer one in the style named `footer`. Each
/// case lays out as the same document without a background but with those
/// paragraphs written out. The footer distance is past the bottom margin
/// (28.35 pt), so the footer's height moves the body.
```

```
// A later section's own header gains nothing (`bq02`).
```

```
/// `hw01` to `hw17` (Word for Mac 16.115, compatibility mode 14): a
/// header's top-and-bottom object keeps the body below it and its distance
/// from text, from wherever it is anchored; a square one too when it spans
/// the column, and lines run beside one that does not (`bw01`). One across
/// the body's middle is reported.
```

```
/// `ha01` to `ha21` (Word for Mac 16.115): from compatibility mode 15 a
/// header's line that a band crosses starts at its bottom, the lines after
/// it follow and the body starts below them. Below mode 15 the line stays
/// under the band (`a_header_s_wrapping_object_starts_the_body_below_it`).
```

```
/// `hm02`, `hm04`, `ee05` and `xe04` (Word for Mac 16.115): an object's
/// effect extent keeps header text out too. A 5 pt one below a top-and-bottom
/// or a spanning square picture moves the header line and the body 5 pt
/// down, one above it reaches the line before, and one on the right makes a
/// square picture span the column.
```

```
// `tq04`, `yq02`: from mode 15 a picture 10 pt above the page stays
// there, from its paragraph or the page, so its band ends at 68 pt.
// `yq01`: below mode 15 it is moved onto the page and its band ends at
// 78 pt, where the body starts under the header line it leaves.
```

```
// Without it, 8 pt are left beside the picture, where no body word
// fits: the body starts below it (`rv06`).
```

```
/// `ee10` (Word for Mac 16.115): a footer object's effect extent above it
/// ends the body that much higher.
```

```
// The logo moved up to 720 pt as in `hw12`, its effect extent 12 pt
// above it and its distance from text 6 pt above that.
```

```
/// A 612 × 153 pt picture across the page from 36 pt above its paragraph,
/// 9 pt from text beside it, behind the text and wrapped by `wrap`
/// (`hc01`).
```

```
/// `hc01`, `hc04`, `hcp07`, `hcp08` (Word for Mac 16.115, mode 15): a
/// header's line inside a contour moves down by its own height and space
/// before until it clears it, wherever that leaves it. The picture is
/// placed from above the paragraph's space before.
```

```
/// `hcp11`: a later line the contour crosses (52-58 pt down) steps by its
/// own height to 60, not to the contour's bottom.
```

```
/// `hcp01`, `hcp06` (mode 12): the header's lines stay inside the contour
/// and the body's first line steps down by its own height until it clears
/// it. `hcp04`: a square picture's band starts above its paragraph's space
/// before.
```

```
/// `tt01`, `tt07`: the body's first line steps by its single height, not
/// the extra multiple spacing adds.
```

```
/// `tr03`, `tr07`: a header's first paragraph takes no automatic (HTML)
/// space before, as at the top of the document; the next one does.
```

```
/// `an06`, `an12`: with `w:doNotUseHTMLParagraphAutoSpacing` Word takes
/// the written space before (5 pt).
```

```
/// `an19`, `an23`: with `w:doNotUseHTMLParagraphAutoSpacing` one
/// paragraph's written space after and the next one's space before add up.
```

```
/// `an23` pair L: below mode 15 a paragraph that `w:pageBreakBefore` moves
/// keeps the space before its previous one's space after covered, unless
/// the two add up.
```

```
/// `hcp10` (mode 15): empty header lines stay beside a contour that leaves
/// 20 pt of the column; the body's first line steps past it unless its
/// first word fits there (`bw09`, `bw24`).
```

```
/// `ha09`, `ha19`, `ha20`: Word for Mac leaves a mode 15 header's line
/// under an object placed from the margin, and puts the object elsewhere
/// than its position: reported.
```

```
/// `e06`, `ee06` and `xe02` (Word for Mac 16.115): a top-and-bottom object
/// wholly in a side margin takes no room; one that its distance from text
/// (`ee06`) or its effect extent (`xe02`) brings into the column keeps a
/// band.
```

```
/// `e01` and `e07`: a band reaching to or past the body's bottom leaves
/// one line on each page, at the band's bottom but at most the body's.
```

```
/// `hw12`: Word moves a footer's object up onto the page, and the body
/// ends above it and its distance from text.
```

```
/// `t2p01` to `t2p05` (Word for Mac 16.115): an object is placed from the
/// margin from where the header leaves the body, so a 24 pt footer picture
/// 630 pt below the margin falls below the body when the header runs 60 pt
/// past the top margin, and takes no room.
```

```
/// `yq04`, `fb03` (Word for Mac 16.115): from compatibility mode 15 a
/// footer's line starts below the band of its paragraph's object, and the
/// footer grows up from the footer distance by the band.
```

```
// `yq05`: below mode 15 the logo is moved up onto the page (`hw12`).
```

```
/// `fp02`, `fp03`: a footer frame before a line the band moves sits where
/// that line starts before it moves.
```

```
/// `fb01`, `fb02`, `fb05` (Word for Mac 16.115, mode 15): Word lays the
/// footer out from the bottom margin, where its height ends the body, then
/// again from where that height puts it, and that height places it.
```

```
// `fb06`: below mode 15 the lines stay under the band.
```

```
/// `rq01` (Word for Mac 16.115, mode 15): when the layout that places the
/// footer moves no line but the one before it did, Word keeps that one.
```

```
/// `rq06`: a band reaching the page's foot moves the footer's second line
/// off the page, as in Word.
```

```
/// `rq04`: the paragraph's space before moves down with its line, below a
/// logo placed from above that space.
```

```
/// `mq01` to `mq03` (Word for Mac 16.115, mode 15): under a header within
/// the top margin, a footer object placed from the margin moves the lines
/// as one placed from the page there does.
```

```
// `mq01`: `a_mode_15_footer_is_placed_by_its_second_layout` from the
// margin.
```

```
// `mq02`: eight lines, the band across the fourth.
```

```
// `mq03`: tight, the polygon the picture's box.
```

```
/// `fp05` (Word for Mac 16.115, mode 15): a frame, then an empty paragraph
/// holding a picture placed from the margin. Laid out from s1 nothing moves,
/// nor from s2; Word keeps the layout from s1, and the frame sits there.
```

```
/// `mq04` (Word for Mac 16.115, mode 15): under a header past the top
/// margin, Word draws the footer's last layout even where it moves nothing
/// and the one before did; that is reported.
```

```
/// `mp01`, `mp07` (Word for Mac 16.115, mode 15): under a header past the
/// top margin, Word draws a footer under an object placed from the margin
/// from where its layout from the bottom margin puts it, and the body
/// keeps the footer's own height.
```

```
/// `hw11`: only the pages showing the header with the object lose room.
```

```
/// `w10-continuous` (Word for Mac 16.115): the page the section starts on
/// keeps its number, and the next one counts from the start as if it had.
```

```
/// `t2p01` to `t2p05`, `mp01` to `mp06` (Word for Mac 16.115): as layout
/// and the painter place them, a header's, the body's and a footer's
/// objects placed from the margin start where eight header lines leave
/// the body (132 pt), aligned in it too (the margin then runs to 720 pt),
/// and the top margin ends there.
```

```
/// `mp07` (Word for Mac 16.115): in compatibility mode 15 a header line a
/// band moves down moves the margin with it, with or without a footer.
```

```
/// `hw01`'s geometry: the header's lines end at 60 pt, its logo with its
/// distance from text reaches 34 to 118 pt, and its band starts the body
/// at 118 pt; a body object is placed and takes no room.
```

```
/// `hl01` to `hl03`, `hv10`, `hv13` and the production header `rb2-P01`
/// (Word for Mac 16.115, mode 15): a picture whose line holds only tabs,
/// spaces or a line break besides it has the picture alone, without the
/// text's descent; text beside it adds the descent.
```

```
/// The production header `rb2-P20` (Word for Mac 16.115): a paragraph
/// whose `w:pStyle` names no style takes the default paragraph style, not
/// the document defaults.
```

```
/// A VML picture with `style`, wrapped by `wrap` (a `w10:wrap` type).
```

```
/// `hl20` to `hl22`, `hl25`, `hl26` and the production headers `rb2-P23`
/// (Word for Mac 16.115): an absolutely placed VML picture with no wrap
/// type takes no room, behind or in front of text, in a header or in the
/// body; one with no position stays in its line.
```

```
/// `hv01` and `hv04` (Word for Mac 16.115): a header's VML picture wrapped
/// top and bottom keeps the body below it, here 50 pt below the margin; a
/// tight one 200 pt wide leaves the body at the margin, as a square one does.
```

```
/// `hv23` (Word for Mac 16.115): a table whose `w:tblStyle` names no style
/// takes the default table style, as a table that names none does.
```

```
/// `bw01`, `bw02`, `bw11`, `bw12` (Word for Mac 16.115, modes 12 to 15): a
/// body line whose box crosses a header's square picture and its distance
/// from text keeps the column beside it; the lines below it are whole.
```

```
/// `bw22`: the body's last lines run beside a footer's picture; a
/// paragraph carried to the next page is broken again across the column
/// there.
```

```
/// `bw05`, `bw07`, `rv07`: with `bothSides` a line fills the room left of
/// a picture and then the room right of it, on one top, height and
/// baseline, the largest of the two; with `right`, only the right.
```

```
/// `bw15`, `rv01`, `rv02`: a table row whose extent crosses the picture
/// starts below it, on every page; a table beside it stays.
```

```
/// `rv03`: a table across a picture that leaves no room below it on the
/// page stays where it is, reported (Word moves the table beside it).
```

```
/// `rv05`, `rv06`: a paragraph whose first word fits no room beside a
/// picture goes below a square one with its space before, and steps past a
/// tight one by its height and space before.
```

```
/// Word for Mac 16.115 (`line-heights` lh01, lh03-lh05, `review-pr175`
/// r04, r05, r07): a computed value takes the format of the run holding its
/// code's first character other than a space, or under `\* MERGEFORMAT` the
/// saved result's first run's; a field without `separate` its code's too.
```

```
/// `rv178-col-objects-504` against `-control` (Word for Mac 16.115): in a
/// section whose one unequal column is 504 pt, the body's objects placed
/// from the column align in it, a header's keep the margins, and objects
/// placed from the margins keep them everywhere; header lines keep them too.
```

```
/// Body lines beside a header's square picture run to the edge of a lone
/// unequal column, as lines below it do (`bw01`, `cw01`).
```

`crates/docrs/src/pdf/boxes.rs`

```
// Word for Mac's PDFs: ¾, 1, 2¼ and 3 pt lines.
```

```
// Word for Mac's PDFs, 1 pt lines drawn 0.96 thick.
```

`crates/docrs/src/pdf/decorate.rs`

```
/// Word for Mac 16.115's bands, top to bottom below the baseline, on
/// Inter 11 pt and Times New Roman 11 and 16 pt (`pr-proof/pr65`).
```

```
// Size, `post` top and thickness in points, then Word's single,
// double, thick and wave (the wave's path) bands.
```

```
// Word for Mac 16.115 on run and paragraph shading.
```

`crates/docrs/tests/appearance.rs`

```
//! Run appearance in the layout model, read through `layout::line_records`:
//! every property through the style chain and direct formatting. The
//! fixtures `tests/fixtures/pdf/appearance.docx` and `superscript.docx` are
//! `fixture()` and `script_fixture()`, written with `DOCRS_UPDATE_SNAPSHOTS=1`.
```

```
/// Word refuses a theme whose four style lists have fewer than three entries.
```

```
/// The letters of the long runs at `size`: 60, fewer above 12 pt so that
/// each fits on one line.
```

```
/// Word 16.115.2's script size: 60 raised letters' width over the plain
/// ones', times the size (Inter's 11 pt from its `Tf`).
```

```
// Word's table at 11 pt; Liberation Sans's own metrics give 4.
```

```
/// Word 16.115.2's superscript rise and subscript drop at each of
/// `SCRIPT_SIZES`. Georgia is left out: the bundled metrics lack its offsets.
```

```
// Word 16.115.2 raises it 2.40 pt and lowers it 0.96 pt (0.24 pt grid).
```

`crates/docrs/tests/authoring_more.rs`

```
// Widths of swallowed cells are added: 6 in / 3 columns = 2880 twips per cell.
```

`crates/docrs/tests/blocks.rs`

```
// no sections: 6 inches over one column
```

`crates/docrs/tests/coreprops.rs`

```
// Word leaves an Override for /docProps/core.xml behind
// (upstream's the upstream test runner doc-no-coreprops.docx).
```

`crates/docrs/tests/layout.rs`

```
//! Layout estimation contracts: fonts embedded in the document take
//! precedence over the bundled metrics table; Word for Mac's pagination
//! rules measured against Word (tools/layout/README.md).
```

```
/// Two Arial 10-point paragraphs, with `font` embedded as Arial.
/// Single spacing for packages with no styles part, which Word spaces out.
```

```
// Ascender 2 em + descender 1 em: 30-point lines at 10 points, where
// the bundled Arial gives 11.5.
```

```
// 50 one-line paragraphs (Arial 11: 12.65 points) fill 632 of the
// 648-point body, room for one line; a three-line paragraph then moves
// whole with widow control (absent counts as on) and leaves one line
// behind without.
```

```
/// `bl01`-`bl15` (Word for Mac 16.115): space in lines is hundredths of a
/// 12 pt line whatever the font size, over the points unless zero, below
/// automatic spacing, and collapses with the space after above.
```

```
/// `rv178-lines-m12`, `-m15` (Word for Mac 16.115): space in lines cascades
/// through styles and the paragraph apart from the points, and the lines,
/// unless they resolve to zero, replace the points whichever level set
/// each.
```

```
/// `cw00`-`cw05`, `rv178-col-two-listed` (Word for Mac 16.115): a
/// section's one column, listed with `w:equalWidth` off, sets the body's
/// width from the left margin, past the right margin or short of it, and a
/// right-aligned table follows it; with `w:num` 1 the first listed counts.
/// Listed otherwise, or without a width, it is ignored.
```

```
// A 1.5-point inside border adds 1.5 points to every row.
```

```
// 2 points before and after; between cells of one style contextual
// spacing leaves one of them.
```

```
/// `p1-cell-mark-contextual` and `p5-corpus-code-cell` (Word for Mac
/// 16.115): rows of small text under 11 pt marks are as tall as the text,
/// and a lone contextual paragraph in a cell keeps both its spacings.
```

```
/// `q1-cell-contextual-columns` (Word for Mac 16.115) and the corpus's row
/// of inline code beside text: a cell drops its space after before its
/// style to its right, whatever that paragraph's contextual spacing, and a
/// row's last cell keeps its own, so the neighbour holds the code row.
```

```
// The right cell's contextual spacing off: the left still drops its
// after, and the right keeps both.
```

```
// Same style: the right cell drops the before and keeps the after.
```

```
// Another style to the right: neither drops.
```

```
// Word for Mac 16.115's lines in the corpus's `nested-json` tables.
// "nlan" is 0.003 points wider than paragraph-style's cell, "To" 0.008
// wider than reference's.
```

```
// builtin-table-style-only: "Mainla", 31.78 points, does not fit a
// 32-point cell with no margins between borders.
```

```
// Word for Mac: without w:clrSchemeMapping in settings.xml, a table style
// with table properties takes no cell margins from a base defined after
// it, at any link of its chain. 4000-twip cells hold 200 points; "W" in
// Arial 11 is 10.38 points wide, so 19 of them fit only without the
// base's 5.4-point margins.
```

```
// Word for Mac draws both with their later bases' indent, spacing and size.
```

```
// Word for Mac draws a literal U+0009 in `w:t` as a tab: "b" ends at
// the right stop.
```

```
/// As Word writes an entry: a web-hidden PAGEREF result.
```

```
// Node ids are per part: header paragraphs must not show.
```

```
// 51 lines of 12.65 points fill the first page; the row splits there.
```

```
// Each pair lays out alike: the value past Word's bound, and the bound.
```

```
// A 30-inch page is laid out as Word's largest, 22 inches: 80 lines
// fit on one page, as on a 30-inch one.
```

```
// Word for Mac 16.115: 3 pages. The 70-line header moves whole to
// page 2, is drawn down to the paper's edge and not repeated; page 3
// starts with Row 1.
```

```
// 80 lines beside 40: the short cell ends on page 2, empty on page 3.
```

```
// Word for Mac 16.115: Row 28 ends 0.4 points above the bottom margin
// and Row 29's space after does not fit, so Row 29 moves whole.
```

```
// Repeated headers are drawn, not placed: each paragraph is placed once.
```

```
// Word for Mac 16.115 draws 37 of the 60 lines: line 37's top is
// 789.69, above the paper's edge, and its baseline below it.
```

```
// The nested row's second part starts below the outer cell's top border,
// and its text below its own (Word for Mac 16.115: baseline 83.28).
```

```
// No style sets cell margins: the text starts clear of half its
// 0.5-point border, itself half a border past the line we draw (Word for
// Mac 16.115, on its 0.24-point grid: 73.2, 183.36 and 306.48).
```

```
// 80 bordered one-line rows nested in one cell: each row's 0.5-point
// top border sits above its line, so a cut before a row's line falls
// just below the row's top.
```

```
// Word for Mac 16.115 (cell edge, text x): the text x includes the
// first glyph's side bearing, about 0.25 to 0.5 points.
```

```
// No default table style: no margins (72.0, 72.48).
```

```
// A default table style without margins: Word's 5.4, and before Word
// 2013 the table moves left by them (67.0, 72.0).
```

```
// A style of the table's own not based on Table Normal: none (72.0, 72.24).
```

```
// One based on it inherits its 5.4 (67.0, 72.0).
```

```
// Word's 5.4 reaches it where Table Normal sets none (67.0, 72.0).
```

```
// Table Normal's 108 twips: no settings and mode 14 move the table
// left (67.0, 72.0); mode 15 keeps its edge at the margin (72.0, 77.76).
```

```
// A nested table is not moved again: its text is 5.4 points inside the
// outer cell's content (Word: 95.28 where that content starts at 90.0).
```

```
// Two 72 point columns in a 144 point cell with 5.4 point margins. Word
// for Mac 16.115 draws their text at 95.28 and 162.0.
```

```
// Word for Mac 16.115's line tops, 0.07 below ours on the first line.
```

```
/// In Times New Roman, whose italic is narrower than its roman.
```

```
// MS-OI29500 §2.1.258: a style's own value resets the toggle.
```

```
// Word for Mac 16.115.2, Arial 11 (PR #60's spacing.docx and
// spacing2.docx): each paragraph's first baseline below its line top,
// and its line pitch. Word places lines on a 0.24-point grid.
```

```
// Word for Mac 16.115's PDF of the fixture, case by case.
```

```
// The double's two lines and gap weigh 36 against the single's 12.
```

```
// nil yields: the right cell's line is drawn.
```

```
// Word centres the table's 1-point border on 206 and draws it from 205.44.
```

```
// As Word draws the cut: the table's bottom border (green) on page 1,
// across the merge too, and its top border (red) on page 2.
```

```
// Below the part that ends the row the merge goes on: column 2 only.
```

```
// Word's PDF puts this baseline at 85.44: below the 3-point red border.
```

```
// Word for Mac 16.115's line tops on page 2, from "Line 9".
```

```
// Word: column bands over row bands.
```

```
// w:val="04A0" w:firstColumn="0": the bitmask is ignored and the
// attributes left out are on, so the header, the last row and column
// with their corners show, with no first column and no bands.
```

```
// Row 3's cnfStyle claims the first row in vain, and row 5's exception
// draws no fill.
```

```
/// Word for Mac 16.115.2's first baseline on page 2 of each document in
/// `tests/fixtures/pdf/page-top` (Save As PDF, PR #62): 82.32 with no space
/// above, 101.28 with 24 pt before less the previous paragraph's 5 pt after.
/// `m14`/`m15` is the compatibility mode (none in the numbered cases),
/// `fe` adds `useFELayout`.
```

```
/// Word for Mac 16.115's baselines in two corpus documents, from the item
/// above a task list's two ballot boxes to the paragraph below them.
```

```
// The cover section is centred (`w:vAlign`): Word puts its title's
// baseline at 504.72.
```

```
// "two" drops its space before; row 1 is as tall as the merged-up
// cell's paragraph, 2 points before and its line.
```

```
// Measured in Word for Mac: 12 pt Arial lines 16 pt apart and
// paragraphs 24 pt apart; a run with no font or size is Aptos 12 pt.
```

```
/// `w1-tables` (Word for Mac 16.115): a table style's indent and the cell
/// margins of its conditional formats apply.
```

```
/// `w1-tables` T8: a merge-start cell's line taller than its neighbours,
/// space before and all, holds none of the first row.
```

```
/// `w2-cut-height`, `v2-set-short`: a row whose set height does not fit
/// moves; one split keeps the set height on its continued part.
```

```
// The page has room for some 7 lines below the filler.
```

```
/// `w8-lines` (Word for Mac 16.115): characters of an East Asian `w:hAnsi`
/// font take its line beside another `w:ascii` one.
```

```
/// `p4-hansi-line-height` (Word for Mac 16.115): any other font of the
/// `w:hAnsi` slot gives its characters its line too.
```

```
// Verdana's line is 1.215 em, Arial's 1.150.
```

```
/// `p2-keep-next-page-break` (Word for Mac 16.115): a manual page break
/// ends what keep-with-next has to fit.
```

```
// 51 lines fit the page; the heading is the 50th.
```

```
/// `r1-row-split-cells` (Word for Mac 16.115): a row splits at a page's
/// foot only where every cell with a line places one, and no cell places a
/// paragraph's first line alone; else the row moves whole. In mode 15.
```

```
// 51 lines fit the page: two below the filler.
```

```
// Three lines under widow control: none goes with room for two.
```

```
/// `r2`-`r4`, `r7c`-`r7e` and `p1-docdefaults-ppr-only` (Word for Mac
/// 16.115): each half of `w:docDefaults` left out takes Word's defaults, as
/// a package with no styles part takes both.
```

```
// Neither: Times New Roman 10, single.
```

```
// No paragraph half: 8 points after and 278/240 lines.
```

```
// No run half: 12 points, single, nothing after.
```

```
/// `s5-cellafter` (Word for Mac 16.115): a cell's last line also needs room
/// for its space after. It moves on when that does not fit, under widow
/// control with a line before it in mode 15, and alone below.
```

```
// 51 lines fit the page: the four below the filler, not the 20 points.
```

```
/// `q1`-`q3` (Word for Mac 16.115): a line kept at a page's foot needs the
/// row's widest bottom margin below it, and widow control applies in mode
/// 15 only.
```

```
// 51 lines fit the page: four of the six below the filler, three with
// the short cell's 6 points below them.
```

```
// Room for one line: widow control moves the row whole in mode 15.
```

```
/// `q6-spaceafter` (Word for Mac 16.115): in a splitting row, a kept line
/// ending a paragraph needs its space after too.
```

```
// 51 lines fit the page: three of the cell's below the filler.
```

```
/// `row-move/q6` group D and `q7` group S (Word for Mac 16.115): a part
/// continuing a row and starting with a paragraph keeps its space before
/// less the space after above it; one starting inside a paragraph, none.
```

```
// 51 lines fit the page: three, then two, of the cell's below the filler.
```

```
/// `row-move/q1` to `q3` (Word for Mac 16.115): before 2013, a margin
/// written on a table does not hang out in a package with no table style.
```

```
/// `leftovers-t1` E and F, `row-move/q4-6` and `q7` (Word for Mac 16.115):
/// where a row splits, a merge going on below it keeps no line below what
/// the other cells keep; one ending in the row keeps what fits.
```

```
// 51 lines fit the page: four of the merge's below the filler.
```

```
/// `leftovers-t1` H, I and K (Word for Mac 16.115): a nested line needs its
/// own cell's bottom margin below it too, and a paragraph before a nested
/// table its space after.
/// `beta-docs/probe-nested-565` (Word for Mac 16.115): a row split inside a
/// nested row goes on below the nested cell's top margin as well as the
/// outer cell's.
```

```
// 51 lines fit the page: three of the cell's below the filler.
```

```
/// `filler` lines, `table` and a closing paragraph, laid out in Word mode
/// `mode`. Letter, 1-inch margins, Arial 11: 51 lines a page.
```

```
// Word for Mac 16.115 (probes kn01-kn24): a row whose first paragraph is
// kept with the next stays with the next row; a chain of such rows that does
// not fit below other content starts a page, even one taller than the page.
```

```
// Only the row's first paragraph counts.
```

```
// Word for Mac 16.115 (kn10, kn25, review-pr169-b): a chain reaching kept
// rows moves when it does not fit, even taller than a page; then, at the top
// of the page, its table moves on alone in mode 15 and follows by room below.
```

```
// Word for Mac 16.115 (kn27): the chain moves once; on the next page a
// table that does not fit splits by room in mode 12 and moves with its kept
// rows alone in mode 15, its heading staying.
```

```
// Word for Mac 16.115 (kn32, kn33): a table inside a chain needs its kept
// rows and the start of the row after them, not the paragraph after it.
```

```
// A 3-point top border over 0.5-point inside borders: row 6 starts
// page 2 under the top border, as row 0 starts the table.
```

```
// Word for Mac 16.115 (kn34): a chain of paragraphs taller than a page moves
// when it reaches kept rows, in modes 12 and 15. Without them it stays, as
// before.
```

```
// The first table's first row is kept, its last is not: the heading after
// it starts its own chain, which moves with its table in mode 12.
```

`crates/docrs/tests/markdown.rs`

```
// A settings part naming no compatibility mode is Word 2007's.
```

```
// Word for Mac takes the style named Normal as the default without w:default (def01).
```

`crates/docrs/tests/pdf_borders.rs`

```
//! Paragraph borders and shading in the PDF, read back by the test reader:
//! the converter's rule, quote and code block where Word draws them, fills
//! behind the text, and `tests/fixtures/pdf/borders.docx`, which `fixture()`
//! builds (written with `DOCRS_UPDATE_SNAPSHOTS=1`).
```

```
/// Word for Mac draws a paragraph's box this far outside its indents.
```

```
// ¾ pt drawn 0.72 thick, its space of 1 pt below the line.
```

```
// 2¼ pt drawn 2.16 thick, its inner edge 8 pt and the outset left
// of the text.
```

```
/// Word for Mac 16.115's saved PDF leaves a page background
/// (`w:background`) unpainted, with or without `w:displayBackgroundShape`
/// (`hm58`, `hm59`, under that machine's default printing preferences).
```

```
// Double ½ pt lines: two lines and a gap, 1½ pt in all.
```

```
/// Word for Mac places lines and text on a 1/300-inch grid.
```

```
// Word for Mac 16.115.2, Times New Roman 12 pt, ½ pt lines, space 4,
// 6 pt after: box top to the first baseline, that baseline to the
// between line, the line to the second baseline, that baseline to the
// bottom line, and the pitch (PR #69's Word check).
```

```
// Word: the callout (text at 90 pt, a 3 pt line 6 pt from it) is filled
// from 88.56; its line, 79.68–82.56, ends where the fill does.
```

`crates/docrs/tests/pdf_chain.rs`

```
/// Word reads `w:numStart` as an unsignedShort: chicago marks from the
/// largest 32-bit start are drawn from 65535, counted over from `*`.
```

`crates/docrs/tests/pdf_gaps.rs`

```
/// Word for Mac's PDF export updates these in headers, not in the body.
```

```
// `KEYWORDS` keeps its result too, and with none a field shows nothing.
```

```
// Measured: neither mark is set, and a nested field is a result.
```

```
// A locked field keeps its result, dirty or not.
```

```
/// Word for Mac gives no line break after a literal U+00AD: the word moves
/// whole, and one longer than its line breaks by width.
```

```
// Measured in Word for Mac 16.115, none supplied, but for the Inter cases.
```

```
// word-evidence/font-report-faces/theme-altname-m12 and -m15 (Word for
// Mac 16.115): the theme and direct runs of each name draw its altName.
```

```
// Chicago marks: `*` takes the ascii font, `†`, `‡` and `§` the hAnsi.
```

```
// word-evidence/font-report-faces/theme-readas-m12 and -m15 (Word for
// Mac 16.115): the theme and direct runs of `Arial;X` draw Arial, of
// `Calibri;X` Word's substitute for a roman font, Cambria.
```

`crates/docrs/tests/pdf_links.rs`

```
/// How far Word's link rectangles reach past the text.
```

```
/// Word's right edges are on a 0.24 pt grid.
```

```
/// Word for Mac's PDF of `word-links.docx` (Arial 11 pt, 6 pt space after):
/// its link rectangles reach 2.16 pt past the text and down through the
/// space after.
```

```
/// Word for Mac 16.115's PDF of `word-links-wrapped.docx` (A4, text to
/// 523.2): a link going on onto the next line reaches the right margin
/// plus 2.16, past its last glyph (515.52); a mid-line link on a non-last
/// line has the line's height only; the paragraph's last line runs
/// through its space after.
```

```
/// Word writes bookmarks between blocks: before a table, between its rows
/// and deleted with tracked text. Each goes to the next paragraph.
```

```
// The page's margin and the indent (with no table style in the package
// the cell margin does not hang out of it), then the grid column skipped
// and the cell's margin. The second row's span starts on the same grid
// line.
```

`crates/docrs/tests/pdf_notes.rs`

```
/// Word for Mac 16.115's PDF of the same DOCX (`pr-proof/pr68/word`): a
/// 144 pt rule above the note's start, a full-width one above each part
/// going on, and the note's lines on Word's baselines.
```

```
// The bundled metrics have no strikeout: Georgia's own puts the
// rule 0.37 pt higher, within 0.25 pt of Word's.
```

```
// A `w:docDefaults` half left out takes Word's defaults; these take none.
```

```
/// Word never splits a note holding a table across pages: such a note is
/// refused, not drawn otherwise (past the preflight, which still refuses
/// tables).
```

```
/// The separator paragraph's alignment places its rule, as it would a
/// 2-inch word: centred between the margins, or ending at the right one.
```

```
/// Word sets the rule on a 1/300-inch grid at its run's strikeout: 0.72 pt
/// in a face whose strikeout is near 0.07 em at 11 pt (Calibri in the
/// corpus, Inter here), 0.48 in Liberation Serif.
```

```
// Word keeps a locked page field's saved result in a note.
```

```
/// The documents of the Word checks in Word for Mac 16.115 (`03-separators`,
/// `04-separator-tab`, `05-footnote-parity`): Letter, 1 in margins, Arial
/// 11, single lines and no spacing.
```

```
/// Rows 3c, 3d and 3f: where the separator paragraph's spacing puts the
/// rule. The footnote's after goes below it; the endnote's before counts
/// for nothing.
```

```
/// Rows 3a and 3e: the continuation separator is the separator's 2 inches
/// in mode 15, the column's width below it, and the spacing counts.
```

```
/// `3e-orig`: in mode 15 Word spaces a listed continuation separator as the
/// footnote separator, whatever its own spacing.
```

```
/// Rows 4a and 4b: after a tab, mode 15 draws both separators where the
/// tab puts them; below it the continuation separator spans the column.
```

```
/// Row 3b: a page whose note goes on keeps room for the continuation
/// notice under it.
```

```
/// Rows 5b to 5d: a note needing two or more further pages is finished on
/// pages of its own; one page's rest goes on the page an odd start leaves
/// blank.
```

```
// Below mode 15 the next section's text then shares the note's page.
```

```
/// `v15_foot`: both separators are full paragraphs with their spacing below
/// the rule, a split note keeps its last line's space after on the page, and
/// so does each body line under the note going on.
```

```
/// `v15_end`: each further page of endnotes opens under a full-width
/// continuation separator and keeps its lines, moved down past the margin.
```

```
/// `long_normal`, its probes and `v15_foot` unlisted: in mode 15, unlisted
/// separators with inherited spacing are measured; above a note going on,
/// none of the separator's spacing takes room.
```

`crates/docrs/tests/pdf_pictures.rs`

```
/// `t2p05`, `mp04` (Word for Mac 16.115): the painter draws an object
/// placed from the margin from where the header leaves the body. Eight
/// exact 12 pt header lines from 36 pt end at 132 pt, below the 72 pt
/// margin, so a picture 200 pt below the margin is drawn at 332 pt.
```

```
// As Word for Mac 16.115 does (`leftovers-f1` i): the logo alone.
```

```
// The first page shows 2, an even page: its inside is on the right.
```

```
/// `w1-tables` and `w8-lines` (Word for Mac 16.115): a picture anchored by
/// its column in a table cell starts at the cell's text, and one taller
/// than a line of exact height is clipped to it.
```

```
// `hw12` and `hw22` (Word for Mac 16.115): the footer's logo, which
// would reach past the paper's edge, is moved up onto it.
```

```
// `yq04` (Word for Mac 16.115): the logo stays at its paragraph's top,
// the footer's line starts below it and its 6 pt distance, and the
// footer grows up from the footer distance.
```

```
// `ha01` (Word for Mac 16.115): the logo stays at its paragraph's top
// and the header's line starts below it and its 6 pt distance.
```

```
// `e02` and `e04` (Word for Mac 16.115): a top-and-bottom object taller
// than the page is moved to its top; one that does not wrap stays above.
```

```
// `tb1-frame` and `tb2-autofit-layers` (Word for Mac 16.115): the text
// starts inside the insets and half the outline, a bottom or centre
// anchor counts the last space after, and `a:spAutoFit` fits the box.
```

```
// `tb3-overfull-colour` (Word for Mac 16.115): a centre- or
// bottom-anchored box whose text, its last space after counted, does
// not fit starts it at the top inset.
```

```
// `tb1-frame` and `tb2-autofit-layers` (Word for Mac 16.115): lines
// past the box's bottom are hidden; a box behind the text is drawn
// under the header's text, one in front over it.
```

`crates/docrs/tests/pdf_preflight.rs`

```
/// A styles part without `w:docDefaults` gets one that gives nothing,
/// where an absent or empty one would give Word's defaults.
```

```
// A first-page header without w:titlePg is never shown.
```

```
/// `ff01` to `ff03`: layout places a footer's frame from the text with no
/// wrap as Word does; every other frame is still approximated: in the
/// body, with another wrap, a written width (`fr08`), in a text box or a
/// table cell, first before space (`fr04`), after a table, or beside a
/// frame with another place.
```

```
// Word draws no fill from a row exception's shading, nor does the PDF.
```

```
/// Word allows no note in a header: layout leaves the reference out, and
/// preflight says so, with the header's location.
```

```
/// `r2`-`r4` (Word for Mac 16.115): these take Word's defaults, as a
/// package with neither part does, and are not reported.
```

`crates/docrs/tests/pdf_tables.rs`

```
/// Word for Mac's device unit: positions snap to it and lines are drawn in
/// whole units.
```

```
/// With an empty styles part: without one, layout adds Word's spacing.
```

```
/// A broken style's first dash and period, a 1 pt line drawn 0.96 thick
/// (Word for Mac's PDFs, as paragraph borders).
```

```
// A double's joins are Word's, checked below.
```

```
// Each line 0.96 thick, the gaps between them as wide.
```

```
// Word's two nested boxes: the outer rectangle unbroken across the top,
// and each cell's inner one, which no line crosses into the next.
```

```
// Word for Mac: 1.44 pt outside the text, inside the cell's margins.
```

```
// Word for Mac: the side lines fall outside the cell and are not seen.
```

```
// Word for Mac fills up to the side lines in a cell, closed or not.
```

```
// And leaves the between line's 1 pt space above it unfilled, without
// side lines.
```

```
// Between the side borders, 1 pt lines centred half a point right of
// the grid.
```

```
// Only the table's top and bottom cross the merged column: on each
// page, as Word closes and opens it at the break.
```

```
// The content fits between rows on the first page: aligned there.
```

```
// Content going on to the next page is drawn at the top.
```

```
// A merge that moves to the next page whole is aligned there.
```

```
// As wide as the outer cell, the nested table keeps its set width, as in
// Word for Mac (`beta-docs/probe-nested-565`), so it reaches past the
// cell's right edge by the margin and borders to its left.
```

```
// A `w:docDefaults` half left out takes Word's defaults; these take none.
```

```
// direct-formatted-table.nested-json: five tblHeader rows under a look
// with firstRow, each drawn in the first row's fill as Word does.
```

```
// Word for Mac's 3 pt and 0.5 pt lines end on the 540 pt margin.
```

```
// Each is centred 1.5 pt right of its grid line.
```

```
// Ten rows of 64.8 pt fill the 648 pt body, but the tenth leaves no room
// for the 3 pt bottom border Word closes the page with; the merge open
// at the break is closed too.
```

```
// The cut part closes after its last whole line, under the 0.5 pt rule
// above it, not at the page's bottom.
```

```
// A set width is kept, as in Word for Mac, in cells with 5.65 pt side
// margins too (`beta-docs/probe-nested-565`).
```

```
// A merge's text goes on into its next rows, and is clipped only below
// its last one.
```

`crates/docrs/tests/pdf_text.rs`

```
/// Word for Mac widens each glyph of a synthesized bold by 0.018 em, layout
/// measures it so, and the painter strokes it and scales it to 0.98.
```

```
/// Word for Mac sets leader characters at whole multiples of their advance
/// from the page's left edge, every one that fits between the tab's ends.
```

```
/// Word for Mac draws a heavy leader as the plain underscore, at the run's
/// size, as an underscore leader.
```

```
// The leader is drawn in the tab's font, which may be one the text
// does not use.
```

```
/// A bar tab is no stop: a tab after it goes on to the next. Word for Mac
/// strokes it 0.24 pt wide, its left edge at the stop, from each line's top
/// to its bottom, and on the paragraph's last line through its space after.
```

```
/// Word for Mac draws a literal U+0009 in `w:t` as a tab, in a footer as in
/// the body.
```

```
/// Word keeps a list's start at 0 or more; the schema's type is a 32-bit
/// integer. A label stays short at any start.
```

```
/// Word for Mac's list labels past each format's longest, and its 0.
```

```
// Nor does an unreached roman level take the space Word writes for 0.
```

```
/// Word spreads a justified line that ends in a line break, unless the
/// document sets `w:doNotExpandShiftReturn`.
```

```
// Word for Mac's shapes on Inter 11 pt (centre and width below the
// baseline, within Word's 0.24 pt grid); dash lengths are exact.
```

```
/// Word for Mac draws one underline under a stretch of mixed sizes, at
/// neither size's metrics (`pr-proof/pr65/mix-word.pdf`): its top and
/// thickness, in points below the baseline, for each case, within 0.3 pt.
/// Three-run stretches are further off (11 + 11 + 24: Word 3.12, ours 3.59).
```

```
/// Fill-in lines: a trailing underlined or struck tab is drawn to its
/// stop, and trailing no-break spaces are underlined; only trailing
/// ordinary spaces are left out, before a line break too.
```

```
/// Word for Mac numbers locked PAGE and NUMPAGES fields in headers and
/// footers, and keeps a locked body field's result.
```

```
/// A page number, and a page reference to a bookmark, in a paragraph that
/// runs on over pages show the page of the line holding them, not the
/// paragraph's first.
```
