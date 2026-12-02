use std::collections::{HashMap, HashSet};

use super::Align;
use super::colour::Palette;
use super::props::{PPr, RPr, read_ppr, read_rpr};
use crate::layout::fields::{MAX_REPEATS, roman};
use crate::wml::{W, w_attr, w_child, w_children};
use crate::xml::{NodeId, XmlTree};

/// Word for Mac writes a roman numeral in full up to here (measured).
const MAX_ROMAN: i64 = i16::MAX as i64;

/// Word keeps `w:start` and `w:startOverride` at 0 or more; the schema's
/// type is a 32-bit integer.
const MAX_START: i64 = i32::MAX as i64;

/// Characters read of a `w:lvlText` and kept of a list label; Word allows
/// 31 ([MS-OI29500] 17.9.11).
const MAX_LABEL: usize = 255;

/// Bytes of a `w:numId` or `w:abstractNumId` read. Both are numbers, and
/// each list item copies and hashes them.
const MAX_ID: usize = 255;

pub(super) fn list_id(value: &str) -> Option<&str> {
    (value.len() <= MAX_ID).then_some(value)
}

/// `w:suff`: what follows a list label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Suffix {
    Tab,
    Space,
    Nothing,
}

pub(super) struct Level {
    format: String,
    text: String,
    start: i64,
    /// Its paragraph and run properties; `None` when it has neither.
    pub(super) look: Option<Box<(PPr, RPr)>>,
    pub(super) suffix: Suffix,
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
    /// Some start is not the number written for it.
    pub(super) start_changed: bool,
}

fn read_start(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().map(|v| v.clamp(0, MAX_START))
}

fn capped(label: &str) -> String {
    label.chars().take(MAX_LABEL).collect()
}

