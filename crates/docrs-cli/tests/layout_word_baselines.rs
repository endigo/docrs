use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn docrs(args: &[&std::ffi::OsStr]) -> Result<Vec<u8>, String> {
    let out = Command::new(env!("CARGO_BIN_EXE_docrs"))
        .arg("--json")
        .args(args)
        .output()
        .map_err(|err| err.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!(
            "docrs {:?} failed: {}{}",
            args,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn convert(input: &Path, reference: &Path, out: &Path, flags: &[&str]) -> Result<(), String> {
    let mut args = vec![
        std::ffi::OsStr::new("from-markdown"),
        input.as_os_str(),
        std::ffi::OsStr::new("--reference"),
        reference.as_os_str(),
        std::ffi::OsStr::new("--out"),
        out.as_os_str(),
    ];
    args.extend(flags.iter().map(std::ffi::OsStr::new));
    docrs(&args).map(|_| ())
}

fn tsv(path: &Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("{}: {err}", path.display()))
        .lines()
        .skip(1)
        .filter(|line| !line.is_empty())
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect()
}

struct Fixture {
    case: String,
    docx: PathBuf,
    font: Option<PathBuf>,
}

fn fixtures(root: &Path, work: &Path) -> Vec<(Fixture, Result<(), String>)> {
    tsv(&root.join("tests/fixtures/pdf/cases.tsv"))
        .into_iter()
        .map(|row| {
            let [case, source, reference, font, options] = &row[..] else {
                panic!("tests/fixtures/pdf/cases.tsv: a row has five columns: {row:?}");
            };
            let flags: Vec<&str> = options.split(' ').filter(|o| *o != "-").collect();
            let fixture = Fixture {
                case: case.clone(),
                docx: work.join(format!("pdf-{case}.docx")),
                font: (font != "-").then(|| root.join(font)),
            };
            let converted = convert(
                &root.join(source),
                &root.join(reference),
                &fixture.docx,
                &flags,
            );
            (fixture, converted)
        })
        .collect()
}

const BASELINE_TOLERANCE: f64 = 0.3;

struct BaselineCheck {
    case: &'static str,
    matched: usize,
    within: f64,
}

const fn check(case: &'static str, matched: usize) -> BaselineCheck {
    BaselineCheck {
        case,
        matched,
        within: BASELINE_TOLERANCE,
    }
}

const BASELINE_CHECKS: [BaselineCheck; 10] = [
    check("memo-arial", 47),
    check("memo-times-new-roman", 44),
    check("memo-inter", 49),
    check("lists-arial", 24),
    check("cover-page", 12),
    check("memo-aptos", 46),
    check("stories-arial", 115),
    BaselineCheck {
        within: 0.65,
        ..check("table-times-new-roman", 15)
    },
    check("toc-arial", 151),
    check("toc-inter", 151),
];

fn letters(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

struct WordLine {
    page: u64,
    letters: String,
    baseline: f64,
}

fn word_lines(path: &Path) -> Vec<WordLine> {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|page| page["lines"].as_array().unwrap())
        .filter_map(|line| {
            Some(WordLine {
                page: line["page"].as_u64()?,
                letters: letters(line["text"].as_str()?),
                baseline: line["baseline"].as_f64()?,
            })
        })
        .collect()
}

fn laid_out_lines(fixture: &Fixture) -> Result<Vec<serde_json::Value>, String> {
    let mut args = vec![
        std::ffi::OsStr::new("layout"),
        fixture.docx.as_os_str(),
        std::ffi::OsStr::new("--lines"),
    ];
    if let Some(font) = &fixture.font {
        args.extend([std::ffi::OsStr::new("--font"), font.as_os_str()]);
    }
    let stdout = docrs(&args)?;
    String::from_utf8_lossy(&stdout)
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).map_err(|err| err.to_string()))
        .collect()
}

fn baseline_residuals(ours: &[serde_json::Value], word: &[WordLine]) -> Vec<f64> {
    let mut used = vec![false; word.len()];
    let mut residuals = Vec::new();
    for line in ours {
        let (Some(page), Some(text), Some(baseline)) = (
            line["page"].as_u64(),
            line["text"].as_str(),
            line["baseline"].as_f64(),
        ) else {
            continue;
        };
        let text = letters(text);
        if text.is_empty() {
            continue;
        }
        let whole = |w: &WordLine| w.letters.ends_with(&text) && w.letters.len() <= text.len() + 3;
        let nearest = word
            .iter()
            .enumerate()
            .filter(|(i, w)| {
                w.page == page && ((!used[*i] && whole(w)) || w.letters.starts_with(&text))
            })
            .min_by(|(_, a), (_, b)| {
                (a.baseline - baseline)
                    .abs()
                    .total_cmp(&(b.baseline - baseline).abs())
            });
        if let Some((i, w)) = nearest {
            used[i] = whole(w);
            residuals.push(baseline - w.baseline);
        }
    }
    residuals
}

#[test]
fn baselines_match_words() {
    let root = root();
    let work = tempfile::tempdir().unwrap();
    let mut failures = Vec::new();
    for (fixture, converted) in fixtures(&root, work.path()) {
        let case = fixture.case.as_str();
        let ours = match converted.and_then(|()| laid_out_lines(&fixture)) {
            Ok(ours) => ours,
            Err(err) => {
                failures.push(format!("{case}: {err}"));
                continue;
            }
        };
        let word = word_lines(&root.join(format!("tests/fixtures/pdf/{case}/word.lines.json")));
        let Some(expected) = BASELINE_CHECKS.iter().find(|c| c.case == case) else {
            failures.push(format!("{case}: not in BASELINE_CHECKS"));
            continue;
        };
        let residuals = baseline_residuals(&ours, &word);
        let worst = residuals
            .iter()
            .copied()
            .fold(0.0_f64, |a, r| a.max(r.abs()));
        println!(
            "{case}: {} lines matched, worst residual {worst:.2} pt",
            residuals.len()
        );
        if residuals.len() < expected.matched {
            failures.push(format!(
                "{case}: {} lines matched one of Word's, {} expected",
                residuals.len(),
                expected.matched
            ));
        }
        if worst > expected.within + 1e-9 {
            failures.push(format!(
                "{case}: a baseline {worst:.2} pt from Word's (allowed {})",
                expected.within
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
