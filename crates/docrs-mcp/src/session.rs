use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use docrs::txn::Txn;
use docrs::xml::NodeId;
use docrs::{Document, Limits, Tolerance};
use serde_json::{Value, json};

use crate::contents;
use crate::documents::{self, Drawn};
use crate::edit::{self, Item, Kind};
use crate::failure::{Failure, Outcome};
use crate::fonts::Fonts;
use crate::paths::Workspace;

const MAX_STEPS: usize = 50;
const MAX_HISTORY_BYTES: usize = 128 << 20;
const MAX_PAGES_SHOWN: usize = 2;
const MAX_BLOCKS_SHOWN: usize = 12;

pub struct Book {
    docx: Option<PathBuf>,
    pdf: Option<PathBuf>,
    bytes: Vec<u8>,
    history: Vec<Vec<u8>>,
    warned: HashSet<String>,
}

#[derive(Default)]
pub struct Books(Vec<Book>);

pub struct Changed {
    pub report: Value,
    pub pdf: Option<Vec<u8>>,
    pub pages: Vec<u32>,
}

impl Books {
    pub fn made(&mut self, docx: Option<PathBuf>, pdf: Option<PathBuf>, bytes: Vec<u8>) {
        let same = |book: &Book| match (&docx, &book.docx) {
            (Some(new), Some(old)) => new == old,
            (None, None) => book.pdf == pdf,
            _ => false,
        };
        let mut history = Vec::new();
        if let Some(index) = self.0.iter().position(same) {
            let old = self.0.remove(index);
            history = old.history;
            history.push(old.bytes);
        }
        for book in &mut self.0 {
            if book.pdf == pdf {
                book.pdf = None;
            }
        }
        self.0
            .retain(|book| book.docx.is_some() || book.pdf.is_some());
        trim(&mut history);
        self.0.push(Book {
            docx,
            pdf,
            bytes,
            history,
            warned: HashSet::new(),
        });
    }

    pub fn word_of(&self, pdf: &Path) -> Option<Outcome<Vec<u8>>> {
        let book = self
            .0
            .iter()
            .find(|book| book.pdf.as_deref() == Some(pdf))?;
        Some(book.current())
    }

    pub fn attach(&mut self, from: &Path, docx: Option<PathBuf>, pdf: Option<PathBuf>) {
        if let Some(pdf) = &pdf {
            for book in &mut self.0 {
                if book.pdf.as_ref() == Some(pdf) && book.docx.as_deref() != Some(from) {
                    book.pdf = None;
                }
            }
        }
        let found = self
            .0
            .iter_mut()
            .find(|book| book.docx.as_deref() == Some(from) || book.pdf.as_deref() == Some(from));
        if let Some(book) = found {
            book.docx = docx.or(book.docx.take());
            book.pdf = pdf.or(book.pdf.take());
        } else {
            self.0.push(Book {
                docx: Some(from.to_path_buf()),
                pdf,
                bytes: std::fs::read(from).unwrap_or_default(),
                history: Vec::new(),
                warned: HashSet::new(),
            });
        }
        self.0
            .retain(|book| book.docx.is_some() || book.pdf.is_some());
    }

    fn open(&mut self, path: &Path) -> Outcome<usize> {
        let is_pdf = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
        let found = self.0.iter().position(|book| {
            let file = if is_pdf { &book.pdf } else { &book.docx };
            file.as_deref() == Some(path)
        });
        let index = match found {
            Some(index) => index,
            None if is_pdf => return Err(no_word_version()),
            None => {
                self.0.push(Book {
                    docx: Some(path.to_path_buf()),
                    pdf: None,
                    bytes: documents::read(path)?,
                    history: Vec::new(),
                    warned: HashSet::new(),
                });
                self.0.len() - 1
            }
        };
        let book = &mut self.0[index];
        let current = book.current()?;
        if current != book.bytes {
            book.bytes = current;
            book.history.clear();
        }
        Ok(index)
    }