fn read_level(tree: &XmlTree, lvl: NodeId, palette: &Palette) -> Level {
    let val = |name: &str| w_child(tree, lvl, name).and_then(|n| w_attr(tree, n, "val"));
    Level {
        format: val("numFmt").unwrap_or("decimal").to_string(),
        text: capped(val("lvlText").unwrap_or("")),
        start: val("start").and_then(read_start).unwrap_or(1),
        look: match (w_child(tree, lvl, "pPr"), w_child(tree, lvl, "rPr")) {
            (None, None) => None,
            (ppr, rpr) => Some(Box::new((
                read_ppr(tree, ppr, palette),
                read_rpr(tree, rpr, palette),
            ))),
        },
        suffix: match val("suff") {
            None | Some("tab") => Suffix::Tab,
            Some("space") => Suffix::Space,
            Some(_) => Suffix::Nothing,
        },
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
        out.start_changed = tree.descendants(root).any(|node| {
            (tree.is(node, W, "start") || tree.is(node, W, "startOverride"))
                && w_attr(tree, node, "val")
                    .is_some_and(|v| !v.parse().is_ok_and(|n| (0..=MAX_START).contains(&n)))
        });
        for abs in w_children(tree, root, "abstractNum") {
            let Some(id) = w_attr(tree, abs, "abstractNumId").and_then(list_id) else {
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
            let Some(id) = w_attr(tree, num, "numId").and_then(list_id) else {
                continue;
            };
            let abs = w_child(tree, num, "abstractNumId")
                .and_then(|n| w_attr(tree, n, "val"))
                .and_then(list_id)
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
                let mut value = values[index];
                // A level with no item yet is not the value 0 Word writes
                // empty: letters and symbols start at their first.
                if value < starts_by_level[index] {
                    match level.format.as_str() {
                        "chicago" | "lowerLetter" | "upperLetter" => value = value.max(1),
                        "lowerRoman" | "upperRoman" if value == 0 => continue,
                        _ => {}
                    }
                }
                out.push_str(&format_number(value, &level.format));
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

/// Word for Mac starts letters and note symbols over past [`MAX_REPEATS`]
/// repeats and roman numerals past [`MAX_ROMAN`]. It writes 0 as a space in
/// letters and roman numerals, and as nothing in symbols.
pub(super) fn format_number(value: i64, format: &str) -> String {
    match format {
        "lowerLetter" | "upperLetter" | "lowerRoman" | "upperRoman" if value == 0 => {
            " ".to_string()
        }
        "chicago" => repeated(value, 4, |i| ['*', '\u{2020}', '\u{2021}', '\u{00A7}'][i]),
        "lowerLetter" => repeated(value, 26, letter),
        "upperLetter" => repeated(value, 26, letter).to_uppercase(),
        "lowerRoman" => roman(wrapped(value, MAX_ROMAN)),
        "upperRoman" => roman(wrapped(value, MAX_ROMAN)).to_uppercase(),
        "decimalZero" => format!("{value:02}"),
        "none" => String::new(),
        _ => value.to_string(),
    }
}

/// `value` counted from 1 to `last` and over again; 0 for 0 and below.
fn wrapped(value: i64, last: i64) -> i64 {
    if value > 0 { (value - 1) % last + 1 } else { 0 }
}

fn letter(index: usize) -> char {
    char::from(b'a' + index as u8)
}

/// The `value`th of `cycle` symbols, written once more each time round:
/// y, z, aa, bb.
fn repeated(value: i64, cycle: i64, symbol: impl Fn(usize) -> char) -> String {
    let n = wrapped(value, cycle * MAX_REPEATS) - 1;
    if n < 0 {
        return String::new();
    }
    std::iter::repeat_n(symbol((n % cycle) as usize), (n / cycle + 1) as usize).collect()
}

#[cfg(test)]
mod tests {
    use super::{MAX_ID, MAX_LABEL, Numbering, format_number, read_ppr};
    use crate::layout::model::colour::Palette;
    use crate::wml::W;

    fn numbering(format: &str, text: &str) -> Numbering {
        let xml = format!(
            r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="32767"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
        );
        Numbering::read(
            Some(&crate::xml::parse_str(&xml).unwrap()),
            &Palette::default(),
        )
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
    fn a_long_list_id_is_not_read() {
        let long = "7".repeat(10_000);
        let xml = format!(
            r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="{long}"/><w:num w:numId="1"><w:abstractNumId w:val="{long}"/></w:num><w:num w:numId="{long}"/><w:pPr><w:numPr><w:numId w:val="{long}"/></w:numPr></w:pPr></w:numbering>"#
        );
        let tree = crate::xml::parse_str(&xml).unwrap();
        let list = Numbering::read(Some(&tree), &Palette::default());
        let ids = list
            .nums
            .iter()
            .flat_map(|(id, (abs, ..))| [id, abs])
            .chain(list.abstracts.keys());
        assert!(ids.clone().all(|id| id.len() <= MAX_ID));
        assert_eq!(ids.count(), 2);
        let ppr = crate::wml::w_child(&tree, tree.root(), "pPr");
        assert!(read_ppr(&tree, ppr, &Palette::default()).num.is_none());
    }

    #[test]
    fn letters_and_symbols_start_over_past_thirty_repeats() {
        let z = "z".repeat(30);
        for (value, written) in [(780, z.as_str()), (781, "a"), (782, "b"), (32767, "g")] {
            assert_eq!(format_number(value, "lowerLetter"), written, "{value}");
        }
        assert_eq!(format_number(781, "upperLetter"), "A");
        assert_eq!(format_number(100_000, "lowerLetter"), "d".repeat(7));
        let sections = "\u{a7}".repeat(30);
        for (value, written) in [(120, sections.as_str()), (121, "*"), (122, "\u{2020}")] {
            assert_eq!(format_number(value, "chicago"), written, "{value}");
        }
    }

    #[test]
    fn roman_numerals_run_to_32767_and_start_over() {
        let longest = "m".repeat(32) + "dcclxvii";
        for (value, written) in [
            (3999, "mmmcmxcix"),
            (4000, "mmmm"),
            (32767, longest.as_str()),
            (32768, "i"),
            (65535, "i"),
            (100_000, "mdcxcix"),
        ] {
            assert_eq!(format_number(value, "lowerRoman"), written, "{value}");
        }
        assert_eq!(format_number(4003, "upperRoman"), "MMMMIII");
    }

    #[test]
    fn zero_is_a_space_in_letters_and_roman_and_nothing_in_symbols() {
        for format in ["lowerLetter", "upperLetter", "lowerRoman", "upperRoman"] {
            assert_eq!(format_number(0, format), " ", "{format}");
        }
        assert_eq!(format_number(0, "chicago"), "");
        assert_eq!(format_number(0, "decimal"), "0");
        assert_eq!(format_number(100_000, "decimal"), "100000");
    }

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
                // The longest: 31888 in roman, 43 characters.
                assert!(written.len() <= 64, "{format} {value}: {written}");
                assert!(written.capacity() <= 128, "{format} {value}");
            }
        }
    }
}
