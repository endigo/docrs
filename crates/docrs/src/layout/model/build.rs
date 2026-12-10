use super::equation::lone_equation;
use super::formatting::ParaFormat;
use std::rc::Rc;
use std::sync::Arc;

use super::ligate::{self, Ligating};
use super::look::{Appearance, Caps, Link, ParaBorders, Strike, VertAlign, is_ascii_slot};
use super::numbering::Suffix;
use super::object::{self, Drawing};
use super::props::{
    BODY_TEXT, FontRef, Frame, Hanging, RPr, in_word_units, indent, length, read_rpr,
};
use super::table::{TableCtx, cell_deleted, row_deleted};
use super::{
    Align, Anchor, Block, Bookmark, Builder, FieldPen, Label, Ligature, LineRule, LineSpacing,
    Metric, Object, ObjectKind, Para, Piece, Positional, RunFace, SOFT_HYPHEN, StoryId, TabStop,
    TextBox,
};
use crate::fields::fieldcode;
use crate::layout::anchor::is_furniture;
use crate::layout::fields::{
    Case, FIELD_CACHED, FieldKind, FieldSpan, LayoutWarning, PAST_FORMAT_TEXT, UNMEASURED_PROPERTY,
    instruction, lock_holds, locked, merge_format, saved_in_body,
};
use crate::layout::fonts::{
    Face, FaceSource, FontKind, Kerning, Resolved, SYNTHETIC_BOLD_ADVANCE, blank_in_symbol_font,
    fallback_symbol, unicode_symbol_font, word_reads_as,
};
use crate::layout::gsub::JOINED;
use crate::layout::ignorable::unmapped;
use crate::layout::pictographic::{emoji, emoji_cluster};
use crate::layout::scripts::{TEXT_UNSUPPORTED, unsupported};
use crate::layout::variation::Style;
use crate::units::TWIPS_PER_PT;
use crate::wml::{M, OFFICE, R, VML, W, first_choice_children, w_attr, w_child};
use crate::xml::{NodeData, NodeId, XmlTree};

const MAX_TABLE_DEPTH: usize = 32;

pub(super) const DEFAULT_SIZE: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum FieldPart {
    Code,
    Result,
}

struct Field {
    part: FieldPart,
    code: String,
    link: Option<u32>,
    live: Option<LiveField>,
    locked: bool,
    unmeasured: bool,
    code_rpr: Option<RPr>,
    result_rpr: Option<RPr>,
}

struct LiveField {
    kind: FieldKind,
    case: Case,
    piece: u32,
    span: usize,
    pen: Option<FieldPen>,
}

impl LiveField {
    fn new((kind, case): (FieldKind, Case), para: &Para) -> LiveField {
        LiveField {
            kind,
            case,
            piece: para.pieces.len() as u32,
            span: para.fields.len(),
            pen: None,
        }
    }

    fn close(self, para: &mut Para, pen: FieldPen) {
        para.fields.truncate(self.span);
        if para
            .fields
            .last()
            .is_some_and(|span| span.pieces.end > self.piece)
        {
            return;
        }
        para.fields.push(FieldSpan {
            kind: self.kind,
            case: self.case,
            pieces: self.piece..para.pieces.len() as u32,
            pen,
        });
    }
}

fn script(size: f64, vert: Option<VertAlign>, family: &str, face: &Face) -> (f64, f64) {
    let superscript = match vert.unwrap_or_default() {
        VertAlign::Baseline => return (size, 0.0),
        VertAlign::Superscript => true,
        VertAlign::Subscript => false,
    };
    let small = half(face.script_size(superscript) * size);
    let shift = arial_shift(size, superscript, family)
        .unwrap_or_else(|| os2_shift(size, small, superscript, face));
    (small, if superscript { shift } else { -shift })
}

const ARIAL_SHIFTS: [[f64; 2]; 37] = [
    [3.12, 0.48],
    [3.12, 0.48],
    [3.12, 0.96],
    [3.6, 0.96],
    [3.6, 0.48],
    [4.08, 0.48],
    [4.56, 0.96],
    [4.56, 0.96],
    [4.08, 0.96],
    [5.04, 0.96],
    [4.56, 0.96],
    [4.56, 0.96],
    [5.04, 0.96],
    [5.04, 0.96],
    [5.52, 0.96],
    [5.52, 1.44],
    [5.52, 1.44],
    [6.0, 1.44],
    [6.0, 0.96],
    [6.0, 0.96],
    [6.48, 1.44],
    [6.48, 1.44],
    [6.48, 1.44],
    [6.48, 1.44],
    [6.48, 1.92],
    [6.96, 1.44],
    [7.44, 1.44],
    [7.44, 1.44],
    [7.92, 1.44],
    [7.92, 1.92],
    [7.92, 1.92],
    [7.92, 1.44],
    [8.4, 1.44],
    [8.4, 1.92],
    [9.12, 1.92],
    [9.12, 1.92],
    [8.4, 1.92],
];

fn arial_shift(size: f64, superscript: bool, family: &str) -> Option<f64> {
    let step = (size - 8.0) * 2.0;
    let listed = family.eq_ignore_ascii_case("Arial") && step >= 0.0 && step.fract() == 0.0;
    let shifts = ARIAL_SHIFTS.get(step as usize).filter(|_| listed)?;
    Some(shifts[usize::from(!superscript)])
}

fn os2_shift(size: f64, small: f64, superscript: bool, face: &Face) -> f64 {
    let room = if superscript {
        half(face.hhea_ascent() * size) - half(face.ascender() * small)
    } else {
        half(face.descent() * size) - half(face.descent() * small)
    };
    half(face.script_offset(superscript) * size).min(room)
}

fn half(points: f64) -> f64 {
    (points * 2.0).round() / 2.0
}

pub(super) struct Pen {
    pub(super) measurer: Measurer,
    pub(super) link: Option<u32>,
    pub(super) look: u32,
    pub(super) shape: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct FontName {
    name: Rc<str>,
    family: Rc<str>,
    theme: bool,
}

impl Builder<'_> {
    pub(super) fn metric(&mut self, height: f64, ascent: f64) -> u32 {
        let key = (height.to_bits(), ascent.to_bits());
        if let Some(index) = self.metric_index.get(&key) {
            return *index;
        }
        let index = self.metrics.len() as u32;
        self.metrics.push(Metric { height, ascent });
        self.metric_index.insert(key, index);
        index
    }

    pub(super) fn look(&mut self, rpr: &RPr, measurer: &Measurer, link: Option<u32>) -> u32 {
        let look = self.appearance(rpr, measurer, link);
        self.intern(look)
    }

    fn new_pen(&mut self, rpr: &RPr, measurer: Measurer, link: Option<u32>) -> Pen {
        let look = self.appearance(rpr, &measurer, link);
        let shape =
            (measurer.ligatures != 0).then(|| self.shapes.shape(look, &measurer, rpr.lang.clone()));
        Pen {
            look: self.intern(look),
            measurer,
            link,
            shape,
        }
    }

    fn intern(&mut self, look: Appearance) -> u32 {
        *self.look_index.entry(look).or_insert_with(|| {
            let index = self.looks.len() as u32;
            self.looks.push(look);
            index
        })
    }

    fn appearance(&self, rpr: &RPr, measurer: &Measurer, link: Option<u32>) -> Appearance {
        let family = &self.faces[measurer.faces[0] as usize].family;
        let size = rpr.size.unwrap_or(DEFAULT_SIZE);
        let (_, shift) = script(size, rpr.vert, family, &measurer.ascii);
        let on = |toggle: Option<bool>| toggle.unwrap_or(false);
        Appearance {
            metric: measurer.metric,
            ascii: measurer.faces[0],
            hansi: measurer.faces[1],
            size: measurer.size,
            rise: rpr.position.unwrap_or(0.0) + shift,
            colour: rpr.colour.unwrap_or_default(),
            bold: on(rpr.bold),
            italic: on(rpr.italic),
            underline: rpr.underline.flatten(),
            strike: if on(rpr.dstrike) {
                Strike::Double
            } else if on(rpr.strike) {
                Strike::Single
            } else {
                Strike::None
            },
            highlight: rpr.highlight.flatten(),
            shade: rpr.shd.flatten(),
            caps: measurer.caps,
            spacing: measurer.spacing,
            scale: measurer.scale,
            link,
        }
    }

