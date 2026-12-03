//! Effective paragraph, run and table formatting, resolved once for layout
//! and the PDF preflight alike.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::Align;
use super::build::DEFAULT_SIZE;
use super::cascade::TableLook;
use super::numbering::Numbering;
use super::props::{PPr, RPr, read_ppr, read_rpr};
use super::styles::Styles;
use super::table::{TableCtx, TableFormat};
use super::theme::{Theme, read_theme};
use crate::wml::{compat_setting, compatibility_mode, w_attr, w_child};
use crate::xml::{NodeId, XmlTree};

pub(crate) struct Formatting {
    pub(super) styles: Styles,
    pub(super) numbering: Numbering,
    /// Its fonts for layout, its colours for the properties read on the way.
    pub(super) theme: Theme,
    /// `overrideTableStyleFontSizeAndJustification`: the standard's style
    /// order in tables, without Word 2007's exception for Normal.
    table_style_order: bool,
    /// The leading header rows form one first row, as
    /// `differentiateMultirowTableHeaders` says; else each is a first row of
    /// its own. Without the setting Word for Mac 16.115 groups them in mode
    /// 15, not in mode 12.
    pub(super) grouped_heads: bool,
    /// [`Formatting::numbered_chain`] by style.
    numbered_chains: HashMap<String, Rc<PPr>>,
}

/// A paragraph's style, its direct properties, and its effective paragraph
/// and run properties (before the runs' own).
pub(crate) struct ParaFormat {
    pub(crate) style: Arc<str>,
    pub(crate) direct: PPr,
    pub(crate) ppr: PPr,
    pub(crate) rpr: RPr,
}

impl Formatting {
    pub(crate) fn read(
        styles: Option<&XmlTree>,
        numbering: Option<&XmlTree>,
        theme: Option<&XmlTree>,
        settings: Option<&XmlTree>,
    ) -> Formatting {
        let theme = read_theme(theme);
        Formatting {
            styles: Styles::read(
                styles,
                &theme,
                settings.is_some_and(|s| w_child(s, s.root(), "clrSchemeMapping").is_some()),
            ),
            numbering: Numbering::read(numbering, &theme.palette),
            theme,
            table_style_order: settings
                .and_then(|s| compat_setting(s, "overrideTableStyleFontSizeAndJustification"))
                .is_some_and(|v| matches!(v, "1" | "true" | "on")),
            grouped_heads: settings.is_some_and(|s| {
                compat_setting(s, "differentiateMultirowTableHeaders").map_or_else(
                    || compatibility_mode(s).is_some_and(|mode| mode >= 15),
                    |v| matches!(v, "1" | "true" | "on"),
                )
            }),
            numbered_chains: HashMap::new(),
        }
    }

    pub(crate) fn paragraph(
        &mut self,
        tree: &XmlTree,
        p: NodeId,
        table: Option<&TableCtx>,
    ) -> ParaFormat {
        let ppr_node = w_child(tree, p, "pPr");
        let direct = read_ppr(tree, ppr_node, &self.theme.palette);
        // Word for Mac lays out a paragraph whose style is not defined in the
        // default one (`rb2-P20`, `hv20`).
        let named = ppr_node
            .and_then(|pp| w_child(tree, pp, "pStyle"))
            .and_then(|s| w_attr(tree, s, "val"))
            .filter(|id| self.styles.defs.contains_key(*id));
        let chain = match named {
            Some(id) => self.styles.chain(id),
            None => self.styles.default_para_chain(),
        };
        let style = named
            .map(Arc::from)
            .or_else(|| self.styles.default_para.clone())
            .unwrap_or_default();
        let (ppr, rpr) = self.para_props(&style, &chain, &direct, table);
        ParaFormat {
            style,
            direct,
            ppr,
            rpr,
        }
    }

    fn para_props(
        &mut self,
        style: &str,
        chain: &(PPr, RPr),
        direct: &PPr,
        table: Option<&TableCtx>,
    ) -> (PPr, RPr) {
        let mut ppr = self.styles.default_ppr.clone();
        let mut rpr = self.styles.default_rpr.clone();
        let table = table.map(|table| table.style.props(table.parts));
        if let Some((table_ppr, table_rpr)) = &table {
            ppr.merge(table_ppr);
            rpr.layer(table_rpr);
        }
        let numbered = is_numbered(direct, &chain.0);
        if numbered {
            ppr.merge(&self.numbered_chain(style));
        } else {
            ppr.merge(&chain.0);
        }
        rpr.layer(&chain.1);
        if let Some((table_ppr, table_rpr)) = &table
            && !self.table_style_order
        {
            self.normal_gives_way(style, table_ppr, table_rpr, &mut ppr, &mut rpr);
        }
        if numbered {
            self.merge_own_level(&mut ppr, direct);
        }
        ppr.merge(direct);
        (ppr, rpr)
    }

