use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::cascade::{Bands, Part, PartLook, Parts};
use super::colour::{Palette, Rgb};
use super::look::Edge;
#[cfg(feature = "pdf")]
use super::marks::TableMarks;
use super::props::{FontRef, PPr, RPr, read_ppr, read_rpr, settled, twips};
use super::table::{CellProps, margins, read_cell_props, read_edges};
use super::theme::Theme;
use super::{LineRule, TabKind};
use crate::wml::{w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

pub(super) struct StyleDef {
    based_on: Option<String>,
    /// Position in the styles part.
    order: usize,
    /// A table style with table properties of its own (`w:tblPr` content
    /// or conditional formatting).
    table_props: bool,
    /// `None` for a style without properties, which reads as the defaults:
    /// a large styles part costs what its nodes cost.
    look: Option<Box<StyleLook>>,
}

#[derive(Default)]
struct StyleLook {
    ppr: PPr,
    rpr: RPr,
    /// Table styles: whole-table indent, cell margins, borders, fill and
    /// band sizes, and the conditional formats.
    indent: Option<f64>,
    cell_margins: [Option<f64>; 4],
    borders: [Option<Edge>; 6],
    fill: Option<Option<Rgb>>,
    bands: (Option<usize>, Option<usize>),
    parts: Box<[(Part, Rc<PartLook>)]>,
    #[cfg(feature = "pdf")]
    marks: TableMarks,
    /// Table styles: whole-table cell properties (`w:tcPr`).
    cell: CellProps,
}

/// The children of a `w:style` that give it properties.
const STYLE_PROPS: &[&str] = &["pPr", "rPr", "tcPr", "tblPr", "tblStylePr", "trPr"];

pub(super) struct Styles {
    pub(super) defs: HashMap<String, StyleDef>,
    /// Shared with every paragraph that names no style.
    pub(super) default_para: Option<Arc<str>>,
    pub(super) default_table: Option<String>,
    /// Whether the package has any table style.
    pub(super) any_table: bool,
    pub(super) default_ppr: PPr,
    pub(super) default_rpr: RPr,
    chains: HashMap<String, Rc<(PPr, RPr)>>,
    /// `default_para`'s chain, looked up once: its id is charged once.
    default_chain: Option<Rc<(PPr, RPr)>>,
    tables: HashMap<Option<String>, Rc<TableStyle>>,
    /// Every conditional format that sets nothing.
    empty_part: Rc<PartLook>,
    /// Resolved once: its id may be long, and every unstyled table asks.
    default_table_style: Option<Rc<TableStyle>>,
    /// Whether a table style takes from a `basedOn` style defined after it.
    later_bases: bool,
}

/// A table style resolved through its `basedOn` chain.
#[derive(Debug, Default)]
pub(crate) struct TableStyle {
    pub(super) ppr: PPr,
    pub(super) rpr: RPr,
    /// Whole-table cell properties; Word reads no borders there
    /// (MS-OI29500 §2.1.255).
    pub(super) cell: CellProps,
    /// By `Part`, base styles' first.
    /// Shared with the styles that set them, copied only where two do.
    parts: [Option<Rc<PartLook>>; 12],
    pub(super) indent: Option<f64>,
    pub(super) margins: [Option<f64>; 4],
    pub(super) borders: [Option<Edge>; 6],
    pub(super) fill: Option<Option<Rgb>>,
    pub(super) bands: Bands,
    /// Whether it is the default table style or based on it.
    pub(super) on_default: bool,
    #[cfg(feature = "pdf")]
    pub(crate) marks: TableMarks,
}

impl TableStyle {
    pub(super) fn part(&self, part: Part) -> Option<&PartLook> {
        self.parts[part as usize].as_deref()
    }

    /// Paragraph and run properties of a cell `parts` reach: the whole
    /// table's, then each format's in order.
    pub(super) fn props(&self, parts: Parts) -> (PPr, RPr) {
        let mut ppr = self.ppr.clone();
        let mut rpr = self.rpr.clone();
        for part in parts.iter().filter_map(|part| self.part(part)) {
            ppr.merge(&part.ppr);
            rpr.merge(&part.rpr);
        }
        (ppr, rpr)
    }
}

/// `w:tblInd` in `tbl_pr`, in points, where it is a length.
pub(super) fn indent(tree: &XmlTree, tbl_pr: NodeId) -> Option<f64> {
    w_child(tree, tbl_pr, "tblInd")
        .filter(|ind| w_attr(tree, *ind, "type").is_none_or(|t| t == "dxa"))
        .and_then(|ind| twips(tree, ind, "w"))
}

/// A band size is an `ST_DecimalNumber`, a 32-bit integer.
pub(super) fn band_size(tree: &XmlTree, tbl_pr: Option<NodeId>, name: &str) -> Option<usize> {
    tbl_pr
        .and_then(|p| w_child(tree, p, name))
        .and_then(|b| w_attr(tree, b, "val"))
        .and_then(|v| v.parse::<usize>().ok())
        .map(|size| size.clamp(1, i32::MAX as usize))
}

impl Styles {
    pub(super) fn read(tree: Option<&XmlTree>, theme: &Theme, later_bases: bool) -> Styles {
        let palette = &theme.palette;
        let mut styles = Styles {
            defs: HashMap::new(),
            default_para: None,
            default_table: None,
            any_table: false,
            default_ppr: PPr::default(),
            default_rpr: RPr::default(),
            chains: HashMap::new(),
            default_chain: None,
            tables: HashMap::new(),
            default_table_style: None,
            later_bases,
            empty_part: Rc::default(),
        };
        let Some(tree) = tree else {
            styles.word_paragraph_defaults();
            styles.word_run_defaults(theme);
            return styles;
        };
        let root = tree.root();
        styles.default_para = crate::styles::word_default_paragraph_style(tree)
            .and_then(|style| w_attr(tree, style, "styleId"))
            .map(Arc::from);
        let doc_defaults = w_child(tree, root, "docDefaults");
        let half = |name| doc_defaults.and_then(|d| w_child(tree, d, name));
        match half("rPrDefault") {
            Some(run) => {
                styles.default_rpr = read_rpr(tree, w_child(tree, run, "rPr"), palette);
            }
            None => styles.word_run_defaults(theme),
        }
        match half("pPrDefault") {
            Some(paragraph) => {
                let mut ppr = read_ppr(tree, w_child(tree, paragraph, "pPr"), palette);
                // As Word does (measured): nothing is below to clear, so a
                // `clear` removes no stop set beside it.
                ppr.tabs = ppr
                    .tabs
                    .iter()
                    .filter(|tab| tab.kind != TabKind::Clear)
                    .copied()
                    .collect();
                styles.default_ppr.merge(&ppr);
            }
            None => styles.word_paragraph_defaults(),
        }
        for (order, style) in w_children(tree, root, "style").enumerate() {
            let Some(id) = w_attr(tree, style, "styleId") else {
                continue;
            };
            let kind = w_attr(tree, style, "type").unwrap_or("paragraph");
            let default = matches!(w_attr(tree, style, "default"), Some("1" | "true" | "on"));
            styles.any_table |= kind == "table";
            if default && kind == "table" && styles.default_table.is_none() {
                styles.default_table = Some(id.to_string());
            }
            let tbl_ppr = w_child(tree, style, "tblPr");
            let heading = w_child(tree, style, "name")
                .and_then(|name| w_attr(tree, name, "val"))
                .and_then(heading_level)
                .is_some();
            let look = (heading
                || STYLE_PROPS
                    .iter()
                    .any(|name| w_child(tree, style, name).is_some()))
            .then(|| Box::new(style_look(tree, style, palette, &styles.empty_part)));
            styles.defs.insert(
                id.to_string(),
                StyleDef {
                    based_on: w_child(tree, style, "basedOn")
                        .and_then(|b| w_attr(tree, b, "val"))
                        .map(str::to_string),
                    order,
                    table_props: tbl_ppr.is_some_and(|t| tree.child_elements(t).next().is_some())
                        || w_child(tree, style, "tblStylePr").is_some(),
                    look,
                },
            );
        }
        styles
    }

    /// What Word for Mac 16.115 gives a document with no `w:pPrDefault`.
    fn word_paragraph_defaults(&mut self) {
        self.default_ppr.after = Some(8.0);
        self.default_ppr.line = Some((278.0, LineRule::Auto));
    }

    /// What Word for Mac 16.115 gives a document with no `w:rPrDefault`:
    /// the theme's minor font (Aptos without one) 12 pt, kerned.
    fn word_run_defaults(&mut self, theme: &Theme) {
        let font = FontRef::Name(theme.minor.as_deref().unwrap_or("Aptos").into());
        self.default_rpr.ascii = Some(font.clone());
        self.default_rpr.hansi = Some(font);
        self.default_rpr.size = Some(12.0);
        self.default_rpr.kern = Some(1.0);
    }

    /// A style's properties with its `basedOn` chain, nearest first: Word
    /// resets a toggle a style sets instead of XORing it (MS-OI29500
    /// §2.1.258).
    pub(super) fn chain(&mut self, id: &str) -> Rc<(PPr, RPr)> {
        if let Some(found) = self.chains.get(id) {
            return found.clone();
        }
        let mut ppr = PPr::default();
        let mut rpr = RPr::default();
        for def in self.lineage(id).into_iter().rev() {
            ppr.merge(&def.ppr);
            rpr.merge(&def.rpr);
        }
        let out = Rc::new((ppr, rpr));
        self.chains.insert(id.to_string(), out.clone());
        out
    }

    /// The paragraph properties of a style and its `basedOn` ancestors,
    /// eldest first.
    pub(super) fn lineage_pprs(&self, id: &str) -> Vec<&PPr> {
        self.lineage(id)
            .into_iter()
            .rev()
            .map(|look| &look.ppr)
            .collect()
    }

    /// The chain of the style of a paragraph that names none.
    pub(super) fn default_para_chain(&mut self) -> Rc<(PPr, RPr)> {
        if let Some(chain) = &self.default_chain {
            return chain.clone();
        }
        let id = self.default_para.clone().unwrap_or_default();
        let chain = self.chain(&id);
        self.default_chain = Some(chain.clone());
        chain
    }

    /// The style of a table that names none.
    pub(super) fn default_table_style(&mut self) -> Rc<TableStyle> {
        if let Some(style) = &self.default_table_style {
            return style.clone();
        }
        let id = self.default_table.clone();
        let style = self.table_style(id.as_deref());
        self.default_table_style = Some(style.clone());
        style
    }

    /// A table style with its `basedOn` chain; an empty one for `None`.
    pub(super) fn table_style(&mut self, id: Option<&str>) -> Rc<TableStyle> {
        let key = id.map(str::to_string);
        if let Some(found) = self.tables.get(&key) {
            return found.clone();
        }
        let mut style = TableStyle {
            bands: (1, 1),
            ..TableStyle::default()
        };
        if let Some(id) = id {
            let chain = self.chain(id);
            (style.ppr, style.rpr) = (chain.0.clone(), chain.1.clone());
            let lineage = self.lineage(id);
            for def in lineage.iter().rev() {
                style.cell.merge(&def.cell);
                for (part, look) in &def.parts {
                    match &mut style.parts[*part as usize] {
                        Some(_) if Rc::ptr_eq(look, &self.empty_part) => {}
                        Some(set) => Rc::make_mut(set).merge(look),
                        slot if settled(&look.ppr.tabs) => *slot = Some(look.clone()),
                        // Folding drops its clears: they clear no stop of the table's own.
                        slot => {
                            let mut folded = PartLook::default();
                            folded.merge(look);
                            *slot = Some(Rc::new(folded));
                        }
                    }
                }
            }
            style.cell.clear_borders();
            style.fill = lineage.iter().find_map(|def| def.fill);
            style.indent = lineage.iter().find_map(|def| def.indent);
            let size = |pick: fn(&StyleLook) -> Option<usize>| {
                lineage.iter().find_map(|def| pick(def)).unwrap_or(1)
            };
            style.bands = (size(|def| def.bands.0), size(|def| def.bands.1));
            (style.margins, style.borders) = self.table_look(id);
            style.on_default = self
                .default_table
                .as_deref()
                .is_some_and(|default| self.inherits(id, default));
            #[cfg(feature = "pdf")]
            {
                style.marks = self.table_marks(id);
            }
        }
        let style = Rc::new(style);
        self.tables.insert(key, style.clone());
        style
    }

    /// The marks of a table style and its `basedOn` chain.
    #[cfg(feature = "pdf")]
    fn table_marks(&self, id: &str) -> TableMarks {
        self.lineage(id)
            .into_iter()
            .fold(TableMarks::default(), |marks, def| marks.or(def.marks))
    }

    /// The nearest style of `id`'s chain whose own properties `pick`.
    pub(super) fn set_by<'s>(
        &'s self,
        id: &'s str,
        pick: fn(&PPr, &RPr) -> bool,
    ) -> Option<&'s str> {
        self.lineage_ids(id).into_iter().find(|id| {
            self.defs
                .get(*id)
                .and_then(|def| def.look.as_deref())
                .is_some_and(|look| pick(&look.ppr, &look.rpr))
        })
    }

    /// Whether `id` is `base` or based on it.
    pub(super) fn inherits<'s>(&'s self, id: &'s str, base: &str) -> bool {
        self.lineage_ids(id).contains(&base)
    }

    /// The properties of the style and its bases, nearest first; a style
    /// without properties has none to give.
    fn lineage(&self, id: &str) -> Vec<&StyleLook> {
        self.lineage_ids(id)
            .iter()
            .filter_map(|id| self.defs.get(*id)?.look.as_deref())
            .collect()
    }

    fn lineage_ids<'s>(&'s self, id: &'s str) -> Vec<&'s str> {
        let mut ids: Vec<&str> = Vec::new();
        let mut current = Some(id);
        while let Some(cur) = current {
            if ids.contains(&cur) || ids.len() > 32 {
                break;
            }
            ids.push(cur);
            current = self.defs.get(cur).and_then(|d| d.based_on.as_deref());
        }
        ids
    }

    /// A table style's cell margins and borders with its `basedOn` chain.
    fn table_look(&self, id: &str) -> ([Option<f64>; 4], [Option<Edge>; 6]) {
        let mut margins = [None; 4];
        let mut borders = [None; 6];
        let mut current = Some(id.to_string());
        let mut seen = 0;
        while let Some(cur) = current {
            let Some(def) = self.defs.get(&cur) else {
                break;
            };
            if let Some(look) = &def.look {
                for (slot, value) in margins.iter_mut().zip(look.cell_margins) {
                    if slot.is_none() {
                        *slot = value;
                    }
                }
                for (slot, value) in borders.iter_mut().zip(look.borders) {
                    if slot.is_none() {
                        *slot = value;
                    }
                }
            }
            // Word for Mac ignores a later base unless settings.xml has w:clrSchemeMapping.
            let later = def
                .based_on
                .as_ref()
                .and_then(|b| self.defs.get(b))
                .is_some_and(|base| base.order > def.order);
            if later && def.table_props && !self.later_bases {
                for slot in &mut margins {
                    slot.get_or_insert(0.0);
                }
                break;
            }
            current = def.based_on.clone();
            seen += 1;
            if seen > 32 {
                break;
            }
        }
        (margins, borders)
    }
}

