mod boxes;
mod merge;
mod notes;
mod split;

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::ops::{Add, AddAssign, Range};

use boxes::Joins;
pub(crate) use boxes::ParaBox;
use merge::MergeRoom;
use merge::Merges;
pub(crate) use merge::{MergeKey, Placement};
use notes::Area;

use super::FEATURE_IGNORED;
use super::anchor::{self, Framed};
use super::beside::{self, Lanes};
use super::fields::{LayoutWarning, Values};
use super::furniture::{Across, Frame, Furniture, PageAt, Pages};
use super::model::{
    Align, Block, Leader, Ligature, LineSpacing, Metric, Model, NoteId, Para, Piece, Positional,
    Row, Section, TabKind, TabStop, Table, VAlign,
};
use crate::authoring::SectionStart;
use crate::wml::Compat;
use crate::xml::NodeId;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TabPlace {
    pub piece: u32,
    pub from: f64,
    pub to: f64,
    pub leader: Leader,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RulePlace {
    pub piece: u32,
    pub from: f64,
    pub to: f64,
    pub full: bool,
}

pub(crate) const SEPARATOR_LENGTH: f64 = 144.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LeaderRun {
    pub piece: u32,
    pub ch: char,
    pub look: u32,
    pub origins: Vec<f64>,
}

const MIN_LEADER_ADVANCE: f64 = 0.25;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub height: f64,
    pub fit: f64,
    pub page_break: bool,
    pub skip: f64,
    pub beside: bool,
    pub pieces: Range<u32>,
    pub baseline: f64,
    pub lead: f64,
    pub below: f64,
    pub start: f64,
    pub width: f64,
    pub slack: f64,
    pub right: f64,
    pub gaps: u32,
    pub tabs: Vec<TabPlace>,
    pub rules: Vec<RulePlace>,
    pub last: bool,
    pub justified: bool,
    pub label: Option<f64>,
    pub hyphen: bool,
}

impl Line {
    pub(super) fn page_fit(&self, para: &Para) -> f64 {
        match para.line {
            LineSpacing::Multiple(multiple) if multiple < 1.0 => self.fit.min(self.height),
            _ => self.fit,
        }
    }

    fn top(&self, y: f64, row_top: f64) -> f64 {
        if self.beside { row_top } else { y + self.skip }
    }

    pub(crate) fn ends(&self, para: &Para) -> bool {
        self.pieces.end as usize >= para.pieces.len()
    }

    pub(crate) fn drawn<'p>(&self, para: &'p Para) -> Cow<'p, [Piece]> {
        let pieces = para
            .pieces
            .get(self.pieces.start as usize..self.pieces.end as usize)
            .unwrap_or_default();
        match pieces.split_last() {
            Some((
                &Piece::SoftHyphen {
                    width,
                    metric,
                    look,
                },
                before,
            )) if self.hyphen => {
                let mut drawn = before.to_vec();
                drawn.push(Piece::Char {
                    ch: '-',
                    width,
                    metric,
                    look,
                    hangs: false,
                    ligature: Ligature::None,
                });
                Cow::Owned(drawn)
            }
            _ => Cow::Borrowed(pieces),
        }
    }

    pub(crate) fn origins(&self, para: &Para) -> (Vec<f64>, Vec<f64>) {
        let label = match (self.label, &para.label) {
            (Some(x), Some(label)) => advance(x, &label.pieces, |_, piece, x| x + width(piece)),
            _ => Vec::new(),
        };
        let first = self.pieces.start as usize;
        let pieces = para
            .pieces
            .get(first..self.pieces.end as usize)
            .unwrap_or_default();
        let after_tab = self
            .tabs
            .last()
            .map_or(0, |tab| tab.piece as usize + 1 - first);
        let gaps = gap_pieces(pieces, after_tab);
        let share = if self.justified && self.gaps > 0 {
            self.slack / f64::from(self.gaps)
        } else {
            0.0
        };
        let origins = advance(self.start, pieces, |at, piece, x| {
            let tab = self
                .tabs
                .iter()
                .find(|tab| tab.piece as usize == first + at);
            let rule = || {
                self.rules
                    .iter()
                    .find(|rule| rule.piece as usize == first + at)
            };
            match (piece, tab) {
                (Piece::Tab { .. }, Some(tab)) => tab.to,
                (Piece::Separator { .. }, _) => {
                    x + rule().filter(|r| !r.full).map_or(0.0, |r| r.to - r.from)
                }
                _ if gaps[at] => x + width(piece) + share,
                _ => x + width(piece),
            }
        });
        (origins, label)
    }

    pub(crate) fn leaders(&self, para: &Para, model: &Model, left: f64) -> Vec<LeaderRun> {
        self.tabs
            .iter()
            .filter_map(|tab| {
                let (ch, look, advance, cells) = leader_cells(tab, para, model, left)?;
                Some(LeaderRun {
                    piece: tab.piece,
                    ch,
                    look,
                    origins: cells.map(|cell| cell as f64 * advance).collect(),
                })
            })
            .collect()
    }

    pub(super) fn leader_count(&self, para: &Para, model: &Model, left: f64) -> u64 {
        self.tabs
            .iter()
            .filter_map(|tab| leader_cells(tab, para, model, left))
            .map(|(.., cells)| u64::try_from(cells.end.saturating_sub(cells.start)).unwrap_or(0))
            .sum()
    }
}

fn leader_cells(
    tab: &TabPlace,
    para: &Para,
    model: &Model,
    left: f64,
) -> Option<(char, u32, f64, Range<i64>)> {
    let ch = tab.leader.char()?;
    let Some(Piece::Tab { look, .. }) = para.pieces.get(tab.piece as usize) else {
        return None;
    };
    let appearance = model.looks.get(*look as usize)?;
    let face = &model.faces.get(appearance.face(ch) as usize)?.face;
    let advance = face.advance(ch) * appearance.size * appearance.scale;
    if advance < MIN_LEADER_ADVANCE {
        return None;
    }
    let first = ((left + tab.from) / advance - 1e-6).ceil();
    let end = ((left + tab.to) / advance + 1e-6).floor();
    Some((ch, *look, advance, first as i64..end as i64))
}

fn advance(
    start: f64,
    pieces: &[Piece],
    mut next: impl FnMut(usize, &Piece, f64) -> f64,
) -> Vec<f64> {
    let mut x = start;
    pieces
        .iter()
        .enumerate()
        .map(|(at, piece)| {
            let origin = x;
            x = next(at, piece, x);
            origin
        })
        .collect()
}

fn width(piece: &Piece) -> f64 {
    match piece {
        Piece::Char { width, .. } | Piece::Object { width, .. } | Piece::NoteRef { width, .. } => {
            *width
        }
        _ => 0.0,
    }
}

fn is_space(ch: char) -> bool {
    ch == ' ' || ch == '\u{3000}'
}

fn gap_pieces(pieces: &[Piece], from: usize) -> Vec<bool> {
    let word = |piece: &Piece| match piece {
        Piece::Char { ch, .. } => !is_space(*ch),
        Piece::Object { .. } | Piece::NoteRef { .. } => true,
        _ => false,
    };
    let first = pieces.iter().skip(from).position(word).map(|at| at + from);
    let last = pieces.iter().rposition(word);
    pieces
        .iter()
        .enumerate()
        .map(|(at, piece)| {
            matches!(piece, Piece::Char { ch, .. } if is_space(*ch))
                && first.is_some_and(|first| at > first)
                && last.is_some_and(|last| at < last)
        })
        .collect()
}

pub(super) const EPSILON: f64 = 0.01;
pub(super) const BOTTOM_EPSILON: f64 = 0.0001;
pub(super) const UNPROBED_BOTTOM_EPSILON: f64 = EPSILON;
const TEXT_EPSILON: f64 = 0.001;

const MIN_SKIP: f64 = 1.0;

const WIDEST_LINE: f64 = 1584.0;

const JUSTIFIED_SHRINK: f64 = 0.25;

const JUSTIFIED_STRETCH: f64 = 0.5;

fn breaks_after(ch: char) -> bool {
    matches!(ch, '-' | '\u{2010}' | '\u{2013}' | '\u{2014}')
}

fn metric(metrics: &[Metric], metric: u32) -> Metric {
    metrics.get(metric as usize).copied().unwrap_or(Metric {
        height: 12.0,
        ascent: 9.6,
    })
}

#[derive(Clone, Copy, Default)]
struct Extent {
    above: f64,
    below: f64,
    ascent: f64,
    single: f64,
    label: Option<f64>,
}

impl Extent {
    fn add(&mut self, metrics: &[Metric], metric: u32, extra: f64) {
        let (height, ascent) = metrics
            .get(metric as usize)
            .map_or((12.0, 9.6), |m| (m.height, m.ascent));
        self.above = self.above.max(ascent + extra * height);
        self.ascent = self.ascent.max(ascent);
        self.below = self.below.max(height - ascent);
        self.single = self.single.max(height);
    }

    fn add_label(&mut self, metrics: &[Metric], metric: u32) {
        self.label = Some(metrics.get(metric as usize).map_or(9.6, |m| m.ascent));
    }

    fn or_blank(self, blank: Extent) -> Extent {
        if self.single > 0.0 {
            self
        } else {
            Extent {
                label: self.label,
                ..blank
            }
        }
    }

    fn height(self, mark: f64, extra: f64) -> f64 {
        let label = self.label.map_or(0.0, |ascent| {
            let text = if self.single > 0.0 { self.single } else { mark };
            ascent + extra * text
        });
        self.above.max(label) + self.below
    }

    fn top_ascent(self) -> f64 {
        self.ascent.max(self.label.unwrap_or(0.0))
    }

    fn single_height(self) -> f64 {
        self.top_ascent() + self.below
    }
}

fn line_height(para: &Para, text: f64, tail: f64, object: f64) -> f64 {
    let natural = natural_height(text, tail, object);
    match para.line {
        LineSpacing::Exact(points) => points,
        LineSpacing::Multiple(_) => natural,
        LineSpacing::AtLeast(points) => natural.max(points),
    }
}

fn natural_height(text: f64, tail: f64, object: f64) -> f64 {
    let object = if object > 0.0 { object + tail } else { 0.0 };
    text.max(object)
}

fn baseline(para: &Para, height: f64, heights: &Heights, object: f64) -> f64 {
    let above = height - heights.below;
    match para.line {
        LineSpacing::Multiple(multiple) if multiple < 1.0 => (0.8 * height).max(object),
        LineSpacing::Multiple(_) => above.min(heights.ascent.max(object)),
        LineSpacing::Exact(points) => 0.8 * points,
        LineSpacing::AtLeast(_) => above,
    }
}

fn tab_stop(para: &Para, x: f64, first_line: bool, default_tab: f64) -> TabStop {
    let left = |pos| TabStop {
        pos,
        kind: TabKind::Left,
        leader: Leader::None,
    };
    let mut stops = para
        .tabs
        .iter()
        .filter(|stop| stop.kind != TabKind::Bar && stop.pos > x + EPSILON);
    if first_line && para.first < 0.0 && x + EPSILON < para.left {
        let custom = stops.find(|stop| stop.pos < para.left);
        return custom.copied().unwrap_or(left(para.left));
    }
    if let Some(stop) = stops.next() {
        return *stop;
    }
    let step = if default_tab > 1.0 { default_tab } else { 36.0 };
    left((((x + EPSILON) / step).floor() + 1.0) * step)
}

fn segment_width(pieces: &[Piece], decimal: bool) -> f64 {
    let mut width = 0.0;
    for piece in pieces {
        match piece {
            Piece::Char { ch: '.', .. } if decimal => break,
            Piece::Char { width: w, .. }
            | Piece::Object { width: w, .. }
            | Piece::NoteRef { width: w, .. } => width += w,
            Piece::Separator { full: false, .. } => width += SEPARATOR_LENGTH,
            Piece::SoftHyphen { .. } => {}
            _ => break,
        }
    }
    width
}

fn fitting_width(pieces: &[Piece], room: f64) -> Option<f64> {
    let mut width = 0.0;
    let mut fit = None;
    let mut in_word = false;
    for piece in pieces {
        match piece {
            Piece::Char { ch, width: w, .. } if is_space(*ch) => {
                if in_word && width <= room + TEXT_EPSILON {
                    fit = Some(width);
                }
                in_word = false;
                width += w;
            }
            Piece::Char { width: w, .. }
            | Piece::Object { width: w, .. }
            | Piece::NoteRef { width: w, .. } => {
                in_word = true;
                width += w;
            }
            Piece::SoftHyphen { .. } => {}
            _ => break,
        }
    }
    fit
}

#[derive(Clone, Copy)]
struct End {
    content: f64,
    hang: f64,
    gaps: u32,
    spaces: f64,
    tabs: usize,
    rules: usize,
    ink: bool,
    hyphen: bool,
}

