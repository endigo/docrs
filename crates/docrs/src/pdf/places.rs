use std::collections::{HashMap, HashSet};

use super::nav::{LinkId, Navigation, Rect};
use crate::layout::flow::{Line, Point};
use crate::layout::model::{Align, Model, Para, Piece, SOFT_HYPHEN, StoryId};
use crate::xml::NodeId;

const LINK_MARGIN: f64 = 2.16;

#[derive(Default)]
pub(super) struct Places {
    links: bool,
    outline: bool,
    pub(super) navigation: Navigation,
    occurrences: HashMap<(ParaKey, u32), LinkId>,
    counts: HashMap<ParaKey, LinkCount>,
    lines: usize,
    outlined: HashSet<*const Para>,
}

#[derive(Clone, Copy, Default)]
struct LinkCount {
    piece: u32,
    starts: u32,
    last: Option<u32>,
}

impl LinkCount {
    fn step(&mut self, link: Option<u32>) {
        if link.is_some() && link != self.last {
            self.starts += 1;
        }
        self.last = link;
        self.piece += 1;
    }
}

type ParaKey = (StoryId, Option<NodeId>);

pub(super) struct Painted<'a> {
    pub page: usize,
    pub height: f64,
    pub at: Point,
    pub para: &'a Para,
    pub line: &'a Line,
}

impl Places {
    pub(super) fn new(links: bool, outline: bool) -> Places {
        Places {
            links,
            outline,
            ..Places::default()
        }
    }

    pub(super) fn first_page(&mut self, left: f64, top: f64) {
        if self.links {
            self.navigation.text_area(left, top);
        }
    }

    pub(super) fn line(&mut self, model: &Model, painted: &Painted) {
        if self.links {
            self.links(model, painted);
            self.bookmarks(painted);
        }
        if self.outline {
            self.heading(painted);
        }
        self.lines += 1;
    }

    fn links(&mut self, model: &Model, painted: &Painted) {
        let Painted { para, line, .. } = *painted;
        let (origins, _) = line.origins(para);
        let first = line.pieces.start;
        let pieces = line.drawn(para);
        let drawn = pieces.iter().rposition(|piece| match piece {
            Piece::Char { ch, .. } => *ch != ' ',
            Piece::Tab { .. } | Piece::Object { .. } | Piece::NoteRef { .. } => true,
            Piece::LineBreak { .. }
            | Piece::PageBreak
            | Piece::SoftHyphen { .. }
            | Piece::Separator { .. } => false,
        });
        let key = (para.story, para.node);
        let mut count = self.count_to(model, para, first);
        let mut parts: Vec<(LinkId, u32, f64, f64)> = Vec::new();
        for (at, piece) in pieces.iter().enumerate() {
            let link = link_of(model, piece);
            count.step(link);
            let Some(link) = link else {
                continue;
            };
            let next = LinkId(self.occurrences.len());
            let id = *self.occurrences.entry((key, count.starts)).or_insert(next);
            let end = match piece_end(line, &origins, first, at, piece) {
                Some(end) if drawn.is_some_and(|last| at <= last) => end,
                _ => continue,
            };
            match parts.last_mut() {
                Some(part) if part.0 == id => part.3 = end,
                _ => parts.push((id, link, origins[at], end)),
            }
        }
        self.counts.insert(key, count);
        let continued = continued_link(model, para, line);
        let top = painted.height - painted.at.y;
        let after = if line.pieces.end as usize >= para.pieces.len() {
            para.after_spacing()
        } else {
            0.0
        };
        let count = parts.len();
        for (index, (id, link, from, to)) in parts.into_iter().enumerate() {
            let to = if index + 1 == count && continued == Some(link) {
                text_right(para, line)
            } else {
                to
            };
            let rect = Rect {
                left: painted.at.x + from - LINK_MARGIN,
                bottom: top - line.height - after,
                right: painted.at.x + to + LINK_MARGIN,
                top,
            };
            self.navigation.model_link(
                id,
                painted.page,
                self.lines,
                rect,
                link,
                &model.links[link as usize],
            );
        }
    }

    fn count_to(&self, model: &Model, para: &Para, piece: u32) -> LinkCount {
        let mut count = self
            .counts
            .get(&(para.story, para.node))
            .copied()
            .filter(|count| count.piece <= piece)
            .unwrap_or_default();
        let skipped = para.pieces.get(count.piece as usize..piece as usize);
        for skipped in skipped.unwrap_or_default() {
            count.step(link_of(model, skipped));
        }
        count
    }

    fn bookmarks(&mut self, painted: &Painted) {
        let Painted { para, line, .. } = *painted;
        let last = line.pieces.end as usize >= para.pieces.len();
        let left = painted.at.x + line.label.unwrap_or(line.start);
        let top = painted.height - painted.at.y;
        for bookmark in &para.bookmarks {
            if line.pieces.contains(&bookmark.piece) || (last && bookmark.piece >= line.pieces.end)
            {
                self.navigation
                    .destination(&bookmark.name, painted.page, left, top);
            }
        }
    }

    fn heading(&mut self, painted: &Painted) {
        let Painted { para, line, .. } = *painted;
        let Some(level) = para.outline else {
            return;
        };
        if para.story != StoryId::Body
            || line.pieces.start != 0
            || !self.outlined.insert(para as *const Para)
        {
            return;
        }
        let top = painted.height - painted.at.y;
        self.navigation
            .heading(level + 1, &title(para), painted.page, top);
    }
}

fn continued_link(model: &Model, para: &Para, line: &Line) -> Option<u32> {
    let end = line.pieces.end as usize;
    let last = link_of(model, para.pieces.get(end.checked_sub(1)?)?)?;
    let next = link_of(model, para.pieces.get(end)?)?;
    (last == next).then_some(last)
}

fn text_right(para: &Para, line: &Line) -> f64 {
    let before = match para.align {
        Align::Center => line.slack / 2.0,
        Align::Right => line.slack,
        _ => 0.0,
    };
    line.start + line.width + line.slack - before
}

fn link_of(model: &Model, piece: &Piece) -> Option<u32> {
    match piece {
        Piece::Char { look, .. }
        | Piece::Tab { look, .. }
        | Piece::LineBreak { look, .. }
        | Piece::SoftHyphen { look, .. }
        | Piece::NoteRef { look, .. } => model.looks[*look as usize].link,
        Piece::PageBreak | Piece::Separator { .. } | Piece::Object { .. } => None,
    }
}

fn piece_end(line: &Line, origins: &[f64], first: u32, at: usize, piece: &Piece) -> Option<f64> {
    Some(match piece {
        Piece::Char { width, .. } | Piece::NoteRef { width, .. } => origins[at] + width,
        Piece::Tab { .. } => line
            .tabs
            .iter()
            .find(|tab| tab.piece == first + at as u32)
            .map_or(origins[at], |tab| tab.to),
        _ => return None,
    })
}

fn title(para: &Para) -> String {
    let text = |pieces: &[Piece]| -> String {
        pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Char { ch, .. } => Some(*ch).filter(|ch| *ch != SOFT_HYPHEN),
                Piece::NoteRef { .. } | Piece::Separator { .. } | Piece::SoftHyphen { .. } => None,
                _ => Some(' '),
            })
            .collect()
    };
    match &para.label {
        Some(label) => format!("{} {}", text(&label.pieces), text(&para.pieces)),
        None => text(&para.pieces),
    }
}
