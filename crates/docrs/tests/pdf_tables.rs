//! Tables in the PDF, read back by the test reader: cell fills behind the
//! text, every border style where Word draws it against layout's rows,
//! repeated headers, merges and cuts across pages, nested tables and the
//! cells' text in reading order.

mod support;

#[allow(dead_code)]
#[path = "support/glyphs.rs"]
mod glyphs;
#[allow(dead_code)]
#[path = "support/pdf.rs"]
mod reader;
#[allow(dead_code)]
#[path = "support/shapes.rs"]
mod shapes;

use docrs::Document;
use docrs::layout::{FontSet, Record, RowRecord};
use docrs::pdf::{PdfOptions, preflight, render};
use docrs::txn::Txn;
use glyphs::qpdf_check;
use reader::Pdf;
use shapes::{Shape, coloured, shapes};
use support::*;

/// Word for Mac's device unit: positions snap to it and lines are drawn in
/// whole units.
const DEVICE: f64 = 0.24;

fn device(value: f64) -> f64 {
    (value / DEVICE).round() * DEVICE
}

fn fonts() -> FontSet {
    let mut builder = FontSet::builder();
    for path in [
        "inter/Inter[opsz,wght].ttf",
        "liberation/LiberationSerif-Regular.ttf",
    ] {
        builder
            .add(std::fs::read(repo_root().join("tests/fixtures/fonts").join(path)).unwrap())
            .unwrap();
    }
    builder.build()
}

fn para(text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// A cell 2400 twips (120 pt) wide per grid column it spans.
fn cell(tc_pr: &str, content: &str) -> String {
    format!(r#"<w:tc><w:tcPr><w:tcW w:w="2400" w:type="dxa"/>{tc_pr}</w:tcPr>{content}</w:tc>"#)
}

fn row(tr_pr: &str, cells: &[String]) -> String {
    format!("<w:tr><w:trPr>{tr_pr}</w:trPr>{}</w:tr>", cells.concat())
}

fn table(tbl_pr: &str, columns: usize, rows: &[String]) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/>{tbl_pr}</w:tblPr><w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        r#"<w:gridCol w:w="2400"/>"#.repeat(columns),
        rows.concat()
    )
}

/// `w:tblBorders` with `(edge, style, eighths, colour)` lines.
fn borders(edges: &[(&str, &str, u32, &str)]) -> String {
    let lines: String = edges
        .iter()
        .map(|(edge, style, size, colour)| {
            format!(r#"<w:{edge} w:val="{style}" w:sz="{size}" w:space="0" w:color="{colour}"/>"#)
        })
        .collect();
    format!("<w:tblBorders>{lines}</w:tblBorders>")
}

fn all_borders(style: &str, size: u32, colour: &str) -> String {
    let edges: Vec<_> = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .into_iter()
        .map(|edge| (edge, style, size, colour))
        .collect();
    borders(&edges)
}

/// With an empty styles part: without one, layout adds Word's spacing.
fn document(body: &str) -> Document {
    styled_document(body, "")
}

/// The PDF, through the preflight.
fn pdf(document: &Document) -> Vec<u8> {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(document, &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    bytes
}

fn row_records(document: &Document) -> Vec<RowRecord> {
    let txn = Txn::new(document);
    let main = document.package().main_part_name().to_string();
    let mut out = Vec::new();
    docrs::layout::records_with(
        &txn,
        &main,
        &fonts(),
        |_, _| Ok(()),
        |record| {
            if let Record::Row(row) = record {
                out.push(row);
            }
            Ok(())
        },
    )
    .unwrap();
    out
}

/// Each page's text in drawing order.
fn page_texts(bytes: &[u8]) -> Vec<String> {
    glyphs::glyphs(&Pdf::parse(bytes).unwrap())
        .iter()
        .map(|page| page.iter().map(|glyph| glyph.text.as_str()).collect())
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.002
}

/// The shapes of `colour` running across, top down.
fn across(shapes: &[Shape], colour: u32) -> Vec<Shape> {
    let mut out: Vec<Shape> = coloured(shapes, colour)
        .into_iter()
        .filter(Shape::horizontal)
        .collect();
    out.sort_by(|a, b| a.top.total_cmp(&b.top));
    out
}

/// The shapes of `colour` running down, left to right.
fn down(shapes: &[Shape], colour: u32) -> Vec<Shape> {
    let mut out: Vec<Shape> = coloured(shapes, colour)
        .into_iter()
        .filter(|shape| !shape.horizontal())
        .collect();
    out.sort_by(|a, b| a.left.total_cmp(&b.left));
    out
}

const STYLES: [(&str, u32); 9] = [
    ("single", 0xC00001),
    ("thick", 0xC00002),
    ("double", 0xC00003),
    ("triple", 0xC00004),
    ("dotted", 0xC00005),
    ("dashed", 0xC00006),
    ("dashSmallGap", 0xC00007),
    ("dotDash", 0xC00008),
    ("dotDotDash", 0xC00009),
];

/// A broken style's first dash and period, a 1 pt line drawn 0.96 thick
/// (Word for Mac's PDFs, as paragraph borders).
fn dash(style: &str) -> Option<(f64, f64)> {
    Some(match style {
        "dotted" => (0.96, 1.92),
        "dashed" => (3.84, 7.68),
        "dashSmallGap" => (3.84, 4.8),
        "dotDash" => (6.72, 15.36),
        "dotDotDash" => (5.76, 15.36),
        _ => return None,
    })
}

#[test]
fn every_border_style_is_drawn_on_its_side_of_the_grid_line() {
    // A double's joins are Word's, checked below.
    let styles = STYLES.into_iter().filter(|(style, _)| *style != "double");
    let body: String = styles
        .clone()
        .map(|(style, colour)| {
            para(style)
                + &table(
                    &all_borders(style, 8, &format!("{colour:06X}")),
                    2,
                    &[row("", &[cell("", &para("a")), cell("", &para("b"))])],
                )
        })
        .collect();
    let document = document(&body);
    let rows = row_records(&document);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(&document, &options).unwrap();
    // A triple's joins are unmeasured.
    let warned: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.subject, w.count))
        .collect();
    assert_eq!(warned, [("table border join", 1)]);
    let page = &shapes(&bytes)[0];
    for ((style, colour), row) in styles.zip(&rows) {
        let (top, bottom) = (device(row.y), device(row.y + row.height));
        let (left, right) = (device(row.x), device(row.x + row.width));
        let sides = [left, device(row.cells[1].x), right];
        let across = across(page, colour);
        let down = down(page, colour);
        if let Some(pattern) = dash(style) {
            // Stroked along the middle of one thickness below, right of or
            // above the grid line.
            assert_eq!((across.len(), down.len()), (2, 3), "{style}: {page:?}");
            for line in across.iter().chain(&down) {
                assert!(line.stroked && close(line.thickness(), 0.96), "{style}");
                let (first, period) = line.dash.unwrap();
                assert!(
                    close(first, pattern.0) && close(period, pattern.1),
                    "{style}"
                );
            }
            assert!(close(across[0].top, top) && close(across[1].bottom, bottom));
            for (line, x) in down.iter().zip(sides) {
                assert!(close(line.left, x), "{style}: {line:?} {x}");
                assert!(close(line.top, top) && close(line.bottom, bottom));
            }
            continue;
        }
        // Each line 0.96 thick, the gaps between them as wide.
        let lines = match style {
            "triple" => 3,
            _ => 1,
        };
        assert_eq!(
            (across.len(), down.len()),
            (2 * lines, 3 * lines),
            "{style}: {page:?}"
        );
        for (k, (above, below)) in across[..lines]
            .iter()
            .zip(across[lines..].iter().rev())
            .enumerate()
        {
            let offset = 2.0 * k as f64 * 0.96;
            assert!(!above.stroked && close(above.thickness(), 0.96), "{style}");
            assert!(close(above.top, top + offset), "{style}: {above:?}");
            assert!(close(below.bottom, bottom - offset), "{style}: {below:?}");
            // To the right line's outer side.
            let thick = if style == "triple" { 5.0 } else { 1.0 };
            assert!(close(above.left, left), "{style}: {above:?}");
            assert!(
                close(above.right, device(row.x + row.width + thick)),
                "{style}"
            );
        }
        for (k, line) in down.iter().enumerate() {
            let x = sides[k / lines] + 2.0 * (k % lines) as f64 * 0.96;
            assert!(close(line.left, x), "{style}: {line:?}");
            assert!(close(line.top, top) && close(line.bottom, bottom));
        }
    }
}