    pub fn change(
        &mut self,
        path: &Path,
        workspace: &Workspace,
        fonts: &Fonts,
        overwrite: bool,
        apply: impl FnOnce(&mut Document) -> Outcome<Vec<Value>>,
    ) -> Outcome<Changed> {
        let index = self.open(path)?;
        let book = &mut self.0[index];
        book.allow(workspace, overwrite)?;
        let mut document = open(&book.bytes)?;
        let before = edit::items(&document)?;
        let shape = edit::shape(&document)?;
        let mut warnings = apply(&mut document)?;
        edit::mend(&mut document, &shape)?;
        warnings.extend(contents::refresh(&mut document, fonts)?);
        warnings.extend(edit::lost_links(&document, &shape)?);
        let bytes = document.patch_bytes()?.0;
        if bytes == book.bytes {
            return Err(Failure::new(
                "nothing_changed",
                "the document already reads like that",
            ));
        }
        let old = std::mem::take(&mut book.bytes);
        match book.save(&old, bytes, &before, warnings, workspace, fonts) {
            Ok(changed) => {
                book.history.push(old);
                trim(&mut book.history);
                Ok(changed)
            }
            Err(failure) => {
                book.bytes = old;
                Err(failure)
            }
        }
    }

    pub fn undo(&mut self, path: &Path, workspace: &Workspace, fonts: &Fonts) -> Outcome<Changed> {
        let index = self.open(path)?;
        let book = &mut self.0[index];
        let Some(previous) = book.history.last().cloned() else {
            return Err(Failure::new(
                "nothing_to_undo",
                "no earlier version of this document is kept: it was not changed in this session, or something else has changed the file since",
            ));
        };
        book.allow(workspace, false)?;
        let before = edit::items(&open(&book.bytes)?)?;
        let old = std::mem::take(&mut book.bytes);
        match book.save(&old, previous, &before, Vec::new(), workspace, fonts) {
            Ok(mut changed) => {
                book.history.pop();
                changed.report["undo_steps_left"] = json!(book.history.len());
                Ok(changed)
            }
            Err(failure) => {
                book.bytes = old;
                Err(failure)
            }
        }
    }
}

impl Book {
    fn current(&self) -> Outcome<Vec<u8>> {
        match &self.docx {
            Some(path) if path.exists() => documents::read(path),
            _ => Ok(self.bytes.clone()),
        }
    }

    fn allow(&self, workspace: &Workspace, overwrite: bool) -> Outcome<()> {
        match &self.docx {
            Some(path) if path.exists() => workspace.editable(path, overwrite),
            _ => Ok(()),
        }
    }

    fn save(
        &mut self,
        old: &[u8],
        bytes: Vec<u8>,
        before: &[Item],
        mut warnings: Vec<Value>,
        workspace: &Workspace,
        fonts: &Fonts,
    ) -> Outcome<Changed> {
        let document = open(&bytes)?;
        let drawn = match documents::draw(&document, fonts, false) {
            Ok(drawn) => Some(drawn),
            Err(failure) if self.pdf.is_some() => return Err(failure),
            Err(failure) => {
                warnings.push(json!({"code": "pages_not_drawn", "message": failure.message()}));
                None
            }
        };
        if let Some(path) = &self.docx {
            workspace.write(path, &bytes)?;
        }
        if let (Some(path), Some(drawn)) = (&self.pdf, &drawn) {
            let written = workspace.write(path, &drawn.pdf);
            if let (Err(_), Some(docx)) = (&written, &self.docx) {
                workspace.write(docx, old)?;
            }
            written?;
        }
        if let Some(drawn) = &drawn {
            for warning in &drawn.report.warnings {
                if self.warned.insert(warning.message.clone()) {
                    warnings.push(json!({"code": warning.code, "message": warning.message}));
                }
            }
        }
        self.bytes = bytes;
        let after = edit::items(&document)?;
        let (first, end) = difference(before, &after);
        let pages = drawn
            .as_ref()
            .map(|drawn| pages(&document, &after, drawn))
            .unwrap_or_default();
        let shown = if first < end {
            first..end
        } else {
            first.saturating_sub(1)..(first + 1).min(after.len())
        };
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        for index in [shown.start, shown.end.saturating_sub(1)] {
            if let Some((from, to)) = pages.get(&index) {
                seen.insert(if index == shown.start { *from } else { *to });
            }
        }
        if seen.is_empty() && drawn.is_some() {
            seen.insert(1);
        }
        let around = first.saturating_sub(1)..(end + 1).min(after.len());
        let blocks = excerpt(&after, around, &pages);
        Ok(Changed {
            report: json!({
                "docx": self.docx.as_deref().map(|path| workspace.show(path)),
                "pdf": self.pdf.as_deref().map(|path| workspace.show(path)),
                "pages": drawn.as_ref().and_then(|drawn| drawn.report.pages),
                "total_blocks": after.len(),
                "blocks_now": blocks,
                "warnings": warnings,
            }),
            pdf: drawn.map(|drawn| drawn.pdf),
            pages: seen.into_iter().take(MAX_PAGES_SHOWN).collect(),
        })
    }
}

