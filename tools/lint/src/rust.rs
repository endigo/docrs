use std::collections::{BTreeMap, HashMap, HashSet};

use crate::lex::{self, Comment, Kind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    PublicApi,
    Clap,
    Wasm,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    Root,
    Item(usize),
    Opaque,
}

struct Item {
    header: String,
    attrs: String,
    parent: Parent,
    body: bool,
}

#[derive(PartialEq, Eq, Clone)]
enum ItemKind {
    Mod,
    Struct,
    Enum,
    Trait,
    Impl { ty: String, of_trait: bool },
    Fn,
    Use,
    Other,
    Member,
}

impl Item {
    fn public(&self) -> bool {
        let h = self.header.trim_start();
        h.starts_with("pub") && h[3..].starts_with(char::is_whitespace)
    }

    fn hidden(&self) -> bool {
        let attrs: String = self.attrs.split_whitespace().collect();
        attrs.contains("doc(hidden)")
            || attrs
                .split("#[")
                .any(|a| a.starts_with("cfg(") && a.contains("test"))
    }

    fn has_attr(&self, needle: &str) -> bool {
        self.attrs.contains(needle)
    }

    fn kind_and_name(&self) -> (ItemKind, String) {
        let words: Vec<&str> = self
            .header
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '!'))
            .filter(|w| !w.is_empty())
            .collect();
        for (k, w) in words.iter().enumerate() {
            let next = words.get(k + 1).copied().unwrap_or("").to_string();
            let kind = match *w {
                "mod" => ItemKind::Mod,
                "struct" | "union" => ItemKind::Struct,
                "enum" => ItemKind::Enum,
                "trait" => ItemKind::Trait,
                "fn" => ItemKind::Fn,
                "use" => ItemKind::Use,
                "type" | "static" | "macro_rules!" => ItemKind::Other,
                "const" if !matches!(next.as_str(), "fn" | "unsafe" | "async" | "extern") => {
                    ItemKind::Other
                }
                "impl" => return (impl_kind(&self.header), String::new()),
                "pub" | "crate" | "const" | "unsafe" | "async" | "extern" | "default" => continue,
                _ => return (ItemKind::Member, w.to_string()),
            };
            return (kind, next);
        }
        (ItemKind::Member, String::new())
    }
}

fn impl_kind(header: &str) -> ItemKind {
    let after = header.split_once("impl").map_or("", |(_, a)| a);
    let after = skip_generics(after.trim_start()).trim();
    let words: Vec<&str> = after.split_whitespace().collect();
    let (ty, of_trait) = match words.iter().rposition(|w| *w == "for") {
        Some(k) => (words[k + 1..].join(" "), true),
        None => (after.to_string(), false),
    };
    let ty = ty.split(['<', ' ']).next().unwrap_or("");
    let ty = ty.trim_start_matches(['&', '(']);
    let ty = ty.rsplit("::").next().unwrap_or("").to_string();
    ItemKind::Impl { ty, of_trait }
}

fn skip_generics(s: &str) -> &str {
    if !s.starts_with('<') {
        return s;
    }
    let mut depth = 0;
    for (k, c) in s.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return &s[k + 1..];
                }
            }
            _ => {}
        }
    }
    ""
}

struct Scan {
    items: Vec<Item>,
    doc_item: HashMap<usize, Option<usize>>,
}

struct Frame {
    parent: Parent,
    members: bool,
}

struct Statement {
    text: String,
    attrs: String,
}

impl Statement {
    fn finish(&mut self, items: &mut Vec<Item>, parent: Parent, body: bool) -> Option<usize> {
        let text = std::mem::take(&mut self.text);
        let attrs = std::mem::take(&mut self.attrs);
        if text.trim().is_empty() {
            return None;
        }
        items.push(Item {
            header: text.trim().to_string(),
            attrs,
            parent,
            body,
        });
        Some(items.len() - 1)
    }
}