    fn link(&mut self, link: Link) -> Option<u32> {
        if self.link_text.exceeded() {
            return None;
        }
        if let Some(index) = self.link_index.get(&link) {
            return Some(*index);
        }
        let (Link::Uri(target) | Link::Anchor(target)) = &link;
        if !self.link_text.charge(target.len() as u64) {
            return None;
        }
        let index = self.links.len() as u32;
        self.links.push(link.clone());
        self.link_index.insert(link, index);
        Some(index)
    }

    fn unmeasured_field(&self, tree: &XmlTree, node: NodeId) -> bool {
        self.unmeasured
            .holds(tree, node, self.story == StoryId::Body)
    }

    fn lock_keeps_result(&self, code: &str, locked: bool) -> bool {
        locked && lock_holds(code, self.story.kind())
    }

    fn keeps_result(&mut self, code: &str, locked: bool, unmeasured: bool) -> bool {
        self.lock_keeps_result(code, locked) || self.saved_property(code, unmeasured) && !unmeasured
    }

    fn saved_property(&mut self, code: &str, unmeasured: bool) -> bool {
        let saved =
            self.fonts.draws_pdf() && saved_in_body(code, self.story.kind(), &self.properties);
        if saved && unmeasured {
            self.warn(FIELD_CACHED, UNMEASURED_PROPERTY);
        }
        saved
    }