#[test]
fn two_doubles_open_into_each_other_where_they_meet() {
    let document = document(&table(
        &all_borders("double", 12, "000000"),
        2,
        &[row("", &[cell("", &para("a")), cell("", &para("b"))])],
    ));
    let records = row_records(&document);
    let page = &shapes(&pdf(&document))[0];
    let (left, top) = (records[0].x, records[0].y);
    // The rows take the drawn width, 4.5 points, as the next paragraph would.
    let line = records[0].height - 9.0;
    assert!(line > 10.0 && line < 15.0, "{line}");
    // Word's two nested boxes: the outer rectangle unbroken across the top,
    // and each cell's inner one, which no line crosses into the next.
    let inner_top = device(top) + 2.0 * 1.44;
    let inner: Vec<_> = across(page, 0)
        .into_iter()
        .filter(|s| close(s.top, inner_top))
        .collect();
    let mut spans: Vec<_> = inner.iter().map(|s| (s.left, s.right)).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    // From each cell's inner left side to its inner right side.
    let from = |x: f64| device(left + x);
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert!(close(spans[0].0, from(0.0) + 2.0 * 1.44), "{spans:?}");
    assert!(close(spans[0].1, from(120.0) + 1.44), "{spans:?}");
    assert!(close(spans[1].0, from(120.0) + 2.0 * 1.44), "{spans:?}");
    let outer = across(page, 0)
        .into_iter()
        .find(|s| close(s.top, device(top)))
        .unwrap();
    assert!(outer.right - outer.left > 240.0, "{outer:?}");
}

#[test]
fn a_style_drawn_as_a_single_line_is_reported() {
    let body = table(
        &all_borders("wave", 8, "000000"),
        1,
        &[row("", &[cell("", &para("waves"))])],
    );
    let report = preflight(&document(&body)).unwrap();
    let approximated: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject))
        .collect();
    assert_eq!(
        approximated,
        [("pdf_decoration_approximated", "table border")]
    );
}

#[test]
fn a_paragraphs_border_or_shading_in_a_cell_is_reported() {
    let boxed = r#"<w:p><w:pPr><w:shd w:val="clear" w:fill="EEEEEE"/></w:pPr></w:p>"#;
    let body = table("", 1, &[row("", &[cell("", boxed)])]) + boxed;
    let report = preflight(&document(&body)).unwrap();
    let found: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject, w.count))
        .collect();
    assert_eq!(
        found,
        [(
            "pdf_decoration_approximated",
            "paragraph border or shading in a table cell",
            1
        )]
    );
}

#[test]
fn a_cell_paragraphs_shading_and_border_are_drawn_inside_the_cell_margins() {
    let boxed = r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="1" w:color="1F3A5F"/></w:pBdr><w:shd w:val="clear" w:fill="DCE6F0"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t>Option</w:t></w:r></w:p>"#;
    let margins = r#"<w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#;
    let body = table(
        margins,
        2,
        &[row("", &[cell("", boxed), cell("", &para("fee"))])],
    );
    let document = document(&body);
    let rows = row_records(&document);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(&document, &options).unwrap();
    let codes: Vec<_> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["pdf_decoration_approximated"]);
    let page = &shapes(&bytes)[0];
    let (cell, row) = (&rows[0].cells[0], &rows[0]);
    let fills = coloured(page, 0xDCE6F0);
    assert_eq!(fills.len(), 1, "{page:?}");
    let fill = fills[0];
    // Word for Mac: 1.44 pt outside the text, inside the cell's margins.
    assert!(close(fill.left, cell.x + 5.4 - 1.44), "{fill:?}");
    assert!(
        close(fill.right, cell.x + cell.width - 5.4 + 1.44),
        "{fill:?}"
    );
    assert!(close(fill.top, row.y), "{fill:?}");
    assert!(fill.bottom < row.y + row.height, "{fill:?}");
    let rules = coloured(page, 0x1F3A5F);
    assert_eq!(rules.len(), 1, "{page:?}");
    assert!(close(rules[0].top, fill.bottom), "{:?}", rules[0]);
}

/// A paragraph in Inter with `ppr` in its `w:pPr`.
fn styled(ppr: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
    )
}

/// The PDF of a document whose only warning is its cell paragraph boxes.
fn cell_boxes_pdf(document: &Document) -> Vec<u8> {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(document, &options).unwrap();
    let codes: Vec<_> = report.warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, ["pdf_decoration_approximated"]);
    bytes
}

