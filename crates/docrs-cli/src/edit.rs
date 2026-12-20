use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use docrs::markdown::{InputFormat, MarkdownOptions, MarkdownReport, Placement};
use docrs::oxml;
use docrs::protection::{OperationClass, refuse_if_protected};
use docrs::styles::StyleType;
use docrs::tableops;
use docrs::txn::Txn;
use docrs::wml::{W, w_attr, w_child, w_children};
use docrs::xml::{NodeId, XmlTree};
use docrs::{Document, Error, RefusalKind, Result, View};
use serde_json::{Value, json};

use crate::contents;

const MARKER: &str = "\u{E000}docrs insertion point\u{E000}";
const SHOWN_MATCHES: usize = 5;

pub struct Source {
    pub text: String,
    pub format: InputFormat,
    pub images: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Paragraph,
    Table,
    Contents,
    Control,
}

pub struct Item {
    pub node: NodeId,
    pub kind: Kind,
    pub style: Option<String>,
    pub text: String,
    pub holds: Option<&'static str>,
}

impl Item {
    pub fn level(&self) -> Option<u32> {
        self.style
            .as_deref()
            .filter(|_| self.kind == Kind::Paragraph)
            .and_then(heading_level)
    }

    fn empty(&self) -> bool {
        self.kind == Kind::Paragraph && self.text.trim().is_empty() && self.holds.is_none()
    }
}

#[derive(Clone, Copy)]
pub enum Place<'a> {
    End,
    Before(&'a str),
    After(&'a str),
}

pub fn heading_level(style: &str) -> Option<u32> {
    let style = style.to_ascii_lowercase();
    let level = style.strip_prefix("heading")?.trim().parse().ok()?;
    (1..=9).contains(&level).then_some(level)
}

pub fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn main_part(document: &Document) -> String {
    document.package().main_part_name().to_string()
}

fn body(tree: &XmlTree) -> Result<NodeId> {
    w_child(tree, tree.root(), "body")
        .ok_or_else(|| Error::malformed("no_body", "the Word file has no body"))
}

pub fn items(document: &Document) -> Result<Vec<Item>> {
    let tree = document.package().xml(&main_part(document))?;
    let styles = document.styles()?;
    let mut items = Vec::new();
    for node in tree.child_elements(body(tree)?) {
        let kind = if tree.is(node, W, "p") {
            Kind::Paragraph
        } else if tree.is(node, W, "tbl") {
            Kind::Table
        } else if tree.is(node, W, "sdt") {
            if is_contents(tree, node) {
                Kind::Contents
            } else {
                Kind::Control
            }
        } else {
            continue;
        };
        let style = (kind == Kind::Paragraph).then(|| {
            let id = w_child(tree, node, "pPr")
                .and_then(|properties| w_child(tree, properties, "pStyle"))
                .and_then(|style| w_attr(tree, style, "val"));
            styles
                .get_by_id(id, StyleType::Paragraph)
                .and_then(|style| style.name.clone())
        });
        let mut text = String::new();
        gather(tree, node, &mut text);
        let holds = text.trim().is_empty().then(|| held(tree, node)).flatten();
        items.push(Item {
            node,
            kind,
            style: style.flatten(),
            text,
            holds,
        });
    }
    Ok(items)
}

fn is_contents(tree: &XmlTree, sdt: NodeId) -> bool {
    w_child(tree, sdt, "sdtPr")
        .and_then(|properties| w_child(tree, properties, "docPartObj"))
        .and_then(|part| w_child(tree, part, "docPartGallery"))
        .and_then(|gallery| w_attr(tree, gallery, "val"))
        == Some("Table of Contents")
}

fn held(tree: &XmlTree, node: NodeId) -> Option<&'static str> {
    tree.descendants(node)
        .find_map(|inner| match tree.local_name(inner)? {
            "drawing" | "pict" | "object" => Some("picture"),
            "br" if w_attr(tree, inner, "type") == Some("page") => Some("page break"),
            "sectPr" => Some("section break"),
            _ => None,
        })
}

