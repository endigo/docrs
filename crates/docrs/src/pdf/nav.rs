use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use super::writer::{Dict, Object, Ref, Writer, count, name, text};
use super::{PdfWarning, Tally};
use crate::layout::Link;
use crate::{Error, Result};

const LINK_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

const SCHEME_SKIPPED: &str = "pdf_link_scheme_skipped";
const TARGET_MISSING: &str = "pdf_link_target_missing";

const ADJACENT: f64 = 0.5;
const NAME_TREE_LEAF: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkId(pub usize);

impl Rect {
    fn touches(&self, next: &Rect) -> bool {
        next.left <= self.right + ADJACENT && self.left <= next.right + ADJACENT
    }

    fn union(&self, other: &Rect) -> Rect {
        Rect {
            left: self.left.min(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
        }
    }
}

const DEST_INDENT: f64 = 2.16;
const DOCUMENT_START: &str = "_top";

#[derive(Debug, Clone, Copy)]
struct Place {
    page: usize,
    top: f64,
}

#[derive(Debug, Clone, Copy)]
struct Spot {
    page: usize,
    left: f64,
    top: f64,
}

#[derive(Debug, Clone, PartialEq)]
enum Target {
    Uri(Rc<str>),
    Anchor(Rc<str>),
}

#[derive(Debug)]
struct Annotation {
    id: LinkId,
    page: usize,
    line: usize,
    rect: Rect,
    target: Target,
}

#[derive(Debug)]
struct Destination {
    key: String,
    spot: Spot,
}

#[derive(Debug)]
struct Heading {
    level: u8,
    title: String,
    place: Place,
}

#[derive(Debug, Default)]
pub struct Navigation {
    links: Vec<Annotation>,
    destinations: BTreeMap<String, Destination>,
    headings: Vec<Heading>,
    start: Option<Spot>,
    targets: HashMap<u32, std::result::Result<Target, String>>,
    warned: BTreeSet<LinkId>,
    tally: Tally,
}

pub(super) struct Written {
    pub(super) annots: Vec<Vec<Object>>,
    pub(super) catalog: Vec<(&'static str, Object)>,
    pub(super) warnings: Vec<PdfWarning>,
}

impl Navigation {
    #[cfg(feature = "test-support")]
    pub fn link(&mut self, id: LinkId, page: usize, line: usize, rect: Rect, target: &Link) {
        self.place(id, page, line, rect, resolve(target));
    }

    pub(super) fn model_link(
        &mut self,
        id: LinkId,
        page: usize,
        line: usize,
        rect: Rect,
        index: u32,
        target: &Link,
    ) {
        let resolved = self.targets.entry(index).or_insert_with(|| resolve(target));
        let resolved = resolved.clone();
        self.place(id, page, line, rect, resolved);
    }

    fn place(
        &mut self,
        id: LinkId,
        page: usize,
        line: usize,
        rect: Rect,
        resolved: std::result::Result<Target, String>,
    ) {
        let target = match resolved {
            Ok(target) => target,
            Err(sample) => return self.warn(id, SCHEME_SKIPPED, sample),
        };
        let continued = self.links.last_mut().filter(|last| {
            (last.id, last.page, last.line) == (id, page, line) && last.rect.touches(&rect)
        });
        match continued {
            Some(last) => last.rect = last.rect.union(&rect),
            None => self.links.push(Annotation {
                id,
                page,
                line,
                rect,
                target,
            }),
        }
    }

    pub fn destination(&mut self, name: &str, page: usize, left: f64, top: f64) {
        self.destinations
            .entry(bookmark_key(name))
            .or_insert_with(|| Destination {
                key: dest_key(name),
                spot: Spot { page, left, top },
            });
    }

    pub fn text_area(&mut self, left: f64, top: f64) {
        self.start = Some(Spot { page: 0, left, top });
    }

    pub fn heading(&mut self, level: u8, title: &str, page: usize, top: f64) {
        let title = outline_title(title);
        if !title.is_empty() {
            self.headings.push(Heading {
                level,
                title,
                place: Place { page, top },
            });
        }
    }

    fn warn(&mut self, id: LinkId, code: &'static str, sample: String) {
        if self.warned.insert(id) {
            self.tally.note(code, "link", None, Some(sample));
        }
    }