impl End {
    fn text_end(self) -> f64 {
        self.content - self.hang
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ending {
    Wrap,
    LineBreak,
    PageBreak,
    Paragraph,
}

struct Heights {
    text: f64,
    single: f64,
    ascent: f64,
    below: f64,
}

struct Open {
    first_piece: usize,
    x: f64,
    text: Extent,
    spaces: f64,
    object: f64,
    blank: Extent,
    ink: bool,
    has_content: bool,
    last_break: Option<(usize, End)>,
    start: f64,
    content: f64,
    hang: f64,
    gaps: u32,
    pending: u32,
    pending_spaces: f64,
    words: bool,
    tabs: Vec<TabPlace>,
    rules: Vec<RulePlace>,
    limit: f64,
    skip: f64,
    beside: bool,
    shift: f64,
}

impl Open {
    fn new(first_piece: usize, x: f64, limit: f64) -> Open {
        Open {
            first_piece,
            x,
            text: Extent::default(),
            spaces: 0.0,
            object: 0.0,
            blank: Extent::default(),
            ink: false,
            has_content: false,
            last_break: None,
            start: x,
            content: x,
            hang: 0.0,
            gaps: 0,
            pending: 0,
            pending_spaces: 0.0,
            words: false,
            tabs: Vec::new(),
            rules: Vec::new(),
            limit,
            skip: 0.0,
            beside: false,
            shift: 0.0,
        }
    }

    fn end(&self) -> End {
        End {
            content: self.content,
            hang: self.hang,
            gaps: self.gaps,
            spaces: self.spaces - self.pending_spaces,
            tabs: self.tabs.len(),
            rules: self.rules.len(),
            ink: self.ink,
            hyphen: false,
        }
    }

    fn mark_break(&mut self, restart: usize) {
        self.last_break = Some((restart, self.end()));
    }

    fn space(&mut self, width: f64) {
        if self.words {
            self.spaces += width;
            self.pending += 1;
            self.pending_spaces += width;
        }
    }

    fn word(&mut self) {
        self.has_content = true;
        self.content = self.x;
        self.hang = 0.0;
        if self.words {
            self.gaps += self.pending;
        }
        self.pending = 0;
        self.pending_spaces = 0.0;
        self.words = true;
    }

    fn tab(&mut self, piece: usize, to: f64, leader: Leader) {
        self.tabs.push(TabPlace {
            piece: piece as u32,
            from: self.x,
            to,
            leader,
        });
        self.x = to;
        self.content = to;
        self.hang = 0.0;
        self.has_content = true;
        self.spaces = 0.0;
        self.gaps = 0;
        self.pending = 0;
        self.pending_spaces = 0.0;
        self.words = false;
        self.mark_break(piece + 1);
    }
}

struct Breaker<'a, 'l> {
    para: &'a Para,
    lanes: Option<&'l mut Lanes<'a>>,
    y: f64,
    row_top: f64,
    row_start: usize,
    row: Vec<(f64, f64)>,
    metrics: &'a [Metric],
    compat: Compat,
    default_tab: f64,
    extra: f64,
    mark_single: f64,
    mark: f64,
    mark_below: f64,
    width: f64,
    right_limit: f64,
    first_line: bool,
    out: Vec<Line>,
    line: Open,
}

impl Breaker<'_, '_> {
    fn heights(&self, paragraph_end: bool) -> Heights {
        let text = &self.line.text.or_blank(self.line.blank);
        let height = text.height(self.mark_single, self.extra);
        let below = if text.below > 0.0 {
            text.below
        } else {
            self.mark_below
        };
        if height > 0.0 && (self.line.has_content || !paragraph_end) {
            Heights {
                text: height,
                single: text.single_height(),
                ascent: text.top_ascent(),
                below,
            }
        } else if paragraph_end {
            Heights {
                text: height.max(self.mark),
                single: text.single_height().max(self.mark_single),
                ascent: text.top_ascent().max(self.mark_single - self.mark_below),
                below: text.below.max(self.mark_below),
            }
        } else {
            Heights {
                text: self.mark,
                single: self.mark_single,
                ascent: self.mark_single - self.mark_below,
                below: self.mark_below,
            }
        }
    }

    fn close(&mut self, ending: Ending, next_piece: usize, end: End) {
        let mut heights = self.heights(ending == Ending::Paragraph);
        let para = self.para;
        let first_line = self.first_line;
        let open = std::mem::replace(
            &mut self.line,
            Open::new(next_piece, para.left, self.right_limit),
        );
        let shift = open.shift;
        let alone = open.object > 0.0 && !end.ink && open.text.label.is_none();
        let descent = if alone { heights.below } else { 0.0 };
        let tail = heights.text - heights.ascent - descent;
        let height = line_height(para, heights.text, tail, open.object);
        let fit = line_height(para, heights.single, heights.below - descent, open.object);
        heights.below -= descent;
        let lead = match para.line {
            LineSpacing::AtLeast(_) => height - natural_height(heights.text, tail, open.object),
            _ => 0.0,
        };
        let slack = self.right_limit - end.text_end();
        let spread = match ending {
            Ending::Wrap => true,
            Ending::LineBreak => self.compat.spread_breaks,
            _ => false,
        };
        let hangs = end.hang > 0.0;
        let offset = match para.align {
            _ if hangs => 0.0,
            Align::Center => slack.max(0.0) / 2.0,
            Align::Right => slack.max(0.0),
            _ => 0.0,
        };
        let mut tabs = open.tabs;
        tabs.truncate(end.tabs);
        for tab in &mut tabs {
            tab.from += offset;
            tab.to += offset;
        }
        let mut rules = open.rules;
        rules.truncate(end.rules);
        for rule in &mut rules {
            rule.from += offset;
            rule.to += offset;
        }
        self.out.push(Line {
            height,
            fit,
            page_break: ending == Ending::PageBreak,
            skip: open.skip,
            beside: open.beside,
            pieces: open.first_piece as u32..next_piece as u32,
            baseline: baseline(para, height, &heights, open.object),
            below: heights.below,
            lead,
            start: open.start + offset,
            width: end.content - open.start,
            slack,
            right: self.right_limit,
            gaps: end.gaps,
            tabs,
            rules,
            last: ending != Ending::Wrap,
            justified: hangs
                || para.align.justified()
                    && (spread || slack < 0.0)
                    && open.limit <= self.right_limit + EPSILON,
            label: para
                .label
                .as_ref()
                .filter(|_| first_line)
                .map(|label| para.left + para.first - label.lead() + offset + shift),
            hyphen: end.hyphen,
        });
        self.y = self.y.max(self.row_top + height);
        self.first_line = false;
        self.open(next_piece, ending == Ending::Wrap);
    }

    fn settle_row(&mut self) {
        let start = self.row_start.min(self.out.len());
        let row = &mut self.out[start..];
        if row.len() < 2 {
            return;
        }
        let largest = |f: &dyn Fn(&Line) -> f64| row.iter().map(f).fold(0.0, f64::max);
        let baseline = largest(&|line| line.baseline);
        let height = baseline + largest(&|line| line.height - line.baseline);
        let fit = baseline + largest(&|line| line.fit - line.baseline);
        for line in row.iter_mut() {
            (line.baseline, line.height, line.fit) = (baseline, height, fit);
        }
        self.y = self.row_top + height;
    }

    fn narrowed(&self) -> bool {
        self.right_limit < self.width - self.para.right - EPSILON
    }

    fn open(&mut self, piece: usize, wrapped: bool) {
        let para = self.para;
        let indent = para.left + if self.first_line { para.first } else { 0.0 };
        let right = self.width - para.right;
        let label = para.label.as_ref().filter(|_| self.first_line);
        let widest = self
            .row
            .iter()
            .map(|&(a, b)| b - a)
            .fold(right - indent, f64::max);
        let word = first_word(
            para.pieces.get(piece..).unwrap_or_default(),
            widest + EPSILON,
        ) + label.map_or(0.0, |label| label.width + label.space);
        let beside = self
            .row
            .iter()
            .position(|&(a, b)| beside::holds(a, b, word))
            .filter(|_| wrapped);
        let (skip, (x, limit)) = match beside {
            Some(at) => {
                let stretch = self.row[at];
                self.row.drain(..=at);
                (0.0, stretch)
            }
            None => {
                self.settle_row();
                let (skip, stretch) = self.next_row(word, (indent, right));
                self.row_top = self.y + skip;
                self.row_start = self.out.len();
                (skip, stretch)
            }
        };
        let x = match label {
            Some(label) if x > indent + EPSILON => x + label.lead(),
            _ => x,
        };
        self.right_limit = limit;
        self.line = Open {
            skip,
            beside: beside.is_some(),
            shift: x - indent,
            ..Open::new(piece, x, limit)
        };
    }

    fn next_row(&mut self, word: f64, line: (f64, f64)) -> (f64, (f64, f64)) {
        self.row.clear();
        let first = self.out.is_empty();
        let height = match (self.out.last(), self.lanes.as_deref()) {
            (Some(line), _) => line.height,
            (None, Some(lanes)) => lanes.height,
            (None, None) => self.mark,
        };
        let mut offset = self.y;
        loop {
            let Some(lanes) = self.lanes.as_deref_mut() else {
                return (offset - self.y, line);
            };
            let Some(stretches) = lanes.room(offset, height) else {
                return (offset - self.y, line);
            };
            let row = beside::row(&stretches, line, word);
            if let Some((&stretch, rest)) = row.split_first() {
                self.row = rest.to_vec();
                return (offset - self.y, stretch);
            }
            match lanes.next_offset(offset, height, first) {
                Some(next) if height >= MIN_SKIP => offset = next,
                _ => {
                    lanes.unplaced = true;
                    return (0.0, line);
                }
            }
        }
    }

    fn fits(&self, width: f64) -> bool {
        let shrink = if self.para.align.justified() && self.compat.mode_15() {
            JUSTIFIED_SHRINK * self.line.spaces
        } else {
            0.0
        };
        self.line.x + width <= self.line.limit + TEXT_EPSILON + shrink
    }

    fn hangs(&self, index: usize, width: f64) -> bool {
        let para = self.para;
        if !matches!(para.pieces[index], Piece::Char { hangs: true, .. }) || !para.overflow_punct {
            return false;
        }
        let before_break = para.pieces.get(index + 1).is_none_or(|next| match next {
            Piece::Char { ch, .. } => is_space(*ch),
            Piece::Tab { .. } | Piece::LineBreak { .. } | Piece::PageBreak => true,
            _ => false,
        });
        before_break
            && (!self.compat.mode_15() || para.align.justified())
            && self.line.has_content
            && !self.fits(width)
            && self.fits(0.0)
    }

    fn earlier_break(&self) -> Option<(usize, End)> {
        let line = &self.line;
        let over = line.content - line.hang - line.limit;
        if !(self.para.align.justified() && self.compat.mode_15()) || over <= TEXT_EPSILON {
            return None;
        }
        let (at, before) = line.last_break.filter(|(at, _)| *at > line.first_piece)?;
        let shrink = over / (JUSTIFIED_SHRINK * line.spaces);
        let room = line.limit - before.text_end();
        let other = if room.abs() <= TEXT_EPSILON {
            0.0
        } else if before.spaces <= 0.0 {
            f64::INFINITY
        } else if room > 0.0 {
            room / (JUSTIFIED_STRETCH * before.spaces)
        } else {
            -room / (JUSTIFIED_SHRINK * before.spaces)
        };
        (shrink > other).then_some((at, before))
    }

    fn wrap_earlier(&mut self) -> Option<usize> {
        let (at, end) = self.earlier_break()?;
        self.close(Ending::Wrap, at, end);
        Some(at)
    }

    fn soft_hyphen(&mut self, index: usize, width: f64) {
        let line = &self.line;
        let after_text = index > line.first_piece && line.content == line.x;
        if after_text && self.fits(width) {
            let end = End {
                content: line.x + width,
                hang: 0.0,
                hyphen: true,
                ..line.end()
            };
            self.line.last_break = Some((index + 1, end));
        }
    }

    fn after_overflowing_object(&self, index: usize) -> bool {
        !self.compat.mode_15()
            && self.line.x > self.line.limit + EPSILON
            && index > self.line.first_piece
            && matches!(self.para.pieces[index - 1], Piece::Object { .. })
    }

    fn after_leading_spaces(&self, index: usize) -> bool {
        !self.compat.mode_15() && !self.line.has_content && index > self.line.first_piece
    }

    fn char(&mut self, index: usize, ch: char, width: f64, metric: u32) -> usize {
        let is_space = is_space(ch);
        if is_space && self.after_overflowing_object(index) {
            self.close(Ending::Wrap, index, self.line.end());
            return index;
        }
        let after_word = self.line.words && self.line.pending == 0;
        if is_space
            && after_word
            && let Some(at) = self.wrap_earlier()
        {
            return at;
        }
        let hangs = !is_space && self.hangs(index, width);
        let line = &self.line;
        if !is_space && !hangs && !self.fits(width) && line.has_content {
            let (restart, end) = match line.last_break {
                Some((at, end)) if at > line.first_piece => (at, end),
                _ if index > line.first_piece => (index, line.end()),
                _ => (
                    index + 1,
                    End {
                        content: line.x + width,
                        ink: true,
                        ..line.end()
                    },
                ),
            };
            self.close(Ending::Wrap, restart, end);
            return restart;
        }
        let line = &mut self.line;
        line.x += width;
        if is_space {
            line.blank.add(self.metrics, metric, self.extra);
            line.space(width);
            line.mark_break(index + 1);
        } else {
            line.text.add(self.metrics, metric, self.extra);
            line.ink = true;
            line.word();
            if hangs {
                line.hang = width;
            }
            if breaks_after(ch) {
                if let Some(at) = self.wrap_earlier() {
                    return at;
                }
                self.line.mark_break(index + 1);
            }
        }
        index + 1
    }

    fn object(&mut self, index: usize, width: f64, height: f64) {
        let wraps = self.line.has_content || self.after_leading_spaces(index);
        if self.line.x + width > self.line.limit + EPSILON && wraps {
            self.close(Ending::Wrap, index, self.line.end());
        }
        let line = &mut self.line;
        line.x += width;
        line.object = line.object.max(height);
        line.word();
        line.mark_break(index + 1);
    }

    fn separator(&mut self, index: usize, full: bool, metric: u32) {
        if !full
            && self.line.has_content
            && self.line.x + SEPARATOR_LENGTH > self.right_limit + EPSILON
        {
            self.close(Ending::Wrap, index, self.line.end());
        }
        let line = &mut self.line;
        let (from, to) = if full {
            (self.para.left, self.right_limit.max(self.para.left))
        } else {
            let room = (self.right_limit - line.x).max(0.0);
            (line.x, line.x + SEPARATOR_LENGTH.min(room))
        };
        line.text.add(self.metrics, metric, self.extra);
        line.ink = true;
        line.rules.push(RulePlace {
            piece: index as u32,
            from,
            to,
            full,
        });
        if !full {
            line.x = to;
        }
        line.word();
        line.mark_break(index + 1);
    }

    fn tab(&mut self, index: usize, metric: u32, positional: Option<Positional>) {
        if self.line.hang > 0.0 {
            self.close(Ending::Wrap, index, self.line.end());
            return self.tab(index, metric, positional);
        }
        let x = self.line.x;
        let stop = match positional {
            Some(positional) => positional.stop(self.para, self.width),
            None => tab_stop(self.para, x, self.first_line, self.default_tab),
        };
        let custom = positional.is_none() && self.para.tabs.contains(&stop);
        if custom && stop.pos > self.line.limit - EPSILON && !self.narrowed() {
            self.pass_limit(stop);
        }
        let kind = stop.kind;
        let passed = kind != TabKind::Right && stop.pos < x - EPSILON;
        if positional.is_some() && passed && index > self.line.first_piece {
            self.close(Ending::Wrap, index, self.line.end());
            return self.tab(index, metric, positional);
        }
        let pieces = &self.para.pieces[index + 1..];
        let mut segment = segment_width(pieces, false);
        let room = self.line.limit - x;
        if positional.is_some() && kind == TabKind::Right && segment > room + EPSILON {
            segment = fitting_width(pieces, room).unwrap_or(segment);
        }
        let target = match kind {
            TabKind::Right => stop.pos - segment,
            TabKind::Decimal => stop.pos - segment_width(pieces, true),
            TabKind::Center => stop.pos - segment / 2.0,
            _ => stop.pos,
        };
        let at_limit = self.compat.mode_15() && stop.pos > self.line.limit - EPSILON;
        let clamped = kind != TabKind::Left && (stop.pos > self.line.limit + EPSILON || at_limit);
        let target = if clamped {
            target.min(self.line.limit - segment)
        } else {
            target
        }
        .max(x);
        let target = if self.narrowed() {
            target.min(self.line.limit).max(x)
        } else {
            target
        };
        let past = target > self.line.limit + EPSILON && kind == TabKind::Left;
        let wraps = self.after_leading_spaces(index) || custom && index > self.line.first_piece;
        if past && wraps {
            self.close(Ending::Wrap, index, self.line.end());
            return self.tab(index, metric, positional);
        }
        let before = self.line.end();
        self.line.blank.add(self.metrics, metric, self.extra);
        if past && self.line.has_content {
            self.line.tabs.push(TabPlace {
                piece: index as u32,
                from: x,
                to: x,
                leader: Leader::None,
            });
            self.close(Ending::Wrap, index + 1, self.line.end());
        } else {
            self.line.tab(index, target, stop.leader);
            if positional.is_none() && index > self.line.first_piece {
                self.line.last_break = Some((index, before));
            }
        }
    }

    fn pass_limit(&mut self, stop: TabStop) {
        if !self.compat.mode_15() {
            self.line.limit = WIDEST_LINE.max(stop.pos);
        } else if stop.pos <= self.width + EPSILON {
            self.line.limit = self.width;
        }
    }

    fn manual_break(&mut self, index: usize, ending: Ending) {
        self.close(ending, index + 1, self.line.end());
    }
}

#[derive(Clone, Copy)]
pub(super) struct Typeset<'a> {
    pub(super) metrics: &'a [Metric],
    pub(super) compat: Compat,
    pub(super) default_tab: f64,
}

impl Model {
    pub(super) fn typeset(&self) -> Typeset<'_> {
        Typeset {
            metrics: &self.metrics,
            compat: self.compat,
            default_tab: self.default_tab,
        }
    }
}

fn lines_within(para: &Para, typeset: Typeset<'_>, width: f64, most: u64) -> Vec<Line> {
    lines_from(para, typeset, width, 0, None, most)
}

pub(super) fn lines_from<'a>(
    para: &'a Para,
    Typeset {
        metrics,
        compat,
        default_tab,
    }: Typeset<'a>,
    width: f64,
    from: usize,
    lanes: Option<&mut Lanes<'a>>,
    most: u64,
) -> Vec<Line> {
    let extra = match para.line {
        LineSpacing::Multiple(multiple) => multiple - 1.0,
        _ => 0.0,
    };
    let mark = metric(metrics, para.mark);
    let mut b = Breaker {
        para,
        lanes,
        y: 0.0,
        row_top: 0.0,
        row_start: 0,
        row: Vec::new(),
        metrics,
        compat,
        default_tab,
        extra,
        mark_single: mark.height,
        mark: mark.height * (1.0 + extra),
        mark_below: mark.height - mark.ascent,
        width,
        right_limit: width - para.right,
        first_line: from == 0,
        out: Vec::new(),
        line: Open::new(from, para.left, width - para.right),
    };
    b.open(from, false);
    if let Some(label) = para.label.as_ref().filter(|_| from == 0) {
        let line = &mut b.line;
        if let Some(metric) = label.metric {
            line.text.add_label(metrics, metric);
        }
        line.x += label.width - label.lead() + label.space;
        let empty_at_indent = label.width == 0.0 && (line.x - para.left).abs() <= EPSILON;
        if label.tab && !empty_at_indent {
            line.x = tab_stop(para, line.x, true, default_tab).pos;
        }
        line.has_content = true;
        line.start = line.x;
        line.content = line.x;
    }
    let pieces = &para.pieces;
    let mut index = from;
    while index < pieces.len() && b.out.len() as u64 <= most {
        index = match pieces[index] {
            Piece::Char {
                ch, width, metric, ..
            } => b.char(index, ch, width, metric),
            Piece::NoteRef { width, metric, .. } => b.char(index, '0', width, metric),
            Piece::Separator { full, metric, .. } => {
                b.separator(index, full, metric);
                index + 1
            }
            Piece::Object { width, height, .. } => b.wrap_earlier().unwrap_or_else(|| {
                b.object(index, width, height);
                index + 1
            }),
            Piece::Tab {
                metric, positional, ..
            } => b.wrap_earlier().unwrap_or_else(|| {
                b.tab(index, metric, positional);
                index + 1
            }),
            Piece::LineBreak { metric, .. } => b.wrap_earlier().unwrap_or_else(|| {
                b.line.text.add(metrics, metric, extra);
                b.manual_break(index, Ending::LineBreak);
                index + 1
            }),
            Piece::PageBreak => b.wrap_earlier().unwrap_or_else(|| {
                b.manual_break(index, Ending::PageBreak);
                index + 1
            }),
            Piece::SoftHyphen { width, .. } => {
                b.soft_hyphen(index, width);
                index + 1
            }
        };
        if index == pieces.len() {
            index = b.wrap_earlier().unwrap_or(index);
        }
    }
    if b.line.has_content || !matches!(pieces.last(), Some(Piece::PageBreak)) {
        b.close(Ending::Paragraph, pieces.len(), b.line.end());
    }
    b.settle_row();
    b.out
}

fn first_word(pieces: &[Piece], most: f64) -> f64 {
    let mut width = 0.0;
    for piece in pieces {
        if width > most {
            break;
        }
        match piece {
            Piece::Char { ch, .. } if is_space(*ch) && width == 0.0 => {}
            Piece::Char { ch, width: w, .. } if !is_space(*ch) => width += w,
            Piece::Object { width: w, .. } | Piece::NoteRef { width: w, .. } => width += w,
            Piece::SoftHyphen { .. } => {}
            _ => break,
        }
    }
    width
}

pub(super) fn story_layout<'m>(
    blocks: &'m [Block],
    model: &Model,
    width: f64,
    most: u64,
) -> CellLayout<'m> {
    cell_layout(blocks, model.typeset(), width, Column::Story, most)
}

impl Para {
    pub(crate) fn before_spacing(&self) -> f64 {
        if self.before_auto { 14.0 } else { self.before }
    }

    pub(crate) fn opening_spacing(&self) -> f64 {
        if self.before_auto { 0.0 } else { self.before }
    }

    pub(crate) fn after_spacing(&self) -> f64 {
        if self.after_auto { 14.0 } else { self.after }
    }

    fn joins_table_edge(&self) -> bool {
        self.contextual && self.in_normal
    }

    fn space_above_table(&self, table: &Table) -> f64 {
        let same = table
            .first_para()
            .is_some_and(|first| first.style == self.style);
        if self.contextual && same {
            0.0
        } else {
            self.after_spacing()
        }
    }
}

fn gap(previous: Option<&Para>, para: &Para, html_spacing: bool) -> f64 {
    let below_table = if para.joins_table_edge() {
        0.0
    } else {
        para.before_spacing()
    };
    previous.map_or(below_table, |previous| {
        let (after, before) = spacing(previous, para);
        let covered = covered(previous, para);
        if !html_spacing {
            after + before
        } else if covered > after {
            after + (before - covered).max(0.0)
        } else {
            after.max(before)
        }
    })
}

fn space_after_break(previous: Option<&Para>, para: &Para, html_spacing: bool) -> f64 {
    previous.map_or(para.before_spacing(), |previous| {
        let before = spacing(previous, para).1;
        if !html_spacing {
            before
        } else {
            (before - covered(previous, para)).max(0.0)
        }
    })
}

fn spacing(previous: &Para, para: &Para) -> (f64, f64) {
    let same = previous.style == para.style;
    let list = between_list_items(previous, para);
    let after = if (same && previous.contextual) || (list && previous.after_auto) {
        0.0
    } else {
        previous.after_spacing()
    };
    let before = if (same && para.contextual) || (list && para.before_auto) {
        0.0
    } else {
        para.before_spacing()
    };
    (after, before)
}

fn covered(previous: &Para, para: &Para) -> f64 {
    if between_list_items(previous, para) && previous.after_auto {
        0.0
    } else {
        previous.after_spacing()
    }
}

fn between_list_items(previous: &Para, para: &Para) -> bool {
    previous.label.is_some() && para.label.is_some()
}

struct CellLine {
    offset: f64,
    height: f64,
    cut: f64,
    widow_cut: Option<f64>,
    after: f64,
}

impl CellLine {
    fn shifted(&self, by: f64) -> CellLine {
        CellLine {
            offset: self.offset + by,
            height: self.height,
            cut: self.cut + by,
            widow_cut: self.widow_cut.map(|cut| cut + by),
            after: self.after,
        }
    }
}

#[derive(Clone, Copy)]
struct ParaOffset {
    node: Option<NodeId>,
    offset: f64,
    down: f64,
    row_end: bool,
}

impl ParaOffset {
    fn shifted(self, by: f64) -> ParaOffset {
        ParaOffset {
            offset: self.offset + by,
            ..self
        }
    }
}

pub(super) enum Item<'m> {
    Line(&'m Para, Line),
    Row(&'m Table, usize, RowSlice),
    Box(Box<ParaBox>),
}

pub(super) struct Drawn<'m> {
    pub offset: f64,
    pub down: f64,
    pub x: f64,
    pub item: Item<'m>,
}

impl Drawn<'_> {
    pub(super) fn at(&self, origin: Point) -> Point {
        Point {
            x: origin.x + self.x,
            y: origin.y + self.offset + self.down,
        }
    }

    fn baseline(&self) -> Option<f64> {
        let Item::Line(para, line) = &self.item else {
            return None;
        };
        let labelled = para.label.is_some() && line.pieces.start == 0;
        (line.width > 0.0 || labelled).then_some(self.offset + self.down + line.baseline)
    }
}

pub(super) struct CellLayout<'m> {
    lines: Vec<CellLine>,
    paras: Vec<ParaOffset>,
    pub drawn: Vec<Drawn<'m>>,
    pub content: f64,
    pub work: Work,
    pub overrun: bool,
}

#[derive(Clone, Copy)]
enum Column<'m> {
    Story,
    Cell {
        left: Option<&'m str>,
        below_row: bool,
        right: Option<&'m Para>,
        measuring: bool,
    },
}

const KEPT_LINE: u64 = 2;

