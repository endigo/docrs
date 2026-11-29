use std::collections::HashMap;

use super::props::{PPr, RPr, read_ppr, read_rpr};
use crate::wml::{w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

/// Word for Mac starts letters over past this many repeats and roman
/// numerals past [`MAX_ROMAN`] (measured).
const MAX_REPEATS: i64 = 30;
const MAX_ROMAN: i64 = i16::MAX as i64;

/// Characters read of a `w:lvlText` and kept of a list label; Word allows
/// 31 ([MS-OI29500] 17.9.11).
const MAX_LABEL: usize = 255;

pub(super) struct Level {
    format: String,
    text: String,
    start: i64,
    pub(super) ppr: PPr,
    pub(super) rpr: RPr,
    pub(super) suffix: String,
}

/// A `w:num`: its abstractNumId, level overrides and start overrides.
type Num = (String, HashMap<u8, Level>, HashMap<u8, i64>);

#[derive(Default)]
pub(super) struct Numbering {
    nums: HashMap<String, Num>,
    abstracts: HashMap<String, HashMap<u8, Level>>,
    counters: HashMap<String, [i64; 9]>,
}

fn capped(label: &str) -> String {
    label.chars().take(MAX_LABEL).collect()
}

fn read_level(tree: &XmlTree, lvl: NodeId) -> Level {
    let val = |name: &str| w_child(tree, lvl, name).and_then(|n| w_attr(tree, n, "val"));
    Level {
        format: val("numFmt").unwrap_or("decimal").to_string(),
        text: capped(val("lvlText").unwrap_or("")),
        start: val("start").and_then(|v| v.parse().ok()).unwrap_or(1),
        ppr: read_ppr(tree, w_child(tree, lvl, "pPr")),
        rpr: read_rpr(tree, w_child(tree, lvl, "rPr")),
        suffix: val("suff").unwrap_or("tab").to_string(),
    }
}

impl Numbering {
    pub(super) fn read(tree: Option<&XmlTree>) -> Numbering {
        let mut out = Numbering::default();
        let Some(tree) = tree else {
            return out;
        };
        let root = tree.root();
        for abs in w_children(tree, root, "abstractNum") {
            let Some(id) = w_attr(tree, abs, "abstractNumId") else {
                continue;
            };
            let mut levels = HashMap::new();
            for lvl in w_children(tree, abs, "lvl") {
                if let Some(ilvl) = w_attr(tree, lvl, "ilvl").and_then(|v| v.parse().ok()) {
                    levels.insert(ilvl, read_level(tree, lvl));
                }
            }
            out.abstracts.insert(id.to_string(), levels);
        }
        for num in w_children(tree, root, "num") {
            let Some(id) = w_attr(tree, num, "numId") else {
                continue;
            };
            let abs = w_child(tree, num, "abstractNumId")
                .and_then(|n| w_attr(tree, n, "val"))
                .unwrap_or("")
                .to_string();
            let mut levels = HashMap::new();
            let mut starts = HashMap::new();
            for o in w_children(tree, num, "lvlOverride") {
                let Some(ilvl) = w_attr(tree, o, "ilvl").and_then(|v| v.parse().ok()) else {
                    continue;
                };
                if let Some(start) = w_child(tree, o, "startOverride")
                    .and_then(|s| w_attr(tree, s, "val"))
                    .and_then(|v| v.parse().ok())
                {
                    starts.insert(ilvl, start);
                }
                if let Some(lvl) = w_child(tree, o, "lvl") {
                    levels.insert(ilvl, read_level(tree, lvl));
                }
            }
            out.nums.insert(id.to_string(), (abs, levels, starts));
        }
        out
    }

    pub(super) fn level(&self, num: &str, ilvl: u8) -> Option<&Level> {
        level_in(&self.nums, &self.abstracts, num, ilvl)
    }

    /// Advance the counters and return the label text.
    pub(super) fn label(&mut self, num: &str, ilvl: u8) -> Option<String> {
        let (abs, _, starts) = self.nums.get(num)?;
        let level = level_in(&self.nums, &self.abstracts, num, ilvl)?;
        let mut starts_by_level = [1i64; 9];
        for (i, slot) in starts_by_level.iter_mut().enumerate() {
            *slot = starts
                .get(&(i as u8))
                .copied()
                .or_else(|| level_in(&self.nums, &self.abstracts, num, i as u8).map(|l| l.start))
                .unwrap_or(1);
        }
        let counters = self.counters.entry(abs.clone()).or_insert_with(|| {
            let mut c = [0; 9];
            for (i, v) in c.iter_mut().enumerate() {
                *v = starts_by_level[i] - 1;
            }
            c
        });
        let level_index = usize::from(ilvl.min(8));
        counters[level_index] += 1;
        for deeper in level_index + 1..9 {
            counters[deeper] = starts_by_level[deeper] - 1;
        }
        let values = *counters;
        if level.format == "bullet" {
            return Some(level.text.clone());
        }
        let mut out = String::new();
        let mut chars = level.text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%'
                && let Some(d) = chars.peek().and_then(|d| d.to_digit(10))
            {
                chars.next();
                let index = (d as usize).saturating_sub(1).min(8);
                out.push_str(&format_number(values[index], &level.format));
                continue;
            }
            out.push(c);
        }
        Some(capped(&out))
    }
}