    pub(super) fn write(mut self, writer: &mut Writer, pages: &[(Ref, f64)]) -> Result<Written> {
        let page_ref = |page: usize| {
            pages.get(page).map(|&(at, _)| at).ok_or_else(|| {
                Error::internal(
                    "pdf_nav_page",
                    format!("navigation names page {page} of {}", pages.len()),
                )
            })
        };
        let mut annots = vec![Vec::new(); pages.len()];
        for link in std::mem::take(&mut self.links) {
            let page = page_ref(link.page)?;
            let action = match &link.target {
                Target::Uri(uri) => Dict::new().with("S", name("URI")).with("URI", text(uri)),
                Target::Anchor(anchor) => {
                    let goes = if is_document_start(anchor) {
                        match self.start {
                            Some(spot) => spot_destination(page_ref(0)?, spot),
                            None => destination(page_ref(0)?, pages[0].1),
                        }
                    } else if let Some(dest) = self.destinations.get(&bookmark_key(anchor)) {
                        text(&dest.key)
                    } else {
                        self.warn(link.id, TARGET_MISSING, anchor.to_string());
                        continue;
                    };
                    Dict::new().with("S", name("GoTo")).with("D", goes)
                }
            };
            let at = writer.alloc()?;
            writer.dict(
                at,
                Dict::new()
                    .with("Type", name("Annot"))
                    .with("Subtype", name("Link"))
                    .with("Rect", rect(&link.rect))
                    .with("Border", vec![0.into(), 0.into(), 0.into()])
                    .with("P", page)
                    .with("A", action),
            )?;
            annots[link.page].push(at.into());
        }
        let mut catalog = Vec::new();
        if !self.destinations.is_empty() {
            let dests = self.write_dests(writer, &page_ref)?;
            catalog.push(("Names", Dict::new().with("Dests", dests).into()));
        }
        if !self.headings.is_empty() {
            let outline = self.write_outline(writer, &page_ref)?;
            catalog.push(("Outlines", outline.into()));
            catalog.push(("PageMode", name("UseOutlines")));
        }
        Ok(Written {
            annots,
            catalog,
            warnings: self.tally.finish(),
        })
    }

    fn write_dests(
        &self,
        writer: &mut Writer,
        page_ref: &impl Fn(usize) -> Result<Ref>,
    ) -> Result<Ref> {
        let mut sorted: Vec<&Destination> = self.destinations.values().collect();
        sorted.sort_by(|a, b| a.key.cmp(&b.key));
        let mut entries = Vec::with_capacity(sorted.len());
        for dest in sorted {
            let place = spot_destination(page_ref(dest.spot.page)?, dest.spot);
            entries.push((dest.key.as_str(), place));
        }
        let names = |entries: &[(&str, Object)]| -> Vec<Object> {
            entries
                .iter()
                .flat_map(|(key, dest)| [text(key), dest.clone()])
                .collect()
        };
        let root = writer.alloc()?;
        if entries.len() <= NAME_TREE_LEAF {
            writer.dict(root, Dict::new().with("Names", names(&entries)))?;
            return Ok(root);
        }
        let mut kids = Vec::new();
        for leaf in entries.chunks(NAME_TREE_LEAF) {
            let at = writer.alloc()?;
            let limits = vec![text(leaf[0].0), text(leaf[leaf.len() - 1].0)];
            writer.dict(
                at,
                Dict::new()
                    .with("Limits", limits)
                    .with("Names", names(leaf)),
            )?;
            kids.push(at.into());
        }
        writer.dict(root, Dict::new().with("Kids", kids))?;
        Ok(root)
    }

