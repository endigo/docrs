use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::boxes::{self, DEVICE, Edge, Rect};
use crate::Result;
use crate::layout::flow::{Point, RowSlice};
use crate::layout::model::{Border, BorderStyle, Table, rank};
use crate::layout::strokes::{Stroke, drawn_side};

const SAME: f64 = 0.01;

fn device(value: f64) -> f64 {
    (value / DEVICE).round() * DEVICE
}

pub(super) fn fills(
    out: &mut Vec<u8>,
    origin: Point,
    (table, row): (&Table, usize),
    slice: &RowSlice,
    page_height: f64,
) -> Result<()> {
    let (top, bottom) = (device(origin.y), device(origin.y + slice.height));
    for (cell, left) in table.rows[row].cells.iter().zip(table.cell_lefts(row)) {
        let Some(fill) = cell.fill else {
            continue;
        };
        let rect = Rect {
            left: device(origin.x + drawn_side(table, row, left).1),
            top,
            right: device(origin.x + drawn_side(table, row, left + cell.width).0),
            bottom,
        };
        out.extend_from_slice(b"q ");
        boxes::colour(out, fill)?;
        out.extend_from_slice(b"rg ");
        boxes::rectangle(out, rect, page_height)?;
        out.extend_from_slice(b"f Q\n");
    }
    Ok(())
}

pub(super) fn borders(
    out: &mut Vec<u8>,
    strokes: Vec<Stroke>,
    page_height: f64,
    cap: Cap,
) -> Result<()> {
    let mut runs = runs(strokes);
    runs.sort_by_key(horizontal);
    let joins = Joins::of(&runs);
    for stroke in &runs {
        cap.check(out.len())?;
        let (at, from, to) = span(stroke);
        let edge = Edge {
            side: !horizontal(stroke),
            at: device(at),
            inward: if stroke.up { -1.0 } else { 1.0 },
            span: (device(from), device(to)),
        };
        let thick = boxes::drawn(stroke.border.width);
        let bands: Vec<(f64, f64)> = if boxes::dash(stroke.border.style).is_some() {
            vec![(0.0, thick)]
        } else {
            (0..boxes::solid_lines(stroke.border.style).len())
                .map(|line| line as f64 * 2.0 * thick)
                .map(|from| (from, from + thick))
                .collect()
        };
        if stroke.border.style != BorderStyle::Double {
            boxes::draw(out, &stroke.border, edge, &bands, page_height)?;
            continue;
        }
        for (side, band) in bands.into_iter().enumerate() {
            for span in joins.open(stroke, edge, side) {
                let piece = Edge { span, ..edge };
                boxes::draw(out, &stroke.border, piece, &[band], page_height)?;
            }
        }
    }
    cap.check(out.len())
}

#[derive(Debug, Clone, Copy)]
struct Double {
    across: (f64, f64),
    along: (f64, f64),
    width: f64,
}

impl Double {
    fn of(stroke: &Stroke) -> Double {
        let (at, from, to) = span(stroke);
        let (at, thick) = (device(at), boxes::drawn(stroke.border.width));
        let across = if stroke.up {
            (at - 3.0 * thick, at)
        } else {
            (at, at + 3.0 * thick)
        };
        Double {
            across,
            along: (device(from), device(to)),
            width: stroke.border.width,
        }
    }

    fn gap(self) -> (f64, f64) {
        let thick = boxes::drawn(self.width);
        (self.across.0 + thick, self.across.1 - thick)
    }
}

struct Joins([Vec<Double>; 2]);

impl Joins {
    fn of(runs: &[Stroke]) -> Joins {
        let doubles = |across: bool| {
            let mut out: Vec<Double> = runs
                .iter()
                .filter(|run| run.border.style == BorderStyle::Double && horizontal(run) == across)
                .map(Double::of)
                .collect();
            out.sort_by(|a, b| a.across.0.total_cmp(&b.across.0));
            out
        };
        Joins([doubles(true), doubles(false)])
    }

