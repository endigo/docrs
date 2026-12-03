use std::collections::HashMap;

use super::colour::{Palette, Rgb, SCHEME_SLOTS};
use super::props::MAX_FONT_NAME;
use crate::layout::fonts::{FontKind, candidates};
use crate::wml::{w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(super) struct Theme {
    pub(super) major: Option<String>,
    pub(super) minor: Option<String>,
    pub(super) palette: Palette,
}

pub(super) fn read_theme(tree: Option<&XmlTree>) -> Theme {
    let mut theme = Theme {
        major: None,
        minor: None,
        palette: Palette::default(),
    };
    if let Some(tree) = tree {
        for node in tree.descendants(tree.root()) {
            if tree.is(node, A, "clrScheme") {
                read_scheme(tree, node, &mut theme.palette);
            }
            for (local, slot) in [
                ("majorFont", &mut theme.major),
                ("minorFont", &mut theme.minor),
            ] {
                if tree.is(node, A, local) && slot.is_none() {
                    *slot = tree
                        .first_child_named(node, A, "latin")
                        .and_then(|l| tree.attr(l, None, "typeface"))
                        .filter(|t| !t.is_empty() && t.len() <= MAX_FONT_NAME)
                        .map(str::to_string);
                }
            }
        }
    }
    theme
}

fn read_scheme(tree: &XmlTree, scheme: NodeId, palette: &mut Palette) {
    for (slot, name) in palette.0.iter_mut().zip(SCHEME_SLOTS) {
        if slot.is_some() {
            continue;
        }
        let colour = tree.first_child_named(scheme, A, name).and_then(|c| {
            tree.child_elements(c)
                .find_map(|value| match tree.local_name(value) {
                    Some("srgbClr") => tree.attr(value, None, "val"),
                    Some("sysClr") => tree.attr(value, None, "lastClr"),
                    _ => None,
                })
        });
        *slot = colour.and_then(Rgb::hex);
    }
}

#[derive(Debug, Clone, Default)]
pub struct FontTable {
    kinds: HashMap<String, FontKind>,
    alt_names: HashMap<String, String>,
}

impl FontTable {
    pub(super) fn read(tree: Option<&XmlTree>) -> FontTable {
        let mut out = FontTable::default();
        let Some(tree) = tree else {
            return out;
        };
        for font in w_children(tree, tree.root(), "font") {
            let Some(name) = w_attr(tree, font, "name").filter(|n| n.len() <= MAX_FONT_NAME) else {
                continue;
            };
            let key = name.to_lowercase();
            let fixed =
                w_child(tree, font, "pitch").and_then(|p| w_attr(tree, p, "val")) == Some("fixed");
            let kind = match w_child(tree, font, "family").and_then(|f| w_attr(tree, f, "val")) {
                _ if fixed => FontKind::Mono,
                Some("modern") => FontKind::Mono,
                Some("roman") => FontKind::Serif,
                _ => FontKind::Sans,
            };
            let alt = w_child(tree, font, "altName")
                .and_then(|a| w_attr(tree, a, "val"))
                .map(str::trim)
                .filter(|alt| !alt.is_empty() && alt.len() <= MAX_FONT_NAME);
            if let Some(alt) = alt {
                out.alt_names.insert(key.clone(), alt.to_string());
            }
            out.kinds.insert(key, kind);
        }
        out
    }

    pub(super) fn kind_unless_listed(&mut self, name: &str, kind: FontKind) {
        self.kinds.entry(name.to_lowercase()).or_insert(kind);
    }

    pub(crate) fn kind(&self, name: &str) -> FontKind {
        self.kinds
            .get(&name.to_lowercase())
            .copied()
            .unwrap_or(FontKind::Serif)
    }

    pub(crate) fn alt_name(&self, name: &str) -> Option<&str> {
        self.alt_names.get(&name.to_lowercase()).map(String::as_str)
    }

    pub(crate) fn candidates(&self, name: &str) -> Vec<String> {
        candidates(name, self.alt_name(name), self.kind(name))
    }

    #[cfg(feature = "pdf")]
    pub(crate) fn resolved(&self, family: &str) -> String {
        use crate::layout::fonts::{substitute_family, word_picks_by_class};
        let substitute = word_picks_by_class(family).then(|| substitute_family(self.kind(family)));
        substitute.unwrap_or(family).to_string()
    }
}
