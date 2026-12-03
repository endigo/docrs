//! Footnotes and endnotes: each note's blocks, the separators Word draws
//! above them, and their numbering (`w:footnotePr`, `w:endnotePr`).

use std::collections::HashMap;
use std::sync::Arc;

use super::numbering::format_number;
use super::props::read_ppr;
use super::{Block, Builder, Hyperlinks, LineSpacing, Para, StoryId, hyperlinks, related_parts};
use crate::package::rels::rt;
use crate::txn::Txn;
use crate::wml::{w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteKind {
    Footnote,
    Endnote,
}

impl NoteKind {
    pub fn story(self) -> StoryId {
        match self {
            NoteKind::Footnote => StoryId::Footnotes,
            NoteKind::Endnote => StoryId::Endnotes,
        }
    }

    fn slot(self) -> usize {
        self as usize
    }
}

/// A note: its kind and its place in its part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteId {
    pub kind: NoteKind,
    pub index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Restart {
    #[default]
    Continuous,
    Section,
    Page,
}

/// Where Word puts a kind of note (`w:pos`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotePosition {
    #[default]
    PageBottom,
    BeneathText,
    SectionEnd,
    DocumentEnd,
}

/// A section's numbering of one kind of note.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteNumbering {
    /// Shared by every section that inherits it.
    pub format: Arc<str>,
    pub start: u32,
    pub restart: Restart,
    pub position: NotePosition,
}

impl NoteNumbering {
    fn default_for(kind: NoteKind) -> NoteNumbering {
        let (format, position) = match kind {
            NoteKind::Footnote => ("decimal", NotePosition::PageBottom),
            NoteKind::Endnote => ("lowerRoman", NotePosition::DocumentEnd),
        };
        NoteNumbering {
            format: format.into(),
            start: 1,
            restart: Restart::Continuous,
            position,
        }
    }

    /// `w:footnotePr` or `w:endnotePr` over these.
    fn over(&self, tree: &XmlTree, pr: Option<NodeId>) -> NoteNumbering {
        let mut out = self.clone();
        let Some(pr) = pr else { return out };
        let val = |name: &str| w_child(tree, pr, name).and_then(|n| w_attr(tree, n, "val"));
        if let Some(format) = val("numFmt") {
            out.format = format.into();
        }
        // Word reads `w:numStart` as an unsignedShort (MS-OI29500).
        if let Some(start) = val("numStart").and_then(|v| v.parse::<i64>().ok()) {
            out.start = start.clamp(0, u16::MAX.into()) as u32;
        }
        match val("numRestart") {
            Some("eachSect") => out.restart = Restart::Section,
            Some("eachPage") => out.restart = Restart::Page,
            Some("continuous") => out.restart = Restart::Continuous,
            _ => {}
        }
        match val("pos") {
            Some("pageBottom") => out.position = NotePosition::PageBottom,
            Some("beneathText") => out.position = NotePosition::BeneathText,
            Some("sectEnd") => out.position = NotePosition::SectionEnd,
            Some("docEnd") => out.position = NotePosition::DocumentEnd,
            _ => {}
        }
        out
    }

    /// Whether marks are written in the format asked, not in arabic.
    #[cfg(feature = "pdf")]
    pub(crate) fn writes_format(&self) -> bool {
        super::numbering::writes_format(&self.format)
    }

    pub fn mark(&self, number: u32) -> String {
        format_number(i64::from(number), &self.format)
    }
}

impl Default for NoteSettings {
    fn default() -> Self {
        NoteSettings::document(None)
    }
}

/// Both kinds' numbering for a section.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteSettings(pub [NoteNumbering; 2]);

impl NoteSettings {
    pub fn get(&self, kind: NoteKind) -> &NoteNumbering {
        &self.0[kind.slot()]
    }

    /// The settings part's, else Word's defaults.
    pub(crate) fn document(settings: Option<&XmlTree>) -> NoteSettings {
        let read = |kind: NoteKind, name: &str| {
            let default = NoteNumbering::default_for(kind);
            match settings {
                Some(s) => default.over(s, w_child(s, s.root(), name)),
                None => default,
            }
        };
        NoteSettings([
            read(NoteKind::Footnote, "footnotePr"),
            read(NoteKind::Endnote, "endnotePr"),
        ])
    }