fn red(sides: &[&str]) -> String {
    let lines: String = sides
        .iter()
        .map(|side| format!(r#"<w:{side} w:val="single" w:sz="8" w:space="1" w:color="C00000"/>"#))
        .collect();
    format!("<w:pBdr>{lines}</w:pBdr>")
}

#[test]
fn a_cell_paragraphs_box_is_clipped_to_its_cell() {
    let boxed =
        red(&["top", "left", "bottom", "right"]) + r#"<w:shd w:val="clear" w:fill="FFE699"/>"#;
    let zero =
        r#"<w:tcMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar>"#;
    let body = table(
        "",
        2,
        &[row(
            "",
            &[
                cell("", &para("left")),
                cell(zero, &styled(&boxed, "Boxed")),
            ],
        )],
    );
    let document = document(&body);
    let cell = &row_records(&document)[0].cells[1];
    let (left, right) = (cell.x, cell.x + cell.width);
    let page = &shapes(&cell_boxes_pdf(&document))[0];
    let fill = coloured(page, 0xFFE699);
    assert_eq!(fill.len(), 1, "{page:?}");
    assert!(
        close(fill[0].left, left) && close(fill[0].right, right),
        "{fill:?}"
    );
    // Word for Mac: the side lines fall outside the cell and are not seen.
    assert!(down(page, 0xC00000).is_empty(), "{page:?}");
    let lines = across(page, 0xC00000);
    assert_eq!(lines.len(), 2, "{page:?}");
    assert!(
        lines
            .iter()
            .all(|line| close(line.left, left) && close(line.right, right))
    );
}

#[test]
fn a_cell_paragraph_fills_to_its_side_lines_and_not_above_a_between_line() {
    let shade = |fill: &str| format!(r#"<w:shd w:val="clear" w:fill="{fill}"/>"#);
    let sides = red(&["left", "right"]) + &shade("BDD7EE");
    let joined = red(&["top", "left", "bottom", "right", "between"]) + &shade("C6E0B4");
    let content = styled(&sides, "Sides") + &styled(&joined, "First") + &styled(&joined, "Second");
    let margins = r#"<w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#;
    let document = document(&table(margins, 1, &[row("", &[cell("", &content)])]));
    let page = &shapes(&cell_boxes_pdf(&document))[0];
    let lines = down(page, 0xC00000);
    let sides = coloured(page, 0xBDD7EE);
    assert_eq!(sides.len(), 1, "{page:?}");
    // Word for Mac fills up to the side lines in a cell, closed or not.
    let (left, right) = (&lines[0], &lines[lines.len() - 1]);
    assert!(close(sides[0].left, left.right), "{sides:?} {left:?}");
    assert!(close(sides[0].right, right.left), "{sides:?} {right:?}");
    let fills = coloured(page, 0xC6E0B4);
    let between = across(page, 0xC00000)[1];
    assert_eq!(fills.len(), 2, "{page:?}");
    // And leaves the between line's 1 pt space above it unfilled, without
    // side lines.
    let space = between.top - fills[0].bottom;
    assert!((space - 1.0).abs() < 0.05, "{fills:?} {between:?}");
    assert!(close(fills[1].top, between.bottom), "{fills:?} {between:?}");
    let gap = (fills[0].bottom + between.top) / 2.0;
    assert!(
        !lines.iter().any(|line| line.top < gap && line.bottom > gap),
        "{lines:?}"
    );
}

#[test]
fn cell_fills_are_behind_the_text_and_the_lines_over_it() {
    let shaded = |fill: &str| format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#);
    let highlighted = r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/><w:highlight w:val="yellow"/></w:rPr><w:t>marked</w:t></w:r></w:p>"#;
    let body = table(
        &all_borders("single", 8, "404040"),
        2,
        &[
            row(
                "",
                &[
                    cell(&shaded("FFC000"), &para("orange")),
                    cell(&shaded("D9E2F3"), highlighted),
                ],
            ),
            row("", &[cell("", &para("plain")), cell("", &para("plain"))]),
        ],
    );
    let document = document(&body);
    let rows = row_records(&document);
    let page = &shapes(&pdf(&document))[0];
    for (cell, fill) in rows[0].cells.iter().zip([0xFFC000, 0xD9E2F3]) {
        let filled = coloured(page, fill);
        assert_eq!(filled.len(), 1, "{page:?}");
        let rect = filled[0];
        assert!(!rect.over_text, "{rect:?}");
        // Between the side borders, 1 pt lines centred half a point right of
        // the grid.
        assert!(close(rect.left, device(cell.x + 1.0)), "{rect:?}");
        assert!(close(rect.right, device(cell.x + cell.width)), "{rect:?}");
        assert!(close(rect.top, device(rows[0].y)));
        assert!(close(rect.bottom, device(rows[0].y + rows[0].height)));
    }
    let order = |colour: u32| page.iter().position(|s| s.colour == colour_bytes(colour));
    assert!(
        order(0xD9E2F3) < order(0xFFFF00),
        "the highlight is over the fill"
    );
    assert!(coloured(page, 0x404040).iter().all(|line| line.over_text));
}

fn colour_bytes(hex: u32) -> [u8; 3] {
    [16, 8, 0].map(|shift| (hex >> shift) as u8)
}

#[test]
fn a_header_row_is_painted_again_on_every_page_the_table_reaches() {
    let header = row(
        "<w:tblHeader/>",
        &[
            cell(r#"<w:shd w:val="clear" w:fill="1F4E79"/>"#, &para("Head A")),
            cell(r#"<w:shd w:val="clear" w:fill="1F4E79"/>"#, &para("Head B")),
        ],
    );
    let mut rows = vec![header];
    rows.extend((0..110).map(|n| {
        row(
            "",
            &[
                cell("", &para(&format!("row {n}"))),
                cell("", &para("value")),
            ],
        )
    }));
    let document = document(&table(&all_borders("single", 4, "404040"), 2, &rows));
    let bytes = pdf(&document);
    qpdf_check("headers.pdf", &bytes);
    let records = row_records(&document);
    let pages = shapes(&bytes);
    let texts = page_texts(&bytes);
    assert!(pages.len() >= 3, "{}", pages.len());
    for (index, (page, text)) in pages.iter().zip(&texts).enumerate() {
        let header = records
            .iter()
            .find(|r| r.page as usize == index + 1 && r.row == 0)
            .unwrap();
        assert_eq!(header.repeat, index > 0);
        let fills = coloured(page, 0x1F4E79);
        assert_eq!(fills.len(), 2, "page {}", index + 1);
        assert!(fills.iter().all(|f| close(f.top, device(header.y))));
        assert!(
            text.starts_with("Head AHead Brow"),
            "page {}: {text}",
            index + 1
        );
    }
}

#[test]
fn a_merged_cell_keeps_its_fill_across_a_page_and_no_line_inside() {
    let rows: Vec<String> = (0..60)
        .map(|n| {
            let merge = if n == 0 {
                r#"<w:vMerge w:val="restart"/><w:shd w:val="clear" w:fill="FFC000"/>"#
            } else {
                "<w:vMerge/>"
            };
            let first = if n == 0 { para("Merged") } else { para("") };
            row(
                "",
                &[cell(merge, &first), cell("", &para(&format!("row {n}")))],
            )
        })
        .collect();
    let document = document(&table(&all_borders("single", 8, "0070C0"), 2, &rows));
    let records = row_records(&document);
    let pages = shapes(&pdf(&document));
    assert_eq!(pages.len(), 2);
    let split = records[1].cells[1].x;
    for (index, page) in pages.iter().enumerate() {
        let on_page: Vec<_> = records
            .iter()
            .filter(|r| r.page as usize == index + 1)
            .collect();
        let (first, last) = (on_page[0], on_page[on_page.len() - 1]);
        let mut fills = coloured(page, 0xFFC000);
        fills.sort_by(|a, b| a.top.total_cmp(&b.top));
        assert!(close(fills[0].top, device(first.y)), "page {}", index + 1);
        assert!(close(
            fills[fills.len() - 1].bottom,
            device(last.y + last.height)
        ));
        assert!(
            fills
                .windows(2)
                .all(|pair| close(pair[0].bottom, pair[1].top))
        );
        // Only the table's top and bottom cross the merged column: on each
        // page, as Word closes and opens it at the break.
        let inside = across(page, 0x0070C0)
            .into_iter()
            .filter(|line| line.left < split - 1.0)
            .count();
        assert_eq!(inside, 2, "page {}: {first:?} {last:?}", index + 1);
    }
}

/// Each page's shapes and text.
fn pdf_pages(document: &Document) -> (Vec<Vec<Shape>>, Vec<String>) {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, _) = render(document, &options).unwrap();
    (shapes(&bytes), page_texts(&bytes))
}

/// `before` one-line rows, then five whose first cell is merged, holding
/// `lines` lines aligned `valign`.
fn aligned_merge(before: usize, valign: &str, lines: usize) -> Document {
    let one = |text: &str| row("", &[cell("", &para(text)), cell("", &para(text))]);
    let content: String = (0..lines).map(|n| para(&format!("merged {n}"))).collect();
    let restart = format!(r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{valign}"/>"#);
    let rows: Vec<String> = (0..before)
        .map(|_| one("before"))
        .chain([row("", &[cell(&restart, &content), cell("", &para("row"))])])
        .chain((0..4).map(|_| {
            row(
                "",
                &[cell("<w:vMerge/>", &para("")), cell("", &para("row"))],
            )
        }))
        .collect();
    document(&table("", 2, &rows))
}

/// The pages of a permissive render, whether it warns of a merge's
/// alignment, and that `strict` refuses exactly when it does.
fn renders_aligned_merges(document: &Document) -> (u32, bool) {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(document, &options).unwrap();
    let warned = report.warnings.iter().any(|w| {
        (w.code, w.subject)
            == (
                "pdf_layout_feature_ignored",
                "merged cell alignment across pages",
            )
    });
    assert_eq!(report.warnings.len(), usize::from(warned), "{report:?}");
    options.strict = true;
    let strict = render(document, &options).map_err(|err| err.reason().to_string());
    assert_eq!(strict.err(), warned.then(|| "pdf_not_faithful".to_string()));
    (report.pages.unwrap(), warned)
}

#[test]
fn an_aligned_merge_across_a_page_warns_only_when_word_was_not_measured() {
    // The page break moves up the merged rows as rows are added before it.
    let page_of = |before: usize, row: usize| {
        row_records(&aligned_merge(before, "top", 1))[before + row].page
    };
    let crossing = (30..60)
        .find(|&before| page_of(before, 0) == 1 && page_of(before, 4) == 2)
        .unwrap();
    // One row of the merge is left on the first page.
    let early = (crossing..60)
        .find(|&before| page_of(before, 0) == 1 && page_of(before, 1) == 2)
        .unwrap();
    for valign in ["center", "bottom"] {
        // The content fits between rows on the first page: aligned there.
        let document = aligned_merge(crossing, valign, 1);
        assert_eq!(renders_aligned_merges(&document), (2, false), "{valign}");
        let bytes = |document: &Document| {
            let mut options = PdfOptions::default();
            options.fonts = fonts();
            render(document, &options).unwrap().0
        };
        let top = aligned_merge(crossing, "top", 1);
        assert_eq!(pdf_pages(&document), pdf_pages(&top));
        assert_ne!(bytes(&document), bytes(&top));
        // Content going on to the next page is drawn at the top.
        let document = aligned_merge(early, valign, 3);
        assert_eq!(renders_aligned_merges(&document), (2, true), "{valign}");
        assert_eq!(
            pdf_pages(&document),
            pdf_pages(&aligned_merge(early, "top", 3))
        );
        assert_eq!(
            renders_aligned_merges(&aligned_merge(0, valign, 1)),
            (1, false)
        );
        // Content filling its box sits the same however it is aligned.
        assert_eq!(
            renders_aligned_merges(&aligned_merge(crossing, valign, 8)),
            (2, false)
        );
    }
    // A merge that moves to the next page whole is aligned there.
    let moved = (30..60).find(|&before| page_of(before, 0) == 2).unwrap();
    assert_eq!(
        renders_aligned_merges(&aligned_merge(moved, "bottom", 1)),
        (2, false)
    );
}

/// 200 merges of three to six rows in one table, holding one to three
/// lines beside rows of one to three; and each merge's rows.
fn many_merges(valign: &str) -> (Document, Vec<(usize, usize, usize)>) {
    let restart = format!(r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{valign}"/>"#);
    let (mut rows, mut merges) = (Vec::new(), Vec::new());
    for merge in 0..200 {
        let (first, count, lines) = (rows.len(), 3 + merge % 4, 1 + merge % 3);
        merges.push((first, count, lines));
        let content: String = (0..lines)
            .map(|line| para(&format!("m{merge} {line}")))
            .collect();
        for n in 0..count {
            let merged = match n {
                0 => cell(&restart, &content),
                _ => cell("<w:vMerge/>", &para("")),
            };
            let beside = para("row").repeat(1 + (merge + n) % 7 / 3);
            rows.push(row("", &[merged, cell("", &beside)]));
        }
    }
    (document(&table("", 2, &rows)), merges)
}

#[test]
fn two_hundred_aligned_merges_break_as_at_the_top_and_warn_where_unmeasured() {
    let breaks = |records: &[RowRecord]| -> Vec<(usize, u32, String, bool, bool)> {
        records
            .iter()
            .map(|r| {
                let place = format!("{} {}", r.y, r.height);
                (r.row, r.page, place, r.first, r.last)
            })
            .collect()
    };
    let (top, merges) = many_merges("top");
    let records = row_records(&top);
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(&top, &options).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let pages = report.pages.unwrap();
    let text = page_texts(&render(&top, &options).unwrap().0);
    // Word was measured where the first page's part ends between rows and
    // holds the content; content filling its box needs no alignment.
    let (mut crossing, mut unmeasured) = (0, Vec::new());
    for (merge, &(first, count, lines)) in merges.iter().enumerate() {
        let parts: Vec<&RowRecord> = records
            .iter()
            .filter(|r| (first..first + count).contains(&r.row))
            .collect();
        let page = parts[0].page;
        if parts.iter().all(|r| r.page == page) {
            continue;
        }
        crossing += 1;
        let ends_row = parts.iter().rfind(|r| r.page == page).unwrap().last;
        let shown = &text[page as usize - 1];
        let holds = (0..lines).all(|line| shown.contains(&format!("m{merge} {line}")));
        if !(ends_row && holds) {
            unmeasured.push(page);
        }
    }
    assert!(pages > 10 && crossing > 8, "{pages} {crossing}");
    assert!(
        !unmeasured.is_empty() && unmeasured.len() < crossing,
        "{unmeasured:?} of {crossing}"
    );
    for valign in ["center", "bottom"] {
        let (document, _) = many_merges(valign);
        assert_eq!(
            breaks(&row_records(&document)),
            breaks(&records),
            "{valign}"
        );
        let (_, report) = render(&document, &options).unwrap();
        assert_eq!(report.pages, Some(pages), "{valign}");
        // One warning, counting the merges and giving the first pages.
        let [warning] = report.warnings.as_slice() else {
            panic!("{report:?}");
        };
        assert_eq!(warning.subject, "merged cell alignment across pages");
        assert_eq!(warning.count, unmeasured.len(), "{valign}");
        let warned: Vec<u32> = warning.locations.iter().filter_map(|l| l.page).collect();
        let first = &unmeasured[..unmeasured.len().min(warned.len())];
        assert!(
            !warned.is_empty() && warned == first,
            "{warned:?} {unmeasured:?}"
        );
    }
}

#[test]
fn a_split_row_warns_only_when_its_nested_aligned_merge_is_cut() {
    // One row holding `before` lines, a nested table merged down three
    // rows, then `after` lines.
    let nested = |before: usize, after: usize| {
        let lines = |count| para("line").repeat(count);
        let restart = r#"<w:vMerge w:val="restart"/><w:vAlign w:val="bottom"/>"#;
        let rows = [restart, "<w:vMerge/>", "<w:vMerge/>"]
            .map(|merge| row("", &[cell(merge, &para("in")), cell("", &para("row"))]));
        let content = lines(before) + &table("", 2, &rows) + &lines(after);
        document(&table("", 1, &[row("", &[cell("", &content)])]))
    };
    assert_eq!(renders_aligned_merges(&nested(0, 70)), (2, false));
    let cut = (30..60).any(|before| renders_aligned_merges(&nested(before, 20)).1);
    assert!(cut);
}

#[test]
fn a_row_cut_by_the_page_shows_the_tables_bottom_and_top_at_the_seam() {
    let lines: String = (0..70).map(|n| para(&format!("line {n}"))).collect();
    let edges = [
        ("top", "single", 24, "C00000"),
        ("bottom", "single", 24, "00B050"),
        ("left", "single", 8, "404040"),
        ("right", "single", 8, "404040"),
        ("insideH", "single", 8, "0070C0"),
        ("insideV", "single", 8, "404040"),
    ];
    let rows = [
        row("", &[cell("", &para("before")), cell("", &para("before"))]),
        row("", &[cell("", &lines), cell("", &para("short"))]),
        row("", &[cell("", &para("after")), cell("", &para("after"))]),
    ];
    let document = document(&table(&borders(&edges), 2, &rows));
    let records = row_records(&document);
    let pages = shapes(&pdf(&document));
    let cut: Vec<_> = records.iter().filter(|r| r.row == 1).collect();
    assert_eq!(cut.len(), 2, "{records:?}");
    let page_one = across(&pages[0], 0x00B050);
    assert_eq!(page_one.len(), 1, "{:?}", pages[0]);
    let bottom = device(cut[0].y + cut[0].height);
    assert!(close(page_one[0].bottom, bottom) && close(page_one[0].thickness(), 2.88));
    let page_two = across(&pages[1], 0xC00000);
    assert_eq!(page_two.len(), 1, "{:?}", pages[1]);
    assert!(close(page_two[0].top, device(cut[1].y)));
}

#[test]
fn a_nested_table_is_drawn_in_its_cell_over_the_cells_fill() {
    let inner = table(
        &all_borders("single", 8, "4472C4"),
        1,
        &[
            row(
                "",
                &[cell(
                    r#"<w:shd w:val="clear" w:fill="D9E2F3"/>"#,
                    &para("Inner 1"),
                )],
            ),
            row("", &[cell("", &para("Inner 2"))]),
        ],
    );
    let outer = table(
        &all_borders("single", 8, "404040"),
        2,
        &[row(
            "",
            &[
                cell(
                    r#"<w:shd w:val="clear" w:fill="FFF2CC"/>"#,
                    &(para("Outer A") + &inner + &para("Outer A after")),
                ),
                cell("", &para("Outer B")),
            ],
        )],
    );
    let document = document(&outer);
    let records = row_records(&document);
    let bytes = pdf(&document);
    let page = &shapes(&bytes)[0];
    let outer_fill = coloured(page, 0xFFF2CC)[0];
    let inner_fill = coloured(page, 0xD9E2F3)[0];
    let position = |shape: Shape| page.iter().position(|s| *s == shape).unwrap();
    assert!(position(outer_fill) < position(inner_fill));
    let lines = coloured(page, 0x4472C4);
    assert!(!lines.is_empty());
    // As wide as the outer cell, the nested table keeps its set width, as in
    // Word for Mac (`beta-docs/probe-nested-565`), so it reaches past the
    // cell's right edge by the margin and borders to its left.
    for shape in lines.iter().chain([&inner_fill]) {
        assert!(shape.left >= outer_fill.left);
        assert!(shape.top >= outer_fill.top && shape.bottom <= outer_fill.bottom);
    }
    let nested: Vec<f64> = records
        .iter()
        .map(|r| r.width)
        .filter(|w| *w < 200.0)
        .collect();
    assert_eq!(nested, [120.0, 120.0], "{records:?}");
    assert_eq!(
        page_texts(&bytes)[0],
        "Outer AInner 1Inner 2Outer A afterOuter B"
    );
}

#[test]
fn spans_and_row_exceptions_draw_their_own_lines_and_text_reads_cell_by_cell() {
    let exception = r#"<w:tblPrEx><w:tblBorders><w:insideV w:val="single" w:sz="8" w:space="0" w:color="00B050"/></w:tblBorders></w:tblPrEx>"#;
    let rows = [
        row("", &[cell("", &para("r1c1")), cell("", &para("r1c2"))]),
        row(
            "",
            &[format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4800" w:type="dxa"/><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc>"#,
                para("r2 spans")
            )],
        ),
        format!(
            "<w:tr>{exception}{}{}</w:tr>",
            cell("", &para("r3c1")),
            cell("", &para("r3c2"))
        ),
    ];
    let document = document(&table(&all_borders("single", 8, "404040"), 2, &rows));
    let records = row_records(&document);
    let bytes = pdf(&document);
    let page = &shapes(&bytes)[0];
    let middle = device(records[0].cells[1].x);
    let at_middle = |colour| -> Vec<Shape> {
        down(page, colour)
            .into_iter()
            .filter(|line| close(line.left, middle))
            .collect()
    };
    let grey = at_middle(0x404040);
    assert_eq!(grey.len(), 1, "{grey:?}");
    assert!(
        close(grey[0].bottom, device(records[1].y)),
        "no line in the span"
    );
    let green = at_middle(0x00B050);
    assert_eq!(green.len(), 1, "{green:?}");
    assert!(close(green[0].top, device(records[2].y)));
    assert_eq!(page_texts(&bytes)[0], "r1c1r1c2r2 spansr3c1r3c2");
}

#[test]
fn the_content_cap_counts_the_table_layer() {
    let filled = cell(r#"<w:shd w:val="clear" w:fill="EEEEEE"/>"#, "<w:p/>");
    let rows: Vec<String> = (0..2000)
        .map(|_| {
            row(
                r#"<w:trHeight w:val="20" w:hRule="exact"/>"#,
                &vec![filled.clone(); 4],
            )
        })
        .collect();
    let document = document(&table("", 4, &rows));
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.limits.max_output_bytes = 10_000;
    let err = render(&document, &options).unwrap_err();
    assert_eq!(err.limit_exceeded().unwrap().limit, "max_pdf_content_bytes");
}

/// A one-paragraph body under a header holding `content`.
fn with_header(content: &str) -> Document {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{W}">{content}</w:hdr>"#
    );
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{}<w:sectPr><w:headerReference w:type="default" r:id="rId1"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        para("Body")
    );
    let types = CT_XML.replace(
        "</Types>",
        r#"<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/></Types>"#,
    );
    let rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/header" Target="header1.xml"/></Relationships>"#
    );
    let package = build_zip(&[
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", document.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/header1.xml", header.as_bytes()),
    ]);
    open_bytes(&package)
}

#[test]
fn a_tables_fill_in_a_header_is_under_the_headers_text() {
    let header = table(
        &all_borders("single", 8, "404040"),
        1,
        &[row(
            "",
            &[cell(
                r#"<w:shd w:val="clear" w:fill="FFC000"/>"#,
                &para("Letterhead"),
            )],
        )],
    );
    let bytes = pdf(&with_header(&header));
    let page = &shapes(&bytes)[0];
    let fill = coloured(page, 0xFFC000);
    assert_eq!(fill.len(), 1, "{page:?}");
    assert!(!fill[0].over_text, "drawn before the header's text");
    assert!(coloured(page, 0x404040).iter().all(|line| line.over_text));
    assert_eq!(page_texts(&bytes)[0], "LetterheadBody");
}

#[test]
fn a_shaded_header_paragraphs_fill_is_under_its_text() {
    let shaded = r#"<w:p><w:pPr><w:shd w:val="clear" w:fill="C6E0B4"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t>Letterhead</w:t></w:r></w:p>"#;
    let bytes = pdf(&with_header(shaded));
    let page = &shapes(&bytes)[0];
    let fill = coloured(page, 0xC6E0B4);
    assert_eq!(fill.len(), 1, "{page:?}");
    assert!(!fill[0].over_text, "drawn before the header's text");
    assert_eq!(page_texts(&bytes)[0], "LetterheadBody");
}

/// `body` in a package whose styles part holds `styles`.
fn styled_document(body: &str, styles: &str) -> Document {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body>{body}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    // A `w:docDefaults` half left out takes Word's defaults; these take none.
    let defaults = if styles.contains("<w:docDefaults") {
        ""
    } else {
        "<w:docDefaults><w:rPrDefault/><w:pPrDefault/></w:docDefaults>"
    };
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="{W}">{defaults}{styles}</w:styles>"#
    );
    let types = CT_XML.replace(
        "</Types>",
        r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#,
    );
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    open_bytes(&build_zip(&[
        RawMember::new("[Content_Types].xml", types.as_bytes()),
        RawMember::new("_rels/.rels", ROOT_RELS.as_bytes()),
        RawMember::new("word/document.xml", xml.as_bytes()),
        RawMember::new("word/_rels/document.xml.rels", rels.as_bytes()),
        RawMember::new("word/styles.xml", styles.as_bytes()),
    ]))
}

#[test]
fn every_leading_header_row_takes_the_first_rows_look() {
    // direct-formatted-table.nested-json: five tblHeader rows under a look
    // with firstRow, each drawn in the first row's fill as Word does.
    let style = |first_row: &str| {
        format!(
            r#"<w:style w:type="table" w:styleId="Heads"><w:tblStylePr w:type="firstRow">{first_row}</w:tblStylePr><w:tblStylePr w:type="band1Horz"><w:tcPr><w:shd w:val="clear" w:fill="DDEBF7"/></w:tcPr></w:tblStylePr></w:style>"#
        )
    };
    let tbl_pr = r#"<w:tblStyle w:val="Heads"/><w:tblLook w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>"#;
    let rows: Vec<String> = (0..7)
        .map(|n| {
            let tr_pr = if n < 3 { "<w:tblHeader/>" } else { "" };
            row(
                tr_pr,
                &[cell("", &para(&format!("r{n}"))), cell("", &para("v"))],
            )
        })
        .collect();
    let body = table(tbl_pr, 2, &rows);
    let head_fill = r#"<w:tcPr><w:shd w:val="clear" w:fill="1F4E79"/></w:tcPr>"#;
    let document = styled_document(&body, &style(head_fill));
    let records = row_records(&document);
    let page = &shapes(&pdf(&document))[0];
    let tops = |colour: u32| {
        let mut tops: Vec<f64> = coloured(page, colour).iter().map(|s| s.top).collect();
        tops.dedup_by(|a, b| close(*a, *b));
        tops
    };
    let at = |rows: &[usize]| -> Vec<f64> { rows.iter().map(|&r| device(records[r].y)).collect() };
    let heads = tops(0x1F4E79);
    assert_eq!(heads.len(), 3, "{heads:?}");
    assert!(heads.iter().zip(at(&[0, 1, 2])).all(|(a, b)| close(*a, b)));
    let bands = tops(0xDDEBF7);
    assert_eq!(
        bands.len(),
        2,
        "bands start below the header rows: {bands:?}"
    );
    assert!(bands.iter().zip(at(&[3, 5])).all(|(a, b)| close(*a, b)));

    // The preflight's scan sees the first row's paragraph look in each.
    let boxed = r#"<w:pPr><w:shd w:val="clear" w:fill="EEEEEE"/></w:pPr>"#;
    let report = preflight(&styled_document(&body, &style(boxed))).unwrap();
    let found: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.subject, w.count))
        .collect();
    assert_eq!(found, [("paragraph border or shading in a table cell", 6)]);
}

