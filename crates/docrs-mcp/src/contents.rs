use std::collections::HashSet;

use docrs::Document;
use docrs::layout::FontSet;
use docrs::markdown::{InputFormat, MarkdownOptions};
use docrs::oxml;
use docrs::txn::Txn;
use docrs::wml::{W, w_attr, w_child, w_children};
use docrs::xml::{NodeId, XmlTree};
use serde_json::{Value, json};

use crate::documents::{self, Source};
use crate::edit::{self, Item, Kind, squeeze};
use crate::failure::Outcome;
use crate::fonts::Fonts;

const MARKER: &str = "\u{E000}docrs-mcp contents\u{E000}";

struct Heading {
    level: u32,
    text: String,
    bookmark: String,
}

struct Written {
    title: String,
    depth: u32,
    entries: Vec<(String, String)>,
}

pub fn refresh(document: &mut Document, fonts: &Fonts) -> Outcome<Option<Value>> {
    let items = edit::items(document)?;
    let Some(old) = items.iter().find(|item| item.kind == Kind::Contents) else {
        return Ok(None);
    };
    let old = old.node;
    let written = read(document.package().xml(&edit::main_part(document))?, old);
    let Some(written) = written else {
        return Ok(Some(json!({
            "code": "contents_not_updated",
            "message": "the table of contents has settings docrs does not write; update it in Word",
        })));
    };
    let headings: Vec<Heading> = headings(document, &items)?
        .into_iter()
        .filter(|heading| heading.level <= written.depth)
        .collect();
    let current = written.entries.len() == headings.len()
        && written
            .entries
            .iter()
            .zip(&headings)
            .all(|((anchor, text), heading)| {
                *anchor == heading.bookmark && text.ends_with(&heading.text)
            });
    if !current {
        rewrite(document, old, &written, &headings)?;
    }
    let used = docrs::pdf::used_fonts(document)?;
    let found: FontSet = fonts.for_used(&used, false);
    let numbered =
        docrs::layout::refresh_toc_page_numbers_if_settled_with(document, false, &found)?;
    Ok(numbered.is_none().then(|| {
        json!({
            "code": "contents_pages_left_to_word",
            "message": "the page numbers in the table of contents could not be computed; Word fills them in when it opens the file",
        })
    }))
}

fn read(tree: &XmlTree, sdt: NodeId) -> Option<Written> {
    let content = w_child(tree, sdt, "sdtContent")?;
    let mut paragraphs = w_children(tree, content, "p");
    let title = paragraphs.next()?;
    if tree
        .descendants(title)
        .any(|node| tree.is(node, W, "fldChar"))
    {
        return None;
    }
    let instruction: String = tree
        .descendants(content)
        .filter(|node| tree.is(*node, W, "instrText"))
        .map(|node| tree.text_content(node))
        .next()?;
    let depth = instruction
        .trim()
        .strip_prefix("TOC \\o \"1-")?
        .strip_suffix("\" \\h \\z \\u")?
        .parse()
        .ok()?;
    let entries = paragraphs
        .filter_map(|paragraph| {
            let link = w_child(tree, paragraph, "hyperlink")?;
            let text: String = w_children(tree, link, "r")
                .take_while(|run| w_child(tree, *run, "fldChar").is_none())
                .map(|run| tree.text_content(run))
                .collect();
            Some((w_attr(tree, link, "anchor")?.to_string(), squeeze(&text)))
        })
        .collect();
    Some(Written {
        title: tree.text_content(title),
        depth,
        entries,
    })
}

fn headings(document: &mut Document, items: &[Item]) -> Outcome<Vec<Heading>> {
    let part = edit::main_part(document);
    let mut txn = Txn::new(document);
    let tree = txn.tree(&part)?;
    let mut names: HashSet<String> = HashSet::new();
    let mut highest = 0;
    for node in tree.descendants(tree.root()) {
        if tree.is(node, W, "bookmarkStart") {
            names.extend(w_attr(tree, node, "name").map(str::to_lowercase));
            let id = w_attr(tree, node, "id").and_then(|id| id.parse::<u32>().ok());
            highest = highest.max(id.unwrap_or(0));
        }
    }
    let mut headings = Vec::new();
    let mut added = false;
    for item in items {
        let Some(level) = item.level() else {
            continue;
        };
        let text = squeeze(&item.text);
        if text.is_empty() {
            continue;
        }
        let tree = txn.tree(&part)?;
        let known = w_child(tree, item.node, "bookmarkStart")
            .and_then(|start| w_attr(tree, start, "name"))
            .map(str::to_string);
        let bookmark = match known {
            Some(name) => name,
            None => {
                highest += 1;
                let name = (highest..)
                    .map(|number| format!("_Toc{number}"))
                    .find(|name| !names.contains(&name.to_lowercase()))
                    .unwrap_or_default();
                names.insert(name.to_lowercase());
                bookmark(txn.tree_mut(&part)?, item.node, highest, &name)?;
                added = true;
                name
            }
        };
        headings.push(Heading {
            level,
            text,
            bookmark,
        });
    }
    if added {
        let staged = txn.finish()?;
        document.commit(staged)?;
    }
    Ok(headings)
}

