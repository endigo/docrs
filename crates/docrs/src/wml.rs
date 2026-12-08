//! WordprocessingML names and small tree helpers.

use crate::xml::{NodeData, NodeId, XmlTree};

/// `w:` namespace.
pub const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
pub const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// DrawingML wordprocessingDrawing (`wp:`).
pub const WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
/// DrawingML picture (`pic:`).
pub const PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
/// Office relationships (`r:`).
pub const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const MC: &str = crate::xml::MC_NS;
/// Word 2010 (`w14`).
pub const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
pub(crate) const WP14: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing";
pub(crate) const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
pub(crate) const VML: &str = "urn:schemas-microsoft-com:vml";
pub(crate) const OFFICE: &str = "urn:schemas-microsoft-com:office:office";
pub(crate) const W10: &str = "urn:schemas-microsoft-com:office:word";

/// Namespaces whose `mc:Choice` branches story traversal understands
/// (upstream `_SUPPORTED_MC_NAMESPACES`).
pub const SUPPORTED_MC_NAMESPACES: &[&str] = &[
    "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "http://schemas.openxmlformats.org/drawingml/2006/main",
    "http://schemas.openxmlformats.org/drawingml/2006/picture",
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
    "http://schemas.microsoft.com/office/word/2010/wordml",
    "http://schemas.microsoft.com/office/word/2012/wordml",
    "urn:schemas-microsoft-com:office:office",
    "urn:schemas-microsoft-com:office:word",
    "urn:schemas-microsoft-com:vml",
];

/// True when `id` is the element `w:local`.
pub fn is_w(tree: &XmlTree, id: NodeId, local: &str) -> bool {
    tree.is(id, W, local)
}

pub(crate) fn is_w_any(tree: &XmlTree, node: NodeId, names: &[&str]) -> bool {
    tree.ns_uri(node) == Some(W)
        && tree
            .local_name(node)
            .is_some_and(|local| names.contains(&local))
}

/// `w:local` attribute.
pub fn w_attr<'a>(tree: &'a XmlTree, id: NodeId, local: &str) -> Option<&'a str> {
    tree.attr(id, Some(W), local)
}

/// First direct `w:local` child element.
pub fn w_child(tree: &XmlTree, id: NodeId, local: &str) -> Option<NodeId> {
    tree.first_child_named(id, W, local)
}

/// All direct `w:local` children.
pub fn w_children<'a>(
    tree: &'a XmlTree,
    id: NodeId,
    local: &'a str,
) -> impl Iterator<Item = NodeId> + 'a {
    tree.child_elements(id)
        .filter(move |child| tree.is(*child, W, local))
}

/// Child nodes the upstream XML library iterates for an element: elements, comments and
/// processing instructions (character data is `.text`/`.tail`).
pub fn node_children(tree: &XmlTree, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    tree.children(id)
        .iter()
        .copied()
        .filter(|child| !matches!(tree.data(*child), NodeData::Text(_)))
}

/// Upstream XML `element.text`: character data before the first child node.
pub fn leading_text(tree: &XmlTree, id: NodeId) -> String {
    let mut out = String::new();
    for child in tree.children(id) {
        match tree.data(*child) {
            NodeData::Text(text) => out.push_str(text),
            _ => break,
        }
    }
    out
}

/// upstream `CT_R.text`: the run's text with tabs, breaks and hyphens as
/// characters.
pub fn run_text(tree: &XmlTree, run: NodeId) -> String {
    let mut out = String::new();
    for child in tree.child_elements(run) {
        if tree.ns_uri(child) != Some(W) {
            continue;
        }
        match tree.local_name(child).unwrap_or("") {
            "t" => out.push_str(&leading_text(tree, child)),
            "tab" | "ptab" => out.push('\t'),
            "cr" => out.push('\n'),
            "br" => {
                if w_attr(tree, child, "type").unwrap_or("textWrapping") == "textWrapping" {
                    out.push('\n');
                }
            }
            "noBreakHyphen" => out.push('-'),
            _ => {}
        }
    }
    out
}

/// upstream `CT_P.text`: the direct runs' and hyperlink runs' text.
pub fn paragraph_text(tree: &XmlTree, paragraph: NodeId) -> String {
    let mut out = String::new();
    for child in tree.child_elements(paragraph) {
        if is_w(tree, child, "r") {
            out.push_str(&run_text(tree, child));
        } else if is_w(tree, child, "hyperlink") {
            for run in w_children(tree, child, "r") {
                out.push_str(&run_text(tree, run));
            }
        }
    }
    out
}

/// Descendant-or-self elements in document order (upstream XML `iter()` over
/// elements, comments and PIs).
pub fn iter_nodes(tree: &XmlTree, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    tree.descendants(id)
        .filter(|node| !matches!(tree.data(*node), NodeData::Text(_)))
}

/// Upstream `_first_choice_children`: children with every
/// `mc:AlternateContent` collapsed to its first supported `mc:Choice`, else
/// its first `mc:Fallback`, else nothing.
pub fn first_choice_children(tree: &XmlTree, id: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    collect_choice_children(tree, id, &mut out);
    out
}