#[test]
fn the_content_cap_counts_border_bytes_as_they_are_written() {
    let rows: Vec<String> = (0..40)
        .map(|_| row("", &vec![cell("", "<w:p/>"); 4]))
        .collect();
    let document = document(&table(&all_borders("dotDotDash", 4, "404040"), 4, &rows));
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.limits.max_output_bytes = 100;
    let err = render(&document, &options).unwrap_err();
    let limit = err.limit_exceeded().unwrap();
    assert_eq!(limit.limit, "max_pdf_content_bytes");
    assert!(
        limit.observed < limit.allowed + 200,
        "stopped within a run of the cap, not at the page's close: {limit:?}"
    );
}

const MARK: &str = r#"w:id="1" w:author="A" w:date="2026-06-01T00:00:00Z""#;

/// `para`, its run inside a tracked `w:{kind}`, its mark tracked with it.
fn tracked_para(kind: &str, text: &str) -> String {
    let t = if matches!(kind, "del") {
        "delText"
    } else {
        "t"
    };
    format!(
        r#"<w:p><w:pPr><w:rPr><w:{kind} {MARK}/></w:rPr></w:pPr><w:{kind} {MARK}><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:{t}>{text}</w:{t}></w:r></w:{kind}></w:p>"#
    )
}

/// A row marked `w:{mark}` whose content is tracked as `w:{content}`.
fn tracked_row(mark: &str, content: &str, texts: [&str; 2]) -> String {
    row(
        &format!("<w:{mark} {MARK}/>"),
        &texts.map(|text| cell("", &tracked_para(content, text))),
    )
}

