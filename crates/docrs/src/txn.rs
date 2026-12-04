//! Transactions over several parts, committed together or not at all.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::package::content_types::{CT_NS, extension};
use crate::package::rels::{
    RELS_CONTENT_TYPE, RELS_NS, Relationship, base_uri, relationships_from_tree, relative_ref,
    rels_member_for, rt, single_target, source_part_name,
};
use crate::unicode::casefold;
use crate::xml::{self, XmlTree};
use crate::{Document, Error, Limits, Result};

const DEFAULT_CONTENT_TYPES: &[(&str, &str)] = &[
    (
        "bin",
        "application/vnd.openxmlformats-officedocument.presentationml.printerSettings",
    ),
    (
        "bin",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings",
    ),
    (
        "bin",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.printerSettings",
    ),
    ("bmp", "image/bmp"),
    ("emf", "image/x-emf"),
    ("fntdata", "application/x-fontdata"),
    ("gif", "image/gif"),
    ("jpe", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("png", "image/png"),
    ("rels", RELS_CONTENT_TYPE),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("wdp", "image/vnd.ms-photo"),
    ("wmf", "image/x-wmf"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("xml", "application/xml"),
];

const CONTENT_TYPES: &str = "[Content_Types].xml";

/// Relationship target.
#[derive(Debug, Clone, Copy)]
pub enum RelTarget<'a> {
    /// An internal part (member name).
    Part(&'a str),
    /// An external URI.
    External(&'a str),
}

type RelKey = (String, bool, String);

#[derive(Debug, Default)]
struct RelIndex {
    ids: HashSet<String>,
    first: HashMap<RelKey, String>,
    lowest_free: usize,
}

impl RelIndex {
    fn new(relationships: Vec<Relationship>, base: &str) -> Self {
        let mut index = RelIndex {
            lowest_free: 1,
            ..RelIndex::default()
        };
        for rel in relationships {
            let target = if rel.external {
                rel.target.clone()
            } else {
                casefold(rel.target_part_name(base).trim_start_matches('/'))
            };
            index
                .first
                .entry((rel.rel_type, rel.external, target))
                .or_insert_with(|| rel.id.clone());
            index.ids.insert(rel.id);
        }
        index
    }

    fn claim(&mut self, key: RelKey) -> String {
        while self.ids.contains(&format!("rId{}", self.lowest_free)) {
            self.lowest_free += 1;
        }
        let r_id = format!("rId{}", self.lowest_free);
        self.ids.insert(r_id.clone());
        self.first.insert(key, r_id.clone());
        r_id
    }
}

fn rel_key(rel_type: &str, target: RelTarget<'_>) -> RelKey {
    match target {
        RelTarget::External(url) => (rel_type.to_string(), true, url.to_string()),
        RelTarget::Part(member) => (rel_type.to_string(), false, casefold(member)),
    }
}

#[derive(Debug, Clone)]
struct ImageWalk {
    visited: HashSet<String>,
    listed: HashSet<String>,
    first_by_sha1: HashMap<String, String>,
    numbers: HashSet<u64>,
    lowest_free: u64,
    dangling: HashSet<String>,
}

fn is_rels(part: &str) -> bool {
    casefold(part).ends_with(".rels")
}

fn partname_idx(member: &str) -> Option<u64> {
    let filename = member.rsplit('/').next().unwrap_or(member);
    let stem = match filename.rfind('.') {
        Some(dot) if filename[..dot].chars().any(|c| c != '.') => &filename[..dot],
        _ => filename,
    };
    let letters = stem.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    if letters == 0 {
        return None;
    }
    let rest = &stem[letters..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.starts_with('0') {
        return None;
    }
    digits.parse().ok()
}

/// A staged change set ready for [`Document::commit`].
#[derive(Debug, Default)]
pub struct Staged {
    trees: BTreeMap<String, XmlTree>,
    new_parts: Vec<(String, String)>,
    binaries: BTreeMap<String, Vec<u8>>,
    removed: BTreeSet<String>,
    #[cfg_attr(
        not(feature = "markdown"),
        allow(dead_code, reason = "a conversion reads it")
    )]
    measures: BTreeMap<String, Measure>,
}

#[derive(Debug)]
#[cfg_attr(
    not(feature = "markdown"),
    allow(dead_code, reason = "a conversion reads it")
)]
struct Measure {
    bytes: u64,
    units: u64,
    refusal: Option<Error>,
}

impl Staged {
    /// Parts that will change or be added.
    pub fn touched_parts(&self) -> Vec<&str> {
        self.trees
            .keys()
            .chain(self.binaries.keys())
            .map(String::as_str)
            .collect()
    }

    /// Nothing staged.
    pub fn is_empty(&self) -> bool {
        self.trees.is_empty() && self.binaries.is_empty() && self.removed.is_empty()
    }

    /// Existing parts the commit removes (a name the change set adds back
    /// is not removed).
    pub fn removed_parts(&self) -> Vec<&str> {
        self.removed
            .iter()
            .filter(|name| !self.new_parts.iter().any(|(new, _)| new == *name))
            .map(String::as_str)
            .collect()
    }
}