    /// A section's own over the document's.
    pub(crate) fn section(&self, tree: &XmlTree, sect: NodeId) -> NoteSettings {
        NoteSettings([
            self.0[0].over(tree, w_child(tree, sect, "footnotePr")),
            self.0[1].over(tree, w_child(tree, sect, "endnotePr")),
        ])
    }
}

/// The next number of each kind of note, restarted as the section says.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoteCounter {
    next: [u32; 2],
}

impl NoteCounter {
    pub fn new(first: &NoteSettings) -> NoteCounter {
        NoteCounter {
            next: [first.0[0].start, first.0[1].start],
        }
    }

    pub fn section(&mut self, settings: &NoteSettings) {
        self.restart(settings, Restart::Section);
    }

    pub fn page(&mut self, settings: &NoteSettings) {
        self.restart(settings, Restart::Page);
    }

    fn restart(&mut self, settings: &NoteSettings, at: Restart) {
        for (next, numbering) in self.next.iter_mut().zip(&settings.0) {
            if numbering.restart == at {
                *next = numbering.start;
            }
        }
    }

    pub fn take(&mut self, kind: NoteKind) -> u32 {
        let next = &mut self.next[kind.slot()];
        let number = *next;
        *next = next.saturating_add(1);
        number
    }
}

#[derive(Debug, Clone, Default)]
pub struct Note {
    pub blocks: Vec<Block>,
    /// Marked by the text after its reference (`w:customMarkFollows`), not
    /// numbered.
    pub custom: bool,
    /// Its mark as layout measures it: numbered in document order, by each
    /// section's numbering; empty when custom or never referenced.
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF font check reads it")
    )]
    pub mark: String,
}

/// One kind of note, in its part's order, and the separators.
#[derive(Debug, Clone, Default)]
pub struct NoteStory {
    pub notes: Vec<Note>,
    pub separator: Vec<Block>,
    pub continuation: Vec<Block>,
    /// `w:continuationNotice`, which takes room under a note going on.
    pub notice: Vec<Block>,
    pub separator_spacing: SeparatorSpacing,
    pub continuation_spacing: SeparatorSpacing,
    /// The paragraph sets a spacing property itself, zero and single
    /// included.
    pub separator_own: bool,
    pub continuation_own: bool,
    /// The continuation separator's spacing differs from the separator's
    /// where Word was not measured placing it.
    pub continuation_unlike: bool,
    /// The settings list the separators (`w:footnotePr`'s `w:footnote`), as
    /// Word's own files do; Word places listed and unlisted ones apart.
    pub listed: bool,
}

/// Where a separator's space before and after and its line spacing come
/// from: Word places them differently.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SeparatorSpacing {
    /// None: no space and single lines.
    #[default]
    Plain,
    /// All from the paragraph's own properties.
    Direct,
    /// All from its style or the document's defaults.
    Inherited,
    Mixed,
}

#[derive(Debug, Clone, Default)]
pub struct Notes {
    pub footnotes: NoteStory,
    pub endnotes: NoteStory,
}

impl Notes {
    pub fn story(&self, kind: NoteKind) -> &NoteStory {
        match kind {
            NoteKind::Footnote => &self.footnotes,
            NoteKind::Endnote => &self.endnotes,
        }
    }

    pub fn note(&self, id: NoteId) -> Option<&Note> {
        self.story(id.kind).notes.get(id.index as usize)
    }
}

/// A notes part: its tree, its notes by `w:id` and its separators.
pub(super) struct NotePart<'t> {
    tree: &'t XmlTree,
    hyperlinks: Hyperlinks,
    /// The parts its relationships name, which its pictures draw.
    parts: HashMap<String, Arc<str>>,
    ids: HashMap<String, u32>,
    notes: Vec<NodeId>,
    separator: Option<NodeId>,
    continuation: Option<NodeId>,
    notice: Option<NodeId>,
    listed: bool,
}