    fn warn(&mut self, code: &'static str, subject: &'static str) {
        let warning = LayoutWarning {
            code,
            subject,
            story: self.story,
            page: None,
        };
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    pub(super) fn warn_document(&mut self, subject: &'static str) {
        let story = std::mem::replace(&mut self.story, StoryId::Body);
        self.warn(crate::layout::fields::FIELD_FORMAT_APPROXIMATED, subject);
        self.story = story;
    }

    fn field_kind(&mut self, code: &str) -> Option<(FieldKind, Case)> {
        let read = instruction(code, &self.properties);
        for (code, subject) in read.warnings {
            self.warn(code, subject);
        }
        let kind = read.kind.filter(|kind| self.shows(kind))?;
        Some((kind, read.case))
    }

    pub(super) fn charge_grid(&mut self, rows: usize, columns: usize) -> bool {
        let slots = (rows as u64).saturating_mul(columns as u64 + 1);
        self.grid_slots = self.grid_slots.saturating_add(slots);
        self.grid_slots <= self.max_grid_slots
    }

    fn shows(&mut self, kind: &FieldKind) -> bool {
        let FieldKind::Text(value) = kind else {
            return true;
        };
        self.property_text.charge(value.len() as u64)
    }

    fn charge_label(&mut self, text: &str) -> bool {
        self.label_text.charge(text.chars().count() as u64)
    }

    fn hyperlink(&mut self, tree: &XmlTree, hyperlink: NodeId) -> Option<u32> {
        if self.link_text.exceeded() {
            return None;
        }
        let anchor = w_attr(tree, hyperlink, "anchor");
        let Some(id) = tree
            .attr(hyperlink, Some(R), "id")
            .filter(|id| self.hyperlinks.targets.contains_key(*id))
        else {
            return anchor.and_then(|a| self.link(Link::Anchor(a.to_string())));
        };
        let key = (id.to_string(), anchor.map(str::to_string));
        if let Some(&index) = self.hyperlinks.made.get(&key) {
            return index;
        }
        let uri = &self.hyperlinks.targets[id];
        let link = match anchor {
            Some(anchor) => Link::Uri(format!("{uri}#{anchor}")),
            None => Link::to(uri),
        };
        let index = self.link(link);
        self.hyperlinks.made.insert(key, index);
        index
    }

    fn shared_tabs(&mut self, stops: &[TabStop]) -> Arc<[TabStop]> {
        let mut sorted = stops.to_vec();
        sorted.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        if let Some(shared) = self.tabs.get(sorted.as_slice()) {
            return shared.clone();
        }
        let shared: Arc<[TabStop]> = sorted.into();
        self.tabs.insert(shared.clone());
        shared
    }

    fn field_pen(
        &mut self,
        (kind, case): &(FieldKind, Case),
        rpr: &RPr,
        link: Option<u32>,
    ) -> FieldPen {
        let measurer = self.measurer(rpr);
        let pen = self.new_pen(rpr, measurer, link);
        let mut shown: Vec<char> = ('0'..='9')
            .chain(['-'])
            .chain('a'..='z')
            .chain('A'..='Z')
            .chain(PAST_FORMAT_TEXT.chars())
            .collect();
        if let FieldKind::Text(text) = kind {
            shown.extend(case.apply(text.to_string()).chars());
        }
        shown.sort_unstable();
        shown.dedup();
        let glyphs = shown
            .into_iter()
            .filter_map(|ch| {
                let (measurer, look) = self.glyph_pen(rpr, &pen, ch)?;
                Some((ch, measurer, look))
            })
            .collect();
        FieldPen {
            measurer: pen.measurer,
            look: pen.look,
            glyphs,
            shape: pen.shape,
            edges: Default::default(),
        }
    }

    fn pen<'p>(&mut self, pen: &'p mut Option<Pen>, rpr: &RPr, link: Option<u32>) -> &'p Pen {
        let stale = pen.as_ref().is_none_or(|p| p.link != link);
        if stale {
            let measurer = match pen.take() {
                Some(old) => old.measurer,
                None => self.measurer(rpr),
            };
            *pen = Some(self.new_pen(rpr, measurer, link));
        }
        pen.as_ref().expect("made above")
    }

    pub(super) fn blocks(
        &mut self,
        tree: &XmlTree,
        parent: NodeId,
        table: Option<&TableCtx>,
        out: &mut Vec<Block>,
    ) {
        for child in tree.child_elements(parent) {
            if tree.ns_uri(child) != Some(W) {
                continue;
            }
            match tree.local_name(child).unwrap_or("") {
                "p" => out.push(Block::Para(self.paragraph(tree, child, table))),
                "tbl" if self.depth < MAX_TABLE_DEPTH => {
                    self.depth += 1;
                    let mut table = self.table(tree, child);
                    self.depth -= 1;
                    if let Some(Block::Para(para)) = out.last() {
                        table.above = Some(para.style.clone());
                    }
                    if !table.rows.is_empty() {
                        out.push(Block::Table(table));
                    }
                }
                "tbl" => self.flattened(tree, child, table, out),
                "sdt" => {
                    if let Some(content) = w_child(tree, child, "sdtContent") {
                        self.blocks(tree, content, table, out);
                    }
                }
                "customXml" | "ins" | "moveTo" => self.blocks(tree, child, table, out),
                "bookmarkStart" | "del" | "moveFrom" => self.loose_bookmarks(tree, child),
                _ => {}
            }
        }
    }

    pub(super) fn loose_bookmarks(&mut self, tree: &XmlTree, node: NodeId) {
        self.loose.extend(bookmark_names(tree, node));
    }

    fn flattened(
        &mut self,
        tree: &XmlTree,
        tbl: NodeId,
        table: Option<&TableCtx>,
        out: &mut Vec<Block>,
    ) {
        let mut stack = vec![tbl];
        while let Some(node) = stack.pop() {
            if tree.ns_uri(node) != Some(W) {
                continue;
            }
            match tree.local_name(node).unwrap_or("") {
                "p" => out.push(Block::Para(self.paragraph(tree, node, table))),
                "tr" if row_deleted(tree, node) => self.loose_bookmarks(tree, node),
                "tc" if cell_deleted(tree, node) => self.loose_bookmarks(tree, node),
                "bookmarkStart" | "del" | "moveFrom" => self.loose_bookmarks(tree, node),
                "tbl" | "tr" | "tc" | "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" => {
                    let children: Vec<NodeId> = tree.child_elements(node).collect();
                    stack.extend(children.into_iter().rev());
                }
                _ => {}
            }
        }
    }

    pub(super) fn font_name(&mut self, font: &Option<FontRef>) -> Rc<str> {
        self.font_named(font).family
    }

    fn font_named(&mut self, font: &Option<FontRef>) -> FontName {
        if let Some(known) = self.font_names.get(font) {
            return known.clone();
        }
        let (name, theme): (Rc<str>, bool) = match font {
            Some(FontRef::Name(name)) => (name.clone(), false),
            Some(FontRef::Theme(major)) => {
                let theme = if *major {
                    &self.fmt.theme.major
                } else {
                    &self.fmt.theme.minor
                };
                (theme.as_deref().unwrap_or("Calibri").into(), true)
            }
            None => ("Times New Roman".into(), true),
        };
        let family = if self.fonts.knows(&name) {
            name.clone()
        } else {
            self.table
                .alt_name(&name)
                .filter(|alt| self.fonts.knows(alt))
                .or_else(|| word_reads_as(&name, self.kind(&name)))
                .map_or_else(|| name.clone(), Rc::from)
        };
        let named = FontName {
            name,
            family,
            theme,
        };
        self.font_names.insert(font.clone(), named.clone());
        named
    }

    fn kind(&self, name: &str) -> FontKind {
        self.table.kind(name)
    }

    pub(super) fn measurer(&mut self, rpr: &RPr) -> Measurer {
        let bold = rpr.bold.unwrap_or(false);
        let italic = rpr.italic.unwrap_or(false);
        let ascii = self.font_named(&rpr.ascii);
        let hansi = rpr
            .hansi
            .as_ref()
            .map_or_else(|| ascii.clone(), |f| self.font_named(&Some(f.clone())));
        let style = Style::of(bold, italic);
        let face = self
            .fonts
            .resolve(&ascii.family, style, self.kind(&ascii.family));
        let face_hansi = if hansi.family.eq_ignore_ascii_case(&ascii.family) {
            face.clone()
        } else {
            self.fonts
                .resolve(&hansi.family, style, self.kind(&hansi.family))
        };
        self.measurer_of(rpr, style, [(ascii, face), (hansi, face_hansi)])
    }

    fn measurer_of(
        &mut self,
        rpr: &RPr,
        style: Style,
        faces: [(FontName, Resolved); 2],
    ) -> Measurer {
        let size = rpr.size.unwrap_or(DEFAULT_SIZE);
        let [(ascii, face), (hansi, face_hansi)] = faces;
        let (small, _) = script(size, rpr.vert, &ascii.family, &face.face);
        let (height, ascent) = face.face.line_box();
        let metric = self.metric(height * size, ascent * size);
        let (height, ascent) = face_hansi.face.line_box();
        let hansi_metric = self.metric(height * size, ascent * size);
        let faces = [
            self.run_face(ascii, style, &face),
            self.run_face(hansi, style, &face_hansi),
        ];
        let ligatures = self.ligatures(rpr, [&face.face, &face_hansi.face]);
        Measurer {
            ascii: face.face,
            hansi: face_hansi.face,
            faces,
            style,
            size: small,
            caps: Caps::of(rpr.caps.unwrap_or(false), rpr.small_caps.unwrap_or(false)),
            emboldening: if style.weight >= 600 {
                SYNTHETIC_BOLD_ADVANCE
            } else {
                0.0
            },
            spacing: rpr.spacing.unwrap_or(0.0),
            scale: rpr.scale.unwrap_or(100.0) / 100.0,
            kern: rpr
                .kern
                .is_some_and(|from| from > 0.0 && size >= from)
                .then_some(if self.compat.mode_15() || ligatures != 0 {
                    Kerning::Mode15
                } else {
                    Kerning::KernTable
                }),
            ligatures,
            metric,
            hansi_metric,
        }
    }

    fn ligatures(&self, rpr: &RPr, faces: [&Arc<Face>; 2]) -> u8 {
        let features = rpr.ligatures.unwrap_or(0);
        let shaped = self.compat.open_type_features
            && rpr.spacing.unwrap_or(0.0) == 0.0
            && !rpr.caps.unwrap_or(false)
            && !rpr.small_caps.unwrap_or(false);
        if shaped && faces.iter().any(|face| face.ligates(features)) {
            features
        } else {
            0
        }
    }

    fn shaping_stops_hanging(&self, rpr: &RPr, measurer: &Measurer) -> bool {
        !self.compat.mode_15()
            && self.compat.open_type_features
            && rpr.spacing.unwrap_or(0.0) == 0.0
            && (rpr.ligatures.unwrap_or(0) != 0 || measurer.kern.is_some())
    }

    fn run_face(&mut self, font: FontName, style: Style, face: &Resolved) -> u32 {
        let key = (font, style, Arc::as_ptr(&face.face) as usize);
        if let Some(index) = self.face_index.get(&key) {
            return *index;
        }
        let index = self.faces.len() as u32;
        let FontName {
            name,
            family,
            theme,
        } = key.0.clone();
        self.faces.push(RunFace {
            family,
            name,
            theme,
            bold: style.weight >= 600,
            italic: style.italic,
            face: face.face.clone(),
            source: face.source,
            style_missing: face.style_missing,
            restricted: face.restricted,
        });
        self.face_index.insert(key, index);
        index
    }

    fn char_piece(&mut self, rpr: &RPr, pen: &Pen, ch: char) -> Piece {
        let (measurer, look) = self.char_pen(rpr, pen, ch);
        self.piece(rpr, pen, ch, &measurer, look)
    }

    fn char_pen(&mut self, rpr: &RPr, pen: &Pen, ch: char) -> (Measurer, u32) {
        let blank = unmapped(pen.measurer.face(ch), ch);
        match self.glyph_pen(rpr, pen, ch).filter(|_| !blank) {
            Some((measurer, look)) => (measurer, look),
            None => (pen.measurer.clone(), pen.look),
        }
    }

    fn piece(&mut self, rpr: &RPr, pen: &Pen, ch: char, measurer: &Measurer, look: u32) -> Piece {
        let blank = unmapped(pen.measurer.face(ch), ch);
        self.note_text_face(measurer.faces[usize::from(!is_ascii_slot(ch))]);
        Piece::Char {
            ch,
            width: if blank { 0.0 } else { measurer.width(ch) },
            metric: measurer.metric_of(ch),
            look,
            hangs: !self.shaping_stops_hanging(rpr, &pen.measurer)
                && rpr.hanging.unwrap_or(Hanging::Off).holds(ch, self.compat),
            ligature: Ligature::None,
        }
    }

    fn note_text_face(&mut self, index: u32) {
        if self.faces_with_text.insert(index) {
            let run = &self.faces[index as usize];
            if run.upright_from_italic() {
                self.fonts
                    .note_upright_from_italic(&run.family, run.bold, &run.face);
            }
        }
    }

    fn note_ligating(&mut self, piece: &Piece, pen: &Pen, at: usize, kern: Option<Kerning>) {
        if let (
            Some(shape),
            Piece::Char {
                ch, width, look, ..
            },
        ) = (pen.shape, piece)
            && *look == pen.look
        {
            self.ligating.push(Ligating {
                piece: at as u32,
                ch: *ch,
                width: *width,
                shape,
                kern,
            });
        }
    }

    fn soft_hyphen(&mut self, rpr: &RPr, pen: &Pen) -> Piece {
        self.char_piece(rpr, pen, '-').into_soft_hyphen()
    }

    pub(super) fn glyph_pen(&mut self, rpr: &RPr, pen: &Pen, ch: char) -> Option<(Measurer, u32)> {
        let m = &pen.measurer;
        let drawn = m.caps.apply(ch, m.size).0;
        let face = m.face(ch);
        let asked_face = &self.faces[m.faces[usize::from(!is_ascii_slot(ch))] as usize];
        let asked = &asked_face.family;
        let unsupplied_text = !face.embeddable()
            && unicode_symbol_font(asked)
            && !blank_in_symbol_font(drawn)
            && !fallback_symbol(drawn);
        let shown = face.shown_as(drawn);
        let lacks = face.lacks(shown) || self.fonts.draws_pdf() && face.colour_glyph(shown);
        if !unsupplied_text && !lacks {
            return None;
        }
        if let Some(known) = self.lacking_pens.get(&(pen.look, ch)) {
            return known.clone();
        }
        let found = self.lacking_pen(rpr, pen, ch, unsupplied_text);
        self.lacking_pens.insert((pen.look, ch), found.clone());
        found
    }

    fn lacking_pen(
        &mut self,
        rpr: &RPr,
        pen: &Pen,
        ch: char,
        unsupplied_text: bool,
    ) -> Option<(Measurer, u32)> {
        let m = &pen.measurer;
        let drawn = m.caps.apply(ch, m.size).0;
        let face = m.face(ch);
        let asked_face = &self.faces[m.faces[usize::from(!is_ascii_slot(ch))] as usize];
        let requested = asked_face.family.clone();
        let font = FontName {
            name: asked_face.name.clone(),
            family: requested.clone(),
            theme: asked_face.theme,
        };
        let kind = self.kind(&requested);
        let (face, source) = if unsupplied_text {
            let face = self
                .fonts
                .declared_drawing(m.style, FontKind::Sans, drawn)?;
            (face, FaceSource::Fallback)
        } else {
            let own = face.file().is_some();
            let glyph = |found: Option<Arc<Face>>| found.map(|found| (found, FaceSource::Glyph));
            own.then(|| glyph(self.fonts.family_drawing(&requested, m.style, drawn)))
                .flatten()
                .or_else(|| self.fonts.symbol_fallback(face, m.style, kind, drawn))
                .or_else(|| {
                    own.then(|| {
                        glyph(
                            self.fonts
                                .fallback_drawing(&requested, m.style, kind, drawn),
                        )
                    })
                    .flatten()
                })?
        };
        let key = (pen.look, Arc::as_ptr(&face) as usize);
        if let Some(known) = self.glyph_pens.get(&key) {
            return Some(known.clone());
        }
        let resolved = Resolved {
            face,
            source,
            style_missing: false,
            restricted: false,
        };
        let faces = [(font.clone(), resolved.clone()), (font, resolved)];
        let measurer = self.measurer_of(rpr, m.style, faces);
        let look = self.look(rpr, &measurer, pen.link);
        self.glyph_pens.insert(key, (measurer.clone(), look));
        Some((measurer, look))
    }

    fn paragraph(&mut self, tree: &XmlTree, p: NodeId, table: Option<&TableCtx>) -> Para {
        let ppr_node = w_child(tree, p, "pPr");
        let ParaFormat {
            style,
            direct,
            ppr,
            rpr: para_rpr,
        } = self.fmt.paragraph(tree, p, table);
        let mut mark_rpr = para_rpr.clone();
        mark_rpr.merge(&read_rpr(
            tree,
            ppr_node.and_then(|pp| w_child(tree, pp, "rPr")),
            &self.fmt.theme.palette,
        ));
        let mark = self.measurer(&mark_rpr);
        let char_unit = self.fmt.char_unit();
        let mut para = Para {
            story: self.story,
            node: Some(p),
            before: ppr.space_before(),
            after: ppr.space_after(),
            before_auto: self.compat.html_spacing && ppr.before_auto.unwrap_or(false),
            after_auto: self.compat.html_spacing && ppr.after_auto.unwrap_or(false),
            line: match ppr.line {
                None => LineSpacing::Multiple(1.0),
                Some((line, LineRule::Auto)) => LineSpacing::Multiple(line / 240.0),
                Some((line, LineRule::Exact)) => {
                    LineSpacing::Exact(in_word_units(line / TWIPS_PER_PT as f64))
                }
                Some((line, LineRule::AtLeast)) => {
                    LineSpacing::AtLeast(in_word_units(line / TWIPS_PER_PT as f64))
                }
            },
            left: indent(ppr.left, ppr.left_chars, char_unit),
            right: indent(ppr.right, ppr.right_chars, char_unit),
            first: ppr.first.unwrap_or(0.0),
            frame: match ppr.frame {
                Some(Frame::Frame(anchor)) => Some(anchor),
                _ => None,
            },
            keep_next: ppr.keep_next.unwrap_or(false),
            keep_lines: ppr.keep_lines.unwrap_or(false),
            page_break_before: ppr.page_break_before.unwrap_or(false),
            widow_control: ppr.widow_control.unwrap_or(true),
            contextual: ppr.contextual.unwrap_or(false),
            in_normal: self.fmt.in_normal(&style),
            align: ppr.align.unwrap_or_default(),
            overflow_punct: self.depth == 0 && ppr.overflow_punct.unwrap_or(true),
            style,
            tabs: self.shared_tabs(&ppr.tabs),
            mark: mark.metric,
            mark_face: mark.faces[0],
            section_break: None,
            shade: ppr.shd.flatten(),
            outline: ppr.outline.filter(|level| *level < BODY_TEXT),
            borders: ParaBorders::from_sides(ppr.borders.map(Option::flatten)),
            ..Para::default()
        };
        let num = direct.num.clone().or_else(|| ppr.num.clone());
        if let Some((id, ilvl)) = num.filter(|(id, _)| &**id != "0") {
            let ilvl = direct.ilvl.or(ilvl).or(ppr.ilvl).unwrap_or(0);
            if let Some(text) = self.fmt.numbering.label(&id, ilvl)
                && self.charge_label(&text)
            {
                let level = self.fmt.numbering.level(&id, ilvl);
                let suffix = level.map_or(Suffix::Tab, |l| l.suffix);
                let align = level.map_or(Align::Left, |l| l.align);
                let level_rpr = level
                    .and_then(|l| l.look.as_deref())
                    .map(|(_, rpr)| rpr.clone())
                    .unwrap_or_default();
                let mut label_rpr = mark_rpr.clone();
                label_rpr.merge(&level_rpr);
                let measurer = self.measurer(&label_rpr);
                let pen = self.new_pen(&label_rpr, measurer, None);
                let hidden = level_rpr.vanish == Some(true);
                let mut pieces: Vec<Piece> = text
                    .chars()
                    .filter(|ch| *ch != SOFT_HYPHEN && !hidden)
                    .map(|ch| self.char_piece(&label_rpr, &pen, ch))
                    .collect();
                ligate::ligate_pen(&mut pieces, &pen.measurer, pen.look);
                let measurer = pen.measurer;
                let width = pieces
                    .iter()
                    .map(|piece| match piece {
                        Piece::Char { width, .. } => *width,
                        _ => 0.0,
                    })
                    .sum();
                let space = if suffix == Suffix::Space {
                    measurer.width(' ')
                } else {
                    0.0
                };
                let drawn = pieces.iter().find_map(|piece| match piece {
                    Piece::Char { metric, .. } => Some(*metric),
                    _ => None,
                });
                para.label = Some(Label {
                    pieces,
                    width,
                    metric: (!hidden).then(|| drawn.unwrap_or(measurer.metric)),
                    tab: suffix == Suffix::Tab,
                    space,
                    align,
                });
            }
        }
        para.bookmarks = std::mem::take(&mut self.loose)
            .into_iter()
            .map(|name| Bookmark { name, piece: 0 })
            .collect();
        let mut fields = Vec::new();
        self.display = None;
        let outer = std::mem::take(&mut self.ligating);
        self.inline(tree, p, &para_rpr, &mut para, &mut fields);
        let mut ligating = std::mem::replace(&mut self.ligating, outer);
        self.promote_adjacent_emoji(&mut para.pieces, &mut ligating);
        ligate::ligate(&mut para.pieces, &ligating, &self.shapes);
        let spans: Vec<_> = para.fields.iter().map(|span| span.pieces.clone()).collect();
        for span in &mut para.fields {
            span.pen.edges = ligate::edges(&ligating, span.pen.shape, span.pieces.clone(), &spans);
        }
        if let Some(display) = self.display.take()
            && display.end == para.pieces.len()
        {
            para.pieces.pop();
            if display.start == 0 {
                para.align = display.align;
            }
        }
        if table.is_none()
            && ppr_node
                .and_then(|pp| w_child(tree, pp, "sectPr"))
                .is_some()
        {
            self.sections_seen += 1;
            para.section_break = Some(self.sections_seen);
        }
        para
    }

    fn inline(
        &mut self,
        tree: &XmlTree,
        parent: NodeId,
        para_rpr: &RPr,
        para: &mut Para,
        fields: &mut Vec<Field>,
    ) {
        for child in tree.child_elements(parent) {
            if tree.ns_uri(child) == Some(M) {
                match tree.local_name(child) {
                    Some("oMath")
                        if para.node == Some(parent)
                            && lone_equation(tree, parent) == Some(child) =>
                    {
                        self.display_equation(tree, vec![child], Align::Center, para_rpr, para)
                    }
                    Some("oMath") => self.equation(tree, child, 1.0, para_rpr, para),
                    Some("oMathPara") => self.math_para(tree, child, para_rpr, para),
                    _ => {}
                }
                continue;
            }
            if tree.ns_uri(child) != Some(W) {
                continue;
            }
            match tree.local_name(child).unwrap_or("") {
                "r" => self.run(tree, child, para_rpr, para, fields),
                name @ ("hyperlink" | "fldSimple") => {
                    let target = if name == "hyperlink" {
                        self.hyperlink(tree, child)
                    } else {
                        w_attr(tree, child, "instr")
                            .and_then(field_link)
                            .and_then(|t| self.link(t))
                    };
                    let shown = !fields.iter().any(|f| f.part == FieldPart::Code);
                    let live = match w_attr(tree, child, "instr") {
                        Some(code) if name == "fldSimple" && shown => {
                            let unmeasured = self.unmeasured_field(tree, child);
                            if self.keeps_result(code, locked(tree, child), unmeasured) {
                                None
                            } else {
                                self.field_kind(code)
                            }
                        }
                        _ => None,
                    };
                    let outer = self.link;
                    self.link = target.or(outer);
                    let live = live.map(|kind| {
                        let rpr = match w_child(tree, child, "r") {
                            Some(r) => self.fmt.run(tree, r, para_rpr),
                            None => para_rpr.clone(),
                        };
                        let pen = self.field_pen(&kind, &rpr, self.link);
                        (LiveField::new(kind, para), pen)
                    });
                    let outer_field = self.simple_field;
                    self.simple_field = live.as_ref().map(|(live, _)| live.piece).or(outer_field);
                    self.inline(tree, child, para_rpr, para, fields);
                    if let Some((live, pen)) = live {
                        live.close(para, pen);
                    }
                    self.simple_field = outer_field;
                    self.link = outer;
                }
                "smartTag" | "customXml" | "ins" | "moveTo" | "dir" | "bdo" => {
                    self.inline(tree, child, para_rpr, para, fields)
                }
                "sdt" => {
                    if let Some(content) = w_child(tree, child, "sdtContent") {
                        self.inline(tree, content, para_rpr, para, fields);
                    }
                }
                "bookmarkStart" | "del" | "moveFrom" => {
                    let piece = para.pieces.len() as u32;
                    para.bookmarks
                        .extend(bookmark_names(tree, child).map(|name| Bookmark { name, piece }));
                }
                _ => {}
            }
        }
    }

    fn run(
        &mut self,
        tree: &XmlTree,
        r: NodeId,
        para_rpr: &RPr,
        para: &mut Para,
        fields: &mut Vec<Field>,
    ) {
        let rpr = self.fmt.run(tree, r, para_rpr);
        if rpr.vanish == Some(true) {
            return;
        }
        let mut pen: Option<Pen> = None;
        let mut previous: Option<char> = None;
        let mut first_text = true;
        for child in first_choice_children(tree, r) {
            if tree.ns_uri(child) != Some(W) {
                continue;
            }
            let in_instruction = fields.iter().any(|f| f.part == FieldPart::Code);
            let link = fields.iter().rev().find_map(|f| f.link).or(self.link);
            match tree.local_name(child) {
                Some("t" | "rPr" | "lastRenderedPageBreak") => {}
                _ => {
                    previous = None;
                    first_text = false;
                }
            }
            match tree.local_name(child).unwrap_or("") {
                "fldChar" => match w_attr(tree, child, "fldCharType") {
                    Some("begin") => fields.push(Field {
                        part: FieldPart::Code,
                        code: String::new(),
                        link: None,
                        live: None,
                        locked: locked(tree, child),
                        unmeasured: self.unmeasured_field(tree, child),
                        code_rpr: None,
                        result_rpr: None,
                    }),
                    Some("separate") => {
                        let Some((last, outer)) = fields.split_last_mut() else {
                            continue;
                        };
                        last.part = FieldPart::Result;
                        let target = field_link(&last.code);
                        last.link = target.and_then(|t| self.link(t));
                        if outer.iter().any(|f| f.part == FieldPart::Code)
                            || self.keeps_result(&last.code, last.locked, last.unmeasured)
                        {
                            continue;
                        }
                        let code = std::mem::take(&mut last.code);
                        let merge_format = merge_format(&code);
                        if let Some(kind) = self.field_kind(&code) {
                            let pen = (!merge_format).then(|| {
                                self.field_pen(&kind, last.code_rpr.as_ref().unwrap_or(&rpr), link)
                            });
                            last.live = Some(LiveField {
                                pen,
                                ..LiveField::new(kind, para)
                            });
                        }
                    }
                    Some("end") => {
                        let Some(field) = fields.pop() else {
                            continue;
                        };
                        let outer_code = fields.iter().any(|f| f.part == FieldPart::Code);
                        let live = match field.part {
                            FieldPart::Code
                                if !outer_code
                                    && !self.lock_keeps_result(&field.code, field.locked) =>
                            {
                                let nothing = self.saved_property(&field.code, field.unmeasured)
                                    && !field.unmeasured;
                                let kind = (!nothing).then(|| self.field_kind(&field.code));
                                kind.flatten().map(|kind| {
                                    let format = field.code_rpr.as_ref().unwrap_or(&rpr);
                                    let pen = self.field_pen(&kind, format, link);
                                    (LiveField::new(kind, para), pen)
                                })
                            }
                            _ => field.live.map(|mut live| {
                                let pen = live.pen.take().unwrap_or_else(|| {
                                    let format = field
                                        .result_rpr
                                        .as_ref()
                                        .or(field.code_rpr.as_ref())
                                        .unwrap_or(&rpr);
                                    let kind = (live.kind.clone(), live.case);
                                    self.field_pen(&kind, format, link)
                                });
                                (live, pen)
                            }),
                        };
                        if let Some((live, pen)) = live {
                            live.close(para, pen);
                        }
                    }
                    _ => {}
                },
                "instrText" => {
                    if let Some(field) = fields.last_mut().filter(|f| f.part == FieldPart::Code) {
                        let text = tree.text_content(child);
                        if field.code_rpr.is_none() && text.chars().any(|c| !c.is_whitespace()) {
                            field.code_rpr = Some(rpr.clone());
                        }
                        field.code.push_str(&text);
                    }
                }
                _ if in_instruction => {}
                "t" => {
                    if let Some(field) = fields
                        .last_mut()
                        .filter(|f| f.part == FieldPart::Result && f.result_rpr.is_none())
                    {
                        field.result_rpr = Some(rpr.clone());
                    }
                    let pen = self.pen(&mut pen, &rpr, link);
                    if std::mem::take(&mut first_text) {
                        previous = kerned_from(para, fields, self.simple_field, pen.look);
                    }
                    for node in tree.children(child) {
                        if let NodeData::Text(text) = tree.data(*node) {
                            self.text(&rpr, pen, text, para, &mut previous);
                        }
                    }
                }
                "pgNum" => {
                    let kind = (FieldKind::Page(Default::default()), Case::AsIs);
                    let pen = self.field_pen(&kind, &rpr, link);
                    LiveField::new(kind, para).close(para, pen);
                }
                name @ ("tab" | "ptab") => {
                    let pen = self.pen(&mut pen, &rpr, link);
                    para.pieces.push(Piece::Tab {
                        metric: pen.measurer.metric,
                        look: pen.look,
                        positional: (name == "ptab").then(|| Positional::read(tree, child)),
                    });
                }
                "br" => match w_attr(tree, child, "type") {
                    Some("page" | "column") => para.pieces.push(Piece::PageBreak),
                    _ => {
                        let pen = self.pen(&mut pen, &rpr, link);
                        para.pieces.push(Piece::LineBreak {
                            metric: pen.measurer.metric,
                            look: pen.look,
                        });
                    }
                },
                "cr" => {
                    let pen = self.pen(&mut pen, &rpr, link);
                    para.pieces.push(Piece::LineBreak {
                        metric: pen.measurer.metric,
                        look: pen.look,
                    });
                }
                "footnoteReference" | "endnoteReference" | "footnoteRef" | "endnoteRef" => {
                    let Some((note, mark)) = self.note_mark(tree, child) else {
                        continue;
                    };
                    let pen = self.pen(&mut pen, &rpr, link);
                    let (m, look) = mark
                        .chars()
                        .next()
                        .and_then(|first| self.glyph_pen(&rpr, pen, first))
                        .unwrap_or_else(|| (pen.measurer.clone(), pen.look));
                    para.pieces.push(Piece::NoteRef {
                        note,
                        width: mark.chars().map(|c| m.width(c)).sum(),
                        metric: m.metric,
                        look,
                    });
                }
                name @ ("separator" | "continuationSeparator") => {
                    let pen = self.pen(&mut pen, &rpr, link);
                    para.pieces.push(Piece::Separator {
                        full: name == "continuationSeparator"
                            && (!self.compat.mode_15() || self.story == StoryId::Endnotes),
                        metric: pen.measurer.metric,
                        look: pen.look,
                    });
                }
                "sym" => {
                    let Some(ch) = sym_char(tree, child) else {
                        continue;
                    };
                    let mut sym_rpr = rpr.clone();
                    if let Some(font) = w_attr(tree, child, "font") {
                        sym_rpr.ascii = Some(FontRef::Name(font.into()));
                        sym_rpr.hansi = sym_rpr.ascii.clone();
                    }
                    let mut sym_pen = None;
                    let pen = self.pen(&mut sym_pen, &sym_rpr, link);
                    let piece = self.char_piece(&sym_rpr, pen, ch);
                    para.pieces.push(piece);
                }
                "noBreakHyphen" => {
                    let pen = self.pen(&mut pen, &rpr, link);
                    let piece = self.char_piece(&rpr, pen, '\u{2011}');
                    para.pieces.push(piece);
                }
                "softHyphen" => {
                    let pen = self.pen(&mut pen, &rpr, link);
                    let piece = self.soft_hyphen(&rpr, pen);
                    para.pieces.push(piece);
                }
                "drawing" => self.drawing(tree, child, para),
                "pict" | "object" => self.vml(tree, child, para),
                _ => {}
            }
        }
    }

    fn text(
        &mut self,
        rpr: &RPr,
        pen: &Pen,
        text: &str,
        para: &mut Para,
        previous: &mut Option<char>,
    ) {
        let chars: Vec<char> = text.chars().collect();
        let mut single_until = 0;
        let mut at = 0;
        while at < chars.len() {
            let ch = chars[at];
            if ch == '\t' {
                para.pieces.push(Piece::Tab {
                    metric: pen.measurer.metric,
                    look: pen.look,
                    positional: None,
                });
                at += 1;
                continue;
            }
            let length = if at < single_until {
                1
            } else {
                emoji_cluster(&chars[at..])
            };
            if length > 1 {
                let cluster = &chars[at..at + length];
                if let Some((measurer, look, glyph)) = self.joining_pen(rpr, pen, cluster) {
                    self.push_joined(para, &measurer, look, cluster, glyph);
                    *previous = None;
                    at += length;
                    continue;
                }
                self.warn_unjoined(cluster);
                single_until = at + length;
            }
            if let Some(left) = *previous {
                let kern = pen.measurer.kern(left, ch);
                if let (true, Some(Piece::Char { width, .. })) =
                    (kern != 0.0, para.pieces.last_mut())
                {
                    *width += kern;
                }
            }
            let kern = previous.and(pen.measurer.kerning());
            *previous = Some(ch);
            let (measurer, look) = self.char_pen(rpr, pen, ch);
            let piece = self.piece(rpr, pen, ch, &measurer, look);
            self.note_ligating(&piece, pen, para.pieces.len(), kern);
            para.pieces.push(piece);
            at += 1;
        }
    }

    fn joining_pen(
        &mut self,
        rpr: &RPr,
        pen: &Pen,
        cluster: &[char],
    ) -> Option<(Measurer, u32, u16)> {
        let first = *cluster.iter().find(|ch| emoji(**ch))?;
        let (measurer, look) = self.char_pen(rpr, pen, first);
        let face = measurer.face(first);
        let run = &self.faces[measurer.faces[usize::from(!is_ascii_slot(first))] as usize];
        let one_face = cluster
            .iter()
            .all(|ch| Arc::ptr_eq(measurer.face(*ch), face));
        if !one_face || run.source == FaceSource::Substitute {
            return None;
        }
        let glyph = face.joined(cluster)?;
        (!self.fonts.draws_pdf() || face.draws_glyph(glyph)).then_some((measurer, look, glyph))
    }

    fn push_joined(
        &mut self,
        para: &mut Para,
        measurer: &Measurer,
        look: u32,
        cluster: &[char],
        glyph: u16,
    ) {
        let face = measurer.face(cluster[0]);
        self.note_text_face(measurer.faces[usize::from(!is_ascii_slot(cluster[0]))]);
        let width = measurer.joined_width(face, JOINED + u32::from(glyph));
        for (k, ch) in cluster.iter().enumerate() {
            para.pieces.push(Piece::Char {
                ch: *ch,
                width: if k == 0 { width } else { 0.0 },
                metric: measurer.metric_of(*ch),
                look,
                hangs: false,
                ligature: if k == 0 {
                    Ligature::Joined(glyph)
                } else {
                    Ligature::Tail
                },
            });
        }
    }

    fn promote_adjacent_emoji(&mut self, pieces: &mut [Piece], ligating: &mut Vec<Ligating>) {
        if !pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Char { ch, .. } if emoji(*ch)))
        {
            return;
        }
        let mut clusters = Vec::new();
        let mut at = 0;
        while at < pieces.len() {
            let start = at;
            at += 1;
            while matches!(
                pieces.get(at),
                Some(Piece::Char {
                    ligature: Ligature::Tail,
                    ..
                })
            ) {
                at += 1;
            }
            if at == start + 1
                && matches!(pieces[start], Piece::Char { ch, .. } if emoji(ch))
                && matches!(
                    pieces.get(at),
                    Some(Piece::Char {
                        ch: '\u{FE0E}' | '\u{FE0F}',
                        ..
                    })
                )
            {
                at += 1;
            }
            let mut from_emoji_font = self.cluster_from_emoji_font(&pieces[start..at]);
            let mut promoted = false;
            if !from_emoji_font
                && clusters.last().is_some_and(|&(_, left, _)| left)
                && matches!(pieces[start - 1], Piece::Char { ch, .. } if emoji(ch))
            {
                promoted = self.promote_cluster(&mut pieces[start..at]);
                from_emoji_font = promoted;
            }
            clusters.push((start..at, from_emoji_font, promoted));
        }
        let mut right = false;
        for (range, from_emoji_font, promoted) in clusters.iter_mut().rev() {
            if !*from_emoji_font && right {
                *promoted = self.promote_cluster(&mut pieces[range.clone()]);
                *from_emoji_font = *promoted;
            }
            right = *from_emoji_font;
        }
        if !ligating.is_empty() {
            let mut promoted = clusters
                .into_iter()
                .filter(|&(_, _, promoted)| promoted)
                .peekable();
            ligating.retain(|entry| {
                let at = entry.piece as usize;
                while promoted.peek().is_some_and(|(range, _, _)| range.end <= at) {
                    promoted.next();
                }
                !promoted
                    .peek()
                    .is_some_and(|(range, _, _)| range.contains(&at))
            });
        }
    }

    fn cluster_from_emoji_font(&mut self, cluster: &[Piece]) -> bool {
        let Some(Piece::Char { ch, look, .. }) = cluster
            .iter()
            .find(|piece| matches!(piece, Piece::Char { ch, .. } if emoji(*ch)))
        else {
            return false;
        };
        let run = &self.faces[self.looks[*look as usize].face(*ch) as usize];
        self.fonts
            .emoji_drawing(Style::of(run.bold, run.italic), *ch)
            .is_some_and(|face| Arc::ptr_eq(&face, &run.face))
    }

    fn promote_cluster(&mut self, cluster: &mut [Piece]) -> bool {
        let [
            Piece::Char {
                ch,
                width,
                look,
                metric,
                ligature: Ligature::None,
                ..
            },
            selector @ ..,
        ] = cluster
        else {
            return false;
        };
        if !emoji(*ch) || matches!(selector, [Piece::Char { ch: '\u{FE0E}', .. }]) {
            return false;
        }
        let old = &self.looks[*look as usize];
        let run = &self.faces[old.face(*ch) as usize];
        if unicode_symbol_font(&run.family) {
            return false;
        }
        let style = Style::of(run.bold, run.italic);
        let Some(face) = self.fonts.emoji_drawing(style, *ch) else {
            return false;
        };
        let old = *old;
        let font = FontName {
            name: run.name.clone(),
            family: run.family.clone(),
            theme: run.theme,
        };
        let (height, ascent) = face.line_box();
        let new_metric = self.metric(height * old.size, ascent * old.size);
        let (drawn, size) = old.caps.apply(*ch, old.size);
        let bold = if old.bold && !face.bold {
            size * SYNTHETIC_BOLD_ADVANCE
        } else {
            0.0
        };
        let resolved = Resolved {
            face,
            source: FaceSource::Symbols,
            style_missing: false,
            restricted: false,
        };
        let face_index = self.run_face(font, style, &resolved);
        self.note_text_face(face_index);
        *width = resolved.face.advance(resolved.face.shown_as(drawn)) * size * old.scale
            + old.spacing
            + bold;
        *metric = new_metric;
        let new_look = self.intern(Appearance {
            metric: new_metric,
            ascii: face_index,
            hansi: face_index,
            ..old
        });
        *look = new_look;
        if let [Piece::Char { metric, look, .. }] = selector {
            *metric = new_metric;
            *look = new_look;
        }
        true
    }

    fn warn_unjoined(&mut self, cluster: &[char]) {
        if !self.fonts.draws_pdf() {
            return;
        }
        let mut previous = None;
        for ch in cluster {
            if let Some(subject) = unsupported(previous, *ch) {
                self.warn(TEXT_UNSUPPORTED, subject);
            }
            previous = Some(*ch);
        }
    }

    fn object(&mut self, object: Object) -> u32 {
        self.objects.push(object);
        self.objects.len() as u32 - 1
    }

    fn vml(&mut self, tree: &XmlTree, node: NodeId, para: &mut Para) {
        let Some((shape, style, (width, height))) = tree.descendants(node).find_map(|n| {
            let style = tree
                .attr(n, None, "style")
                .filter(|_| tree.ns_uri(n) == Some(VML))?;
            let size = object::vml_size(style);
            (size.1 > 0.0).then_some((n, style, size))
        }) else {
            return;
        };
        let rule = tree.attr(shape, Some(OFFICE), "hr") == Some("t");
        let (width, kind) = if rule {
            (0.0, ObjectKind::Rule)
        } else {
            (width, ObjectKind::Unsupported)
        };
        let object = self.object(Object {
            width,
            height,
            effect: [0.0; 4],
            kind,
        });
        match object::vml_placement(tree, shape, style) {
            Some(anchor) => push_anchor(para, object, anchor),
            None => para.pieces.push(Piece::Object {
                width,
                height,
                object,
            }),
        }
    }

    fn drawing(&mut self, tree: &XmlTree, node: NodeId, para: &mut Para) {
        let Some(Drawing { mut object, anchor }) = object::read(tree, node, &self.parts) else {
            return;
        };
        if let Some(text_box) = self.text_box(tree, node) {
            object.kind = ObjectKind::TextBox(text_box);
        }
        let [left, top, right, bottom] = object.effect;
        let (width, height) = (
            length(object.width + left + right).max(0.0),
            length(object.height + top + bottom).max(0.0),
        );
        let index = self.object(object);
        match anchor {
            None => para.pieces.push(Piece::Object {
                width,
                height,
                object: index,
            }),
            Some(anchor) => push_anchor(para, index, anchor),
        }
    }

    fn text_box(&mut self, tree: &XmlTree, drawing: NodeId) -> Option<TextBox> {
        if !is_furniture(self.story) || self.depth > 0 {
            return None;
        }
        let wsp = tree
            .descendants(drawing)
            .find(|&n| tree.local_name(n) == Some("wsp"))?;
        let (content, frame) = self.fmt.drawn_text_box(tree, wsp)?;
        let outer = (
            self.link.take(),
            self.display.take(),
            std::mem::take(&mut self.loose),
        );
        let mut blocks = Vec::new();
        self.blocks(tree, content, None, &mut blocks);
        blocks.shrink_to_fit();
        (self.link, self.display, self.loose) = outer;
        super::show_properties(&mut blocks);
        Some(TextBox { frame, blocks })
    }
}