fn cell_layout<'m>(
    blocks: &'m [Block],
    typeset: Typeset<'_>,
    width: f64,
    column: Column<'m>,
    most: u64,
) -> CellLayout<'m> {
    let cell = matches!(column, Column::Cell { .. });
    let mut out = CellLayout {
        lines: Vec::new(),
        paras: Vec::new(),
        drawn: Vec::new(),
        content: 0.0,
        work: Work::default(),
        overrun: false,
    };
    let mut y = 0.0;
    let mut previous: Option<&Para> = None;
    let mut open: Option<(ParaBox, bool)> = None;
    for (index, block) in blocks.iter().enumerate() {
        let Some(allowed) = out.work.lines_left(most) else {
            break;
        };
        match block {
            Block::Para(para) if cell && closes_nested_table(blocks, index) => {
                out.paras.push(ParaOffset {
                    node: para.node,
                    offset: y,
                    down: 0.0,
                    row_end: false,
                });
            }
            Block::Para(para) => {
                if let (Some(previous), Some(line)) = (previous, out.lines.last_mut()) {
                    line.after = spacing(previous, para).0;
                }
                let kept = previous.map_or(0.0, |previous| {
                    space_after_break(Some(previous), para, typeset.compat.html_spacing)
                });
                let space = match column {
                    Column::Cell {
                        left, below_row, ..
                    } if index == 0 => cell_top(left, below_row, para),
                    Column::Story if index == 0 => para.opening_spacing(),
                    _ => gap(previous, para, typeset.compat.html_spacing),
                };
                let after = previous.map_or(0.0, |previous| spacing(previous, para).0.min(space));
                push_box(&mut out.drawn, open.take(), (after, space), Some(para));
                y += space;
                let joins = Joins::of(blocks, index);
                let (lead, tail) = joins.extents(para);
                let box_top = y;
                y += lead;
                out.paras.push(ParaOffset {
                    node: para.node,
                    offset: y,
                    down: 0.0,
                    row_end: false,
                });
                let para_lines = lines_within(para, typeset, width, allowed / KEPT_LINE);
                let count = para_lines.len();
                let broken = Work::breaking(para.pieces.len(), count);
                out.work += Work {
                    lines: KEPT_LINE * broken.lines,
                    ..broken
                };
                out.lines.reserve(count);
                out.drawn.reserve(count);
                let mut above = y;
                let top = y;
                for (index, line) in para_lines.into_iter().enumerate() {
                    let height = line.height;
                    let widow = para.widow_control
                        && count >= 2
                        && (index == 1 || (index >= 2 && count - index == 1));
                    out.lines.push(CellLine {
                        offset: y,
                        height,
                        cut: if index == 0 { y - kept } else { y },
                        widow_cut: widow.then_some(if index <= 2 { top } else { above }),
                        after: 0.0,
                    });
                    above = y;
                    out.drawn.push(Drawn {
                        offset: y,
                        down: 0.0,
                        x: 0.0,
                        item: Item::Line(para, line),
                    });
                    y += height;
                }
                y += tail;
                open = ParaBox::new(para, (0.0, width), (box_top, y), joins, (true, true)).map(
                    |boxed| {
                        let boxed = if cell { boxed.in_cell() } else { boxed };
                        boxed.opened(previous.is_some().then_some(space - after), joins)
                    },
                );
                previous = Some(para);
            }
            Block::Table(table) => {
                if let Some(previous) = previous {
                    let after = previous.space_above_table(table);
                    if let Some(line) = out.lines.last_mut() {
                        line.after = after;
                    }
                    push_box(&mut out.drawn, open.take(), (after, after), None);
                    y += after;
                }
                let left = table.left(width);
                let mut merges = match column {
                    Column::Cell {
                        measuring: true, ..
                    } => Merges::measuring(),
                    _ => Merges::of(table, typeset, allowed),
                };
                out.work += merges.work;
                for (row_index, row) in table.rows.iter().enumerate() {
                    let Some(room) = out.work.lines_left(most) else {
                        break;
                    };
                    let layout = row_layout(table, row_index, typeset, &mut merges, room);
                    out.work += layout.work;
                    let drawn = layout.cells.iter().flat_map(|part| &part.layout.drawn);
                    out.work.lines +=
                        drawn.filter(|d| matches!(d.item, Item::Line(..))).count() as u64;
                    if out.work.lines_left(most).is_none() {
                        break;
                    }
                    out.overrun |= layout.overrun;
                    out.paras
                        .extend(layout.paras.iter().map(|para| para.shifted(y)));
                    out.paras.push(ParaOffset {
                        node: row.node,
                        offset: y,
                        down: 0.0,
                        row_end: true,
                    });
                    let lineless = layout.cells.iter().all(|p| p.layout.lines.is_empty());
                    if kept_whole(row) || lineless {
                        out.lines.push(CellLine {
                            offset: y,
                            height: layout.height,
                            cut: y,
                            widow_cut: None,
                            after: 0.0,
                        });
                    } else {
                        for (part, cell) in layout.cells.iter().zip(&row.cells) {
                            let top = y + part.top + part.shift;
                            let first = part.layout.lines.first().map_or(0.0, |l| l.offset);
                            out.lines
                                .extend(part.layout.lines.iter().map(|line| CellLine {
                                    cut: if line.offset <= first + EPSILON {
                                        y
                                    } else {
                                        line.cut + top
                                    },
                                    after: line.after + cell.margins[1],
                                    ..line.shifted(top)
                                }));
                        }
                    }
                    let mut slice = RowSlice::whole(&layout);
                    for merge in &mut slice.aligned {
                        merge.room = f64::NEG_INFINITY;
                    }
                    out.drawn.push(Drawn {
                        offset: y,
                        down: 0.0,
                        x: left,
                        item: Item::Row(table, row_index, slice),
                    });
                    for part in layout.cells {
                        out.drawn
                            .extend(part.layout.drawn.into_iter().map(|drawn| Drawn {
                                offset: drawn.offset + part.top + part.shift + y,
                                down: drawn.down,
                                x: drawn.x + part.x + left,
                                item: drawn.item,
                            }));
                    }
                    y += layout.height;
                }
                previous = None;
            }
        }
    }
    let after = match previous {
        Some(last) if !drops_after(column, last) => last.after_spacing(),
        _ => 0.0,
    };
    push_box(&mut out.drawn, open, (after, after), None);
    y += after;
    out.content = y;
    if !out
        .lines
        .is_sorted_by(|a, b| a.offset.total_cmp(&b.offset).is_le())
    {
        out.lines.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    }
    if !out
        .drawn
        .is_sorted_by(|a, b| a.offset.total_cmp(&b.offset).is_le())
    {
        out.drawn.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    }
    out
}

fn drawn_between(drawn: &[Drawn<'_>], (from, to): (f64, f64)) -> Range<usize> {
    let start = drawn.partition_point(|d| d.offset < from - EPSILON);
    let end = drawn.partition_point(|d| d.offset < to - EPSILON);
    start..end.max(start)
}

fn push_box(
    drawn: &mut Vec<Drawn<'_>>,
    open: Option<(ParaBox, bool)>,
    (after, gap): (f64, f64),
    next: Option<&Para>,
) {
    let Some(open) = open else {
        return;
    };
    let boxed = ParaBox::closed(open, (after, gap), next);
    let top = boxed.top;
    drawn.push(Drawn {
        offset: top,
        down: 0.0,
        x: 0.0,
        item: Item::Box(Box::new(boxed.moved(Point { x: 0.0, y: -top }))),
    });
}

fn closes_nested_table(blocks: &[Block], index: usize) -> bool {
    let empty = |para: &Para| para.pieces.is_empty() && para.label.is_none();
    index + 1 == blocks.len()
        && matches!(&blocks[index], Block::Para(para) if empty(para) && para.anchors.is_empty())
        && matches!(blocks[..index].last(), Some(Block::Table(_)))
}

fn drops_after(column: Column<'_>, last: &Para) -> bool {
    let Column::Cell { right, .. } = column else {
        return false;
    };
    let contextual = last.contextual && right.is_some_and(|right| right.style == last.style);
    let list = last.label.is_some();
    (last.after_auto && !list) || contextual || last.joins_table_edge()
}

fn cell_top(left: Option<&str>, below_row: bool, para: &Para) -> f64 {
    let contextual =
        para.contextual && left == Some(&*para.style) || below_row && para.joins_table_edge();
    if para.before_auto || contextual {
        0.0
    } else {
        para.before_spacing()
    }
}

struct CellPart<'m> {
    layout: CellLayout<'m>,
    top: f64,
    shift: f64,
    x: f64,
    merged: bool,
}

struct RowLayout<'m> {
    height: f64,
    overhang: f64,
    hang: f64,
    aligned: Vec<MergeRoom>,
    overrun: bool,
    paras: Vec<ParaOffset>,
    cells: Vec<CellPart<'m>>,
    work: Work,
}

impl RowLayout<'_> {
    fn lower(&mut self, by: f64) {
        self.height += by;
        for part in &mut self.cells {
            part.top += by;
        }
        for para in &mut self.paras {
            para.offset += by;
        }
    }
}

fn kept_whole(row: &Row) -> bool {
    row.cant_split || row.header || matches!(row.height, Some((_, true)))
}

fn splittable(row: &Row, layout: &RowLayout<'_>) -> bool {
    !kept_whole(row) && layout.height > 0.0
}

fn reaches_kept_rows(blocks: &[Block]) -> bool {
    for block in blocks {
        if let Block::Table(table) = block
            && table.held_with_next(0)
        {
            return true;
        }
        if !holds_next(block) {
            return false;
        }
    }
    false
}

fn holds_next(block: &Block) -> bool {
    match block {
        Block::Para(para) => para.keep_next,
        Block::Table(table) => table
            .rows
            .len()
            .checked_sub(1)
            .is_some_and(|last| table.held_with_next(last)),
    }
}

const HANGING_LINE: &str = "merged cell line beside a page break";

fn reach(table: &Table, row: usize, layout: &RowLayout<'_>, (y, hanging): (f64, f64)) -> f64 {
    match closing(table, row) {
        closing if closing > 0.0 => (layout.height + layout.hang).max(hanging - y) + closing,
        _ => layout.height + layout.overhang,
    }
}

fn closing(table: &Table, row: usize) -> f64 {
    if row + 1 < table.rows.len() {
        table.rows[row].border_close
    } else {
        0.0
    }
}

fn row_bottom_margin(row: &Row) -> f64 {
    row.cells.first().map_or(0.0, |cell| cell.margins[1])
}

fn row_layout<'m>(
    table: &'m Table,
    index: usize,
    typeset: Typeset<'_>,
    merges: &mut Merges<'m>,
    most: u64,
) -> RowLayout<'m> {
    let lefts = table.cell_lefts(index);
    let row = &table.rows[index];
    let mut height = 0.0f64;
    let mut cells = Vec::new();
    let mut work = Work::steps(1);
    let mut left = table.above.as_deref().filter(|_| index == 0);
    let mut merged = Vec::new();
    let mut others: Option<f64> = None;
    let least = match row.height {
        Some((value, false)) => value,
        _ => 0.0,
    };
    for (index_in_row, (cell, x)) in row.cells.iter().zip(lefts).enumerate() {
        let Some(room) = work.lines_left(most) else {
            break;
        };
        let width = (cell.width - cell.margins[2] - cell.margins[3]).max(1.0);
        let next = row.cells.get(index_in_row + 1);
        let column = Column::Cell {
            left,
            below_row: index > 0 && index_in_row == 0,
            right: match next.and_then(|next| next.blocks.first()) {
                Some(Block::Para(para)) => Some(para),
                _ => None,
            },
            measuring: merges.measuring,
        };
        let mut layout = cell_layout(&cell.blocks, typeset, width, column, room);
        let edges = (-cell.margins[2], cell.width - cell.margins[2]);
        for drawn in &mut layout.drawn {
            if let Item::Box(boxed) = &mut drawn.item {
                boxed.clip = Some(edges);
            }
        }
        left = match cell.blocks.last() {
            Some(Block::Para(para)) => Some(&*para.style),
            _ => None,
        };
        work += layout.work;
        let (layout, first) = merges.start(table, index, cell, layout);
        let margins = cell.margins[0] + cell.margins[1];
        match first {
            Some(first) => merged.push((first, margins)),
            None => {
                others = Some(others.unwrap_or(0.0).max(layout.content));
                height = height.max(layout.content.max(least) + margins);
            }
        }
        cells.push(CellPart {
            layout,
            top: row.border_top + cell.margins[0],
            shift: 0.0,
            x: x + table.shift + cell.margins[2],
            merged: false,
        });
    }
    for (first, margins) in merged {
        height = height.max(first.holds(others).max(least) + margins);
    }
    height = height.max(merges.needed(table, index)).max(least);
    let exact = matches!(row.height, Some((_, true)));
    let below = row_bottom_margin(row);
    if let Some((value, true)) = row.height {
        height = value + below;
    }
    let outer = height + row.border_top + row.border_bottom;
    let shared = merges.share(table, index, outer, &mut cells);
    let (overhang, aligned) = (shared.overhang, shared.aligned);
    let mut overrun = exact && shared.below;
    let mut paras = Vec::new();
    for (part, cell) in cells.iter_mut().zip(&row.cells) {
        if cell.vmerge == 0 {
            let room = height - part.layout.content - cell.margins[0] - cell.margins[1];
            part.shift = cell.valign.share() * room.max(0.0);
        }
        paras.extend(
            part.layout
                .paras
                .iter()
                .map(|para| para.shifted(part.top + part.shift)),
        );
        overrun |= part.layout.overrun
            || exact
                && !part.merged
                && part
                    .layout
                    .drawn
                    .iter()
                    .filter_map(Drawn::baseline)
                    .any(|baseline| part.top + part.shift + baseline > outer - below + EPSILON);
    }
    RowLayout {
        height: outer,
        overhang: if exact { 0.0 } else { overhang },
        hang: overhang,
        aligned,
        overrun,
        paras,
        cells,
        work,
    }
}