fn plain_row(texts: &[&str]) -> String {
    let cells: Vec<String> = texts.iter().map(|t| cell("", &para(t))).collect();
    row("", &cells)
}

fn deleted_cell(text: &str) -> String {
    cell(&format!("<w:cellDel {MARK}/>"), &tracked_para("del", text))
}

/// Columns of `widths` twips, every border drawn.
fn ruled(widths: &[u32], rows: &[String]) -> String {
    let grid: String = widths
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/>{}</w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>"#,
        all_borders("single", 8, "404040"),
        rows.concat()
    )
}

/// The PDF of `tracked` is the PDF of `accepted`, and preflight says the
/// changes are flattened.
fn assert_draws_as(tracked: &str, accepted: &str) {
    let body = |table: &str| para("before") + table + &para("after");
    let tracked = document(&body(tracked));
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(&tracked, &options).unwrap();
    let codes: Vec<&str> = report.warnings.iter().map(|w| w.code).collect();
    assert!(!codes.is_empty(), "no revision reported");
    assert!(
        codes.iter().all(|code| *code == "pdf_revisions_flattened"),
        "{codes:?}"
    );
    let accepted = document(&body(accepted));
    assert_eq!(page_texts(&bytes), page_texts(&pdf(&accepted)));
    assert!(bytes == pdf(&accepted), "drawn differently");
}

#[test]
fn a_deleted_row_vanishes_from_the_start_middle_and_end_of_its_table() {
    let gone = tracked_row("del", "del", ["gone", "gone too"]);
    let kept = [plain_row(&["a", "b"]), plain_row(&["c", "d"])];
    let accepted = ruled(&[2400, 2400], &kept);
    for at in 0..=kept.len() {
        let mut rows = kept.to_vec();
        rows.insert(at, gone.clone());
        assert_draws_as(&ruled(&[2400, 2400], &rows), &accepted);
    }
}

#[test]
fn a_deleted_header_row_is_not_repeated() {
    let header = |mark: &str, text: &str| row(mark, &[cell("", &para(text))]);
    let body: Vec<String> = (0..80).map(|n| plain_row(&[&format!("row {n}")])).collect();
    let deleted = header(&format!("<w:tblHeader/><w:del {MARK}/>"), "old head");
    let head = header("<w:tblHeader/>", "head");
    let accepted = [vec![head.clone()], body.clone()].concat();
    assert_draws_as(
        &ruled(&[2400], &[vec![deleted, head], body].concat()),
        &ruled(&[2400], &accepted),
    );
}

#[test]
fn an_inserted_row_is_kept() {
    let rows = [
        plain_row(&["a", "b"]),
        tracked_row("ins", "ins", ["new", "row"]),
    ];
    assert_draws_as(
        &ruled(&[2400, 2400], &rows),
        &ruled(
            &[2400, 2400],
            &[plain_row(&["a", "b"]), plain_row(&["new", "row"])],
        ),
    );
}

