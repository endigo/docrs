use std::collections::HashMap;
use std::rc::Rc;

use super::cascade::{Bands, Part, Parts, Position, Region, TableLook, parts_of};
use super::colour::{Palette, Rgb};
use super::edges::{Edges, GridCell};
use super::look::{Border, EDGE_SIDES, Edge, VAlign, read_edge};
use super::props::{side, twips};
use super::styles::{self, TableStyle, band_size};
use super::{Block, Builder, Cell, Formatting, Row, Table, TableAlign};
use crate::layout::DECORATION_APPROXIMATED;
use crate::layout::fields::LayoutWarning;
use crate::wml::{W, w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

/// Word's table grid holds at most 63 columns.
const MAX_GRID_COLUMNS: usize = 63;

/// Grid positions this close are one line.
const SAME_LINE: f64 = 0.01;

/// A `w:tcPr`'s look; `Some(None)` is no fill.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct CellProps {
    fill: Option<Option<Rgb>>,
    valign: Option<VAlign>,
    /// By `EDGE_SIDES`.
    borders: [Option<Edge>; 6],
    margins: [Option<f64>; 4],
}

impl CellProps {
    pub(super) fn merge(&mut self, other: &CellProps) {
        self.fill = other.fill.or(self.fill);
        self.valign = other.valign.or(self.valign);
        set(&mut self.borders, other.borders);
        set(&mut self.margins, other.margins);
    }

    pub(super) fn clear_borders(&mut self) {
        self.borders = [None; 6];
    }
}

/// Each value `top` sets replaces `base`'s.
fn set<T: Copy, const N: usize>(base: &mut [Option<T>; N], top: [Option<T>; N]) {
    for (slot, value) in base.iter_mut().zip(top) {
        if value.is_some() {
            *slot = value;
        }
    }
}

pub(super) fn read_cell_props(
    tree: &XmlTree,
    tc_pr: Option<NodeId>,
    palette: &Palette,
) -> CellProps {
    let Some(tc_pr) = tc_pr else {
        return CellProps::default();
    };
    CellProps {
        fill: w_child(tree, tc_pr, "shd").map(|shd| palette.shading(tree, shd)),
        valign: w_child(tree, tc_pr, "vAlign").and_then(|v| VAlign::read(w_attr(tree, v, "val"))),
        borders: read_edges(tree, w_child(tree, tc_pr, "tcBorders"), palette),
        margins: margins(tree, w_child(tree, tc_pr, "tcMar")),
    }
}

/// `w:tblBorders` or `w:tcBorders` sides, by `EDGE_SIDES`.
pub(super) fn read_edges(
    tree: &XmlTree,
    borders: Option<NodeId>,
    palette: &Palette,
) -> [Option<Edge>; 6] {
    let mut out = [None; 6];
    if let Some(borders) = borders {
        for (slot, names) in out.iter_mut().zip(EDGE_SIDES) {
            *slot = side(tree, borders, names).map(|s| read_edge(tree, s, palette));
        }
    }
    out
}

/// What a cell's paragraphs take from its table.
#[derive(Clone)]
pub(crate) struct TableCtx {
    pub(super) style: Rc<TableStyle>,
    pub(crate) parts: Parts,
}

impl TableCtx {
    pub(crate) fn new(format: &TableFormat, parts: Parts) -> TableCtx {
        TableCtx {
            style: format.style.clone(),
            parts,
        }
    }
}

/// A table's style, resolved, and its `w:tblLook`.
pub(crate) struct TableFormat {
    pub(crate) style: Rc<TableStyle>,
    pub(crate) look: TableLook,
}

/// For each of a cell's edges (top, left, bottom, right), the side of
/// `EDGE_SIDES` a format covering `region` gives it: the region's own
/// edge, else its inside one.
fn sides_in(region: Region, row: usize, column: usize) -> [usize; 4] {
    [
        if row == region.top { 0 } else { 4 },
        if column == region.left { 1 } else { 5 },
        if row == region.bottom { 2 } else { 4 },
        if column == region.right { 3 } else { 5 },
    ]
}