/// Where each paragraph landed.
#[derive(Debug, Clone)]
pub struct Placed {
    pub node: Option<NodeId>,
    /// Physical page, from 1.
    pub page: u32,
    /// Top of the first line, points from the page top.
    pub y: f64,
    /// A table row's end mark rather than a paragraph.
    pub row_end: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub(super) fn moved_down(self, by: f64) -> Point {
        Point {
            y: self.y + by,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PageCause {
    #[default]
    Overflow,
    Manual,
    PageBreakBefore,
    KeepLines,
    Section,
}

impl PageCause {
    pub(crate) fn name(self) -> &'static str {
        match self {
            PageCause::Overflow => "overflow",
            PageCause::Manual => "manual",
            PageCause::PageBreakBefore => "page_break_before",
            PageCause::KeepLines => "keep_lines",
            PageCause::Section => "section",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PageStart {
    pub number: u32,
    pub cause: Option<PageCause>,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "PDF pictures read it")
    )]
    pub odd: bool,
    pub section: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TopEdge {
    Row,
    Table,
    Header,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowSlice {
    pub height: f64,
    pub first: bool,
    pub last: bool,
    pub repeat: bool,
    pub top: TopEdge,
    pub ends_page: bool,
    pub cells: Vec<Range<f64>>,
    pub aligned: Vec<MergeRoom>,
}

impl RowSlice {
    fn cut_at(self, max: f64) -> RowSlice {
        RowSlice {
            height: self.height.min(max),
            ..self
        }
    }

    fn whole(layout: &RowLayout<'_>) -> RowSlice {
        RowSlice {
            height: layout.height,
            first: true,
            last: true,
            repeat: false,
            top: TopEdge::Row,
            ends_page: false,
            cells: layout
                .cells
                .iter()
                .map(|part| 0.0..part.layout.content)
                .collect(),
            aligned: layout.aligned.clone(),
        }
    }

    fn part(&self, row: &Row, from: f64, to: f64) -> RowSlice {
        let cells = self
            .cells
            .iter()
            .zip(&row.cells)
            .map(|(whole, cell)| {
                let top = row.border_top + cell.margins[0];
                let clamp = |at: f64| (at - top).clamp(whole.start, whole.end);
                clamp(from)..clamp(to)
            })
            .collect();
        RowSlice {
            height: to - from,
            first: from <= EPSILON,
            last: to >= self.height - EPSILON,
            repeat: self.repeat,
            top: if from <= EPSILON {
                self.top
            } else {
                TopEdge::Table
            },
            ends_page: self.ends_page || to < self.height - EPSILON,
            cells,
            aligned: self.aligned.clone(),
        }
    }
}

pub(crate) trait Sink {
    fn page(&mut self, _page: &PageStart) -> Result<()> {
        Ok(())
    }

    fn line(&mut self, _at: Point, _para: &Para, _line: &Line) -> Result<()> {
        Ok(())
    }

    fn row(
        &mut self,
        _origin: Point,
        _table: &Table,
        _row: usize,
        _slice: &RowSlice,
    ) -> Result<()> {
        Ok(())
    }

    fn lines_moved(&mut self, _by: f64) -> Result<()> {
        Ok(())
    }

    fn margin_from(&mut self, _top: f64) -> Result<()> {
        Ok(())
    }

    fn placed(&mut self, _placed: Placed) -> Result<()> {
        Ok(())
    }

    fn note(&mut self, _note: NoteId, _mark: &str) -> Result<()> {
        Ok(())
    }

    fn note_unplaced(&mut self, _note: NoteId) -> Result<()> {
        Ok(())
    }

    fn para_box(&mut self, _boxed: &ParaBox) -> Result<()> {
        Ok(())
    }

    fn text_box(&mut self, _framed: &Framed) -> Result<()> {
        Ok(())
    }

    fn text_box_end(&mut self) -> Result<()> {
        Ok(())
    }

    fn frame(&mut self, _frame: &Frame<'_>) -> Result<()> {
        Ok(())
    }
}

impl Sink for Vec<Placed> {
    fn placed(&mut self, placed: Placed) -> Result<()> {
        self.push(placed);
        Ok(())
    }
}

pub(super) const MAX_LAYOUT_WORK: u64 = 200_000_000;

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    pub(crate) static TEST_LAYOUT_WORK: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Work {
    pub steps: u64,
    pub lines: u64,
}

impl Work {
    pub(super) const fn steps(steps: u64) -> Work {
        Work { steps, lines: 0 }
    }

    fn lines_left(self, most: u64) -> Option<u64> {
        most.checked_sub(self.lines)
    }

    fn breaking(pieces: usize, lines: usize) -> Work {
        Work {
            steps: (pieces + lines) as u64,
            lines: lines as u64,
        }
    }
}

impl From<u64> for Work {
    fn from(steps: u64) -> Work {
        Work::steps(steps)
    }
}

impl Add for Work {
    type Output = Work;

    fn add(self, other: Work) -> Work {
        Work {
            steps: self.steps.saturating_add(other.steps),
            lines: self.lines.saturating_add(other.lines),
        }
    }
}

impl AddAssign for Work {
    fn add_assign(&mut self, other: Work) {
        *self = *self + other;
    }
}

pub(super) fn within(work: Work, budget: Work) -> Result<()> {
    if work.steps > budget.steps {
        return Err(Error::work_bound(
            "max_layout_work",
            budget.steps,
            work.steps,
        ));
    }
    if work.lines > budget.lines {
        return Err(Error::layout_lines(budget.lines, work.lines));
    }
    Ok(())
}

pub(super) fn layout_work() -> u64 {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(budget) = TEST_LAYOUT_WORK.get() {
        return budget;
    }
    MAX_LAYOUT_WORK
}

type Headers<'a, 'm> = (&'a [RowLayout<'m>], f64);

fn same_paper(a: &Section, b: &Section) -> bool {
    (a.page.width, a.page.height) == (b.page.width, b.page.height)
}

struct Held<'m> {
    share: f64,
    items: Vec<HeldItem<'m>>,
    end: Option<f64>,
}

enum HeldItem<'m> {
    Line(Point, &'m Para, Line),
    Row(Point, &'m Table, usize, RowSlice),
    Placed(Placed),
    Box(ParaBox),
}

struct Flow<'m, 's, S: Sink> {
    model: &'m Model,
    sink: &'s mut S,
    furniture: Furniture<'m>,
    section: usize,
    section_first_page: u32,
    page: u32,
    odd: bool,
    y: f64,
    top: f64,
    bottom: f64,
    cause: PageCause,
    contour: Option<Across>,
    at_top: bool,
    at_start: bool,
    at_section_start: bool,
    section_end: Option<&'m Para>,
    held: Option<Held<'m>>,
    previous: Option<&'m Para>,
    last: Option<(u32, f64)>,
    open_box: Option<(ParaBox, bool)>,
    work: Work,
    budget: Work,
    notes: notes::Notes<'m>,
    shift: f64,
    merges: HashMap<MergeKey, Placement>,
    repeating: bool,
    hanging: f64,
}

impl<'m, S: Sink> Flow<'m, '_, S> {
    fn charge(&mut self, work: impl Into<Work>) -> Result<()> {
        self.work += work.into();
        within(self.work, self.budget)
    }

    fn lines_left(&self) -> u64 {
        self.work.lines_left(self.budget.lines).unwrap_or(0)
    }

    fn lines(&mut self, para: &Para) -> Result<Vec<Line>> {
        let lines = lines_within(
            para,
            self.model.typeset(),
            self.column_width(),
            self.lines_left(),
        );
        self.charge(Work::breaking(para.pieces.len(), lines.len()))?;
        Ok(lines)
    }

    fn row_layout(
        &mut self,
        table: &'m Table,
        row: usize,
        merges: &mut Merges<'m>,
    ) -> Result<RowLayout<'m>> {
        let layout = row_layout(table, row, self.model.typeset(), merges, self.lines_left());
        self.charge(layout.work)?;
        Ok(layout)
    }

    fn doubt_table(&mut self, table: &Table, subject: &'static str) {
        self.furniture.warn(LayoutWarning {
            code: FEATURE_IGNORED,
            subject,
            story: table.story,
            page: Some(self.page),
        });
    }

    fn hang_alone_breaks(&mut self, refs: &[NoteId], needed: f64, own: f64) -> Result<bool> {
        Ok(needed > own + EPSILON && self.row_admits(refs, self.y + own)?.0)
    }

    fn section(&self) -> usize {
        self.section.min(self.model.sections.len() - 1)
    }

    fn open_page(&mut self, blank: bool) -> Result<()> {
        let first = self.page == self.section_first_page;
        let shown = self
            .furniture
            .next_number(first, &self.model.sections[self.section()]);
        self.odd = shown.rem_euclid(2) == 1;
        let cause = std::mem::take(&mut self.cause);
        self.sink.page(&PageStart {
            number: self.page,
            cause: (self.page > 1).then_some(cause),
            odd: self.odd,
            section: self.section(),
        })?;
        let at = PageAt {
            page: self.page,
            section: self.section(),
            first,
            odd: self.odd,
            blank,
        };
        let share = match self.model.sections[at.section].valign {
            VAlign::Top => None,
            VAlign::Center => Some(0.5),
            VAlign::Bottom => Some(1.0),
        };
        self.held = share.map(|share| Held {
            share,
            items: Vec::new(),
            end: None,
        });
        let Flow {
            furniture,
            sink,
            work,
            budget,
            ..
        } = self;
        let body = furniture.page(at, *sink, &mut |cost| {
            *work += cost;
            within(*work, *budget)?;
            Ok(work.lines_left(budget.lines).unwrap_or(0))
        })?;
        self.top = body.top;
        self.bottom = body.bottom;
        self.contour = body.contour;
        self.y = body.top;
        Ok(())
    }

    fn ends_past_bottom(&self, y: f64) -> bool {
        y > self.bottom + BOTTOM_EPSILON
    }

    fn past_contour(&mut self, y: f64, height: f64) -> Result<f64> {
        let Some(contour) = self.contour else {
            return Ok(y);
        };
        let above = y - self.top;
        let step = above + height;
        let start = anchor::step_past(self.top, step, |start| {
            Ok(start < contour.bottom.min(self.bottom) - EPSILON
                && start + step > contour.top + EPSILON)
        })?;
        let moved = start > self.top + EPSILON;
        if moved && start + step > self.bottom + EPSILON {
            self.furniture.warn_wrap(contour.story, self.page);
        }
        Ok(start.min(self.bottom) + above)
    }

    fn new_page(&mut self) -> Result<()> {
        self.break_page(false)
    }

    fn break_page(&mut self, blank: bool) -> Result<()> {
        let mut blank = blank;
        loop {
            self.close_page()?;
            self.turn_page(blank)?;
            self.hanging = 0.0;
            blank = false;
            if !self.open_notes()? {
                return Ok(());
            }
        }
    }

    fn close_page(&mut self) -> Result<()> {
        self.close_box(0.0, 0.0, None)?;
        self.release_held()?;
        self.shift = 0.0;
        self.finish_notes()
    }

    fn turn_page(&mut self, blank: bool) -> Result<()> {
        self.page += 1;
        self.at_top = true;
        self.previous = None;
        self.open_page(blank)?;
        self.continue_endnotes()
    }

    fn release_held(&mut self) -> Result<()> {
        let Some(held) = self.held.take() else {
            return Ok(());
        };
        let end = held.end.unwrap_or(self.y);
        let shift = (self.bottom - end).max(0.0) * held.share;
        let down = |at: Point| at.moved_down(shift);
        for item in held.items {
            match item {
                HeldItem::Line(at, para, line) => self.sink.line(down(at), para, &line)?,
                HeldItem::Row(at, table, row, slice) => {
                    self.sink.row(down(at), table, row, &slice)?
                }
                HeldItem::Placed(placed) => self.sink.placed(Placed {
                    y: placed.y + shift,
                    ..placed
                })?,
                HeldItem::Box(boxed) => self
                    .sink
                    .para_box(&boxed.moved(Point { x: 0.0, y: shift }))?,
            }
        }
        Ok(())
    }

    fn close_box(&mut self, after: f64, gap: f64, next: Option<&Para>) -> Result<()> {
        let Some(open) = self.open_box.take() else {
            return Ok(());
        };
        let mut boxed = ParaBox::closed(open, (after, gap), next);
        if !self.notes.area.is_empty() {
            boxed.end_by(self.bottom);
        }
        self.para_box(boxed)
    }

    fn emit_box(&mut self, boxed: &ParaBox, at: Point, (from, to): (f64, f64)) -> Result<()> {
        match boxed.moved(at).within(from, to) {
            Some(boxed) => self.para_box(boxed),
            None => Ok(()),
        }
    }

    fn para_box(&mut self, boxed: ParaBox) -> Result<()> {
        let boxed = boxed.moved(Point {
            x: 0.0,
            y: self.shift,
        });
        if self.hold(|| HeldItem::Box(boxed)) {
            return Ok(());
        }
        self.sink.para_box(&boxed)
    }

    fn body_height(&self) -> f64 {
        self.bottom - self.top
    }

    fn emit(&mut self, placed: Placed) -> Result<()> {
        self.last = Some((placed.page, placed.y));
        if self.notes.in_endnotes {
            self.check_endnote_opening();
            return Ok(());
        }
        if self.hold(|| HeldItem::Placed(placed.clone())) {
            return Ok(());
        }
        self.sink.placed(placed)
    }

    fn hold(&mut self, item: impl FnOnce() -> HeldItem<'m>) -> bool {
        let Some(held) = &mut self.held else {
            return false;
        };
        held.items.push(item());
        true
    }

    fn place(&mut self, para: ParaOffset) -> Result<()> {
        self.emit(Placed {
            node: para.node,
            page: self.page,
            y: self.y + para.offset + para.down,
            row_end: para.row_end,
        })
    }

    fn column_width(&self) -> f64 {
        self.model.sections[self.section()].page.column
    }

    fn column_left(&self) -> f64 {
        self.model.sections[self.section()].page.on(self.odd).left
    }

    fn table_left(&self, table: &Table) -> f64 {
        self.column_left() + table.left(self.column_width())
    }

    fn line(&mut self, at: Point, para: &'m Para, line: &Line) -> Result<()> {
        self.charge(1 + line.leader_count(para, self.model, at.x))?;
        let at = at.moved_down(self.shift);
        if self.hold(|| HeldItem::Line(at, para, line.clone())) {
            return Ok(());
        }
        self.sink.line(at, para, line)
    }

    fn row(&mut self, origin: Point, table: &'m Table, row: usize, slice: &RowSlice) -> Result<()> {
        self.charge(1 + slice.cells.len() as u64)?;
        if let Some(contour) = self.contour.filter(|c| origin.y < c.bottom - EPSILON) {
            self.furniture.warn_wrap(contour.story, self.page);
        }
        self.watch_merges(table, slice);
        let origin = origin.moved_down(self.shift);
        if self.hold(|| HeldItem::Row(origin, table, row, slice.clone())) {
            return Ok(());
        }
        self.sink.row(origin, table, row, slice)
    }

    fn watch_merges(&mut self, table: &Table, slice: &RowSlice) {
        if self.repeating {
            return;
        }
        for merge in &slice.aligned {
            let key = (std::ptr::from_ref(table), merge.at);
            let page = self.page;
            let placement = self.merges.entry(key).or_insert(Placement::on(page));
            placement.row(page, merge.room, slice.last);
        }
    }

    fn draw_row(
        &mut self,
        (table, row): (&'m Table, usize),
        layout: &RowLayout<'m>,
        y: f64,
        slice: RowSlice,
    ) -> Result<()> {
        let left = self.table_left(table);
        let paper = if kept_whole(&table.rows[row]) {
            self.model.sections[self.section()].page.height
        } else {
            f64::INFINITY
        };
        self.row(Point { x: left, y }, table, row, &slice.cut_at(paper - y))?;
        for part in &layout.cells {
            for drawn in &part.layout.drawn {
                let at = drawn.at(Point {
                    x: left + part.x,
                    y: y + part.top + part.shift,
                });
                match &drawn.item {
                    Item::Line(para, line) if at.y < paper => self.line(at, para, line)?,
                    Item::Row(table, row, slice) if at.y < paper => {
                        self.row(at, table, *row, &slice.clone().cut_at(paper - at.y))?
                    }
                    Item::Box(boxed) => self.emit_box(boxed, at, (f64::NEG_INFINITY, paper))?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn repeat_headers(&mut self, table: &'m Table, headers: Headers<'_, 'm>) -> Result<bool> {
        let (layouts, height) = headers;
        if height > self.body_height() + EPSILON {
            return Ok(false);
        }
        let mut y = self.y;
        let mut reach: f64 = 0.0;
        self.repeating = true;
        for (row, layout) in layouts.iter().enumerate() {
            self.charge(layout.work)?;
            let slice = RowSlice {
                repeat: true,
                ..RowSlice::whole(layout)
            };
            self.draw_row((table, row), layout, y, slice)?;
            y += layout.height;
            reach = reach.max(y + layout.overhang);
        }
        self.repeating = false;
        if reach > y + EPSILON {
            self.furniture.warn(LayoutWarning {
                code: FEATURE_IGNORED,
                subject: "header cell merged into the rows below",
                story: table.story,
                page: Some(self.page),
            });
        }
        self.y += height;
        Ok(true)
    }

    pub(super) fn continue_table(
        &mut self,
        table: &'m Table,
        headers: Option<Headers<'_, 'm>>,
        next: f64,
    ) -> Result<bool> {
        self.new_page()?;
        let headed = headers.map_or(0.0, |(_, height)| height);
        self.y = self.below_obstacles(table, self.y, headed + next)?;
        match headers {
            Some(headers) => self.repeat_headers(table, headers),
            None => Ok(false),
        }
    }

    fn break_before_row(
        &mut self,
        (table, row): (&'m Table, usize),
        layout: &mut RowLayout<'m>,
        headers: Option<Headers<'_, 'm>>,
    ) -> Result<TopEdge> {
        let headed = self.continue_table(table, headers, layout.height)?;
        if row == 0 || headed {
            return Ok(TopEdge::Row);
        }
        let row = &table.rows[row];
        layout.lower(row.border_cut - row.border_top);
        Ok(TopEdge::Table)
    }

    fn starts_at(
        &mut self,
        table: &'m Table,
        row: usize,
        layout: &RowLayout<'m>,
        y: f64,
    ) -> Result<bool> {
        let refs = self.row_refs(layout, |_, cell| 0..cell.drawn.len())?;
        let reach = reach(table, row, layout, (y, self.hanging));
        let (whole, _) = self.row_admits(&refs, y + reach)?;
        Ok(whole
            || splittable(&table.rows[row], layout) && self.splits_at(table, row, layout, y)?)
    }

    fn next_section(&mut self, next: usize, empty_mark: Option<f64>) -> Result<()> {
        let next = next.min(self.model.sections.len() - 1);
        let section = &self.model.sections[next];
        if section.start == SectionStart::Continuous
            && same_paper(section, &self.model.sections[self.section()])
        {
            if !self.at_top {
                self.doubt_mid_page(section);
            }
            self.section = next;
            self.section_notes();
            if let Some(start) = section.page_start {
                self.furniture.restart_after(start);
            }
            return Ok(());
        }
        if let (Some(held), Some(mark)) = (&mut self.held, empty_mark) {
            held.end = Some(mark);
        }
        self.section_end = self.previous;
        self.end_section_notes(self.needs_blank_page(section))?;
        let blank = self.needs_blank_page(section);
        self.close_page()?;
        self.section = next;
        self.section_notes();
        self.cause = PageCause::Section;
        if blank {
            self.break_page(true)?;
        }
        self.section_first_page = self.page + 1;
        self.cause = PageCause::Section;
        self.new_page()?;
        self.at_section_start = true;
        Ok(())
    }

    fn doubt_mid_page(&mut self, section: &Section) {
        let own_first = |slots: crate::layout::model::Slots| slots.first != slots.default;
        let title = section.title_page
            && [section.headers, section.footers]
                .into_iter()
                .any(own_first);
        if title || section.valign != VAlign::Top {
            self.furniture.warn(LayoutWarning {
                code: FEATURE_IGNORED,
                subject: "title page or vertical alignment of a section starting mid-page",
                story: crate::layout::StoryId::Body,
                page: Some(self.page),
            });
        }
    }

    fn needs_blank_page(&self, section: &Section) -> bool {
        let odd = self.furniture.next_number(true, section).rem_euclid(2) == 1;
        match section.start {
            SectionStart::EvenPage => odd,
            SectionStart::OddPage => !odd,
            _ => false,
        }
    }

    fn space_above(&self, para: &Para) -> f64 {
        if self.at_start {
            para.opening_spacing()
        } else if self.at_section_start {
            space_after_break(self.section_end, para, self.model.compat.html_spacing)
        } else if self.at_top {
            0.0
        } else {
            gap(self.previous, para, self.model.compat.html_spacing)
        }
    }

    fn lines_beside(
        &mut self,
        para: &Para,
        line: &Line,
        (above, top): (f64, f64),
    ) -> Result<(Vec<Line>, bool)> {
        let from = line.pieces.start as usize;
        let left = self.column_left();
        let width = self.column_width();
        let mut lanes = Lanes::new(
            self.furniture.obstacles(),
            (left, left + width),
            (top, self.bottom),
            (above, line.height),
            self.budget.steps.saturating_sub(self.work.steps),
        );
        let most = self.lines_left();
        let typeset = self.model.typeset();
        let lines = lines_from(para, typeset, width, from, Some(&mut lanes), most);
        let (work, touched, unplaced) = (lanes.work, lanes.touched, lanes.unplaced);
        self.charge(Work::steps(work) + Work::breaking(para.pieces.len() - from, lines.len()))?;
        if unplaced {
            self.warn_obstacles();
        }
        Ok((lines, touched))
    }

    fn warn_obstacles(&mut self) {
        if let Some(story) = self.furniture.obstacles().first().map(|o| o.story) {
            self.furniture.warn_wrap(story, self.page);
        }
    }

    fn below_obstacles(&mut self, table: &Table, mut y: f64, height: f64) -> Result<f64> {
        let left = self.table_left(table);
        let right = left + table.width();
        let mut moved = true;
        while moved {
            moved = false;
            let mut crossed = false;
            let cost: u64 = self
                .furniture
                .obstacles()
                .iter()
                .map(beside::Obstacle::cost)
                .sum();
            self.charge(cost)?;
            for obstacle in self.furniture.obstacles() {
                let across = obstacle.across(y, height);
                if !across
                    .is_some_and(|(start, end)| start < right - EPSILON && end > left + EPSILON)
                {
                    continue;
                }
                if obstacle.bottom() + height > self.bottom + EPSILON {
                    crossed = true;
                } else {
                    y = obstacle.bottom();
                    moved = true;
                }
            }
            if crossed && !moved {
                self.warn_obstacles();
            }
        }
        Ok(y)
    }

    fn place_para(&mut self, para: &'m Para, joins: Joins) -> Result<()> {
        let mut lines = self.lines(para)?;
        let gap = if para.page_break_before && !self.at_top {
            let previous = self.previous;
            self.cause = PageCause::PageBreakBefore;
            self.new_page()?;
            if !self.model.compat.mode_15() {
                space_after_break(previous, para, self.model.compat.html_spacing)
            } else {
                0.0
            }
        } else {
            self.space_above(para)
        };
        let after = self
            .previous
            .map_or(0.0, |previous| spacing(previous, para).0)
            .min(gap);
        let mut above = (after, gap);
        self.y += gap;
        let (lead, tail) = joins.extents(para);
        let total: f64 = lead + lines.iter().map(|l| l.height).sum::<f64>()
            - lines.last().map_or(0.0, |l| l.height - l.page_fit(para))
            + tail;
        if para.keep_lines
            && !self.at_top
            && total <= self.body_height()
            && !lines.iter().any(|l| l.page_break)
            && (self.ends_past_bottom(self.y + total)
                || self.model.compat.mode_15() && {
                    let mut area = self.notes.area.clone();
                    self.admitted(&mut area, para, &lines, (self.y + lead, tail))? < lines.len()
                })
        {
            self.cause = PageCause::KeepLines;
            self.new_page()?;
            above = (0.0, 0.0);
        }
        let mut first = true;
        let mut index = 0;
        let mut narrowed = false;
        while index < lines.len() {
            let lead = if first { lead } else { 0.0 };
            if self.at_top {
                self.y = self.past_contour(self.y, lead + lines[index].fit)?;
            }
            if narrowed || self.furniture.obstacles_bottom() > self.y + lead + EPSILON {
                let line = &lines[index];
                let (rest, touched) = self.lines_beside(para, line, (above.1, self.y + lead))?;
                lines.truncate(index);
                lines.extend(rest);
                narrowed = touched;
            }
            let mut area = self.notes.area.clone();
            let mut fit = self.admitted(&mut area, para, &lines[index..], (self.y + lead, tail))?;
            let remaining = lines.len() - index;
            let hard = lines[index..index + fit].iter().any(|l| l.page_break);
            if fit < remaining && !hard && para.widow_control && remaining >= 2 {
                if remaining - fit == 1 && fit >= 2 {
                    fit -= 1;
                }
                if fit == 1 && first {
                    fit = 0;
                }
            }
            while fit > 0 && lines.get(index + fit).is_some_and(|l| l.beside) {
                fit -= 1;
            }
            if fit == 0 {
                if self.at_top {
                    fit = 1;
                } else {
                    self.new_page()?;
                    above = (0.0, 0.0);
                    continue;
                }
            }
            let top = self.y;
            self.y += lead;
            let opening = first;
            if first {
                let y = match (para.section_break, para.pieces.is_empty(), self.last) {
                    (Some(_), true, Some((page, y))) if page == self.page => y,
                    _ => self.y,
                };
                self.emit(Placed {
                    node: para.node,
                    page: self.page,
                    y,
                    row_end: false,
                })?;
                self.close_box(above.0, above.1, Some(para))?;
                first = false;
            }
            let left = self.column_left();
            let mut row_top = self.y;
            let placed = &lines[index..index + fit];
            for (at, line) in placed.iter().enumerate() {
                self.y = line.top(self.y, row_top);
                row_top = self.y;
                let closes = index + at + 1 == lines.len();
                let below = if closes { tail } else { 0.0 };
                self.reserve_line(para, line, (self.y, below))?;
                self.line(Point { x: left, y: self.y }, para, line)?;
                self.y += line.height;
            }
            let closing = index + fit == lines.len();
            if closing {
                self.y += tail;
            }
            self.open_box(para, joins, (top, opening, closing), above);
            self.placed_something();
            index += fit;
            if index < lines.len() || lines[index - 1].page_break {
                if lines[index - 1].page_break {
                    self.cause = PageCause::Manual;
                }
                self.new_page()?;
                above = (0.0, 0.0);
            }
        }
        if lines.is_empty() {
            self.emit(Placed {
                node: para.node,
                page: self.page,
                y: self.y,
                row_end: false,
            })?;
        }
        if !self.at_top {
            self.previous = Some(para);
        }
        self.at_start = false;
        if let Some(next) = para.section_break {
            let mark = lines.last().filter(|_| para.pieces.is_empty());
            self.next_section(next, mark.map(|line| self.y - tail - line.height))?;
        }
        Ok(())
    }

    fn admitted(
        &mut self,
        area: &mut Area,
        para: &Para,
        lines: &[Line],
        (mut y, tail): (f64, f64),
    ) -> Result<usize> {
        let mut count = 0;
        let mut row_top = y;
        for (index, line) in lines.iter().enumerate() {
            y = line.top(y, row_top);
            row_top = y;
            let below = if index + 1 == lines.len() { tail } else { 0.0 };
            if !self.admit_line(area, para, line, (y + line.page_fit(para), below))? {
                break;
            }
            y += line.height;
            count += 1;
            if line.page_break {
                break;
            }
        }
        Ok(count)
    }

    fn open_box(
        &mut self,
        para: &Para,
        joins: Joins,
        (top, opening, closing): (f64, bool, bool),
        (after, gap): (f64, f64),
    ) {
        let column = (self.column_left(), self.column_width());
        let ends = (opening, closing);
        self.open_box = ParaBox::new(para, column, (top, self.y), joins, ends)
            .map(|boxed| boxed.opened(opening.then_some(gap - after), joins));
    }

    fn place_table(&mut self, table: &'m Table, rest: &'m [Block], in_chain: bool) -> Result<()> {
        let after = match self.previous {
            Some(previous) if !self.at_top => previous.space_above_table(table),
            _ => 0.0,
        };
        self.close_box(after, after, None)?;
        self.y += after;
        self.hanging = 0.0;
        let headers = table.headers;
        let room = self.lines_left();
        let mut merges = Merges::of(table, self.model.typeset(), room);
        self.charge(merges.work)?;
        let mut header_merges = merges.repeated(headers);
        let header_layouts = (0..headers)
            .map(|row| self.row_layout(table, row, &mut header_merges))
            .collect::<Result<Vec<_>>>()?;
        let header_height: f64 = header_layouts.iter().map(|layout| layout.height).sum();
        let mut ahead = VecDeque::new();
        for (row_index, row) in table.rows.iter().enumerate() {
            let mut layout = match ahead.pop_front() {
                Some(layout) => layout,
                None => self.row_layout(table, row_index, &mut merges)?,
            };
            if ahead.is_empty() && row_index + 1 < table.rows.len() {
                ahead.push_back(self.row_layout(table, row_index + 1, &mut merges)?);
            }
            let repeated = (row_index >= headers && headers > 0)
                .then_some((header_layouts.as_slice(), header_height));
            self.y = self.below_obstacles(table, self.y, layout.height)?;
            let mut top = TopEdge::Row;
            let starts_chain = table.held_with_next(row_index)
                && (row_index == 0 || !table.held_with_next(row_index - 1));
            let kept_with = match row_index {
                0 if in_chain => self.model.compat.mode_15().then_some(&[][..]),
                _ => Some(rest),
            };
            if let Some(kept_with) = kept_with.filter(|_| !self.at_top && starts_chain)
                && self.chain_breaks(
                    (table, row_index),
                    &layout,
                    (&mut ahead, &mut merges),
                    kept_with,
                )?
            {
                top = self.break_before_row((table, row_index), &mut layout, repeated)?;
            }
            let refs = self.row_refs(&layout, |_, cell| 0..cell.drawn.len())?;
            let splittable = splittable(row, &layout);
            let needed = reach(table, row_index, &layout, (self.y, self.hanging));
            let (whole, going_on) = self.row_admits(&refs, self.y + needed)?;
            let following = ahead.front();
            let own = layout.height + closing(table, row_index);
            if !whole && self.hang_alone_breaks(&refs, needed, own)? {
                self.doubt_table(table, HANGING_LINE);
            }
            if !whole || (splittable && going_on) {
                if splittable
                    && self.split_row(table, (row_index, &layout), top, repeated, following)?
                {
                    continue;
                }
                if !whole && !self.at_top {
                    top = self.break_before_row((table, row_index), &mut layout, repeated)?;
                    let refs = self.row_refs(&layout, |_, cell| 0..cell.drawn.len())?;
                    let needed = reach(table, row_index, &layout, (self.y, self.hanging));
                    let (whole, going_on) = self.row_admits(&refs, self.y + needed)?;
                    let own = layout.height + closing(table, row_index);
                    if !whole && self.hang_alone_breaks(&refs, needed, own)? {
                        self.doubt_table(table, HANGING_LINE);
                    }
                    if splittable
                        && (!whole || going_on)
                        && self.split_row(table, (row_index, &layout), top, repeated, following)?
                    {
                        continue;
                    }
                }
            }
            self.reserve(&refs, self.y + layout.height)?;
            for para in &layout.paras {
                self.place(*para)?;
            }
            self.emit(Placed {
                node: row.node,
                page: self.page,
                y: self.y + layout.cells.first().map_or(row.border_top, |part| part.top),
                row_end: true,
            })?;
            self.hanging = self.hanging.max(self.y + layout.height + layout.hang);
            let ends_page = match following {
                Some(following) => {
                    !self.starts_at(table, row_index + 1, following, self.y + layout.height)?
                }
                None => false,
            };
            if ends_page && self.hanging > self.y + layout.height + EPSILON {
                self.doubt_table(table, HANGING_LINE);
            }
            if layout.overrun {
                self.doubt_table(table, "text below an exact-height row");
            }
            let closing = closing(table, row_index);
            if ends_page && closing > 0.0 {
                layout.height = layout.height.max(self.hanging - self.y) + closing;
            }
            let slice = RowSlice {
                top,
                ends_page,
                ..RowSlice::whole(&layout)
            };
            self.draw_row((table, row_index), &layout, self.y, slice)?;
            self.y += layout.height;
            self.placed_something();
        }
        self.previous = None;
        Ok(())
    }

    fn placed_something(&mut self) {
        self.at_top = false;
        self.at_start = false;
        self.at_section_start = false;
    }

    fn place_blocks(&mut self, blocks: &'m [Block]) -> Result<()> {
        for (index, block) in blocks.iter().enumerate() {
            let in_chain = index > 0 && holds_next(&blocks[index - 1]);
            match block {
                Block::Para(para) => {
                    if para.keep_next && !in_chain {
                        self.keep_chain(blocks, index)?;
                    }
                    self.place_para(para, Joins::of(blocks, index))?;
                }
                Block::Table(table) => {
                    self.place_table(table, &blocks[index + 1..], in_chain)?;
                }
            }
        }
        Ok(())
    }

    fn keep_chain(&mut self, blocks: &'m [Block], start: usize) -> Result<()> {
        let chain = self.chain_need(blocks, start, (self.previous, self.at_top), self.y)?;
        let movable = || chain.need <= self.body_height() || reaches_kept_rows(&blocks[start..]);
        if !self.at_top && !chain.fits && movable() {
            self.new_page()?;
        }
        Ok(())
    }

    fn chain_need(
        &mut self,
        blocks: &'m [Block],
        start: usize,
        (mut previous, mut at_top): (Option<&'m Para>, bool),
        y: f64,
    ) -> Result<Chain> {
        let mut need = 0.0;
        let mut index = start;
        let mut area = self.notes.area.clone();
        let mut admitted = true;
        loop {
            if need > self.body_height() + EPSILON {
                return Ok(Chain { need, fits: false });
            }
            match blocks.get(index) {
                Some(Block::Para(para)) => {
                    let lines = self.lines(para)?;
                    let (lead, tail) = Joins::of(blocks, index).extents(para);
                    let space = lead
                        + if at_top {
                            0.0
                        } else {
                            gap(previous, para, self.model.compat.html_spacing)
                        };
                    let top = y + need + space;
                    let to_break = lines.iter().position(|l| l.page_break).map(|at| at + 1);
                    if !para.keep_next {
                        let mut count = if para.widow_control { 2 } else { 1 }.min(lines.len());
                        let height: f64 = lines.iter().map(|l| l.height).sum();
                        if to_break.is_none()
                            && (para.keep_lines && height <= self.body_height()
                                || para.widow_control && lines.len() <= 3)
                        {
                            count = lines.len();
                        }
                        count = count.min(to_break.unwrap_or(count));
                        let under_notes =
                            self.model.compat.mode_15() && !self.notes.area.is_empty();
                        let whole = count == lines.len();
                        let taken = &lines[..count];
                        let tail = if whole { tail } else { 0.0 };
                        admitted &= self.admitted(&mut area, para, taken, (top, tail))? == count;
                        need += space + taken.iter().map(|l| l.height).sum::<f64>() + tail;
                        if !under_notes {
                            need -= taken.last().map_or(0.0, |l| l.height - l.page_fit(para));
                        } else if whole {
                            need += para.after_spacing();
                        }
                        break;
                    }
                    let taken = &lines[..to_break.unwrap_or(lines.len())];
                    let tail = if to_break.is_none() { tail } else { 0.0 };
                    admitted &= self.admitted(&mut area, para, taken, (top, tail))? == taken.len();
                    need += space + taken.iter().map(|l| l.height).sum::<f64>() + tail;
                    if to_break.is_some() {
                        break;
                    }
                    previous = Some(para);
                }
                Some(Block::Table(table)) if !table.rows.is_empty() => {
                    need += previous.map_or(0.0, |p| p.space_above_table(table));
                    let (height, starts) = self.leading_rows(table, y + need)?;
                    need += height;
                    match starts {
                        Some(starts) => {
                            admitted &= starts;
                            break;
                        }
                        None => previous = None,
                    }
                }
                _ => break,
            }
            at_top = false;
            index += 1;
        }
        Ok(Chain {
            need,
            fits: admitted && !self.ends_past_bottom(y + need),
        })
    }

    fn leading_rows(&mut self, table: &'m Table, y: f64) -> Result<(f64, Option<bool>)> {
        let mut merges = Merges::default();
        let next = table.chain_next(0);
        let mut height = 0.0;
        for row in 0..next.unwrap_or(table.rows.len()) {
            if height > self.body_height() {
                return Ok((height, next.map(|_| false)));
            }
            height += self.row_layout(table, row, &mut merges)?.height;
        }
        let Some(next) = next else {
            return Ok((height, None));
        };
        let layout = self.row_layout(table, next, &mut merges)?;
        if next == 0 {
            height += layout.height;
            return Ok((height, Some(true)));
        }
        let starts = self.starts_at(table, next, &layout, y + height)?;
        Ok((height, Some(starts)))
    }

    fn chain_breaks(
        &mut self,
        (table, from): (&'m Table, usize),
        layout: &RowLayout<'m>,
        (ahead, merges): (&mut VecDeque<RowLayout<'m>>, &mut Merges<'m>),
        rest: &'m [Block],
    ) -> Result<bool> {
        let next = table.chain_next(from);
        let last = next.unwrap_or(table.rows.len()).min(table.rows.len() - 1);
        let mut height = layout.height;
        for row in from + 1..=last {
            if self.y + height > self.bottom + UNPROBED_BOTTOM_EPSILON {
                return Ok(true);
            }
            let at = row - from - 1;
            if ahead.len() <= at {
                ahead.push_back(self.row_layout(table, row, merges)?);
            }
            if Some(row) == next {
                return Ok(!self.starts_at(table, row, &ahead[at], self.y + height)?);
            }
            height += ahead[at].height;
        }
        let start = self.y + height;
        Ok(!self.chain_need(rest, 0, (None, false), start)?.fits)
    }
}

struct Chain {
    need: f64,
    fits: bool,
}

pub(super) fn paginate<S: Sink>(model: &Model, values: &Values, sink: &mut S) -> Result<Pages> {
    paginate_within(model, values, sink, layout_work())
}

fn paginate_within<S: Sink>(
    model: &Model,
    values: &Values,
    sink: &mut S,
    steps: u64,
) -> Result<Pages> {
    let mut flow = Flow {
        model,
        sink,
        furniture: Furniture::new(model, values),
        section: 0,
        section_first_page: 1,
        page: 1,
        odd: true,
        y: 0.0,
        top: 0.0,
        bottom: 0.0,
        cause: PageCause::Overflow,
        contour: None,
        at_top: true,
        at_start: true,
        at_section_start: true,
        section_end: None,
        held: None,
        previous: None,
        last: None,
        open_box: None,
        merges: HashMap::new(),
        repeating: false,
        hanging: 0.0,
        work: Work::default(),
        budget: Work {
            steps,
            lines: model.max_lines,
        },
        notes: notes::Notes::new(model),
        shift: 0.0,
    };
    flow.open_page(false)?;
    flow.open_notes()?;
    flow.place_blocks(&model.blocks)?;
    flow.endnotes()?;
    flow.finish_document()?;
    flow.merges.retain(|_, placement| placement.crosses());
    let mut pages = flow.furniture.finish();
    pages.warnings.append(&mut flow.notes.warnings);
    pages.merges = flow.merges;
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) const LEGACY: Compat = Compat {
        mode: None,
        spread_breaks: false,
        html_spacing: true,
        balance_byte_widths: false,
        table_style_order: false,
        grouped_heads: false,
        fe_layout: false,
        open_type_features: false,
    };

    const MODE_15: Compat = Compat {
        mode: Some(15),
        ..LEGACY
    };

    pub(super) fn typeset(compat: Compat) -> Typeset<'static> {
        Typeset {
            metrics: &METRICS,
            compat,
            default_tab: 36.0,
        }
    }

    fn lines_in(compat: Compat, para: &Para, width: f64) -> Vec<Line> {
        lines_within(para, typeset(compat), width, u64::MAX)
    }

    fn lines(para: &Para, metrics: &[Metric], width: f64, default_tab: f64) -> Vec<Line> {
        let typeset = Typeset {
            metrics,
            compat: LEGACY,
            default_tab,
        };
        lines_within(para, typeset, width, u64::MAX)
    }
    use crate::authoring::SectionStart;
    use crate::layout::fields::NumberFormat;
    use crate::layout::model::{
        Border, BorderStyle, Label, NoteKind, NoteSettings, Notes, Page, ParaBorders, Section,
        Slots,
    };

    fn spaced(style: &str, before: f64, after: f64, contextual: bool) -> Para {
        Para {
            style: style.into(),
            before,
            after,
            contextual,
            ..Para::default()
        }
    }

    #[test]
    fn a_page_break_keeps_the_space_before_less_the_previous_space_after() {
        let next = spaced("Heading", 24.0, 0.0, false);
        let after = |after| spaced("Body", 0.0, after, false);
        assert_eq!(space_after_break(Some(&after(5.0)), &next, true), 19.0);
        assert_eq!(space_after_break(Some(&after(30.0)), &next, true), 0.0);
        assert_eq!(space_after_break(None, &next, true), 24.0);
        let contextual = spaced("Spaced", 6.0, 18.0, true);
        assert_eq!(space_after_break(Some(&contextual), &contextual, true), 0.0);
        let contextual = spaced("Heading", 0.0, 10.0, true);
        assert_eq!(space_after_break(Some(&contextual), &next, true), 14.0);
    }

    #[test]
    fn contextual_spacing_removes_only_its_own_share_of_a_collapsed_gap() {
        let pair = |first: (f64, bool), second: (f64, bool)| {
            let previous = spaced("Body", 0.0, first.0, first.1);
            gap(
                Some(&previous),
                &spaced("Body", second.0, 0.0, second.1),
                true,
            )
        };
        assert_eq!(pair((10.0, true), (6.0, false)), 0.0);
        assert_eq!(pair((6.0, true), (10.0, false)), 4.0);
        assert_eq!(pair((10.0, false), (6.0, true)), 10.0);
        assert_eq!(pair((6.0, false), (10.0, true)), 6.0);
        let summed = spaced("Body", 6.0, 0.0, false);
        assert_eq!(
            gap(Some(&spaced("Body", 0.0, 10.0, true)), &summed, false),
            6.0
        );
    }

    #[test]
    fn a_removed_automatic_space_after_still_covers_14_points() {
        let auto = |mut para: Para| {
            para.before_auto = true;
            para.after_auto = true;
            para
        };
        let contextual = auto(spaced("Body", 0.0, 0.0, true));
        let plain = |before| spaced("Body", before, 0.0, false);
        assert_eq!(gap(Some(&contextual), &plain(6.0), true), 0.0);
        assert_eq!(gap(Some(&contextual), &plain(20.0), true), 6.0);
        assert_eq!(gap(Some(&contextual), &auto(plain(0.0)), true), 0.0);
        let written = spaced("Body", 0.0, 10.0, true);
        assert_eq!(gap(Some(&written), &auto(plain(0.0)), true), 4.0);
    }

    #[test]
    fn a_list_item_s_dropped_automatic_space_after_covers_nothing() {
        let item = |before, after_auto| {
            let mut para = spaced("List", before, 0.0, false);
            para.after_auto = after_auto;
            para.label = Some(Label::default());
            para
        };
        assert_eq!(gap(Some(&item(0.0, true)), &item(20.0, false), true), 20.0);
        assert_eq!(
            space_after_break(Some(&item(0.0, true)), &item(20.0, false), true),
            20.0
        );
    }

    fn stop(pos: f64, kind: TabKind) -> TabStop {
        TabStop {
            pos,
            kind,
            leader: Leader::None,
        }
    }

    pub(super) const METRICS: [Metric; 1] = [Metric {
        height: 10.0,
        ascent: 8.0,
    }];

    #[test]
    fn a_justified_line_spreads_its_slack_over_its_gaps() {
        let mut p = para(12, 20.0);
        p.align = Align::Both;
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        assert!(lines.len() > 2);
        for line in &lines {
            let (origins, _) = line.origins(&p);
            let pieces = &p.pieces[line.pieces.start as usize..line.pieces.end as usize];
            let gaps = gap_pieces(pieces, 0).iter().filter(|gap| **gap).count();
            assert_eq!(gaps as u32, line.gaps);
            let last = pieces
                .iter()
                .rposition(|p| matches!(p, Piece::Char { ch: 'x', .. }));
            let end = origins[last.unwrap()] + 5.0;
            if line.last {
                assert_eq!(end, line.start + line.width);
            } else {
                assert!((end - 100.0).abs() < 1e-9, "{end}");
            }
        }
    }

    #[test]
    fn a_justified_line_starting_or_ending_with_a_note_mark_widens_every_gap() {
        let mut p = para(12, 20.0);
        p.align = Align::Both;
        let mark = Piece::NoteRef {
            note: NoteId {
                kind: NoteKind::Footnote,
                index: 0,
            },
            width: 20.0,
            metric: 0,
            look: 0,
        };
        for word in [11, 8, 7, 4, 3] {
            p.pieces.splice(word * 5..word * 5 + 4, [mark.clone()]);
        }
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        assert!(lines.len() > 2);
        let at_mark = |at: u32| matches!(p.pieces[at as usize], Piece::NoteRef { .. });
        assert!(at_mark(lines[1].pieces.start));
        for line in lines.iter().filter(|line| !line.last) {
            let (origins, _) = line.origins(&p);
            let pieces = &p.pieces[line.pieces.start as usize..line.pieces.end as usize];
            let gaps = gap_pieces(pieces, 0).iter().filter(|gap| **gap).count();
            assert_eq!(gaps as u32, line.gaps);
            let last = pieces
                .iter()
                .rposition(|p| !matches!(p, Piece::Char { ch: ' ', .. }))
                .unwrap();
            let width = if at_mark(line.pieces.start + last as u32) {
                20.0
            } else {
                5.0
            };
            assert!((origins[last] + width - 100.0).abs() < 1e-9, "{line:?}");
        }
    }

    #[test]
    fn a_tab_moves_the_next_piece_to_its_stop() {
        let mut p = para(2, 20.0);
        p.pieces.insert(
            4,
            Piece::Tab {
                metric: 0,
                look: 0,
                positional: None,
            },
        );
        let line = &lines(&p, &METRICS, 200.0, 36.0)[0];
        let (origins, _) = line.origins(&p);
        assert_eq!((origins[4], origins[5]), (20.0, 36.0));
    }

    pub(super) fn para(words: usize, width: f64) -> Para {
        let mut pieces = Vec::new();
        for index in 0..words {
            if index > 0 {
                pieces.push(Piece::Char {
                    ch: ' ',
                    width: 2.0,
                    metric: 0,
                    look: 0,
                    hangs: false,
                    ligature: Ligature::None,
                });
            }
            for _ in 0..4 {
                pieces.push(Piece::Char {
                    ch: 'x',
                    width: width / 4.0,
                    metric: 0,
                    look: 0,
                    hangs: false,
                    ligature: Ligature::None,
                });
            }
        }
        Para {
            pieces,
            style: "Normal".into(),
            ..Para::default()
        }
    }

    pub(super) fn model(blocks: Vec<Block>, height: f64) -> Model {
        Model {
            sections: vec![Section {
                page: Page {
                    width: 120.0,
                    height,
                    top: 10.0,
                    bottom: 10.0,
                    exact_top: false,
                    exact_bottom: false,
                    header: 0.0,
                    footer: 0.0,
                    left: 10.0,
                    right: 10.0,
                    even: (10.0, 10.0),
                    text_width: 100.0,
                    column: 100.0,
                },
                headers: Slots::default(),
                footers: Slots::default(),
                title_page: false,
                page_start: None,
                number_format: NumberFormat::Arabic,
                notes: NoteSettings::default(),
                start: SectionStart::NewPage,
                valign: VAlign::Top,
                number_approximated: false,
                chapter_numbers: false,
            }],
            blocks,
            stories: Vec::new(),
            even_and_odd: false,
            metrics: METRICS.to_vec(),
            looks: Vec::new(),
            faces: Vec::new(),
            links: Vec::new(),
            objects: Vec::new(),
            default_tab: 36.0,
            warnings: Vec::new(),
            compat: LEGACY,
            notes: Notes::default(),
            font_table: Default::default(),
            background_header: None,
            background_footer: None,
            max_lines: u64::MAX,
        }
    }

    fn run(model: &Model) -> (Vec<Placed>, u32) {
        let mut placed = Vec::new();
        let pages = paginate(model, &Values::default(), &mut placed).unwrap();
        (placed, pages.count)
    }

    fn text(text: &str, width: f64) -> Vec<Piece> {
        text.chars()
            .map(|ch| match ch {
                '\t' => Piece::Tab {
                    metric: 0,
                    look: 0,
                    positional: None,
                },
                _ => Piece::Char {
                    ch,
                    width,
                    metric: 0,
                    look: 0,
                    hangs: false,
                    ligature: Ligature::None,
                },
            })
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_line_stacks_the_largest_ascent_on_the_largest_descent() {
        let metrics = [
            Metric {
                height: 10.0,
                ascent: 8.0,
            },
            Metric {
                height: 10.0,
                ascent: 6.0,
            },
        ];
        let char = |metric| Piece::Char {
            ch: 'x',
            width: 1.0,
            metric,
            look: 0,
            hangs: false,
            ligature: Ligature::None,
        };
        let mut p = Para {
            pieces: vec![char(0), char(1)],
            ..Para::default()
        };
        assert_eq!(lines(&p, &metrics, 100.0, 36.0)[0].height, 12.0);
        p.line = LineSpacing::Multiple(2.0);
        let line = lines(&p, &metrics, 100.0, 36.0).remove(0);
        assert_eq!((line.height, line.fit), (22.0, 12.0));
        p.pieces = vec![char(0)];
        p.line = LineSpacing::Multiple(1.0);
        p.label = Some(crate::layout::model::Label {
            pieces: Vec::new(),
            width: 5.0,
            space: 0.0,
            tab: false,
            metric: Some(1),
            align: Align::Left,
        });
        assert_eq!(lines(&p, &metrics, 100.0, 36.0)[0].height, 10.0);
    }

    #[test]
    fn spaces_and_tabs_raise_only_a_line_of_nothing_else() {
        let metrics = [
            Metric {
                height: 8.54,
                ascent: 6.58,
            },
            Metric {
                height: 21.97,
                ascent: 16.9,
            },
        ];
        let piece = |ch, metric| Piece::Char {
            ch,
            width: 1.0,
            metric,
            look: 0,
            hangs: false,
            ligature: Ligature::None,
        };
        let tab = Piece::Tab {
            metric: 1,
            look: 0,
            positional: None,
        };
        let height_with = |pieces, leader, label| {
            let p = Para {
                pieces,
                mark: 0,
                tabs: [TabStop {
                    leader,
                    ..stop(60.0, TabKind::Right)
                }]
                .into(),
                label,
                ..Para::default()
            };
            lines(&p, &metrics, 100.0, 36.0)[0].height
        };
        let height = |pieces| height_with(pieces, Leader::None, None);
        assert_eq!(
            height(vec![piece('x', 0), piece(' ', 1), piece('x', 0)]),
            8.54
        );
        assert_eq!(height(vec![piece('x', 0), piece(' ', 1)]), 8.54);
        assert_eq!(
            height(vec![piece('x', 0), tab.clone(), piece('x', 0)]),
            8.54
        );
        assert_eq!(height(vec![piece(' ', 1), piece(' ', 1)]), 21.97);
        let dotted = vec![piece('x', 0), tab, piece('x', 0)];
        assert_eq!(height_with(dotted, Leader::Dot, None), 8.54);
        let label = Label {
            pieces: Vec::new(),
            width: 5.0,
            space: 0.0,
            tab: false,
            metric: Some(1),
            align: Align::Left,
        };
        let spaces = vec![piece(' ', 0)];
        assert!(close(
            height_with(spaces, Leader::None, Some(label)),
            16.9 + 1.96
        ));
    }

    #[test]
    fn a_hidden_label_takes_no_height() {
        let metrics = [
            Metric {
                height: 8.54,
                ascent: 6.58,
            },
            Metric {
                height: 21.97,
                ascent: 16.9,
            },
        ];
        let mut p = Para {
            pieces: text("x", 1.0),
            left: 36.0,
            first: -18.0,
            label: Some(Label {
                pieces: Vec::new(),
                width: 0.0,
                space: 0.0,
                tab: true,
                metric: Some(1),
                align: Align::Left,
            }),
            ..Para::default()
        };
        let line = |p: &Para| lines(p, &metrics, 100.0, 36.0).remove(0);
        assert!(close(line(&p).height, 16.9 + 1.96));
        p.label.as_mut().unwrap().metric = None;
        assert_eq!(line(&p).height, 8.54);
        assert_eq!(line(&p).start, 36.0);
    }

    #[test]
    fn justified_lines_let_their_spaces_shrink() {
        let mut p = para(6, 15.0);
        for piece in &mut p.pieces {
            if let Piece::Char { ch: ' ', width, .. } = piece {
                *width = 2.2;
            }
        }
        assert_eq!(lines(&p, &METRICS, 100.0, 36.0).len(), 2);
        p.align = Align::Both;
        assert_eq!(lines(&p, &METRICS, 100.0, 36.0).len(), 2);
        assert_eq!(lines_in(MODE_15, &p, 100.0).len(), 1);
        assert_eq!(lines_in(MODE_15, &p, 98.0).len(), 2);
    }

    #[test]
    fn a_justified_line_keeps_a_word_that_shrinks_its_spaces_less_than_breaking_stretches_them() {
        let first_line = |last: f64, over: f64, tail: &str| {
            let mut pieces = Vec::new();
            for _ in 0..13 {
                pieces.extend(text("x", 20.996));
                pieces.extend(text(" ", 2.7783));
            }
            pieces.extend(text("x", 7.78));
            pieces.extend(text(" ", 2.7783));
            pieces.extend(text("x", last));
            pieces.extend(text(tail, 5.0));
            let p = Para {
                pieces,
                align: Align::Both,
                ..Para::default()
            };
            let room = 316.846 + 2.7783 + last - over;
            (lines_in(MODE_15, &p, room)[0].width * 100.0).round() / 100.0
        };
        for tail in ["", " xx"] {
            assert_eq!(first_line(8.34, 3.874, tail), 327.96, "of 3.87 {tail:?}");
            assert_eq!(first_line(8.34, 4.674, tail), 316.85, "of 4.67 {tail:?}");
            assert_eq!(first_line(30.58, 9.32, tail), 350.2, "budget 9.32 {tail:?}");
            assert_eq!(
                first_line(30.58, 10.12, tail),
                316.85,
                "budget 10.12 {tail:?}"
            );
        }
        assert_eq!(first_line(8.34, 15.56, ""), 306.29);
    }

    #[test]
    fn a_justified_lines_last_word_is_weighed_at_every_break_after_it() {
        let first_line = |tail: Vec<Piece>, over: f64| {
            let mut pieces = Vec::new();
            for word in 0..14 {
                if word > 0 {
                    pieces.extend(text(" ", 3.0));
                }
                pieces.extend(text("x", 20.0));
            }
            pieces.extend(tail);
            let p = Para {
                pieces,
                align: Align::Both,
                ..Para::default()
            };
            lines_within(
                &p,
                Typeset {
                    default_tab: 1000.0,
                    ..typeset(MODE_15)
                },
                330.0 - over,
                u64::MAX,
            )[0]
            .width
        };
        let of = || [text(" ", 3.0), text("x", 8.0)].concat();
        let then = |piece: Vec<Piece>| [of(), piece, text("xx", 5.0)].concat();
        assert_eq!(first_line(of(), 3.75), 330.0);
        assert_eq!(first_line(of(), 3.95), 319.0);
        let line_break = vec![Piece::LineBreak { metric: 0, look: 0 }];
        assert_eq!(first_line(then(line_break), 3.95), 319.0, "at a line break");
        assert_eq!(
            first_line(then(text("\t", 0.0)), 3.95),
            319.0,
            "before a tab"
        );
        let hyphen = [
            text(" ", 3.0),
            text("x", 6.0),
            text("-", 2.0),
            text("xx", 5.0),
        ]
        .concat();
        assert_eq!(first_line(hyphen, 3.95), 319.0, "after a hyphen");
        let a = [of(), text(" ", 3.0), text("x", 5.0)].concat();
        assert_eq!(first_line(a, 1.0), 330.0);
    }

    #[test]
    fn the_extra_height_of_line_spacing_may_overflow_the_page() {
        let mut blocks: Vec<Block> = (0..9).map(|_| Block::Para(para(1, 10.0))).collect();
        let mut double = para(1, 10.0);
        double.line = LineSpacing::Multiple(2.0);
        blocks.push(Block::Para(double));
        let (placed, pages) = run(&model(blocks, 120.0));
        assert_eq!((placed[9].page, pages), (1, 1));
    }

    #[test]
    fn lines_wrap_at_spaces_and_inside_overlong_words() {
        assert_eq!(lines(&para(10, 18.0), &METRICS, 100.0, 36.0).len(), 2);
        assert_eq!(lines(&para(1, 250.0), &METRICS, 100.0, 36.0).len(), 4);
        assert_eq!(lines(&para(0, 0.0), &METRICS, 100.0, 36.0).len(), 1);
    }

    #[test]
    fn a_space_after_a_picture_wider_than_its_line_starts_the_next_below_mode_15() {
        let picture = |width| Piece::Object {
            width,
            height: 20.0,
            object: 0,
        };
        let ranges_in = |compat: Compat, p: &Para| -> Vec<Range<u32>> {
            let lines = lines_in(compat, p, 100.0);
            lines.into_iter().map(|line| line.pieces).collect()
        };
        let ranges = |p: &Para| ranges_in(LEGACY, p);
        let mut p = para(0, 0.0);
        p.pieces = text(" abcd", 18.0);
        p.pieces.insert(0, picture(101.0));
        assert_eq!(ranges(&p), [0..1, 1..6]);
        p.pieces.truncate(2);
        p.pieces.extend(text("abcde", 18.0));
        assert_eq!(ranges(&p), [0..1, 1..2, 2..7]);
        p.pieces.truncate(2);
        assert_eq!(ranges(&p), [0..1, 1..2]);
        p.pieces.extend(text("abcde", 18.0));
        p.pieces[0] = picture(100.0);
        assert_eq!(ranges(&p), [0..2, 2..7]);
        p.pieces[0] = picture(101.0);
        assert_eq!(ranges_in(MODE_15, &p), [0..2, 2..7]);
    }

    #[test]
    fn a_positional_tab_aligns_what_follows_between_the_margins_or_the_indents() {
        let positional = |kind, indent| Piece::Tab {
            metric: 0,
            look: 0,
            positional: Some(Positional {
                kind,
                indent,
                leader: Leader::Dot,
            }),
        };
        let mut p = para(0, 0.0);
        p.left = 10.0;
        p.right = 20.0;
        p.pieces = text("ab", 5.0);
        p.pieces.push(positional(TabKind::Center, false));
        p.pieces.extend(text("cd", 5.0));
        p.pieces.push(positional(TabKind::Right, false));
        p.pieces.extend(text("ef", 5.0));
        let laid = lines(&p, &METRICS, 200.0, 36.0);
        let (origins, _) = laid[0].origins(&p);
        assert_eq!([origins[3], origins[6]], [95.0, 170.0]);
        assert_eq!(laid[0].tabs[0].leader, Leader::Dot);
        p.pieces[2] = positional(TabKind::Center, true);
        let (origins, _) = lines(&p, &METRICS, 200.0, 36.0)[0].origins(&p);
        assert_eq!(origins[3], 100.0);
    }

    #[test]
    fn a_positional_tab_the_text_has_passed_starts_a_new_line_unless_it_is_right() {
        let positional = |kind| Piece::Tab {
            metric: 0,
            look: 0,
            positional: Some(Positional {
                kind,
                indent: false,
                leader: Leader::None,
            }),
        };
        let mut p = para(0, 0.0);
        p.pieces = text("abcdefghijklmn", 10.0);
        p.pieces.push(positional(TabKind::Center));
        p.pieces.extend(text("xy", 10.0));
        let laid = lines(&p, &METRICS, 200.0, 36.0);
        let ranges: Vec<_> = laid.iter().map(|line| line.pieces.clone()).collect();
        assert_eq!(ranges, [0..14, 14..17]);
        let (origins, _) = laid[1].origins(&p);
        assert_eq!(origins[1], 90.0, "centred on its own line");
        p.pieces[14] = positional(TabKind::Left);
        let (origins, _) = lines(&p, &METRICS, 200.0, 36.0)[1].origins(&p);
        assert_eq!(origins[1], 0.0);
        p.pieces[14] = positional(TabKind::Right);
        p.pieces.extend(text(" z", 10.0));
        p.pieces.extend(text(" wide", 10.0));
        let laid = lines(&p, &METRICS, 200.0, 36.0);
        let (origins, _) = laid[0].origins(&p);
        assert_eq!(laid.len(), 2);
        assert_eq!(origins[15], 160.0, "\"xy z\" ends at the margin");
    }

    #[test]
    fn a_picture_or_tab_not_fitting_after_leading_spaces_starts_the_next_line_below_mode_15() {
        let picture = |width| Piece::Object {
            width,
            height: 20.0,
            object: 0,
        };
        let ranges_in = |compat: Compat, p: &Para| -> Vec<Range<u32>> {
            let lines = lines_in(compat, p, 30.0);
            lines.into_iter().map(|line| line.pieces).collect()
        };
        let ranges = |p: &Para| ranges_in(LEGACY, p);
        let mut p = para(0, 0.0);
        p.pieces = text("x x", 5.0);
        p.pieces[0] = picture(31.0);
        p.pieces[2] = picture(31.0);
        assert_eq!(ranges(&p), [0..1, 1..2, 2..3]);
        p.pieces = text(" x v", 5.0);
        p.pieces[1] = picture(30.0);
        let lines = lines(&p, &METRICS, 30.0, 36.0);
        let ranges_k: Vec<_> = lines.iter().map(|line| line.pieces.clone()).collect();
        assert_eq!(ranges_k, [0..1, 1..3, 3..4]);
        assert!(close(lines[2].start, 0.0));
        p.pieces = text(" \tv", 5.0);
        p.pieces.insert(0, picture(31.0));
        assert_eq!(ranges(&p), [0..1, 1..2, 2..3, 3..4]);
        assert_eq!(ranges_in(MODE_15, &p), [0..3, 3..4]);
        p.pieces = text(" \tv", 5.0);
        assert_eq!(ranges(&p), [0..1, 1..2, 2..3]);
        p.pieces = text("x \tv", 5.0);
        p.pieces[0] = Piece::LineBreak { metric: 0, look: 0 };
        assert_eq!(ranges(&p), [0..1, 1..2, 2..3, 3..4]);
    }

    #[test]
    fn a_custom_tab_stop_past_the_right_indent_holds_below_mode_15_and_to_the_column_in_it() {
        let laid = |compat: Compat, p: &Para| lines_in(compat, p, 30.0);
        let ends_in = |compat: Compat, p: &Para| -> Vec<u32> {
            laid(compat, p)
                .into_iter()
                .map(|line| line.pieces.end)
                .collect()
        };
        let ends = |p: &Para| ends_in(LEGACY, p);
        let tab_to = |compat: Compat, p: &Para| laid(compat, p)[0].tabs[0].to;
        let mut p = para(0, 0.0);
        p.tabs = [stop(40.0, TabKind::Left)].into();
        p.pieces = text("x\tv v v v", 5.0);
        assert_eq!(ends(&p), [9]);
        assert!(close(tab_to(LEGACY, &p), 40.0));
        p.pieces = text(" \tv", 5.0);
        assert_eq!(ends(&p), [3]);
        assert_eq!(ends_in(MODE_15, &p), [1, 2, 3]);
        p.pieces = text("x\tv", 5.0);
        assert_eq!(ends_in(MODE_15, &p), [1, 2, 3]);
        p.pieces = text("\tv", 5.0);
        assert_eq!(ends_in(MODE_15, &p), [1, 2]);
        p.right = 10.0;
        p.tabs = [stop(25.0, TabKind::Left)].into();
        assert_eq!(ends_in(MODE_15, &p), [2]);
        p.right = 0.0;
        p.tabs = [stop(40.0, TabKind::Center)].into();
        assert_eq!(ends_in(MODE_15, &p), [2]);
        assert!(close(tab_to(MODE_15, &p), 25.0));
        assert!(close(tab_to(LEGACY, &p), 37.5));
    }

    #[test]
    fn text_after_a_tab_stop_past_the_right_indent_is_not_justified_and_a_label_keeps_its_tab() {
        let mut p = para(0, 0.0);
        p.align = Align::Both;
        p.tabs = [stop(40.0, TabKind::Left)].into();
        p.pieces = text("\tv v v", 1.0);
        let one = |compat: Compat, p: &Para| {
            let lines = lines_in(compat, p, 30.0);
            assert_eq!(lines.len(), 1);
            lines.into_iter().next().unwrap()
        };
        assert!(!one(LEGACY, &p).justified);
        p.pieces = text("\tv v", 1000.0);
        let ends: Vec<u32> = lines(&p, &METRICS, 30.0, 36.0)
            .into_iter()
            .map(|line| line.pieces.end)
            .collect();
        assert_eq!(ends, [3, 4]);
        p.right = 10.0;
        p.tabs = [stop(25.0, TabKind::Left)].into();
        p.pieces = text("\tv v", 1.0);
        let line = one(MODE_15, &p);
        assert!(!line.justified && close(line.tabs[0].to, 25.0));
        p.pieces = text("\t12", 1.0);
        for (kind, to) in [
            (TabKind::Right, 23.0),
            (TabKind::Center, 24.0),
            (TabKind::Decimal, 23.0),
        ] {
            p.tabs = [stop(25.0, kind)].into();
            assert!(close(one(MODE_15, &p).tabs[0].to, to), "{kind:?}");
        }
        p.right = 0.0;
        p.align = Align::Left;
        p.left = 18.0;
        p.first = -18.0;
        p.tabs = [stop(40.0, TabKind::Left)].into();
        p.pieces = text("\tv", 1.0);
        p.label = Some(Label {
            pieces: Vec::new(),
            width: 5.0,
            space: 0.0,
            tab: true,
            metric: Some(0),
            align: Align::Left,
        });
        let ends: Vec<u32> = lines_in(MODE_15, &p, 30.0)
            .into_iter()
            .map(|line| line.pieces.end)
            .collect();
        assert_eq!(ends, [1, 2]);
    }

    #[test]
    fn the_gap_is_the_larger_spacing_and_contextual_spacing_removes_it() {
        let mut a = para(1, 10.0);
        a.after = 12.0;
        let mut b = para(1, 10.0);
        b.before = 6.0;
        assert_eq!(gap(Some(&a), &b, true), 12.0);
        b.before = 20.0;
        assert_eq!(gap(Some(&a), &b, true), 20.0);
        a.contextual = true;
        b.contextual = true;
        assert_eq!(gap(Some(&a), &b, true), 0.0);
        b.style = "Other".into();
        assert_eq!(gap(Some(&a), &b, true), 20.0);
    }

    #[test]
    fn widow_control_keeps_two_lines_together() {
        let first = para(9 * 5, 18.0);
        let mut second = para(3 * 5, 18.0);
        let blocks = vec![Block::Para(first.clone()), Block::Para(second.clone())];
        let (placed, _) = run(&model(blocks, 120.0));
        assert_eq!(placed[1].page, 1);
        second.widow_control = true;
        let blocks = vec![Block::Para(first), Block::Para(second)];
        let (placed, pages) = run(&model(blocks, 120.0));
        assert_eq!((placed[1].page, pages), (2, 2));
    }

    fn exact(height: f64, words: usize) -> Para {
        Para {
            line: LineSpacing::Exact(height),
            ..para(words, 80.0)
        }
    }

    #[test]
    fn a_line_ending_a_hair_past_the_body_bottom_moves() {
        for (over, pages) in [(-0.0049, 1), (0.000098, 1), (0.000146, 2), (0.0053, 2)] {
            let mut blocks = vec![Block::Para(exact(12.0, 1)); 8];
            blocks.push(Block::Para(exact(4.0 + over, 1)));
            assert_eq!(run(&model(blocks, 120.0)).1, pages, "{over}");
        }
    }

    #[test]
    fn a_heading_moves_with_a_paragraph_ending_a_hair_past_the_body_bottom() {
        for (over, page) in [(-0.0045, 1), (0.0051, 2), (0.01, 2)] {
            let mut blocks = vec![Block::Para(exact(12.0, 1)); 4];
            let mut heading = exact(24.0, 1);
            heading.keep_next = true;
            heading.after = 4.0;
            let mut body = exact(8.0 + over / 3.0, 3);
            body.widow_control = true;
            blocks.extend([Block::Para(heading), Block::Para(body)]);
            let (placed, _) = run(&model(blocks, 120.0));
            assert_eq!(placed[4].page, page, "{over}");
        }
    }

    fn one_row(cell: Para) -> Block {
        Block::Table(Table {
            rows: vec![Row {
                cells: vec![super::super::model::Cell {
                    width: 100.0,
                    blocks: vec![Block::Para(cell)],
                    ..Default::default()
                }],
                ..Row::default()
            }],
            ..Table::default()
        })
    }

    fn row_height(cell: Para) -> f64 {
        let Block::Table(table) = one_row(cell) else {
            unreachable!()
        };
        row_layout(&table, 0, typeset(LEGACY), &mut Merges::default(), 100).height
    }

    #[test]
    fn a_cell_end_drops_the_after_of_a_contextual_paragraph_in_normal() {
        let normal = Para {
            after: 14.0,
            contextual: true,
            in_normal: true,
            ..para(1, 10.0)
        };
        let other = Para {
            in_normal: false,
            ..normal.clone()
        };
        assert_eq!(row_height(other) - row_height(normal), 14.0);
    }

    #[test]
    fn a_row_end_drops_the_before_of_a_contextual_paragraph_in_normal_below_it() {
        let cell = |para: Para| super::super::model::Cell {
            width: 100.0,
            blocks: vec![Block::Para(para)],
            ..Default::default()
        };
        let rows = |para: Para| {
            let row = Row {
                cells: vec![cell(para)],
                ..Row::default()
            };
            Table {
                rows: vec![row; 2],
                ..Table::default()
            }
        };
        let height = |table: &Table, index| {
            row_layout(table, index, typeset(LEGACY), &mut Merges::default(), 100).height
        };
        let normal = Para {
            before: 8.0,
            contextual: true,
            in_normal: true,
            ..para(1, 10.0)
        };
        let table = rows(normal.clone());
        assert_eq!(height(&table, 0) - height(&table, 1), 8.0);
        let table = rows(Para {
            in_normal: false,
            ..normal
        });
        assert_eq!(height(&table, 0), height(&table, 1));
    }

    #[test]
    fn a_list_item_keeps_its_auto_space_after_at_a_cell_end() {
        let auto = Para {
            after_auto: true,
            ..para(1, 10.0)
        };
        let item = Para {
            label: Some(Label::default()),
            ..auto.clone()
        };
        assert_eq!(row_height(item) - row_height(auto), 14.0);
    }

    #[test]
    fn a_kept_paragraph_ending_a_hair_past_the_body_bottom_moves_whole() {
        for (over, page) in [(-0.0002, 1), (0.0002, 2), (0.005, 2)] {
            let mut blocks = vec![Block::Para(exact(12.0, 1)); 7];
            let mut kept = exact(8.0 + over / 2.0, 2);
            kept.keep_lines = true;
            blocks.push(Block::Para(kept));
            let (placed, _) = run(&model(blocks, 120.0));
            assert_eq!(placed[7].page, page, "{over}");
        }
    }

    fn page_of_last(last: Para, room: f64) -> u32 {
        let mut blocks = vec![Block::Para(exact(12.0, 1)); 8];
        blocks.push(Block::Para(last));
        let (placed, _) = run(&model(blocks, 20.0 + 96.0 + room));
        placed[8].page
    }

    #[test]
    fn a_line_below_single_spacing_fits_by_its_scaled_height() {
        for line in [235.0, 200.0] {
            let scaled = 10.0 * line / 240.0;
            let spaced = Para {
                line: LineSpacing::Multiple(line / 240.0),
                before: 0.1,
                ..para(1, 20.0)
            };
            assert_eq!(
                page_of_last(spaced.clone(), 0.1 + scaled + 0.01),
                1,
                "{line}"
            );
            assert_eq!(page_of_last(spaced, 0.1 + scaled - 0.04), 2, "{line}");
        }
    }

    fn bottom_bordered(para: Para) -> Para {
        let border = Border {
            style: BorderStyle::Single,
            width: 0.75,
            space: 1.0,
            colour: Default::default(),
            hairline: false,
        };
        Para {
            borders: Some(Box::new(ParaBorders {
                top: None,
                left: None,
                bottom: Some(border),
                right: None,
                between: None,
            })),
            ..para
        }
    }

    #[test]
    fn a_closing_line_fits_with_its_bottom_border() {
        let empty = bottom_bordered(para(0, 0.0));
        assert_eq!(page_of_last(empty.clone(), 10.0 + 1.74), 2);
        assert_eq!(page_of_last(empty, 10.0 + 1.76), 1);
    }

    #[test]
    fn a_widowed_paragraph_whose_border_does_not_fit_moves_whole() {
        let two_lines = Para {
            widow_control: true,
            ..bottom_bordered(para(2, 80.0))
        };
        assert_eq!(page_of_last(two_lines.clone(), 20.0 + 1.0), 2);
        assert_eq!(page_of_last(two_lines.clone(), 20.0 + 1.76), 1);
        let kept = Para {
            keep_lines: true,
            ..two_lines
        };
        assert_eq!(page_of_last(kept.clone(), 20.0 + 1.0), 2);
        assert_eq!(page_of_last(kept, 20.0 + 1.76), 1);
    }

    #[test]
    fn a_row_ending_a_hair_past_the_body_bottom_moves() {
        for (over, pages) in [(-0.0002, 1), (0.0002, 2), (0.005, 2)] {
            let mut blocks = vec![Block::Para(exact(12.0, 1)); 8];
            blocks.push(one_row(exact(4.0 + over, 1)));
            assert_eq!(run(&model(blocks, 120.0)).1, pages, "{over}");
        }
    }

    #[test]
    fn a_heading_moves_with_a_row_ending_a_hair_past_the_body_bottom() {
        for (over, page) in [(-0.0002, 1), (0.0002, 2), (0.005, 2)] {
            let mut blocks = vec![Block::Para(exact(12.0, 1)); 7];
            let mut heading = exact(12.0, 1);
            heading.keep_next = true;
            blocks.extend([Block::Para(heading), one_row(exact(4.0 + over, 1))]);
            let (placed, _) = run(&model(blocks, 120.0));
            assert_eq!(placed[7].page, page, "{over}");
        }
    }

    #[test]
    fn space_before_is_dropped_at_the_top_of_a_page_but_the_first() {
        let mut p = para(1, 10.0);
        p.before = 30.0;
        let blocks = (0..8).map(|_| Block::Para(p.clone())).collect();
        let (placed, _) = run(&model(blocks, 120.0));
        assert_eq!(placed[0].y, 40.0);
        let top_of_two = placed.iter().find(|p| p.page == 2).unwrap();
        assert_eq!(top_of_two.y, 10.0);
    }

    #[test]
    fn a_left_aligned_line_keeps_its_start_width_and_slack() {
        let mut p = para(10, 18.0);
        p.left = 10.0;
        p.first = 5.0;
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        let geometry: Vec<_> = lines
            .iter()
            .map(|l| (l.pieces.clone(), l.start, l.width, l.slack, l.gaps, l.last))
            .collect();
        assert_eq!(
            geometry,
            [
                (0..20, 15.0, 78.0, 7.0, 3, false),
                (20..40, 10.0, 78.0, 12.0, 3, false),
                (40..49, 10.0, 38.0, 52.0, 1, true),
            ]
        );
        assert!(lines.iter().all(|l| l.baseline == 8.0 && l.tabs.is_empty()));
    }

    #[test]
    fn each_line_rule_places_its_baseline() {
        let mut p = para(2, 10.0);
        let baseline = |p: &Para| {
            let line = lines(p, &METRICS, 100.0, 36.0).remove(0);
            (line.height, line.baseline)
        };
        p.line = LineSpacing::Multiple(1.5);
        assert_eq!(baseline(&p), (15.0, 8.0));
        p.line = LineSpacing::Multiple(0.8);
        assert_eq!(baseline(&p), (8.0, 6.4));
        p.line = LineSpacing::AtLeast(20.0);
        assert_eq!(baseline(&p), (20.0, 18.0));
        p.line = LineSpacing::Exact(5.0);
        assert_eq!(baseline(&p), (5.0, 4.0));
    }

    #[test]
    fn a_multiple_line_takes_the_largest_ascent_of_its_fonts_label_and_objects() {
        let metrics = [(10.0, 8.0), (16.0, 10.0), (14.0, 12.0)]
            .map(|(height, ascent)| Metric { height, ascent });
        let char = |metric| Piece::Char {
            ch: 'x',
            width: 1.0,
            metric,
            look: 0,
            hangs: false,
            ligature: Ligature::None,
        };
        let line = |p: &Para| {
            let line = lines(p, &metrics, 100.0, 36.0).remove(0);
            (line.height, line.baseline, line.below)
        };
        let mut p = Para {
            pieces: vec![char(0), char(1)],
            line: LineSpacing::Multiple(1.5),
            ..Para::default()
        };
        assert_eq!(line(&p), (24.0, 10.0, 6.0));
        p.pieces = vec![char(0)];
        p.label = Some(crate::layout::model::Label {
            pieces: Vec::new(),
            width: 5.0,
            space: 0.0,
            tab: false,
            metric: Some(2),
            align: Align::Left,
        });
        assert_eq!(line(&p), (19.0, 12.0, 2.0));
        p.label = None;
        p.pieces.push(Piece::Object {
            width: 5.0,
            height: 30.0,
            object: 0,
        });
        assert_eq!(line(&p), (37.0, 30.0, 2.0));
    }

    #[test]
    fn an_object_with_only_spaces_on_its_line_is_alone() {
        let metrics = [Metric {
            height: 10.0,
            ascent: 8.0,
        }];
        let object = Piece::Object {
            width: 50.0,
            height: 30.0,
            object: 0,
        };
        let first = |pieces: Vec<Piece>| {
            let p = Para {
                pieces,
                line: LineSpacing::Multiple(1.5),
                ..Para::default()
            };
            let line = lines(&p, &metrics, 100.0, 36.0).remove(0);
            (line.height, line.baseline)
        };
        let alone = (35.0, 30.0);
        assert_eq!(first(vec![object.clone()]), alone);
        let mut spaced = vec![object.clone()];
        spaced.extend(text(" wordwordwordword", 5.0));
        assert_eq!(first(spaced), alone);
        let mut beside = vec![object];
        beside.extend(text(" a", 5.0));
        assert_eq!(first(beside), (37.0, 30.0));
    }

    #[test]
    fn a_justified_line_counts_its_gaps_and_may_overrun() {
        let mut p = para(12, 15.0);
        for piece in &mut p.pieces {
            if let Piece::Char { ch: ' ', width, .. } = piece {
                *width = 2.2;
            }
        }
        p.align = Align::Both;
        let lines = lines_in(MODE_15, &p, 100.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].pieces, 0..30);
        for (line, last) in lines.iter().zip([false, true]) {
            assert_eq!((line.gaps, line.last), (5, last));
            assert!(close(line.width, 101.0), "{}", line.width);
            assert!(close(line.slack, -1.0), "{}", line.slack);
        }
    }

    #[test]
    fn a_right_tab_moves_the_text_after_it_to_the_stop() {
        let p = Para {
            pieces: text("a b\tc d", 5.0),
            tabs: vec![stop(90.0, TabKind::Right)].into(),
            ..Para::default()
        };
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        let line = &lines[0];
        assert_eq!(lines.len(), 1);
        assert_eq!(
            line.tabs,
            [TabPlace {
                piece: 3,
                from: 15.0,
                to: 75.0,
                leader: Leader::None
            }]
        );
        assert_eq!(
            (line.start, line.width, line.slack, line.gaps),
            (0.0, 90.0, 10.0, 1)
        );
    }

    #[test]
    fn a_decimal_tab_ends_the_text_before_the_point_at_the_stop() {
        for (number, to) in [("12.50", 50.0), ("1250", 40.0)] {
            let p = Para {
                pieces: text(&format!("a\t{number}"), 5.0),
                tabs: vec![stop(60.0, TabKind::Decimal)].into(),
                ..Para::default()
            };
            let line = lines(&p, &METRICS, 100.0, 36.0).remove(0);
            assert_eq!(line.tabs[0].to, to, "{number}");
        }
    }

    #[test]
    fn a_list_item_starts_its_text_after_the_label() {
        let p = Para {
            pieces: text("aaaa aaaa aaaa", 5.0),
            left: 18.0,
            first: -18.0,
            label: Some(Label {
                pieces: Vec::new(),
                width: 10.0,
                space: 0.0,
                tab: true,
                metric: Some(0),
                align: Align::Left,
            }),
            ..Para::default()
        };
        let lines = lines(&p, &METRICS, 70.0, 36.0);
        let geometry: Vec<_> = lines
            .iter()
            .map(|l| (l.pieces.clone(), l.start, l.width, l.slack))
            .collect();
        assert_eq!(
            geometry,
            [(0..10, 18.0, 45.0, 7.0), (10..14, 18.0, 20.0, 32.0)]
        );
    }

    #[test]
    fn an_empty_label_at_the_left_indent_takes_no_tab() {
        let starts = [(36.0, 0.0, 36.0), (0.0, 18.0, 36.0), (18.0, -18.0, 18.0)].map(
            |(left, first, start)| {
                let p = Para {
                    pieces: text("aaaa", 5.0),
                    left,
                    first,
                    label: Some(Label {
                        pieces: Vec::new(),
                        width: 0.0,
                        space: 0.0,
                        tab: true,
                        metric: Some(0),
                        align: Align::Left,
                    }),
                    ..Para::default()
                };
                (lines(&p, &METRICS, 200.0, 36.0)[0].start, start)
            },
        );
        for (got, want) in starts {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn a_list_label_beside_an_object_starts_in_the_room_beside_it() {
        let obstacles = [beside::Obstacle::boxed((0.0, 100.0), (-100.0, 50.0))];
        for align in [Align::Left, Align::Right] {
            let p = Para {
                pieces: text("aaaa aaaa", 5.0),
                left: 18.0,
                first: -18.0,
                label: Some(Label {
                    pieces: Vec::new(),
                    width: 10.0,
                    space: 0.0,
                    tab: false,
                    metric: Some(0),
                    align,
                }),
                ..Para::default()
            };
            let mut lanes = Lanes::new(
                &obstacles,
                (0.0, 200.0),
                (0.0, 500.0),
                (0.0, 10.0),
                u64::MAX,
            );
            let laid = lines_from(&p, typeset(LEGACY), 200.0, 0, Some(&mut lanes), u64::MAX);
            assert_eq!(laid[0].label, Some(50.0), "{align:?}");
            assert_eq!(laid[0].start, 60.0, "{align:?}");
        }
    }

    #[test]
    fn a_tab_stop_past_the_room_beside_an_object_wraps() {
        let obstacles = [beside::Obstacle::boxed((0.0, 100.0), (100.0, 300.0))];
        let p = Para {
            pieces: text("aaaa\tbbbb", 5.0),
            tabs: vec![stop(150.0, TabKind::Left)].into(),
            ..Para::default()
        };
        let mut lanes = Lanes::new(
            &obstacles,
            (0.0, 200.0),
            (0.0, 500.0),
            (0.0, 10.0),
            u64::MAX,
        );
        let laid = lines_from(&p, typeset(MODE_15), 200.0, 0, Some(&mut lanes), u64::MAX);
        assert!(laid.iter().all(|l| l.start + l.width <= 100.0), "{laid:?}");
    }

    #[test]
    fn a_line_break_ends_a_line_as_the_paragraph_end_does() {
        let mut p = para(2, 10.0);
        p.pieces.insert(4, Piece::LineBreak { metric: 0, look: 0 });
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        let ends: Vec<_> = lines.iter().map(|l| (l.pieces.clone(), l.last)).collect();
        assert_eq!(ends, [(0..5, true), (5..10, true)]);
    }

    struct Failing {
        fail_at: usize,
        lines: usize,
        pages: u32,
        placed: usize,
    }

    impl Sink for Failing {
        fn page(&mut self, _: &PageStart) -> Result<()> {
            self.pages += 1;
            Ok(())
        }

        fn line(&mut self, _: Point, _: &Para, _: &Line) -> Result<()> {
            self.lines += 1;
            if self.lines == self.fail_at {
                return Err(Error::invalid_argument("sink_failed", "the sink failed"));
            }
            Ok(())
        }

        fn placed(&mut self, _: Placed) -> Result<()> {
            self.placed += 1;
            Ok(())
        }
    }

    #[test]
    fn a_failing_sink_stops_pagination() {
        let blocks = (0..30).map(|_| Block::Para(para(1, 10.0))).collect();
        let model = model(blocks, 120.0);
        let mut sink = Failing {
            fail_at: 15,
            lines: 0,
            pages: 0,
            placed: 0,
        };
        let error = paginate(&model, &Values::default(), &mut sink).unwrap_err();
        assert_eq!(error.reason(), "sink_failed");
        assert_eq!((sink.lines, sink.placed, sink.pages), (15, 15, 2));
        assert_eq!(run(&model).1, 3);
    }

    #[test]
    fn layout_work_has_a_budget() {
        let blocks: Vec<Block> = (0..10).map(|_| Block::Para(para(10, 18.0))).collect();
        let model = model(blocks, 120.0);
        let error = paginate_within(&model, &Values::default(), &mut Vec::new(), 529).unwrap_err();
        assert_eq!(error.reason(), "max_layout_work");
        assert!(paginate_within(&model, &Values::default(), &mut Vec::new(), 530).is_ok());
    }

    #[test]
    fn lines_have_a_budget() {
        let blocks: Vec<Block> = (0..10).map(|_| Block::Para(para(10, 18.0))).collect();
        let mut model = model(blocks, 120.0);
        model.max_lines = 19;
        let error =
            paginate_within(&model, &Values::default(), &mut Vec::new(), 1_000).unwrap_err();
        assert_eq!(error.reason(), "max_layout_lines");
        model.max_lines = 20;
        assert!(paginate_within(&model, &Values::default(), &mut Vec::new(), 1_000).is_ok());
    }

    #[test]
    fn breaking_stops_one_line_past_the_most() {
        let p = para(10, 18.0);
        assert_eq!(lines(&p, &METRICS, 1.0, 36.0).len(), 40);
        assert_eq!(lines_within(&p, typeset(LEGACY), 1.0, 3).len(), 5);
    }

    #[test]
    fn a_first_word_is_measured_no_further_than_past_the_most() {
        let p = para(1, 400.0);
        assert_eq!(first_word(&p.pieces, f64::INFINITY), 400.0);
        assert_eq!(first_word(&p.pieces, 150.0), 200.0);
    }

    #[test]
    fn a_column_counts_its_lines_twice_and_stops_just_past_the_most() {
        let blocks: Vec<Block> = (0..10).map(|_| Block::Para(para(10, 18.0))).collect();
        let column = |most| cell_layout(&blocks, typeset(LEGACY), 1.0, Column::Story, most);
        assert_eq!(column(u64::MAX).work.lines, 800);
        assert_eq!(column(7).work.lines, 10);
        let model = model(Vec::new(), 100.0);
        assert_eq!(story_layout(&blocks, &model, 1.0, 7).work.lines, 10);
    }

    #[test]
    fn a_nested_table_stops_its_rows_and_cells_just_past_the_most() {
        let cell = super::super::model::Cell {
            width: 1.0,
            blocks: vec![Block::Para(para(10, 18.0))],
            ..Default::default()
        };
        let row = Row {
            cells: vec![cell; 10],
            ..Row::default()
        };
        let table = Table {
            rows: vec![row; 10],
            ..Table::default()
        };
        let mut merges = Merges::default();
        let layout = row_layout(&table, 0, typeset(LEGACY), &mut merges, 7);
        assert_eq!(layout.work.lines, 10);
        let blocks = [Block::Table(table)];
        let layout = cell_layout(&blocks, typeset(LEGACY), 100.0, Column::Story, 7);
        assert_eq!(layout.work.lines, 15);
    }

    fn header_table(header_lines: usize, rows: usize) -> Table {
        let cell = |lines: usize| super::super::model::Cell {
            width: 100.0,
            blocks: (0..lines).map(|_| Block::Para(para(1, 10.0))).collect(),
            ..Default::default()
        };
        let mut table = Table {
            rows: vec![Row {
                cells: vec![cell(header_lines)],
                header: true,
                ..Row::default()
            }],
            headers: 1,
            ..Table::default()
        };
        table.rows.extend((0..rows).map(|_| Row {
            cells: vec![cell(1)],
            ..Row::default()
        }));
        table
    }

    #[test]
    fn repeated_header_rows_count_as_work() {
        let need = |table: Table| {
            let model = model(vec![Block::Table(table)], 120.0);
            (1..)
                .find(|budget| {
                    paginate_within(&model, &Values::default(), &mut Vec::new(), *budget).is_ok()
                })
                .unwrap()
        };
        let repeated = header_table(5, 20);
        assert_eq!(
            run(&model(vec![Block::Table(repeated.clone())], 120.0)).1,
            4
        );
        let mut plain = repeated.clone();
        plain.rows[0].header = false;
        plain.headers = 0;
        assert!(need(repeated) - need(plain) >= 3 * (26 + 5 + 1));
    }

    fn long_table(keep_next: bool) -> Table {
        let row = || Row {
            cells: vec![super::super::model::Cell {
                width: 100.0,
                blocks: vec![Block::Para(Para {
                    keep_next,
                    ..para(1, 10.0)
                })],
                ..Default::default()
            }],
            keep_next,
            ..Row::default()
        };
        Table {
            rows: (0..2000).map(|_| row()).collect(),
            ..Table::default()
        }
    }

    #[test]
    fn kept_rows_are_charged_once() {
        let need = |keep_next| {
            let blocks = vec![
                Block::Para(para(1, 10.0)),
                Block::Table(long_table(keep_next)),
            ];
            least_budget(&model(blocks, 120.0))
        };
        let (kept, free) = (need(true), need(false));
        assert!(kept.abs_diff(free) <= 10, "{kept} {free}");
    }

    #[test]
    fn a_kept_heading_measures_kept_rows_to_a_page_only() {
        let heading = Para {
            keep_next: true,
            ..para(1, 10.0)
        };
        let need = |keep_next| {
            let blocks = vec![
                Block::Para(para(1, 10.0)),
                Block::Para(heading.clone()),
                Block::Table(long_table(keep_next)),
            ];
            least_budget(&model(blocks, 120.0))
        };
        let (kept, free) = (need(true), need(false));
        assert!(kept.abs_diff(free) <= 200, "{kept} {free}");
    }

    fn least_budget(model: &Model) -> u64 {
        let fits =
            |budget| paginate_within(model, &Values::default(), &mut Vec::new(), budget).is_ok();
        let (mut low, mut high) = (0, 1 << 24);
        while low < high {
            let mid = (low + high) / 2;
            if fits(mid) { high = mid } else { low = mid + 1 }
        }
        low
    }

    #[test]
    fn a_row_after_a_header_past_the_page_bottom_is_not_split_there() {
        #[derive(Default)]
        struct Slices(Vec<RowSlice>);
        impl Sink for Slices {
            fn row(&mut self, _: Point, _: &Table, _: usize, slice: &RowSlice) -> Result<()> {
                self.0.push(slice.clone());
                Ok(())
            }
        }
        let mut table = header_table(20, 0);
        table.rows.push(Row {
            cells: vec![
                super::super::model::Cell {
                    width: 50.0,
                    ..Default::default()
                },
                super::super::model::Cell {
                    width: 50.0,
                    blocks: vec![Block::Para(para(1, 10.0))],
                    ..Default::default()
                },
            ],
            ..Row::default()
        });
        let mut sink = Slices::default();
        let pages = paginate(
            &model(vec![Block::Table(table)], 120.0),
            &Values::default(),
            &mut sink,
        )
        .unwrap()
        .count;
        assert_eq!(pages, 2);
        assert!(
            sink.0
                .iter()
                .all(|slice| slice.height >= 0.0 && slice.first && slice.last)
        );
    }

    #[test]
    fn a_header_taller_than_the_page_is_not_repeated() {
        let large = model(vec![Block::Table(header_table(3000, 3000))], 120.0);
        assert!(paginate_within(&large, &Values::default(), &mut Vec::new(), 100_000).is_ok());
    }

    #[test]
    fn centred_and_right_aligned_lines_start_where_their_text_does() {
        let mut p = para(2, 10.0);
        let starts: Vec<f64> = [Align::Left, Align::Center, Align::Right, Align::Both]
            .into_iter()
            .map(|align| {
                p.align = align;
                let line = lines(&p, &METRICS, 100.0, 36.0).remove(0);
                assert_eq!((line.width, line.slack), (22.0, 78.0));
                line.start
            })
            .collect();
        assert_eq!(starts, [0.0, 39.0, 78.0, 0.0]);
    }

    #[test]
    fn a_stop_at_the_right_indent_keeps_its_text_and_one_whose_text_does_not_fit_moves_on() {
        let laid = |compat: Compat, p: &Para| -> Vec<(Range<u32>, Option<f64>)> {
            lines_in(compat, p, 100.0)
                .into_iter()
                .map(|line| (line.pieces, line.tabs.first().map(|tab| tab.to)))
                .collect()
        };
        let heading = "a".repeat(19);
        let mut p = para(0, 0.0);
        p.pieces = text(&format!("{heading}\t12"), 5.0);
        for kind in [TabKind::Right, TabKind::Left, TabKind::Center] {
            p.tabs = [stop(100.0, kind)].into();
            let to = if kind == TabKind::Left { 100.0 } else { 95.0 };
            assert_eq!(laid(LEGACY, &p), [(0..22, Some(to))], "{kind:?}");
        }
        for (kind, to) in [(TabKind::Right, 90.0), (TabKind::Center, 90.0)] {
            p.tabs = [stop(100.0, kind)].into();
            assert_eq!(
                laid(MODE_15, &p),
                [(0..19, None), (19..22, Some(to))],
                "{kind:?}"
            );
        }
        p.tabs = [stop(100.0, TabKind::Left)].into();
        assert_eq!(
            laid(MODE_15, &p),
            [(0..19, None), (19..20, Some(100.0)), (20..22, None)]
        );
        p.pieces = text(&format!("{heading}\t12.5"), 5.0);
        p.tabs = [stop(100.0, TabKind::Decimal)].into();
        assert_eq!(laid(MODE_15, &p), [(0..19, None), (19..24, Some(80.0))]);
        p.pieces = text(&format!("{heading}\t12"), 5.0);
        p.tabs = [stop(98.0, TabKind::Right)].into();
        assert_eq!(laid(LEGACY, &p), [(0..19, None), (19..22, Some(88.0))]);
        p.tabs = [].into();
        p.pieces = text(&format!("{}\tbbbbbbb", "a".repeat(13)), 5.0);
        assert_eq!(laid(LEGACY, &p), [(0..13, None), (13..21, Some(36.0))]);
        p.right = 10.0;
        p.pieces = text(&format!("{}\t12", "a".repeat(17)), 5.0);
        p.tabs = [stop(90.0, TabKind::Right)].into();
        for compat in [LEGACY, MODE_15] {
            assert_eq!(laid(compat, &p), [(0..20, Some(85.0))], "{compat:?}");
        }
    }

    #[test]
    fn a_label_only_line_leaves_room_for_the_descent() {
        let p = Para {
            label: Some(Label {
                pieces: Vec::new(),
                width: 5.0,
                space: 0.0,
                tab: false,
                metric: Some(0),
                align: Align::Left,
            }),
            ..Para::default()
        };
        let line = lines(&p, &METRICS, 100.0, 36.0).remove(0);
        assert_eq!(line.baseline, line.height - 2.0);
    }

    #[test]
    fn a_right_tab_past_the_margin_ends_its_text_at_the_margin_in_mode_15() {
        let p = Para {
            pieces: text("a\tbb", 5.0),
            tabs: vec![stop(150.0, TabKind::Right)].into(),
            ..Para::default()
        };
        let lines_to = |compat: Compat| {
            let lines = lines_in(compat, &p, 100.0);
            (lines.len(), lines[0].tabs[0].to)
        };
        assert_eq!(lines_to(MODE_15), (1, 90.0));
        assert_eq!(lines_to(LEGACY), (1, 140.0));
    }

    #[test]
    fn a_centred_label_is_centred_with_its_suffix_space() {
        let p = Para {
            pieces: text("a", 5.0),
            left: 20.0,
            first: -10.0,
            label: Some(Label {
                pieces: Vec::new(),
                width: 10.0,
                space: 4.0,
                tab: false,
                metric: Some(0),
                align: Align::Center,
            }),
            ..Para::default()
        };
        let line = lines(&p, &METRICS, 100.0, 36.0).remove(0);
        assert_eq!((line.label, line.start), (Some(3.0), 17.0));
    }

    #[test]
    fn a_left_tab_past_the_margin_ends_its_line_with_no_width() {
        let p = Para {
            pieces: text("aaaa\tb", 24.0),
            ..Para::default()
        };
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0].tabs,
            [TabPlace {
                piece: 4,
                from: 96.0,
                to: 96.0,
                leader: Leader::None
            }]
        );
        assert_eq!((lines[0].pieces.clone(), lines[0].width), (0..5, 96.0));
    }

    #[test]
    fn spaces_before_the_first_word_after_a_tab_do_not_shrink() {
        let mut pieces = text("\t  ", 10.0);
        pieces.extend(text("aaaaaaaaa", 5.0));
        let p = Para {
            pieces,
            align: Align::Both,
            ..Para::default()
        };
        let lines = lines(&p, &METRICS, 100.0, 36.0);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].pieces.clone(), lines[0].gaps), (0..3, 0));
    }

    #[test]
    fn a_merge_leaves_its_first_row_one_line_and_grows_only_its_last() {
        let cell = |vmerge: u8, column: usize, lines: usize| super::super::model::Cell {
            width: 50.0,
            blocks: (0..lines).map(|_| Block::Para(para(1, 10.0))).collect(),
            vmerge,
            column,
            ..Default::default()
        };
        let row = |cells| Row {
            cells,
            ..Row::default()
        };
        let heights = row_heights(vec![
            row(vec![cell(1, 0, 5), cell(0, 1, 1)]),
            row(vec![cell(2, 0, 0), cell(0, 1, 1)]),
            row(vec![cell(2, 0, 0), cell(0, 1, 1)]),
        ]);
        let line = heights[0];
        assert!(line > 0.0);
        assert!(
            close(heights[1], line) && close(heights[2], 3.0 * line),
            "{heights:?}"
        );
    }

    #[derive(Default)]
    struct Drawing {
        page: u32,
        rows: Vec<(u32, f64)>,
        lines: Vec<(u32, f64)>,
    }

    impl Sink for Drawing {
        fn page(&mut self, page: &PageStart) -> Result<()> {
            self.page = page.number;
            Ok(())
        }
        fn row(&mut self, _: Point, _: &Table, _: usize, slice: &RowSlice) -> Result<()> {
            self.rows.push((self.page, slice.height));
            Ok(())
        }
        fn line(&mut self, at: Point, _: &Para, _: &Line) -> Result<()> {
            self.lines.push((self.page, at.y));
            Ok(())
        }
    }

    fn drawn_after(lines_before: usize, rows: Vec<Row>, page_height: f64) -> Drawing {
        let mut blocks: Vec<Block> = (0..lines_before)
            .map(|_| Block::Para(para(1, 10.0)))
            .collect();
        blocks.push(Block::Table(Table {
            rows,
            ..Table::default()
        }));
        let mut sink = Drawing::default();
        paginate(&model(blocks, page_height), &Values::default(), &mut sink).unwrap();
        sink
    }

    fn row_heights(rows: Vec<Row>) -> Vec<f64> {
        let drawing = drawn_after(0, rows, 500.0);
        drawing.rows.into_iter().map(|(_, height)| height).collect()
    }

    fn margined(
        lines: usize,
        [top, bottom]: [f64; 2],
        vmerge: u8,
        column: usize,
    ) -> super::super::model::Cell {
        super::super::model::Cell {
            width: 50.0,
            margins: [top, bottom, 0.0, 0.0],
            blocks: (0..lines).map(|_| Block::Para(para(1, 10.0))).collect(),
            vmerge,
            column,
            ..Default::default()
        }
    }

    fn one_cell_row(height: Option<(f64, bool)>, lines: usize, margins: [f64; 2]) -> f64 {
        let row = Row {
            cells: vec![margined(lines, margins, 0, 0)],
            height,
            ..Row::default()
        };
        row_heights(vec![row])[0]
    }

    #[test]
    fn an_at_least_height_bounds_the_content_and_the_cell_margins_go_outside_it() {
        let least = Some((42.5, false));
        assert!(close(one_cell_row(least, 2, [0.0, 8.5]), 51.0));
        assert!(close(one_cell_row(least, 2, [8.5, 0.0]), 51.0));
        assert!(close(one_cell_row(least, 2, [8.5, 8.5]), 59.5));
        assert!(close(one_cell_row(least, 2, [0.0, 0.0]), 42.5));
        assert!(close(one_cell_row(None, 2, [0.0, 8.5]), 28.5));
        assert!(close(one_cell_row(least, 5, [0.0, 8.5]), 58.5));
    }

    #[test]
    fn an_exact_height_keeps_the_top_margin_inside_it_and_the_bottom_margin_below_it() {
        let exact = Some((42.5, true));
        assert!(close(one_cell_row(exact, 2, [0.0, 8.5]), 51.0));
        assert!(close(one_cell_row(exact, 2, [8.5, 0.0]), 42.5));
        assert!(close(one_cell_row(exact, 5, [8.5, 8.5]), 51.0));
    }

    #[test]
    fn an_exact_row_that_does_not_fit_moves_whole() {
        let row = Row {
            cells: vec![margined(5, [0.0, 10.0], 0, 0)],
            height: Some((50.0, true)),
            ..Row::default()
        };
        let drawing = drawn_after(4, vec![row], 115.0);
        assert_eq!(drawing.rows, [(2, 60.0)]);
    }

    #[test]
    fn a_nested_exact_row_that_does_not_fit_moves_whole() {
        let exact = || Row {
            cells: vec![margined(2, [0.0, 0.0], 0, 0)],
            height: Some((30.0, true)),
            ..Row::default()
        };
        let mut outer = margined(0, [0.0, 0.0], 0, 0);
        outer.blocks = vec![Block::Table(Table {
            rows: vec![exact(), exact()],
            ..Table::default()
        })];
        let row = Row {
            cells: vec![outer],
            ..Row::default()
        };
        let drawing = drawn_after(4, vec![row], 115.0);
        let next_page = drawing.lines.iter().filter(|(page, _)| *page == 2);
        assert_eq!(next_page.count(), 2, "{:?}", drawing.lines);
    }

    #[test]
    fn each_row_of_a_merge_holds_its_at_least_height_inside_its_margins() {
        let row = |vmerge, lines| Row {
            cells: vec![
                margined(lines, [0.0, 8.5], vmerge, 0),
                margined(1, [0.0, 8.5], 0, 1),
            ],
            height: Some((30.0, false)),
            ..Row::default()
        };
        let heights = row_heights(vec![row(1, 1), row(2, 0)]);
        assert!(
            heights.iter().all(|height| close(*height, 38.5)),
            "{heights:?}"
        );
        let heights = row_heights(vec![row(1, 8), row(2, 0)]);
        assert!(
            close(heights[0], 38.5) && close(heights[1], 50.0),
            "{heights:?}"
        );
    }

    #[test]
    fn a_bottom_aligned_merge_sits_on_its_last_row_s_bottom_margin() {
        let row = |vmerge, lines, bottom| {
            let mut merged = margined(lines, [0.0, bottom], vmerge, 0);
            merged.valign = VAlign::Bottom;
            Row {
                cells: vec![merged, margined(1, [0.0, bottom], 0, 1)],
                height: Some((30.0, false)),
                ..Row::default()
            }
        };
        let drawing = drawn_after(0, vec![row(1, 1, 0.0), row(2, 0, 8.5)], 500.0);
        let lowest = drawing.lines.iter().map(|(_, y)| *y).fold(0.0, f64::max);
        assert!(close(lowest, 10.0 + 68.5 - 8.5 - 10.0), "{lowest}");
    }

    fn splittable(height: f64, lines: usize) -> Row {
        Row {
            cells: vec![margined(lines, [0.0, 10.0], 0, 0)],
            height: Some((height, false)),
            ..Row::default()
        }
    }

    #[test]
    fn a_row_whose_height_fits_but_not_with_its_margins_moves_whole() {
        let drawing = drawn_after(4, vec![splittable(50.0, 5)], 115.0);
        assert_eq!(drawing.rows, [(2, 60.0)]);
    }

    #[test]
    fn a_split_row_s_last_part_holds_its_height_inside_its_margins() {
        let drawing = drawn_after(4, vec![splittable(40.0, 6)], 115.0);
        assert_eq!(drawing.rows.len(), 2, "{:?}", drawing.rows);
        assert_eq!(drawing.rows[0].0, 1);
        assert_eq!(drawing.rows[1], (2, 50.0));
    }

    #[test]
    fn lines_in_table_cells_are_drawn_inside_their_cells() {
        #[derive(Default)]
        struct Lines(Vec<(u32, Point)>, u32);
        impl Sink for Lines {
            fn page(&mut self, page: &PageStart) -> Result<()> {
                self.1 = page.number;
                Ok(())
            }
            fn line(&mut self, at: Point, _: &Para, line: &Line) -> Result<()> {
                self.0.push((
                    self.1,
                    Point {
                        x: at.x + line.start,
                        y: at.y,
                    },
                ));
                Ok(())
            }
        }
        let cell = |words| super::super::model::Cell {
            width: 50.0,
            margins: [1.0, 1.0, 5.0, 5.0],
            blocks: vec![Block::Para(para(words, 10.0))],
            ..Default::default()
        };
        let row = Row {
            cells: vec![cell(1), cell(36)],
            ..Row::default()
        };
        let mut blocks: Vec<Block> = (0..8).map(|_| Block::Para(para(1, 10.0))).collect();
        blocks.push(Block::Table(Table {
            rows: vec![row],
            ..Table::default()
        }));
        let mut sink = Lines::default();
        paginate(&model(blocks, 120.0), &Values::default(), &mut sink).unwrap();
        let cells = &sink.0[8..];
        assert_eq!(cells.len(), 13);
        assert_eq!((cells[0].0, cells[0].1), (1, Point { x: 15.0, y: 91.0 }));
        assert_eq!((cells[1].0, cells[1].1), (1, Point { x: 65.0, y: 91.0 }));
        assert_eq!((cells[2].0, cells[2].1), (2, Point { x: 65.0, y: 11.0 }));
    }

    fn punctuated(text: &str, align: Align) -> Para {
        let pieces = text
            .chars()
            .map(|ch| {
                let (width, hangs) = match ch {
                    '\t' => {
                        return Piece::Tab {
                            metric: 0,
                            look: 0,
                            positional: None,
                        };
                    }
                    '\n' => return Piece::LineBreak { metric: 0, look: 0 },
                    'x' => (2.5, false),
                    'W' => (10.0, false),
                    ' ' => (4.0, false),
                    ',' | '.' | ')' => (3.0, true),
                    _ => (3.0, false),
                };
                Piece::Char {
                    ch,
                    width,
                    metric: 0,
                    look: 0,
                    hangs,
                    ligature: Ligature::None,
                }
            })
            .collect();
        Para {
            pieces,
            align,
            overflow_punct: true,
            style: "Normal".into(),
            ..Para::default()
        }
    }

    fn first_line_ends(compat: Compat, para: &Para, width: f64) -> u32 {
        lines_in(compat, para, width)[0].pieces.end
    }

    const MODE_14: Compat = Compat {
        mode: Some(14),
        ..LEGACY
    };

    #[test]
    fn a_closing_mark_hangs_past_the_margin_when_the_word_before_it_fits() {
        let p = punctuated("xxxx xxxx, xxxx", Align::Left);
        for compat in [LEGACY, MODE_14] {
            let line = &lines_in(compat, &p, 24.1)[0];
            assert_eq!(line.pieces.end, 11);
            assert!(close(line.width, 27.0), "{}", line.width);
            assert!(close(line.slack, 0.1), "{}", line.slack);
        }
    }

    #[test]
    fn a_closing_mark_does_not_carry_a_word_that_is_already_past_the_margin() {
        let p = punctuated("xxxx xxxx, xxxx", Align::Left);
        assert_eq!(first_line_ends(LEGACY, &p, 23.9), 5);
    }

    #[test]
    fn only_a_single_mark_before_a_space_or_the_paragraph_end_hangs() {
        for text in ["xxxx xxxx.) xxxx", "xxxx xxxx,x xxxx", "xxxx xxxx\" xxxx"] {
            assert_eq!(
                first_line_ends(LEGACY, &punctuated(text, Align::Left), 24.1),
                5
            );
        }
        let end = lines_in(LEGACY, &punctuated("xxxx xxxx.", Align::Left), 24.1);
        assert_eq!(end.len(), 1);
    }

    #[test]
    fn overflow_punct_off_or_a_mode_15_unjustified_paragraph_keeps_marks_inside() {
        let mut off = punctuated("xxxx xxxx, xxxx", Align::Left);
        off.overflow_punct = false;
        assert_eq!(first_line_ends(LEGACY, &off, 24.1), 5);
        for align in [Align::Left, Align::Center, Align::Right] {
            let p = punctuated("xxxx xxxx, xxxx", align);
            assert_eq!(first_line_ends(MODE_15, &p, 24.1), 5);
        }
    }

    #[test]
    fn a_line_with_a_hanging_mark_is_spread_to_the_margin_and_the_mark_drawn_past_it() {
        for align in [Align::Left, Align::Center, Align::Right, Align::Both] {
            let p = punctuated("xxxx xxxx, xxxx", align);
            let line = &lines_in(LEGACY, &p, 24.1)[0];
            let (origins, _) = line.origins(&p);
            assert!(line.justified && close(line.start, 0.0), "{align:?}");
            assert!(close(origins[9], 24.1), "{align:?}: {}", origins[9]);
        }
    }

    #[test]
    fn a_mode_15_justified_mark_is_compressed_inside_the_margin_until_it_no_longer_fits() {
        let words = "xxxx ".repeat(11) + "WWWW";
        let bare = punctuated(&format!("{words} xxxx"), Align::Both);
        let marked = punctuated(&format!("{words}) xxxx"), Align::Both);
        assert_eq!(first_line_ends(MODE_15, &bare, 184.0), 60);
        for (width, mark_end) in [(186.0, 186.0), (184.0, 187.0)] {
            let line = &lines_in(MODE_15, &marked, width)[0];
            let (origins, _) = line.origins(&marked);
            assert_eq!(line.pieces.end, 61);
            assert!(
                close(origins[59] + 3.0, mark_end),
                "{width}: {}",
                origins[59]
            );
        }
        let mut plain = marked.clone();
        plain.overflow_punct = false;
        assert_eq!(first_line_ends(MODE_15, &plain, 184.0), 55);
    }

    #[test]
    fn a_mark_before_a_tab_hangs_and_the_tab_starts_the_next_line() {
        let p = punctuated("xxxx xxxx,\txxxx", Align::Left);
        let lines = lines_in(LEGACY, &p, 24.1);
        assert_eq!(lines[0].pieces, 0..10);
        assert!(close(lines[0].width, 27.0), "{}", lines[0].width);
        assert_eq!(lines[1].pieces.start, 10);
        assert_eq!(lines[1].tabs.first().map(|tab| tab.piece), Some(10));
    }

    #[test]
    fn a_mark_before_a_line_break_hangs() {
        let p = punctuated("xxxx xxxx,\nxxxx", Align::Left);
        let lines = lines_in(LEGACY, &p, 24.1);
        assert_eq!(lines[0].pieces, 0..11);
        assert!(close(lines[0].width, 27.0), "{}", lines[0].width);
        assert_eq!(lines.len(), 2);
    }
}