/// `Numbering::level` over the maps alone, so `label` can hold a level
/// while it advances the counters.
fn level_in<'a>(
    nums: &'a HashMap<String, Num>,
    abstracts: &'a HashMap<String, HashMap<u8, Level>>,
    num: &str,
    ilvl: u8,
) -> Option<&'a Level> {
    let (abs, overrides, _) = nums.get(num)?;
    overrides
        .get(&ilvl)
        .or_else(|| abstracts.get(abs).and_then(|levels| levels.get(&ilvl)))
}

fn format_number(value: i64, format: &str) -> String {
    match format {
        "lowerLetter" | "upperLetter" => {
            let n = (value.max(1) - 1) % (26 * MAX_REPEATS);
            let letter = (b'a' + (n % 26) as u8) as char;
            let s: String = std::iter::repeat_n(letter, (n / 26 + 1) as usize).collect();
            if format == "upperLetter" {
                s.to_uppercase()
            } else {
                s
            }
        }
        "lowerRoman" | "upperRoman" => {
            let s = roman(if value > MAX_ROMAN {
                (value - 1) % MAX_ROMAN + 1
            } else {
                value
            });
            if format == "upperRoman" {
                s.to_uppercase()
            } else {
                s
            }
        }
        "decimalZero" => format!("{value:02}"),
        "none" => String::new(),
        _ => value.to_string(),
    }
}

fn roman(mut value: i64) -> String {
    let table = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for (n, s) in table {
        while value >= n {
            out.push_str(s);
            value -= n;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{MAX_LABEL, Numbering, format_number};
    use crate::wml::W;

    fn numbering(format: &str, text: &str) -> Numbering {
        let xml = format!(
            r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="32767"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
        );
        Numbering::read(Some(&crate::xml::parse_str(&xml).unwrap()))
    }

    #[test]
    fn a_long_level_text_is_read_and_written_short() {
        let literal = "é".repeat(10_000);
        let placeholders = "%1".repeat(10_000);
        for (format, text) in [
            ("decimal", &literal),
            ("bullet", &literal),
            ("lowerRoman", &placeholders),
            ("none", &placeholders),
        ] {
            let mut list = numbering(format, text);
            let read = &list.level("1", 0).unwrap().text;
            assert_eq!(read.chars().count(), MAX_LABEL, "{format}");
            let label = list.label("1", 0).unwrap();
            assert!(label.chars().count() <= MAX_LABEL, "{format}");
        }
        let mut list = numbering("decimal", "Article %1.");
        assert_eq!(list.label("1", 0).unwrap(), "Article 32767.");
    }

    #[test]
    fn letters_and_roman_numerals_start_over_past_their_limits() {
        let z = "z".repeat(30);
        let longest = "m".repeat(32) + "dcclxvii";
        for (value, format, written) in [
            (-1, "lowerLetter", "a"),
            (0, "lowerLetter", "a"),
            (28, "upperLetter", "BB"),
            (780, "lowerLetter", z.as_str()),
            (781, "lowerLetter", "a"),
            (0, "lowerRoman", ""),
            (4000, "upperRoman", "MMMM"),
            (32767, "lowerRoman", longest.as_str()),
            (32768, "lowerRoman", "i"),
        ] {
            assert_eq!(format_number(value, format), written, "{value} {format}");
        }
    }

    #[test]
    fn a_huge_list_number_is_written_short() {
        for format in ["lowerLetter", "upperLetter", "lowerRoman", "upperRoman"] {
            for value in [i64::from(i32::MAX), i64::MAX] {
                let written = format_number(value, format);
                assert!(written.len() <= 64, "{format} {value}: {}", written.len());
            }
        }
    }
}
