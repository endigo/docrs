mod lex;
mod rust;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use lex::Comment;
use rust::Rule;

const BASELINE: &str = "tools/lint/comment-baseline.txt";
const USAGE: &str = "usage: comment-lint [check | baseline | list [--all] [PATH...] | count]";

const CRATES: [(&str, &str, Rule); 4] = [
    (
        "crates/docrs/src/",
        "crates/docrs/src/lib.rs",
        Rule::PublicApi,
    ),
    ("crates/docrs-cli/src/", "", Rule::Clap),
    ("crates/docrs-compat/src/", "", Rule::Clap),
    ("crates/docrs-wasm/src/", "", Rule::Wasm),
];

const DIRECTIVES: [&str; 5] = ["noqa", "shellcheck ", "eslint", "@ts-", "type: ignore"];

struct Line {
    line: usize,
    text: String,
    allowed: bool,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = match args.first().map(String::as_str) {
        None | Some("check") => check(&root),
        Some("baseline") => rewrite_baseline(&root),
        Some("list") => list(&root, &args[1..]),
        Some("count") => count(&root),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

type Counts = BTreeMap<String, usize>;

fn check(root: &Path) -> Result<(), String> {
    let errors = mismatches(&read_baseline(root)?, &disallowed_counts(&scan_tree(root)?));
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn mismatches(baseline: &Counts, counts: &Counts) -> Vec<String> {
    let paths: BTreeSet<&String> = baseline.keys().chain(counts.keys()).collect();
    paths
        .into_iter()
        .filter_map(|path| {
            let now = counts.get(path).copied().unwrap_or(0);
            let allowed = baseline.get(path).copied().unwrap_or(0);
            let fix = match now.cmp(&allowed) {
                Ordering::Greater => {
                    format!("delete the new ones (`cargo run -p comment-lint -- list {path}`)")
                }
                Ordering::Less => {
                    "lower the baseline with `cargo run -p comment-lint -- baseline`".to_string()
                }
                Ordering::Equal => return None,
            };
            Some(format!(
                "{path}: {now} comment lines, baseline {allowed}; {fix}"
            ))
        })
        .collect()
}

fn rewrite_baseline(root: &Path) -> Result<(), String> {
    let text = new_baseline(&read_baseline(root)?, &disallowed_counts(&scan_tree(root)?))?;
    std::fs::write(root.join(BASELINE), text).map_err(|e| format!("{BASELINE}: {e}"))
}

fn new_baseline(baseline: &Counts, counts: &Counts) -> Result<String, String> {
    let raised = raised(baseline, counts);
    if raised.is_empty() {
        Ok(baseline_text(counts))
    } else {
        Err(format!(
            "the baseline only goes down; delete these comments first:\n{}",
            raised.join("\n")
        ))
    }
}

fn raised(baseline: &Counts, counts: &Counts) -> Vec<String> {
    counts
        .iter()
        .filter_map(|(path, &now)| {
            let allowed = baseline.get(path).copied().unwrap_or(0);
            (now > allowed).then(|| format!("{path}: {now} comment lines, baseline {allowed}"))
        })
        .collect()
}

fn baseline_text(counts: &Counts) -> String {
    counts
        .iter()
        .map(|(path, n)| format!("{path} {n}\n"))
        .collect()
}

fn list(root: &Path, args: &[String]) -> Result<(), String> {
    let all = args.iter().any(|a| a == "--all");
    let prefixes: Vec<&String> = args.iter().filter(|a| *a != "--all").collect();
    for (path, lines) in scan_tree(root)? {
        if !prefixes.is_empty() && !prefixes.iter().any(|p| path.starts_with(p.as_str())) {
            continue;
        }
        for line in lines.iter().filter(|l| all || !l.allowed) {
            let mark = if line.allowed { "allowed " } else { "" };
            println!("{path}:{}: {mark}{}", line.line, line.text);
        }
    }
    Ok(())
}

fn count(root: &Path) -> Result<(), String> {
    let tree = scan_tree(root)?;
    let all: usize = tree.values().map(Vec::len).sum();
    let disallowed: usize = disallowed_counts(&tree).values().sum();
    println!(
        "comment lines: {all}\nallowed: {}\ndisallowed: {disallowed}",
        all - disallowed
    );
    Ok(())
}

fn disallowed_counts(tree: &BTreeMap<String, Vec<Line>>) -> Counts {
    tree.iter()
        .map(|(path, lines)| (path.clone(), lines.iter().filter(|l| !l.allowed).count()))
        .filter(|(_, n)| *n > 0)
        .collect()
}

fn read_baseline(root: &Path) -> Result<Counts, String> {
    match std::fs::read_to_string(root.join(BASELINE)) {
        Ok(text) => parse_baseline(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Counts::new()),
        Err(e) => Err(format!("{BASELINE}: {e}")),
    }
}

fn parse_baseline(text: &str) -> Result<Counts, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (path, n) = l
                .rsplit_once(' ')
                .ok_or_else(|| format!("{BASELINE}: bad line {l:?}"))?;
            let n = n
                .parse()
                .map_err(|_| format!("{BASELINE}: bad count in {l:?}"))?;
            Ok((path.to_string(), n))
        })
        .collect()
}

fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let mut files: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|f| !f.is_empty() && in_scope(f) && root.join(f).is_file())
        .map(str::to_string)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

enum Language {
    Rust,
    CLike,
    Hash { python: bool },
}

fn language(path: &str) -> Option<Language> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if matches!(name, ".gitignore" | ".gitattributes") {
        return Some(Language::Hash { python: false });
    }
    match name.rsplit_once('.')?.1 {
        "rs" => Some(Language::Rust),
        "js" | "mjs" | "cjs" | "ts" | "swift" | "c" => Some(Language::CLike),
        "sh" | "toml" | "yml" | "yaml" => Some(Language::Hash { python: false }),
        "py" => Some(Language::Hash { python: true }),
        _ => None,
    }
}

fn in_scope(path: &str) -> bool {
    !path.contains("fixtures/")
}

fn scan_tree(root: &Path) -> Result<BTreeMap<String, Vec<Line>>, String> {
    let mut files = Vec::new();
    for path in tracked_files(root)? {
        if language(&path).is_some() {
            let text = read(&root.join(&path))?;
            files.push((path, text));
        }
    }
    Ok(scan_files(files))
}

fn scan_files(files: Vec<(String, String)>) -> BTreeMap<String, Vec<Line>> {
    let mut tree = BTreeMap::new();
    let mut crates: Vec<Vec<rust::Source>> = CRATES.iter().map(|_| Vec::new()).collect();
    for (path, text) in files {
        let Some(language) = language(&path) else {
            continue;
        };
        match language {
            Language::Rust => {
                let source = rust::read(path.clone(), &text);
                if generated(&source.comments) {
                    continue;
                }
                match CRATES.iter().position(|(dir, _, _)| path.starts_with(dir)) {
                    Some(k) => crates[k].push(source),
                    None => {
                        let flags = rust::allowed_alone(&source);
                        tree.insert(path, lines(&source.comments, &flags));
                    }
                }
            }
            Language::CLike => {
                let comments = lex::c_like(&text);
                let flags: Vec<bool> = comments.iter().map(directive).collect();
                tree.insert(path, lines(&comments, &flags));
            }
            Language::Hash { python } => {
                let comments = lex::hash(&text, python);
                let source_lines: Vec<&str> = text.lines().collect();
                let flags: Vec<bool> = (0..comments.len())
                    .map(|k| hash_allowed(&comments, k, &source_lines))
                    .collect();
                tree.insert(path, lines(&comments, &flags));
            }
        }
    }
    for ((_, root_file, rule), sources) in CRATES.iter().zip(&crates) {
        let flags = rust::allowed_lines(*rule, root_file, sources);
        for source in sources {
            tree.insert(
                source.path.clone(),
                lines(&source.comments, &flags[&source.path]),
            );
        }
    }
    tree.retain(|_, lines: &mut Vec<Line>| !lines.is_empty());
    tree
}

fn hash_allowed(comments: &[Comment], k: usize, source_lines: &[&str]) -> bool {
    let c = &comments[k];
    directive(c)
        || c.line == 1 && c.text.starts_with("#!")
        || c.trailing && source_lines.get(c.line - 1).is_some_and(|l| version_pin(l))
}

fn licence(comments: &[Comment], k: usize) -> bool {
    let header = comments
        .iter()
        .enumerate()
        .take_while(|(j, c)| c.line == j + 1 && !c.trailing)
        .count();
    k < header && comments[k].body().starts_with("SPDX-License-Identifier:")
}

fn read(path: &PathBuf) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

fn generated(comments: &[Comment]) -> bool {
    let header: String = comments
        .iter()
        .enumerate()
        .take_while(|(k, c)| c.line == k + 1)
        .map(|(_, c)| c.text.to_lowercase())
        .collect();
    header.contains("generated") && header.contains("do not edit")
}

fn directive(c: &Comment) -> bool {
    DIRECTIVES.iter().any(|d| c.body().starts_with(d))
}

fn version_pin(line: &str) -> bool {
    line.trim_start()
        .trim_start_matches("- ")
        .starts_with("uses:")
        && line.split('@').nth(1).is_some_and(|rest| {
            rest.len() > 40
                && rest
                    .get(..40)
                    .is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
        })
}

fn lines(comments: &[Comment], flags: &[bool]) -> Vec<Line> {
    comments
        .iter()
        .zip(flags)
        .enumerate()
        .flat_map(|(k, (c, &allowed))| {
            let allowed = allowed || licence(comments, k);
            (0..c.lines).map(move |k| Line {
                line: c.line + k,
                text: if k == 0 {
                    c.text.clone()
                } else {
                    String::new()
                },
                allowed,
            })
        })
        .collect()
}
