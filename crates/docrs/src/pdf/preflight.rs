//! The scan behind [`preflight`]: every construct of the body, the headers
//! and footers the sections show, and the footnotes and endnotes, with the
//! formatting their styles give them, sorted into drawn, not drawn yet, and
//! unsupported in v1.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use super::nav::{LINK_SCHEMES, bookmark_key, is_document_start, scheme};
use super::{
    FOOTNOTE_LAYOUT_UNSUPPORTED, NOT_YET_DRAWN, PdfLocation, PdfReport, SAMPLE_CHARS, Tally,
};
use crate::layout::model::{
    self, CAMBRIA_MATH, FooterBlock, Formatting, Frame, Link, NoteKind, NotePosition, NoteSettings,
    ParaFormat, Parts, RPr, StoryRef, TableCtx, approximated, custom_mark_follows, diagonal,
    field_link, horizontal, linear_text, linearize, on_off, patterned, section_properties,
    story_references,
};
use crate::layout::{
    DECORATION_APPROXIMATED, FIELD_FORMAT_APPROXIMATED, FieldShown, Properties,
    UNMEASURED_PROPERTY, Unmeasured, field_lock_holds, field_locked, field_properties,
    field_saved_in_body, field_shown,
};
use crate::package::rels::{Relationship, base_uri, rt, source_part_name};
use crate::txn::Txn;
use crate::wml::{
    A, M, MC, PIC, R, W, WP, chosen_alternative, first_choice_children, paragraph_text, w_attr,
    w_child,
};
use crate::xml::{NodeData, NodeId, XmlTree};
use crate::{Document, Result};

const VML: &str = "urn:schemas-microsoft-com:vml";
const W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const OFFICE: &str = "urn:schemas-microsoft-com:office:office";
const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const WPG: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";
const WPC: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas";
const PICTURE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const CHART_URIS: &[&str] = &[
    "http://schemas.openxmlformats.org/drawingml/2006/chart",
    "http://schemas.microsoft.com/office/drawing/2014/chartex",
];
const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

const CHART: &str = "pdf_chart_skipped";
const SMARTART: &str = "pdf_smartart_skipped";
const OBJECT: &str = "pdf_object_skipped";
const SHAPE: &str = "pdf_shape_skipped";
const TEXT_BOX: &str = "pdf_text_box_skipped";
const WATERMARK: &str = "pdf_watermark_skipped";
const COLUMNS: &str = "pdf_columns_ignored";
const WRAP: &str = crate::layout::WRAP_IGNORED;
const EQUATION: &str = "pdf_equation_linearized";
const IMAGE: &str = "pdf_image_unsupported";
const TEXT: &str = "pdf_text_unsupported";
const LAYOUT: &str = crate::layout::FEATURE_IGNORED;
const REVISIONS: &str = "pdf_revisions_flattened";
const FIELD: &str = "pdf_field_cached";
const LINK: &str = "pdf_link_scheme_skipped";
const LINK_TARGET: &str = "pdf_link_target_missing";
const JUSTIFY: &str = "pdf_justification_unsupported";
const FALLBACK: &str = "pdf_drawing_fallback_used";
const NUMBER_FORMAT: &str = crate::layout::FIELD_FORMAT_APPROXIMATED;
const NOTE_MISSING: &str = "pdf_note_reference_dropped";

const RTL: &str = "right-to-left text";
const TABLE_BORDER: &str = "table border";
const DIAGONAL: &str = "diagonal cell border";
const TABLE_SHADING: &str = "table shading";
pub(super) const CELL_PARAGRAPH_BOX: &str = "paragraph border or shading in a table cell";
pub(super) const POSITIONAL_TAB: &str = "positional tab";

/// Subjects the painter draws; each painter PR adds its own.
const DRAWN: &[&str] = &["text", "tab", "line break", "page break", "list", TEXT_LINK];

/// A hyperlink on text, and a click on a picture or shape.
const TEXT_LINK: &str = "link";
const OBJECT_LINK: &str = "picture link";

/// What a PDF of `document` would leave out or change. Reads only.
pub fn preflight(document: &Document) -> Result<PdfReport> {
    let txn = Txn::new(document);
    let main = document.package().main_part_name();
    let tree = txn.tree(main)?;
    let body = w_child(tree, tree.root(), "body");
    let settings = related(&txn, main, rt::SETTINGS)?;
    let formatting = Formatting::read(
        related(&txn, main, rt::STYLES)?,
        related(&txn, main, rt::NUMBERING)?,
        related(&txn, main, rt::THEME)?,
        settings,
    );
    let mut scan = Scan::new(&txn, formatting)?;
    scan.balances_byte_widths =
        settings.is_some_and(|s| compat_on(s, "balanceSingleByteDoubleByteWidth"));
    scan.html_spacing = !settings.is_some_and(|s| compat_on(s, "doNotUseHTMLParagraphAutoSpacing"));
    scan.unmeasured = Unmeasured::read(tree, settings);
    for (slot, rel) in [rt::FOOTNOTES, rt::ENDNOTES].into_iter().enumerate() {
        if let Some(notes) = related(&txn, main, rel)? {
            scan.note_ids[slot] = normal_note_ids(notes);
        }
    }
    scan.story(main, "body", tree, body.unwrap_or(tree.root()))?;
    let setting = |name: &str| {
        settings.is_some_and(|s| w_child(s, s.root(), name).is_some_and(|n| on_off(s, n)))
    };
    if let Some(body) = body {
        for (part, kind) in shown_stories(&txn, main, tree, body, setting("evenAndOddHeaders"))? {
            let story = txn.tree(&part)?;
            scan.story(&part, kind, story, story.root())?;
        }
    }
    for (rel, kind) in [(rt::FOOTNOTES, "footnotes"), (rt::ENDNOTES, "endnotes")] {
        if let Some(part) = txn.part_related_by(main, rel)? {
            scan.notes(&part, kind, txn.tree(&part)?)?;
        }
    }
    if setting("autoHyphenation") {
        scan.note_at(LAYOUT, "automatic hyphenation", false, None);
    }
    if setting("bookFoldPrinting") || setting("bookFoldRevPrinting") {
        scan.note_at(LAYOUT, "book fold printing", false, None);
    }
    if let Some(body) = body {
        scan.note_placement(tree, body, settings);
        scan.nested_notes(&txn, main, tree, body)?;
    }
    Ok(scan.finish())
}

/// [`preflight`], with the work it took: children listed and relationships
/// read (`test-support` feature).
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub fn preflight_work_for_tests(document: &Document) -> Result<(PdfReport, u64)> {
    let before = crate::xml::tree::work();
    let report = preflight(document)?;
    Ok((report, crate::xml::tree::work() - before))
}

fn related<'t>(txn: &'t Txn<'_>, main: &str, rel: &str) -> Result<Option<&'t XmlTree>> {
    match txn.part_related_by(main, rel)? {
        Some(part) => Ok(Some(txn.tree(&part)?)),
        None => Ok(None),
    }
}