/// A cell's candidate edges from cascade levels, nearest first: the first
/// line or `nil` wins, and `none` defers to the next level (MS-OI29500
/// §2.1.169).
fn candidates(levels: &[([Option<Edge>; 6], [usize; 4])]) -> [Edge; 4] {
    std::array::from_fn(|edge| {
        levels
            .iter()
            .find_map(|(sides, map)| sides[map[edge]].filter(|side| *side != Edge::None))
            .unwrap_or(Edge::None)
    })
}

/// A row exception (`w:tblPrEx`): table properties for one row. Word for
/// Mac 16.115 draws no fill from its `w:shd`.
struct Exception {
    margins: [Option<f64>; 4],
    borders: [Option<Edge>; 6],
}

/// A cell as far as its borders take: its width, formats, fill and
/// alignment, place in a vertical merge (none 0, first 1, later 2) and
/// candidate edges on the grid.
struct ReadCell {
    width: f64,
    regions: Vec<(Part, Region)>,
    look: (Option<Rgb>, VAlign),
    vmerge: u8,
    grid: GridCell,
}

/// What reading a table's rows shares: the table-wide properties, and the
/// grid as the rows extend it.
struct TableReader {
    format: TableFormat,
    palette: Palette,
    margins: [Option<f64>; 4],
    borders: [Option<Edge>; 6],
    fill: Option<Option<Rgb>>,
    bands: Bands,
    /// Column widths.
    grid: Vec<f64>,
    rows: usize,
    /// Leading `w:tblHeader` rows.
    heads: usize,
    /// The fill and alignment of each grid column's open vertical merge.
    merges: HashMap<usize, (Option<Rgb>, VAlign)>,
    /// By kept row and cell.
    places: Vec<Vec<Place>>,
}

/// A cell's first grid column and how many it spans.
#[derive(Clone, Copy)]
struct Place {
    column: usize,
    span: usize,
}

impl TableReader {
    fn new(fmt: &mut Formatting, tree: &XmlTree, tbl: NodeId) -> TableReader {
        let palette = fmt.theme.palette.clone();
        let tbl_pr = w_child(tree, tbl, "tblPr");
        let pr = |name: &str| tbl_pr.and_then(|p| w_child(tree, p, name));
        let format = fmt.table(tree, tbl);
        let style = format.style.clone();
        let mut table_margins = style.margins;
        // Word for Mac 16.115: a table on the default table style, or on one
        // based on it, has 5.4 points each side where no style sets them;
        // any other, or one in a document with no default, has none.
        if style.on_default {
            for slot in &mut table_margins[2..] {
                slot.get_or_insert(5.4);
            }
        }
        set(&mut table_margins, margins(tree, pr("tblCellMar")));
        let mut borders = style.borders;
        set(&mut borders, read_edges(tree, pr("tblBorders"), &palette));
        let deleted = deleted_columns(tree, tbl);
        let mut grid: Vec<f64> = w_child(tree, tbl, "tblGrid")
            .map(|g| {
                w_children(tree, g, "gridCol")
                    .map(|c| twips(tree, c, "w").unwrap_or(0.0))
                    .take(MAX_GRID_COLUMNS)
                    .zip(&deleted)
                    .filter_map(|(width, &deleted)| (!deleted).then_some(width))
                    .collect()
            })
            .unwrap_or_default();
        let places = places(tree, tbl, &deleted, &mut grid);
        TableReader {
            margins: table_margins,
            borders,
            fill: pr("shd")
                .map(|shd| palette.shading(tree, shd))
                .or(style.fill),
            bands: (
                band_size(tree, tbl_pr, "tblStyleRowBandSize").unwrap_or(style.bands.0),
                band_size(tree, tbl_pr, "tblStyleColBandSize").unwrap_or(style.bands.1),
            ),
            grid,
            rows: rows(tree, tbl).count(),
            heads: header_rows(tree, tbl),
            merges: HashMap::new(),
            places,
            format,
            palette,
        }
    }

