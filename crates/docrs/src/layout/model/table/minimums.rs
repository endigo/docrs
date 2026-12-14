use super::{TableReader, rows};
use crate::layout::flow::{breaks_after, is_space};
use crate::layout::fonts::{FaceSource, FontKind};
use crate::layout::ignorable::glues;
use crate::layout::model::{Block, Builder, Cell, Piece, Table};
use crate::xml::{NodeId, XmlTree};

const WORD_SLACK: f64 = 1.0;

const ESTIMATE_FAMILIES: [&str; 5] = [
    "Arial",
    "Calibri",
    "Cambria",
    "Helvetica",
    "Times New Roman",
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ColumnMinimum {
    pub content: f64,
    pub margins: f64,
}

impl ColumnMinimum {
    fn total(self) -> f64 {
        self.content + self.margins
    }
}

impl Builder<'_> {
    pub(crate) fn column_minimums(&mut self, tree: &XmlTree, tbl: NodeId) -> Vec<ColumnMinimum> {
        let mut reader = TableReader::new(&mut self.fmt, tree, tbl);
        let columns = reader.grid.len();
        let mut cells = Vec::new();
        for (index, tr) in rows(tree, tbl).enumerate() {
            let (row, grid_row) = reader.row(self, tree, tr, index);
            for (cell, grid) in row.cells.iter().zip(&grid_row) {
                cells.push((grid.column, grid.span, self.cell_minimum(cell)));
            }
        }
        grid_minimums(columns, &cells)
    }

    fn nested_minimums(&mut self, table: &Table) -> Vec<ColumnMinimum> {
        let lines = &table.grid;
        let mut cells = Vec::new();
        for cell in table.rows.iter().flat_map(|row| &row.cells) {
            let start = lines.get(cell.column).copied().unwrap_or(0.0);
            let end = lines
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    let off = |line: f64| (line - start - cell.width).abs();
                    off(*a.1).total_cmp(&off(*b.1))
                })
                .map_or(cell.column + 1, |(index, _)| index);
            cells.push((
                cell.column,
                end.saturating_sub(cell.column).max(1),
                self.cell_minimum(cell),
            ));
        }
        grid_minimums(lines.len().saturating_sub(1), &cells)
    }

    fn cell_minimum(&mut self, cell: &Cell) -> ColumnMinimum {
        let margins = cell.margins[2] + cell.margins[3];
        let content = cell
            .blocks
            .iter()
            .map(|block| match block {
                Block::Para(para) => {
                    let indents = para.left.max(0.0) + para.right.max(0.0);
                    let word = self.longest_word(&para.pieces) + WORD_SLACK + indents;
                    para.pieces
                        .iter()
                        .filter_map(|piece| match piece {
                            Piece::Object { width, .. } => Some(*width + indents),
                            _ => None,
                        })
                        .fold(word, f64::max)
                }
                Block::Table(nested) => self
                    .nested_minimums(nested)
                    .into_iter()
                    .map(ColumnMinimum::total)
                    .sum(),
            })
            .fold(0.0, f64::max);
        ColumnMinimum { content, margins }
    }

    fn longest_word(&mut self, pieces: &[Piece]) -> f64 {
        let (mut longest, mut word) = (0.0_f64, 0.0);
        for (at, piece) in pieces.iter().enumerate() {
            match *piece {
                Piece::Char {
                    ch, width, look, ..
                } if !is_space(ch) => {
                    word += self.estimated(ch, width, look);
                    let glued =
                        matches!(pieces.get(at + 1), Some(Piece::Char { ch, .. }) if glues(*ch));
                    if breaks_after(ch) && !glued {
                        longest = longest.max(word);
                        word = 0.0;
                    }
                }
                Piece::NoteRef { width, .. } => word += width,
                Piece::SoftHyphen { width, .. } => {
                    longest = longest.max(word + width);
                    word = 0.0;
                }
                _ => {
                    longest = longest.max(word);
                    word = 0.0;
                }
            }
        }
        longest.max(word)
    }

    fn estimated(&mut self, ch: char, width: f64, look: u32) -> f64 {
        let Some(look) = self.looks.get(look as usize).copied() else {
            return width;
        };
        let Some(face) = self.faces.get(look.face(ch) as usize) else {
            return width;
        };
        if face.source != FaceSource::Substitute {
            return width;
        }
        let measured = face.face.advance(ch);
        if measured <= 0.0 {
            return width;
        }
        ESTIMATE_FAMILIES
            .iter()
            .map(|family| {
                let advance = self
                    .fonts
                    .face(family, look.bold, look.italic, FontKind::Sans)
                    .advance(ch);
                width * advance / measured
            })
            .fold(width, f64::max)
    }
}

fn grid_minimums(columns: usize, cells: &[(usize, usize, ColumnMinimum)]) -> Vec<ColumnMinimum> {
    let mut minimums = vec![ColumnMinimum::default(); columns];
    for &(column, _, least) in cells.iter().filter(|(_, span, _)| *span == 1) {
        if let Some(minimum) = minimums.get_mut(column)
            && least.total() > minimum.total()
        {
            *minimum = least;
        }
    }
    let own: Vec<bool> = minimums.iter().map(|m| m.total() > 0.0).collect();
    for &(column, span, least) in cells.iter().filter(|(_, span, _)| *span > 1) {
        let spanned = column.min(columns)..(column + span).min(columns);
        let open: Vec<usize> = spanned.clone().filter(|c| !own[*c]).collect();
        if open.is_empty() {
            continue;
        }
        let held: f64 = spanned
            .filter(|c| own[*c])
            .map(|c| minimums[c].total())
            .sum();
        let share = (least.total() - held).max(0.0) / open.len() as f64;
        let margins = least.margins / span as f64;
        let part = ColumnMinimum {
            content: (share - margins).max(0.0),
            margins: margins.min(share),
        };
        for c in open {
            if part.total() > minimums[c].total() {
                minimums[c] = part;
            }
        }
    }
    minimums
}