/// The `w:id` of each note a notes part holds, separators left out.
fn normal_note_ids(tree: &XmlTree) -> HashSet<String> {
    tree.child_elements(tree.root())
        .filter(|&note| w_attr(tree, note, "type").is_none_or(|t| t == "normal"))
        .filter_map(|note| w_attr(tree, note, "id").map(str::to_string))
        .collect()
}

/// Whether a note holds anything drawn: a run with more than its
/// properties.
fn has_content(tree: &XmlTree, note: NodeId) -> bool {
    tree.descendants(note)
        .filter(|&n| tree.is(n, W, "r"))
        .any(|run| tree.child_elements(run).any(|c| !tree.is(c, W, "rPr")))
}

/// The headers and footers some page shows, with their kind: each
/// section's own, else the previous section's of the same type; first-page
/// ones only with `w:titlePg`, even-page ones only with
/// `w:evenAndOddHeaders`.
fn shown_stories(
    txn: &Txn<'_>,
    main: &str,
    tree: &XmlTree,
    body: NodeId,
    even_pages: bool,
) -> Result<Vec<(String, &'static str)>> {
    let rels = txn.resolved_relationships(main)?;
    let mut current: HashMap<(&str, String), &str> = HashMap::new();
    let mut shown: Vec<(String, &'static str)> = Vec::new();
    for sect in section_properties(tree, body) {
        for StoryRef { kind, which, part } in story_references(tree, sect, &rels) {
            current.insert((kind, which), part);
        }
        let first_page = w_child(tree, sect, "titlePg").is_some_and(|t| on_off(tree, t));
        let pages = [
            ("default", true),
            ("first", first_page),
            ("even", even_pages),
        ];
        for kind in ["header", "footer"] {
            for (which, _) in pages.iter().filter(|(_, on)| *on) {
                if let Some(part) = current.get(&(kind, which.to_string()))
                    && !shown.iter().any(|(s, _)| s == part)
                {
                    shown.push((part.to_string(), kind));
                }
            }
        }
    }
    Ok(shown)
}

/// A complex field: its instruction so far, and whether the instruction
/// is still open (before `separate`).
struct Field {
    instruction: String,
    open: bool,
    /// `w:fldLock`: Word keeps its result.
    locked: bool,
    /// [`Unmeasured`].
    unmeasured: bool,
    /// A contents: `Some(true)` when it has `\n` (entries without numbers).
    toc: Option<bool>,
}

/// A paragraph of a contents' result: whether it has text, a digit, a tab, a
/// page reference field, and whether its contents has `\n`.
#[derive(Default)]
struct TocEntry {
    in_toc: bool,
    unnumbered: bool,
    text: bool,
    digit: bool,
    tab: bool,
    page_ref: bool,
    /// The text so far ends in a digit, no tab after it.
    ends_in_digit: bool,
    /// A number as text just before a page reference field.
    number_before_ref: bool,
}

/// A table being walked: its style context and the rows seen.
struct TableScan {
    ctx: TableCtx,
    look_first_row: bool,
    rows: usize,
    /// Leading header rows, each with the first row's look.
    heads: usize,
}

struct Scan<'s, 'd> {
    txn: &'s Txn<'d>,
    formatting: Formatting,
    /// The document's, which property fields show.
    properties: Properties,
    /// Of the body's fields.
    unmeasured: Unmeasured,
    /// `w:balanceSingleByteDoubleByteWidth`.
    balances_byte_widths: bool,
    /// Automatic (HTML) paragraph spacing applies: no
    /// `w:doNotUseHTMLParagraphAutoSpacing`.
    html_spacing: bool,
    part: Rc<str>,
    kind: &'static str,
    /// The current part's relationships by id.
    rels: HashMap<String, Relationship>,
    /// The current part's relationships as links, read once by id.
    links: HashMap<String, Target>,
    /// The current part's relationships as pictures, read once by id:
    /// `None` when the package holds no such part, else the format a PDF
    /// does not draw.
    images: HashMap<String, Option<Option<&'static str>>>,
    ordinal: usize,
    /// Subjects noted once per paragraph, for the current one.
    in_paragraph: Vec<(&'static str, &'static str)>,
    para_rpr: RPr,
    tables: Vec<TableScan>,
    /// Drawn text boxes being read.
    text_boxes: u32,
    /// The footer's top-level blocks read, with their paragraph ordinals.
    footer_blocks: Vec<(FooterBlock, usize)>,
    /// The footer's paragraphs that report a frame whatever surrounds them.
    footer_frames: Vec<usize>,
    /// Rows times grid columns (and one) of the tables read.
    grid_slots: u64,
    fields: Vec<Field>,
    /// The current paragraph, when it is in a contents' result.
    toc_entry: TocEntry,
    /// By [`bookmark_key`].
    bookmarks: HashSet<String>,
    /// Links to bookmarks with their subject, checked once every story is
    /// read.
    anchors: Vec<AnchorLink>,
    /// The first page number or page reference field Word computes.
    page_field: Option<PdfLocation>,
    /// A section numbers its pages with chapter numbers (`w:chapStyle`).
    chapters: bool,
    /// The footnotes' and endnotes' ids ([`normal_note_ids`]).
    note_ids: [HashSet<String>; 2],
    tally: Tally,
}

impl<'s, 'd> Scan<'s, 'd> {
    fn new(txn: &'s Txn<'d>, formatting: Formatting) -> Result<Self> {
        Ok(Scan {
            txn,
            formatting,
            properties: field_properties(txn)?,
            unmeasured: Unmeasured::default(),
            balances_byte_widths: false,
            html_spacing: true,
            part: "".into(),
            kind: "body",
            rels: HashMap::new(),
            links: HashMap::new(),
            images: HashMap::new(),
            ordinal: 0,
            in_paragraph: Vec::new(),
            para_rpr: RPr::default(),
            tables: Vec::new(),
            text_boxes: 0,
            footer_blocks: Vec::new(),
            footer_frames: Vec::new(),
            grid_slots: 0,
            fields: Vec::new(),
            toc_entry: TocEntry::default(),
            bookmarks: HashSet::new(),
            anchors: Vec::new(),
            page_field: None,
            chapters: false,
            note_ids: [HashSet::new(), HashSet::new()],
            tally: Tally::default(),
        })
    }

    fn story(
        &mut self,
        part: &str,
        kind: &'static str,
        tree: &XmlTree,
        root: NodeId,
    ) -> Result<()> {
        self.enter(part, kind)?;
        self.walk(tree, root)?;
        self.close_fields();
        self.note_footer_frames();
        Ok(())
    }

    /// A footer's top level: neither in a table nor in a text box.
    fn footer_top(&self) -> bool {
        self.kind == "footer" && self.tables.is_empty() && self.text_boxes == 0
    }

    /// A footer's frames that layout does not place beside its lines, in
    /// document order: those [`model::beside_runs`] leaves in the flow
    /// with the others.
    fn note_footer_frames(&mut self) {
        let blocks = std::mem::take(&mut self.footer_blocks);
        let mut frames = std::mem::take(&mut self.footer_frames);
        let kinds: Vec<FooterBlock> = blocks.iter().map(|(kind, _)| *kind).collect();
        for (range, _, _) in model::beside_runs(&kinds)
            .into_iter()
            .filter(|run| run.2.is_none())
        {
            frames.extend(blocks[range].iter().map(|(_, at)| *at));
        }
        frames.sort_unstable();
        let ordinal = self.ordinal;
        for at in frames {
            self.ordinal = at;
            self.note(LAYOUT, "frames");
        }
        self.ordinal = ordinal;
    }

    /// Footnotes, endnotes and their separators. Layout does not draw a
    /// continuation notice, nor keep room for it: one with content refuses.
    fn notes(&mut self, part: &str, kind: &'static str, tree: &XmlTree) -> Result<()> {
        self.enter(part, kind)?;
        for note in tree.child_elements(tree.root()) {
            if w_attr(tree, note, "type") != Some("continuationNotice") {
                self.walk(tree, note)?;
            } else if has_content(tree, note) {
                self.note(FOOTNOTE_LAYOUT_UNSUPPORTED, "a continuation notice");
            }
        }
        self.close_fields();
        Ok(())
    }

    /// Notes the layout puts only at the foot of the page or after the last
    /// block, in one column.
    /// Notes referenced only from another note: layout lays out the notes
    /// the body refers to.
    fn nested_notes(
        &mut self,
        txn: &Txn<'_>,
        main: &str,
        tree: &XmlTree,
        body: NodeId,
    ) -> Result<()> {
        let kinds = ["footnoteReference", "endnoteReference"];
        let references = |tree: &XmlTree, root: NodeId| -> Vec<(&'static str, String)> {
            tree.descendants(root)
                .filter_map(|n| {
                    let kind = kinds.into_iter().find(|k| tree.is(n, W, k))?;
                    Some((kind, w_attr(tree, n, "id")?.to_string()))
                })
                .collect()
        };
        let cited: HashSet<_> = references(tree, body).into_iter().collect();
        for rel in [rt::FOOTNOTES, rt::ENDNOTES] {
            let Some(notes) = related(txn, main, rel)? else {
                continue;
            };
            for _ in 0..uncited(&cited, references(notes, notes.root())) {
                self.note_at(
                    FOOTNOTE_LAYOUT_UNSUPPORTED,
                    "notes referenced only from a note",
                    false,
                    None,
                );
            }
        }
        Ok(())
    }

    fn note_placement(&mut self, tree: &XmlTree, body: NodeId, settings: Option<&XmlTree>) {
        let referenced = |local: &str| tree.descendants(body).any(|n| tree.is(n, W, local));
        let document = NoteSettings::document(settings);
        let sects = section_properties(tree, body);
        let mut sections: Vec<NoteSettings> =
            sects.iter().map(|s| document.section(tree, *s)).collect();
        if sections.is_empty() {
            sections.push(document);
        }
        let placed = |kind: NoteKind, position: NotePosition| {
            sections.iter().any(|s| s.get(kind).position == position)
        };
        let mut misplaced = Vec::new();
        if referenced("footnoteReference") {
            if placed(NoteKind::Footnote, NotePosition::BeneathText) {
                misplaced.push("footnotes beneath the text");
            }
            if sects.iter().any(|s| footnote_columns(tree, *s) > 1) {
                misplaced.push("footnote columns");
            }
        }
        if referenced("endnoteReference")
            && sects.len() > 1
            && placed(NoteKind::Endnote, NotePosition::SectionEnd)
        {
            misplaced.push("endnotes at section ends");
        }
        for subject in misplaced {
            self.note_at(FOOTNOTE_LAYOUT_UNSUPPORTED, subject, false, None);
        }
        for (kind, local) in [
            (NoteKind::Footnote, "footnoteReference"),
            (NoteKind::Endnote, "endnoteReference"),
        ] {
            let numbered = tree
                .descendants(body)
                .any(|n| tree.is(n, W, local) && !custom_mark_follows(tree, n));
            if numbered && sections.iter().any(|s| !s.get(kind).writes_format()) {
                self.note_at(NUMBER_FORMAT, "note number format", false, None);
            }
        }
    }

    /// A reference layout leaves out: in a header or footer, which Word
    /// does not allow, or to a note the document does not have.
    fn note_reference(&mut self, tree: &XmlTree, node: NodeId, slot: usize) {
        let known = w_attr(tree, node, "id").is_some_and(|id| self.note_ids[slot].contains(id));
        if matches!(self.kind, "header" | "footer") || !known {
            self.note(NOTE_MISSING, "note reference");
        }
    }

    fn enter(&mut self, part: &str, kind: &'static str) -> Result<()> {
        self.part = part.into();
        self.kind = kind;
        self.rels = self
            .txn
            .relationships(part)?
            .into_iter()
            .map(|rel| (rel.id.clone(), rel))
            .collect();
        self.links.clear();
        self.images.clear();
        self.ordinal = 0;
        self.in_paragraph.clear();
        self.para_rpr = RPr::default();
        self.tables.clear();
        self.fields.clear();
        self.toc_entry = TocEntry::default();
        Ok(())
    }

    fn walk(&mut self, tree: &XmlTree, node: NodeId) -> Result<()> {
        for alternate in tree.child_elements(node) {
            if let Some(subject) = drawing_fallback(tree, alternate) {
                self.note(FALLBACK, subject);
            }
        }
        for child in first_choice_children(tree, node) {
            if self.visit(tree, child)? {
                self.walk(tree, child)?;
                if tree.is(child, W, "tbl") {
                    self.tables.pop();
                }
            }
            if tree.is(child, W, "p") {
                self.toc_entry_end();
            }
        }
        Ok(())
    }

    /// Note what `node` is; true when its children still need a look.
    fn visit(&mut self, tree: &XmlTree, node: NodeId) -> Result<bool> {
        let Some(local) = tree.local_name(node) else {
            return Ok(false);
        };
        Ok(match tree.ns_uri(node) {
            Some(W) => self.wordml(tree, node, local),
            Some(M) if local == "oMath" => {
                if !deleted(tree, node) {
                    self.equation(&linear_text(&linearize(tree, node, CAMBRIA_MATH)));
                }
                false
            }
            Some(WP) if matches!(local, "inline" | "anchor") => self.drawing(tree, node),
            Some(A) if local == "graphicData" => self.graphic(tree, node),
            Some(PIC) if local == "pic" => {
                let blip = tree
                    .descendants(node)
                    .find(|&n| tree.is(n, A, "blip"))
                    .and_then(|blip| tree.attr(blip, Some(R), "embed"));
                self.image(blip, true);
                false
            }
            Some(WPS) if local == "wsp" => {
                if let Some(content) = self.drawn_text_box(tree, node) {
                    self.text_box_content(tree, content)?;
                } else if let Some(text_box) =
                    tree.descendants(node).find(|&n| tree.is(n, WPS, "txbx"))
                {
                    self.text_box(tree, text_box);
                } else {
                    self.note(SHAPE, "shape");
                }
                false
            }
            Some(WPG) if local == "wgp" => {
                self.note(SHAPE, "shape group");
                false
            }
            Some(WPC) if local == "wpc" => {
                self.note(SHAPE, "drawing canvas");
                false
            }
            Some(VML) => {
                if local != "shapetype" {
                    self.vml(tree, node);
                }
                false
            }
            _ => true,
        })
    }

    fn wordml(&mut self, tree: &XmlTree, node: NodeId, local: &str) -> bool {
        let parent = tree.parent(node).and_then(|p| tree.local_name(p));
        let val = w_attr(tree, node, "val");
        let on = on_off(tree, node);
        match local {
            "p" => self.paragraph(tree, node),
            "r" => self.run(tree, node),
            "tbl" => self.table(tree, node),
            "tr" if !model::row_deleted(tree, node) => {
                if let Some(table) = self.tables.last_mut() {
                    table.rows += 1;
                    table.ctx.parts =
                        Parts::first_row(table.look_first_row && table.rows <= table.heads.max(1));
                }
            }
            "t" => {
                self.text(&text_of(tree, node));
                return false;
            }
            "pgNumType" if parent == Some("sectPr") => {
                self.chapters |= w_attr(tree, node, "chapStyle").is_some()
            }
            "tab" if parent == Some("r") => {
                self.note_once(NOT_YET_DRAWN, "tab");
                self.toc_entry.ends_in_digit = false;
                self.toc_entry.tab = true;
            }
            "ptab" => self.note_once(LAYOUT, POSITIONAL_TAB),
            "br" if matches!(w_attr(tree, node, "type"), Some("page" | "column")) => {
                self.note(NOT_YET_DRAWN, "page break")
            }
            "br" | "cr" => self.note_once(NOT_YET_DRAWN, "line break"),
            "tblpPr" => self.note(LAYOUT, "floating tables"),
            "tblCellSpacing" if spaced(tree, node) => self.note(LAYOUT, "cell spacing"),
            "tblBorders" | "tcBorders" if !in_deleted_cell(tree, node) => {
                if approximated(tree, node) {
                    self.note(DECORATION_APPROXIMATED, TABLE_BORDER);
                }
                if diagonal(tree, node) {
                    self.note(NOT_YET_DRAWN, DIAGONAL);
                }
            }
            // Word draws no fill from a row exception's shading, nor does the PDF.
            "shd"
                if matches!(parent, Some("tblPr" | "tcPr"))
                    && patterned(tree, node)
                    && !in_deleted_cell(tree, node) =>
            {
                self.note(DECORATION_APPROXIMATED, TABLE_SHADING)
            }
            "bidiVisual" if on => self.note(TEXT, RTL),
            "bidi" if parent == Some("sectPr") && on => self.note(TEXT, RTL),
            "bdo" | "dir" if val == Some("rtl") => self.note_once(TEXT, RTL),
            "textDirection" if parent == Some("tcPr") && !horizontal(val) => {
                self.note(LAYOUT, "rotated cell text")
            }
            "textDirection" if parent == Some("sectPr") && !horizontal(val) => {
                self.note(LAYOUT, "rotated text")
            }
            "hyperlink" => self.hyperlink(tree, node),
            "bookmarkStart" => {
                if let Some(name) = w_attr(tree, node, "name") {
                    self.bookmarks.insert(bookmark_key(name));
                }
            }
            "footnoteReference" => self.note_reference(tree, node, 0),
            "endnoteReference" => self.note_reference(tree, node, 1),
            "fldSimple" => {
                let instruction = w_attr(tree, node, "instr").unwrap_or("");
                let unmeasured = self.unmeasured.holds(tree, node, self.kind == "body");
                self.field(instruction, field_locked(tree, node), unmeasured, true)
            }
            "fldChar" => {
                let unmeasured = self.unmeasured.holds(tree, node, self.kind == "body");
                let kind = w_attr(tree, node, "fldCharType");
                self.field_char(kind, field_locked(tree, node), unmeasured)
            }
            "instrText" => {
                if let Some(field) = self.fields.last_mut().filter(|f| f.open) {
                    field.instruction.push_str(&text_of(tree, node));
                }
                return false;
            }
            "pgNum" => self.note(NOT_YET_DRAWN, "field"),
            "dayShort" | "dayLong" | "monthShort" | "monthLong" | "yearShort" | "yearLong" => {
                self.note(FIELD, "DATE")
            }
            "ins" | "del" | "moveFrom" | "moveTo" | "cellIns" | "cellDel" | "cellMerge" => {
                self.note(REVISIONS, "tracked change")
            }
            "rPrChange" | "pPrChange" | "sectPrChange" | "tblPrChange" | "tblGridChange"
            | "trPrChange" | "tcPrChange" | "tblPrExChange" | "numberingChange" => {
                self.note(REVISIONS, "tracked change");
                return false;
            }
            "commentReference" => self.note(REVISIONS, "comment"),
            "object" | "control" | "altChunk" => {
                let subject = match local {
                    "object" => "OLE object",
                    "control" => "ActiveX control",
                    _ => "imported document",
                };
                self.note(OBJECT, subject);
                return false;
            }
            "contentPart" => {
                self.note(SHAPE, "ink");
                return false;
            }
            "ruby" => self.note_once(TEXT, "ruby text"),
            "cols" if columns(tree, node) > 1 => self.note(COLUMNS, "multi-column section"),
            "lnNumType" => self.note(LAYOUT, "line numbers"),
            "pgBorders" => self.note(LAYOUT, "page borders"),
            "vAlign" if parent == Some("sectPr") && val == Some("both") => {
                self.note(LAYOUT, "vertical page justification")
            }
            "delText" | "delInstrText" => return false,
            _ => {}
        }
        true
    }

    /// A paragraph's effective properties: docDefaults, the table style,
    /// the style chain, the numbering level and direct formatting.
    fn paragraph(&mut self, tree: &XmlTree, p: NodeId) {
        self.ordinal += 1;
        self.in_paragraph.clear();
        self.toc_entry = TocEntry::default();
        let table = self.tables.last().map(|t| &t.ctx);
        let ParaFormat { ppr, rpr, .. } = self.formatting.paragraph(tree, p, table);
        if ppr.page_break_before == Some(true) {
            self.note(NOT_YET_DRAWN, "page break");
        }
        if ppr.num.as_ref().is_some_and(|(id, _)| &**id != "0") {
            self.note(NOT_YET_DRAWN, "list");
        }
        if ppr.barred() {
            self.note(NOT_YET_DRAWN, "border");
        }
        if ppr.border_approximated() {
            self.note(DECORATION_APPROXIMATED, "paragraph border");
        }
        if !self.tables.is_empty() && ppr.boxed() {
            self.note(DECORATION_APPROXIMATED, CELL_PARAGRAPH_BOX);
        }
        let frame = match ppr.frame {
            Some(Frame::Frame(place)) => Some(place),
            Some(Frame::DropCap) | None => None,
        };
        if self.footer_top() {
            let block = FooterBlock::Para {
                frame,
                spaced: ppr.opens_with_space(self.html_spacing),
            };
            self.footer_blocks.push((block, self.ordinal));
        }
        let placeable = self.footer_top() && frame.is_some_and(|f| f.beside_footer_lines());
        match ppr.frame {
            Some(Frame::DropCap) => self.note(LAYOUT, "drop caps"),
            Some(Frame::Frame(_)) if self.kind == "footer" && !placeable => {
                self.footer_frames.push(self.ordinal)
            }
            Some(Frame::Frame(_)) if !placeable => self.note(LAYOUT, "frames"),
            Some(Frame::Frame(_)) | None => {}
        }
        if ppr.bidi == Some(true) {
            self.note_once(TEXT, RTL);
        }
        if ppr.rotated == Some(true) {
            self.note(LAYOUT, "rotated text");
        }
        if ppr.mirror == Some(true) {
            self.note(LAYOUT, "mirrored indents");
        }
        if ppr.justified_otherwise() {
            self.note(JUSTIFY, "distributed justification");
        }
        self.para_rpr = rpr;
    }

    fn run(&mut self, tree: &XmlTree, r: NodeId) {
        let rpr = self.formatting.run(tree, r, &self.para_rpr);
        if rpr.rtl == Some(true) {
            self.note_once(TEXT, RTL);
        }
        if rpr.bordered() {
            self.note_once(NOT_YET_DRAWN, "border");
        }
    }

    /// A table and what of its style the PDF changes; direct table
    /// properties are noted as the walk reaches them.
    fn table(&mut self, tree: &XmlTree, tbl: NodeId) {
        if self.footer_top() {
            self.footer_blocks.push((FooterBlock::Table, self.ordinal));
        }
        let format = self.formatting.table(tree, tbl);
        let marks = format.style.marks;
        if marks.approximated {
            self.note(DECORATION_APPROXIMATED, TABLE_BORDER);
        }
        let max = self.txn.document().package().limits().max_xml_nodes;
        let slots = (&mut self.grid_slots, max);
        if model::unmeasured_join(&mut self.formatting, tree, tbl, slots) {
            self.note(DECORATION_APPROXIMATED, "table border join");
        }
        if marks.diagonal {
            self.note(NOT_YET_DRAWN, DIAGONAL);
        }
        if marks.patterned {
            self.note(DECORATION_APPROXIMATED, TABLE_SHADING);
        }
        if marks.boxed_paragraph {
            self.note(DECORATION_APPROXIMATED, CELL_PARAGRAPH_BOX);
        }
        if marks.floating {
            self.note(LAYOUT, "floating tables");
        }
        if marks.bidi {
            self.note(TEXT, RTL);
        }
        self.tables.push(TableScan {
            ctx: TableCtx::new(&format, Parts::default()),
            look_first_row: format.look.first_row(),
            rows: 0,
            heads: model::header_rows(tree, tbl),
        });
    }

    fn text(&mut self, text: &str) {
        if !text.is_empty() {
            self.note_once(NOT_YET_DRAWN, "text");
        }
        if let Some(unnumbered) = self.in_toc() {
            let entry = &mut self.toc_entry;
            entry.in_toc = true;
            entry.unnumbered |= unnumbered;
            entry.text |= !text.trim().is_empty();
            entry.digit |= text.chars().any(|c| c.is_ascii_digit());
            if let Some(last) = text.trim_end().chars().last() {
                entry.ends_in_digit = last.is_ascii_digit();
            }
        }
        self.scripts(text);
    }

    /// An equation, quoted as the line of text the PDF shows.
    fn equation(&mut self, linear: &str) {
        self.note_with(EQUATION, "equation", linear.to_string());
        self.scripts(linear);
    }

    fn scripts(&mut self, text: &str) {
        for ch in text.chars() {
            if let Some(script) = unsupported_script(ch) {
                self.note_once(TEXT, script);
            }
        }
    }

    fn hyperlink(&mut self, tree: &XmlTree, node: NodeId) {
        match tree
            .attr(node, Some(R), "id")
            .filter(|id| self.rels.contains_key(*id))
        {
            Some(id) => self.relationship_link(id, TEXT_LINK),
            None => {
                if let Some(anchor) = w_attr(tree, node, "anchor") {
                    self.anchor(anchor.into(), TEXT_LINK);
                }
            }
        }
    }

    /// A relationship's target, kept once however many links name it.
    fn relationship_link(&mut self, id: &str, subject: &'static str) {
        let target = match self.links.get(id) {
            Some(target) => target.clone(),
            None => {
                let target = Target::read(&self.rels[id].target);
                self.links.insert(id.to_string(), target.clone());
                target
            }
        };
        self.target(target, subject);
    }

    fn link(&mut self, target: &str, subject: &'static str) {
        self.target(Target::read(target), subject);
    }

    fn target(&mut self, target: Target, subject: &'static str) {
        match target {
            Target::Anchor(anchor) => self.anchor(anchor, subject),
            Target::Drawn => self.note(NOT_YET_DRAWN, subject),
            Target::Skipped(sample) => self.note_with(LINK, subject, sample),
        }
    }

    fn anchor(&mut self, anchor: Rc<str>, subject: &'static str) {
        self.note(NOT_YET_DRAWN, subject);
        self.anchors.push(AnchorLink {
            anchor,
            subject,
            part: self.part.clone(),
            ordinal: self.ordinal,
            kind: self.kind,
        });
    }

    /// `Some` in a contents' result: whether its contents has `\n`.
    fn in_toc(&self) -> Option<bool> {
        self.fields.iter().filter(|f| !f.open).find_map(|f| f.toc)
    }

    /// A contents entry whose number is not a page reference field, or
    /// that has a number as text before one, shows its saved number. One
    /// without a number (no digit, and no tab or `\n`) is drawn as it is.
    fn toc_entry_end(&mut self) {
        let entry = std::mem::take(&mut self.toc_entry);
        let saved = !entry.page_ref || entry.number_before_ref;
        let numbered = entry.digit || (entry.tab && !entry.unnumbered);
        if entry.in_toc && entry.text && saved && numbered {
            self.note(FIELD, "TOC");
        }
    }

    fn field_char(&mut self, kind: Option<&str>, locked: bool, unmeasured: bool) {
        match kind {
            Some("begin") => self.fields.push(Field {
                instruction: String::new(),
                open: true,
                locked,
                unmeasured,
                toc: None,
            }),
            Some("separate") => self.close_instruction(),
            Some("end") => {
                self.close_instruction();
                self.fields.pop();
            }
            _ => {}
        }
    }

    fn close_instruction(&mut self) {
        if let Some(field) = self.fields.last_mut().filter(|f| f.open) {
            field.open = false;
            let locked = field.locked;
            let unmeasured = field.unmeasured;
            let instruction = std::mem::take(&mut field.instruction);
            self.field(&instruction, locked, unmeasured, false);
        }
    }

    /// Fields a story leaves without `end`: the PDF shows what layout
    /// read of them, not what Word would.
    fn close_fields(&mut self) {
        while !self.fields.is_empty() {
            self.close_instruction();
            self.fields.pop();
            self.note(FIELD, "field without an end");
        }
    }

    /// `unmeasured`: [`Unmeasured`].
    /// `simple`: a `w:fldSimple`, whose result holds no field.
    fn field(&mut self, instruction: &str, locked: bool, unmeasured: bool, simple: bool) {
        let locked = locked && field_lock_holds(instruction, self.kind);
        let property = field_saved_in_body(instruction, self.kind, &self.properties);
        // The fields around this one: a complex field is itself the last.
        let outer = self.fields.len() - usize::from(!simple);
        let nested = self.fields[..outer].iter().any(|f| !f.open);
        // Word was not measured on an endnote's property field, nor on one
        // inside another field's result. As layout warns: not of a field
        // inside another's instruction.
        let doubted = unmeasured || nested || self.kind == "endnotes";
        if property && doubted && !locked && !self.fields.iter().any(|f| f.open) {
            self.note(FIELD, UNMEASURED_PROPERTY);
        }
        // With no saved result such a field shows nothing.
        let saved = locked || property && !unmeasured;
        if !saved && char_formatted(instruction) {
            self.note(NUMBER_FORMAT, "field CHARFORMAT");
        }
        let command = instruction
            .split(|c: char| c.is_whitespace() || c == '\\')
            .find(|token| !token.is_empty())
            .unwrap_or("")
            .to_ascii_uppercase();
        match command.as_str() {
            // A contents is drawn as its entries; each entry's number is
            // computed when it is a page reference field.
            "TOC" if simple => self.note(FIELD, "TOC"),
            "TOC" => {
                let unnumbered = instruction
                    .split_whitespace()
                    .any(|word| word.eq_ignore_ascii_case("\\n"));
                if let Some(field) = self.fields.last_mut() {
                    field.toc = Some(unnumbered);
                }
            }
            "HYPERLINK" => {
                match field_link(instruction) {
                    Some(Link::Uri(target)) => self.link(&target, TEXT_LINK),
                    Some(Link::Anchor(anchor)) => self.anchor(anchor.into(), TEXT_LINK),
                    // The target is a nested field's result, unknown here.
                    _ => self.note_with(LINK, "link", "computed".to_string()),
                }
            }
            command => match field_shown(instruction, &self.properties) {
                FieldShown::Property(_) if saved => {}
                FieldShown::Property(value) => self.scripts(&value),
                // Layout computes page fields in the body, headers and
                // footers only; Word keeps a locked one's result.
                FieldShown::Computed
                    if !locked && matches!(self.kind, "footnotes" | "endnotes") =>
                {
                    self.note(FIELD, "page field in a note")
                }
                FieldShown::Computed => {
                    if matches!(command, "PAGE" | "PAGEREF") && !locked && self.page_field.is_none()
                    {
                        self.page_field = Some(self.location());
                    }
                    if command == "PAGEREF" && self.in_toc().is_some() {
                        let entry = &mut self.toc_entry;
                        entry.page_ref = true;
                        entry.number_before_ref |= entry.ends_in_digit;
                    }
                }
                // Word keeps a locked field's result, as the PDF does.
                FieldShown::Cached(_) if locked => {}
                FieldShown::Cached(subject) => self.note(FIELD, subject),
                FieldShown::Other => self.note(NOT_YET_DRAWN, "field"),
            },
        }
    }

    /// An inline or floating object: a watermark, else its click links and
    /// its wrapping. Layout reports a header's or footer's wrap outside a
    /// table where it does not model it.
    fn drawing(&mut self, tree: &XmlTree, node: NodeId) -> bool {
        let name = tree
            .first_child_named(node, WP, "docPr")
            .and_then(|d| tree.attr(d, None, "name"));
        if is_watermark(name) {
            self.note(WATERMARK, "watermark");
            return false;
        }
        let clicks: Vec<&str> = tree
            .descendants(node)
            .filter(|&n| tree.is(n, A, "hlinkClick"))
            .filter_map(|n| tree.attr(n, Some(R), "id"))
            .filter(|id| self.rels.contains_key(*id))
            .collect();
        for id in clicks {
            self.relationship_link(id, OBJECT_LINK);
        }
        let laid_out = matches!(self.kind, "header" | "footer") && self.tables.is_empty();
        if self.balances_byte_widths && tree.is(node, WP, "inline") && beside_text(tree, node) {
            self.note(
                LAYOUT,
                "spacing beside a picture under balanced byte widths",
            );
        }
        if !self.tables.is_empty() && placed_by_the_cell(tree, node) {
            self.note(LAYOUT, "picture position in a table cell");
        }
        let wraps = ["wrapSquare", "wrapTight", "wrapThrough", "wrapTopAndBottom"];
        if !laid_out
            && wraps
                .iter()
                .any(|wrap| tree.first_child_named(node, WP, wrap).is_some())
        {
            self.note(WRAP, "floating object");
        }
        true
    }

    fn graphic(&mut self, tree: &XmlTree, node: NodeId) -> bool {
        match tree.attr(node, None, "uri") {
            Some(uri) if CHART_URIS.contains(&uri) => self.note(CHART, "chart"),
            Some(DIAGRAM_URI) => self.note(SMARTART, "SmartArt"),
            Some(PICTURE_URI | WPS | WPG | WPC) => return true,
            _ => self.note(SHAPE, "drawing"),
        }
        false
    }

    /// A VML shape. Its text box or picture counts first, so a rule that
    /// holds either is not mistaken for a plain rule.
    fn vml(&mut self, tree: &XmlTree, node: NodeId) {
        for href in tree
            .descendants(node)
            .filter(|&n| tree.ns_uri(n) == Some(VML))
            .filter_map(|n| tree.attr(n, None, "href"))
        {
            self.link(href, OBJECT_LINK);
        }
        let find = |name: &str| tree.descendants(node).find(|&n| tree.is(n, VML, name));
        if is_watermark(tree.attr(node, None, "id")) {
            self.note(WATERMARK, "watermark");
        } else if let Some(text_box) = find("textbox") {
            self.text_box(tree, text_box);
        } else if let Some(data) = find("imagedata") {
            self.image(tree.attr(data, Some(R), "id"), false);
        } else if tree.attr(node, Some(OFFICE), "hr") == Some("t") {
            self.note(NOT_YET_DRAWN, "horizontal rule");
        } else {
            self.note(SHAPE, "shape");
        }
    }

    /// The content of a text box layout draws: in a header or footer,
    /// outside a table.
    fn drawn_text_box(&self, tree: &XmlTree, wsp: NodeId) -> Option<NodeId> {
        let furniture = matches!(self.kind, "header" | "footer") && self.tables.is_empty();
        furniture
            .then(|| self.formatting.drawn_text_box(tree, wsp))
            .flatten()
            .map(|(content, _)| content)
    }

    /// A drawn text box's paragraphs, read apart from the paragraph that
    /// anchors it.
    fn text_box_content(&mut self, tree: &XmlTree, content: NodeId) -> Result<()> {
        let para_rpr = std::mem::take(&mut self.para_rpr);
        let in_paragraph = std::mem::take(&mut self.in_paragraph);
        let fields = std::mem::take(&mut self.fields);
        self.text_boxes += 1;
        self.walk(tree, content)?;
        self.text_boxes -= 1;
        self.close_fields();
        self.para_rpr = para_rpr;
        self.in_paragraph = in_paragraph;
        self.fields = fields;
        Ok(())
    }

    fn text_box(&mut self, tree: &XmlTree, text_box: NodeId) {
        let text: Vec<String> = tree
            .descendants(text_box)
            .filter(|&n| tree.is(n, W, "p"))
            .map(|p| paragraph_text(tree, p))
            .filter(|t| !t.trim().is_empty())
            .collect();
        self.note_with(TEXT_BOX, "text box", text.join(" "));
    }

    /// A picture by its relationship: TIFF, EMF and WMF are unsupported,
    /// and one the package does not hold is a placeholder. A DrawingML
    /// picture is `drawn`; a VML one is not yet, whatever its part.
    fn image(&mut self, id: Option<&str>, drawn: bool) {
        let image = match id {
            Some(id) => match self.images.get(id) {
                Some(&image) => image,
                None => {
                    let image = self.read_image(id);
                    self.images.insert(id.to_string(), image);
                    image
                }
            },
            None => None,
        };
        let Some(unsupported) = image else {
            return if drawn {
                self.note(IMAGE, "missing image")
            } else {
                self.note(NOT_YET_DRAWN, "image")
            };
        };
        match unsupported {
            Some(format) => self.note(IMAGE, format),
            None if !drawn => self.note(NOT_YET_DRAWN, "image"),
            None => {}
        }
    }

    fn read_image(&self, id: &str) -> Option<Option<&'static str>> {
        let source = source_part_name(&self.part);
        let base = base_uri(&source);
        let part = self
            .rels
            .get(id)
            .filter(|rel| !rel.external)
            .and_then(|rel| self.txn.resolve(&rel.target_part_name(base)))?;
        let content_type = self.txn.content_type(&part).unwrap_or_default();
        Some(unsupported_image(&content_type, &part))
    }

    fn note(&mut self, code: &'static str, subject: &'static str) {
        self.note_at(code, subject, true, None);
    }

    fn note_with(&mut self, code: &'static str, subject: &'static str, sample: String) {
        self.note_at(code, subject, true, Some(sample));
    }

    fn note_once(&mut self, code: &'static str, subject: &'static str) {
        if !self.in_paragraph.contains(&(code, subject)) {
            self.in_paragraph.push((code, subject));
            self.note(code, subject);
        }
    }

    fn note_at(
        &mut self,
        code: &'static str,
        subject: &'static str,
        located: bool,
        sample: Option<String>,
    ) {
        if code == NOT_YET_DRAWN && DRAWN.contains(&subject) {
            return;
        }
        let location = located.then(|| self.location());
        self.tally.note(code, subject, location, sample);
    }

    fn location(&self) -> PdfLocation {
        PdfLocation {
            story: self.part.to_string(),
            ordinal: self.ordinal,
            page: None,
            kind: self.kind,
        }
    }

    fn finish(mut self) -> PdfReport {
        // Layout writes no chapter number before a page number.
        if let Some(location) = self.page_field.take().filter(|_| self.chapters) {
            self.tally.note(
                FIELD_FORMAT_APPROXIMATED,
                "page number",
                Some(location),
                None,
            );
        }
        let mut found = HashMap::new();
        for link in std::mem::take(&mut self.anchors) {
            let anchor = &link.anchor;
            let bookmarked = *found
                .entry(Rc::as_ptr(anchor).cast::<u8>())
                .or_insert_with(|| {
                    is_document_start(anchor) || self.bookmarks.contains(&bookmark_key(anchor))
                });
            if !bookmarked {
                let location = PdfLocation {
                    story: link.part.to_string(),
                    ordinal: link.ordinal,
                    page: None,
                    kind: link.kind,
                };
                let sample = anchor.chars().take(SAMPLE_CHARS).collect();
                self.tally
                    .note(LINK_TARGET, link.subject, Some(location), Some(sample));
            }
        }
        PdfReport {
            warnings: self.tally.finish(),
            ..PdfReport::default()
        }
    }
}