    fn row(
        &mut self,
        builder: &mut Builder<'_>,
        tree: &XmlTree,
        tr: NodeId,
        index: usize,
    ) -> (Row, Vec<GridCell>) {
        let tr_pr = w_child(tree, tr, "trPr");
        let prop = |name: &str| tr_pr.and_then(|p| w_child(tree, p, name));
        let exception = self.exception(tree, tr);
        let columns = cells(tree, tr).count();
        let mut cells = Vec::with_capacity(columns);
        let mut grid_row = Vec::with_capacity(columns);
        for tc in tree.child_elements(tr) {
            if !tree.is(tc, W, "tc") || cell_deleted(tree, tc) {
                builder.loose_bookmarks(tree, tc);
                continue;
            }
            let cell_index = cells.len();
            let at = self.position(&builder.fmt, index, (cell_index, columns));
            let place = self.places[index][cell_index];
            let (cell, grid_cell) = self.cell(builder, tree, tc, at, place, &exception);
            cells.push(cell);
            grid_row.push(grid_cell);
        }
        let flag = |name: &str| prop(name).is_some_and(|n| super::on_off(tree, n));
        let row = Row {
            cells,
            height: prop("trHeight").and_then(|h| {
                twips(tree, h, "val").map(|v| (v, w_attr(tree, h, "hRule") == Some("exact")))
            }),
            border_top: 0.0,
            border_bottom: 0.0,
            border_cut: 0.0,
            border_close: 0.0,
            cant_split: flag("cantSplit"),
            header: flag("tblHeader"),
            node: Some(tr),
        };
        (row, grid_row)
    }

    fn exception(&self, tree: &XmlTree, tr: NodeId) -> Exception {
        let exception = w_child(tree, tr, "tblPrEx");
        let ex = |name: &str| exception.and_then(|e| w_child(tree, e, name));
        let mut exception = Exception {
            margins: self.margins,
            borders: read_edges(tree, ex("tblBorders"), &self.palette),
        };
        set(&mut exception.margins, margins(tree, ex("tblCellMar")));
        exception
    }

    fn position(
        &self,
        fmt: &Formatting,
        row: usize,
        (column, columns): (usize, usize),
    ) -> Position {
        Position {
            row,
            rows: self.rows,
            column,
            columns,
            heads: self.heads,
            grouped_heads: fmt.grouped_heads,
        }
    }

    fn cell(
        &mut self,
        builder: &mut Builder<'_>,
        tree: &XmlTree,
        tc: NodeId,
        at: Position,
        Place { column, span }: Place,
        exception: &Exception,
    ) -> (Cell, GridCell) {
        let tc_pr = w_child(tree, tc, "tcPr");
        let prop = |name: &str| tc_pr.and_then(|p| w_child(tree, p, name));
        let ReadCell {
            width,
            regions,
            look: (fill, valign),
            vmerge,
            grid,
        } = self.grid_cell(tree, tc, at, Place { column, span }, exception);
        let mut cell_margins = exception.margins;
        set(&mut cell_margins, self.style_margins(&regions));
        set(&mut cell_margins, margins(tree, prop("tcMar")));
        let ctx = TableCtx::new(&self.format, parts_of(&regions));
        let mut blocks = Vec::new();
        builder.blocks(tree, tc, Some(&ctx), &mut blocks);
        let cell = Cell {
            width,
            margins: cell_margins.map(|margin| margin.unwrap_or(0.0)),
            blocks,
            vmerge,
            column,
            fill,
            valign,
            merge_shift: None,
        };
        (cell, grid)
    }

    fn grid_cell(
        &mut self,
        tree: &XmlTree,
        tc: NodeId,
        at: Position,
        Place { column, span }: Place,
        exception: &Exception,
    ) -> ReadCell {
        let tc_pr = w_child(tree, tc, "tcPr");
        let prop = |name: &str| tc_pr.and_then(|p| w_child(tree, p, name));
        let width = self.width(column, span, prop("tcW"), tree);
        let open = self.merges.contains_key(&column);
        // A continuation of no merge, as when its first row is deleted,
        // starts one.
        let vmerge = match prop("vMerge") {
            None => 0,
            Some(v) if open && w_attr(tree, v, "val") != Some("restart") => 2,
            Some(_) => 1,
        };
        let regions = self.format.look.parts(at, self.bands);
        let own = read_cell_props(tree, tc_pr, &self.palette);
        let look = self.look(&regions, &own, column, vmerge);
        let (edges, cut) = self.edges(&regions, &own, exception, at);
        let grid_cell = GridCell {
            column,
            span,
            merged_up: vmerge == 2,
            edges,
            cut,
        };
        ReadCell {
            width,
            regions,
            look,
            vmerge,
            grid: grid_cell,
        }
    }

