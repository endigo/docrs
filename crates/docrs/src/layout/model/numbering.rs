use std::collections::{HashMap, HashSet};

use super::Align;
use super::colour::Palette;
use super::props::{PPr, RPr, read_ppr, read_rpr};
use crate::layout::fields::{MAX_REPEATS, roman};
use crate::wml::{w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

/// Word keeps `w:start` and `w:startOverride` at 0 or more; the schema's
/// type is a 32-bit integer.
const MAX_START: i64 = i32::MAX as i64;

pub(super) struct Level {
    format: String,
    text: String,
    start: i64,
    pub(super) ppr: PPr,
    pub(super) rpr: RPr,
    pub(super) suffix: String,
    pub(super) align: Align,
}

/// A `w:num`: its abstractNumId, level overrides and start overrides.
type Num = (String, HashMap<u8, Level>, HashMap<u8, i64>);

#[derive(Default)]
pub(super) struct Numbering {
    nums: HashMap<String, Num>,
    abstracts: HashMap<String, HashMap<u8, Level>>,
    counters: HashMap<String, [i64; 9]>,
    /// The `w:num`s used so far.
    used: HashSet<String>,
}

fn read_start(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().map(|v| v.clamp(0, MAX_START))
}

fn read_level(tree: &XmlTree, lvl: NodeId, palette: &Palette) -> Level {
    let val = |name: &str| w_child(tree, lvl, name).and_then(|n| w_attr(tree, n, "val"));
    Level {
        format: val("numFmt").unwrap_or("decimal").to_string(),
        text: val("lvlText").unwrap_or("").to_string(),
        start: val("start").and_then(read_start).unwrap_or(1),
        ppr: read_ppr(tree, w_child(tree, lvl, "pPr"), palette),
        rpr: read_rpr(tree, w_child(tree, lvl, "rPr"), palette),
        suffix: val("suff").unwrap_or("tab").to_string(),
        align: match val("lvlJc") {
            Some("center") => Align::Center,
            Some("right" | "end") => Align::Right,
            _ => Align::Left,
        },
    }
}

impl Numbering {
    pub(super) fn read(tree: Option<&XmlTree>, palette: &Palette) -> Numbering {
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
                    levels.insert(ilvl, read_level(tree, lvl, palette));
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
                    .and_then(read_start)
                {
                    starts.insert(ilvl, start);
                }
                if let Some(lvl) = w_child(tree, o, "lvl") {
                    levels.insert(ilvl, read_level(tree, lvl, palette));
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
        // On an instance's first use, the levels it overrides restart.
        if self.used.insert(num.to_string()) {
            for (level, start) in starts {
                if let Some(counter) = counters.get_mut(usize::from(*level)) {
                    *counter = start - 1;
                }
            }
        }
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
        Some(out)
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

/// Whether [`format_number`] writes `format` as asked; any other is
/// written in arabic digits.
#[cfg(feature = "pdf")]
pub(super) fn writes_format(format: &str) -> bool {
    matches!(
        format,
        "decimal"
            | "chicago"
            | "lowerLetter"
            | "upperLetter"
            | "lowerRoman"
            | "upperRoman"
            | "decimalZero"
            | "none"
    )
}

/// Roman numerals past 3999, and letters or note symbols past
/// [`MAX_REPEATS`] repeats, are written in arabic, so a label stays short.
pub(super) fn format_number(value: i64, format: &str) -> String {
    let text = match format {
        "chicago" => repeated(value, 4, |i| ['*', '\u{2020}', '\u{2021}', '\u{00A7}'][i]),
        "lowerLetter" => repeated(value, 26, letter),
        "upperLetter" => repeated(value, 26, letter).map(|s| s.to_uppercase()),
        "lowerRoman" => (value < 4000).then(|| roman(value)),
        "upperRoman" => (value < 4000).then(|| roman(value).to_uppercase()),
        "decimalZero" => Some(format!("{value:02}")),
        "none" => Some(String::new()),
        _ => None,
    };
    text.unwrap_or_else(|| value.to_string())
}

fn letter(index: usize) -> char {
    char::from(b'a' + index as u8)
}

/// The `value`th of `cycle` symbols, written once more each time round:
/// y, z, aa, bb.
fn repeated(value: i64, cycle: i64, symbol: impl Fn(usize) -> char) -> Option<String> {
    let n = value.max(1) - 1;
    let repeats = n / cycle + 1;
    (repeats <= MAX_REPEATS)
        .then(|| std::iter::repeat_n(symbol((n % cycle) as usize), repeats as usize).collect())
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn every_format_at_the_extremes_is_written_short() {
        let formats = [
            "decimal",
            "decimalZero",
            "lowerLetter",
            "upperLetter",
            "lowerRoman",
            "upperRoman",
            "chicago",
            "ordinal",
            "cardinalText",
            "ordinalText",
            "none",
        ];
        let extremes = [0, -1, i64::MIN, i32::MAX.into(), u32::MAX.into(), i64::MAX];
        for format in formats {
            for value in extremes {
                let written = format_number(value, format);
                assert!(written.chars().count() <= 32, "{format} {value}: {written}");
            }
        }
    }
}