fn scan(source: &[char], code: &[char], comments: &[Comment]) -> Scan {
    let docs: Vec<(usize, usize)> = comments
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == Kind::OuterDoc)
        .map(|(k, c)| (k, c.end_line()))
        .collect();
    let mut next_doc = 0;
    let mut doc_item = HashMap::new();
    let mut attach = |line: usize, item: Option<usize>| {
        while next_doc < docs.len() && docs[next_doc].1 < line {
            doc_item.insert(docs[next_doc].0, item);
            next_doc += 1;
        }
    };
    let mut items: Vec<Item> = Vec::new();
    let mut stack = vec![Frame {
        parent: Parent::Root,
        members: false,
    }];
    let mut stmt = Statement {
        text: String::new(),
        attrs: String::new(),
    };
    let mut nesting = 0i32;
    let mut angle = 0i32;
    let mut use_braces = 0i32;
    let mut line = 1;
    let mut i = 0;
    while i < code.len() {
        let c = code[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        let frame = stack.last().unwrap_or(&stack[0]);
        let (top, members) = (frame.parent, frame.members);
        let empty = stmt.text.trim().is_empty();
        if empty && c == '#' {
            let inner = code.get(i + 1) == Some(&'!');
            let open = i + 1 + usize::from(inner);
            if code.get(open) == Some(&'[') {
                let end = bracket_end(code, open);
                let text: String = source[i..end].iter().collect();
                line += text.matches('\n').count();
                if !inner {
                    stmt.attrs.push_str(&text);
                }
                i = end;
                continue;
            }
        }
        match c {
            '{' | '}' if use_braces > 0 || c == '{' && is_use(&stmt.text) => {
                use_braces += if c == '{' { 1 } else { -1 };
                stmt.text.push(c);
            }
            '{' => {
                let frame = match (stmt.finish(&mut items, top, true), top) {
                    (_, Parent::Opaque) | (None, _) => Frame {
                        parent: Parent::Opaque,
                        members: false,
                    },
                    (Some(k), _) => match items[k].kind_and_name().0 {
                        ItemKind::Fn | ItemKind::Other | ItemKind::Use => Frame {
                            parent: Parent::Opaque,
                            members: false,
                        },
                        kind => Frame {
                            parent: Parent::Item(k),
                            members: matches!(
                                kind,
                                ItemKind::Struct | ItemKind::Enum | ItemKind::Member
                            ),
                        },
                    },
                };
                stack.push(frame);
                nesting = 0;
                angle = 0;
            }
            '}' => {
                attach(line + 1, None);
                if members {
                    stmt.finish(&mut items, top, false);
                }
                stmt.text.clear();
                stmt.attrs.clear();
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            ';' if nesting <= 0 => {
                stmt.finish(&mut items, top, false);
                nesting = 0;
                angle = 0;
            }
            ',' if members && nesting == 0 && angle == 0 => {
                stmt.finish(&mut items, top, false);
            }
            _ => {
                match c {
                    '(' | '[' => nesting += 1,
                    ')' | ']' => nesting -= 1,
                    '<' => angle += 1,
                    '>' if !matches!(stmt.text.chars().last(), Some('-' | '=')) => {
                        angle = (angle - 1).max(0)
                    }
                    _ => {}
                }
                if empty && !c.is_whitespace() {
                    attach(line, Some(items.len()));
                }
                stmt.text.push(c);
            }
        }
        i += 1;
    }
    attach(usize::MAX, None);
    Scan { items, doc_item }
}

fn is_use(stmt: &str) -> bool {
    stmt.split_whitespace()
        .find(|w| !w.starts_with("pub"))
        .is_some_and(|w| w == "use")
}

fn bracket_end(code: &[char], open: usize) -> usize {
    let mut depth = 0;
    for (k, &c) in code.iter().enumerate().skip(open) {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    code.len()
}

pub struct Source {
    pub path: String,
    pub comments: Vec<Comment>,
    scan: Scan,
    first_code_line: usize,
}

pub fn read(path: String, text: &str) -> Source {
    let lexed = lex::rust(text);
    let source: Vec<char> = text.chars().collect();
    let scan = scan(&source, &lexed.code, &lexed.comments);
    let first_code_line = lexed
        .code
        .iter()
        .position(|c| !c.is_whitespace())
        .map_or(usize::MAX, |k| {
            1 + lexed.code[..k].iter().filter(|&&c| c == '\n').count()
        });
    Source {
        path,
        comments: lexed.comments,
        scan,
        first_code_line,
    }
}

#[derive(Default, Clone, Copy)]
struct ModuleInfo {
    public: bool,
    test: bool,
}

#[derive(Default)]
struct Modules {
    info: HashMap<String, ModuleInfo>,
    children: HashMap<(String, String), String>,
    parent: HashMap<String, String>,
}

type Key = (String, String);

struct Crate<'a> {
    rule: Rule,
    root: &'a str,
    modules: Modules,
    reexports: HashSet<Key>,
    types: HashSet<Key>,
    type_names: HashSet<String>,
    local_types: HashSet<Key>,
}

pub fn allowed_lines(rule: Rule, root: &str, sources: &[Source]) -> BTreeMap<String, Vec<bool>> {
    let mut krate = Crate {
        rule,
        root,
        modules: module_tree(root, sources),
        reexports: HashSet::new(),
        types: HashSet::new(),
        type_names: HashSet::new(),
        local_types: HashSet::new(),
    };
    krate.resolve_reexports(sources);
    for src in sources {
        for (k, item) in src.scan.items.iter().enumerate() {
            let (kind, name) = item.kind_and_name();
            if !matches!(kind, ItemKind::Struct | ItemKind::Enum | ItemKind::Trait) {
                continue;
            }
            krate.local_types.insert((src.path.clone(), name.clone()));
            if krate.api_item(src, k) {
                krate.types.insert((src.path.clone(), name.clone()));
                krate.type_names.insert(name);
            }
        }
    }
    sources
        .iter()
        .map(|src| {
            let inner_docs = src
                .comments
                .iter()
                .filter(|c| c.kind == Kind::InnerDoc)
                .count();
            let flags = src
                .comments
                .iter()
                .enumerate()
                .map(|(k, c)| krate.comment_allowed(src, k, c, inner_docs))
                .collect();
            (src.path.clone(), flags)
        })
        .collect()
}

fn module_summary(src: &Source, c: &Comment) -> bool {
    c.lines == 1 && c.text.starts_with("//!") && c.line < src.first_code_line
}

pub fn allowed_alone(src: &Source) -> Vec<bool> {
    src.comments.iter().map(safety).collect()
}

fn safety(c: &Comment) -> bool {
    c.kind == Kind::Line && c.body().starts_with("SAFETY:")
}

impl Crate<'_> {
    fn module(&self, path: &str) -> ModuleInfo {
        self.modules.info.get(path).copied().unwrap_or_default()
    }

    fn resolve_reexports(&mut self, sources: &[Source]) {
        let mut uses = Vec::new();
        for src in sources {
            if self.module(&src.path).test {
                continue;
            }
            for item in &src.scan.items {
                if item.parent == Parent::Root
                    && item.public()
                    && !item.hidden()
                    && item.kind_and_name().0 == ItemKind::Use
                {
                    for (path, exported) in use_paths(&item.header) {
                        if let Some(target) = self.resolve(&src.path, &path) {
                            uses.push((src.path.clone(), exported, target));
                        }
                    }
                }
            }
        }
        loop {
            let before = self.reexports.len();
            for (module, exported, target) in &uses {
                let visible = self.module(module).public
                    || self.reexports.contains(&(module.clone(), exported.clone()))
                    || self.reexports.contains(&(module.clone(), "*".to_string()));
                if visible {
                    self.reexports.insert(target.clone());
                }
            }
            if self.reexports.len() == before {
                break;
            }
        }
    }

    fn resolve(&self, from: &str, path: &[String]) -> Option<Key> {
        let (name, modules) = path.split_last()?;
        let mut current = from.to_string();
        for (k, segment) in modules.iter().enumerate() {
            current = match segment.as_str() {
                "crate" if k == 0 => self.root.to_string(),
                "self" if k == 0 => current,
                "super" => self.modules.parent.get(&current)?.clone(),
                _ => self
                    .modules
                    .children
                    .get(&(current, segment.clone()))?
                    .clone(),
            };
        }
        Some((current, name.clone()))
    }

    fn reexported(&self, path: &str, name: &str) -> bool {
        self.reexports
            .contains(&(path.to_string(), name.to_string()))
            || self
                .reexports
                .contains(&(path.to_string(), "*".to_string()))
    }

    fn impl_type(&self, path: &str, ty: &str) -> bool {
        let key = (path.to_string(), ty.to_string());
        if self.local_types.contains(&key) {
            self.types.contains(&key)
        } else {
            self.type_names.contains(ty)
        }
    }

    fn comment_allowed(&self, src: &Source, k: usize, c: &Comment, inner_docs: usize) -> bool {
        match c.kind {
            Kind::InnerDoc => {
                self.rule == Rule::PublicApi
                    && (src.path == self.root
                        || inner_docs == 1 && module_summary(src, c) && {
                            let module = self.module(&src.path);
                            module.public && !module.test
                        })
            }
            Kind::OuterDoc => match src.scan.doc_item.get(&k).copied().flatten() {
                Some(item) => match self.rule {
                    Rule::PublicApi => self.api_item(src, item),
                    Rule::Clap => clap_item(src, item),
                    Rule::Wasm => wasm_item(src, item),
                },
                None => false,
            },
            _ => safety(c),
        }
    }

    fn api_item(&self, src: &Source, k: usize) -> bool {
        let items = &src.scan.items;
        let item = &items[k];
        if item.hidden() {
            return false;
        }
        let name = item.kind_and_name().1;
        match item.parent {
            Parent::Opaque => false,
            Parent::Root => {
                let module = self.module(&src.path);
                !module.test
                    && item.public()
                    && (module.public || self.reexported(&src.path, &name))
            }
            Parent::Item(p) => match items[p].kind_and_name().0 {
                ItemKind::Mod => item.public() && self.api_item(src, p),
                ItemKind::Struct => item.public() && self.api_item(src, p),
                ItemKind::Enum | ItemKind::Trait | ItemKind::Member => self.api_item(src, p),
                ItemKind::Impl { ty, of_trait } => {
                    self.impl_context(src, p)
                        && self.impl_type(&src.path, &ty)
                        && (of_trait || item.public())
                }
                _ => false,
            },
        }
    }

    fn impl_context(&self, src: &Source, k: usize) -> bool {
        let item = &src.scan.items[k];
        !item.hidden()
            && match item.parent {
                Parent::Root => !self.module(&src.path).test,
                Parent::Item(p) => {
                    src.scan.items[p].kind_and_name().0 == ItemKind::Mod
                        && self.impl_context(src, p)
                }
                Parent::Opaque => false,
            }
    }
}