    /// A cell's width from the grid, else its own; the grid grows to hold it.
    fn width(&mut self, column: usize, span: usize, tc_w: Option<NodeId>, tree: &XmlTree) -> f64 {
        let width = if self.grid.len() >= column + span {
            self.grid[column..column + span].iter().sum()
        } else {
            tc_w.and_then(|w| twips(tree, w, "w")).unwrap_or(72.0)
        };
        while self.grid.len() < (column + span).min(MAX_GRID_COLUMNS) {
            self.grid.push(width / span as f64);
        }
        width
    }

    /// A cell's fill and vertical alignment: its own, else its formats'
    /// (the last to apply first), the style's and the table's;
    /// a merge's continuation keeps its first cell's.
    /// The margins the table style's cell properties set in a cell
    /// `regions` reach, the last format to apply winning.
    fn style_margins(&self, regions: &[(Part, Region)]) -> [Option<f64>; 4] {
        let style = &self.format.style;
        let mut out = style.cell.margins;
        for look in regions.iter().filter_map(|(part, _)| style.part(*part)) {
            set(&mut out, look.cell.margins);
        }
        out
    }

    fn look(
        &mut self,
        regions: &[(Part, Region)],
        own: &CellProps,
        column: usize,
        vmerge: u8,
    ) -> (Option<Rgb>, VAlign) {
        let style = &self.format.style;
        let mut props = CellProps {
            fill: self.fill,
            ..CellProps::default()
        };
        props.merge(&style.cell);
        for look in regions.iter().filter_map(|(part, _)| style.part(*part)) {
            props.merge(&look.cell);
        }
        props.merge(own);
        let look = (props.fill.flatten(), props.valign.unwrap_or_default());
        match vmerge {
            1 => {
                self.merges.insert(column, look);
            }
            2 => return self.merges.get(&column).copied().unwrap_or(look),
            _ => {
                self.merges.remove(&column);
            }
        }
        look
    }

    /// A cell's candidate edges: its own, its formats' (the last to apply
    /// first), the row's and the table's; and its top and bottom where a
    /// page break cuts it, which take the table's top and bottom borders
    /// (Word for Mac 16.115).
    fn edges(
        &self,
        regions: &[(Part, Region)],
        own: &CellProps,
        exception: &Exception,
        at: Position,
    ) -> ([Edge; 4], [Edge; 2]) {
        let style = &self.format.style;
        let whole = Region {
            top: 0,
            bottom: at.rows - 1,
            left: 0,
            right: at.columns - 1,
        };
        let table_sides = sides_in(whole, at.row, at.column);
        let mut levels = vec![(own.borders, [0, 1, 2, 3])];
        levels.extend(regions.iter().rev().filter_map(|(part, region)| {
            let look = style.part(*part)?;
            Some((look.cell.borders, sides_in(*region, at.row, at.column)))
        }));
        levels.push((exception.borders, table_sides));
        levels.push((self.borders, table_sides));
        let edges = candidates(&levels);
        let outer = [0, table_sides[1], 2, table_sides[3]];
        let count = levels.len();
        for level in &mut levels[count - 2..] {
            level.1 = outer;
        }
        let [top, _, bottom, _] = candidates(&levels);
        (edges, [top, bottom])
    }
}