impl<'t> NotePart<'t> {
    fn read(
        tree: &'t XmlTree,
        hyperlinks: Hyperlinks,
        parts: HashMap<String, Arc<str>>,
    ) -> NotePart<'t> {
        let mut part = NotePart {
            tree,
            hyperlinks,
            parts,
            ids: HashMap::new(),
            notes: Vec::new(),
            separator: None,
            continuation: None,
            notice: None,
            listed: false,
        };
        for note in tree.child_elements(tree.root()) {
            match w_attr(tree, note, "type") {
                Some("separator") => part.separator = Some(note),
                Some("continuationSeparator") => part.continuation = Some(note),
                Some("continuationNotice") => part.notice = Some(note),
                None | Some("normal") => {
                    if let Some(id) = w_attr(tree, note, "id") {
                        part.ids.insert(id.to_string(), part.notes.len() as u32);
                        part.notes.push(note);
                    }
                }
                _ => {}
            }
        }
        part
    }
}

/// What the builder knows of notes while it reads the stories.
pub(super) struct NoteState<'t> {
    parts: [Option<NotePart<'t>>; 2],
    /// Each section's numbering, in body order.
    sections: Vec<NoteSettings>,
    counter: NoteCounter,
    counted_section: usize,
    /// Each note's mark, from its number in document order.
    marks: [Vec<Option<String>>; 2],
    custom: [Vec<bool>; 2],
    /// The endnote the body cites first, placed first.
    first_endnote: Option<u32>,
    /// The note being read.
    current: Option<NoteId>,
}

impl<'t> NoteState<'t> {
    pub(super) fn read(
        txn: &'t Txn<'_>,
        main: &str,
        settings: Option<&XmlTree>,
        sections: Vec<NoteSettings>,
    ) -> crate::Result<Self> {
        let read = |rel: &str| -> crate::Result<Option<NotePart>> {
            let Some(name) = super::readable(txn.part_related_by(main, rel))?.flatten() else {
                return Ok(None);
            };
            let Some(tree) = super::readable(txn.tree(&name))? else {
                return Ok(None);
            };
            Ok(Some(NotePart::read(
                tree,
                hyperlinks(txn, &name)?,
                related_parts(txn, &name)?,
            )))
        };
        let mut parts = [read(rt::FOOTNOTES)?, read(rt::ENDNOTES)?];
        let names = [("footnotePr", "footnote"), ("endnotePr", "endnote")];
        for (part, (pr, note)) in parts.iter_mut().zip(names) {
            if let Some(part) = part {
                part.listed = settings.is_some_and(|s| {
                    w_child(s, s.root(), pr).is_some_and(|pr| w_child(s, pr, note).is_some())
                });
            }
        }
        let sized = |slot: usize| parts[slot].as_ref().map_or(0, |p| p.notes.len());
        Ok(NoteState {
            marks: [vec![None; sized(0)], vec![None; sized(1)]],
            custom: [vec![false; sized(0)], vec![false; sized(1)]],
            counter: sections.first().map(NoteCounter::new).unwrap_or_default(),
            counted_section: 0,
            first_endnote: None,
            sections,
            parts,
            current: None,
        })
    }

    fn settings(&self, section: usize) -> Option<&NoteSettings> {
        self.sections.get(section).or_else(|| self.sections.last())
    }

    /// The note `w:id` names and its mark, numbered in document order on
    /// the first reference (Word renumbers per page; layout measures the
    /// marks once).
    fn reference(
        &mut self,
        kind: NoteKind,
        id: &str,
        custom: bool,
        section: usize,
    ) -> Option<(NoteId, String)> {
        let slot = kind.slot();
        let index = *self.parts[slot].as_ref()?.ids.get(id)?;
        while self.counted_section < section {
            self.counted_section += 1;
            if let Some(settings) = self.settings(self.counted_section).cloned() {
                self.counter.section(&settings);
            }
        }
        let note = NoteId { kind, index };
        if kind == NoteKind::Endnote {
            self.first_endnote.get_or_insert(index);
        }
        if custom {
            self.custom[slot][index as usize] = true;
        }
        if self.marks[slot][index as usize].is_none() {
            let mark = if custom {
                String::new()
            } else {
                let number = self.counter.take(kind);
                self.settings(section)
                    .map_or_else(|| number.to_string(), |s| s.get(kind).mark(number))
            };
            self.marks[slot][index as usize] = Some(mark);
        }
        Some((note, self.mark(note)))
    }