#[cfg(feature = "markdown")]
impl Staged {
    pub(crate) fn check_within(&mut self, package: &crate::package::Package) -> Result<()> {
        let limits = package.limits();
        let kept: Vec<_> = package
            .parts()
            .filter(|part| {
                let name = part.name();
                !self.removed.contains(name)
                    && !self.trees.contains_key(name)
                    && !self.binaries.contains_key(name)
            })
            .collect();
        let entries = kept.len() + self.trees.len() + self.binaries.len();
        Limits::check("max_entries", limits.max_entries, entries as u64)?;
        let sizes = kept
            .iter()
            .map(|part| part.current_bytes().len() as u64)
            .chain(self.measures.values().map(|measure| measure.bytes))
            .chain(self.binaries.values().map(|bytes| bytes.len() as u64));
        let mut total = 0u64;
        for size in sizes {
            Limits::check("max_part_bytes", limits.max_part_bytes, size)?;
            total = total.saturating_add(size);
            Limits::check("max_total_part_bytes", limits.max_total_part_bytes, total)?;
        }
        let mut units = kept.iter().map(|part| part.charged_units()).sum::<u64>();
        for measure in self.measures.values_mut() {
            if let Some(refusal) = measure.refusal.take() {
                return Err(refusal);
            }
            units = units.saturating_add(measure.units);
        }
        Limits::check("max_xml_units", limits.max_xml_units, units)
    }
}

/// A transaction over one document.
pub struct Txn<'d> {
    doc: &'d Document,
    trees: BTreeMap<String, XmlTree>,
    new_parts: Vec<(String, String)>,
    binaries: BTreeMap<String, Vec<u8>>,
    removed: BTreeSet<String>,
    new_part_folds: HashMap<String, String>,
    rel_indexes: HashMap<String, RelIndex>,
    digests: HashMap<String, String>,
    image_walk: Option<ImageWalk>,
    #[cfg_attr(
        not(feature = "markdown"),
        allow(dead_code, reason = "a conversion reads it")
    )]
    staged_at: HashMap<String, usize>,
    #[cfg_attr(
        not(feature = "markdown"),
        allow(dead_code, reason = "a conversion reads it")
    )]
    discarded: HashMap<String, usize>,
    #[cfg_attr(
        not(feature = "markdown"),
        allow(dead_code, reason = "a conversion reads it")
    )]
    entries: usize,
    #[cfg_attr(
        not(feature = "markdown"),
        allow(dead_code, reason = "a conversion reads it")
    )]
    binary_bytes: u64,
}

#[cfg(feature = "markdown")]
impl Txn<'_> {
    pub(crate) fn discard(&mut self, part: &str, node: xml::NodeId) -> Result<()> {
        let tree = self.tree_mut(part)?;
        let size = tree.descendants(node).count();
        crate::authoring::remove(tree, node)?;
        *self.discarded.entry(part.to_string()).or_default() += size;
        Ok(())
    }

    pub(crate) fn charge_built(&self) -> Result<()> {
        self.charge_ahead("", 0)
    }

    pub(crate) fn room(&self, part: &str) -> u64 {
        let limits = self.doc.package().limits();
        let total: u64 = self
            .trees
            .iter()
            .map(|(name, tree)| self.built(name, tree))
            .sum();
        let own = self
            .trees
            .get(part)
            .map_or(0, |tree| self.built(part, tree));
        limits
            .max_xml_nodes
            .saturating_sub(own)
            .min(limits.max_xml_units.saturating_sub(total))
    }

    fn built(&self, name: &str, tree: &XmlTree) -> u64 {
        let staged_at = self.staged_at.get(name).copied().unwrap_or(0);
        let discarded = self.discarded.get(name).copied().unwrap_or(0);
        tree.arena_len().saturating_sub(staged_at + discarded) as u64
    }

    pub(crate) fn charge_ahead(&self, part: &str, ahead: u64) -> Result<()> {
        let limits = self.doc.package().limits();
        let entries = self.entries.saturating_sub(self.removed.len()) + self.new_parts.len();
        Limits::check("max_entries", limits.max_entries, entries as u64)?;
        Limits::check(
            "max_total_part_bytes",
            limits.max_total_part_bytes,
            self.binary_bytes,
        )?;
        let mut total = ahead;
        for (name, tree) in &self.trees {
            let built = self.built(name, tree);
            let charged = if name == part { built + ahead } else { built };
            Limits::check("max_xml_nodes", limits.max_xml_nodes, charged)
                .map_err(|err| err.context(format!("building XML part {name:?}")))?;
            total = total.saturating_add(built);
        }
        Limits::check("max_xml_units", limits.max_xml_units, total)
    }
}