/// Whether `tbl` has a border join Word was not measured to draw
/// ([`Edges::unmeasured_join`]), for the preflight, which lays nothing out.
/// As layout does, it counts the table's grid slots in `slots` and resolves
/// no borders past `max`, where layout fails.
#[cfg(feature = "pdf")]
pub(crate) fn unmeasured_join(
    fmt: &mut Formatting,
    tree: &XmlTree,
    tbl: NodeId,
    (slots, max): (&mut u64, u64),
) -> bool {
    let mut reader = TableReader::new(fmt, tree, tbl);
    let grid_rows: Vec<Vec<GridCell>> = rows(tree, tbl)
        .enumerate()
        .map(|(index, tr)| {
            let exception = reader.exception(tree, tr);
            let columns = cells(tree, tr).count();
            cells(tree, tr)
                .enumerate()
                .map(|(cell, tc)| {
                    let at = reader.position(fmt, index, (cell, columns));
                    let place = reader.places[index][cell];
                    reader.grid_cell(tree, tc, at, place, &exception).grid
                })
                .collect()
        })
        .collect();
    let columns = reader.grid.len();
    *slots = slots.saturating_add((grid_rows.len() as u64).saturating_mul(columns as u64 + 1));
    *slots <= max && Edges::resolve(&grid_rows, columns).unmeasured_join(grid_rows.len())
}

/// The children of `tbl` before each row, and after the last.
fn between_rows(tree: &XmlTree, tbl: NodeId) -> Vec<Vec<NodeId>> {
    let mut out = vec![Vec::new()];
    for child in tree.child_elements(tbl) {
        if tree.is(child, W, "tr") {
            out.push(Vec::new());
        } else if let Some(gap) = out.last_mut() {
            gap.push(child);
        }
    }
    out
}

impl Builder<'_> {
    pub(super) fn table(&mut self, tree: &XmlTree, tbl: NodeId) -> Table {
        let mut reader = TableReader::new(&mut self.fmt, tree, tbl);
        let between = between_rows(tree, tbl);
        let mut rows = Vec::new();
        let mut grid_rows = Vec::new();
        for (tr, before) in w_children(tree, tbl, "tr").zip(&between) {
            for &node in before {
                self.loose_bookmarks(tree, node);
            }
            if row_deleted(tree, tr) {
                self.loose_bookmarks(tree, tr);
                continue;
            }
            let (row, grid_row) = reader.row(self, tree, tr, rows.len());
            rows.push(row);
            grid_rows.push(grid_row);
        }
        for &node in between.last().into_iter().flatten() {
            self.loose_bookmarks(tree, node);
        }
        let style_indent = reader.format.style.indent;
        let any_style = self.fmt.styles.any_table;
        let style = &reader.format.style;
        let apart_margin = !style.on_default && style.margins[2].is_some();
        let grid = reader.grid;
        let edges = if self.charge_grid(rows.len(), grid.len()) {
            Edges::resolve(&grid_rows, grid.len())
        } else {
            Edges::default()
        };
        if edges.unmeasured_join(rows.len()) {
            self.warnings.push(LayoutWarning {
                code: DECORATION_APPROXIMATED,
                subject: "table border join",
                story: self.story,
                page: None,
            });
        }
        border_heights(&mut rows, &edges, grid.len());
        let tbl_pr = w_child(tree, tbl, "tblPr");
        let pr = |name: &str| tbl_pr.and_then(|p| w_child(tree, p, name));
        let align = match pr("jc").and_then(|jc| w_attr(tree, jc, "val")) {
            Some("center") => TableAlign::Center,
            Some("right" | "end") => TableAlign::Right,
            _ => TableAlign::Left,
        };
        let mut indent = tbl_pr
            .and_then(|tbl_pr| styles::indent(tree, tbl_pr))
            .or(style_indent)
            .unwrap_or(0.0);
        let first = rows.first().and_then(|row| row.cells.first());
        let shift = first.map_or(0.0, |cell| half_border(&edges, 0, cell.column));
        // Word before 2013 moves a left-aligned table not nested in another
        // left by half its left border and its first cell's left margin,
        // except a margin set by a table style apart from the default one,
        // or any in a package with no table style (`row-move/q1` to `q3`).
        if self.legacy && self.depth == 1 && align == TableAlign::Left {
            let written = margins(tree, pr("tblCellMar"))[2].is_some();
            let margin = first
                .filter(|_| any_style && (written || !apart_margin))
                .map_or(0.0, |cell| cell.margins[2]);
            indent -= margin + shift;
        }
        // Word was measured with a nested table in a cell with no side
        // margins and no cell to its right.
        let measured: Vec<bool> = rows
            .iter()
            .flat_map(|row| {
                let count = row.cells.len();
                row.cells.iter().enumerate().map(move |(index, cell)| {
                    index + 1 == count && cell.margins[2] == 0.0 && cell.margins[3] == 0.0
                })
            })
            .collect();
        border_insets(&mut rows, &grid_rows, &edges);
        share_margins(&mut rows);
        let cells = rows.iter_mut().flat_map(|row| &mut row.cells);
        for (cell, measured) in cells.zip(measured) {
            if measured {
                shrink_nested(cell);
            } else {
                fit_nested(cell, shift);
            }
        }
        let mut x = 0.0;
        let lines = std::iter::once(0.0)
            .chain(grid.iter().map(|width| {
                x += width;
                x
            }))
            .collect();
        let auto_width = pr("tblLayout").is_none_or(|l| w_attr(tree, l, "type") != Some("fixed"))
            && pr("tblW").is_none_or(|w| !matches!(w_attr(tree, w, "type"), Some("dxa" | "pct")));
        Table {
            story: self.story,
            rows,
            grid: lines,
            auto_width,
            indent,
            shift,
            align,
            edges,
        }
    }
}