    /// The style chain with each style's list level beneath that style; a style
    /// adds one once some style names a num (`p31-restart-indent`, `rv185-chain`).
    fn numbered_chain(&mut self, style: &str) -> Rc<PPr> {
        if let Some(found) = self.numbered_chains.get(style) {
            return found.clone();
        }
        let mut ppr = PPr::default();
        let mut num = None;
        let mut ilvl = None;
        for own in self.styles.lineage_pprs(style) {
            if own.num.is_some() || own.ilvl.is_some() {
                num = own.num.as_ref().map(|(id, _)| id.clone()).or(num);
                ilvl = own.ilvl.or(ilvl);
                if let Some(id) = &num {
                    self.merge_level(&mut ppr, id, ilvl.unwrap_or(0));
                }
            }
            ppr.merge(own);
        }
        let out = Rc::new(ppr);
        self.numbered_chains.insert(style.to_string(), out.clone());
        out
    }

    /// A direct `w:numPr`'s level, above the style.
    fn merge_own_level(&self, ppr: &mut PPr, direct: &PPr) {
        if direct.num.is_none() && direct.ilvl.is_none() {
            return;
        }
        if let Some((id, ilvl)) = direct.num.clone().or_else(|| ppr.num.clone()) {
            let ilvl = direct.ilvl.or(ilvl).or(ppr.ilvl).unwrap_or(0);
            self.merge_level(ppr, &id, ilvl);
        }
    }

    fn merge_level(&self, ppr: &mut PPr, num: &str, ilvl: u8) {
        if let Some((level_ppr, _)) = self
            .numbering
            .level(num, ilvl)
            .and_then(|level| level.look.as_deref())
        {
            ppr.merge(level_ppr);
        }
    }

    /// Word 2007's exception: an 11 or 12 point size, or left alignment,
    /// that the paragraph has from the default paragraph style gives way to
    /// the table style's.
    fn normal_gives_way(
        &self,
        style: &str,
        table_ppr: &PPr,
        table_rpr: &RPr,
        ppr: &mut PPr,
        rpr: &mut RPr,
    ) {
        let normal = self.styles.default_para.as_deref();
        let from_normal = |pick: fn(&PPr, &RPr) -> bool| {
            normal.is_some() && self.styles.set_by(style, pick) == normal
        };
        if table_rpr.size.is_some()
            && matches!(rpr.size, Some(11.0 | 12.0))
            && from_normal(|_, rpr| rpr.size.is_some())
        {
            rpr.size = table_rpr.size;
        }
        if table_ppr.align.is_some()
            && ppr.align == Some(Align::Left)
            && from_normal(|ppr, _| ppr.align.is_some())
        {
            ppr.align = table_ppr.align;
        }
    }

    /// The points in an indent's character: the default paragraph style's
    /// font size (`g3a-i05`).
    pub(crate) fn char_unit(&mut self) -> f64 {
        let chain = self.styles.default_para_chain();
        chain
            .1
            .size
            .or(self.styles.default_rpr.size)
            .unwrap_or(DEFAULT_SIZE)
    }

    /// A run's effective properties over its paragraph's.
    pub(crate) fn run(&mut self, tree: &XmlTree, r: NodeId, para_rpr: &RPr) -> RPr {
        let rpr_node = w_child(tree, r, "rPr");
        let mut rpr = para_rpr.clone();
        if let Some(char_style) = rpr_node
            .and_then(|n| w_child(tree, n, "rStyle"))
            .and_then(|s| w_attr(tree, s, "val"))
        {
            let chain = self.styles.chain(char_style);
            rpr.layer(&chain.1);
        }
        rpr.merge(&read_rpr(tree, rpr_node, &self.theme.palette));
        rpr
    }

    /// A table's style (its own, else the default) and its `w:tblLook`.
    pub(crate) fn table(&mut self, tree: &XmlTree, tbl: NodeId) -> TableFormat {
        let tbl_pr = w_child(tree, tbl, "tblPr");
        // Word for Mac lays out a table whose style is not defined in the
        // default one (`hv23`).
        let named = tbl_pr
            .and_then(|p| w_child(tree, p, "tblStyle"))
            .and_then(|s| w_attr(tree, s, "val"))
            .filter(|id| self.styles.defs.contains_key(*id));
        let style = match named {
            Some(id) => self.styles.table_style(Some(id)),
            None => self.styles.default_table_style(),
        };
        TableFormat {
            style,
            look: TableLook::read(tree, tbl_pr.and_then(|p| w_child(tree, p, "tblLook"))),
        }
    }
}

fn is_numbered(direct: &PPr, style: &PPr) -> bool {
    direct
        .num
        .as_ref()
        .or(style.num.as_ref())
        .is_some_and(|(id, _)| &**id != "0")
}