    fn mark(&self, note: NoteId) -> String {
        self.marks[note.kind.slot()]
            .get(note.index as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
}

/// Whether a note reference takes its mark from the text after it, not a
/// number.
pub(crate) fn custom_mark_follows(tree: &XmlTree, reference: NodeId) -> bool {
    w_attr(tree, reference, "customMarkFollows").is_some_and(|v| matches!(v, "1" | "true" | "on"))
}

impl Builder<'_> {
    /// `w:footnoteReference`/`w:endnoteReference`, or (in a note's own
    /// text) `w:footnoteRef`/`w:endnoteRef`: the note and its mark.
    pub(super) fn note_mark(&mut self, tree: &XmlTree, node: NodeId) -> Option<(NoteId, String)> {
        let local = tree.local_name(node)?;
        let kind = if local.starts_with("footnote") {
            NoteKind::Footnote
        } else {
            NoteKind::Endnote
        };
        if local.ends_with("Ref") {
            let note = self.notes.current.filter(|n| n.kind == kind)?;
            return Some((note, self.notes.mark(note)));
        }
        if self.story != StoryId::Body {
            return None;
        }
        let id = w_attr(tree, node, "id")?;
        let custom = custom_mark_follows(tree, node);
        let section = self.sections_seen;
        self.notes.reference(kind, id, custom, section)
    }

    /// Both notes parts, read after the body so the marks are numbered.
    pub(super) fn note_stories(&mut self) -> Notes {
        let mut stories = [NoteStory::default(), NoteStory::default()];
        for kind in [NoteKind::Footnote, NoteKind::Endnote] {
            let slot = kind.slot();
            let Some(part) = self.notes.parts[slot].take() else {
                continue;
            };
            self.story = kind.story();
            self.hyperlinks = part.hyperlinks;
            self.parts = part.parts;
            let tree = part.tree;
            let story = &mut stories[slot];
            story.listed = part.listed;
            story.separator = self.note_blocks(tree, part.separator);
            story.continuation = self.note_blocks(tree, part.continuation);
            story.notice = self.note_blocks(tree, part.notice);
            (story.separator_spacing, story.separator_own) =
                self.separator_spacing(tree, part.separator, &story.separator);
            (story.continuation_spacing, story.continuation_own) =
                self.separator_spacing(tree, part.continuation, &story.continuation);
            let takes_spacing = kind == NoteKind::Footnote && story.listed && !self.legacy;
            story.continuation_unlike = continuation_unlike(story, takes_spacing);
            if takes_spacing {
                take_spacing(&story.separator, &mut story.continuation);
            }
            if kind == NoteKind::Endnote {
                ignore_space_before(&mut story.separator);
            }
            for (index, node) in part.notes.iter().enumerate() {
                let note = NoteId {
                    kind,
                    index: index as u32,
                };
                self.notes.current = Some(note);
                let mut blocks = self.note_blocks(tree, Some(*node));
                if kind == NoteKind::Endnote && self.notes.first_endnote == Some(note.index) {
                    drop_automatic_space_before(&mut blocks);
                }
                story.notes.push(Note {
                    blocks,
                    custom: self.notes.custom[slot][index],
                    mark: self.notes.mark(note),
                });
            }
            self.notes.current = None;
        }
        let [footnotes, endnotes] = stories;
        Notes {
            footnotes,
            endnotes,
        }
    }

    fn note_blocks(&mut self, tree: &XmlTree, note: Option<NodeId>) -> Vec<Block> {
        let mut blocks = Vec::new();
        if let Some(note) = note {
            // Bookmarks left after the story or note before do not carry over.
            self.loose.clear();
            self.blocks(tree, note, None, &mut blocks);
            super::show_properties(&mut blocks);
        }
        blocks.shrink_to_fit();
        blocks
    }

    fn separator_spacing(
        &self,
        tree: &XmlTree,
        note: Option<NodeId>,
        blocks: &[Block],
    ) -> (SeparatorSpacing, bool) {
        let paragraphs = note
            .into_iter()
            .flat_map(|note| w_children(tree, note, "p"));
        let laid = paras(blocks);
        let (mut direct, mut inherited, mut any_own) = (false, false, false);
        for (p, para) in paragraphs.zip(laid) {
            let ppr = w_child(tree, p, "pPr");
            let own = read_ppr(tree, ppr, &self.fmt.theme.palette);
            let set = [
                (
                    para.before > 0.0 || para.before_auto,
                    own.before.is_some() || own.before_lines.is_some() || own.before_auto.is_some(),
                ),
                (
                    para.after > 0.0 || para.after_auto,
                    own.after.is_some() || own.after_lines.is_some() || own.after_auto.is_some(),
                ),
                (para.line != LineSpacing::Multiple(1.0), own.line.is_some()),
            ];
            any_own |= set.iter().any(|(_, own)| *own);
            for (_, own) in set.into_iter().filter(|(shown, _)| *shown) {
                direct |= own;
                inherited |= !own;
            }
        }
        let spacing = match (direct, inherited) {
            (false, false) => SeparatorSpacing::Plain,
            (true, false) => SeparatorSpacing::Direct,
            (false, true) => SeparatorSpacing::Inherited,
            (true, true) => SeparatorSpacing::Mixed,
        };
        (spacing, any_own)
    }
}

fn paras(blocks: &[Block]) -> impl DoubleEndedIterator<Item = &Para> {
    blocks.iter().filter_map(|block| match block {
        Block::Para(para) => Some(para),
        Block::Table(_) => None,
    })
}

/// Space before the first paragraph and after the last.
fn outer_spacing(blocks: &[Block]) -> (f64, bool, f64, bool) {
    let first = paras(blocks).next();
    let last = paras(blocks).next_back();
    (
        first.map_or(0.0, |p| p.before),
        first.is_some_and(|p| p.before_auto),
        last.map_or(0.0, |p| p.after),
        last.is_some_and(|p| p.after_auto),
    )
}

fn continuation_unlike(story: &NoteStory, takes_spacing: bool) -> bool {
    let lines = |blocks| paras(blocks).map(|p| p.line).collect::<Vec<_>>();
    let outer = outer_spacing(&story.separator) != outer_spacing(&story.continuation);
    let unlike = lines(&story.separator) != lines(&story.continuation) || outer && !takes_spacing;
    unlike && paras(&story.continuation).next().is_some()
}

/// A listed footnote continuation separator takes the separator's space
/// before and after in mode 15 (Word for Mac, `3e-orig` Word checks).
fn take_spacing(separator: &[Block], continuation: &mut [Block]) {
    let (before, before_auto, after, after_auto) = outer_spacing(separator);
    let mut paras: Vec<&mut Para> = continuation
        .iter_mut()
        .filter_map(|block| match block {
            Block::Para(para) => Some(para),
            Block::Table(_) => None,
        })
        .collect();
    if let Some(first) = paras.first_mut() {
        first.before = before;
        first.before_auto = before_auto;
    }
    if let Some(last) = paras.last_mut() {
        last.after = after;
        last.after_auto = after_auto;
    }
}

/// The first endnote placed, like the first footnote of a page, opens
/// without automatic (HTML) space before; later ones keep it (Word for Mac,
/// `an03`, `an09`, `an14`).
fn drop_automatic_space_before(blocks: &mut [Block]) {
    if let Some(Block::Para(para)) = blocks.first_mut()
        && para.before_auto
    {
        para.before = 0.0;
        para.before_auto = false;
    }
}

/// Word for Mac ignores the endnote separator's space before.
fn ignore_space_before(separator: &mut [Block]) {
    if let Some(Block::Para(para)) = separator.first_mut() {
        para.before = 0.0;
        para.before_auto = false;
    }
}
