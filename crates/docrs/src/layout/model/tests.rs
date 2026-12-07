use super::colour::Palette;
use super::look::{Border, BorderStyle};
use super::props::read_ppr;
use super::*;
use crate::Document;
use crate::Limits;
use crate::layout::fonts::{Face, Kerning};
use crate::wml::M;
use crate::xml::parse_str;

fn model(body: &str, styles: &str) -> Model {
    model_with(body, styles, "", Vec::new())
}

fn model_with(body: &str, styles: &str, settings: &str, own: Vec<Face>) -> Model {
    let doc = Document::new();
    let mut txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let styles_part = txn.part_related_by(&main, rt::STYLES).unwrap().unwrap();
    *txn.tree_mut(&main).unwrap() = parse_str(&format!(
        "<w:document xmlns:w=\"{W}\" xmlns:m=\"{M}\"><w:body>{body}</w:body></w:document>"
    ))
    .unwrap();
    let defaults = if styles.contains("<w:docDefaults") {
        ""
    } else {
        "<w:docDefaults><w:rPrDefault/><w:pPrDefault/></w:docDefaults>"
    };
    *txn.tree_mut(&styles_part).unwrap() = parse_str(&format!(
        "<w:styles xmlns:w=\"{W}\">{defaults}{styles}</w:styles>"
    ))
    .unwrap();
    if !settings.is_empty() {
        let part = txn.part_related_by(&main, rt::SETTINGS).unwrap().unwrap();
        *txn.tree_mut(&part).unwrap() = parse_str(settings).unwrap();
    }
    build(&txn, &main, &mut FontBook::new(own)).unwrap()
}

fn paras(blocks: &[Block]) -> Vec<&Para> {
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Para(p) => Some(p),
            Block::Table(_) => None,
        })
        .collect()
}

fn borders(para: &Para) -> ParaBorders {
    para.borders.as_deref().copied().unwrap_or_default()
}

fn border(style: BorderStyle, width: f64, space: f64, colour: Colour) -> Border {
    Border {
        style,
        width,
        space,
        colour,
        hairline: false,
    }
}

fn rgb(hex: &str) -> Rgb {
    colour::Rgb::hex(hex).unwrap()
}

const BOXED: &str = r#"<w:style w:type="paragraph" w:styleId="Boxed"><w:pPr><w:pBdr><w:top w:val="single" w:sz="8" w:space="1" w:color="FF0000"/><w:bottom w:val="double" w:sz="4" w:space="1" w:color="auto"/><w:between w:val="dotted" w:sz="4" w:space="1" w:color="4472C4" w:themeColor="accent1"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="E7E6E6" w:themeFill="background2"/></w:pPr></w:style>"#;

#[test]
fn paragraph_shading_and_borders_come_from_the_style_and_direct_formatting() {
    let body = concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="Boxed"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:pStyle w:val="Boxed"/><w:pBdr><w:left w:val="thick" w:sz="96"/><w:bottom w:val="nil"/></w:pBdr><w:shd w:val="clear" w:fill="auto"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:pBdr><w:start w:val="threeDEmboss" w:sz="200" w:space="99"/><w:right w:val="apples" w:sz="20"/></w:pBdr></w:pPr></w:p>"#,
    );
    let model = model(body, BOXED);
    let [styled, direct, odd] = paras(&model.blocks)[..] else {
        panic!()
    };
    assert_eq!(
        styled.shade,
        Some(rgb("EEECE1")),
        "the theme's, not the cached"
    );
    assert_eq!(
        borders(styled).top,
        Some(border(
            BorderStyle::Single,
            1.0,
            1.0,
            Colour::Rgb(rgb("FF0000"))
        ))
    );
    assert_eq!(
        borders(styled).bottom,
        Some(border(BorderStyle::Double, 0.5, 1.0, Colour::Auto))
    );
    assert_eq!(
        borders(styled).between.map(|b| b.colour),
        Some(Colour::Rgb(rgb("4F81BD")))
    );
    assert_eq!(borders(styled).left, None);

    assert_eq!(direct.shade, None, "an automatic fill is none");
    assert_eq!(
        borders(direct).top,
        borders(styled).top,
        "sides merge one by one"
    );
    assert_eq!(borders(direct).bottom, None);
    assert_eq!(
        borders(direct).left,
        Some(border(BorderStyle::Thick, 12.0, 0.0, Colour::Auto))
    );

    assert_eq!(
        borders(odd).left,
        Some(border(BorderStyle::ThreeDEmboss, 12.0, 31.0, Colour::Auto)),
        "clamped to 12 points wide and 31 away"
    );
    assert_eq!(
        borders(odd).right.map(|b| (b.style, b.width)),
        Some((BorderStyle::Art, 20.0))
    );
}

#[test]
fn a_zero_size_border_is_drawn_at_the_thinnest_and_takes_no_room() {
    let side = |sz: &str| format!(r#"<w:bottom w:val="single"{sz} w:space="1"/>"#);
    let body = format!(
        r#"<w:p><w:pPr><w:pBdr>{}</w:pBdr></w:pPr></w:p><w:p><w:pPr><w:pBdr>{}</w:pBdr></w:pPr></w:p><w:p><w:pPr><w:pBdr>{}</w:pBdr></w:pPr></w:p>"#,
        side(r#" w:sz="0""#),
        side(""),
        side(r#" w:sz="2""#)
    );
    let model = model(&body, "");
    let [zero, no_size, two] = paras(&model.blocks)[..] else {
        panic!()
    };
    let [zero, no_size, two] = [zero, no_size, two].map(|para| borders(para).bottom.unwrap());
    for hairline in [zero, no_size] {
        assert_eq!(
            (
                hairline.width,
                hairline.drawn_thickness(),
                hairline.thickness(),
                hairline.extent()
            ),
            (0.25, 0.25, 0.0, 1.0)
        );
    }
    assert_eq!(
        (two.width, two.thickness(), two.extent()),
        (0.25, 0.25, 1.25)
    );
}

#[test]
fn a_zero_size_cell_border_adds_nothing_to_the_row() {
    let style = r#"<w:style w:type="table" w:styleId="Header"><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders><w:bottom w:val="single" w:sz="0"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>"#;
    let rows = |look: &str, cell_borders: &str| {
        let row = format!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:tcBorders>{cell_borders}</w:tcBorders></w:tcPr><w:p/></w:tc></w:tr>"#
        );
        format!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Header"/><w:tblLook w:firstRow="{look}"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>{row}{row}</w:tbl>"#
        )
    };
    let body = [
        rows("1", ""),
        rows("0", r#"<w:bottom w:val="single" w:sz="0"/>"#),
        rows(
            "0",
            r#"<w:top w:val="single" w:sz="0"/><w:bottom w:val="single" w:sz="0"/>"#,
        ),
        rows("0", r#"<w:bottom w:val="single" w:sz="2"/>"#),
    ]
    .concat();
    let model = model(&body, style);
    let room: Vec<f64> = tables(&model)
        .iter()
        .map(|table| {
            table
                .rows
                .iter()
                .map(|row| row.border_top + row.border_bottom)
                .sum()
        })
        .collect();
    assert_eq!(room, [0.0, 0.0, 0.0, 0.5]);
}

fn tables(model: &Model) -> Vec<&Table> {
    model
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Table(t) => Some(t),
            Block::Para(_) => None,
        })
        .collect()
}

fn table_xml(style: &str, extra: &str, rows: usize, row_extra: impl Fn(usize) -> String) -> String {
    let cells = |row: usize| {
        (0..3)
            .map(|column| format!("<w:tc><w:p><w:r><w:t>r{row}c{column}</w:t></w:r></w:p></w:tc>"))
            .collect::<String>()
    };
    let rows: String = (0..rows)
        .map(|row| format!("<w:tr>{}{}</w:tr>", row_extra(row), cells(row)))
        .collect();
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="{style}"/>{extra}</w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>{rows}</w:tbl><w:p/>"#
    )
}

fn fills(table: &Table) -> Vec<Vec<Option<String>>> {
    table
        .rows
        .iter()
        .map(|row| {
            row.cells
                .iter()
                .map(|c| c.fill.map(|f| f.to_string()))
                .collect()
        })
        .collect()
}

fn cell_look<'m>(model: &'m Model, table: &Table, row: usize, column: usize) -> &'m Appearance {
    let Block::Para(para) = &table.rows[row].cells[column].blocks[0] else {
        panic!()
    };
    let Piece::Char { look, .. } = para.pieces[0] else {
        panic!()
    };
    &model.looks[look as usize]
}

const BANDED: &str = r#"<w:style w:type="table" w:styleId="Banded"><w:rPr><w:sz w:val="18"/></w:rPr><w:tblPr><w:tblStyleRowBandSize w:val="1"/><w:tblBorders><w:top w:val="single" w:sz="4" w:color="BFBFBF"/><w:bottom w:val="single" w:sz="4" w:color="BFBFBF"/><w:insideH w:val="single" w:sz="4" w:color="BFBFBF"/></w:tblBorders></w:tblPr><w:tcPr><w:tcBorders><w:left w:val="single" w:sz="48" w:color="FF0000"/></w:tcBorders><w:vAlign w:val="center"/></w:tcPr><w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="2F5496"/></w:tcPr></w:tblStylePr><w:tblStylePr w:type="band1Horz"><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="DEEAF6"/></w:tcPr></w:tblStylePr><w:tblStylePr w:type="firstCol"><w:rPr><w:i/></w:rPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="EEEEEE"/></w:tcPr></w:tblStylePr><w:tblStylePr w:type="lastRow"><w:rPr><w:b/></w:rPr><w:tcPr><w:tcBorders><w:top w:val="double" w:sz="4" w:color="2F5496"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>"#;

#[test]
fn conditional_formats_reach_cells_by_position_in_order() {
    let look = r#"<w:tblLook w:firstRow="1" w:lastRow="1" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>"#;
    let model = model(&table_xml("Banded", look, 5, |_| String::new()), BANDED);
    let table = tables(&model)[0];
    let header = Some("2F5496".to_string());
    let band = Some("DEEAF6".to_string());
    let column = Some("EEEEEE".to_string());
    assert_eq!(
        fills(table),
        [
            vec![header.clone(), header.clone(), header],
            vec![column.clone(), band.clone(), band.clone()],
            vec![column.clone(), None, None],
            vec![column.clone(), band.clone(), band],
            vec![column, None, None],
        ]
    );
    let first = cell_look(&model, table, 0, 1);
    assert!(first.bold && !first.italic);
    assert_eq!(first.colour.to_string(), "FFFFFF");
    assert!(
        cell_look(&model, table, 0, 0).italic,
        "first column and row"
    );
    assert!(cell_look(&model, table, 4, 1).bold);
    assert!(!cell_look(&model, table, 2, 1).bold);
    assert_eq!(cell_look(&model, table, 2, 1).size, 9.0);
    let above_last = table.edges.horizontal(4, 1).unwrap();
    assert_eq!(above_last.style, BorderStyle::Double);
    assert_eq!(
        table.edges.horizontal(3, 1).unwrap().style,
        BorderStyle::Single
    );
    assert_eq!(table.edges.vertical(1, 1), None);
    assert_eq!(table.rows[1].cells[1].valign, VAlign::Center);
}

#[test]
fn without_a_look_the_table_shows_the_first_row_column_and_row_bands() {
    let model = model(&table_xml("Banded", "", 3, |_| String::new()), BANDED);
    let fills = fills(tables(&model)[0]);
    assert_eq!(fills[0][2].as_deref(), Some("2F5496"));
    assert_eq!(fills[1][0].as_deref(), Some("EEEEEE"));
    assert_eq!(fills[1][2].as_deref(), Some("DEEAF6"));
}

#[test]
fn cnf_style_does_not_move_a_cell_into_a_format() {
    let claims_first_row = |row: usize| {
        if row == 2 {
            r#"<w:trPr><w:cnfStyle w:val="100000000000" w:firstRow="1"/></w:trPr>"#.to_string()
        } else {
            String::new()
        }
    };
    let look = r#"<w:tblLook w:val="0420"/>"#;
    let with = model(&table_xml("Banded", look, 4, claims_first_row), BANDED);
    let without = model(&table_xml("Banded", look, 4, |_| String::new()), BANDED);
    assert_eq!(fills(tables(&with)[0]), fills(tables(&without)[0]));
    assert_eq!(fills(tables(&with)[0])[2][1], None);
}