fn bookmark(tree: &mut XmlTree, paragraph: NodeId, id: u32, name: &str) -> Outcome<()> {
    let first = usize::from(w_child(tree, paragraph, "pPr").is_some());
    let start = oxml::w_el(tree, paragraph, "bookmarkStart")?;
    oxml::set_w(tree, start, "id", &id.to_string())?;
    oxml::set_w(tree, start, "name", name)?;
    let index = w_child(tree, paragraph, "pPr")
        .and_then(|properties| tree.index_in_parent(properties))
        .map_or(first, |index| index + 1);
    tree.insert(paragraph, index, start)?;
    let end = oxml::w_el(tree, paragraph, "bookmarkEnd")?;
    oxml::set_w(tree, end, "id", &id.to_string())?;
    oxml::append(tree, paragraph, end)?;
    Ok(())
}

fn rewrite(
    document: &mut Document,
    old: NodeId,
    written: &Written,
    headings: &[Heading],
) -> Outcome<()> {
    let nodes = |document: &Document| -> Outcome<HashSet<NodeId>> {
        Ok(edit::items(document)?
            .into_iter()
            .map(|item| item.node)
            .collect())
    };
    let before = nodes(document)?;
    let source = Source {
        text: json!({
            "type": "doc",
            "content": headings
                .iter()
                .map(|heading| {
                    json!({
                        "type": "heading",
                        "attrs": {"level": heading.level},
                        "content": [{"type": "text", "text": heading.text}],
                    })
                })
                .collect::<Vec<_>>(),
        })
        .to_string(),
        format: InputFormat::Tiptap,
        images: std::path::PathBuf::new(),
    };
    documents::insert(
        document,
        &source,
        Some(old),
        MARKER,
        MarkdownOptions {
            toc: Some(true),
            toc_depth: Some(i64::from(written.depth)),
            toc_title: Some(written.title.clone()),
            ..MarkdownOptions::default()
        },
    )?;
    let items = edit::items(document)?;
    let (new, stand_ins): (Vec<&Item>, Vec<&Item>) = items
        .iter()
        .filter(|item| !before.contains(&item.node))
        .partition(|item| item.kind == Kind::Contents);
    let part = edit::main_part(document);
    let mut txn = Txn::new(document);
    let tree = txn.tree_mut(&part)?;
    let renamed: Vec<(String, String)> = stand_ins
        .iter()
        .filter_map(|item| w_child(tree, item.node, "bookmarkStart"))
        .filter_map(|start| w_attr(tree, start, "name"))
        .map(str::to_string)
        .zip(headings.iter().map(|heading| heading.bookmark.clone()))
        .collect();
    let real = |name: &str| {
        renamed
            .iter()
            .find(|(stand_in, _)| stand_in == name)
            .map(|(_, real)| real.clone())
    };
    for contents in new {
        let inside: Vec<NodeId> = tree.descendants(contents.node).collect();
        for node in inside {
            if tree.is(node, W, "hyperlink") {
                if let Some(name) = w_attr(tree, node, "anchor").and_then(real) {
                    oxml::set_w(tree, node, "anchor", &name)?;
                }
            } else if tree.is(node, W, "instrText") {
                let instruction = tree.text_content(node);
                let name = instruction
                    .trim()
                    .strip_prefix("PAGEREF ")
                    .and_then(|rest| rest.strip_suffix(" \\h"))
                    .and_then(real);
                let text = tree.children(node).first().copied();
                if let (Some(name), Some(text)) = (name, text) {
                    tree.set_text(text, format!(" PAGEREF {name} \\h "))?;
                }
            }
        }
    }
    tree.detach(old)?;
    for stand_in in stand_ins {
        tree.detach(stand_in.node)?;
    }
    let staged = txn.finish()?;
    document.commit(staged)?;
    Ok(())
}
