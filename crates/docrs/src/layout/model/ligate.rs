use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use super::build::Measurer;
use super::look::Appearance;
use super::{Colour, Ligature, Piece, Strike};
use crate::layout::fonts::Kerning;
use crate::layout::gsub::{Cluster, LIGATURE};

#[derive(Debug, Clone)]
pub(crate) struct Ligating {
    pub(super) piece: u32,
    pub(super) ch: char,
    pub(super) width: f64,
    pub(super) shape: u32,
    pub(super) kern: Option<Kerning>,
}

#[derive(Default)]
pub(super) struct Shapes {
    index: HashMap<(Appearance, u8, Option<Rc<str>>), u32>,
    measurers: Vec<Measurer>,
}

impl Shapes {
    pub(super) fn shape(
        &mut self,
        look: Appearance,
        measurer: &Measurer,
        lang: Option<Rc<str>>,
    ) -> u32 {
        let shaped = Appearance {
            colour: Colour::default(),
            underline: None,
            strike: Strike::None,
            highlight: None,
            shade: None,
            rise: 0.0,
            ..look
        };
        let key = (shaped, measurer.ligatures(), lang);
        let next = self.measurers.len() as u32;
        *self.index.entry(key).or_insert_with(|| {
            self.measurers.push(measurer.clone());
            next
        })
    }
}

pub(super) fn ligate(pieces: &mut [Piece], run: &[Ligating], shapes: &Shapes) {
    for group in run.chunk_by(|a, b| a.piece + 1 == b.piece && a.shape == b.shape) {
        ligate_alike(pieces, group, &shapes.measurers[group[0].shape as usize]);
    }
}

pub(super) fn ligate_pen(pieces: &mut [Piece], measurer: &Measurer, look: u32) {
    if measurer.ligatures() == 0 {
        return;
    }
    let run: Vec<Ligating> = pieces
        .iter()
        .enumerate()
        .filter_map(|(at, piece)| match piece {
            Piece::Char {
                ch,
                width,
                look: drawn,
                ..
            } if *drawn == look => Some(Ligating {
                piece: at as u32,
                ch: *ch,
                width: *width,
                shape: 0,
                kern: None,
            }),
            _ => None,
        })
        .collect();
    for group in run.chunk_by(|a, b| a.piece + 1 == b.piece) {
        ligate_alike(pieces, group, measurer);
    }
}

pub(super) fn edges(
    ligating: &[Ligating],
    shape: Option<u32>,
    span: Range<u32>,
    fields: &[Range<u32>],
) -> [Vec<Ligating>; 2] {
    let Some(shape) = shape else {
        return Default::default();
    };
    let in_field = |piece: u32| {
        let at = fields.partition_point(|f| f.start <= piece);
        at > 0 && fields[at - 1].contains(&piece)
    };
    let free = |l: &Ligating| l.shape == shape && !in_field(l.piece);
    let word = |l: &&Ligating, ends: &mut bool| {
        let take = !*ends;
        *ends = l.ch.is_whitespace();
        take
    };
    let at = ligating.partition_point(|l| l.piece < span.start);
    let mut ends = false;
    let mut before: Vec<Ligating> = ligating[..at]
        .iter()
        .rev()
        .zip((0..span.start).rev())
        .take_while(|(l, piece)| l.piece == *piece && free(l))
        .map(|(l, _)| l)
        .take_while(|l| word(l, &mut ends))
        .cloned()
        .collect();
    before.reverse();
    let at = ligating.partition_point(|l| l.piece < span.end);
    let mut ends = false;
    let after = ligating[at..]
        .iter()
        .zip(span.end..)
        .take_while(|(l, piece)| l.piece == *piece && free(l))
        .map(|(l, _)| l)
        .take_while(|l| word(l, &mut ends))
        .cloned()
        .collect();
    [before, after]
}