#[test]
fn a_row_exception_gives_its_row_table_borders_but_no_fill() {
    let exception = |row: usize| {
        if row == 1 {
            r#"<w:tblPrEx><w:tblBorders><w:top w:val="single" w:sz="24" w:color="00FF00"/><w:insideH w:val="single" w:sz="24" w:color="00FF00"/><w:insideV w:val="dashed" w:sz="8" w:color="0000FF"/></w:tblBorders><w:shd w:val="clear" w:fill="FFFF00"/></w:tblPrEx>"#.to_string()
        } else {
            String::new()
        }
    };
    let look = r#"<w:tblLook w:val="0600"/>"#;
    let model = model(&table_xml("Banded", look, 3, exception), BANDED);
    let table = tables(&model)[0];
    let above = table.edges.horizontal(1, 0).unwrap();
    assert_eq!(
        (above.style, above.width),
        (BorderStyle::Single, 3.0),
        "its insideH beats the table's"
    );
    let below = table.edges.horizontal(2, 0).unwrap();
    assert_eq!(below.width, 3.0, "the row's own bottom edge is its insideH");
    assert_eq!(
        table.edges.vertical(1, 1).unwrap().style,
        BorderStyle::Dashed
    );
    assert_eq!(table.edges.vertical(0, 1), None);
    assert_eq!(fills(table)[1], vec![None; 3]);
}

#[test]
fn a_style_format_beats_a_row_exception_and_a_cell_nil_stops_both() {
    let exception = |row: usize| {
        match row {
        0 => r#"<w:tblPrEx><w:shd w:val="clear" w:fill="FFFF00"/></w:tblPrEx>"#.to_string(),
        3 => r#"<w:tblPrEx><w:tblBorders><w:insideH w:val="thick" w:sz="4"/></w:tblBorders></w:tblPrEx>"#.to_string(),
        _ => String::new(),
    }
    };
    let look = r#"<w:tblLook w:val="0660"/>"#;
    let xml = table_xml("Banded", look, 4, exception).replacen(
        "<w:tc><w:p><w:r><w:t>r3c2",
        r#"<w:tc><w:tcPr><w:tcBorders><w:top w:val="nil"/></w:tcBorders></w:tcPr><w:p><w:r><w:t>r3c2"#,
        1,
    );
    let model = model(&xml, BANDED);
    let table = tables(&model)[0];
    assert_eq!(
        fills(table)[0][0].as_deref(),
        Some("2F5496"),
        "the first row's fill"
    );
    assert_eq!(
        table.edges.horizontal(3, 0).unwrap().style,
        BorderStyle::Double
    );
    let above_nil = table.edges.horizontal(3, 2).unwrap();
    assert_eq!(
        (above_nil.style, above_nil.colour.to_string()),
        (BorderStyle::Single, "BFBFBF".to_string())
    );
}

#[test]
fn a_vertical_merge_keeps_its_first_cell_s_fill_and_alignment() {
    let body = r#"<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:shd w:val="clear" w:fill="FFC000"/><w:vAlign w:val="bottom"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:gridSpan w:val="1"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#;
    let model = model(body, "");
    let table = tables(&model)[0];
    let first: Vec<_> = table
        .rows
        .iter()
        .map(|r| (r.cells[0].fill, r.cells[0].valign))
        .collect();
    let orange = Some(rgb("FFC000"));
    assert_eq!(
        first,
        [
            (orange, VAlign::Bottom),
            (orange, VAlign::Bottom),
            (orange, VAlign::Bottom),
            (None, VAlign::Top)
        ]
    );
}

#[test]
fn small_capitals_and_their_spaces_are_four_fifths_rounded_to_a_half_point() {
    use super::look::Caps;
    assert_eq!(Caps::Small.apply('a', 11.0), ('A', 9.0));
    assert_eq!(Caps::Small.apply(' ', 11.0), (' ', 9.0));
    assert_eq!(Caps::Small.apply('a', 12.0), ('A', 9.5));
    assert_eq!(Caps::Small.apply('A', 11.0), ('A', 11.0));
    assert_eq!(Caps::All.apply('a', 11.0), ('A', 11.0));
}

#[test]
fn a_synthesized_bold_widens_each_glyph_by_a_fiftieth_of_its_size_and_leaves_spaces() {
    let run = |font: &str, bold: &str| {
        format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/>{bold}<w:sz w:val="18"/></w:rPr><w:t xml:space="preserve">x x&#160;x</w:t></w:r></w:p>"#
        )
    };
    let body = [
        run("Segoe UI Light", ""),
        run("Segoe UI Light", "<w:b/>"),
        run("Arial", "<w:b/>"),
    ]
    .concat();
    let model = model(&body, "");
    let [regular, synthesized, arial] = paras(&model.blocks)[..] else {
        panic!()
    };
    let (regular, synthesized) = (widths(regular), widths(synthesized));
    assert!((synthesized[0] - regular[0] - 0.18).abs() < 1e-9);
    assert_eq!(synthesized[1], regular[1]);
    assert_eq!(synthesized[3], regular[3]);
    assert_eq!(widths(arial)[0], 9.0 * 1139.0 / 2048.0);
}

fn text(para: &Para) -> String {
    para.pieces
        .iter()
        .map(|piece| match piece {
            Piece::Char { ch, .. } => *ch,
            Piece::LineBreak { .. } => '\n',
            _ => '?',
        })
        .collect()
}

fn widths(para: &Para) -> Vec<f64> {
    para.pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Char { width, .. } => Some(*width),
            _ => None,
        })
        .collect()
}

#[test]
fn kerning_runs_on_across_runs_of_the_same_look() {
    let arial =
        r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:kern w:val="2"/><w:sz w:val="20"/>"#;
    let run =
        |rpr: &str, text: &str| format!(r#"<w:r><w:rPr>{rpr}</w:rPr><w:t>{text}</w:t></w:r>"#);
    let bold = format!("{arial}<w:b/>");
    let page_number = format!(r#"<w:r><w:rPr>{arial}</w:rPr><w:pgNum/></w:r>"#);
    let cached_page = format!(
        r#"<w:fldSimple w:instr=" PAGE ">{}</w:fldSimple>"#,
        run(arial, "V")
    );
    let field_end = format!(
        r#"<w:r><w:rPr>{arial}</w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:rPr>{arial}</w:rPr><w:instrText> QUOTE "x" </w:instrText></w:r><w:r><w:rPr>{arial}</w:rPr><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:rPr>{arial}</w:rPr><w:fldChar w:fldCharType="end"/><w:t>V</w:t></w:r>"#,
        run(arial, "A")
    );
    let body = [
        format!("<w:p>{}</w:p>", run(arial, "AV")),
        format!("<w:p>{}{}</w:p>", run(arial, "A"), run(arial, "V")),
        format!("<w:p>{}{}</w:p>", run(arial, "A"), run(&bold, "V")),
        format!(
            "<w:p>{}{page_number}{}</w:p>",
            run(arial, "A"),
            run(arial, "V")
        ),
        format!("<w:p>{}{cached_page}</w:p>", run(arial, "A")),
        format!("<w:p>{field_end}</w:p>"),
        format!(
            r#"<w:p>{}<w:r><w:rPr>{arial}</w:rPr><w:lastRenderedPageBreak/><w:t>V</w:t></w:r></w:p>"#,
            run(arial, "A")
        ),
    ]
    .concat();
    let model = model(&body, "");
    let [
        one,
        split,
        bold,
        page_number,
        cached_page,
        field_end,
        rendered_break,
    ] = paras(&model.blocks)[..]
    else {
        panic!()
    };
    let a = widths(one)[0];
    let plain = 10.0 * 1366.0 / 2048.0;
    assert!(a < plain - 0.5, "AV kerns");
    assert_eq!(widths(split)[0], a);
    assert_eq!(widths(bold)[0], plain, "not across a change of look");
    assert_eq!(widths(page_number)[0], plain, "a page number between");
    assert_eq!(
        widths(cached_page)[0],
        plain,
        "a PAGE field's cached result"
    );
    assert_eq!(widths(field_end)[0], plain, "after a field's end");
    assert_eq!(
        widths(rendered_break)[0],
        a,
        "a page break Word last rendered"
    );
}

#[test]
fn kerning_starts_at_the_size_w_kern_gives() {
    let para = |from: u32| {
        format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:kern w:val="{from}"/><w:sz w:val="20"/></w:rPr><w:t>AV</w:t></w:r></w:p>"#
        )
    };
    let model = model(&[para(20), para(21)].concat(), "");
    let [at, above] = paras(&model.blocks)[..] else {
        panic!()
    };
    let plain = 10.0 * 1366.0 / 2048.0;
    assert!(widths(at)[0] < plain - 0.5);
    assert_eq!(widths(above)[0], plain);
}

#[test]
fn kerning_takes_gpos_pairs_in_mode_15_and_the_kern_table_below() {
    const LINES: [&str; 10] = [
        "Wave To Yard AV Ta Te Vo Ya LT ry ve",
        "Toward Average Yearly Value Tax Avoidance",
        "We vary travel days, yet away from the valley",
        "Typography: kerning pairs Te To Ta Tr Tw Ty",
        "AVAVAVAVAVAVAVAVAVAVAVAVAVAVAVAV",
        "LTLTLTLTLTLT VAVAVAVA WAWAWAWA",
        "Your fees are reviewed yearly; a review may vary.",
        "P. F. Y. T. V. W. r. y. v. w. f. 7. 4.",
        "llllllllll sasasasasa itititititit",
        "Ty Tu Te Ta To Tr Ts Tw Ty Tc Td Tg Tm Tn Tp Tq",
    ];
    const BELOW_15: [[f64; 10]; 2] = [
        [
            179.96, 220.19, 226.95, 212.79, 211.57, 193.99, 247.05, 145.70, 137.54, 222.09,
        ],
        [
            203.69, 237.83, 242.27, 238.91, 252.51, 231.78, 263.46, 157.68, 140.78, 262.60,
        ],
    ];
    const MODE_15: [[f64; 10]; 2] = [
        [
            179.96, 220.13, 226.85, 212.68, 211.57, 193.99, 246.92, 145.70, 135.97, 222.09,
        ],
        [
            205.39, 239.06, 242.27, 242.16, 252.51, 232.45, 264.78, 167.24, 140.78, 264.60,
        ],
    ];
    let body: String = ["Aptos", "Palatino Linotype"]
        .iter()
        .flat_map(|font| {
            LINES.iter().map(move |line| {
                format!(
                    r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:kern w:val="2"/><w:sz w:val="24"/></w:rPr><w:t>{line}</w:t></w:r></w:p>"#
                )
            })
        })
        .collect();
    let compat = |mode: &str| {
        format!(
            r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat>"#
        )
    };
    for (mode, word) in [
        ("none", BELOW_15),
        ("12", BELOW_15),
        ("14", BELOW_15),
        ("15", MODE_15),
    ] {
        let compat = if mode == "none" {
            String::new()
        } else {
            compat(mode)
        };
        let settings = format!(r#"<w:settings xmlns:w="{W}">{compat}</w:settings>"#);
        let model = model_with(&body, "", &settings, Vec::new());
        let measured: Vec<f64> = paras(&model.blocks)
            .iter()
            .map(|para| widths(para).iter().sum())
            .collect();
        for (at, (ours, word)) in measured.iter().zip(word.as_flattened()).enumerate() {
            assert!(
                (ours - word).abs() < 0.15,
                "mode {mode}, line {at}: {ours:.2} where Word draws {word:.2}"
            );
        }
    }
}

const SQUARE: &str = "<m:oMath><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>";

#[test]
fn an_inline_equation_is_its_linear_text_where_it_stands() {
    let body = format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">a </w:t></w:r>{SQUARE}<w:r><w:t xml:space=\"preserve\"> b</w:t></w:r></w:p>"
    );
    let model = model(&body, "");
    let para = paras(&model.blocks)[0];
    assert_eq!(
        text(para),
        "a x2  b",
        "Cambria Math's space after the script"
    );
    assert_eq!(para.align, Align::Left);
    let [equation] = &para.equations[..] else {
        panic!()
    };
    assert_eq!(equation.pieces, 2..5);
    assert_eq!(equation.text, "x^2", "the text a reader extracts");
}

#[test]
fn a_script_is_set_small_and_raised_and_its_line_extent_moves_with_it() {
    let model = model(&format!("<w:p><w:r><w:t>x</w:t></w:r>{SQUARE}</w:p>"), "");
    let para = paras(&model.blocks)[0];
    let piece = |at: usize| match para.pieces[at] {
        Piece::Char {
            width,
            metric,
            look,
            ..
        } => (
            width,
            model.metrics[metric as usize],
            model.looks[look as usize],
        ),
        _ => panic!(),
    };
    let (_, text, _) = piece(0);
    let (_, base, base_look) = piece(1);
    let (two_width, two, two_look) = piece(2);
    assert_eq!((base.height, base.ascent), (text.height, text.ascent));
    assert!(base_look.italic, "a letter without m:sty is slanted");
    let (scale, shift) = (math::CAMBRIA_MATH.script, math::CAMBRIA_MATH.up);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(two_look.size, 10.0 * scale) && close(two_look.rise, 10.0 * shift));
    assert!(two_width < widths(para)[0]);
    assert!(close(two.ascent, text.ascent * scale + 10.0 * shift));
    assert!(
        two.ascent > text.ascent,
        "the raised 2 makes the line taller"
    );
}