/// Word adds the widest border above each row, and below the last, to its
/// height, at its drawn width; on a page the table continues from or to, the
/// one drawn there.
fn border_heights(rows: &mut [Row], edges: &Edges, columns: usize) {
    fn widest(columns: usize, edge: impl Fn(usize) -> Option<Border>) -> f64 {
        (0..columns)
            .filter_map(edge)
            .map(|border| border.thickness())
            .fold(0.0, f64::max)
    }
    let line = |line| widest(columns, |column| edges.horizontal(line, column));
    let count = rows.len();
    for (index, row) in rows.iter_mut().enumerate() {
        row.border_top = line(index);
        row.border_cut = widest(columns, |column| edges.cut(index, column, true));
        row.border_close = widest(columns, |column| edges.cut(index, column, false));
        if index + 1 == count {
            row.border_bottom = line(count);
        }
    }
}

pub(super) fn margins(tree: &XmlTree, mar: Option<NodeId>) -> [Option<f64>; 4] {
    let mut out = [None; 4];
    if let Some(mar) = mar {
        for (index, names) in [
            ["top", "top"],
            ["bottom", "bottom"],
            ["left", "start"],
            ["right", "end"],
        ]
        .iter()
        .enumerate()
        {
            let side = w_child(tree, mar, names[0]).or_else(|| w_child(tree, mar, names[1]));
            out[index] = side.and_then(|s| twips(tree, s, "w"));
        }
    }
    out
}

/// The rows of `tbl` the final text keeps.
fn rows(tree: &XmlTree, tbl: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    w_children(tree, tbl, "tr").filter(|&tr| !row_deleted(tree, tr))
}

fn cells(tree: &XmlTree, tr: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    w_children(tree, tr, "tc").filter(|&tc| !cell_deleted(tree, tc))
}

/// A tracked deletion of the row, or of every cell in it.
pub(crate) fn row_deleted(tree: &XmlTree, tr: NodeId) -> bool {
    marked(tree, tr, "trPr", "del")
        || (w_child(tree, tr, "tc").is_some() && cells(tree, tr).next().is_none())
}

pub(crate) fn cell_deleted(tree: &XmlTree, tc: NodeId) -> bool {
    marked(tree, tc, "tcPr", "cellDel")
}

fn marked(tree: &XmlTree, node: NodeId, properties: &str, mark: &str) -> bool {
    w_child(tree, node, properties).is_some_and(|p| w_child(tree, p, mark).is_some())
}

/// The grid columns deleted cells cover and no kept cell does.
fn deleted_columns(tree: &XmlTree, tbl: NodeId) -> Vec<bool> {
    let mut deleted = vec![false; MAX_GRID_COLUMNS];
    let mut kept = [false; MAX_GRID_COLUMNS];
    for tr in w_children(tree, tbl, "tr").filter(|&tr| !marked(tree, tr, "trPr", "del")) {
        let mut column = grid_before(tree, tr);
        for tc in w_children(tree, tr, "tc") {
            let end = (column + grid_span(tree, tc)).min(MAX_GRID_COLUMNS);
            let covered = if cell_deleted(tree, tc) {
                &mut deleted[..]
            } else {
                &mut kept[..]
            };
            covered[column.min(end)..end].fill(true);
            column = end;
        }
    }
    for (deleted, kept) in deleted.iter_mut().zip(kept) {
        *deleted &= !kept;
    }
    deleted
}