impl<'d> Txn<'d> {
    /// Begin a transaction.
    pub fn new(doc: &'d Document) -> Self {
        Txn {
            doc,
            trees: BTreeMap::new(),
            new_parts: Vec::new(),
            binaries: BTreeMap::new(),
            removed: BTreeSet::new(),
            new_part_folds: HashMap::new(),
            rel_indexes: HashMap::new(),
            digests: HashMap::new(),
            image_walk: None,
            staged_at: HashMap::new(),
            discarded: HashMap::new(),
            entries: doc.package().parts().count(),
            binary_bytes: 0,
        }
    }

    /// The document being edited.
    pub fn document(&self) -> &'d Document {
        self.doc
    }

    /// Actual member name for `name` (case-insensitive, staged parts included).
    pub fn resolve(&self, name: &str) -> Option<String> {
        let bare = name.trim_start_matches('/');
        if let Some(existing) = self.new_part_folds.get(&casefold(bare)) {
            return Some(existing.clone());
        }
        self.doc
            .package()
            .resolve_member(bare)
            .filter(|member| !self.removed.contains(*member))
            .map(str::to_string)
    }

    /// Remove an existing part: its member, its relationships part and its
    /// `[Content_Types].xml` override go when the change set commits.
    /// Relationships that target it are the caller's to remove. A part added
    /// in this transaction cannot be removed; a removed name can be added
    /// again.
    pub fn remove_part(&mut self, name: &str) -> Result<()> {
        let Some(member) = self.resolve(name) else {
            return Ok(());
        };
        if self.new_parts.iter().any(|(n, _)| *n == member) {
            return Err(Error::internal(
                "remove_new_part",
                format!("part {member} was added in this transaction"),
            ));
        }
        if member == CONTENT_TYPES || member == self.doc.package().main_part_name() {
            return Err(Error::internal(
                "remove_required_part",
                format!("part {member} cannot be removed"),
            ));
        }
        let rels_member = rels_member_for(&format!("/{member}"));
        self.drop_content_type_override(&member)?;
        self.trees.remove(&member);
        if let Some(bytes) = self.binaries.remove(&member) {
            self.binary_bytes -= bytes.len() as u64;
        }
        self.digests.remove(&member);
        self.rel_indexes.remove(&member);
        self.image_walk = None;
        self.removed.insert(member);
        if let Some(rels) = self.resolve(&rels_member) {
            self.rel_indexes.remove(&rels);
            self.trees.remove(&rels);
            self.removed.insert(rels);
        }
        Ok(())
    }

    /// Current tree of `part` (staged or live).
    pub fn tree(&self, part: &str) -> Result<&XmlTree> {
        match self.trees.get(part) {
            Some(tree) => Ok(tree),
            None => self.doc.package().xml(part),
        }
    }

    /// Mutable staged tree of `part` (cloned on first write).
    pub fn tree_mut(&mut self, part: &str) -> Result<&mut XmlTree> {
        self.rel_indexes.remove(part);
        if self.image_walk.is_some() && is_rels(part) {
            self.image_walk = None;
        }
        self.staged_tree_mut(part)
    }

    fn staged_tree_mut(&mut self, part: &str) -> Result<&mut XmlTree> {
        if !self.trees.contains_key(part) {
            let tree = self.doc.package().xml(part)?.clone();
            self.staged_at.insert(part.to_string(), tree.arena_len());
            self.trees.insert(part.to_string(), tree);
        }
        self.trees
            .get_mut(part)
            .ok_or_else(|| Error::internal("txn_tree", "staged tree vanished"))
    }

    /// Content type of `part` as it will be after commit.
    pub fn content_type(&self, part: &str) -> Option<String> {
        if let Some((_, ct)) = self.new_parts.iter().find(|(n, _)| n == part) {
            return Some(ct.clone());
        }
        self.doc
            .package()
            .part(part)
            .and_then(|p| p.content_type())
            .map(str::to_string)
    }

    /// Relationships from `source` (`/` or a member name).
    pub fn relationships(&self, source: &str) -> Result<Vec<Relationship>> {
        let source_name = source_part_name(source);
        let rels_member = rels_member_for(&source_name);
        let relationships = match self.resolve(&rels_member) {
            Some(member) => relationships_from_tree(self.tree(&member)?, base_uri(&source_name))?,
            None => Vec::new(),
        };
        crate::xml::tree::count_work(relationships.len());
        Ok(relationships)
    }

    /// Internal relationships from `source` with the member each targets;
    /// one whose target is missing from the package is left out.
    pub fn resolved_relationships(&self, source: &str) -> Result<Vec<(Relationship, String)>> {
        let source_name = source_part_name(source);
        let base = base_uri(&source_name);
        Ok(self
            .relationships(source)?
            .into_iter()
            .filter(|rel| !rel.external)
            .filter_map(|rel| {
                let member = self.resolve(&rel.target_part_name(base))?;
                Some((rel, member))
            })
            .collect())
    }

    /// Members targeted by the internal relationships of any of `rel_types`
    /// from `source`, in relationship order.
    pub fn parts_related_by(&self, source: &str, rel_types: &[&str]) -> Result<Vec<String>> {
        Ok(self
            .resolved_relationships(source)?
            .into_iter()
            .filter(|(rel, _)| rel_types.contains(&rel.rel_type.as_str()))
            .map(|(_, member)| member)
            .collect())
    }

    /// Member targeted by the internal relationship `r_id` from `source`.
    pub fn part_related_by_id(&self, source: &str, r_id: &str) -> Result<Option<String>> {
        Ok(self
            .resolved_relationships(source)?
            .into_iter()
            .find(|(rel, _)| rel.id == r_id)
            .map(|(_, member)| member))
    }

    /// Member targeted by the single internal relationship of exact
    /// `rel_type` from `source` (upstream `part_related_by`).
    pub fn part_related_by(&self, source: &str, rel_type: &str) -> Result<Option<String>> {
        let source_name = source_part_name(source);
        Ok(
            single_target(&self.relationships(source)?, rel_type, &source_name)?
                .and_then(|target| self.resolve(&target)),
        )
    }

    /// Upstream `next_partname("/word/header%d.xml")` with `{}` as the
    /// number placeholder (member names, no leading slash).
    pub fn next_partname(&self, template: &str) -> String {
        let count = self.doc.package().parts().count() + self.new_parts.len();
        (1..=count + 1)
            .map(|n| template.replace("{}", &n.to_string()))
            .find(|candidate| {
                self.resolve(candidate).is_none()
                    && self.doc.package().resolve_member(candidate).is_none()
            })
            .unwrap_or_else(|| template.replace("{}", &(count + 1).to_string()))
    }

    /// Add a new XML part and describe it in `[Content_Types].xml`.
    pub fn add_xml_part(&mut self, name: &str, content_type: &str, tree: XmlTree) -> Result<()> {
        if self.resolve(name).is_some() {
            return Err(Error::internal(
                "duplicate_part",
                format!("part {name} already exists"),
            ));
        }
        self.declare_content_type(name, content_type)?;
        self.trees.insert(name.to_string(), tree);
        self.record_new_part(name, content_type);
        Ok(())
    }

    /// Add a new binary part (e.g. an image) and describe it in
    /// `[Content_Types].xml` with the same Default/Override rule as XML parts.
    pub fn add_binary_part(
        &mut self,
        name: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<()> {
        if self.resolve(name).is_some() {
            return Err(Error::internal(
                "duplicate_part",
                format!("part {name} already exists"),
            ));
        }
        self.declare_content_type(name, content_type)?;
        self.binary_bytes += bytes.len() as u64;
        self.binaries.insert(name.to_string(), bytes);
        self.record_new_part(name, content_type);
        Ok(())
    }

    fn record_new_part(&mut self, name: &str, content_type: &str) {
        self.digests.remove(name);
        let folded = casefold(name);
        if self
            .image_walk
            .as_ref()
            .is_some_and(|walk| walk.dangling.contains(&folded) || is_rels(name))
        {
            self.image_walk = None;
        }
        self.new_part_folds.insert(folded, name.to_string());
        self.new_parts
            .push((name.to_string(), content_type.to_string()));
    }

    /// Current bytes of a part (staged binary or live), `None` when absent.
    pub fn binary(&self, part: &str) -> Option<std::borrow::Cow<'_, [u8]>> {
        if let Some(bytes) = self.binaries.get(part) {
            return Some(std::borrow::Cow::Borrowed(bytes.as_slice()));
        }
        self.doc.package().part(part).map(|p| p.current_bytes())
    }

    /// SHA-1 (hex) of a part's current bytes, computed once per part.
    pub fn part_sha1(&mut self, part: &str) -> Option<String> {
        if let Some(digest) = self.digests.get(part) {
            return Some(digest.clone());
        }
        let digest = crate::image::sha1_hex(&self.binary(part)?);
        self.digests.insert(part.to_string(), digest.clone());
        Some(digest)
    }

    pub(crate) fn image_part_with_sha1(&mut self, sha1: &str) -> Result<Option<String>> {
        Ok(self.image_walk()?.first_by_sha1.get(sha1).cloned())
    }

    pub(crate) fn next_image_number(&mut self) -> Result<u64> {
        let walk = self.image_walk()?;
        while walk.numbers.contains(&walk.lowest_free) {
            walk.lowest_free += 1;
        }
        Ok(walk.lowest_free)
    }

    fn image_walk(&mut self) -> Result<&mut ImageWalk> {
        if self.image_walk.is_none() {
            let walk = self.walk_images()?;
            self.image_walk = Some(walk);
        }
        self.image_walk
            .as_mut()
            .ok_or_else(|| Error::internal("txn_image_walk", "image walk vanished"))
    }

    fn walk_images(&mut self) -> Result<ImageWalk> {
        let mut walk = ImageWalk {
            visited: HashSet::new(),
            listed: HashSet::new(),
            first_by_sha1: HashMap::new(),
            numbers: HashSet::new(),
            lowest_free: 1,
            dangling: HashSet::new(),
        };
        let mut order = Vec::new();
        self.walk_from("/", &mut walk, &mut order)?;
        for part in order {
            self.list_image(&mut walk, part);
        }
        Ok(walk)
    }

    fn walk_from(&self, source: &str, walk: &mut ImageWalk, order: &mut Vec<String>) -> Result<()> {
        let base = base_uri(&source_part_name(source)).to_string();
        for rel in self.relationships(source)? {
            if rel.external {
                continue;
            }
            let target = rel.target_part_name(&base);
            let Some(member) = self.resolve(&target) else {
                walk.dangling
                    .insert(casefold(target.trim_start_matches('/')));
                continue;
            };
            if rel.rel_type == rt::IMAGE && walk.listed.insert(member.clone()) {
                order.push(member.clone());
            }
            if walk.visited.insert(member.clone()) {
                self.walk_from(&member, walk, order)?;
            }
        }
        Ok(())
    }

    fn list_image(&mut self, walk: &mut ImageWalk, part: String) {
        if let Some(sha1) = self.part_sha1(&part) {
            walk.first_by_sha1
                .entry(sha1)
                .or_insert_with(|| part.clone());
        }
        walk.numbers.extend(partname_idx(&part));
    }

    fn extend_image_walk(&mut self, source: &str, rel_type: &str, target: &str) {
        let Some(mut walk) = self.image_walk.take() else {
            return;
        };
        let source_reached = source == "/"
            || self
                .resolve(source)
                .is_some_and(|member| walk.visited.contains(&member));
        let Some(member) = self.resolve(target) else {
            return;
        };
        let has_relationships = self
            .resolve(&rels_member_for(&format!("/{member}")))
            .is_some();
        if !source_reached || has_relationships {
            return;
        }
        let is_image = rel_type == rt::IMAGE;
        if walk.visited.contains(&member) {
            let unchanged = !is_image
                || walk.listed.contains(&member)
                    && self
                        .part_sha1(&member)
                        .is_none_or(|sha1| walk.first_by_sha1.get(&sha1) == Some(&member));
            if unchanged {
                self.image_walk = Some(walk);
            }
            return;
        }
        walk.visited.insert(member.clone());
        if is_image {
            if self
                .part_sha1(&member)
                .is_some_and(|sha1| walk.first_by_sha1.contains_key(&sha1))
            {
                return;
            }
            walk.listed.insert(member.clone());
            self.list_image(&mut walk, member);
        }
        self.image_walk = Some(walk);
    }

    /// Detach every `Override` for `member` from `[Content_Types].xml`.
    pub fn drop_content_type_override(&mut self, member: &str) -> Result<()> {
        let part_name = casefold(&format!("/{}", member.trim_start_matches('/')));
        let tree = self.tree_mut(CONTENT_TYPES)?;
        let root = tree.root();
        let overrides: Vec<_> = tree
            .child_elements(root)
            .filter(|node| tree.is(*node, CT_NS, "Override"))
            .filter(|node| {
                tree.attr(*node, None, "PartName")
                    .is_some_and(|p| casefold(p) == part_name)
            })
            .collect();
        for node in overrides {
            tree.detach(node)?;
        }
        Ok(())
    }

    fn declare_content_type(&mut self, name: &str, content_type: &str) -> Result<()> {
        let ext = extension(&format!("/{name}")).to_lowercase();
        let tree = self.tree_mut(CONTENT_TYPES)?;
        let root = tree.root();
        let existing_default: Option<String> = tree
            .child_elements(root)
            .filter(|node| tree.is(*node, CT_NS, "Default"))
            .find(|node| {
                tree.attr(*node, None, "Extension")
                    .is_some_and(|e| e.to_lowercase() == ext)
            })
            .and_then(|node| tree.attr(node, None, "ContentType").map(str::to_string));
        if existing_default.as_deref() == Some(content_type) {
            return Ok(());
        }
        let as_default = existing_default.is_none()
            && DEFAULT_CONTENT_TYPES.contains(&(ext.as_str(), content_type));
        let element = if as_default {
            let element = tree.create_element(root, CT_NS, "Default")?;
            tree.set_attr(element, None, "Extension", &ext)?;
            element
        } else {
            let element = tree.create_element(root, CT_NS, "Override")?;
            tree.set_attr(element, None, "PartName", &format!("/{name}"))?;
            element
        };
        tree.set_attr(element, None, "ContentType", content_type)?;
        let end = tree.children(root).len();
        tree.insert(root, end, element)
    }

    /// Upstream `relate_to`: reuse a matching relationship or add one with
    /// the lowest unused `rIdN`. Returns the rId. An empty type or target is
    /// refused (`relationship_missing_field`).
    pub fn relate_to(
        &mut self,
        source: &str,
        rel_type: &str,
        target: RelTarget<'_>,
    ) -> Result<String> {
        let (RelTarget::Part(target_name) | RelTarget::External(target_name)) = target;
        if rel_type.is_empty() || target_name.is_empty() {
            return Err(Error::invalid_argument(
                "relationship_missing_field",
                "a relationship needs a type and a target",
            ));
        }
        let source_name = source_part_name(source);
        let base = base_uri(&source_name).to_string();
        let rels_member = rels_member_for(&source_name);
        let member = match self.resolve(&rels_member) {
            Some(member) => member,
            None => {
                let tree = xml::parse_str(&format!("<Relationships xmlns=\"{RELS_NS}\"/>"))
                    .map_err(|err| Error::internal("rels_template", err.to_string()))?;
                self.add_xml_part(&rels_member, RELS_CONTENT_TYPE, tree)?;
                rels_member
            }
        };
        if !self.rel_indexes.contains_key(&member) {
            let index = RelIndex::new(self.relationships(source)?, &base);
            self.rel_indexes.insert(member.clone(), index);
        }
        let key = rel_key(rel_type, target);
        let index = self
            .rel_indexes
            .get_mut(&member)
            .ok_or_else(|| Error::internal("txn_rel_index", "relationship index vanished"))?;
        if let Some(r_id) = index.first.get(&key) {
            return Ok(r_id.clone());
        }
        let r_id = index.claim(key);
        let (target_ref, external) = match target {
            RelTarget::External(url) => (url.to_string(), true),
            RelTarget::Part(member) => (relative_ref(&format!("/{member}"), &base), false),
        };
        let tree = self.staged_tree_mut(&member)?;
        let root = tree.root();
        let rel = tree.create_element(root, RELS_NS, "Relationship")?;
        tree.set_attr(rel, None, "Id", &r_id)?;
        tree.set_attr(rel, None, "Type", rel_type)?;
        tree.set_attr(rel, None, "Target", &target_ref)?;
        if external {
            tree.set_attr(rel, None, "TargetMode", "External")?;
        }
        let end = tree.children(root).len();
        tree.insert(root, end, rel)?;
        if let RelTarget::Part(target) = target {
            self.extend_image_walk(source, rel_type, target);
        }
        Ok(r_id)
    }

    /// Validate every staged tree and hand back the change set.
    pub fn finish(self) -> Result<Staged> {
        let mut measures = BTreeMap::new();
        let within = Limits {
            max_xml_units: u64::MAX,
            ..self.doc.package().limits().clone()
        };
        for (part, tree) in &self.trees {
            let bytes = xml::serialize(tree);
            let reparse = |limits: &Limits| {
                xml::parse_counted(&bytes, limits, 0).map_err(|err| match err {
                    xml::XmlError::Limit(err) => err,
                    err => Error::internal(
                        "staged_reparse",
                        format!("staged {part} does not reparse: {err}"),
                    ),
                })
            };
            let (reparsed, units, refusal) = match reparse(&within) {
                Ok((reparsed, units)) => (reparsed, units, None),
                Err(err) if err.kind() == crate::ErrorKind::ResourceLimit => {
                    let (reparsed, units) = reparse(&Limits::trusted())?;
                    (reparsed, units, Some(err.context(xml::part_context(part))))
                }
                Err(err) => return Err(err),
            };
            if !xml::trees_equivalent(tree, &reparsed) {
                return Err(Error::internal(
                    "staged_roundtrip",
                    format!("staged {part} does not round-trip"),
                ));
            }
            measures.insert(
                part.clone(),
                Measure {
                    bytes: bytes.len() as u64,
                    units,
                    refusal,
                },
            );
        }
        Ok(Staged {
            trees: self.trees,
            new_parts: self.new_parts,
            binaries: self.binaries,
            removed: self.removed,
            measures,
        })
    }
}