fn collect_choice_children(tree: &XmlTree, id: NodeId, out: &mut Vec<NodeId>) {
    for child in node_children(tree, id) {
        if tree.is(child, MC, "AlternateContent") {
            if let Some(branch) = chosen_alternative(tree, child) {
                collect_choice_children(tree, branch, out);
            }
        } else {
            out.push(child);
        }
    }
}

/// The branch of `alternate` (`mc:AlternateContent`) that is read: its
/// first supported `mc:Choice`, else its first `mc:Fallback`.
pub fn chosen_alternative(tree: &XmlTree, alternate: NodeId) -> Option<NodeId> {
    let mut fallback = None;
    for alternative in node_children(tree, alternate) {
        if tree.is(alternative, MC, "Choice") && choice_is_supported(tree, alternative) {
            return Some(alternative);
        }
        if tree.is(alternative, MC, "Fallback") && fallback.is_none() {
            fallback = Some(alternative);
        }
    }
    fallback
}

fn choice_is_supported(tree: &XmlTree, choice: NodeId) -> bool {
    let requires = tree.attr(choice, None, "Requires").unwrap_or("");
    let prefixes: Vec<&str> = requires.split_whitespace().collect();
    !prefixes.is_empty()
        && prefixes.iter().all(|prefix| {
            if *prefix == "xml" {
                return false;
            }
            match tree.lookup_prefix(choice, Some(prefix)) {
                Some(Some(ns)) => SUPPORTED_MC_NAMESPACES.contains(&tree.uri(ns)),
                _ => false,
            }
        })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Compat {
    pub(crate) mode: Option<i64>,
    pub(crate) spread_breaks: bool,
    pub(crate) html_spacing: bool,
    #[cfg_attr(
        not(feature = "pdf"),
        allow(dead_code, reason = "the PDF preflight reads it")
    )]
    pub(crate) balance_byte_widths: bool,
    pub(crate) table_style_order: bool,
    pub(crate) grouped_heads: bool,
    pub(crate) fe_layout: bool,
    pub(crate) open_type_features: bool,
}

impl Compat {
    pub(crate) fn mode_15(self) -> bool {
        is_mode_15(self.mode)
    }

    pub(crate) fn read(settings: Option<&XmlTree>) -> Compat {
        let on = |name: &str| {
            settings.is_some_and(|s| {
                w_child(s, s.root(), "compat")
                    .and_then(|compat| w_child(s, compat, name))
                    .is_some_and(|n| on_off(s, n))
            })
        };
        let setting = |name: &str| settings.and_then(|s| compat_setting(s, name));
        let mode = settings.and_then(compatibility_mode);
        Compat {
            mode,
            spread_breaks: !on("doNotExpandShiftReturn"),
            html_spacing: !on("doNotUseHTMLParagraphAutoSpacing"),
            balance_byte_widths: on("balanceSingleByteDoubleByteWidth"),
            table_style_order: setting("overrideTableStyleFontSizeAndJustification")
                .is_some_and(crate::styles::on_off),
            grouped_heads: setting("differentiateMultirowTableHeaders")
                .map_or(is_mode_15(mode), crate::styles::on_off),
            fe_layout: on("useFELayout"),
            open_type_features: is_mode_15(mode)
                || setting("enableOpenTypeFeatures").is_some_and(crate::styles::on_off),
        }
    }
}

fn is_mode_15(mode: Option<i64>) -> bool {
    mode.is_some_and(|mode| mode >= 15)
}

pub(crate) fn setting_on(settings: Option<&XmlTree>, name: &str) -> bool {
    settings.is_some_and(|s| w_child(s, s.root(), name).is_some_and(|n| on_off(s, n)))
}

pub(crate) fn on_off(tree: &XmlTree, node: NodeId) -> bool {
    !matches!(
        w_attr(tree, node, "val"),
        Some("0" | "false" | "off" | "none")
    )
}

pub(crate) fn compatibility_mode(settings: &XmlTree) -> Option<i64> {
    compat_setting(settings, "compatibilityMode").and_then(|v| v.parse().ok())
}

pub(crate) fn compat_setting<'t>(settings: &'t XmlTree, name: &str) -> Option<&'t str> {
    w_child(settings, settings.root(), "compat")
        .into_iter()
        .flat_map(|compat| w_children(settings, compat, "compatSetting"))
        .find(|s| w_attr(settings, *s, "name") == Some(name))
        .and_then(|s| w_attr(settings, s, "val"))
}

pub(crate) fn set_leading_text(tree: &mut XmlTree, id: NodeId, value: &str) -> crate::Result<()> {
    let leading: Vec<NodeId> = tree
        .children(id)
        .iter()
        .copied()
        .take_while(|child| matches!(tree.data(*child), NodeData::Text(_)))
        .collect();
    match leading.split_first() {
        Some((first, rest)) => {
            tree.set_text(*first, value)?;
            for extra in rest {
                tree.detach(*extra)?;
            }
        }
        None => {
            if !value.is_empty() {
                let node = tree.create_text(value);
                tree.insert(id, 0, node)?;
            }
        }
    }
    Ok(())
}