    fn open(&self, stroke: &Stroke, edge: Edge, side: usize) -> Vec<(f64, f64)> {
        let run = Double::of(stroke);
        let others = &self.0[usize::from(horizontal(stroke))];
        let low = (side == 0) != stroke.up;
        let slack = boxes::drawn(run.width) / 2.0;
        let first = others.partition_point(|o| o.across.1 < edge.span.0 - SAME);
        let mut pieces = Vec::new();
        let mut from = edge.span.0;
        for other in others[first..]
            .iter()
            .take_while(|o| o.across.0 <= edge.span.1 + SAME)
            .filter(|o| (o.width - run.width).abs() < SAME)
        {
            let leaves = if low {
                other.along.0 < run.across.0 - slack
            } else {
                other.along.1 > run.across.1 + slack
            };
            let gap = other.gap();
            if leaves
                && other.along.0 <= run.across.1 + slack
                && other.along.1 >= run.across.0 - slack
            {
                if gap.0 > from + SAME {
                    pieces.push((from, gap.0));
                }
                from = from.max(gap.1);
            }
        }
        if edge.span.1 > from + SAME {
            pieces.push((from, edge.span.1));
        }
        pieces
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Cap {
    pub(super) max: u64,
    pub(super) taken: u64,
}

impl Cap {
    pub(super) fn check(self, len: usize) -> Result<()> {
        let drawn = self.taken.saturating_add(len as u64);
        if drawn > self.max {
            return Err(crate::Error::limit(
                "max_pdf_content_bytes",
                self.max,
                drawn,
            ));
        }
        Ok(())
    }
}

fn horizontal(stroke: &Stroke) -> bool {
    (stroke.from.y - stroke.to.y).abs() <= SAME
}

#[cfg(test)]
thread_local!(static SPAN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn span(stroke: &Stroke) -> (f64, f64, f64) {
    #[cfg(test)]
    SPAN_READS.set(SPAN_READS.get() + 1);
    if horizontal(stroke) {
        (stroke.from.y, stroke.from.x, stroke.to.x)
    } else {
        (stroke.from.x, stroke.from.y, stroke.to.y)
    }
}

fn runs(mut strokes: Vec<Stroke>) -> Vec<Stroke> {
    let key = |s: &Stroke| (!horizontal(s), s.up, span(s).0);
    strokes.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        (a.0, a.1)
            .cmp(&(b.0, b.1))
            .then((a.2 + 0.0).total_cmp(&(b.2 + 0.0)))
    });
    let mut out = Vec::new();
    let mut start = 0;
    while start < strokes.len() {
        let first = key(&strokes[start]);
        let end = start
            + strokes[start..]
                .iter()
                .map(key)
                .take_while(|k| k.0 == first.0 && k.1 == first.1 && (k.2 - first.2).abs() <= SAME)
                .count();
        out.extend(line_runs(&strokes[start..end]));
        start = end;
    }
    out
}

fn line_runs(strokes: &[Stroke]) -> Vec<Stroke> {
    let (across, up) = (horizontal(&strokes[0]), strokes[0].up);
    let at = span(&strokes[0]).0;
    let mut cuts: Vec<f64> = strokes
        .iter()
        .flat_map(|s| {
            let (_, from, to) = span(s);
            [from, to]
        })
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() <= SAME);
    let mut waiting: Vec<(usize, &Stroke)> = strokes.iter().enumerate().collect();
    waiting.sort_by(|a, b| span(a.1).1.total_cmp(&span(b.1).1));
    let mut waiting = waiting.into_iter().peekable();
    let mut begun = BinaryHeap::new();
    let mut out: Vec<Stroke> = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        while let Some((at, stroke)) = waiting.next_if(|(_, s)| span(s).1 <= from + SAME) {
            begun.push(Ranked {
                border: stroke.border,
                at,
                end: span(stroke).2,
            });
        }
        while begun.peek().is_some_and(|top| top.end < to - SAME) {
            begun.pop();
        }
        let winner = begun.peek().map(|top| top.border);
        let Some(border) = winner else {
            continue;
        };
        match out.last_mut() {
            Some(last) if last.border == border && (span(last).2 - from).abs() <= SAME => {
                *last = Stroke::on(across, at, (span(last).1, to), border, up);
            }
            _ => out.push(Stroke::on(across, at, (from, to), border, up)),
        }
    }
    out
}