pub fn no_word_version() -> Failure {
    Failure::new(
        "pdf_not_editable",
        "a PDF holds no paragraphs to edit; docrs edits the Word version behind it, and this PDF was not made in this session. Edit its Word file and write the PDF again with save_as, or make the document again with create_document",
    )
}

pub fn open(bytes: &[u8]) -> Outcome<Document> {
    Ok(Document::open_bytes_with(bytes, &Limits::default(), Tolerance::word())?.0)
}

fn trim(history: &mut Vec<Vec<u8>>) {
    while history.len() > MAX_STEPS
        || (history.len() > 1 && history.iter().map(Vec::len).sum::<usize>() > MAX_HISTORY_BYTES)
    {
        history.remove(0);
    }
}

fn difference(before: &[Item], after: &[Item]) -> (usize, usize) {
    let real = |items: &[Item]| -> Vec<usize> {
        (0..items.len())
            .filter(|&index| items[index].kind != Kind::Contents)
            .collect()
    };
    let (old, new) = (real(before), real(after));
    let same = |(a, b): (&usize, &usize)| before[*a].markup == after[*b].markup;
    let start = old.iter().zip(&new).take_while(|&pair| same(pair)).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|&pair| same(pair))
        .count();
    let index = |at: usize| new.get(at).copied().unwrap_or(after.len());
    let first = index(start);
    let last = new.len() - end;
    if last > start {
        (first, index(last - 1) + 1)
    } else {
        (first, first)
    }
}

pub fn pages(document: &Document, items: &[Item], drawn: &Drawn) -> HashMap<usize, (u32, u32)> {
    let main = edit::main_part(document);
    let mut pages: HashMap<usize, (u32, u32)> = HashMap::new();
    let Ok(layout) = docrs::layout::layout_with(&Txn::new(document), &main, &drawn.fonts) else {
        return pages;
    };
    let Ok(tree) = document.package().xml(&main) else {
        return pages;
    };
    let known: HashMap<NodeId, usize> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (item.node, index))
        .collect();
    for placed in &layout.placed {
        let home = placed
            .node
            .and_then(|node| edit::home_of(tree, &known, node));
        if let Some(index) = home {
            let entry = pages.entry(index).or_insert((placed.page, placed.page));
            entry.0 = entry.0.min(placed.page);
            entry.1 = entry.1.max(placed.page);
        }
    }
    pages
}

fn excerpt(
    items: &[Item],
    range: std::ops::Range<usize>,
    pages: &HashMap<usize, (u32, u32)>,
) -> Vec<Value> {
    let half = MAX_BLOCKS_SHOWN / 2;
    let long = range.len() > MAX_BLOCKS_SHOWN;
    let mut blocks = Vec::new();
    for index in range.clone() {
        if long && index >= range.start + half && index < range.end - half {
            if index == range.start + half {
                blocks.push(json!(format!("… {} more", range.len() - 2 * half)));
            }
            continue;
        }
        blocks.push(block(items, index, pages, true));
    }
    blocks
}

pub fn block(
    items: &[Item],
    index: usize,
    pages: &HashMap<usize, (u32, u32)>,
    brief: bool,
) -> Value {
    let item = &items[index];
    let text = if brief {
        edit::short(&item.text)
    } else {
        item.text.trim().to_string()
    };
    let mut value = json!({
        "block": index + 1,
        "page": pages.get(&index).map(|(from, _)| from),
        "text": text,
    });
    match item.kind {
        Kind::Paragraph => value["style"] = json!(item.style),
        Kind::Table { rows, columns } => value["table"] = json!({"rows": rows, "columns": columns}),
        Kind::Contents => value["contents"] = json!(true),
        Kind::Control => value["content_control"] = json!(true),
    }
    if let Some(holds) = item.holds {
        value["holds"] = json!(holds);
    }
    value
}