impl Document {
    pub(crate) fn commit(&mut self, staged: Staged) -> Result<()> {
        let Staged {
            mut trees,
            new_parts,
            mut binaries,
            removed,
            measures: _,
        } = staged;
        let regraph =
            !removed.is_empty() || !new_parts.is_empty() || trees.keys().any(|name| is_rels(name));
        if let Some((name, _)) = new_parts
            .iter()
            .find(|(name, _)| !binaries.contains_key(name) && !trees.contains_key(name))
        {
            return Err(Error::internal(
                "txn_new_part",
                format!("new part {name} lost its tree"),
            ));
        }
        let replaced: Vec<&str> = trees
            .keys()
            .filter(|name| !new_parts.iter().any(|(new, _)| new == *name))
            .map(String::as_str)
            .collect();
        let content_types = self.package().preflight_commit(
            new_parts.iter().map(|(name, _)| name.as_str()),
            replaced,
            &removed,
            trees.get(CONTENT_TYPES),
            trees
                .iter()
                .filter(|(name, _)| is_rels(name))
                .map(|(name, tree)| (name.as_str(), tree)),
        )?;
        for name in &removed {
            self.package_mut().remove_part(name);
        }
        for (name, content_type) in &new_parts {
            if let Some(bytes) = binaries.remove(name) {
                self.package_mut()
                    .add_binary_part(name, content_type, bytes)?;
                continue;
            }
            if let Some(tree) = trees.remove(name) {
                self.package_mut().add_xml_part(name, content_type, tree)?;
            }
        }
        for (name, tree) in trees {
            self.package_mut().commit_tree(&name, tree)?;
        }
        if let Some(content_types) = content_types {
            self.package_mut().set_content_types(content_types);
        }
        if regraph {
            self.package_mut().refresh_reachability()?;
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn commit_for_tests(&mut self, staged: Staged) -> Result<()> {
        self.commit(staged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_commit_leaves_package_unchanged() {
        let mut doc = Document::new();
        let (before, _) = doc.patch_bytes().unwrap();
        let mut txn = Txn::new(&doc);
        let main = txn.resolve("word/document.xml").unwrap();
        let tree = txn.tree_mut(&main).unwrap();
        let root = tree.root();
        tree.set_local_name(root, "documentRenamed").unwrap();
        let types = txn.tree_mut(CONTENT_TYPES).unwrap();
        let root = types.root();
        types.set_local_name(root, "NotTypes").unwrap();
        let staged = txn.finish().unwrap();
        assert!(doc.commit(staged).is_err());
        assert!(!doc.package().is_modified());
        assert_eq!(doc.patch_bytes().unwrap().0, before);
    }

    #[test]
    fn relate_to_reuses_matches_and_fills_ids_freed_by_an_edit() {
        let doc = Document::new();
        let mut txn = Txn::new(&doc);
        let main = txn.resolve("word/document.xml").unwrap();
        let link = |n: u32| format!("https://example.com/{n}");
        let first = txn
            .relate_to(&main, "t", RelTarget::External(&link(1)))
            .unwrap();
        let second = txn
            .relate_to(&main, "t", RelTarget::External(&link(2)))
            .unwrap();
        assert_ne!(first, second);
        assert_eq!(
            txn.relate_to(&main, "t", RelTarget::External(&link(1)))
                .unwrap(),
            first
        );
        let rels = txn.resolve("word/_rels/document.xml.rels").unwrap();
        let tree = txn.tree_mut(&rels).unwrap();
        let node = tree
            .child_elements(tree.root())
            .find(|node| tree.attr(*node, None, "Id") == Some(first.as_str()))
            .unwrap();
        tree.detach(node).unwrap();
        assert_eq!(
            txn.relate_to(&main, "t", RelTarget::External(&link(3)))
                .unwrap(),
            first
        );
        assert_eq!(
            txn.relate_to(&main, "t", RelTarget::External(&link(2)))
                .unwrap(),
            second
        );
    }

    #[test]
    fn partname_idx_follows_packuri() {
        assert_eq!(partname_idx("word/media/image3.png"), Some(3));
        assert_eq!(partname_idx("word/media/image.png"), None);
        assert_eq!(partname_idx("word/media/image01.png"), None);
        assert_eq!(partname_idx("word/media/img2x.png"), Some(2));
        assert_eq!(partname_idx("word/media/2image.png"), None);
    }

    #[test]
    fn relate_to_after_removing_the_relationships_part_starts_again() {
        let doc = Document::new();
        let mut txn = Txn::new(&doc);
        let main = txn.resolve("word/document.xml").unwrap();
        let target = RelTarget::External("https://example.com/a");
        txn.relate_to(&main, "t", target).unwrap();
        txn.remove_part("word/_rels/document.xml.rels").unwrap();
        assert_eq!(txn.relate_to(&main, "t", target).unwrap(), "rId1");
        assert_eq!(txn.relationships(&main).unwrap().len(), 1);
    }

    #[test]
    fn relate_to_refuses_an_empty_target() {
        let doc = Document::new();
        let mut txn = Txn::new(&doc);
        let main = txn.resolve("word/document.xml").unwrap();
        let before = txn.relationships(&main).unwrap().len();
        for (rel_type, target) in [
            ("t", RelTarget::External("")),
            ("t", RelTarget::Part("")),
            ("", RelTarget::Part("word/styles.xml")),
        ] {
            let err = txn.relate_to(&main, rel_type, target).unwrap_err();
            assert_eq!(err.reason(), "relationship_missing_field");
        }
        assert_eq!(txn.relationships(&main).unwrap().len(), before);
    }

    const PNG: &str = "89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63105030000000a4006134667d720000000049454e44ae426082";
    const MAIN: &str = "word/document.xml";
    const HEADER: &str = "word/header1.xml";
    const EXTRA: &str = "word/extra.xml";

    fn blob(variant: u64) -> Vec<u8> {
        let mut bytes: Vec<u8> = (0..PNG.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&PNG[i..i + 2], 16).unwrap())
            .collect();
        bytes.push(variant as u8);
        bytes
    }

    fn add_picture(txn: &mut Txn<'_>, source: &str, variant: u64) -> Result<()> {
        let image = crate::image::Image::from_blob(&blob(variant))?;
        let (part, _) = crate::authoring::get_or_add_image_part(txn, &image, None)?;
        txn.relate_to(source, rt::IMAGE, RelTarget::Part(&part))?;
        Ok(())
    }

    fn story(name: &str) -> XmlTree {
        xml::parse_str(&format!(
            "<w:{name} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>"
        ))
        .unwrap()
    }

    fn committed_pictures() -> Document {
        let mut doc = Document::new();
        let mut txn = Txn::new(&doc);
        add_picture(&mut txn, MAIN, 0).unwrap();
        add_picture(&mut txn, MAIN, 1).unwrap();
        txn.add_xml_part(HEADER, "application/xml", story("hdr"))
            .unwrap();
        txn.relate_to(MAIN, rt::HEADER, RelTarget::Part(HEADER))
            .unwrap();
        add_picture(&mut txn, HEADER, 2).unwrap();
        txn.add_xml_part(EXTRA, "application/xml", story("ftr"))
            .unwrap();
        let staged = txn.finish().unwrap();
        doc.commit(staged).unwrap();
        doc
    }

    fn pick<'a>(rng: &mut u64, items: &[&'a str]) -> &'a str {
        items[(next(rng) % items.len() as u64) as usize]
    }