const CLAP_DERIVES: [&str; 4] = ["Parser", "Subcommand", "Args", "ValueEnum"];

fn clap_item(src: &Source, k: usize) -> bool {
    let items = &src.scan.items;
    let derives = |k: usize| {
        let attrs = &items[k].attrs;
        attrs.contains("derive(") && CLAP_DERIVES.iter().any(|d| attrs.contains(d))
    };
    if items[k].attrs.contains("Parser") && derives(k) {
        return true;
    }
    match items[k].parent {
        Parent::Item(p) => match items[p].kind_and_name().0 {
            ItemKind::Struct | ItemKind::Enum => derives(p),
            ItemKind::Member => {
                matches!(items[p].parent, Parent::Item(q) if items[q].kind_and_name().0 == ItemKind::Enum && derives(q))
            }
            _ => false,
        },
        _ => false,
    }
}

fn wasm_item(src: &Source, k: usize) -> bool {
    let items = &src.scan.items;
    let item = &items[k];
    if item.hidden() {
        return false;
    }
    item.has_attr("wasm_bindgen")
        || matches!(item.parent, Parent::Item(p)
            if items[p].has_attr("wasm_bindgen") && item.public())
}

fn module_tree(root: &str, sources: &[Source]) -> Modules {
    let by_path: HashMap<&str, &Source> = sources.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut modules = Modules::default();
    let mut queue = vec![(
        root.to_string(),
        ModuleInfo {
            public: true,
            test: false,
        },
    )];
    while let Some((path, info)) = queue.pop() {
        if modules.info.insert(path.clone(), info).is_some() {
            continue;
        }
        let Some(src) = by_path.get(path.as_str()) else {
            continue;
        };
        for item in &src.scan.items {
            let (kind, name) = item.kind_and_name();
            if kind != ItemKind::Mod || item.body || item.parent != Parent::Root {
                continue;
            }
            let child = ModuleInfo {
                public: info.public && item.public() && !item.hidden(),
                test: info.test || item.hidden() && item.attrs.contains("test"),
            };
            if let Some(file) = module_files(&path, &name, &item.attrs)
                .into_iter()
                .find(|f| by_path.contains_key(f.as_str()))
            {
                modules.children.insert((path.clone(), name), file.clone());
                modules.parent.insert(file.clone(), path.clone());
                queue.push((file, child));
            }
        }
    }
    modules
}

