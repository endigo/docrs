use std::collections::BTreeSet;

use docrs::layout::LineRecord;
use docrs::{Document, View};
use serde::Serialize;

use crate::documents;
use crate::edit::{heading_level, squeeze};
use crate::failure::{Failure, Outcome};
use crate::fonts::Fonts;
use crate::render::Rendered;

#[derive(Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Info,
    Warn,
    Fail,
}

#[derive(Serialize, Debug)]
pub struct Check {
    pub check: &'static str,
    pub status: Status,
    pub message: String,
}

#[derive(Default)]
pub struct Expected {
    pub contains: Vec<String>,
    pub max_pages: Option<u32>,
}

#[derive(Serialize)]
pub struct Verdict {
    pub verdict: Status,
    pub pages: Option<u32>,
    pub checks: Vec<Check>,
}

#[derive(Default)]
struct Checks(Vec<Check>);

impl Checks {
    fn add(&mut self, check: &'static str, status: Status, message: impl Into<String>) {
        self.0.push(Check {
            check,
            status,
            message: message.into(),
        });
    }

    fn pass_or(&mut self, check: &'static str, problems: Vec<(Status, String)>, pass: &str) {
        if problems.is_empty() {
            self.add(check, Status::Pass, pass);
        }
        for (status, message) in problems {
            self.add(check, status, message);
        }
    }

    fn page_limit(&mut self, pages: u32, expected: &Expected) {
        if let Some(most) = expected.max_pages {
            let status = if pages > most {
                Status::Fail
            } else {
                Status::Pass
            };
            self.add(
                "page_limit",
                status,
                format!("{pages} pages, at most {most} wanted"),
            );
        }
    }

    fn verdict(self, pages: Option<u32>) -> Verdict {
        let worst = self.0.iter().map(|check| check.status).max();
        Verdict {
            verdict: worst
                .filter(|&status| status > Status::Info)
                .unwrap_or(Status::Pass),
            pages,
            checks: self.0,
        }
    }
}