    fn next(rng: &mut u64) -> u64 {
        *rng ^= *rng << 13;
        *rng ^= *rng >> 7;
        *rng ^= *rng << 17;
        *rng
    }

    fn random_edit(txn: &mut Txn<'_>, rng: &mut u64) {
        const SOURCES: &[&str] = &["/", MAIN, HEADER, EXTRA];
        const TARGETS: &[&str] = &[
            "word/media/image1.png",
            "word/media/image2.png",
            "word/media/image3.png",
            "word/media/image4.png",
            "word/media/copy.png",
            "word/media/late.png",
            HEADER,
            EXTRA,
        ];
        const RELS: &[&str] = &[
            "word/_rels/document.xml.rels",
            "word/_rels/header1.xml.rels",
            "word/_rels/extra.xml.rels",
            "word/media/_rels/image1.png.rels",
        ];
        let variant = next(rng) % 6;
        let _ = match next(rng) % 9 {
            0 | 1 => add_picture(txn, pick(rng, SOURCES), variant),
            8 => {
                let copy = pick(rng, &["word/media/a.png", "word/media/b.png"]);
                let source = pick(rng, SOURCES);
                txn.add_binary_part(copy, "image/png", blob(variant))
                    .and_then(|()| txn.relate_to(source, rt::IMAGE, RelTarget::Part(copy)))
                    .map(drop)
            }
            2 => {
                let rel_type = if next(rng).is_multiple_of(2) {
                    rt::IMAGE
                } else {
                    "t"
                };
                let target = pick(rng, TARGETS);
                txn.relate_to(pick(rng, SOURCES), rel_type, RelTarget::Part(target))
                    .map(drop)
            }
            3 => txn.add_binary_part(pick(rng, TARGETS), "image/png", blob(variant)),
            4 => txn.remove_part(pick(rng, &TARGETS[..4])),
            5 => {
                let name = pick(rng, RELS);
                let target = pick(rng, &TARGETS[..4]).trim_start_matches("word/");
                let tree = xml::parse_str(&format!(
                    "<Relationships xmlns=\"{RELS_NS}\"><Relationship Id=\"rId1\" Type=\"{}\" Target=\"/word/{target}\"/></Relationships>",
                    rt::IMAGE
                ))
                .unwrap();
                txn.add_xml_part(name, RELS_CONTENT_TYPE, tree)
            }
            6 => match txn.resolve(pick(rng, RELS)) {
                Some(rels) => txn.tree_mut(&rels).and_then(|tree| {
                    let root = tree.root();
                    match tree.child_elements(root).last() {
                        Some(last) => tree.detach(last),
                        None => Ok(()),
                    }
                }),
                None => Ok(()),
            },
            _ => txn.next_image_number().map(drop),
        };
    }

    #[test]
    fn a_kept_image_walk_matches_a_fresh_walk_after_any_edit() {
        let doc = committed_pictures();
        let mut kept = 0;
        for seed in 1..=60u64 {
            let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut txn = Txn::new(&doc);
            for step in 0..80 {
                random_edit(&mut txn, &mut rng);
                let Some(cached) = txn.image_walk.clone() else {
                    continue;
                };
                kept += 1;
                let fresh = txn.walk_images().unwrap();
                let lowest = |walk: &ImageWalk| (1..).find(|n| !walk.numbers.contains(n));
                let context = format!("seed {seed}, step {step}");
                assert_eq!(cached.visited, fresh.visited, "{context}");
                assert_eq!(cached.listed, fresh.listed, "{context}");
                assert_eq!(cached.first_by_sha1, fresh.first_by_sha1, "{context}");
                assert_eq!(cached.numbers, fresh.numbers, "{context}");
                assert_eq!(cached.dangling, fresh.dangling, "{context}");
                assert_eq!(lowest(&cached), lowest(&fresh), "{context}");
            }
        }
        assert!(kept > 1_000, "the cache was kept only {kept} times");
    }
}