fn sym_char(tree: &XmlTree, sym: NodeId) -> Option<char> {
    let code = u32::from_str_radix(w_attr(tree, sym, "char")?, 16).ok()?;
    char::from_u32(code)
}

pub(crate) fn field_link(code: &str) -> Option<Link> {
    let tokens = fieldcode::tokens(code).ok()?;
    let (command, rest) = tokens.split_first()?;
    if command.quoted || !command.value.eq_ignore_ascii_case("HYPERLINK") {
        return None;
    }
    let (mut uri, mut anchor) = (None, None);
    let mut rest = rest.iter();
    while let Some(token) = rest.next() {
        if token.quoted || !token.value.starts_with('\\') {
            uri = uri.or(Some(token.value.clone()));
            continue;
        }
        match token.value.to_ascii_lowercase().as_str() {
            "\\l" => anchor = rest.next().map(|t| t.value.clone()),
            "\\o" | "\\t" => {
                rest.next();
            }
            _ => {}
        }
    }
    match (uri, anchor) {
        (Some(uri), Some(anchor)) => Some(Link::Uri(format!("{uri}#{anchor}"))),
        (Some(uri), None) => Some(Link::to(&uri)),
        (None, anchor) => anchor.map(Link::Anchor),
    }
}

fn push_anchor(para: &mut Para, object: u32, anchor: Anchor) {
    para.anchors.push(Anchor {
        object,
        piece: para.pieces.len() as u32,
        ..anchor
    });
}