#[test]
fn a_display_equation_is_as_tall_as_its_stack() {
    let fraction =
        "<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>";
    let body = format!(
        "<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><m:oMathPara><m:oMath>{fraction}</m:oMath></m:oMathPara></w:p><w:p><w:bookmarkStart w:id=\"0\" w:name=\"f\"/><m:oMath>{fraction}</m:oMath></w:p><w:p><w:r><w:t>y</w:t></w:r><m:oMath>{fraction}</m:oMath></w:p>"
    );
    let model = model(&body, "");
    let [text, display, lone, inline] = paras(&model.blocks)[..] else {
        panic!()
    };
    let metric = |para: &Para| match para.pieces.last() {
        Some(Piece::Char { metric, .. }) => model.metrics[*metric as usize],
        _ => panic!(),
    };
    let line = model.metrics[text.mark as usize];
    let (tall, single) = (metric(display), metric(inline));
    assert_eq!((single.height, single.ascent), (line.height, line.ascent));
    assert_eq!(tall.height, 2.0 * line.height, "numerator over denominator");
    assert_eq!(tall.ascent, line.ascent + line.height / 2.0);
    assert_eq!(
        (display.align, lone.align, inline.align),
        (Align::Center, Align::Center, Align::Left)
    );
    assert_eq!(
        metric(lone).height,
        tall.height,
        "alone in its paragraph, it is a display"
    );
}

#[test]
fn a_display_equation_is_a_line_of_its_own_aligned_by_its_jc() {
    let display = |jc: &str| format!("<m:oMathPara>{jc}{SQUARE}{SQUARE}</m:oMathPara>");
    let body = [
        format!("<w:p>{}</w:p>", display("")),
        format!(
            "<w:p>{}</w:p>",
            display(r#"<m:oMathParaPr><m:jc m:val="left"/></m:oMathParaPr>"#)
        ),
        format!(
            "<w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr><w:r><w:t>Then</w:t></w:r>{}<w:r><w:t>so.</w:t></w:r></w:p>",
            display("")
        ),
    ]
    .concat();
    let model = model(&body, "");
    let [centred, left, mixed] = paras(&model.blocks)[..] else {
        panic!()
    };
    assert_eq!(text(centred), "x2 \nx2 ");
    assert_eq!(centred.align, Align::Center, "Word's centerGroup");
    assert_eq!(left.align, Align::Left);
    assert_eq!(text(mixed), "Then\nx2 \nx2 \nso.");
    assert_eq!(mixed.align, Align::Right, "the paragraph's, for its text");
}

#[test]
fn equations_use_cambria_math_only_when_it_is_supplied() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fonts/inter/Inter[opsz,wght].ttf"
    );
    let data = std::fs::read(path).unwrap();
    let cambria_math = Face::parse(&data, "Cambria Math", false, false).unwrap();
    let named = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr><m:t>x</m:t></m:r>"#;
    let unnamed = "<m:r><m:t>^2</m:t></m:r>";
    let other_hansi = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Unsupplied Sans"/></w:rPr><m:t>ε</m:t></m:r>"#;
    let body = format!(
        "<w:p><w:r><w:t>x^2ε</w:t></w:r><m:oMath>{named}{unnamed}{other_hansi}</m:oMath></w:p>"
    );
    let widths_of = |model: &Model| {
        let widths = widths(paras(&model.blocks)[0]);
        let (text, math) = widths.split_at(4);
        (text.to_vec(), math.to_vec())
    };
    let unsupplied = model(&body, "");
    let (text, math) = widths_of(&unsupplied);
    assert_eq!(math, text, "the paragraph's font, in both slots");
    let (text, math) = widths_of(&model_with(&body, "", "", vec![cambria_math.clone()]));
    let size = 10.0;
    let expected: Vec<f64> = "x^2ε"
        .chars()
        .map(|c| cambria_math.advance(c) * size)
        .collect();
    assert_eq!(
        math, expected,
        "an unsupplied hAnsi font takes Cambria Math too"
    );
    assert_ne!(math, text);
}

#[test]
fn scripts_are_set_as_cambria_math_sets_them_whatever_font_draws_them() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fonts/inter/Inter[opsz,wght].ttf"
    );
    let without_math_table =
        Face::parse(&std::fs::read(path).unwrap(), "Cambria Math", false, false).unwrap();
    assert_eq!(without_math_table.math_scripts(), None);
    let body = format!("<w:p>{SQUARE}</w:p>");
    let size_of_two = |model: &Model| {
        let para = paras(&model.blocks)[0];
        para.pieces
            .iter()
            .find_map(|piece| match piece {
                Piece::Char { ch: '2', look, .. } => Some(model.looks[*look as usize].size),
                _ => None,
            })
            .unwrap()
    };
    assert!((size_of_two(&model(&body, "")) - 7.3).abs() < 1e-9);
    let supplied = model_with(&body, "", "", vec![without_math_table]);
    assert!(
        (size_of_two(&supplied) - 7.3).abs() < 1e-9,
        "a supplied Cambria Math without a MATH table takes Word's copy's"
    );
}

const DEFAULT_TABLE: &str = r#"<w:style w:type="table" w:default="1" w:styleId="N"/>"#;

#[test]
fn cells_sit_on_the_grid_and_the_table_on_its_indent() {
    let body = r#"<w:tbl><w:tblPr><w:tblInd w:w="720" w:type="dxa"/><w:tblCellMar><w:left w:w="200" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="1000"/><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:trPr><w:gridBefore w:val="1"/></w:trPr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#;
    let centred = body.replace(
        r#"<w:tblInd w:w="720" w:type="dxa"/>"#,
        r#"<w:jc w:val="center"/>"#,
    );
    let compat = |mode: &str| {
        format!(
            r#"<w:settings xmlns:w="{W}"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#
        )
    };
    let table = |body: &str, settings: &str| {
        let model = model_with(body, DEFAULT_TABLE, settings, Vec::new());
        tables(&model)[0].clone()
    };
    let word_2013 = table(body, &compat("15"));
    assert_eq!(word_2013.grid, [0.0, 50.0, 150.0, 300.0]);
    let cell = &word_2013.rows[0].cells[0];
    assert_eq!((cell.column, cell.width), (1, 250.0));
    assert_eq!(word_2013.left(468.0), 36.0);
    assert_eq!(table(body, &compat("14")).left(468.0), 26.0);
    assert_eq!(
        table(
            body,
            "<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>"
        )
        .left(468.0),
        26.0
    );
    assert_eq!(
        table(&centred, &compat("14")).left(468.0),
        84.0,
        "no outdent when centred"
    );
}