fn use_paths(header: &str) -> Vec<(Vec<String>, String)> {
    let tree = header.trim().trim_end_matches(';');
    let tree = tree.split_once("use").map_or("", |(_, t)| t);
    let mut out = Vec::new();
    use_tree(&[], tree, &mut out);
    out
}

fn use_tree(prefix: &[String], tree: &str, out: &mut Vec<(Vec<String>, String)>) {
    let tree = tree.trim().trim_start_matches("::");
    if let Some(open) = tree.find('{') {
        let mut path = prefix.to_vec();
        path.extend(segments(&tree[..open]));
        let inner = tree[open + 1..].trim_end().trim_end_matches('}');
        let mut depth = 0;
        let mut start = 0;
        for (k, c) in inner.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    use_tree(&path, &inner[start..k], out);
                    start = k + 1;
                }
                _ => {}
            }
        }
        use_tree(&path, &inner[start..], out);
        return;
    }
    let (path, alias) = match tree.split_once(" as ") {
        Some((p, a)) => (p, Some(a.trim())),
        None => (tree, None),
    };
    let mut full = prefix.to_vec();
    full.extend(segments(path));
    if full.last().is_some_and(|s| s == "self") {
        full.pop();
    }
    if let Some(last) = full.last().cloned()
        && !path.trim().is_empty()
    {
        out.push((full, alias.unwrap_or(&last).to_string()));
    }
}

fn segments(path: &str) -> Vec<String> {
    path.split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn module_files(parent: &str, name: &str, attrs: &str) -> Vec<String> {
    let (dir, file) = parent.rsplit_once('/').unwrap_or(("", parent));
    if let Some(rest) = attrs.split("path").nth(1)
        && let Some(value) = rest.split('"').nth(1)
    {
        return vec![format!("{dir}/{value}")];
    }
    let base = if matches!(file, "lib.rs" | "main.rs" | "mod.rs") {
        dir.to_string()
    } else {
        format!("{dir}/{}", file.trim_end_matches(".rs"))
    };
    vec![format!("{base}/{name}.rs"), format!("{base}/{name}/mod.rs")]
}