fn bookmark_names(tree: &XmlTree, node: NodeId) -> impl Iterator<Item = String> + '_ {
    tree.descendants(node)
        .filter(|&n| tree.is(n, W, "bookmarkStart"))
        .filter_map(|n| w_attr(tree, n, "name"))
        .map(str::to_string)
}

#[derive(Debug, Clone)]
pub(crate) struct Measurer {
    ascii: Arc<Face>,
    hansi: Arc<Face>,
    faces: [u32; 2],
    style: Style,
    pub(super) size: f64,
    caps: Caps,
    emboldening: f64,
    spacing: f64,
    scale: f64,
    kern: Option<Kerning>,
    ligatures: u8,
    pub metric: u32,
    hansi_metric: u32,
}

impl Measurer {
    pub(super) fn face(&self, ch: char) -> &Arc<Face> {
        if is_ascii_slot(ch) {
            &self.ascii
        } else {
            &self.hansi
        }
    }

    fn metric_of(&self, ch: char) -> u32 {
        if is_ascii_slot(ch) {
            self.metric
        } else {
            self.hansi_metric
        }
    }

    pub(crate) fn width(&self, ch: char) -> f64 {
        let face = self.face(ch);
        let (ch, size) = self.caps.apply(ch, self.size);
        let ch = face.shown_as(ch);
        let emboldened = if face.bold || matches!(ch, ' ' | '\u{a0}') {
            0.0
        } else {
            size * self.emboldening
        };
        face.advance(ch) * size * self.scale + self.spacing + emboldened
    }