    fn write_outline(
        &self,
        writer: &mut Writer,
        page_ref: &impl Fn(usize) -> Result<Ref>,
    ) -> Result<Ref> {
        let parents = outline_parents(&self.headings);
        let mut descendants = vec![0usize; self.headings.len()];
        for item in (0..self.headings.len()).rev() {
            if let Some(parent) = parents[item] {
                descendants[parent] += 1 + descendants[item];
            }
        }
        let mut top = Vec::new();
        let mut kids = vec![Vec::new(); self.headings.len()];
        for (item, parent) in parents.iter().enumerate() {
            match parent {
                Some(parent) => kids[*parent].push(item),
                None => top.push(item),
            }
        }
        let root = writer.alloc()?;
        let refs = (0..self.headings.len())
            .map(|_| writer.alloc())
            .collect::<Result<Vec<Ref>>>()?;
        let ends = |dict: Dict, items: &[usize]| match (items.first(), items.last()) {
            (Some(&first), Some(&last)) => dict.with("First", refs[first]).with("Last", refs[last]),
            _ => dict,
        };
        let outlines = Dict::new()
            .with("Type", name("Outlines"))
            .with("Count", count(self.headings.len())?);
        writer.dict(root, ends(outlines, &top))?;
        let levels = std::iter::once((root, &top)).chain(refs.iter().copied().zip(&kids));
        for (parent, siblings) in levels {
            for (index, &item) in siblings.iter().enumerate() {
                let heading = &self.headings[item];
                let place = destination(page_ref(heading.place.page)?, heading.place.top);
                let mut dict = Dict::new()
                    .with("Title", text(&heading.title))
                    .with("Parent", parent)
                    .with("Dest", place);
                if index > 0 {
                    dict.set("Prev", refs[siblings[index - 1]]);
                }
                if let Some(&next) = siblings.get(index + 1) {
                    dict.set("Next", refs[next]);
                }
                if !kids[item].is_empty() {
                    dict.set("Count", count(descendants[item])?);
                }
                writer.dict(refs[item], ends(dict, &kids[item]))?;
            }
        }
        Ok(root)
    }
}

fn outline_parents(headings: &[Heading]) -> Vec<Option<usize>> {
    let mut open: Vec<usize> = Vec::new();
    headings
        .iter()
        .enumerate()
        .map(|(item, heading)| {
            while open
                .last()
                .is_some_and(|&above| headings[above].level >= heading.level)
            {
                open.pop();
            }
            let parent = open.last().copied();
            open.push(item);
            parent
        })
        .collect()
}

pub(super) fn bookmark_key(name: &str) -> String {
    name.to_lowercase()
}

fn scheme(target: &str) -> Option<String> {
    let (scheme, _) = target.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then(|| scheme.to_ascii_lowercase())
}

fn resolve(link: &Link) -> std::result::Result<Target, String> {
    match link {
        Link::Anchor(anchor) => Ok(Target::Anchor(anchor.as_str().into())),
        Link::Uri(uri) => drawn_uri(uri).map(|uri| Target::Uri(ascii_uri(uri).into())),
    }
}

pub(super) fn drawn_uri(uri: &str) -> std::result::Result<&str, String> {
    let uri = uri.trim();
    match scheme(uri) {
        Some(scheme) if LINK_SCHEMES.contains(&scheme.as_str()) => Ok(uri),
        scheme => Err(scheme.map_or_else(|| "relative".into(), |s| format!("{s}:"))),
    }
}

fn ascii_uri(uri: &str) -> String {
    let mut out = String::with_capacity(uri.len());
    for byte in uri.bytes() {
        if byte.is_ascii_graphic() {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn outline_title(title: &str) -> String {
    title
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn dest_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if matches!(byte, b' '..=b'~') && byte != b'%' {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub(super) fn is_document_start(anchor: &str) -> bool {
    bookmark_key(anchor) == DOCUMENT_START
}

fn spot_destination(page: Ref, spot: Spot) -> Object {
    vec![
        page.into(),
        name("XYZ"),
        (spot.left - DEST_INDENT).into(),
        spot.top.into(),
        0.into(),
    ]
    .into()
}

fn destination(page: Ref, top: f64) -> Object {
    vec![
        page.into(),
        name("XYZ"),
        Object::Null,
        top.into(),
        Object::Null,
    ]
    .into()
}

fn rect(rect: &Rect) -> Object {
    vec![
        rect.left.into(),
        rect.bottom.into(),
        rect.right.into(),
        rect.top.into(),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_one_model_link_share_its_target() {
        let mut nav = Navigation::default();
        let rect = |left| Rect {
            left,
            bottom: 0.0,
            right: left + 10.0,
            top: 10.0,
        };
        for (n, target) in [
            Link::Anchor("a".repeat(1000)),
            Link::Uri("https://example.com/".into()),
        ]
        .iter()
        .enumerate()
        {
            nav.model_link(LinkId(2 * n), 0, 0, rect(0.0), n as u32, target);
            nav.model_link(LinkId(2 * n + 1), 1, 5, rect(50.0), n as u32, target);
        }
        let shared = |a: &Target, b: &Target| match (a, b) {
            (Target::Anchor(a), Target::Anchor(b)) | (Target::Uri(a), Target::Uri(b)) => {
                Rc::ptr_eq(a, b)
            }
            _ => false,
        };
        assert_eq!(nav.links.len(), 4);
        assert!(shared(&nav.links[0].target, &nav.links[1].target));
        assert!(shared(&nav.links[2].target, &nav.links[3].target));
        assert!(!shared(&nav.links[0].target, &nav.links[2].target));
    }
}