fn gather(tree: &XmlTree, node: NodeId, out: &mut String) {
    match tree.local_name(node).unwrap_or("") {
        "del" | "moveFrom" | "instrText" | "Fallback" | "pPr" | "rPr" | "sdtPr" | "tblPr"
        | "tcPr" | "trPr" | "tblGrid" | "sectPr" => {}
        "t" => out.push_str(&tree.text_content(node)),
        "tab" => out.push('\t'),
        "br" | "cr" => out.push('\n'),
        "noBreakHyphen" => out.push('-'),
        "tr" => {
            start_line(out);
            for (index, cell) in w_children(tree, node, "tc").enumerate() {
                if index > 0 {
                    out.push_str(" | ");
                }
                let mut text = String::new();
                gather(tree, cell, &mut text);
                out.push_str(&squeeze(&text));
            }
        }
        local => {
            if local == "p" {
                start_line(out);
            }
            for child in tree.child_elements(node) {
                gather(tree, child, out);
            }
        }
    }
}

fn start_line(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

fn short(text: &str) -> String {
    let line = text
        .lines()
        .map(squeeze)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
    match line.char_indices().nth(70) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

struct Outline {
    items: Vec<Item>,
    numbers: Vec<(usize, usize)>,
}

impl Outline {
    fn read(document: &Document) -> Result<Outline> {
        let items = items(document)?;
        let main = main_part(document);
        let tree = document.package().xml(&main)?;
        let known: HashMap<NodeId, usize> = items
            .iter()
            .enumerate()
            .map(|(index, item)| (item.node, index))
            .collect();
        let mut numbers = Vec::new();
        for block in document.blocks(View::Current)? {
            if block.part() == main
                && let Some(home) = home_of(tree, &known, block.node())
            {
                numbers.push((block.index, home));
            }
        }
        Ok(Outline { items, numbers })
    }

    fn number(&self, home: usize) -> Option<usize> {
        self.numbers
            .iter()
            .find(|(_, at)| *at == home)
            .map(|(number, _)| *number)
    }

    fn locate(&self, target: &str) -> Result<usize> {
        let number = target
            .strip_prefix('#')
            .and_then(|n| n.parse::<usize>().ok());
        if let Some(number) = number {
            let found = self.numbers.iter().find(|(index, _)| *index == number);
            return found.map(|(_, home)| *home).ok_or_else(|| {
                Error::not_found(
                    "target_not_found",
                    format!("the body has no block #{number}; docrs outline lists them"),
                )
            });
        }
        let wanted = wanted(target)?;
        let matches: Vec<usize> = (0..self.items.len())
            .filter(|&index| {
                let item = &self.items[index];
                item.kind != Kind::Contents && squeeze(&item.text).contains(&wanted)
            })
            .collect();
        let exact: Vec<usize> = matches
            .iter()
            .copied()
            .filter(|&index| squeeze(&self.items[index].text) == wanted)
            .collect();
        match (matches.as_slice(), exact.as_slice()) {
            ([], _) => Err(not_found(&wanted)),
            ([one], _) | (_, [one]) => Ok(*one),
            _ => Err(ambiguous(
                &wanted,
                matches
                    .iter()
                    .map(|&home| (self.number(home), self.items[home].text.as_str())),
                "give more of the text, or the number",
            )),
        }
    }

    fn range(&self, from: &str, to: Option<&str>) -> Result<(usize, usize)> {
        let first = self.locate(from)?;
        let last = match to {
            Some(to) => self.locate(to)?,
            None => first,
        };
        if last < first {
            return Err(Error::invalid_argument(
                "range_backwards",
                "--to comes before --from in the document",
            ));
        }
        Ok((first, last))
    }

    fn nodes(&self, first: usize, last: usize) -> Vec<NodeId> {
        self.items[first..=last]
            .iter()
            .map(|item| item.node)
            .collect()
    }
}

fn wanted(target: &str) -> Result<String> {
    let wanted = squeeze(target);
    if wanted.is_empty() {
        return Err(Error::invalid_argument(
            "empty_target",
            "give some text of the block, or its number in docrs outline as #12",
        ));
    }
    Ok(wanted)
}

fn not_found(wanted: &str) -> Error {
    Error::not_found(
        "target_not_found",
        format!("no block of the body holds {wanted:?}; docrs outline shows the current text"),
    )
}

fn ambiguous<'a>(
    wanted: &str,
    matches: impl ExactSizeIterator<Item = (Option<usize>, &'a str)>,
    advice: &str,
) -> Error {
    let more = if matches.len() > SHOWN_MATCHES {
        ", …"
    } else {
        ""
    };
    let shown: Vec<String> = matches
        .take(SHOWN_MATCHES)
        .map(|(number, text)| match number {
            Some(number) => format!("#{number} {:?}", short(text)),
            None => format!("{:?}", short(text)),
        })
        .collect();
    Error::refusal(
        RefusalKind::AmbiguousTarget,
        "ambiguous_target",
        format!(
            "{wanted:?} is in more than one place ({}{more}); {advice}",
            shown.join(", ")
        ),
    )
}

pub struct Edited {
    pub count: usize,
    pub unit: &'static str,
    pub warnings: Vec<Value>,
}

pub fn edit(
    document: &mut Document,
    change: impl FnOnce(&mut Document) -> Result<Edited>,
) -> Result<Edited> {
    let before = shape(document)?;
    let mut edited = change(document)?;
    mend(document, &before)?;
    edited.warnings.extend(contents::refresh(document)?);
    edited.warnings.extend(lost_links(document, &before)?);
    Ok(edited)
}

pub fn insert(document: &mut Document, source: &Source, place: Place) -> Result<Edited> {
    if source.text.trim().is_empty() {
        return Err(Error::invalid_argument(
            "empty_source",
            "there is no content to insert",
        ));
    }
    let outline = Outline::read(document)?;
    let old = &outline.items;
    let (before, instead) = match place {
        Place::Before(target) => (Some(old[outline.locate(target)?].node), None),
        Place::After(target) => (
            old.get(outline.locate(target)? + 1).map(|item| item.node),
            None,
        ),
        Place::End => {
            let mut written = old.iter().filter(|item| item.kind != Kind::Contents);
            match (written.next(), written.next()) {
                (Some(only), None) if only.empty() => (Some(only.node), Some(only.node)),
                _ => (None, None),
            }
        }
    };
    let options = MarkdownOptions {
        toc: Some(false),
        ..MarkdownOptions::default()
    };
    let report = insert_piece(document, source, before, MARKER, options)?;
    if let Some(empty) = instead {
        remove(document, &[empty])?;
    }
    let old: HashSet<NodeId> = old.iter().map(|item| item.node).collect();
    Ok(Edited {
        count: items(document)?
            .iter()
            .filter(|item| !old.contains(&item.node))
            .count(),
        unit: "block",
        warnings: report
            .warnings
            .iter()
            .map(|warning| {
                json!({"code": warning.code, "message": warning.message, "line": warning.line})
            })
            .collect(),
    })
}

pub fn delete(document: &mut Document, from: &str, to: Option<&str>) -> Result<Edited> {
    let outline = Outline::read(document)?;
    let (first, last) = outline.range(from, to)?;
    remove(document, &outline.nodes(first, last))?;
    Ok(Edited {
        count: last + 1 - first,
        unit: "block",
        warnings: Vec::new(),
    })
}

pub fn move_blocks(
    document: &mut Document,
    from: &str,
    to: Option<&str>,
    place: Place,
) -> Result<Edited> {
    let outline = Outline::read(document)?;
    let (first, last) = outline.range(from, to)?;
    let before = match place {
        Place::Before(target) => outline.locate(target)?,
        Place::After(target) => outline.locate(target)? + 1,
        Place::End => outline.items.len(),
    };
    if (first + 1..=last).contains(&before) {
        return Err(Error::invalid_argument(
            "moved_into_itself",
            "the new place is inside the blocks to move",
        ));
    }
    if before == first || before == last + 1 {
        return Err(Error::invalid_argument(
            "nothing_to_move",
            "the blocks are already there",
        ));
    }
    refuse_if_protected(document, "move content", OperationClass::BodyContent)?;
    let moved = outline.nodes(first, last);
    let before = outline.items.get(before).map(|item| item.node);
    let part = main_part(document);
    let mut txn = Txn::new(document);
    let tree = txn.tree_mut(&part)?;
    let body = body(tree)?;
    refuse_cut(tree, &moved)?;
    for node in &moved {
        tree.detach(*node)?;
    }
    let start = before
        .or_else(|| w_child(tree, body, "sectPr"))
        .and_then(|node| tree.index_in_parent(node))
        .unwrap_or(tree.children(body).len());
    for (offset, node) in moved.into_iter().enumerate() {
        tree.insert(body, start + offset, node)?;
    }
    let staged = txn.finish()?;
    document.commit(staged)?;
    Ok(Edited {
        count: last + 1 - first,
        unit: "block",
        warnings: Vec::new(),
    })
}

pub fn insert_piece(
    document: &mut Document,
    source: &Source,
    before: Option<NodeId>,
    marker: &str,
    options: MarkdownOptions,
) -> Result<MarkdownReport> {
    let options = MarkdownOptions {
        placement: place_marker(document, before, marker)?,
        resource_dir: Some(source.images.clone()),
        figure_captions: source.format == InputFormat::Markdown,
        title_block: false,
        set_properties: false,
        ..options
    };
    docrs::markdown::insert_piece(document, &source.text, source.format, &options)
}

fn place_marker(
    document: &mut Document,
    before: Option<NodeId>,
    marker: &str,
) -> Result<Placement> {
    refuse_if_protected(document, "add content", OperationClass::BodyContent)?;
    let part = main_part(document);
    let mut txn = Txn::new(document);
    let tree = txn.tree_mut(&part)?;
    let body = body(tree)?;
    let before = before.or_else(|| w_child(tree, body, "sectPr"));
    let index = before
        .and_then(|node| tree.index_in_parent(node))
        .unwrap_or(tree.children(body).len());
    let paragraph = oxml::w_el(tree, body, "p")?;
    tree.insert(body, index, paragraph)?;
    let run = oxml::w_el(tree, paragraph, "r")?;
    oxml::append(tree, paragraph, run)?;
    oxml::add_t(tree, run, marker)?;
    let staged = txn.finish()?;
    document.commit(staged)?;
    Ok(Placement::Placeholder(marker.to_string()))
}

fn remove(document: &mut Document, nodes: &[NodeId]) -> Result<()> {
    refuse_if_protected(document, "delete content", OperationClass::BodyContent)?;
    let part = main_part(document);
    let mut txn = Txn::new(document);
    let tree = txn.tree_mut(&part)?;
    let body = body(tree)?;
    refuse_cut(tree, nodes)?;
    for node in nodes {
        tree.detach(*node)?;
    }
    let left = tree
        .child_elements(body)
        .any(|node| !tree.is(node, W, "sectPr"));
    if !left {
        let paragraph = oxml::w_el(tree, body, "p")?;
        tree.insert(body, 0, paragraph)?;
    }
    let staged = txn.finish()?;
    document.commit(staged)?;
    Ok(())
}

fn refuse_cut(tree: &XmlTree, nodes: &[NodeId]) -> Result<()> {
    let mut depth = 0;
    let mut halves: HashMap<(&str, &str), i32> = HashMap::new();
    for node in nodes.iter().flat_map(|node| tree.descendants(*node)) {
        let Some(local) = tree.local_name(node) else {
            continue;
        };
        if local == "sectPr" {
            return Err(Error::refusal(
                RefusalKind::BoundaryViolation,
                "ends_section",
                "the content holds a section break, which sets the margins, headers and footers of the pages before it; leave its last block in place",
            ));
        }
        if local == "fldChar" {
            match w_attr(tree, node, "fldCharType") {
                Some("begin") => depth += 1,
                Some("end") => depth -= 1,
                _ => {}
            }
            if depth < 0 {
                break;
            }
        }
        let half = local
            .strip_suffix("Start")
            .map(|what| (what, 1))
            .or_else(|| local.strip_suffix("End").map(|what| (what, -1)));
        if let (Some((what, step)), Some(id)) = (half, w_attr(tree, node, "id")) {
            *halves.entry((what, id)).or_default() += step;
        }
    }
    if depth != 0 || halves.values().any(|&sum| sum != 0) {
        return Err(Error::refusal(
            RefusalKind::BoundaryViolation,
            "spans_more_blocks",
            "a field, bookmark, comment or move starts or ends outside these blocks; include the blocks around them, or change the text with docrs replace",
        ));
    }
    Ok(())
}

fn home_of(tree: &XmlTree, known: &HashMap<NodeId, usize>, node: NodeId) -> Option<usize> {
    std::iter::successors(Some(node), |&node| tree.parent(node))
        .find_map(|node| known.get(&node).copied())
}

pub fn add_row(
    document: &mut Document,
    table: Option<&str>,
    after: &str,
    values: &[String],
) -> Result<Edited> {
    let outline = Outline::read(document)?;
    let only = table.map(|table| outline.locate(table)).transpose()?;
    if only.is_some_and(|home| outline.items[home].kind != Kind::Table) {
        return Err(Error::unsupported(
            "not_a_table",
            "the block --table names is not a table",
        ));
    }
    let wanted = wanted(after)?;
    let main = main_part(document);
    let tree = document.package().xml(&main)?;
    let mut matches = Vec::new();
    for (home, item) in outline.items.iter().enumerate() {
        if item.kind != Kind::Table || only.is_some_and(|only| only != home) {
            continue;
        }
        let rows: Vec<String> = w_children(tree, item.node, "tr")
            .map(|row| {
                let mut text = String::new();
                gather(tree, row, &mut text);
                text
            })
            .collect();
        let like = |row: usize| if row == 0 && rows.len() > 1 { 1 } else { row };
        for (index, text) in rows.iter().enumerate() {
            if text.contains(&wanted) {
                matches.push((home, index, like(index), text.clone()));
            }
        }
    }
    let exact: Vec<&(usize, usize, usize, String)> = matches
        .iter()
        .filter(|(_, _, _, text)| *text == wanted || text.split(" | ").any(|cell| cell == wanted))
        .collect();
    let (home, index, like, _) = match (matches.as_slice(), exact.as_slice()) {
        ([], _) => {
            return Err(Error::not_found(
                "row_not_found",
                format!("no table row holds {wanted:?}; docrs outline shows the current text"),
            ));
        }
        ([one], _) => one,
        (_, [one]) => *one,
        _ => {
            return Err(ambiguous(
                &wanted,
                matches
                    .iter()
                    .map(|(home, _, _, text)| (outline.number(*home), text.as_str())),
                "give more of the row, as \"Pen | 1\", or the table's number with --table",
            ));
        }
    };
    let node = outline.items[*home].node;
    let block = document
        .blocks(View::Current)?
        .into_iter()
        .find(|block| block.part() == main && block.node() == node)
        .ok_or_else(|| Error::unsupported("not_a_table", "the table cannot be edited"))?;
    let table = tableops::table_of(document, &block)?;
    document.insert_row_after(&table, *index, values, Some(*like))?;
    Ok(Edited {
        count: 1,
        unit: "row",
        warnings: Vec::new(),
    })
}

struct Shape {
    touching: HashSet<(NodeId, NodeId)>,
    opening: Option<Option<NodeId>>,
    broken: BTreeSet<String>,
}

fn shape(document: &Document) -> Result<Shape> {
    let items = items(document)?;
    let tree = document.package().xml(&main_part(document))?;
    let opening = items
        .iter()
        .position(|item| item.kind == Kind::Contents)
        .and_then(|contents| match items.get(contents + 1) {
            None => Some(None),
            Some(next) => breaks_before(tree, next.node).then_some(Some(next.node)),
        });
    Ok(Shape {
        touching: touching(&items).collect(),
        opening,
        broken: broken_links(document)?,
    })
}

fn touching(items: &[Item]) -> impl Iterator<Item = (NodeId, NodeId)> + '_ {
    items.windows(2).filter_map(|pair| {
        let table = |item: &Item| item.kind == Kind::Table;
        (table(&pair[0]) && table(&pair[1])).then_some((pair[0].node, pair[1].node))
    })
}

fn breaks_before(tree: &XmlTree, paragraph: NodeId) -> bool {
    w_child(tree, paragraph, "pPr")
        .and_then(|properties| w_child(tree, properties, "pageBreakBefore"))
        .is_some()
}

fn mend(document: &mut Document, before: &Shape) -> Result<()> {
    let items = items(document)?;
    let part = main_part(document);
    let apart: Vec<NodeId> = touching(&items)
        .filter(|pair| !before.touching.contains(pair))
        .map(|(_, below)| below)
        .collect();
    let opening = before.opening.and_then(|old| {
        let contents = items.iter().position(|item| item.kind == Kind::Contents)?;
        let next = items.get(contents + 1)?;
        (next.kind == Kind::Paragraph && Some(next.node) != old).then_some((old, next.node))
    });
    if apart.is_empty() && opening.is_none() {
        return Ok(());
    }
    let mut txn = Txn::new(document);
    let tree = txn.tree_mut(&part)?;
    let body = body(tree)?;
    for below in apart {
        let paragraph = oxml::w_el(tree, body, "p")?;
        let index = tree.index_in_parent(below).unwrap_or(0);
        tree.insert(body, index, paragraph)?;
    }
    if let Some((old, new)) = opening {
        let moved = old
            .filter(|old| tree.is_attached(*old))
            .and_then(|old| w_child(tree, old, "pPr"))
            .and_then(|properties| w_child(tree, properties, "pageBreakBefore"));
        if let Some(moved) = moved {
            tree.detach(moved)?;
        }
        if !breaks_before(tree, new) {
            let properties = oxml::get_or_add_ppr(tree, new)?;
            oxml::get_or_add(tree, properties, "pageBreakBefore", oxml::PPR_SEQ)?;
        }
    }
    let staged = txn.finish()?;
    document.commit(staged)?;
    Ok(())
}

fn broken_links(document: &Document) -> Result<BTreeSet<String>> {
    let tree = document.package().xml(&main_part(document))?;
    let mut names = HashSet::new();
    let mut wanted = BTreeSet::new();
    for node in tree.descendants(tree.root()) {
        if tree.is(node, W, "bookmarkStart") {
            names.extend(w_attr(tree, node, "name"));
        } else if tree.is(node, W, "hyperlink") {
            wanted.extend(w_attr(tree, node, "anchor"));
        }
    }
    Ok(wanted
        .into_iter()
        .filter(|name| !names.contains(name) && *name != "_top")
        .map(str::to_string)
        .collect())
}

fn lost_links(document: &Document, before: &Shape) -> Result<Vec<Value>> {
    Ok(broken_links(document)?
        .difference(&before.broken)
        .map(|name| {
            json!({
                "code": "link_lost",
                "message": format!("a link in the document pointed to {name:?}, which is gone"),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(markdown: &str) -> Document {
        docrs::markdown::convert(markdown, None, &MarkdownOptions::default())
            .unwrap()
            .0
    }

    fn add(document: &mut Document, text: &str, place: Place) {
        let source = Source {
            text: text.to_string(),
            format: InputFormat::Markdown,
            images: PathBuf::new(),
        };
        edit(document, |document| insert(document, &source, place)).unwrap();
    }

    fn texts(document: &Document) -> Vec<String> {
        items(document)
            .unwrap()
            .into_iter()
            .map(|item| item.text)
            .collect()
    }

    fn reason(result: Result<Edited>) -> &'static str {
        result.err().map(|error| error.reason()).unwrap_or_default()
    }

    #[test]
    fn content_goes_where_it_is_wanted() {
        let mut document = document("# Title\n\nOne.\n\n| A | B |\n|--|--|\n| 1 | 2 |\n\nLast.\n");
        add(&mut document, "Two.", Place::After("One."));
        add(&mut document, "*Top.*", Place::Before("Title"));
        add(&mut document, "- End.", Place::End);
        add(&mut document, "Over.", Place::Before("A | B"));
        assert_eq!(
            texts(&document),
            [
                "Top.",
                "Title",
                "One.",
                "Two.",
                "Over.",
                "A | B\n1 | 2",
                "Last.",
                "End."
            ]
        );
    }

    #[test]
    fn a_block_is_named_by_its_text_or_its_outline_number() {
        let document =
            document("# Costs\n\nCosts are low.\n\n| A |\n|--|\n| 1 |\n\nSame.\n\nSame.\n");
        let outline = Outline::read(&document).unwrap();
        let at = |target: &str| outline.locate(target).map_err(|error| error.reason());
        assert_eq!(at("Costs"), Ok(0));
        assert_eq!(at("are  low"), Ok(1));
        assert_eq!(at("Same."), Err("ambiguous_target"));
        assert_eq!(at("Absent"), Err("target_not_found"));
        assert_eq!(at(" "), Err("empty_target"));
        assert_eq!(at("#999"), Err("target_not_found"));
        for block in document.blocks(View::Current).unwrap() {
            let home = at(&format!("#{}", block.index)).unwrap();
            assert!(
                squeeze(&outline.items[home].text).contains(&squeeze(&block.text)),
                "{block:?}"
            );
        }
        let message = outline.locate("Same.").unwrap_err().message().to_string();
        let number = message.split('#').nth(2).unwrap();
        let number = number.split(' ').next().unwrap();
        assert_eq!(at(&format!("#{number}")), Ok(4), "{message}");
    }

    #[test]
    fn moved_content_is_kept_as_it_was() {
        let mut document = document("# A\n\nOne **bold**.\n\n# B\n\nTwo.\n\nThree.\n");
        move_blocks(&mut document, "A", Some("One"), Place::After("Two.")).unwrap();
        assert_eq!(texts(&document), ["B", "Two.", "A", "One bold.", "Three."]);
        let xml = docrs::xml::serialize(document.package().xml("word/document.xml").unwrap());
        assert!(String::from_utf8(xml).unwrap().contains("<w:b/>"));
        move_blocks(&mut document, "B", None, Place::End).unwrap();
        move_blocks(&mut document, "Three.", None, Place::Before("Two.")).unwrap();
        assert_eq!(texts(&document), ["Three.", "Two.", "A", "One bold.", "B"]);
        let mut refused = |from: &str, to: &str, place: Place| {
            reason(move_blocks(&mut document, from, Some(to), place))
        };
        assert_eq!(
            refused("Two.", "One", Place::After("A")),
            "moved_into_itself"
        );
        assert_eq!(refused("B", "B", Place::End), "nothing_to_move");
        assert_eq!(refused("A", "A", Place::After("Two.")), "nothing_to_move");
        assert_eq!(refused("B", "A", Place::End), "range_backwards");
    }

    #[test]
    fn tables_brought_together_stay_two() {
        let table = "| A | B |\n|--|--|\n| 1 | 2 |\n";
        let mut document = document(&format!("{table}\nBetween.\n\n{table}"));
        edit(&mut document, |document| delete(document, "Between.", None)).unwrap();
        assert_eq!(texts(&document), ["A | B\n1 | 2", "", "A | B\n1 | 2"]);
    }

    #[test]
    fn deleting_everything_leaves_a_document() {
        let mut document = document("One.\n\nTwo.\n");
        delete(&mut document, "One.", Some("Two.")).unwrap();
        assert_eq!(texts(&document), [""]);
        add(&mut document, "# Anew", Place::End);
        assert_eq!(texts(&document), ["Anew"]);
    }

    #[test]
    fn half_a_field_is_not_deleted() {
        let mut document = document("One.\n\nTwo.\n\nThree.\n");
        let part = main_part(&document);
        let nodes = Outline::read(&document).unwrap().nodes(0, 1);
        let mut txn = Txn::new(&document);
        let tree = txn.tree_mut(&part).unwrap();
        for (node, kind) in nodes.into_iter().zip(["begin", "end"]) {
            let run = oxml::w_el(tree, node, "r").unwrap();
            oxml::append(tree, node, run).unwrap();
            let mark = oxml::w_el(tree, run, "fldChar").unwrap();
            oxml::append(tree, run, mark).unwrap();
            tree.set_attr(mark, Some(W), "fldCharType", kind).unwrap();
        }
        let staged = txn.finish().unwrap();
        document.commit(staged).unwrap();
        assert_eq!(
            reason(delete(&mut document, "Two.", None)),
            "spans_more_blocks"
        );
        delete(&mut document, "One.", Some("Two.")).unwrap();
        assert_eq!(texts(&document), ["Three."]);
    }

    #[test]
    fn a_row_goes_below_the_row_named() {
        let mut document = document(
            "| Item | Cost |\n|--|--|\n| Pen | 1 |\n| Pencil | 2 |\n\nText.\n\n| Item | Cost |\n|--|--|\n| Cup | 1 |\n",
        );
        let row = |item: &str| vec![item.to_string(), "4".to_string()];
        add_row(&mut document, None, "Pen", &row("Ink")).unwrap();
        let refused = add_row(&mut document, None, "Item", &row("Ink"));
        assert_eq!(reason(refused), "ambiguous_target");
        add_row(&mut document, Some("#2"), "Item", &row("Mug")).unwrap();
        add_row(&mut document, None, "Cup | 1", &row("Pot")).unwrap();
        assert_eq!(
            texts(&document),
            [
                "Item | Cost\nPen | 1\nInk | 4\nPencil | 2",
                "Text.",
                "Item | Cost\nMug | 4\nCup | 1\nPot | 4"
            ]
        );
        assert_eq!(
            reason(add_row(&mut document, None, "Text.", &row("Ink"))),
            "row_not_found"
        );
        assert_eq!(
            reason(add_row(&mut document, Some("Text."), "Pen", &row("Ink"))),
            "not_a_table"
        );
    }
}