#[test]
fn a_moved_row_shows_only_where_it_moved_to() {
    let rows = [
        tracked_row("del", "moveFrom", ["moved", "row"]),
        plain_row(&["a", "b"]),
        tracked_row("ins", "moveTo", ["moved", "row"]),
    ];
    assert_draws_as(
        &ruled(&[2400, 2400], &rows),
        &ruled(
            &[2400, 2400],
            &[plain_row(&["a", "b"]), plain_row(&["moved", "row"])],
        ),
    );
}

#[test]
fn a_deleted_column_leaves_the_grid() {
    let rows = [
        row(
            "",
            &[
                cell("", &para("a")),
                deleted_cell("x"),
                cell("", &para("b")),
            ],
        ),
        row(
            "",
            &[
                cell("", &para("c")),
                deleted_cell("y"),
                cell("", &para("d")),
            ],
        ),
    ];
    assert_draws_as(
        &ruled(&[2400, 1200, 3600], &rows),
        &ruled(
            &[2400, 3600],
            &[plain_row(&["a", "b"]), plain_row(&["c", "d"])],
        ),
    );
}

/// A cell `gridSpan` columns wide.
fn spanning(span: usize, text: &str) -> String {
    cell(&format!(r#"<w:gridSpan w:val="{span}"/>"#), &para(text))
}

#[test]
fn a_deleted_cell_lets_the_rest_of_its_row_move_left_keeping_their_widths() {
    let full = plain_row(&["a", "b", "c"]);
    let rows = [
        full.clone(),
        row(
            "",
            &[
                cell("", &para("d")),
                deleted_cell("x"),
                cell("", &para("f")),
            ],
        ),
    ];
    // f moves to 120 pt and stays 180 wide, ending between the old lines.
    let accepted = [
        row(
            "",
            &[cell("", &para("a")), cell("", &para("b")), spanning(2, "c")],
        ),
        row("", &[cell("", &para("d")), spanning(2, "f")]),
    ];
    assert_draws_as(
        &ruled(&[2400, 1200, 3600], &rows),
        &ruled(&[2400, 1200, 2400, 1200], &accepted),
    );
}

#[test]
fn cells_past_the_grid_after_a_deleted_one_follow_by_count() {
    let gone = deleted_cell("x");
    let rows = [
        plain_row(&["a", "b", "c"]),
        row(
            "",
            &[
                gone.clone(),
                gone.clone(),
                cell("", &para("d")),
                cell("", &para("e")),
            ],
        ),
    ];
    // The deleted cells cover no width: d still starts at the left edge.
    let accepted = [
        rows[0].clone(),
        row("", &[spanning(3, "d"), cell("", &para("e"))]),
    ];
    assert_draws_as(
        &ruled(&[0, 0, 1200], &rows),
        &ruled(&[0, 0, 1200], &accepted),
    );

    // c2's left side is on the grid and its right past it.
    let grid = [1200, 1200, 900, 900, 3600];
    let deleted = |span: usize| {
        let mark = format!(r#"<w:gridSpan w:val="{span}"/><w:cellDel {MARK}/>"#);
        cell(&mark, &tracked_para("del", "x"))
    };
    let rows = [
        row(
            "",
            &[spanning(3, "c0"), gone, deleted(2), spanning(2, "c3")],
        ),
        row(
            "",
            &[
                deleted(3),
                spanning(2, "c1"),
                cell("", &para("c2")),
                deleted(2),
            ],
        ),
    ];
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    render(&document(&ruled(&grid, &rows)), &options).unwrap();
}

fn merged(vmerge: &str, texts: [&str; 2]) -> String {
    row(
        "",
        &[cell(vmerge, &para(texts[0])), cell("", &para(texts[1]))],
    )
}

#[test]
fn a_merge_whose_first_row_is_deleted_starts_at_the_next() {
    let restart = r#"<w:vMerge w:val="restart"/>"#;
    let head = plain_row(&["a", "b"]);
    let gone = row(
        &format!("<w:del {MARK}/>"),
        &[
            cell(restart, &tracked_para("del", "old")),
            cell("", &tracked_para("del", "row")),
        ],
    );
    let rest = merged("<w:vMerge/>", ["e", "f"]);
    assert_draws_as(
        &ruled(
            &[2400, 2400],
            &[
                head.clone(),
                gone,
                merged("<w:vMerge/>", ["c", "d"]),
                rest.clone(),
            ],
        ),
        &ruled(&[2400, 2400], &[head, merged(restart, ["c", "d"]), rest]),
    );
}

/// `para` with a bookmark around its run.
fn bookmarked(name: &str, para: &str) -> String {
    para.replacen(
        "<w:r>",
        &format!(r#"<w:bookmarkStart w:id="7" w:name="{name}"/><w:bookmarkEnd w:id="7"/><w:r>"#),
        1,
    )
}

#[test]
fn a_deleted_rows_and_cells_bookmarks_go_to_the_next_paragraph() {
    let link = r#"<w:p><w:hyperlink w:anchor="mark"><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/></w:rPr><w:t>see</w:t></w:r></w:hyperlink></w:p>"#;
    let gone = bookmarked("mark", &tracked_para("del", "x"));
    let mark = format!("<w:cellDel {MARK}/>");
    let deleted_row = row(
        &format!("<w:del {MARK}/>"),
        &[cell("", &gone), cell("", &tracked_para("del", "y"))],
    );
    let with_deleted_cell = row(
        "",
        &[
            cell("", &para("a")),
            cell(&mark, &gone),
            cell("", &para("b")),
        ],
    );
    let accepted = row(
        "",
        &[
            cell("", &para("a")),
            cell("", &bookmarked("mark", &para("b"))),
        ],
    );
    let next = plain_row(&["c", "d"]);
    for (tracked, accepted) in [
        (
            [deleted_row, next.clone()],
            vec![row(
                "",
                &[
                    cell("", &bookmarked("mark", &para("c"))),
                    cell("", &para("d")),
                ],
            )],
        ),
        ([with_deleted_cell, next.clone()], vec![accepted, next]),
    ] {
        assert_draws_as(
            &(link.to_string() + &ruled(&[2400, 2400], &tracked)),
            &(link.to_string() + &ruled(&[2400, 2400], &accepted)),
        );
    }
}

#[test]
fn a_deleted_rows_and_cells_borders_and_shading_are_not_reported() {
    let look = r#"<w:tcBorders><w:tl2br w:val="single" w:sz="8"/><w:top w:val="wave" w:sz="8"/></w:tcBorders><w:shd w:val="pct50" w:color="000000" w:fill="FFFFFF"/>"#;
    let marked = cell(
        &format!("{look}<w:cellDel {MARK}/>"),
        &tracked_para("del", "x"),
    );
    let deleted_row = row(
        &format!("<w:del {MARK}/>"),
        &[cell(look, &tracked_para("del", "y"))],
    );
    let rows = [row("", &[cell("", &para("a")), marked]), deleted_row];
    let accepted = [plain_row(&["a"])];
    assert_draws_as(&ruled(&[2400, 2400], &rows), &ruled(&[2400], &accepted));
}

#[test]
fn a_row_of_deleted_cells_vanishes() {
    let rows = [
        plain_row(&["a", "b"]),
        row("", &[deleted_cell("x"), deleted_cell("y")]),
    ];
    assert_draws_as(
        &ruled(&[2400, 2400], &rows),
        &ruled(&[2400, 2400], &[plain_row(&["a", "b"])]),
    );
}

#[test]
fn a_table_whose_every_row_is_deleted_vanishes_nested_or_not() {
    let gone = ruled(
        &[2400, 2400],
        &[
            tracked_row("del", "del", ["a", "b"]),
            tracked_row("del", "del", ["c", "d"]),
        ],
    );
    assert_draws_as(&gone, "");
    let holding = |inner: &str| {
        let content = para("outer") + inner + &para("still outer");
        ruled(&[4800], &[row("", &[cell("", &content)])])
    };
    assert_draws_as(&holding(&gone), &holding(""));
}

/// `columns` one-word cells under `tbl_pr`, as one row.
fn one_row(tbl_pr: &str, columns: usize) -> Document {
    let cells: Vec<String> = (0..columns).map(|_| cell("", &para("x"))).collect();
    document(&table(tbl_pr, columns, &[row("", &cells)]))
}

/// The left and right of each line running down page 1.
fn sides(document: &Document) -> Vec<(f64, f64)> {
    down(&shapes(&pdf(document))[0], 0)
        .iter()
        .map(|s| (s.left, s.right))
        .collect()
}

fn assert_spans(found: &[(f64, f64)], word: &[(f64, f64)]) {
    assert!(
        found.len() == word.len()
            && found
                .iter()
                .zip(word)
                .all(|(a, b)| close(a.0, b.0) && close(a.1, b.1)),
        "{found:?} {word:?}"
    );
}

#[test]
fn a_right_aligned_tables_right_line_ends_on_the_margin() {
    // Word for Mac's 3 pt and 0.5 pt lines end on the 540 pt margin.
    for (eighths, word) in [(24, (537.12, 540.0)), (4, (539.52, 540.0))] {
        let tbl_pr = format!(
            r#"<w:jc w:val="right"/>{}"#,
            all_borders("single", eighths, "000000")
        );
        let found = sides(&one_row(&tbl_pr, 2));
        assert_spans(&found[found.len() - 1..], &[word]);
    }
}

#[test]
fn inner_and_right_lines_sit_half_the_left_border_right_of_their_grid_lines() {
    let tbl_pr = borders(&[
        ("top", "single", 4, "000000"),
        ("left", "single", 24, "000000"),
        ("bottom", "single", 4, "000000"),
        ("right", "single", 4, "000000"),
        ("insideV", "single", 4, "000000"),
    ]);
    let document = one_row(&tbl_pr, 2);
    let x = row_records(&document)[0].x;
    // Each is centred 1.5 pt right of its grid line.
    let line = |grid: f64, width: f64, drawn: f64| {
        let left = device(x + grid + 1.5 - width / 2.0);
        (left, left + drawn)
    };
    assert_spans(
        &sides(&document),
        &[
            line(0.0, 3.0, 2.88),
            line(120.0, 0.5, 0.48),
            line(240.0, 0.5, 0.48),
        ],
    );
}

/// Every page's shapes and layout's rows.
fn drawn(document: &Document) -> (Vec<Vec<Shape>>, Vec<RowRecord>) {
    (shapes(&pdf(document)), row_records(document))
}

const RULES: [(&str, &str, u32, &str); 6] = [
    ("top", "single", 4, "000000"),
    ("left", "single", 4, "000000"),
    ("bottom", "single", 24, "0000FF"),
    ("right", "single", 4, "000000"),
    ("insideH", "single", 4, "FF0000"),
    ("insideV", "single", 4, "000000"),
];

#[test]
fn a_break_between_rows_closes_and_opens_the_table_with_its_own_borders() {
    // Ten rows of 64.8 pt fill the 648 pt body, but the tenth leaves no room
    // for the 3 pt bottom border Word closes the page with; the merge open
    // at the break is closed too.
    let rows: Vec<String> = (0..12)
        .map(|n| {
            let merge = match n {
                7 => r#"<w:vMerge w:val="restart"/>"#,
                8..=10 => "<w:vMerge/>",
                _ => "",
            };
            row(
                r#"<w:trHeight w:val="1286" w:hRule="exact"/>"#,
                &[cell(merge, &para("a")), cell("", &para("b"))],
            )
        })
        .collect();
    let (pages, records) = drawn(&document(&table(&borders(&RULES), 2, &rows)));
    let on_first: Vec<_> = records.iter().filter(|r| r.page == 1).collect();
    assert_eq!(on_first.len(), 9);
    let last = on_first[8];
    let blue = across(&pages[0], 0x0000FF);
    assert_eq!(blue.len(), 1, "{blue:?}");
    assert!(close(blue[0].thickness(), 2.88));
    assert!(blue[0].right - blue[0].left > 240.0, "{blue:?}");
    assert!((blue[0].bottom - (last.y + last.height)).abs() < DEVICE);
    assert!(
        across(&pages[0], 0xFF0000)
            .iter()
            .all(|red| red.bottom < blue[0].top),
    );
    let top = across(&pages[1], 0)[0];
    assert!(close(top.top, device(72.0)), "{top:?}");
    assert!(top.right - top.left > 240.0, "{top:?}");
}

#[test]
fn a_row_cut_under_a_repeated_header_has_no_table_top_border_and_closes_after_its_text() {
    let mut rules = RULES;
    rules[0] = ("top", "single", 24, "00B050");
    let long: String = (0..80).map(|n| para(&format!("long {n}"))).collect();
    let rows = [
        row(
            "<w:tblHeader/>",
            &[cell("", &para("head")), cell("", &para("head"))],
        ),
        row("", &[cell("", &long), cell("", &para("side"))]),
    ];
    let (pages, records) = drawn(&document(&table(&borders(&rules), 2, &rows)));
    // Above the header alone, not again under it.
    assert_eq!(across(&pages[1], 0x00B050).len(), 1);
    // The cut part closes after its last whole line, under the 0.5 pt rule
    // above it, not at the page's bottom.
    let line = records[0].height - 3.0;
    let cut = records.iter().find(|r| r.page == 1 && !r.last).unwrap();
    let lines = (cut.height - 0.5 - 3.0) / line;
    assert!((lines - lines.round()).abs() < 1e-6, "{lines}");
    let close_line = across(&pages[0], 0x0000FF)[0];
    assert!((close_line.bottom - (cut.y + cut.height)).abs() < DEVICE);
}

#[test]
fn a_tall_first_line_of_a_merge_does_not_stretch_its_first_row() {
    let big = r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/><w:sz w:val="72"/></w:rPr><w:t>BIG</w:t></w:r></w:p>"#;
    let mut rows = vec![row(
        "",
        &[
            cell(r#"<w:vMerge w:val="restart"/>"#, big),
            cell("", &para("r1")),
        ],
    )];
    rows.extend((0..5).map(|_| row("", &[cell("<w:vMerge/>", &para("")), cell("", &para("r"))])));
    let records = row_records(&document(&table(
        &all_borders("single", 4, "000000"),
        2,
        &rows,
    )));
    assert!(
        records[..5]
            .iter()
            .all(|r| (r.height - records[0].height).abs() < 0.01),
        "{records:?}"
    );
}

/// The subjects and codes a render warns of.
fn warnings(document: &Document) -> Vec<(&'static str, &'static str)> {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (_, report) = render(document, &options).unwrap();
    report
        .warnings
        .iter()
        .map(|w| (w.code, w.subject))
        .collect()
}

#[test]
fn a_double_meeting_an_unlike_border_warns() {
    let tbl_pr = borders(&[
        ("top", "double", 4, "000000"),
        ("insideV", "single", 4, "000000"),
    ]);
    let document = one_row(&tbl_pr, 2);
    assert_eq!(
        warnings(&document),
        [("pdf_decoration_approximated", "table border join")]
    );
    let found: Vec<_> = preflight(&document)
        .unwrap()
        .warnings
        .iter()
        .map(|w| (w.code, w.subject, w.count))
        .collect();
    assert_eq!(
        found,
        [("pdf_decoration_approximated", "table border join", 1)]
    );
}

#[test]
fn a_header_merge_running_below_a_repeated_header_warns() {
    let tall: String = (0..3).map(|n| para(&format!("merged {n}"))).collect();
    let mut rows = vec![row(
        "<w:tblHeader/>",
        &[
            cell(r#"<w:vMerge w:val="restart"/>"#, &tall),
            cell("", &para("head")),
        ],
    )];
    rows.extend((0..80).map(|n| {
        let merge = if n < 4 { "<w:vMerge/>" } else { "" };
        row("", &[cell(merge, &para("")), cell("", &para("value"))])
    }));
    let rules = all_borders("single", 4, "000000");
    let found = warnings(&document(&table(&rules, 2, &rows)));
    assert_eq!(
        found,
        [(
            "pdf_layout_feature_ignored",
            "header cell merged into the rows below"
        )]
    );
}

/// Each page's lowest baseline above the 3 pt blue line closing a table on
/// it, and that line's top, both from the page's top. A break beside a
/// merged line warns.
fn baselines_and_closing(document: &Document) -> Vec<(f64, f64)> {
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    let (bytes, report) = render(document, &options).unwrap();
    let hanging = "merged cell line beside a page break";
    assert!(
        report.warnings.iter().all(|w| w.subject == hanging),
        "{:?}",
        report.warnings
    );
    let pages = shapes(&bytes);
    let glyphs = glyphs::glyphs(&Pdf::parse(&bytes).unwrap());
    pages
        .iter()
        .zip(&glyphs)
        .filter_map(|(page, glyphs)| {
            let closing = across(page, 0x0000FF).first()?.top;
            let lowest = glyphs.iter().map(|glyph| glyph.y);
            Some((lowest.fold(0.0, f64::max), closing))
        })
        .collect()
}

#[test]
fn no_closing_border_crosses_a_merges_hanging_line_or_a_cut_last_row() {
    let tall: String = (0..9).map(|n| para(&format!("merged {n}"))).collect();
    for row_pr in ["", "<w:cantSplit/>"] {
        // The merge starts in the second row; the last row is two lines.
        let rows: Vec<String> = (0..7)
            .map(|n| {
                let (merge, content) = match n {
                    0 => ("", para("a")),
                    1 => (r#"<w:vMerge w:val="restart"/>"#, tall.clone()),
                    _ => ("<w:vMerge/>", para("")),
                };
                let value = para("value").repeat(if n == 3 { 2 } else { 1 });
                row(row_pr, &[cell(merge, &content), cell("", &value)])
            })
            .collect();
        // Every line the table may break at. Nothing follows it, so all the
        // text of a page it is on is above its closing border.
        for before in 36..52 {
            let body = para("filler").repeat(before) + &table(&borders(&RULES), 2, &rows);
            for (lowest, closing) in baselines_and_closing(&document(&body)) {
                assert!(
                    lowest < closing,
                    "{row_pr} {before}: {lowest} under {closing}"
                );
            }
        }
    }
}

#[test]
fn a_nested_table_keeps_a_set_width_and_an_automatic_one_shrinks() {
    let rows = [plain_row(&["n"])];
    let fixed = table(&all_borders("single", 8, "4472C4"), 1, &rows);
    // No fixed layout and no preferred width: an automatic width.
    let automatic = format!(
        r#"<w:tbl><w:tblPr>{}</w:tblPr><w:tblGrid><w:gridCol w:w="2400"/></w:tblGrid>{}</w:tbl>"#,
        all_borders("single", 8, "4472C4"),
        rows.concat()
    );
    let no_margins = r#"<w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>"#;
    let margins = r#"<w:tblCellMar><w:left w:w="113" w:type="dxa"/><w:right w:w="113" w:type="dxa"/></w:tblCellMar>"#;
    // The nested table is as wide as the 120 pt cell holding it.
    let width = |inner: &str, tbl_pr: &str, beside: bool| {
        let holder = cell("", &(inner.to_string() + &para("after")));
        let mut cells = vec![holder];
        if beside {
            cells.push(cell("", &para("beside")));
        }
        let tbl_pr = all_borders("single", 8, "404040") + tbl_pr;
        let outer = table(&tbl_pr, cells.len(), &[row("", &cells)]);
        let records = row_records(&document(&outer));
        records.iter().map(|r| r.width).fold(f64::MAX, f64::min)
    };
    // A set width is kept, as in Word for Mac, in cells with 5.65 pt side
    // margins too (`beta-docs/probe-nested-565`).
    for (tbl_pr, beside) in [
        (no_margins, false),
        (no_margins, true),
        (margins, false),
        (margins, true),
    ] {
        assert_eq!(width(&fixed, tbl_pr, beside), 120.0, "{tbl_pr} {beside}");
    }
    // An automatic one: unnarrowed in Word's measured case; elsewhere
    // (unmeasured) shrunk so that nothing beside is covered.
    assert_eq!(width(&automatic, no_margins, false), 120.0);
    assert!(width(&automatic, no_margins, true) < 120.0);
    assert!(width(&automatic, margins, false) < 120.0);
}

/// Whether a render warns of `subject` alone, and that `strict` refuses
/// exactly then.
fn refused_for(document: &Document, subject: &str) -> bool {
    let found = warnings(document);
    let warned = !found.is_empty();
    if warned {
        assert_eq!(found, [("pdf_layout_feature_ignored", subject)]);
    }
    let mut options = PdfOptions::default();
    options.fonts = fonts();
    options.strict = true;
    let strict = render(document, &options).map_err(|err| err.reason().to_string());
    assert_eq!(strict.err(), warned.then(|| "pdf_not_faithful".to_string()));
    warned
}

#[test]
fn text_below_an_exact_height_row_warns() {
    const SUBJECT: &str = "text below an exact-height row";
    let exact = |twips: u32, cells: &[String]| {
        let height = format!(r#"<w:trHeight w:val="{twips}" w:hRule="exact"/>"#);
        row(&height, cells)
    };
    let refused = |rows: &[String]| {
        let body = table(&all_borders("single", 4, "000000"), 2, rows) + &para("after");
        refused_for(&document(&body), SUBJECT)
    };
    let two = para("one") + &para("two");
    let beside = |content: &str| [cell("", content), cell("", &para(""))];
    assert!(refused(&[exact(240, &beside(&two))]));
    assert!(refused(&[exact(160, &beside(&para("one")))]));
    // One line in a 12 pt row, empty lines and a spacer row stay accepted.
    assert!(!refused(&[exact(280, &beside(&para("one")))]));
    assert!(!refused(&[exact(240, &beside(&(para("") + &para(""))))]));
    assert!(!refused(&[exact(40, &beside(&para("")))]));
    // A row grows to an at-least height.
    let at_least = row(r#"<w:trHeight w:val="240"/>"#, &beside(&two));
    assert!(!refused(&[at_least]));
    // A merge's text goes on into its next rows, and is clipped only below
    // its last one.
    let merged = |content: &str, last: u32| {
        let start = r#"<w:vMerge w:val="restart"/>"#;
        [
            exact(160, &[cell(start, content), cell("", &para(""))]),
            exact(last, &[cell("<w:vMerge/>", &para("")), cell("", &para(""))]),
        ]
    };
    assert!(!refused(&merged(&two, 600)));
    assert!(!refused(&merged(&para("one"), 160)));
    assert!(refused(&merged(&two, 160)));
    // A nested table's exact row, and an exact row around a nested table.
    let inner = |twips| table("", 1, &[exact(twips, &[cell("", &two)])]) + &para("");
    assert!(refused(&[row("", &beside(&inner(240)))]));
    assert!(!refused(&[row("", &beside(&inner(600)))]));
    assert!(refused(&[exact(240, &beside(&inner(600)))]));
    // In a header too.
    let header = table("", 1, &[exact(240, &[cell("", &two)])]) + &para("");
    assert!(refused_for(&with_header(&header), SUBJECT));
}

#[test]
fn a_page_break_beside_a_merged_cells_hanging_line_warns() {
    const SUBJECT: &str = "merged cell line beside a page break";
    // Each 18 pt line of the merged cell straddles the rows beside it.
    let large = |n: usize| {
        format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter"/><w:sz w:val="36"/></w:rPr><w:t>m{n}</w:t></w:r></w:p>"#
        )
    };
    let tall: String = (0..6).map(large).collect();
    for row_pr in ["", "<w:cantSplit/>"] {
        let rows: Vec<String> = (0..12)
            .map(|n| {
                let merge = if n == 0 {
                    r#"<w:vMerge w:val="restart"/>"#
                } else {
                    "<w:vMerge/>"
                };
                let content = if n == 0 { tall.clone() } else { para("") };
                row(row_pr, &[cell(merge, &content), cell("", &para("value"))])
            })
            .collect();
        for rules in [all_borders("single", 4, "000000"), String::new()] {
            let outcomes: Vec<bool> = (30..56)
                .map(|before| {
                    let body = para("filler").repeat(before) + &table(&rules, 2, &rows);
                    refused_for(&document(&body), SUBJECT)
                })
                .collect();
            // Breaks through the merge warn; a table whole on a page does
            // not.
            assert!(!outcomes[0], "{row_pr}: {outcomes:?}");
            assert!(outcomes.contains(&true), "{row_pr}: {outcomes:?}");
        }
    }
}

/// A running merge that a splitting row leaves no line is warned of: Word
/// closes the rows up after it (`leftovers-c1`, banded).
#[test]
fn a_running_merge_left_no_line_warns() {
    let tall = r#"<w:p><w:pPr><w:spacing w:before="14000"/></w:pPr></w:p>"#;
    let refused = |first: &str| {
        let merged = format!(r#"<w:p><w:pPr><w:spacing w:before="{first}"/></w:pPr></w:p>"#)
            + &para("m").repeat(60);
        let start = r#"<w:vMerge w:val="restart"/>"#;
        let rows = [
            row("", &[cell(start, &merged), cell("", &(para("one") + tall))]),
            row("", &[cell("<w:vMerge/>", &para("")), cell("", &para("x"))]),
        ];
        let body = table(&all_borders("single", 4, "000000"), 2, &rows);
        refused_for(&document(&body), "merged cell line beside a page break")
    };
    assert!(!refused("0"));
    assert!(refused("400"));
}

/// A split row's set height is warned of only where the bottom margin cuts
/// it (`v2-set-short` matches Word otherwise); a nested table broken between
/// rows is drawn as Word draws it (`r5-nested-table-rows`).
#[test]
fn a_split_set_height_row_warns_only_past_the_bottom_margin() {
    let subjects = |body: String| {
        let mut options = PdfOptions::default();
        options.fonts = fonts();
        let (_, report) = render(&document(&body), &options).unwrap();
        report
            .warnings
            .iter()
            .map(|w| w.subject)
            .collect::<Vec<_>>()
    };
    let lines = |count| para("line").repeat(count);
    let set = |twips: u32| format!(r#"<w:trHeight w:val="{twips}"/>"#);
    let one = |tr_pr: &str, content: &str| table("", 1, &[row(tr_pr, &[cell("", content)])]);
    assert_eq!(subjects(one(&set(400), &lines(80))), [""; 0]);
    // Taller than the page's 648 points.
    assert_eq!(
        subjects(one(&set(14000), &lines(80))),
        ["a set row height past the bottom margin"]
    );
    assert_eq!(subjects(one("", &lines(80))), [""; 0]);
    // 40 lines fit the page with the nested table, which 30 lines follow.
    let nested = |tr_pr: &str, rows: usize, height: usize| {
        let rows: Vec<String> = (0..rows)
            .map(|n| {
                let header = if n == 0 { tr_pr } else { "" };
                row(header, &[cell("", &lines(height))])
            })
            .collect();
        one("", &(lines(40) + &table("", 1, &rows) + &para("")))
    };
    assert_eq!(subjects(nested("", 30, 1)), [""; 0]);
    assert_eq!(subjects(nested("<w:tblHeader/>", 2, 30)), [""; 0]);
}