/// A style's own properties, its conditional table formats merged by part.
fn style_look(tree: &XmlTree, style: NodeId, palette: &Palette, empty: &Rc<PartLook>) -> StyleLook {
    let tbl_ppr = w_child(tree, style, "tblPr");
    let mut whole = PartLook {
        ppr: style_ppr(tree, style, palette),
        rpr: read_rpr(tree, w_child(tree, style, "rPr"), palette),
        cell: read_cell_props(tree, w_child(tree, style, "tcPr"), palette),
    };
    let mut parts = Vec::new();
    for conditional in w_children(tree, style, "tblStylePr") {
        let (ppr, rpr, tc_pr) = (
            w_child(tree, conditional, "pPr"),
            w_child(tree, conditional, "rPr"),
            w_child(tree, conditional, "tcPr"),
        );
        let look = if ppr.is_none() && rpr.is_none() && tc_pr.is_none() {
            empty.clone()
        } else {
            Rc::new(PartLook {
                ppr: read_ppr(tree, ppr, palette),
                rpr: read_rpr(tree, rpr, palette),
                cell: read_cell_props(tree, tc_pr, palette),
            })
        };
        match w_attr(tree, conditional, "type") {
            Some("wholeTable") => whole.merge(&look),
            Some(name) => parts.extend(Part::read(name).map(|part| (part, look))),
            None => {}
        }
    }
    #[cfg(feature = "pdf")]
    let marks = TableMarks {
        boxed_paragraph: parts
            .iter()
            .any(|(part, look)| *part != Part::FirstRow && look.ppr.boxed()),
        ..TableMarks::read(tree, style)
    };
    StyleLook {
        ppr: whole.ppr,
        rpr: whole.rpr,
        indent: tbl_ppr.and_then(|t| indent(tree, t)),
        cell_margins: margins(tree, tbl_ppr.and_then(|t| w_child(tree, t, "tblCellMar"))),
        borders: read_edges(
            tree,
            tbl_ppr.and_then(|t| w_child(tree, t, "tblBorders")),
            palette,
        ),
        fill: tbl_ppr
            .and_then(|t| w_child(tree, t, "shd"))
            .map(|shd| palette.shading(tree, shd)),
        bands: (
            band_size(tree, tbl_ppr, "tblStyleRowBandSize"),
            band_size(tree, tbl_ppr, "tblStyleColBandSize"),
        ),
        parts: parts.into_boxed_slice(),
        #[cfg(feature = "pdf")]
        marks,
        cell: whole.cell,
    }
}

/// A style's own paragraph properties. Word gives its built-in headings
/// their outline level even when the style does not state it.
fn style_ppr(tree: &XmlTree, style: NodeId, palette: &Palette) -> PPr {
    let mut ppr = read_ppr(tree, w_child(tree, style, "pPr"), palette);
    if ppr.outline.is_none() {
        ppr.outline = w_child(tree, style, "name")
            .and_then(|name| w_attr(tree, name, "val"))
            .and_then(heading_level);
    }
    ppr
}

/// The outline level of built-in style `heading 1` to `heading 9`.
fn heading_level(name: &str) -> Option<u8> {
    let level: u8 = name
        .to_ascii_lowercase()
        .strip_prefix("heading ")?
        .parse()
        .ok()?;
    (1..=9).contains(&level).then(|| level - 1)
}

#[cfg(test)]
#[path = "styles_tests.rs"]
mod tests;