struct Ranked {
    border: Border,
    at: usize,
    end: f64,
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        rank(&self.border, &other.border).then(other.at.cmp(&self.at))
    }
}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ranked {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Ranked {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::model::{BorderStyle, Colour};

    fn border(width: f64) -> Border {
        Border {
            style: BorderStyle::Single,
            width,
            space: 0.0,
            colour: Colour::Auto,
            hairline: false,
        }
    }

    fn across(y: f64, from: f64, to: f64, width: f64) -> Stroke {
        Stroke::on(true, y, (from, to), border(width), false)
    }

    fn spans(strokes: &[Stroke]) -> Vec<(f64, f64, f64)> {
        strokes
            .iter()
            .map(|s| (span(s).1, span(s).2, s.border.width))
            .collect()
    }

    #[test]
    fn touching_strokes_join_and_a_row_s_bottom_meets_the_next_row_s_top_once() {
        let strokes = vec![
            across(100.0, 72.0, 172.0, 0.5),
            across(100.0, 172.0, 272.0, 0.5),
            across(100.0, 72.0, 272.0, 0.5),
            Stroke::on(false, 72.0, (80.0, 100.0), border(0.5), false),
            Stroke::on(false, 72.0, (100.0, 120.0), border(0.5), false),
        ];
        let runs = runs(strokes);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(spans(&runs[..1]), [(72.0, 272.0, 0.5)]);
        assert_eq!(
            (runs[1].from, runs[1].to),
            (Point { x: 72.0, y: 80.0 }, Point { x: 72.0, y: 120.0 })
        );
    }

    #[test]
    fn where_strokes_overlap_the_stronger_border_is_drawn() {
        let runs = runs(vec![
            across(200.0, 72.0, 272.0, 0.5),
            across(200.0, 172.0, 372.0, 1.5),
        ]);
        assert_eq!(spans(&runs), [(72.0, 172.0, 0.5), (172.0, 372.0, 1.5)]);
    }

    #[test]
    fn a_long_stroke_shows_again_where_a_stronger_one_over_it_ends() {
        let runs = runs(vec![
            across(10.0, 20.0, 30.0, 1.5),
            across(10.0, 0.0, 50.0, 0.5),
            across(10.0, 25.0, 40.0, 1.0),
        ]);
        assert_eq!(
            spans(&runs),
            [
                (0.0, 20.0, 0.5),
                (20.0, 30.0, 1.5),
                (30.0, 40.0, 1.0),
                (40.0, 50.0, 0.5),
            ]
        );
    }

    #[test]
    fn a_grid_line_of_very_many_strokes_joins_into_one_run() {
        const STROKES: u32 = 2_000;
        let row = |n: u32| f64::from(n) * 0.05;
        let strokes = (0..STROKES)
            .map(|n| Stroke::on(false, 72.0, (row(n), row(n + 1)), border(0.5), false))
            .collect();
        SPAN_READS.set(0);
        let runs = runs(strokes);
        let reads = SPAN_READS.get();
        assert!(reads < 100 * STROKES as usize, "{reads} strokes read");
        assert_eq!(spans(&runs), [(0.0, row(STROKES), 0.5)]);
    }

    #[test]
    fn a_line_at_minus_zero_is_the_line_at_zero() {
        let spaced = |y: f64, space: f64| {
            let spaced = Border {
                space,
                ..border(0.5)
            };
            Stroke::on(true, y, (0.0, 10.0), spaced, false)
        };
        let runs = runs(vec![spaced(0.0, 1.0), spaced(-0.0, 2.0)]);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0].border.space, 1.0, "the first listed wins a tie");
    }

    #[test]
    fn strokes_apart_stay_apart() {
        let runs = runs(vec![
            across(10.0, 0.0, 10.0, 0.5),
            across(10.0, 20.0, 30.0, 0.5),
        ]);
        assert_eq!(spans(&runs), [(0.0, 10.0, 0.5), (20.0, 30.0, 0.5)]);
    }

    #[test]
    fn a_tables_bottom_and_the_next_tables_top_on_one_line_are_both_drawn() {
        let bottom = Stroke::on(true, 10.0, (0.0, 30.0), border(0.5), true);
        let runs = runs(vec![across(10.0, 0.0, 30.0, 1.5), bottom]);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!(runs.iter().any(|run| run.up && run.border.width == 0.5));
    }
}