#[test]
fn only_the_default_table_style_s_family_hangs_its_styled_margin_out() {
    let body = r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/></w:tblPr><w:tblGrid><w:gridCol w:w="1000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#;
    let left = |based_on: &str| {
        let styles = format!(
            r#"<w:style w:type="table" w:default="1" w:styleId="N"/><w:style w:type="table" w:styleId="T">{based_on}<w:tblPr><w:tblCellMar><w:left w:w="200" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#
        );
        let model = model_with(body, &styles, "", Vec::new());
        tables(&model)[0].left(468.0)
    };
    assert_eq!(left(""), 0.0);
    assert_eq!(left(r#"<w:basedOn w:val="N"/>"#), -10.0);
}

#[test]
fn a_bordered_table_and_its_text_sit_where_word_puts_them() {
    let place = |mode: &str, margin: u32, style: &str| {
        let borders: String = ["left", "right", "insideV"]
            .iter()
            .map(|side| format!(r#"<w:{side} w:val="{style}" w:sz="4"/>"#))
            .collect();
        let body = format!(
            r#"<w:tbl><w:tblPr><w:tblBorders>{borders}</w:tblBorders><w:tblCellMar><w:left w:w="{margin}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#
        );
        let settings = format!(
            r#"<w:settings xmlns:w="{W}"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#
        );
        let model = model_with(&body, DEFAULT_TABLE, &settings, Vec::new());
        let table = tables(&model)[0];
        let left = table.left(468.0);
        let text = left + table.shift + table.rows[0].cells[0].margins[2];
        (
            (left * 100.0).round() / 100.0,
            (text * 100.0).round() / 100.0,
        )
    };
    assert_eq!(place("15", 108, "single"), (0.0, 5.65));
    assert_eq!(place("14", 108, "single"), (-5.65, 0.0));
    assert_eq!(place("12", 0, "single"), (-0.25, 0.25));
    assert_eq!(place("15", 0, "double"), (0.0, 1.5));
}

#[test]
fn an_equation_after_a_page_field_keeps_its_pieces_when_the_field_is_shown() {
    use crate::layout::fields::{Context, Number, NumberFormat, Values, show};
    let field = r#"<w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple>"#;
    let mut model = model(&format!("<w:p>{field}{SQUARE}</w:p>"), "");
    let values = Values {
        pages: None,
        section_pages: Vec::new(),
        bookmarks: Default::default(),
        paragraphs: Default::default(),
    };
    let page = Number {
        shown: 1000,
        format: NumberFormat::Arabic,
        section: 0,
    };
    show(
        &mut model.blocks,
        &Context {
            values: &values,
            page: Some(page),
        },
    );
    let para = paras(&model.blocks)[0];
    let equation = &para.equations[0];
    let drawn: String = text(para).chars().skip(equation.pieces.start).collect();
    assert_eq!(text(para), "1000x2 ");
    assert_eq!(equation.pieces.end, para.pieces.len());
    assert_eq!(drawn, "x2 ");
}

#[test]
fn without_the_override_setting_normal_s_size_and_left_alignment_give_way_to_the_table_style() {
    let styles = format!(
        r#"{BANDED}<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:pPr><w:jc w:val="left"/></w:pPr><w:rPr><w:sz w:val="24"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Big"><w:basedOn w:val="Normal"/><w:rPr><w:sz w:val="28"/></w:rPr></w:style>"#
    )
    .replace(
        "<w:rPr><w:sz w:val=\"18\"/></w:rPr><w:tblPr>",
        "<w:pPr><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:sz w:val=\"18\"/></w:rPr><w:tblPr>",
    );
    let body = table_xml("Banded", r#"<w:tblLook w:val="0000"/>"#, 1, |_| {
        String::new()
    })
    .replacen(
        "<w:p><w:r><w:t>r0c1",
        r#"<w:p><w:pPr><w:pStyle w:val="Big"/></w:pPr><w:r><w:t>r0c1"#,
        1,
    );
    let settings = |value: &str| {
        format!(
            r#"<w:settings xmlns:w="{W}"><w:compat><w:compatSetting w:name="overrideTableStyleFontSizeAndJustification" w:uri="http://schemas.microsoft.com/office/word" w:val="{value}"/></w:compat></w:settings>"#
        )
    };
    let para = |model: &Model, column: usize| {
        let Block::Para(para) = &tables(model)[0].rows[0].cells[column].blocks[0] else {
            panic!()
        };
        para.align
    };
    let word_2007 = model_with(&body, &styles, &settings("0"), Vec::new());
    let table = tables(&word_2007)[0];
    assert_eq!(
        cell_look(&word_2007, table, 0, 0).size,
        9.0,
        "Normal's 12 points give way"
    );
    assert_eq!(para(&word_2007, 0), Align::Center);
    assert_eq!(
        cell_look(&word_2007, table, 0, 1).size,
        14.0,
        "not a size from Normal"
    );
    let standard = model_with(&body, &styles, &settings("1"), Vec::new());
    let table = tables(&standard)[0];
    assert_eq!(cell_look(&standard, table, 0, 0).size, 12.0);
    assert_eq!(para(&standard, 0), Align::Left);
}

#[test]
fn a_band_size_past_32_bits_reads_as_the_largest() {
    let body = table_xml(
        "Banded",
        r#"<w:tblStyleRowBandSize w:val="18446744073709551615"/>"#,
        4,
        |_| String::new(),
    );
    let model = model(&body, BANDED);
    let table = tables(&model)[0];
    assert_eq!(
        fills(table)[1],
        fills(table)[3],
        "one band below the header"
    );
}

#[test]
fn cells_past_the_grid_s_last_column_follow_the_cell_before() {
    let cells: String = (0..70)
        .map(|_| r#"<w:tc><w:tcPr><w:tcW w:w="200" w:type="dxa"/></w:tcPr><w:p/></w:tc>"#)
        .collect();
    let body = format!("<w:tbl><w:tr>{cells}</w:tr></w:tbl><w:p/>");
    let model = model(&body, "");
    let table = tables(&model)[0];
    let lefts: Vec<f64> = table.cell_lefts(0).collect();
    let expected: Vec<f64> = (0..70).map(|i| f64::from(i) * 10.0).collect();
    assert_eq!(lefts, expected);
}

#[test]
fn outline_levels_follow_the_style_chain_and_built_in_heading_names() {
    let styles = concat!(
        r#"<w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Chapter"><w:name w:val="Chapter"/><w:basedOn w:val="H1"/></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Toc"><w:name w:val="TOC Heading"/><w:basedOn w:val="H1"/><w:pPr><w:outlineLvl w:val="9"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Deep"><w:name w:val="Heading 9"/><w:pPr><w:outlineLvl w:val="2"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Odd"><w:name w:val="heading 10"/></w:style>"#,
    );
    let para = |style: &str, direct: &str| {
        format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{direct}</w:pPr></w:p>"#)
    };
    let body = [
        para("H1", ""),
        para("Chapter", ""),
        para("Toc", ""),
        para("Deep", ""),
        para("Odd", ""),
        para("Odd", r#"<w:outlineLvl w:val="4"/>"#),
        para("H1", r#"<w:outlineLvl w:val="9"/>"#),
    ]
    .concat();
    let model = model(&body, styles);
    let levels: Vec<Option<u8>> = paras(&model.blocks).iter().map(|p| p.outline).collect();
    assert_eq!(
        levels,
        [Some(0), Some(0), None, Some(2), None, Some(4), None]
    );
}

#[test]
fn bookmarks_keep_the_piece_they_stand_before() {
    let body = concat!(
        r#"<w:p><w:bookmarkStart w:id="0" w:name="start"/><w:r><w:t>ab</w:t></w:r>"#,
        r#"<w:bookmarkStart w:id="1" w:name="middle"/><w:r><w:t>c</w:t></w:r>"#,
        r#"<w:bookmarkStart w:id="2" w:name="end"/></w:p>"#,
    );
    let model = model(body, "");
    let marks: Vec<(&str, u32)> = paras(&model.blocks)[0]
        .bookmarks
        .iter()
        .map(|b| (b.name.as_str(), b.piece))
        .collect();
    assert_eq!(marks, [("start", 0), ("middle", 2), ("end", 3)]);
}

#[test]
fn a_paragraph_keeps_64_tab_stops_shared_with_the_next_alike() {
    let stops = |from: usize| -> String {
        (from..from + 200)
            .map(|n| format!(r#"<w:tab w:val="left" w:pos="{}"/>"#, n * 20))
            .collect()
    };
    let style = format!(
        r#"<w:style w:type="paragraph" w:styleId="T"><w:pPr><w:tabs>{}</w:tabs></w:pPr></w:style>"#,
        stops(1)
    );
    let styled = r#"<w:p><w:pPr><w:pStyle w:val="T"/></w:pPr></w:p>"#;
    let direct = format!(
        r#"<w:p><w:pPr><w:tabs>{}</w:tabs></w:pPr></w:p>"#,
        stops(1000)
    );
    let model = model(&format!("{styled}{styled}{direct}{styled}"), &style);
    let [first, _, direct, last] = paras(&model.blocks)[..] else {
        panic!()
    };
    let counts = [first, direct, last].map(|para| para.tabs.len());
    assert_eq!(counts, [64, 64, 64]);
    assert_ne!(first.tabs[0].pos, direct.tabs[0].pos);
    assert!(std::ptr::eq(first.tabs.as_ptr(), last.tabs.as_ptr()));
}

#[test]
fn many_w_tabs_in_one_ppr_share_the_64() {
    let stops: String = ["left", "clear"]
        .iter()
        .flat_map(|kind| {
            (1..=64).map(move |n| format!(r#"<w:tab w:val="{kind}" w:pos="{}"/>"#, n * 20))
        })
        .collect();
    let ppr = format!(
        "<w:pPr>{}</w:pPr>",
        format!("<w:tabs>{stops}</w:tabs>").repeat(10)
    );
    let xml = format!(r#"<root xmlns:w="{}">{ppr}</root>"#, crate::wml::W);
    let tree = crate::xml::parse_str(&xml).unwrap();
    let ppr = tree.child_elements(tree.root()).next();
    assert_eq!(read_ppr(&tree, ppr, &Palette::default()).tabs.len(), 128);
}

#[test]
fn a_paragraphs_fields_are_shown_in_one_pass_that_keeps_its_marks_in_place() {
    use crate::layout::fields::{Context, Number, NumberFormat, Values, show_para};

    let body = format!(
        "<w:p>{}<w:r><w:t>{}</w:t></w:r></w:p>",
        "<w:r><w:pgNum/></w:r>".repeat(200),
        "a".repeat(2_000)
    );
    let mut model = model(&body, "");
    let Block::Para(para) = &mut model.blocks[0] else {
        panic!()
    };
    let end = para.pieces.len() as u32;
    para.bookmarks.push(Bookmark {
        name: "end".to_string(),
        piece: end,
    });
    let at = Position {
        from: Relative::Character,
        place: Place::Offset(0.0),
    };
    para.anchors.push(Anchor {
        object: 0,
        id: None,
        piece: end - 1,
        x: at,
        y: at,
        behind: false,
        order: 0,
        wrap: Wrap::None,
        wrap_text: None,
        polygon: Vec::new(),
        distance: [0.0; 4],
    });
    para.equations.push(Equation {
        pieces: end as usize - 3..end as usize,
        text: "aaa".to_string(),
    });
    let stored = para.pieces.len() - 2_000;
    let page = Number {
        shown: 100,
        format: NumberFormat::Arabic,
        section: 0,
    };
    let context = Context {
        values: &Values::default(),
        page: Some(page),
    };
    let length = para.pieces.len();
    let (moved, _) = show_para(para, &context);
    assert_eq!(moved, length + 200 * "100".len());
    let shown = 200 * "100".len() - stored;
    assert_eq!(para.pieces.len(), end as usize + shown);
    let end = end + shown as u32;
    assert_eq!(para.bookmarks[0].piece, end);
    assert_eq!(para.anchors[0].piece, end - 1);
    assert_eq!(para.equations[0].pieces, end as usize - 3..end as usize);
    assert_eq!(para.fields[199].pieces, 597..600);
}

#[test]
fn a_clear_tab_in_the_document_defaults_is_no_stop_and_removes_none() {
    let tab = |kind: &str| format!(r#"<w:tab w:val="{kind}" w:pos="5000"/>"#);
    for (tabs, stops) in [
        (tab("clear"), vec![]),
        (tab("left") + &tab("clear"), vec![250.0]),
    ] {
        let defaults = format!(
            "<w:docDefaults><w:pPrDefault><w:pPr><w:tabs>{tabs}</w:tabs></w:pPr></w:pPrDefault></w:docDefaults>"
        );
        let model = model("<w:p/>", &defaults);
        let found: Vec<f64> = paras(&model.blocks)[0].tabs.iter().map(|t| t.pos).collect();
        assert_eq!(found, stops, "{tabs}");
    }
}

#[test]
fn paragraphs_share_one_copy_of_the_default_style_id() {
    let id = "s".repeat(1_000);
    let style = format!(r#"<w:style w:type="paragraph" w:default="1" w:styleId="{id}"/>"#);
    let model = model("<w:p/><w:p/>", &style);
    let [first, second] = paras(&model.blocks)[..] else {
        panic!()
    };
    assert_eq!(first.style.len(), 1_000);
    assert!(std::ptr::eq(first.style.as_ptr(), second.style.as_ptr()));
}

#[test]
fn a_list_suffix_is_a_tab_a_space_or_nothing() {
    let level = |id: usize, suff: &str| {
        format!(
            r#"<w:abstractNum w:abstractNumId="{id}"><w:lvl w:ilvl="0"><w:lvlText w:val="1."/>{suff}</w:lvl></w:abstractNum><w:num w:numId="{id}"><w:abstractNumId w:val="{id}"/></w:num>"#
        )
    };
    let suffixes = [
        String::new(),
        r#"<w:suff w:val="tab"/>"#.to_string(),
        r#"<w:suff w:val="space"/>"#.to_string(),
        r#"<w:suff w:val="nothing"/>"#.to_string(),
        format!(r#"<w:suff w:val="{}"/>"#, "s".repeat(100_000)),
    ];
    let numbering: String = suffixes
        .iter()
        .enumerate()
        .map(|(id, s)| level(id + 1, s))
        .collect();
    let body: String = (1..=suffixes.len())
        .map(|id| {
            format!(r#"<w:p><w:pPr><w:numPr><w:numId w:val="{id}"/></w:numPr></w:pPr></w:p>"#)
        })
        .collect();
    let model = limited_list(&Limits::default(), &body, &numbering).unwrap();
    let kinds: Vec<(bool, bool)> = paras(&model.blocks)
        .iter()
        .map(|para| {
            let label = para.label.as_ref().unwrap();
            (label.tab, label.space > 0.0)
        })
        .collect();
    let (tab, space, nothing) = ((true, false), (false, true), (false, false));
    assert_eq!(kinds, [tab, tab, space, nothing, nothing]);
}

#[test]
fn a_label_takes_the_height_of_the_face_drawing_it() {
    let numbering = |font: &str| {
        format!(
            r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="●"/><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#
        )
    };
    let item = r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Item</w:t></w:r></w:p>"#;
    let label_height = |font| {
        let model = limited_list(&Limits::default(), item, &numbering(font)).unwrap();
        let metric = paras(&model.blocks)[0]
            .label
            .as_ref()
            .unwrap()
            .metric
            .unwrap();
        model.metrics[metric as usize].height
    };
    assert_eq!(label_height("Zapfino"), label_height("Arial"));
    assert!((label_height("Arial") - 12.65).abs() < 0.01);
}

#[test]
fn a_synthesized_bold_label_s_suffix_space_is_not_widened() {
    let font = r#"<w:rFonts w:ascii="Segoe UI Light" w:hAnsi="Segoe UI Light"/><w:sz w:val="18"/>"#;
    let numbering = format!(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:suff w:val="space"/><w:rPr>{font}<w:b/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#
    );
    let body = format!(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:rPr>{font}</w:rPr><w:t xml:space="preserve">x x</w:t></w:r></w:p>"#
    );
    let model = limited_list(&Limits::default(), &body, &numbering).unwrap();
    let para = paras(&model.blocks)[0];
    assert_eq!(para.label.as_ref().unwrap().space, widths(para)[1]);
}

#[test]
fn only_the_levels_own_vanish_hides_a_label() {
    let numbering = |rpr: &str| {
        format!(
            r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:rPr>{rpr}</w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#
        )
    };
    let item = |mark: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:rPr>{mark}</w:rPr></w:pPr><w:r><w:t>Item</w:t></w:r></w:p>"#
        )
    };
    let label = |mark: &str, level: &str| {
        let model = limited_list(&Limits::default(), &item(mark), &numbering(level)).unwrap();
        let label = paras(&model.blocks)[0].label.clone().unwrap();
        (label.pieces.len(), label.metric.is_some())
    };
    assert_eq!(label("", ""), (2, true));
    assert_eq!(label("", "<w:vanish/>"), (0, false));
    assert_eq!(label("<w:vanish/><w:specVanish/>", ""), (2, true));
    assert_eq!(label("<w:vanish/>", ""), (2, true));
}

#[test]
fn list_label_characters_are_bounded_over_the_document() {
    let numbering = format!(
        r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:lvlText w:val="{}"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
        "x".repeat(200)
    );
    let item = r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:p>"#;
    let list = |items| serverless_list(&item.repeat(items), &numbering);
    let model = list(5_000).unwrap();
    let label = paras(&model.blocks)[4_999].label.as_ref().unwrap();
    assert_eq!(label.pieces.len(), 200);
    for items in [5_001, 6_000] {
        let error = list(items).err().unwrap();
        assert_eq!(error.reason(), "max_label_text");
        assert!(crate::layout::leaves_toc_to_word(&error));
        let trusted = limited_list(&Limits::trusted(), &item.repeat(items), &numbering);
        assert!(trusted.is_ok());
        let limit = error.limit_exceeded().unwrap();
        assert_eq!((limit.allowed, limit.observed), (1_000_000, 1_000_200));
    }
}

#[test]
fn distinct_link_targets_are_bounded_over_the_document() {
    let links = |count: usize| {
        let links: String = (0..count)
            .map(|i| {
                format!(
                    r#"<w:hyperlink w:anchor="{i:04}{}"><w:r><w:t>x</w:t></w:r></w:hyperlink>"#,
                    "a".repeat(996)
                )
            })
            .collect();
        format!("<w:p>{links}</w:p>")
    };
    let model = limited_list(&Limits::default(), &links(4_000), "").unwrap();
    assert_eq!(model.links.len(), 4_000);
    let error = limited_list(&Limits::default(), &links(4_001), "")
        .err()
        .unwrap();
    assert_eq!(error.reason(), "max_link_text");
    assert!(crate::layout::leaves_toc_to_word(&error));
    let limit = error.limit_exceeded().unwrap();
    assert_eq!((limit.allowed, limit.observed), (4_000_000, 4_001_000));
    assert!(limited_list(&Limits::trusted(), &links(4_001), "").is_ok());
}

fn linked(target: &str, body: &str) -> crate::Result<Model> {
    let bytes = Document::new().patch_bytes().unwrap().0;
    let doc = Document::open_bytes(&bytes, &Limits::default()).unwrap();
    let mut txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    let id = txn
        .relate_to(
            &main,
            rt::HYPERLINK,
            crate::txn::RelTarget::External(target),
        )
        .unwrap();
    *txn.tree_mut(&main).unwrap() = parse_str(&format!(
        "<w:document xmlns:w=\"{W}\" xmlns:r=\"{R}\"><w:body><w:p>{}</w:p></w:body></w:document>",
        body.replace("ID", &id)
    ))
    .unwrap();
    build(&txn, &main, &mut FontBook::new(Vec::new()))
}

#[test]
fn a_relationship_and_its_bookmarks_make_one_link_each_and_are_charged() {
    let target = format!("https://example.com/{}", "a".repeat(998_980));
    let link = |anchor: &str| {
        let anchor = if anchor.is_empty() {
            String::new()
        } else {
            format!(r#" w:anchor="{anchor}""#)
        };
        format!(r#"<w:hyperlink r:id="ID"{anchor}><w:r><w:t>x</w:t></w:r></w:hyperlink>"#)
    };
    let within: String = ["", "", "b0", "b0", "b1", "b2", ""].map(link).concat();
    let model = linked(&target, &within).unwrap();
    assert_eq!(model.links.len(), 4);
    assert_eq!(model.links[1], Link::Uri(format!("{target}#b0")));
    let error = linked(&target, &(within + &link("b3"))).err().unwrap();
    assert_eq!(error.reason(), "max_link_text");
    let limit = error.limit_exceeded().unwrap();
    assert_eq!((limit.allowed, limit.observed), (4_000_000, 4_995_012));
}

#[test]
fn hyperlink_fields_are_charged() {
    let target = format!("https://example.com/{}", "a".repeat(2_000_000));
    let simple = format!(
        r#"<w:fldSimple w:instr=" HYPERLINK &quot;{target}&quot; "><w:r><w:t>x</w:t></w:r></w:fldSimple>"#
    );
    let complex = format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> HYPERLINK &quot;{target}/&quot; </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>x</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    );
    assert_eq!(
        linked("https://example.com/", &simple).unwrap().links.len(),
        1
    );
    assert_eq!(
        linked("https://example.com/", &complex)
            .unwrap()
            .links
            .len(),
        1
    );
    let error = linked("https://example.com/", &(simple + &complex))
        .err()
        .unwrap();
    assert_eq!(error.reason(), "max_link_text");
}

#[test]
fn sections_share_the_settings_note_number_format() {
    let settings = format!(
        r#"<w:settings xmlns:w="{W}"><w:footnotePr><w:numFmt w:val="upperRoman"/></w:footnotePr></w:settings>"#
    );
    let body = "<w:p><w:pPr><w:sectPr/></w:pPr></w:p><w:p/><w:sectPr/>";
    let model = model_with(body, "", &settings, Vec::new());
    let [first, second] = &model.sections[..] else {
        panic!("two sections: {}", model.sections.len())
    };
    let format = |section: &Section| section.notes.0[0].format.clone();
    assert_eq!(&*format(first), "upperRoman");
    assert!(Arc::ptr_eq(&format(first), &format(second)));
}

fn serverless_model(body: &str) -> crate::Result<Model> {
    serverless_list(body, "")
}

fn serverless_list(body: &str, numbering: &str) -> crate::Result<Model> {
    limited_list(&Limits::serverless(), body, numbering)
}

fn limited_list(limits: &Limits, body: &str, numbering: &str) -> crate::Result<Model> {
    styled_list(limits, body, "", numbering)
}

fn styled_list(limits: &Limits, body: &str, styles: &str, numbering: &str) -> crate::Result<Model> {
    let bytes = Document::new().patch_bytes().unwrap().0;
    let doc = Document::open_bytes(&bytes, limits).unwrap();
    let mut txn = Txn::new(&doc);
    let main = doc.package().main_part_name().to_string();
    *txn.tree_mut(&main).unwrap() = parse_str(&format!(
        "<w:document xmlns:w=\"{W}\"><w:body>{body}</w:body></w:document>"
    ))
    .unwrap();
    if !styles.is_empty() {
        let part = txn.part_related_by(&main, rt::STYLES).unwrap().unwrap();
        *txn.tree_mut(&part).unwrap() =
            parse_str(&format!("<w:styles xmlns:w=\"{W}\">{styles}</w:styles>")).unwrap();
    }
    if !numbering.is_empty() {
        let part = txn.part_related_by(&main, rt::NUMBERING).unwrap().unwrap();
        *txn.tree_mut(&part).unwrap() = parse_str(&format!(
            "<w:numbering xmlns:w=\"{W}\">{numbering}</w:numbering>"
        ))
        .unwrap();
    }
    build(&txn, &main, &mut FontBook::new(Vec::new()))
}

fn grid_table(columns: usize, rows: usize, row: &str) -> String {
    format!(
        "<w:tbl><w:tblGrid>{}</w:tblGrid>{}</w:tbl>",
        r#"<w:gridCol w:w="100"/>"#.repeat(columns),
        row.repeat(rows)
    )
}

#[test]
fn table_rows_times_grid_columns_are_bounded_by_max_xml_nodes() {
    let empty = |rows| grid_table(63, rows, "<w:tr/>");
    serverless_model(&empty(2_343)).unwrap();
    for body in [empty(2_344), empty(1_172).repeat(2)] {
        let error = serverless_model(&body).err().unwrap();
        assert_eq!(error.reason(), "max_xml_nodes");
        let limit = error.limit_exceeded().unwrap();
        assert_eq!((limit.allowed, limit.observed), (150_000, 150_016));
        assert!(
            error.message().contains("table grid slots"),
            "{}",
            error.message()
        );
    }
    let row = format!("<w:tr>{}</w:tr>", "<w:tc><w:p/></w:tc>".repeat(10));
    let model = serverless_model(&grid_table(10, 5_000, &row)).unwrap();
    let Block::Table(table) = &model.blocks[0] else {
        panic!()
    };
    assert_eq!((table.rows.len(), table.grid.len()), (5_000, 11));
}

#[test]
fn a_zero_width_cell_after_a_deleted_one_takes_no_column() {
    let grid: String = [1000, 0, 1000]
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .concat();
    let left = |colour| {
        format!(
            r#"<w:tcPr><w:tcBorders><w:left w:val="single" w:sz="8" w:color="{colour}"/></w:tcBorders></w:tcPr>"#
        )
    };
    let cell = |props: &str| format!("<w:tc>{props}<w:p/></w:tc>");
    let body = format!(
        "<w:tbl><w:tblGrid>{grid}</w:tblGrid><w:tr>{}{}{}</w:tr><w:tr>{}{}{}</w:tr></w:tbl>",
        cell("<w:tcPr><w:cellDel/></w:tcPr>"),
        cell(&left("FF0000")),
        cell(&left("0000FF")),
        cell(""),
        cell(""),
        cell(""),
    );
    let model = model(&body, "");
    let Block::Table(table) = &model.blocks[0] else {
        panic!()
    };
    let cells = &table.rows[0].cells;
    let places: Vec<(usize, f64)> = cells.iter().map(|c| (c.column, c.width)).collect();
    assert_eq!(places, [(0, 0.0), (0, 50.0)]);
    let border = table.edges.vertical(0, 0).unwrap();
    assert_eq!(border.colour, Colour::Rgb(rgb("0000FF")), "the neighbour's");
}

#[test]
fn a_cell_ending_left_of_its_start_takes_no_column() {
    let grid: String = [2000, 2000, -3000]
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .concat();
    let cell = "<w:tc><w:p/></w:tc>";
    let deleted = "<w:tc><w:tcPr><w:cellDel/></w:tcPr><w:p/></w:tc>";
    let body = format!(
        "<w:tbl><w:tblGrid>{grid}</w:tblGrid><w:tr>{deleted}{cell}{cell}</w:tr>\
         <w:tr>{cell}{cell}{cell}</w:tr></w:tbl>"
    );
    let model = model(&body, "");
    let [table] = tables(&model)[..] else {
        panic!()
    };
    assert_eq!(table.rows[0].cells.len(), 2);
}

#[test]
fn deleted_cells_add_no_grid_columns_past_word_s_63() {
    let widths: Vec<usize> = (0..15).map(|n| 400 + n * n * 7).collect();
    let grid: String = widths
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    let rows: String = (0..200)
        .map(|row| {
            let cells: String = (0..15)
                .map(|column| {
                    let deleted = if column == row % 14 || column == row / 14 % 14 {
                        "<w:tcPr><w:cellDel/></w:tcPr>"
                    } else {
                        ""
                    };
                    format!("<w:tc>{deleted}<w:p/></w:tc>")
                })
                .collect();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect();
    let model = model(
        &format!("<w:tbl><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>"),
        "",
    );
    let [table] = tables(&model)[..] else {
        panic!()
    };
    let columns = table.grid.len() - 1;
    assert!(columns <= 63, "{columns} grid columns");
}

#[test]
fn merges_past_the_63rd_column_keep_their_own_look() {
    let row = |merge: &str, fills: [&str; 2]| {
        let cells = fills.map(|fill| {
            format!(
                r#"<w:tc><w:tcPr><w:vMerge{merge}/><w:shd w:val="clear" w:fill="{fill}"/></w:tcPr><w:p/></w:tc>"#
            )
        });
        format!(
            r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="63"/></w:tcPr><w:p/></w:tc>{}</w:tr>"#,
            cells.concat()
        )
    };
    let body = format!(
        "<w:tbl>{}{}</w:tbl>",
        row(r#" w:val="restart""#, ["FF0000", "0000FF"]),
        row("", ["auto", "auto"])
    );
    let model = model(&body, "");
    let [table] = tables(&model)[..] else {
        panic!()
    };
    let fills: Vec<_> = table.rows[1].cells[1..].iter().map(|c| c.fill).collect();
    assert_eq!(fills, [Some(rgb("FF0000")), Some(rgb("0000FF"))]);
}

#[test]
fn header_rows_are_one_first_row_in_mode_15_unless_the_setting_says_not() {
    let style = r#"<w:style w:type="table" w:styleId="H"><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders><w:bottom w:val="single" w:sz="8" w:color="FF0000"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>"#;
    let head = "<w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:p/></w:tc></w:tr>";
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="H"/></w:tblPr><w:tblGrid><w:gridCol w:w="2400"/></w:tblGrid>{head}{head}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    );
    let ruled_between = |mode: u32, setting: Option<u32>| {
        let compat = |name: &str, value: u32| {
            format!(
                r#"<w:compatSetting w:name="{name}" w:uri="http://schemas.microsoft.com/office/word" w:val="{value}"/>"#
            )
        };
        let differentiate = setting.map_or_else(String::new, |value| {
            compat("differentiateMultirowTableHeaders", value)
        });
        let settings = format!(
            "<w:settings xmlns:w=\"{W}\"><w:compat>{}{differentiate}</w:compat></w:settings>",
            compat("compatibilityMode", mode)
        );
        let model = model_with(&body, style, &settings, Vec::new());
        let Block::Table(table) = &model.blocks[0] else {
            panic!("a table");
        };
        table.edges.horizontal(1, 0).is_some()
    };
    assert!(!ruled_between(15, None));
    assert!(ruled_between(12, None));
    assert!(ruled_between(15, Some(0)));
    assert!(!ruled_between(12, Some(1)));
}

#[test]
fn a_nested_table_as_wide_as_its_bordered_cell_keeps_its_columns() {
    let rules = ["top", "left", "bottom", "right"]
        .map(|side| format!(r#"<w:{side} w:val="single" w:sz="24"/>"#))
        .concat();
    let table = |layout: &str, content: &str| {
        format!(
            r#"<w:tbl><w:tblPr><w:tblBorders>{rules}</w:tblBorders>{layout}</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{content}</w:tc></w:tr></w:tbl>"#
        )
    };
    for layout in ["", r#"<w:tblLayout w:type="fixed"/>"#] {
        let inner = table(layout, "<w:p/>");
        let outer = table("", &format!("{inner}<w:p/>"));
        let model = model_with(&outer, "", "", Vec::new());
        let Block::Table(outer) = &model.blocks[0] else {
            panic!("a table");
        };
        let Block::Table(inner) = &outer.rows[0].cells[0].blocks[0] else {
            panic!("a nested table");
        };
        assert_eq!(inner.width(), 200.0);
    }
}

fn margins(settings: &str, sect_extra: &str) -> [(f64, f64, f64); 2] {
    let body = format!(
        r#"<w:p/><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="1800" w:header="720" w:footer="720" w:gutter="1080"/>{sect_extra}</w:sectPr>"#
    );
    let settings = format!(r#"<w:settings xmlns:w="{W}">{settings}</w:settings>"#);
    let page = model_with(&body, "", &settings, Vec::new()).sections[0].page;
    [true, false].map(|odd| {
        let page = page.on(odd);
        assert_eq!(page.text_width, 612.0 - page.left - page.right);
        (page.left, page.right, page.top)
    })
}

#[test]
fn the_gutter_and_mirror_margins_place_the_margins_as_word_does() {
    let even_odd = "<w:evenAndOddHeaders/>";
    let rtl = "<w:rtlGutter/>";
    let cases = [
        (even_odd, "", [(144.0, 36.0, 72.0), (90.0, 90.0, 72.0)]),
        (even_odd, rtl, [(90.0, 90.0, 72.0), (144.0, 36.0, 72.0)]),
        (
            "<w:mirrorMargins/>",
            "",
            [(144.0, 36.0, 72.0), (36.0, 144.0, 72.0)],
        ),
        (
            "<w:mirrorMargins/><w:evenAndOddHeaders/>",
            rtl,
            [(90.0, 90.0, 72.0), (90.0, 90.0, 72.0)],
        ),
        (
            "<w:mirrorMargins/><w:gutterAtTop/><w:evenAndOddHeaders/>",
            "",
            [(90.0, 36.0, 126.0), (90.0, 36.0, 126.0)],
        ),
        (
            "<w:gutterAtTop/><w:evenAndOddHeaders/>",
            rtl,
            [(90.0, 36.0, 126.0), (90.0, 36.0, 126.0)],
        ),
    ];
    for (settings, sect_extra, expected) in cases {
        assert_eq!(
            margins(settings, sect_extra),
            expected,
            "{settings} {sect_extra}"
        );
    }
}

fn first_looks(model: &Model) -> Vec<&Appearance> {
    paras(&model.blocks)
        .iter()
        .filter_map(|para| {
            para.pieces.iter().find_map(|piece| match piece {
                Piece::Char { look, .. } => Some(&model.looks[*look as usize]),
                _ => None,
            })
        })
        .collect()
}

fn sizes(model: &Model) -> Vec<f64> {
    first_looks(model).iter().map(|look| look.size).collect()
}

fn paragraph_style(id: &str, name: &str, default: &str, half_points: u32) -> String {
    format!(
        r#"<w:style w:type="paragraph"{default} w:styleId="{id}"><w:name w:val="{name}"/><w:rPr><w:sz w:val="{half_points}"/></w:rPr></w:style>"#
    )
}

const TEN_POINT: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="20"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>"#;
const UNSTYLED_THEN_NORMAL: &str = r#"<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#;

#[test]
fn a_style_named_normal_without_w_default_is_the_default_paragraph_style() {
    let styles = format!(
        r#"{TEN_POINT}<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:b/><w:spacing w:val="15"/><w:sz w:val="32"/></w:rPr></w:style>"#
    );
    let body = format!(
        "{UNSTYLED_THEN_NORMAL}{}",
        table_xml("", "", 1, |_| String::new())
    );
    let model = model(&body, &styles);
    let looks = first_looks(&model);
    assert!(
        looks[..2]
            .iter()
            .all(|look| look.size == 16.0 && look.bold && look.spacing == 0.75)
    );
    let Block::Table(table) = &model.blocks[2] else {
        panic!("a table");
    };
    let cell = cell_look(&model, table, 0, 0);
    assert!(cell.size == 16.0 && cell.bold);
}

#[test]
fn the_default_paragraph_style_is_found_by_its_name_not_its_id() {
    for (styles, unstyled) in [
        (paragraph_style("Standard", "Normal", "", 32), 16.0),
        (paragraph_style("Body1", "normal", "", 32), 16.0),
        (paragraph_style("Normal", "Custom Body", "", 32), 10.0),
        (paragraph_style("Standard", "Standard", "", 32), 10.0),
        (
            paragraph_style("Normal", "Other Body", "", 32)
                + &paragraph_style("Standard", "Normal", "", 48),
            24.0,
        ),
    ] {
        let model = model(UNSTYLED_THEN_NORMAL, &format!("{TEN_POINT}{styles}"));
        assert_eq!(sizes(&model)[0], unstyled, "{styles}");
    }
}

#[test]
fn the_last_w_default_paragraph_style_wins_and_an_off_one_still_falls_back_to_normal() {
    let normal = |default| paragraph_style("Normal", "Normal", default, 32);
    let alt = |default| paragraph_style("Alt", "Alt Body", default, 48);
    let on = r#" w:default="1""#;
    for (styles, unstyled) in [
        (normal(on) + &alt(on), 24.0),
        (alt(on) + &normal(on), 16.0),
        (normal("") + &alt(r#" w:default="true""#), 24.0),
        (normal(r#" w:default="0""#), 16.0),
        (alt(r#" w:default="0""#) + &normal(""), 16.0),
        (
            r#"<w:style w:type="character" w:styleId="NormalChar"><w:name w:val="Normal"/><w:rPr><w:sz w:val="48"/></w:rPr></w:style>"#
                .to_string()
                + &normal(""),
            16.0,
        ),
    ] {
        let model = model(UNSTYLED_THEN_NORMAL, &format!("{TEN_POINT}{styles}"));
        assert_eq!(sizes(&model), [unstyled, 16.0], "{styles}");
    }
}

#[test]
fn start_and_end_and_indent_characters_win_over_left_and_right() {
    let styles = format!(
        r#"{TEN_POINT}<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:sz w:val="28"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Big"><w:basedOn w:val="Normal"/><w:rPr><w:sz w:val="36"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Chars"><w:pPr><w:ind w:rightChars="-300"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="End"><w:pPr><w:ind w:end="-720"/></w:pPr></w:style>"#
    );
    let cases = [
        ("", r#"w:right="0" w:end="-720""#, (0.0, -36.0)),
        ("", r#"w:left="720" w:start="0""#, (0.0, 0.0)),
        ("", r#"w:rightChars="-300""#, (0.0, -42.0)),
        ("", r#"w:left="1440" w:leftChars="300""#, (42.0, 0.0)),
        ("Big", r#"w:leftChars="300""#, (42.0, 0.0)),
        ("", r#"w:right="-720" w:rightChars="0""#, (0.0, -36.0)),
        ("Chars", r#"w:right="-360""#, (0.0, -42.0)),
        ("End", r#"w:right="0""#, (0.0, 0.0)),
        ("", r#"w:leftChars="100" w:startChars="300""#, (42.0, 0.0)),
        ("", r#"w:rightChars="-100" w:endChars="-300""#, (0.0, -42.0)),
    ];
    let body: String = cases
        .iter()
        .map(|(style, ind, _)| {
            format!(
                r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:ind {ind}/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#
            )
        })
        .collect();
    let model = model(&body.replace(r#"<w:pStyle w:val=""/>"#, ""), &styles);
    let indents: Vec<_> = paras(&model.blocks)
        .iter()
        .map(|para| (para.left, para.right))
        .collect();
    let expected: Vec<_> = cases.iter().map(|(_, _, indent)| *indent).collect();
    assert_eq!(indents, expected);
}

#[test]
fn a_paragraph_style_s_list_level_indents_beneath_the_style() {
    let ind =
        |left, hanging| format!(r#"<w:pPr><w:ind w:left="{left}" w:hanging="{hanging}"/></w:pPr>"#);
    let lvl = |i, ppr: &str| {
        format!(
            r#"<w:lvl w:ilvl="{i}"><w:numFmt w:val="decimal"/><w:lvlText w:val=""/>{ppr}</w:lvl>"#
        )
    };
    let numbering = format!(
        r#"<w:abstractNum w:abstractNumId="11">{}{}{}</w:abstractNum><w:abstractNum w:abstractNumId="12">{}{}</w:abstractNum><w:num w:numId="11"><w:abstractNumId w:val="11"/></w:num><w:num w:numId="12"><w:abstractNumId w:val="12"/></w:num><w:num w:numId="37"><w:abstractNumId w:val="11"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride></w:num><w:num w:numId="38"><w:abstractNumId w:val="11"/><w:lvlOverride w:ilvl="0">{}</w:lvlOverride></w:num><w:abstractNum w:abstractNumId="13">{}{}</w:abstractNum><w:abstractNum w:abstractNumId="14">{}</w:abstractNum><w:num w:numId="13"><w:abstractNumId w:val="13"/></w:num><w:num w:numId="14"><w:abstractNumId w:val="14"/></w:num><w:num w:numId="0"><w:abstractNumId w:val="12"/></w:num>"#,
        lvl(0, &ind(360, 360)),
        lvl(1, ""),
        lvl(2, &ind(1080, 360)),
        lvl(0, &ind(720, 360)),
        lvl(1, ""),
        lvl(0, &ind(720, 360)),
        lvl(
            0,
            r#"<w:pPr><w:ind w:left="360" w:right="1440" w:hanging="360"/></w:pPr>"#
        ),
        lvl(2, &ind(1440, 360)),
        lvl(0, r#"<w:pPr><w:ind w:left="1080"/></w:pPr>"#),
    );
    let style = |id: &str, ppr: &str| {
        format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:pPr>{ppr}</w:pPr></w:style>"#)
    };
    let child = |id: &str, parent: &str, ppr: &str| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:basedOn w:val="{parent}"/><w:pPr>{ppr}</w:pPr></w:style>"#
        )
    };
    let styles = [
        style("List", r#"<w:numPr><w:numId w:val="11"/></w:numPr>"#),
        style(
            "Indented",
            r#"<w:numPr><w:numId w:val="11"/></w:numPr><w:ind w:left="1080" w:hanging="360"/>"#,
        ),
        style(
            "Level2",
            r#"<w:numPr><w:ilvl w:val="2"/><w:numId w:val="11"/></w:numPr>"#,
        ),
        style("Plain", ""),
        style("Indent", r#"<w:ind w:left="1440"/>"#),
        child(
            "IndentList",
            "Indent",
            r#"<w:numPr><w:numId w:val="11"/></w:numPr>"#,
        ),
        style("Parent", r#"<w:numPr><w:numId w:val="13"/></w:numPr>"#),
        child(
            "Child",
            "Parent",
            r#"<w:numPr><w:numId w:val="14"/></w:numPr>"#,
        ),
        style(
            "IndentParent",
            r#"<w:numPr><w:numId w:val="13"/></w:numPr><w:ind w:left="2160"/>"#,
        ),
        child(
            "IndentChild",
            "IndentParent",
            r#"<w:numPr><w:numId w:val="14"/></w:numPr>"#,
        ),
        child(
            "LevelChild",
            "Parent",
            r#"<w:numPr><w:ilvl w:val="2"/></w:numPr>"#,
        ),
        child(
            "IndentLevelChild",
            "IndentParent",
            r#"<w:numPr><w:ilvl w:val="2"/></w:numPr>"#,
        ),
        style("LevelParent", r#"<w:numPr><w:ilvl w:val="2"/></w:numPr>"#),
        child(
            "NumChild",
            "LevelParent",
            r#"<w:numPr><w:numId w:val="13"/></w:numPr>"#,
        ),
    ]
    .concat();
    let numpr = |num, ilvl| {
        format!(r#"<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{num}"/></w:numPr>"#)
    };
    let cases = [
        ("pb-p31", "List", numpr(11, 1), (18.0, -18.0, 0.0)),
        ("pb-restart", "List", numpr(37, 1), (18.0, -18.0, 0.0)),
        ("pb-otherabs", "List", numpr(12, 1), (18.0, -18.0, 0.0)),
        ("pb-otherabs", "List", numpr(12, 0), (36.0, -18.0, 0.0)),
        ("pb-override", "List", numpr(38, 1), (18.0, -18.0, 0.0)),
        ("pb-styleind", "Indented", numpr(11, 1), (54.0, -18.0, 0.0)),
        ("pb-styleind", "Indented", numpr(11, 0), (18.0, -18.0, 0.0)),
        (
            "pb-styleonly",
            "Indented",
            String::new(),
            (54.0, -18.0, 0.0),
        ),
        (
            "pb-styleonly-noind",
            "List",
            String::new(),
            (18.0, -18.0, 0.0),
        ),
        ("pb-styleilvl", "Level2", numpr(11, 1), (54.0, -18.0, 0.0)),
        ("pb-stylenonum", "Plain", numpr(11, 1), (0.0, 0.0, 0.0)),
        ("pb-nostyle", "", numpr(11, 1), (0.0, 0.0, 0.0)),
        (
            "pb-numzero",
            "List",
            r#"<w:numPr><w:numId w:val="0"/></w:numPr>"#.to_string(),
            (0.0, 0.0, 0.0),
        ),
        (
            "pb-paraind",
            "List",
            numpr(11, 1) + r#"<w:ind w:left="1440"/>"#,
            (72.0, -18.0, 0.0),
        ),
        (
            "rv185-chain",
            "IndentList",
            String::new(),
            (18.0, -18.0, 0.0),
        ),
        (
            "rv185-chain",
            "IndentList",
            numpr(11, 1),
            (18.0, -18.0, 0.0),
        ),
        ("pc-both", "Child", String::new(), (54.0, -18.0, 72.0)),
        ("pc-both", "Child", numpr(14, 1), (54.0, -18.0, 72.0)),
        ("pc-both", "Parent", String::new(), (18.0, -18.0, 72.0)),
        (
            "pc-both-ind",
            "IndentChild",
            String::new(),
            (54.0, -18.0, 72.0),
        ),
        ("pc-ilvl", "LevelChild", String::new(), (72.0, -18.0, 72.0)),
        ("pc-ilvl", "LevelChild", numpr(13, 1), (72.0, -18.0, 72.0)),
        (
            "pc-ilvl-ind",
            "IndentLevelChild",
            String::new(),
            (72.0, -18.0, 72.0),
        ),
        (
            "pc-ilvl-parent",
            "NumChild",
            String::new(),
            (72.0, -18.0, 0.0),
        ),
    ];
    let body: String = cases
        .iter()
        .map(|(_, style, ppr, _)| {
            format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{ppr}</w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#)
        })
        .collect::<String>()
        .replace(r#"<w:pStyle w:val=""/>"#, "");
    let model = styled_list(&Limits::default(), &body, &styles, &numbering).unwrap();
    let indents: Vec<_> = paras(&model.blocks)
        .iter()
        .map(|p| (p.left, p.first, p.right))
        .collect();
    for ((probe, style, _, want), got) in cases.iter().zip(indents) {
        assert_eq!(got, *want, "{probe} {style}");
    }
}

fn hanging_chars(fe_layout: bool, mode: u8, default_lang: &str, run_lang: &str) -> String {
    let fe = if fe_layout { "<w:useFELayout/>" } else { "" };
    let settings = format!(
        r#"<w:settings xmlns:w="{W}"><w:compat>{fe}<w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#
    );
    let lang = |lang: &str| {
        if lang.is_empty() {
            String::new()
        } else {
            format!(r#"<w:lang w:eastAsia="{lang}"/>"#)
        }
    };
    let styles = format!(
        "<w:docDefaults><w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>",
        lang(default_lang)
    );
    let body = format!(
        "<w:p><w:r><w:rPr>{}</w:rPr><w:t>a,.;:!?%)]}}\u{201D}\u{2019}\"'-\u{2013}\u{2014}\u{2026}/*\u{BB}\u{3001}\u{3002}\u{FF0C}</w:t></w:r></w:p>",
        lang(run_lang)
    );
    let model = model_with(&body, &styles, &settings, Vec::new());
    paras(&model.blocks)[0]
        .pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Char {
                ch, hangs: true, ..
            } => Some(*ch),
            _ => None,
        })
        .collect()
}

#[test]
fn closing_marks_hang_under_east_asian_layout_by_the_runs_east_asian_language() {
    let closing = ",.;:!?)]}\u{201D}\u{2019}\u{3001}\u{3002}\u{FF0C}";
    let with_percent = ",.;:!?%)]}\u{201D}\u{2019}\u{3001}\u{3002}\u{FF0C}";
    let cases = [
        (true, 12, "zh-CN", "", with_percent),
        (true, 12, "ko-KR", "", with_percent),
        (true, 12, "ja-JP", "", closing),
        (true, 12, "zh-TW", "", closing),
        (true, 12, "zh-HK", "", closing),
        (true, 12, "en-US", "", ""),
        (true, 12, "", "", ""),
        (true, 12, "en-US", "zh-CN", with_percent),
        (true, 12, "zh-CN", "en-US", ""),
        (true, 14, "zh-CN", "", with_percent),
        (false, 12, "zh-CN", "", ""),
        (false, 14, "zh-CN", "", ""),
        (false, 15, "zh-CN", "", ""),
    ];
    for (fe, mode, default_lang, run_lang, want) in cases {
        assert_eq!(
            hanging_chars(fe, mode, default_lang, run_lang),
            want,
            "{fe} {mode} {default_lang} {run_lang}"
        );
    }
}

#[test]
fn overflow_punct_is_on_outside_tables_unless_the_paragraph_turns_it_off() {
    let body = concat!(
        "<w:p/>",
        r#"<w:p><w:pPr><w:overflowPunct w:val="0"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:pStyle w:val="Tight"/></w:pPr></w:p>"#,
        "<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>",
    );
    let styles = r#"<w:style w:type="paragraph" w:styleId="Tight"><w:pPr><w:overflowPunct w:val="0"/></w:pPr></w:style>"#;
    let model = model(body, styles);
    let on: Vec<_> = paras(&model.blocks)
        .iter()
        .map(|p| p.overflow_punct)
        .collect();
    assert_eq!(on, [true, false, false]);
    let Block::Table(table) = &model.blocks[3] else {
        panic!("not a table");
    };
    let Block::Para(cell) = &table.rows[0].cells[0].blocks[0] else {
        panic!("not a paragraph");
    };
    assert!(!cell.overflow_punct);
}

#[test]
fn a_nil_cell_margin_is_unset_and_a_nil_table_cell_margin_is_zero() {
    let left = |style_tc_mar: &str, tbl_cell_mar: &str, tc_mar: &str| {
        let styles = format!(
            r#"<w:style w:type="table" w:styleId="T"><w:tblPr><w:tblCellMar><w:left w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar>{style_tc_mar}</w:tcMar></w:tcPr></w:tblStylePr></w:style>"#
        );
        let body = format!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><w:tblLook w:val="0020"/><w:tblCellMar>{tbl_cell_mar}</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcMar>{tc_mar}</w:tcMar></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#
        );
        let model = model_with(&body, &styles, "", Vec::new());
        tables(&model)[0].rows[0].cells[0].margins[2]
    };
    let nil = r#"<w:left w:w="0" w:type="nil"/>"#;
    let zero = r#"<w:left w:w="0" w:type="dxa"/>"#;
    assert_eq!(left(nil, "", ""), 5.4);
    assert_eq!(left("", "", nil), 5.4);
    assert_eq!(left(zero, "", ""), 0.0);
    assert_eq!(left("", "", zero), 0.0);
    assert_eq!(left("", nil, ""), 0.0);
}

#[test]
fn only_the_paragraph_style_named_normal_meets_a_table_edge() {
    let in_normal = |styles: &str| {
        let body = r#"<w:p/><w:p><w:pPr><w:pStyle w:val="Second"/></w:pPr></w:p>"#;
        let model = model_with(body, styles, "", Vec::new());
        let paras = paras(&model.blocks);
        [paras[0].in_normal, paras[1].in_normal]
    };
    let style = |id: &str, name: &str, default: bool| {
        let default = if default { r#" w:default="1""# } else { "" };
        format!(
            r#"<w:style w:type="paragraph"{default} w:styleId="{id}"><w:name w:val="{name}"/></w:style>"#
        )
    };
    let renamed = style("Standard", "Normal", true) + &style("Second", "Legacy Body", false);
    assert_eq!(in_normal(&renamed), [true, false]);
    let other = style("Base", "Base Text", true) + &style("Second", "Normal", false);
    assert_eq!(in_normal(&other), [false, true]);
    let two = style("DefA", "Def A", true) + &style("Second", "Def B", true);
    assert_eq!(in_normal(&two), [false, false]);
    assert_eq!(in_normal(&style("Second", "Plain", false)), [true, false]);
}

fn ligatures(value: &str) -> String {
    format!(
        r#"<w14:ligatures xmlns:w14="{}" w14:val="{value}"/>"#,
        crate::wml::W14
    )
}

fn compat(mode: &str, open_type: bool) -> String {
    let setting = |name: &str, value: &str| {
        format!(
            r#"<w:compatSetting w:name="{name}" w:uri="http://schemas.microsoft.com/office/word" w:val="{value}"/>"#
        )
    };
    let features = if open_type {
        setting("enableOpenTypeFeatures", "1")
    } else {
        String::new()
    };
    format!(
        r#"<w:settings xmlns:w="{W}"><w:compat>{}{features}</w:compat></w:settings>"#,
        setting("compatibilityMode", mode)
    )
}

fn ligature_model(runs: &[(&str, &str)], styles: &str, settings: &str) -> Model {
    let runs: String = runs
        .iter()
        .map(|(rpr, text)| {
            format!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="22"/>{rpr}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
            )
        })
        .collect();
    model_with(&format!("<w:p>{runs}</w:p>"), styles, settings, Vec::new())
}

fn ligated(model: &Model) -> String {
    paras(&model.blocks)[0]
        .pieces
        .iter()
        .map(|piece| match piece {
            Piece::Char {
                ligature: Ligature::Head(_),
                ..
            } => '<',
            Piece::Char {
                ligature: Ligature::Tail,
                ..
            } => '-',
            _ => '.',
        })
        .collect()
}

const MODE_15: &str = "15";

#[test]
fn a_ligature_s_first_letter_takes_its_advance_and_the_rest_none() {
    let defaults = format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault></w:docDefaults>"#,
        ligatures("standardContextual")
    );
    let model = ligature_model(&[("", "office")], &defaults, &compat(MODE_15, false));
    assert_eq!(ligated(&model), ".<--..");
    let face = &model.faces[model.looks[0].ascii as usize].face;
    let widths = widths(paras(&model.blocks)[0]);
    let Piece::Char {
        ligature: Ligature::Head(index),
        ..
    } = paras(&model.blocks)[0].pieces[1]
    else {
        panic!()
    };
    let advance = face.key_advance(crate::layout::gsub::LIGATURE + u32::from(index)) * 11.0;
    assert_eq!(widths[1..4], [advance, 0.0, 0.0]);
    assert!(advance < 3.0 * face.advance('f') * 11.0 - 0.5);
}

#[test]
fn a_soft_hyphen_or_optional_break_inside_a_ligature_breaks_it() {
    let run = ligatures("standard");
    let whole = ligature_model(&[(&run, "office")], "", &compat(MODE_15, false));
    assert_eq!(ligated(&whole), ".<--..");
    for text in [
        "of&#xAD;fice",
        "of&#x200C;fice",
        "of</w:t><w:softHyphen/><w:t>fice",
    ] {
        let model = ligature_model(&[(&run, text)], "", &compat(MODE_15, false));
        assert_eq!(ligated(&model), "...<-..", "{text}");
    }
}

fn shown_page_beside(before: &str, stored: &str, after: &str) -> Model {
    shown_page_beside_with(before, stored, after, "")
}

fn shown_page_beside_with(before: &str, stored: &str, after: &str, extra: &str) -> Model {
    use crate::layout::fields::{Context, Number, NumberFormat, Values, show_para};

    let rpr = format!(
        r#"<w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="40"/>{extra}{}</w:rPr>"#,
        ligatures("standard")
    );
    let run = |inner: String| format!("<w:r>{rpr}{inner}</w:r>");
    let text = |text: &str| run(format!(r#"<w:t xml:space="preserve">{text}</w:t>"#));
    let mark = |kind: &str| run(format!(r#"<w:fldChar w:fldCharType="{kind}"/>"#));
    let body = [
        text(before),
        mark("begin"),
        run(r#"<w:instrText xml:space="preserve"> PAGE </w:instrText>"#.to_string()),
        mark("separate"),
        text(stored),
        mark("end"),
        text(after),
    ]
    .concat();
    let mut model = model_with(
        &format!("<w:p>{body}</w:p>"),
        "",
        &compat(MODE_15, false),
        Vec::new(),
    );
    let Block::Para(para) = &mut model.blocks[0] else {
        panic!()
    };
    let context = Context {
        values: &Values::default(),
        page: Some(Number {
            shown: 1,
            format: NumberFormat::Arabic,
            section: 0,
        }),
    };
    show_para(para, &context);
    model
}

#[test]
fn a_ligature_across_a_field_s_edge_forms_again_over_the_value_shown() {
    let unshown = shown_page_beside("of", "", "");
    let plain = widths(paras(&unshown.blocks)[0]);
    let before = shown_page_beside("of", "first", "");
    assert_eq!(ligated(&before), "...");
    assert_eq!(widths(paras(&before.blocks)[0]), plain);
    let after = shown_page_beside("", "f", "fice");
    let ligated_after = ligated(&after);
    assert_eq!(ligated_after, ".<-..");
    let whole = ligature_model(
        &[(&ligatures("standard"), "1fice")],
        "",
        &compat(MODE_15, false),
    );
    assert_eq!(ligated(&whole), ligated_after);
}

#[test]
fn below_mode_15_ligatures_or_kerning_stop_a_closing_mark_hanging() {
    let hanging = |mode: &str, open_type: bool, rpr: &str| {
        let settings = compat(mode, open_type).replace("<w:compat>", "<w:compat><w:useFELayout/>");
        let run = format!(r#"<w:lang w:eastAsia="zh-CN"/>{rpr}"#);
        let model = ligature_model(&[(&run, "stand, staff,")], "", &settings);
        paras(&model.blocks)[0]
            .pieces
            .iter()
            .filter(|piece| matches!(piece, Piece::Char { hangs: true, .. }))
            .count()
    };
    let standard = ligatures("standard");
    let arial = format!(r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial"/>{standard}"#);
    let spaced = format!(r#"<w:spacing w:val="10"/>{standard}"#);
    let kerned = format!(r#"<w:kern w:val="1"/>{}"#, ligatures("none"));
    for (mode, open_type, rpr, hangs) in [
        ("12", true, ligatures("none"), 2),
        ("12", true, standard.clone(), 0),
        ("12", true, ligatures("historical"), 0),
        ("12", true, arial, 0),
        ("12", true, spaced, 2),
        ("12", true, kerned, 0),
        ("12", false, standard.clone(), 2),
        ("14", true, standard.clone(), 0),
        (MODE_15, false, standard.clone(), 2),
        (MODE_15, true, ligatures("standardContextual"), 2),
    ] {
        assert_eq!(
            hanging(mode, open_type, &rpr),
            hangs,
            "mode {mode} {open_type} {rpr}"
        );
    }
}

#[test]
fn a_field_shown_beside_a_ligature_keeps_its_kerning() {
    let kerned = |before: &str| {
        let model = shown_page_beside_with(before, "", "", "<w:kern w:val=\"1\"/>");
        widths(paras(&model.blocks)[0])
    };
    let whole = ligature_model(
        &[(
            &format!(
                "<w:sz w:val=\"40\"/><w:kern w:val=\"1\"/>{}",
                ligatures("standard")
            ),
            "Aff.1",
        )],
        "",
        &compat(MODE_15, false),
    );
    let whole = widths(paras(&whole.blocks)[0]);
    let shown = kerned("Aff.");
    assert_eq!(shown[..3], whole[..3]);
}

#[test]
fn ligatures_need_mode_15_or_open_type_features() {
    let run = ligatures("standard");
    for (mode, open_type, shown) in [
        ("15", false, ".<--.."),
        ("14", false, "......"),
        ("14", true, ".<--.."),
        ("12", false, "......"),
        ("12", true, ".<--.."),
    ] {
        let model = ligature_model(&[(&run, "office")], "", &compat(mode, open_type));
        assert_eq!(
            ligated(&model),
            shown,
            "mode {mode}, OpenType features {open_type}"
        );
    }
}

#[test]
fn a_style_s_none_turns_the_defaults_ligatures_off() {
    let styles = format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="character" w:styleId="Plain"><w:rPr>{}</w:rPr></w:style>"#,
        ligatures("standardContextual"),
        ligatures("none")
    );
    let model = ligature_model(
        &[(r#"<w:rStyle w:val="Plain"/>"#, "office")],
        &styles,
        &compat(MODE_15, false),
    );
    assert_eq!(ligated(&model), "......");
}

#[test]
fn any_letter_spacing_turns_ligatures_off() {
    let settings = compat(MODE_15, false);
    for (spacing, shown) in [
        ("20", "......"),
        ("-10", "......"),
        ("2", "......"),
        ("0", ".<--.."),
    ] {
        let rpr = format!(r#"<w:spacing w:val="{spacing}"/>{}"#, ligatures("all"));
        let model = ligature_model(&[(&rpr, "office")], "", &settings);
        assert_eq!(ligated(&model), shown, "spacing {spacing}");
    }
}

#[test]
fn kerning_takes_the_ligature_glyph_s_own_pairs() {
    let settings = compat(MODE_15, false);
    let sum = |rpr: &str| -> f64 {
        widths(paras(&ligature_model(&[(rpr, "Effect")], "", &settings).blocks)[0])
            .iter()
            .sum()
    };
    let liga = ligatures("standard");
    let model = ligature_model(&[(&liga, "Effect")], "", &settings);
    let face = &model.faces[model.looks[0].ascii as usize].face;
    let Piece::Char {
        ligature: Ligature::Head(index),
        ..
    } = paras(&model.blocks)[0].pieces[1]
    else {
        panic!()
    };
    let ff = crate::layout::gsub::LIGATURE + u32::from(index);
    let kern = |left: u32, right: u32| face.kern_keys(left, right, Kerning::Mode15);
    assert_ne!(kern('E' as u32, ff), 0.0);
    let keys = ['E' as u32, ff, 'e' as u32, 'c' as u32, 't' as u32];
    let pairs: f64 = keys.windows(2).map(|pair| kern(pair[0], pair[1])).sum();
    let kerned = sum(&format!(r#"<w:kern w:val="2"/>{liga}"#));
    assert!((kerned - sum(&liga) - pairs * 11.0).abs() < 1e-9);
}

#[test]
fn a_ligature_forms_across_runs_that_differ_only_in_colour() {
    let settings = compat(MODE_15, false);
    let liga = ligatures("standard");
    let red = format!(r#"<w:color w:val="FF0000"/>{liga}"#);
    let bold = format!("<w:b/>{liga}");
    let none = ligatures("none");
    for (middle, shown) in [(&red, ".<--.."), (&bold, "......"), (&none, "......")] {
        let model = ligature_model(
            &[(&liga, "of"), (middle, "f"), (&liga, "ice")],
            "",
            &settings,
        );
        assert_eq!(ligated(&model), shown, "{middle}");
    }
}

#[test]
fn discretional_ligatures_join_times_new_roman_s_th_and_fi() {
    let settings = compat(MODE_15, false);
    let times = |value: &str| {
        let body = format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/>{}</w:rPr><w:t>The fine</w:t></w:r></w:p>"#,
            ligatures(value)
        );
        ligated(&model_with(&body, "", &settings, Vec::new()))
    };
    assert_eq!(times("standard"), "........");
    assert_eq!(times("discretional"), "<-..<-..");
    assert_eq!(times("all"), "<-..<-..");
}

#[test]
fn faces_without_the_features_are_unchanged() {
    let settings = compat(MODE_15, false);
    for font in ["Cambria", "Georgia", "Arial"] {
        let widths = |rpr: &str| {
            let body = format!(
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:kern w:val="2"/>{rpr}</w:rPr><w:t>office affluent The fjord first</w:t></w:r></w:p>"#
            );
            widths(paras(&model_with(&body, "", &settings, Vec::new()).blocks)[0])
        };
        assert_eq!(widths(&ligatures("all")), widths(""), "{font}");
    }
}