    pub(super) fn kern(&self, left: char, right: char) -> f64 {
        let face = |ch: char| self.face(ch);
        let Some(source) = self.kern else {
            return 0.0;
        };
        if !Arc::ptr_eq(face(left), face(right)) || self.caps != Caps::None {
            return 0.0;
        }
        let face = face(left);
        face.kern_in(face.shown_as(left), face.shown_as(right), source) * self.size * self.scale
    }

    pub(super) fn kerning(&self) -> Option<Kerning> {
        self.kern
    }

    pub(super) fn ligatures(&self) -> u8 {
        self.ligatures
    }

    pub(super) fn kern_keys(
        &self,
        face: &Face,
        left: u32,
        right: u32,
        source: Option<Kerning>,
    ) -> f64 {
        source.map_or(0.0, |source| {
            face.kern_keys(left, right, source) * self.size * self.scale
        })
    }

    fn joined_width(&self, face: &Face, key: u32) -> f64 {
        self.key_width(face, key) + self.spacing
    }

    pub(super) fn key_width(&self, face: &Face, key: u32) -> f64 {
        let emboldened = if face.bold {
            0.0
        } else {
            self.size * self.emboldening
        };
        face.key_advance(key) * self.size * self.scale + emboldened
    }
}

fn kerned_from(para: &Para, fields: &[Field], simple: Option<u32>, look: u32) -> Option<char> {
    let at = para.pieces.len() as u32;
    let field_edge = simple == Some(at)
        || para
            .fields
            .iter()
            .any(|span| span.pieces.start == at || span.pieces.end == at)
        || fields
            .iter()
            .filter_map(|field| field.live.as_ref())
            .any(|live| live.piece == at);
    match para.pieces.last() {
        Some(Piece::Char { ch, look: last, .. }) if *last == look && !field_edge => Some(*ch),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Shifts = &'static [(f64, f64, Option<f64>)];

    const WORD: &[(&str, [u16; 6], Shifts)] = &[
        (
            "Arial",
            [1854, 434, 67, 1331, 977, 283],
            &[
                (5.0, 1.92, Some(0.48)),
                (8.0, 3.12, Some(0.48)),
                (10.0, 3.6, Some(0.48)),
                (10.5, 4.08, Some(0.48)),
                (11.0, 4.56, Some(0.96)),
                (12.0, 4.08, Some(0.96)),
                (15.0, 5.52, Some(0.96)),
                (24.0, 8.4, Some(1.44)),
                (25.0, 9.12, Some(1.92)),
                (72.0, 24.96, Some(5.52)),
            ],
        ),
        (
            "Times New Roman",
            [1825, 443, 87, 1331, 928, 293],
            &[
                (8.0, 3.12, Some(0.48)),
                (10.0, 3.6, Some(0.48)),
                (11.0, 4.56, Some(0.96)),
                (12.0, 4.08, Some(0.96)),
                (24.0, 8.4, Some(1.92)),
                (72.0, 24.96, Some(5.52)),
            ],
        ),
        (
            "Georgia",
            [1878, 449, 0, 1331, 542, 155],
            &[
                (8.0, 1.92, Some(0.48)),
                (10.0, 2.4, Some(0.48)),
                (10.5, 3.12, Some(0.96)),
                (11.0, 3.12, Some(0.96)),
                (12.0, 3.12, Some(0.96)),
                (24.0, 6.48, Some(1.92)),
                (72.0, 18.96, Some(5.52)),
            ],
        ),
        (
            "Courier New",
            [1705, 615, 0, 1331, 865, 285],
            &[
                (8.0, 2.4, Some(0.96)),
                (10.0, 3.12, Some(0.96)),
                (11.0, 3.12, Some(1.44)),
                (12.0, 3.6, Some(0.96)),
                (24.0, 6.96, Some(1.92)),
                (72.0, 21.12, Some(7.44)),
            ],
        ),
        (
            "Calibri",
            [1950, 550, 0, 1331, 976, 286],
            &[(10.0, 3.6, Some(0.96)), (11.0, 4.08, Some(0.96))],
        ),
        (
            "Cambria",
            [1946, 455, 0, 1331, 503, 156],
            &[(10.0, 2.4, None), (12.0, 3.12, Some(0.96))],
        ),
        (
            "Garamond",
            [1765, 539, 0, 1331, 469, 189],
            &[(10.0, 2.4, None), (11.5, 2.4, Some(0.96))],
        ),
        (
            "Helvetica",
            [1577, 471, 0, 1331, 976, 286],
            &[(10.0, 2.4, Some(0.96))],
        ),
        (
            "Inter",
            [1984, 494, 0, 1229, 717, 154],
            &[(11.0, 4.08, Some(0.96)), (24.0, 8.4, Some(1.92))],
        ),
    ];

    const HALF_A_POINT_OFF: [(&str, f64, VertAlign); 4] = [
        ("Times New Roman", 24.0, VertAlign::Subscript),
        ("Georgia", 12.0, VertAlign::Subscript),
        ("Courier New", 24.0, VertAlign::Subscript),
        ("Cambria", 12.0, VertAlign::Subscript),
    ];

    const ARIAL: &str = "8:3.12/0.48 8.5:3.12/0.48 9:3.12/0.96 9.5:3.6/0.96 10:3.6/0.48 10.5:4.08/0.48 11:4.56/0.96 11.5:4.56/0.96 12:4.08/0.96 12.5:5.04/0.96 13:4.56/0.96 13.5:4.56/0.96 14:5.04/0.96 \
        14.5:5.04/0.96 15:5.52/0.96 15.5:5.52/1.44 16:5.52/1.44 16.5:6.0/1.44 17:6.0/0.96 17.5:6.0/0.96 18:6.48/1.44 18.5:6.48/1.44 19:6.48/1.44 19.5:6.48/1.44 20:6.48/1.92 20.5:6.96/1.44 \
        21:7.44/1.44 21.5:7.44/1.44 22:7.92/1.44 22.5:7.92/1.92 23:7.92/1.92 23.5:7.92/1.44 24:8.4/1.44 24.5:8.4/1.92 25:9.12/1.92 25.5:9.12/1.92 26:8.4/1.92";

    #[test]
    fn arial_scripts_from_8_to_26_points_are_shifted_by_word_s_table() {
        let face = Face::with_script_metrics(WORD[0].0, WORD[0].1);
        let shifts = |size: f64| {
            [VertAlign::Superscript, VertAlign::Subscript]
                .map(|vert| script(size, Some(vert), "arial", &face).1)
        };
        let mut sizes = 0;
        for entry in ARIAL.split_whitespace() {
            let (size, shift) = entry.split_once(':').unwrap();
            let (rise, drop) = shift.split_once('/').unwrap();
            let [size, rise, drop] = [size, rise, drop].map(|n| n.parse::<f64>().unwrap());
            assert_eq!(shifts(size), [rise, -drop], "{size}");
            sizes += 1;
        }
        assert_eq!(sizes, 37);
        for size in [7.5, 10.25, 26.5] {
            for vert in [VertAlign::Superscript, VertAlign::Subscript] {
                let by_metrics = script(size, Some(vert), "Other", &face);
                assert_eq!(
                    script(size, Some(vert), "Arial", &face),
                    by_metrics,
                    "{size}"
                );
            }
        }
    }

    #[test]
    fn scripts_are_shifted_as_word_shifts_them() {
        for &(font, metrics, shifts) in WORD {
            let face = Face::with_script_metrics(font, metrics);
            for &(size, rise, drop) in shifts {
                let measured = [
                    (VertAlign::Superscript, Some(rise)),
                    (VertAlign::Subscript, drop.map(|drop| -drop)),
                ];
                for (vert, word) in measured {
                    let Some(word) = word else { continue };
                    let off = (script(size, Some(vert), font, &face).1 - word).abs();
                    let expected = if HALF_A_POINT_OFF.contains(&(font, size, vert)) {
                        0.3..0.6
                    } else {
                        0.0..0.17
                    };
                    assert!(expected.contains(&off), "{font} {size} {vert:?}: {off}");
                }
            }
        }
    }
}