/// Where each kept row's kept cells sit. Cells after a deleted one move left
/// and keep their widths, so `grid` gains a line wherever one then ends, up
/// to Word's columns; past them a side takes the next line. A side past the
/// grid has no position, so its cell takes its own span, and the cells after
/// it follow by count.
fn places(tree: &XmlTree, tbl: NodeId, deleted: &[bool], grid: &mut Vec<f64>) -> Vec<Vec<Place>> {
    let lines: Vec<f64> = std::iter::once(0.0)
        .chain(grid.iter().scan(0.0, |x, width| {
            *x += width;
            Some(*x)
        }))
        .collect();
    let end = grid.len();
    let kept_before = |column: usize| {
        let reach = column.min(MAX_GRID_COLUMNS);
        column - deleted[..reach].iter().filter(|&&d| d).count()
    };
    // Each row's `gridBefore` line, then each cell's span and its sides as
    // (grid line, width moved left).
    let rows: Vec<_> = rows(tree, tbl)
        .map(|tr| {
            let mut column = grid_before(tree, tr);
            let before = kept_before(column);
            let mut moved = 0.0;
            let mut sides = Vec::new();
            for tc in w_children(tree, tr, "tc") {
                let span = grid_span(tree, tc);
                let left = kept_before(column);
                column += span;
                if cell_deleted(tree, tc) {
                    let right = kept_before(column);
                    moved += lines[right.min(end)] - lines[left.min(end)];
                } else {
                    sides.push((span, [left, left + span].map(|line| (line, moved))));
                }
            }
            (before, sides)
        })
        .collect();
    let mut split = lines.clone();
    let all = rows.iter().flat_map(|(_, sides)| sides);
    for &(line, moved) in all.flat_map(|(_, sides)| sides) {
        if moved > 0.0 && line <= end {
            let x = lines[line] - moved;
            let full = split.len() > MAX_GRID_COLUMNS;
            if !full && !split.iter().any(|&at| (at - x).abs() < SAME_LINE) {
                split.push(x);
            }
        }
    }
    let added = split.split_off(lines.len());
    if !added.is_empty() {
        split.extend(&added);
        split.sort_by(f64::total_cmp);
        *grid = split.windows(2).map(|pair| pair[1] - pair[0]).collect();
    }
    let index = |(line, moved): (usize, f64)| match lines.get(line) {
        Some(&at) if moved > 0.0 => split.partition_point(|&x| x < at - moved - SAME_LINE),
        Some(&at) => line + added.iter().filter(|&&x| x < at).count(),
        None => line + added.len(),
    };
    rows.into_iter()
        .map(|(before, sides)| {
            let mut next = index((before, 0.0));
            sides
                .into_iter()
                .map(|(span, [left, right])| {
                    let column = if left.0 <= end { index(left) } else { next };
                    let span = if right.0 <= end {
                        index(right).saturating_sub(column)
                    } else {
                        span
                    };
                    next = column + span;
                    Place { column, span }
                })
                .collect()
        })
        .collect()
}

fn grid_before(tree: &XmlTree, tr: NodeId) -> usize {
    w_child(tree, tr, "trPr")
        .and_then(|pr| w_child(tree, pr, "gridBefore"))
        .and_then(|g| w_attr(tree, g, "val"))
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(0, |before| before.min(MAX_GRID_COLUMNS - 1))
}

fn grid_span(tree: &XmlTree, tc: NodeId) -> usize {
    w_child(tree, tc, "tcPr")
        .and_then(|pr| w_child(tree, pr, "gridSpan"))
        .and_then(|s| w_attr(tree, s, "val"))
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(1, |span| span.clamp(1, MAX_GRID_COLUMNS))
}