pub(super) fn ligate_edges(
    pieces: &mut [Piece],
    shown: Range<usize>,
    [before, after]: &[Vec<Ligating>; 2],
    measurer: &Measurer,
    look: u32,
) {
    let from = shown.start.saturating_sub(before.len());
    let shown_end = shown.end;
    let at = |offset: usize, l: &Ligating| Ligating {
        piece: offset as u32,
        ..l.clone()
    };
    let mut run: Vec<Ligating> = before[before.len() - (shown.start - from)..]
        .iter()
        .enumerate()
        .map(|(k, l)| at(from + k, l))
        .collect();
    run.extend(shown.filter_map(|piece| match &pieces[piece] {
        Piece::Char {
            ch,
            width,
            look: drawn,
            ..
        } if *drawn == look => Some(Ligating {
            piece: piece as u32,
            ch: *ch,
            width: *width,
            shape: 0,
            kern: None,
        }),
        _ => None,
    }));
    let room = pieces.len() - shown_end;
    run.extend(after.iter().take(room).enumerate().map(|(k, l)| Ligating {
        kern: l.kern.filter(|_| k > 0),
        ..at(shown_end + k, l)
    }));
    let last = run
        .last()
        .map(|l| (l.piece as usize, pieces[l.piece as usize].clone()));
    for (k, l) in run.iter().enumerate() {
        let next = run.get(k + 1).filter(|next| next.piece == l.piece + 1);
        if let Piece::Char {
            width, ligature, ..
        } = &mut pieces[l.piece as usize]
            && !matches!(ligature, Ligature::None)
        {
            let face = measurer.face(l.ch);
            let kern = next.map_or(0.0, |next| {
                let key = |ch| face.shown_as(ch) as u32;
                measurer.kern_keys(face, key(l.ch), key(next.ch), next.kern)
            });
            (*width, *ligature) = (l.width + kern, Ligature::None);
        }
    }
    for group in run.chunk_by(|a, b| a.piece + 1 == b.piece) {
        ligate_alike(pieces, group, measurer);
    }
    if let Some((piece, before)) = last
        && let (
            Piece::Char {
                ligature: Ligature::None,
                ..
            },
            Piece::Char {
                ligature: Ligature::None,
                ..
            },
        ) = (&pieces[piece], &before)
    {
        pieces[piece] = before;
    }
}

fn ligate_alike(pieces: &mut [Piece], run: &[Ligating], measurer: &Measurer) {
    for same_face in run.chunk_by(|a, b| Arc::ptr_eq(measurer.face(a.ch), measurer.face(b.ch))) {
        ligate_face(pieces, same_face, measurer);
    }
}

fn ligate_face(pieces: &mut [Piece], run: &[Ligating], measurer: &Measurer) {
    let face = measurer.face(run[0].ch);
    let keys: Vec<u32> = run.iter().map(|c| face.shown_as(c.ch) as u32).collect();
    let Some(clusters) = face.ligate(measurer.ligatures(), &keys) else {
        return;
    };
    let mut at = 0;
    for (index, cluster) in clusters.iter().enumerate() {
        let first = &run[at];
        let kern = clusters.get(index + 1).zip(run.get(at + cluster.chars));
        let kern = kern.map_or(0.0, |(next, after)| {
            measurer.kern_keys(face, cluster.key, next.key, after.kern)
        });
        let width = match cluster.key {
            key if key >= LIGATURE => measurer.key_width(face, key),
            _ => first.width,
        };
        for (k, member) in run[at..at + cluster.chars].iter().enumerate() {
            set(&mut pieces[member.piece as usize], k, cluster, width + kern);
        }
        at += cluster.chars;
    }
}

fn set(piece: &mut Piece, member: usize, cluster: &Cluster, head: f64) {
    let Piece::Char {
        width, ligature, ..
    } = piece
    else {
        return;
    };
    let ligated = cluster.key >= LIGATURE;
    (*width, *ligature) = match member {
        0 if ligated => (head, Ligature::Head((cluster.key - LIGATURE) as u16)),
        0 => (head, Ligature::None),
        _ => (0.0, Ligature::Tail),
    };
}
