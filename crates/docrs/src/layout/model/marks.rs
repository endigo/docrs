use super::look::BorderStyle;
use super::props::on_off;
use crate::wml::W;
use crate::wml::w_attr;
use crate::xml::{NodeId, XmlTree};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TableMarks {
    pub(crate) approximated: bool,
    pub(crate) diagonal: bool,
    pub(crate) patterned: bool,
    pub(crate) boxed_paragraph: bool,
    pub(crate) floating: bool,
    pub(crate) bidi: bool,
}

impl TableMarks {
    pub(super) fn read(tree: &XmlTree, style: NodeId) -> TableMarks {
        let mut marks = TableMarks::default();
        for node in tree.descendants(style) {
            let in_table_props = tree
                .parent(node)
                .is_some_and(|p| tree.is(p, W, "tblPr") || tree.is(p, W, "tcPr"));
            if !in_table_props {
                continue;
            }
            match tree.local_name(node).unwrap_or("") {
                "tblBorders" | "tcBorders" => {
                    marks.approximated |= approximated(tree, node);
                    marks.diagonal |= diagonal(tree, node);
                }
                "shd" => marks.patterned |= patterned(tree, node),
                "tblpPr" => marks.floating = true,
                "bidiVisual" => marks.bidi |= on_off(tree, node),
                _ => {}
            }
        }
        marks
    }

    pub(super) fn or(self, other: TableMarks) -> TableMarks {
        TableMarks {
            approximated: self.approximated || other.approximated,
            diagonal: self.diagonal || other.diagonal,
            patterned: self.patterned || other.patterned,
            boxed_paragraph: self.boxed_paragraph || other.boxed_paragraph,
            floating: self.floating || other.floating,
            bidi: self.bidi || other.bidi,
        }
    }
}

pub(crate) fn approximated(tree: &XmlTree, group: NodeId) -> bool {
    tree.child_elements(group)
        .filter(|&edge| !is_diagonal(tree, edge))
        .any(|edge| {
            w_attr(tree, edge, "val")
                .and_then(BorderStyle::read)
                .is_some_and(|style| !style.drawn())
        })
}

fn is_diagonal(tree: &XmlTree, edge: NodeId) -> bool {
    tree.is(edge, W, "tl2br") || tree.is(edge, W, "tr2bl")
}

pub(crate) fn diagonal(tree: &XmlTree, group: NodeId) -> bool {
    tree.child_elements(group)
        .filter(|&edge| is_diagonal(tree, edge))
        .any(|edge| {
            w_attr(tree, edge, "val")
                .and_then(BorderStyle::read)
                .is_some()
        })
}

pub(crate) fn patterned(tree: &XmlTree, shd: NodeId) -> bool {
    w_attr(tree, shd, "val").is_some_and(|val| !matches!(val, "clear" | "nil" | "solid"))
}