/// The count of `tbl`'s leading rows marked `w:tblHeader`, which Word
/// repeats on each page and gives the first row's look.
pub(crate) fn header_rows(tree: &XmlTree, tbl: NodeId) -> usize {
    rows(tree, tbl)
        .take_while(|&tr| {
            w_child(tree, tr, "trPr")
                .and_then(|pr| w_child(tree, pr, "tblHeader"))
                .is_some_and(|h| super::on_off(tree, h))
        })
        .count()
}

fn half_border(edges: &Edges, row: usize, line: usize) -> f64 {
    edges
        .vertical(row, line)
        .map_or(0.0, |border| border.thickness() / 2.0)
}

/// Word for Mac 16.115 gives every cell of a row the widest top margin and
/// the widest bottom margin among them.
fn share_margins(rows: &mut [Row]) {
    for row in rows {
        for side in [0, 1] {
            let widest = row
                .cells
                .iter()
                .map(|c| c.margins[side])
                .fold(0.0, f64::max);
            for cell in &mut row.cells {
                cell.margins[side] = widest;
            }
        }
    }
}

/// A cell's text clears its half of a side border, which a margin narrower
/// than that does not: in Word for Mac 16.115 a 32 point cell with no
/// margins between 0.5 point borders breaks a 31.78 point word.
fn border_insets(rows: &mut [Row], grid_rows: &[Vec<GridCell>], edges: &Edges) {
    for (index, (row, grid_row)) in rows.iter_mut().zip(grid_rows).enumerate() {
        for (cell, at) in row.cells.iter_mut().zip(grid_row) {
            for (side, line) in [(2, at.column), (3, at.column + at.span)] {
                let half = half_border(edges, index, line);
                cell.margins[side] = cell.margins[side].max(half);
            }
        }
    }
}

/// Fits a nested table no wider than its cell where Word for Mac 16.115 was
/// measured to: it shrinks one of automatic width to the cell, and narrows
/// no other, nor any for the borders it pushes past the cell's edge.
fn shrink_nested(cell: &mut Cell) {
    // The cell has no margins but those its borders take.
    let room = cell.width;
    for block in &mut cell.blocks {
        if let Block::Table(nested) = block
            && nested.auto_width
            && nested.width() <= room
        {
            nested.shrink(nested.left(room) + nested.width() - room);
        }
    }
}

/// Fits a nested table no wider than its cell elsewhere, unmeasured, so that
/// it covers nothing beside the cell: an automatic width shrinks, and any
/// other's last column gives up what the borders push past the cell's edge.
fn fit_nested(cell: &mut Cell, shift: f64) {
    let (width, left) = (cell.width, shift + cell.margins[2]);
    let room = width - cell.margins[2] - cell.margins[3];
    for block in &mut cell.blocks {
        if let Block::Table(nested) = block
            && nested.width() <= width
        {
            let columns = nested.grid.len().saturating_sub(1);
            let border = 2.0 * half_border(&nested.edges, 0, columns);
            let right = nested.left(room) + nested.width() + border;
            if nested.auto_width {
                nested.shrink(right - room);
            } else {
                nested.narrow(left + right - width);
            }
        }
    }
}

impl Table {
    /// Takes `excess` from the columns in proportion to their widths.
    fn shrink(&mut self, excess: f64) {
        let width = self.width();
        if excess <= 0.0 || excess >= width {
            return;
        }
        let scale = (width - excess) / width;
        for line in &mut self.grid {
            *line *= scale;
        }
        let shift = self.shift;
        for cell in self.rows.iter_mut().flat_map(|row| &mut row.cells) {
            cell.width *= scale;
            fit_nested(cell, shift);
        }
    }

    /// Takes `excess` from the last column, if it is wider than that.
    fn narrow(&mut self, excess: f64) {
        let [.., before, right] = self.grid[..] else {
            return;
        };
        if excess <= 0.0 || excess >= right - before {
            return;
        }
        let last = self.grid.len() - 1;
        self.grid[last] -= excess;
        let (grid, shift) = (&self.grid, self.shift);
        for cell in self.rows.iter_mut().flat_map(|row| &mut row.cells) {
            let reaches = grid
                .get(cell.column)
                .is_some_and(|left| left + cell.width > grid[last] + excess / 2.0);
            if reaches {
                cell.width -= excess;
                fit_nested(cell, shift);
            }
        }
    }
}