pub fn docx(
    opened: Outcome<(Document, Vec<String>)>,
    expected: &Expected,
    fonts: &Fonts,
) -> Outcome<Verdict> {
    let mut checks = Checks::default();
    let (document, set_aside) = match opened {
        Ok(opened) => opened,
        Err(failure) => {
            checks.add("opens", Status::Fail, failure.message());
            return Ok(checks.verdict(None));
        }
    };
    checks.pass_or(
        "opens",
        set_aside
            .into_iter()
            .map(|item| (Status::Warn, item))
            .collect(),
        "the Word file is well formed",
    );
    let blocks = document.blocks(View::Current)?;
    let text = squeeze(
        &blocks
            .iter()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    headings(&mut checks, &document)?;
    let left: Vec<_> = leftovers(&text)
        .into_iter()
        .map(|found| (Status::Warn, format!("the text still holds {found}")))
        .collect();
    checks.pass_or("placeholders", left, "no placeholder text left");
    for wanted in &expected.contains {
        let found = text.contains(&squeeze(wanted));
        let (status, verb) = if found {
            (Status::Pass, "holds")
        } else {
            (Status::Fail, "does not hold")
        };
        checks.add(
            "contains",
            status,
            format!("the document {verb} {wanted:?}"),
        );
    }
    let drawn = match documents::draw(&document, fonts, false) {
        Ok(drawn) => drawn,
        Err(failure) => {
            checks.add("pdf", Status::Fail, failure.message());
            return Ok(checks.verdict(None));
        }
    };
    let warnings = drawn
        .report
        .warnings
        .iter()
        .map(|warning| {
            let status = if warning.code == "pdf_font_substituted" {
                Status::Info
            } else {
                Status::Warn
            };
            (status, format!("{}: {}", warning.code, warning.message))
        })
        .collect();
    checks.pass_or("pdf", warnings, "nothing is left out of the PDF");
    let pages = drawn.report.pages.unwrap_or(0);
    layout(
        &mut checks,
        pages,
        &documents::lines(&document, &drawn.fonts)?,
    );
    checks.page_limit(pages, expected);
    Ok(checks.verdict(Some(pages)))
}

pub fn pdf(rendered: Outcome<Rendered>, expected: &Expected) -> Verdict {
    let mut checks = Checks::default();
    let rendered = match rendered {
        Ok(rendered) => rendered,
        Err(failure) => {
            checks.add("opens", Status::Fail, failure.message());
            return checks.verdict(None);
        }
    };
    checks.add("opens", Status::Pass, "the PDF opens and its pages draw");
    let blank: Vec<_> = rendered
        .pages
        .iter()
        .filter(|page| page.blank)
        .map(|page| (Status::Warn, format!("page {} is blank", page.page)))
        .collect();
    checks.pass_or("layout", blank, "no blank page");
    if (rendered.pages.len() as u32) < rendered.total {
        checks.add(
            "layout",
            Status::Info,
            format!("only the first {} pages were drawn", rendered.pages.len()),
        );
    }
    if !expected.contains.is_empty() {
        checks.add(
            "contains",
            Status::Warn,
            "text is not read from a PDF; check the Word file it was made from",
        );
    }
    checks.page_limit(rendered.total, expected);
    checks.verdict(Some(rendered.total))
}

fn headings(checks: &mut Checks, document: &Document) -> Outcome<()> {
    let mut problems = Vec::new();
    let mut before = 0;
    for block in document.blocks(View::Current)? {
        let Some(level) = block.style_id.as_deref().and_then(heading_level) else {
            continue;
        };
        let text = block.text.trim();
        if text.is_empty() {
            problems.push((Status::Warn, format!("an empty level {level} heading")));
            continue;
        }
        if before > 0 && level > before + 1 {
            problems.push((
                Status::Warn,
                format!("{text:?} is a level {level} heading straight after level {before}"),
            ));
        }
        before = level;
    }
    checks.pass_or("headings", problems, "heading levels follow one another");
    Ok(())
}

fn layout(checks: &mut Checks, pages: u32, lines: &[LineRecord]) {
    let mut problems = Vec::new();
    let body = |page: u32| {
        lines
            .iter()
            .filter(move |line| line.page == page && line.story == "body")
    };
    for page in 1..=pages {
        if body(page).next().is_none() {
            problems.push((Status::Warn, format!("page {page} has no body text")));
        }
    }
    let last = body(pages).count();
    if pages > 1 && (1..=2).contains(&last) {
        problems.push((
            Status::Warn,
            format!("the last page holds only {last} line(s); tighten the text to save a page"),
        ));
    }
    let off: BTreeSet<u32> = lines
        .iter()
        .filter(|line| {
            line.x < -0.5
                || line.x + line.width > line.page_width + 0.5
                || line.y + line.height > line.page_height + 0.5
        })
        .map(|line| line.page)
        .collect();
    for page in off {
        problems.push((
            Status::Fail,
            format!("text runs off the edge of page {page}"),
        ));
    }
    checks.pass_or("layout", problems, "every page has text, inside its edges");
}

fn leftovers(text: &str) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once("{{") {
        let Some((field, next)) = after.split_once("}}") else {
            break;
        };
        found.insert(format!("{{{{{field}}}}}"));
        rest = next;
    }
    if text.to_lowercase().contains("lorem ipsum") {
        found.insert("lorem ipsum".to_string());
    }
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        if matches!(word, "TODO" | "TBD" | "FIXME") {
            found.insert(word.to_string());
        }
    }
    found.into_iter().collect()
}

pub fn expected(contains: Vec<String>, max_pages: Option<u32>) -> Outcome<Expected> {
    if contains.iter().any(|text| text.trim().is_empty()) {
        return Err(Failure::new(
            "empty_expectation",
            "must_contain holds an empty text",
        ));
    }
    Ok(Expected {
        contains,
        max_pages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftovers_are_whole_words_and_fields() {
        assert_eq!(
            leftovers("Dear {{Name}}, TODO: the TBDs. Lorem Ipsum dolor {{Name}} {{open"),
            ["TODO", "lorem ipsum", "{{Name}}"]
        );
        assert!(leftovers("Today we autodo nothing").is_empty());
    }

    #[test]
    fn headings_are_known_by_style() {
        assert_eq!(heading_level("Heading2"), Some(2));
        assert_eq!(heading_level("heading 3"), Some(3));
        assert_eq!(heading_level("HeadingNumbered"), None);
        assert_eq!(heading_level("Heading0"), None);
    }
}