/// A link to a bookmark, checked once every story is read.
struct AnchorLink {
    anchor: Rc<str>,
    subject: &'static str,
    part: Rc<str>,
    ordinal: usize,
    kind: &'static str,
}

/// A link's target as the preflight reads it.
#[derive(Clone)]
enum Target {
    Anchor(Rc<str>),
    /// An allowed scheme.
    Drawn,
    /// Any other, with its sample.
    Skipped(String),
}

impl Target {
    fn read(target: &str) -> Target {
        let uri = match Link::to(target) {
            Link::Anchor(anchor) => return Target::Anchor(anchor.into()),
            Link::Uri(uri) => uri,
        };
        match scheme(uri.trim()) {
            Some(scheme) if LINK_SCHEMES.contains(&scheme.as_str()) => Target::Drawn,
            scheme => {
                Target::Skipped(scheme.map_or_else(|| "relative".to_string(), |s| format!("{s}:")))
            }
        }
    }
}

fn text_of(tree: &XmlTree, node: NodeId) -> String {
    tree.children(node)
        .iter()
        .filter_map(|&child| match tree.data(child) {
            NodeData::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Inside a tracked deletion, which the PDF leaves out.
fn deleted(tree: &XmlTree, node: NodeId) -> bool {
    std::iter::successors(tree.parent(node), |&n| tree.parent(n))
        .any(|n| tree.is(n, W, "del") || tree.is(n, W, "moveFrom"))
}

/// In a row or cell a tracked deletion took, which the PDF leaves out.
fn in_deleted_cell(tree: &XmlTree, node: NodeId) -> bool {
    std::iter::successors(tree.parent(node), |&n| tree.parent(n)).any(|n| {
        tree.is(n, W, "tc") && model::cell_deleted(tree, n)
            || tree.is(n, W, "tr") && model::row_deleted(tree, n)
    })
}

/// The chart or SmartArt `alternate` holds when it is an
/// `mc:AlternateContent` read through a fallback that holds a picture.
fn drawing_fallback(tree: &XmlTree, alternate: NodeId) -> Option<&'static str> {
    if !tree.is(alternate, MC, "AlternateContent") {
        return None;
    }
    let fallback = chosen_alternative(tree, alternate).filter(|&b| tree.is(b, MC, "Fallback"))?;
    tree.descendants(fallback)
        .find(|&n| tree.is(n, PIC, "pic"))?;
    tree.descendants(alternate)
        .filter(|&n| tree.is(n, A, "graphicData"))
        .find_map(|data| match tree.attr(data, None, "uri") {
            Some(uri) if CHART_URIS.contains(&uri) => Some("chart"),
            Some(DIAGRAM_URI) => Some("SmartArt"),
            _ => None,
        })
}

fn is_watermark(name: Option<&str>) -> bool {
    name.is_some_and(model::is_watermark)
}

/// `w15:footnoteColumns`.
fn footnote_columns(tree: &XmlTree, sect: NodeId) -> u32 {
    tree.first_child_named(sect, W15, "footnoteColumns")
        .and_then(|c| tree.attr(c, Some(W), "val"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}

/// `w:tblCellSpacing` other than zero.
fn spaced(tree: &XmlTree, spacing: NodeId) -> bool {
    w_attr(tree, spacing, "w")
        .and_then(|w| w.parse::<f64>().ok())
        .is_some_and(|w| w != 0.0)
}

fn columns(tree: &XmlTree, cols: NodeId) -> usize {
    let declared = w_attr(tree, cols, "num")
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    let listed = tree
        .child_elements(cols)
        .filter(|&c| tree.is(c, W, "col"))
        .count();
    declared.max(listed)
}

/// A computed field Word writes in its instruction's formatting.
fn char_formatted(instruction: &str) -> bool {
    instruction
        .split(|c: char| c.is_whitespace() || c == '\\')
        .any(|word| word.eq_ignore_ascii_case("charformat"))
}

/// The compatibility setting `name` is on. Word for Mac was measured to
/// widen the space after an inline picture by 0.15 em under
/// `w:balanceSingleByteDoubleByteWidth` with the other Word 2003 East Asian
/// ones, and not under it alone: that setting is reported either way.
fn compat_on(settings: &XmlTree, name: &str) -> bool {
    w_child(settings, settings.root(), "compat")
        .and_then(|compat| w_child(settings, compat, name))
        .is_some_and(|n| on_off(settings, n))
}

/// Whether the paragraph holding `node` has text of its own.
fn beside_text(tree: &XmlTree, node: NodeId) -> bool {
    std::iter::successors(tree.parent(node), |&node| tree.parent(node))
        .find(|&node| tree.is(node, W, "p"))
        .is_some_and(|paragraph| {
            tree.descendants(paragraph)
                .any(|n| tree.is(n, W, "t") && !tree.text_content(n).is_empty())
        })
}

/// Whether an anchored object in a table cell is placed otherwise than
/// Word was measured on: by an offset from its column, or its character,
/// and from its paragraph or line.
fn placed_by_the_cell(tree: &XmlTree, anchor: NodeId) -> bool {
    let other = |name: &str, measured: [&str; 2]| {
        tree.first_child_named(anchor, WP, name)
            .is_some_and(|position| {
                !tree
                    .attr(position, None, "relativeFrom")
                    .is_some_and(|from| measured.contains(&from))
                    || tree.first_child_named(position, WP, "align").is_some()
            })
    };
    tree.is(anchor, WP, "anchor")
        && (other("positionH", ["column", "character"])
            || other("positionV", ["paragraph", "line"]))
}

pub(super) fn unsupported_image(content_type: &str, part: &str) -> Option<&'static str> {
    let extension = part
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    if content_type.contains("tiff") || matches!(extension.as_str(), "tif" | "tiff") {
        Some("TIFF image")
    } else if content_type.contains("emf") || extension == "emf" {
        Some("EMF image")
    } else if content_type.contains("wmf") || extension == "wmf" {
        Some("WMF image")
    } else {
        None
    }
}

/// The v1 engine draws Latin text without shaping.
fn unsupported_script(ch: char) -> Option<&'static str> {
    match u32::from(ch) {
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x1AB0..=0x1AFF
        | 0x1CD0..=0x1CFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F
        | 0x1D165..=0x1D169
        | 0x1D16D..=0x1D172
        | 0x1D17B..=0x1D182
        | 0x1D185..=0x1D18B
        | 0x1D1AA..=0x1D1AD
        | 0x1D242..=0x1D244 => Some("combining marks"),
        0x0590..=0x08FF
        | 0x200F
        | 0x202B
        | 0x202E
        | 0x2067
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFC
        | 0x10800..=0x10FFF
        | 0x1E800..=0x1EFFF => Some(RTL),
        0x0900..=0x0FFF
        | 0x1000..=0x109F
        | 0x1700..=0x18AF
        | 0x1900..=0x1AAF
        | 0x1B00..=0x1C4F
        | 0xA800..=0xA8FF
        | 0xA980..=0xAAFF
        | 0xABC0..=0xABFF
        | 0x11000..=0x11FFF => Some("complex script"),
        0x1100..=0x11FF
        | 0x2E80..=0x2FFF
        | 0x3000..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF => Some("CJK text"),
        // Joiners, emoji presentation, skin tones, flags and tag sequences
        // need shaping to form one glyph.
        0x200D | 0xFE0F | 0x1F1E6..=0x1F1FF | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F => {
            Some("emoji sequence")
        }
        _ => None,
    }
}

/// How many of the `nested` references are not among the `cited`.
fn uncited<T: Eq + Hash>(cited: &HashSet<T>, nested: Vec<T>) -> usize {
    nested.into_iter().filter(|r| !cited.contains(r)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::hash::{Hash, Hasher};

    thread_local! {
        static COMPARISONS: Cell<usize> = const { Cell::new(0) };
    }

    #[derive(Eq)]
    struct Counted(u32);

    impl PartialEq for Counted {
        fn eq(&self, other: &Counted) -> bool {
            COMPARISONS.set(COMPARISONS.get() + 1);
            self.0 == other.0
        }
    }

    impl Hash for Counted {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }

    #[test]
    fn links_to_one_bookmark_relationship_share_its_target() {
        let doc = Document::new();
        let mut txn = Txn::new(&doc);
        let main = doc.package().main_part_name().to_string();
        let target = format!("#{}", "a".repeat(1000));
        let id = txn
            .relate_to(
                &main,
                rt::HYPERLINK,
                crate::txn::RelTarget::External(&target),
            )
            .unwrap();
        let link = format!(r#"<w:hyperlink r:id="{id}"><w:r><w:t>x</w:t></w:r></w:hyperlink>"#);
        *txn.tree_mut(&main).unwrap() = crate::xml::parse_str(&format!(
            r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body><w:p>{}</w:p></w:body></w:document>"#,
            link.repeat(3)
        ))
        .unwrap();
        let tree = txn.tree(&main).unwrap();
        let mut scan = Scan::new(&txn, Formatting::read(None, None, None, None)).unwrap();
        scan.story(&main, "body", tree, tree.root()).unwrap();
        let [a, b, c] = &scan.anchors[..] else {
            panic!("three links: {}", scan.anchors.len())
        };
        assert_eq!(&*a.anchor, &target[1..]);
        assert!(Rc::ptr_eq(&a.anchor, &b.anchor) && Rc::ptr_eq(&a.anchor, &c.anchor));
        assert!(Rc::ptr_eq(&a.part, &b.part) && Rc::ptr_eq(&a.part, &c.part));
        let warnings = scan.finish().warnings;
        let missing = warnings.iter().find(|w| w.code == LINK_TARGET).unwrap();
        assert_eq!(missing.count, 3);
    }

    #[test]
    fn note_references_are_matched_without_comparing_every_pair() {
        let cited: Vec<_> = (0..2_000).map(Counted).collect();
        let nested: Vec<_> = (1_000..3_000).map(Counted).collect();
        assert_eq!(uncited(&cited.into_iter().collect(), nested), 1_000);
        let comparisons = COMPARISONS.get();
        assert!(comparisons <= 4_000, "{comparisons} comparisons");
    }
}
