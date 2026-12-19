use std::collections::{BTreeSet, HashMap, HashSet};

use docrs::markdown::Placement;
use docrs::oxml;
use docrs::protection::{OperationClass, refuse_if_protected};
use docrs::story::Anchor;
use docrs::styles::StyleType;
use docrs::tableops::{self, UpdateCellOptions};
use docrs::txn::Txn;
use docrs::wml::{W, w_attr, w_child, w_children};
use docrs::xml::{NodeId, XmlTree, serialize_node};
use docrs::{Document, FindOptions, MatchPolicy, ReplaceAllOptions, ReplaceOptions, Span, View};
use serde_json::{Value, json};

use crate::documents::{self, Source};
use crate::failure::{Failure, Outcome};

const MARKER: &str = "\u{E000}docrs-mcp insertion point\u{E000}";
const SHOWN_MATCHES: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Paragraph,
    Table { rows: usize, columns: usize },
    Contents,
    Control,
}

pub struct Item {
    pub node: NodeId,
    pub kind: Kind,
    pub style: Option<String>,
    pub text: String,
    pub holds: Option<&'static str>,
    pub markup: String,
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

#[derive(Clone)]
pub struct Target {
    pub text: Option<String>,
    pub block: Option<usize>,
}

pub enum Place {
    End,
    Before(Target),
    After(Target),
}

pub enum TableChange {
    SetCell {
        row: usize,
        column: usize,
        text: String,
    },
    AddRow {
        after: Option<usize>,
        values: Vec<String>,
    },
    DeleteRow {
        row: usize,
    },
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

fn body(tree: &XmlTree) -> Outcome<NodeId> {
    w_child(tree, tree.root(), "body")
        .ok_or_else(|| Failure::new("no_body", "the Word file has no body"))
}

pub fn items(document: &Document) -> Outcome<Vec<Item>> {
    let tree = document.package().xml(&main_part(document))?;
    let styles = document.styles()?;
    let mut items = Vec::new();
    for node in tree.child_elements(body(tree)?) {
        let kind = if tree.is(node, W, "p") {
            Kind::Paragraph
        } else if tree.is(node, W, "tbl") {
            let rows: Vec<_> = w_children(tree, node, "tr").collect();
            let columns = rows
                .iter()
                .map(|row| w_children(tree, *row, "tc").count())
                .max();
            Kind::Table {
                rows: rows.len(),
                columns: columns.unwrap_or(0),
            }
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
            markup: serialize_node(tree, node),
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

pub fn short(text: &str) -> String {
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

pub fn locate(items: &[Item], target: &Target) -> Outcome<usize> {
    let wanted = target.text.as_deref().map(squeeze).unwrap_or_default();
    if let Some(number) = target.block {
        let Some(item) = number.checked_sub(1).and_then(|index| items.get(index)) else {
            return Err(Failure::new(
                "block_not_found",
                format!(
                    "there is no block {number}; the document has {}",
                    items.len()
                ),
            ));
        };
        let text = squeeze(&item.text);
        if wanted.is_empty() && !text.is_empty() {
            return Err(Failure::new(
                "text_needed",
                format!(
                    "give some text of block {number} too, so the right block is changed if the numbers moved; it now reads {:?}",
                    short(&text)
                ),
            ));
        }
        if !text.contains(&wanted) {
            return Err(Failure::new(
                "text_does_not_match",
                format!(
                    "block {number} does not hold {wanted:?}; it now reads {:?}",
                    short(&text)
                ),
            ));
        }
        return Ok(number - 1);
    }
    if wanted.is_empty() {
        return Err(Failure::new(
            "no_target",
            "give the text of the block, its number, or both",
        ));
    }
    let matches: Vec<usize> = (0..items.len())
        .filter(|&index| {
            items[index].kind != Kind::Contents && squeeze(&items[index].text).contains(&wanted)
        })
        .collect();
    let exact: Vec<usize> = matches
        .iter()
        .copied()
        .filter(|&index| squeeze(&items[index].text) == wanted)
        .collect();
    match (matches.as_slice(), exact.as_slice()) {
        ([], _) => Err(not_found(&wanted)),
        ([one], _) | (_, [one]) => Ok(*one),
        _ => Err(ambiguous(
            items,
            &wanted,
            &matches,
            "give more of its text, or add its block number",
        )),
    }
}

fn not_found(wanted: &str) -> Failure {
    Failure::new(
        "text_not_found",
        format!("no block holds {wanted:?}; read_document shows the current text"),
    )
}

fn ambiguous(items: &[Item], wanted: &str, matches: &[usize], advice: &str) -> Failure {
    let shown: Vec<String> = matches
        .iter()
        .take(SHOWN_MATCHES)
        .map(|&index| format!("block {}: {:?}", index + 1, short(&items[index].text)))
        .collect();
    let more = if matches.len() > SHOWN_MATCHES {
        ", …"
    } else {
        ""
    };
    Failure::new(
        "text_ambiguous",
        format!(
            "{wanted:?} is in more than one place ({}{more}); {advice}",
            shown.join(", ")
        ),
    )
}

fn range(items: &[Item], from: &Target, to: Option<&Target>) -> Outcome<(usize, usize)> {
    let first = locate(items, from)?;
    let last = match to {
        Some(to) => locate(items, to)?,
        None => first,
    };
    if last < first {
        return Err(Failure::new(
            "range_backwards",
            format!(
                "the last block ({}) comes before the first ({})",
                last + 1,
                first + 1
            ),
        ));
    }
    Ok((first, last))
}

pub fn add(document: &mut Document, source: &Source, place: &Place) -> Outcome<Vec<Value>> {
    let items = items(document)?;
    let (before, instead) = match place {
        Place::Before(target) => (Some(items[locate(&items, target)?].node), None),
        Place::After(target) => (
            items.get(locate(&items, target)? + 1).map(|item| item.node),
            None,
        ),
        Place::End => {
            let mut written = items.iter().filter(|item| item.kind != Kind::Contents);
            match (written.next(), written.next()) {
                (Some(only), None) if only.empty() => (Some(only.node), Some(only.node)),
                _ => (None, None),
            }
        }
    };
    let warnings = insert(document, source, before)?;
    if let Some(empty) = instead {
        remove(document, &[empty])?;
    }
    Ok(warnings)
}

pub fn replace_content(
    document: &mut Document,
    from: &Target,
    to: Option<&Target>,
    source: &Source,
) -> Outcome<Vec<Value>> {
    let items = items(document)?;
    let (first, last) = range(&items, from, to)?;
    let old: Vec<NodeId> = items[first..=last].iter().map(|item| item.node).collect();
    let warnings = insert(document, source, Some(items[first].node))?;
    remove(document, &old)?;
    Ok(warnings)
}

pub fn delete(document: &mut Document, from: &Target, to: Option<&Target>) -> Outcome<Vec<Value>> {
    let items = items(document)?;
    let (first, last) = range(&items, from, to)?;
    let old: Vec<NodeId> = items[first..=last].iter().map(|item| item.node).collect();
    remove(document, &old)?;
    Ok(Vec::new())
}

pub fn move_content(
    document: &mut Document,
    from: &Target,
    to: Option<&Target>,
    place: &Place,
) -> Outcome<Vec<Value>> {
    let items = items(document)?;
    let (first, last) = range(&items, from, to)?;
    let before = match place {
        Place::Before(target) => locate(&items, target)?,
        Place::After(target) => locate(&items, target)? + 1,
        Place::End => items.len(),
    };
    if (first + 1..=last).contains(&before) {
        return Err(Failure::new(
            "moved_into_itself",
            format!(
                "the new place is inside the blocks to move ({} to {})",
                first + 1,
                last + 1
            ),
        ));
    }
    if before == first || before == last + 1 {
        return Err(Failure::new(
            "nothing_changed",
            "the content is already there",
        ));
    }
    refuse_if_protected(document, "move content", OperationClass::BodyContent)?;
    let moved: Vec<NodeId> = items[first..=last].iter().map(|item| item.node).collect();
    let before = items.get(before).map(|item| item.node);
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
    Ok(Vec::new())
}

fn insert(document: &mut Document, source: &Source, before: Option<NodeId>) -> Outcome<Vec<Value>> {
    if source.text.trim().is_empty() {
        return Err(Failure::new("empty_source", "there is no content to add"));
    }
    let report = documents::insert(
        document,
        source,
        before,
        MARKER,
        docrs::markdown::MarkdownOptions {
            toc: Some(false),
            ..Default::default()
        },
    )?;
    Ok(report
        .warnings
        .iter()
        .map(|warning| json!({"code": warning.code, "message": warning.message, "line": warning.line}))
        .collect())
}

pub fn place_marker(
    document: &mut Document,
    before: Option<NodeId>,
    marker: &str,
) -> Outcome<Placement> {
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

fn remove(document: &mut Document, nodes: &[NodeId]) -> Outcome<()> {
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

fn refuse_cut(tree: &XmlTree, nodes: &[NodeId]) -> Outcome<()> {
    let mut depth = 0;
    let mut halves: HashMap<(&str, &str), i32> = HashMap::new();
    for node in nodes.iter().flat_map(|node| tree.descendants(*node)) {
        let Some(local) = tree.local_name(node) else {
            continue;
        };
        if local == "sectPr" {
            return Err(Failure::new(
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
        return Err(Failure::new(
            "spans_more_blocks",
            "a field, bookmark, comment or move starts or ends outside these blocks; include the blocks around them, or change the text with replace_text",
        ));
    }
    Ok(())
}

pub fn replace_text(
    document: &mut Document,
    old: &str,
    new: &str,
    block: Option<usize>,
    all: bool,
) -> Outcome<Vec<Value>> {
    if old.trim().is_empty() {
        return Err(Failure::new("empty_old_text", "old_text is empty"));
    }
    let items = items(document)?;
    if let Some(number) = block {
        locate(
            &items,
            &Target {
                text: Some(old.to_string()),
                block: Some(number),
            },
        )?;
    }
    let homes = Homes::new(document, &items)?;
    let mut policy = MatchPolicy::Exact;
    let mut found = homes.find(document, old, policy, block)?;
    if found.is_empty() {
        policy = MatchPolicy::Normalized;
        found = homes.find(document, old, policy, block)?;
    }
    if found.is_empty() {
        return Err(Failure::new(
            "text_not_found",
            format!(
                "no paragraph holds {old:?}; old_text must lie within one paragraph or cell. read_document shows the current text"
            ),
        ));
    }
    if found.len() > 1 && !all {
        let mut homes: Vec<usize> = found.iter().filter_map(|(_, home)| *home).collect();
        homes.dedup();
        return Err(ambiguous(
            &items,
            old,
            &homes,
            &format!(
                "{} matches in all: give more of the text around it, add the block number, or pass all: true",
                found.len()
            ),
        ));
    }
    if all && block.is_none() {
        let options = ReplaceAllOptions {
            policy,
            ..ReplaceAllOptions::default()
        };
        let report = document.replace_all(old, new, &options)?;
        let refused = report.refused.iter().find(|refused| {
            let home = homes.of(&refused.anchor);
            home.is_none_or(|index| items[index].kind != Kind::Contents)
        });
        return match refused {
            Some(refused) => Err(all_or_nothing(Failure::new(
                refused.reason,
                refused.message.as_str(),
            ))),
            None => Ok(Vec::new()),
        };
    }
    let count = found.len();
    for (span, _) in found.iter().rev() {
        document
            .replace(span, new, &ReplaceOptions::default())
            .map_err(|error| match count {
                1 => Failure::from(error),
                _ => all_or_nothing(error.into()),
            })?;
    }
    Ok(Vec::new())
}

fn all_or_nothing(mut failure: Failure) -> Failure {
    failure.add_note("nothing was changed; change the matches one by one");
    failure
}

struct Homes {
    items: HashMap<(String, usize), usize>,
    contents: HashSet<usize>,
}

impl Homes {
    fn new(document: &Document, items: &[Item]) -> Outcome<Homes> {
        let main = main_part(document);
        let tree = document.package().xml(&main)?;
        let known: HashMap<NodeId, usize> = items
            .iter()
            .enumerate()
            .map(|(index, item)| (item.node, index))
            .collect();
        let mut homes = HashMap::new();
        for block in document.blocks(View::Current)? {
            if block.part() == main
                && let Some(index) = home_of(tree, &known, block.node())
            {
                homes.insert((block.story, block.index), index);
            }
        }
        Ok(Homes {
            items: homes,
            contents: (0..items.len())
                .filter(|&index| items[index].kind == Kind::Contents)
                .collect(),
        })
    }

    fn of(&self, anchor: &Anchor) -> Option<usize> {
        self.items
            .get(&(anchor.story.clone(), anchor.index))
            .copied()
    }

    fn find(
        &self,
        document: &Document,
        text: &str,
        policy: MatchPolicy,
        block: Option<usize>,
    ) -> Outcome<Vec<(Span, Option<usize>)>> {
        let options = FindOptions {
            policy,
            ..FindOptions::default()
        };
        Ok(document
            .find_text(text, &options)?
            .into_iter()
            .map(|span| {
                let home = self.of(span.anchor());
                (span, home)
            })
            .filter(|(_, home)| match block {
                Some(number) => *home == Some(number - 1),
                None => home.is_none_or(|index| !self.contents.contains(&index)),
            })
            .collect())
    }
}

pub fn home_of(tree: &XmlTree, known: &HashMap<NodeId, usize>, node: NodeId) -> Option<usize> {
    std::iter::successors(Some(node), |&node| tree.parent(node))
        .find_map(|node| known.get(&node).copied())
}

pub fn change_table(
    document: &mut Document,
    target: &Target,
    change: &TableChange,
) -> Outcome<Vec<Value>> {
    let items = items(document)?;
    let index = locate(&items, target)?;
    let Kind::Table { rows, columns } = items[index].kind else {
        return Err(Failure::new(
            "not_a_table",
            format!(
                "block {} is not a table; it reads {:?}",
                index + 1,
                short(&items[index].text)
            ),
        ));
    };
    let node = items[index].node;
    let main = main_part(document);
    let block = document
        .blocks(View::Current)?
        .into_iter()
        .find(|block| block.part() == main && block.node() == node)
        .ok_or_else(|| Failure::new("not_a_table", "the table cannot be edited"))?;
    let table = tableops::table_of(document, &block)?;
    let row_index = |row: usize| {
        row.checked_sub(1).filter(|&row| row < rows).ok_or_else(|| {
            Failure::new(
                "row_not_found",
                format!("the table has rows 1 to {rows}, the heading row included; not {row}"),
            )
        })
    };
    match change {
        TableChange::SetCell { row, column, text } => {
            let row = row_index(*row)?;
            let column = column
                .checked_sub(1)
                .filter(|&column| column < columns)
                .ok_or_else(|| {
                    Failure::new(
                        "column_not_found",
                        format!("the table has columns 1 to {columns}; not {column}"),
                    )
                })?;
            document.update_cell(&table, row, column, text, &UpdateCellOptions::default())?;
        }
        TableChange::AddRow { after, values } => {
            let row = row_index(after.unwrap_or(rows))?;
            let like = if row == 0 && rows > 1 { 1 } else { row };
            document.insert_row_after(&table, row, values, Some(like))?;
        }
        TableChange::DeleteRow { row } => {
            let row = row_index(*row)?;
            document.delete_row(&table, row)?;
        }
    }
    Ok(Vec::new())
}

pub struct Shape {
    touching: HashSet<(NodeId, NodeId)>,
    opening: Option<Option<NodeId>>,
    broken: BTreeSet<String>,
}

pub fn shape(document: &Document) -> Outcome<Shape> {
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
        let table = |item: &Item| matches!(item.kind, Kind::Table { .. });
        (table(&pair[0]) && table(&pair[1])).then_some((pair[0].node, pair[1].node))
    })
}

fn breaks_before(tree: &XmlTree, paragraph: NodeId) -> bool {
    w_child(tree, paragraph, "pPr")
        .and_then(|properties| w_child(tree, properties, "pageBreakBefore"))
        .is_some()
}

pub fn mend(document: &mut Document, before: &Shape) -> Outcome<()> {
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

fn broken_links(document: &Document) -> Outcome<BTreeSet<String>> {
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

pub fn lost_links(document: &Document, before: &Shape) -> Outcome<Vec<Value>> {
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
    use docrs::markdown::InputFormat;

    use super::*;

    fn document(markdown: &str) -> Document {
        docrs::markdown::convert(markdown, None, &docrs::markdown::MarkdownOptions::default())
            .unwrap()
            .0
    }

    fn markdown(text: &str) -> Source {
        Source {
            text: text.to_string(),
            format: InputFormat::Markdown,
            images: std::env::temp_dir(),
        }
    }

    fn at(text: &str) -> Target {
        Target {
            text: Some(text.to_string()),
            block: None,
        }
    }

    fn texts(document: &Document) -> Vec<String> {
        items(document)
            .unwrap()
            .into_iter()
            .map(|item| item.text)
            .collect()
    }

    fn reason<T>(outcome: Outcome<T>) -> String {
        outcome
            .err()
            .map(|failure| failure.reason().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn content_goes_where_it_is_wanted() {
        let mut document = document("# Title\n\nOne.\n\n| A | B |\n|--|--|\n| 1 | 2 |\n\nLast.\n");
        add(&mut document, &markdown("Two."), &Place::After(at("One."))).unwrap();
        add(
            &mut document,
            &markdown("*Top.*"),
            &Place::Before(at("Title")),
        )
        .unwrap();
        add(&mut document, &markdown("- End."), &Place::End).unwrap();
        add(
            &mut document,
            &markdown("Over."),
            &Place::Before(at("A | B")),
        )
        .unwrap();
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
    fn a_block_is_named_by_its_text() {
        let document = document("# Costs\n\nCosts are low.\n\nSame.\n\nSame.\n");
        let items = items(&document).unwrap();
        assert_eq!(locate(&items, &at("Costs")).unwrap(), 0);
        assert_eq!(locate(&items, &at("are  low")).unwrap(), 1);
        assert_eq!(reason(locate(&items, &at("Same."))), "text_ambiguous");
        assert_eq!(reason(locate(&items, &at("Absent"))), "text_not_found");
        let numbered = |text: Option<&str>, block| {
            locate(
                &items,
                &Target {
                    text: text.map(str::to_string),
                    block: Some(block),
                },
            )
        };
        assert_eq!(numbered(Some("Same."), 4).unwrap(), 3);
        assert_eq!(reason(numbered(Some("Same."), 2)), "text_does_not_match");
        assert_eq!(reason(numbered(None, 2)), "text_needed");
        assert_eq!(reason(numbered(Some("Same."), 9)), "block_not_found");
    }

    #[test]
    fn moved_content_is_kept_as_it_was() {
        let mut document = document("# A\n\nOne **bold**.\n\n# B\n\nTwo.\n\nThree.\n");
        let markup = |document: &Document, text: &str| {
            let items = items(document).unwrap();
            let index = locate(&items, &at(text)).unwrap();
            items[index].markup.clone()
        };
        let bold = markup(&document, "One");
        let section = (at("A"), at("One"));
        move_content(
            &mut document,
            &section.0,
            Some(&section.1),
            &Place::After(at("Two.")),
        )
        .unwrap();
        assert_eq!(texts(&document), ["B", "Two.", "A", "One bold.", "Three."]);
        assert_eq!(markup(&document, "One"), bold);
        move_content(&mut document, &at("B"), None, &Place::End).unwrap();
        move_content(
            &mut document,
            &at("Three."),
            None,
            &Place::Before(at("Two.")),
        )
        .unwrap();
        assert_eq!(texts(&document), ["Three.", "Two.", "A", "One bold.", "B"]);
        let mut refused = |from: &str, to: &str, place: Place| {
            reason(move_content(
                &mut document,
                &at(from),
                Some(&at(to)),
                &place,
            ))
        };
        assert_eq!(
            refused("Two.", "One", Place::After(at("A"))),
            "moved_into_itself"
        );
        assert_eq!(refused("B", "B", Place::End), "nothing_changed");
        assert_eq!(
            refused("A", "A", Place::After(at("Two."))),
            "nothing_changed"
        );
    }

    #[test]
    fn tables_brought_together_stay_two() {
        let table = "| A | B |\n|--|--|\n| 1 | 2 |\n";
        let mut document = document(&format!("{table}\nBetween.\n\n{table}"));
        let before = shape(&document).unwrap();
        delete(&mut document, &at("Between."), None).unwrap();
        mend(&mut document, &before).unwrap();
        assert_eq!(texts(&document), ["A | B\n1 | 2", "", "A | B\n1 | 2"]);
    }

    #[test]
    fn every_match_or_none_is_replaced() {
        let mut document = document("Old one.\n\nThe Old [Old](https://example.com) two.\n");
        assert_eq!(
            reason(replace_text(&mut document, "Old", "New", None, false)),
            "text_ambiguous"
        );
        replace_text(&mut document, "Old one", "New one", None, false).unwrap();
        replace_text(&mut document, "Old", "New", None, true).unwrap();
        assert_eq!(texts(&document), ["New one.", "The New New two."]);
    }

    #[test]
    fn deleting_everything_leaves_a_document() {
        let mut document = document("One.\n\nTwo.\n");
        delete(&mut document, &at("One."), Some(&at("Two."))).unwrap();
        assert_eq!(texts(&document), [""]);
        add(&mut document, &markdown("# Anew"), &Place::End).unwrap();
        assert_eq!(texts(&document), ["Anew"]);
    }

    #[test]
    fn half_a_field_is_not_deleted() {
        let mut document = document("One.\n\nTwo.\n\nThree.\n");
        let part = main_part(&document);
        let nodes: Vec<NodeId> = items(&document)
            .unwrap()
            .iter()
            .map(|item| item.node)
            .collect();
        let mut txn = Txn::new(&document);
        let tree = txn.tree_mut(&part).unwrap();
        for (node, kind) in [(nodes[0], "begin"), (nodes[1], "end")] {
            let run = oxml::w_el(tree, node, "r").unwrap();
            oxml::append(tree, node, run).unwrap();
            let mark = oxml::w_el(tree, run, "fldChar").unwrap();
            oxml::append(tree, run, mark).unwrap();
            tree.set_attr(mark, Some(W), "fldCharType", kind).unwrap();
        }
        let staged = txn.finish().unwrap();
        document.commit(staged).unwrap();
        assert_eq!(
            reason(delete(&mut document, &at("Two."), None)),
            "spans_more_blocks"
        );
        delete(&mut document, &at("One."), Some(&at("Two."))).unwrap();
        assert_eq!(texts(&document), ["Three."]);
    }

    #[test]
    fn rows_and_cells_are_counted_from_one() {
        let mut document = document(
            "| Item | Cost |\n|--|--|\n| Pen | 1 |\n\n| Item | Cost |\n|--|--|\n| Pen | 1 |\n",
        );
        let second = Target {
            text: Some("Pen".to_string()),
            block: Some(3),
        };
        let values = vec!["Ink".to_string(), "4".to_string()];
        change_table(
            &mut document,
            &second,
            &TableChange::AddRow {
                after: None,
                values,
            },
        )
        .unwrap();
        let cell = TableChange::SetCell {
            row: 2,
            column: 2,
            text: "3".to_string(),
        };
        change_table(&mut document, &second, &cell).unwrap();
        assert_eq!(
            texts(&document),
            ["Item | Cost\nPen | 1", "", "Item | Cost\nPen | 3\nInk | 4"]
        );
        change_table(
            &mut document,
            &at("Ink"),
            &TableChange::DeleteRow { row: 2 },
        )
        .unwrap();
        assert_eq!(texts(&document)[2], "Item | Cost\nInk | 4");
        assert_eq!(
            reason(change_table(
                &mut document,
                &at("Ink"),
                &TableChange::DeleteRow { row: 0 }
            )),
            "row_not_found"
        );
    }
}
