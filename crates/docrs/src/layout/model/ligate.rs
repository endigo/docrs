use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::build::Measurer;
use super::look::Appearance;
use super::{Colour, Ligature, Piece, Strike};
use crate::layout::fonts::Kerning;
use crate::layout::gsub::{Cluster, LIGATURE};

pub(super) struct Ligating {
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
