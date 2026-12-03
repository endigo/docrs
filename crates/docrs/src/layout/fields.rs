//! Fields layout shows with their current value: page numbers, page counts,
//! page references and document properties. Every other field shows the
//! result stored in the document; nothing is fetched or evaluated.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use super::flow::Placed;
use super::furniture::Pages;
use super::model::{Block, Model, Para, Piece, StoryId};
use crate::coreprops::{CoreProperty, read_core_properties};
use crate::fields::fieldcode;
use crate::package::rels::rt;
use crate::txn::Txn;
use crate::wml::{M, W, first_choice_children, w_attr, w_child};
use crate::xml::{NodeId, XmlTree};

const CUSTOM_PROPERTIES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties";

/// A field keeps its saved result where Word would compute it.
pub(crate) const FIELD_CACHED: &str = "pdf_field_cached";
/// A field switch layout does not apply.
pub(crate) const FIELD_SWITCH_IGNORED: &str = "pdf_field_switch_ignored";
/// A number written as Word was not measured writing it.
pub(crate) const FIELD_FORMAT_APPROXIMATED: &str = "pdf_field_format_approximated";

/// The most times a letter or note symbol is repeated (zz…z, 780).
pub(crate) const MAX_REPEATS: i64 = 30;
/// The subject of a page number past roman 3999 or letters 780.
pub(crate) const PAGE_NUMBER_PAST_FORMAT: &str = "page number past its format";
/// The subject of a page reference to a page numbered 0 in letters or roman
/// numerals.
pub(crate) const PAGE_ZERO_REFERENCE: &str = "page reference to page 0";
/// What Word for Mac writes for a number past its letters or roman
/// numerals (measured on `=` fields, modes 12 and 15), whatever the case
/// switch (unmeasured).
pub(crate) const PAST_FORMAT_TEXT: &str =
    "Error! Number cannot be represented in specified format.";
const MAX_LETTERS: i64 = 26 * MAX_REPEATS;
/// Word for Mac writes a roman numeral up to here, repeating M (measured).
pub(crate) const MAX_ROMAN: i64 = i16::MAX as i64;
/// Past this, and past letters, page numbers are written as Word writes `=`
/// fields: Word for Mac exports no PDF with pages numbered from past 780.
const MAX_PAGE_ROMAN_CLASSICAL: i64 = 3999;

/// How a page number is written (`\*` switches, `w:pgNumType w:fmt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum NumberFormat {
    /// The section's format for a page number, else arabic.
    #[default]
    Section,
    Arabic,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
    /// `- 1 -`.
    NumberInDash,
    /// At least two digits: `01`.
    DecimalZero,
}

impl NumberFormat {
    /// `w:pgNumType w:fmt`; `None` for a format layout does not write
    /// (words, ordinals, other scripts), which it writes in arabic.
    pub(crate) fn of_section(fmt: Option<&str>) -> Option<NumberFormat> {
        Some(match fmt {
            None | Some("decimal") => NumberFormat::Arabic,
            Some("lowerRoman") => NumberFormat::LowerRoman,
            Some("upperRoman") => NumberFormat::UpperRoman,
            Some("lowerLetter") => NumberFormat::LowerLetter,
            Some("upperLetter") => NumberFormat::UpperLetter,
            Some("numberInDash") => NumberFormat::NumberInDash,
            Some("decimalZero") => NumberFormat::DecimalZero,
            Some(_) => return None,
        })
    }

    /// A `\*` switch's format; `Err` for a number format layout does not
    /// write, `Ok(None)` for a text one (case, `MERGEFORMAT`).
    fn of_switch(value: &str) -> Result<Option<NumberFormat>, ()> {
        Ok(Some(match value {
            "roman" => NumberFormat::LowerRoman,
            "ROMAN" => NumberFormat::UpperRoman,
            "alphabetic" => NumberFormat::LowerLetter,
            "ALPHABETIC" => NumberFormat::UpperLetter,
            _ if value.eq_ignore_ascii_case("arabic") => NumberFormat::Arabic,
            _ if ["mergeformat", "charformat"]
                .iter()
                .any(|text| value.eq_ignore_ascii_case(text)) =>
            {
                return Ok(None);
            }
            _ => return Err(()),
        }))
    }

    fn or(self, fallback: NumberFormat) -> NumberFormat {
        if self == NumberFormat::Section {
            fallback
        } else {
            self
        }
    }

    /// Whether Word was not measured writing page number `n` in this format.
    fn is_past(self, n: i64) -> bool {
        match self {
            NumberFormat::LowerRoman | NumberFormat::UpperRoman => n > MAX_PAGE_ROMAN_CLASSICAL,
            NumberFormat::LowerLetter | NumberFormat::UpperLetter => n > MAX_LETTERS,
            _ => false,
        }
    }

    fn is_letters_or_roman(self) -> bool {
        matches!(
            self,
            NumberFormat::LowerRoman
                | NumberFormat::UpperRoman
                | NumberFormat::LowerLetter
                | NumberFormat::UpperLetter
        )
    }

    /// Letters and numerals write 0 as a space and numbers past them as
    /// [`PAST_FORMAT_TEXT`], as Word does; negative numbers in arabic.
    pub(crate) fn write(self, n: i64) -> String {
        match self {
            _ if n == 0 && self.is_letters_or_roman() => " ".to_string(),
            NumberFormat::LowerRoman | NumberFormat::UpperRoman if n > MAX_ROMAN => {
                PAST_FORMAT_TEXT.to_string()
            }
            NumberFormat::LowerLetter | NumberFormat::UpperLetter if n > MAX_LETTERS => {
                PAST_FORMAT_TEXT.to_string()
            }
            // Past 3999, Word repeats m: 4000 is mmmm.
            NumberFormat::LowerRoman | NumberFormat::UpperRoman if n > 0 => {
                let roman = roman(n);
                if self == NumberFormat::UpperRoman {
                    roman.to_uppercase()
                } else {
                    roman
                }
            }
            NumberFormat::LowerLetter | NumberFormat::UpperLetter if n > 0 => {
                let base = if self == NumberFormat::UpperLetter {
                    b'A'
                } else {
                    b'a'
                };
                // Word repeats the letter: y, z, aa, bb.
                let letter = char::from(base + ((n - 1) % 26) as u8);
                std::iter::repeat_n(letter, ((n - 1) / 26 + 1) as usize).collect()
            }
            NumberFormat::NumberInDash => format!("- {n} -"),
            NumberFormat::DecimalZero if (0..10).contains(&n) => format!("0{n}"),
            _ => n.to_string(),
        }
    }
}

/// A `\\*` case switch, applied to the value as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Case {
    #[default]
    AsIs,
    Upper,
    Lower,
    /// The first word's first letter.
    FirstCap,
    /// Title case, as [`Case::apply`] has it.
    Caps,
}

impl Case {
    fn of_switch(value: &str) -> Option<Case> {
        let is = |name: &str| value.eq_ignore_ascii_case(name);
        Some(if is("upper") {
            Case::Upper
        } else if is("lower") {
            Case::Lower
        } else if is("firstcap") {
            Case::FirstCap
        } else if is("caps") {
            Case::Caps
        } else {
            return None;
        })
    }

    pub(crate) fn apply(self, text: String) -> String {
        match self {
            Case::AsIs => text,
            Case::Upper => text.to_uppercase(),
            Case::Lower => text.to_lowercase(),
            Case::FirstCap => {
                let (space, rest) = text.split_at(text.len() - text.trim_start().len());
                let mut chars = rest.chars();
                let first = chars.next().into_iter().flat_map(char::to_uppercase);
                space.chars().chain(first).chain(chars).collect()
            }
            // Word title-cases an all-capitals value; in any other it does
            // so only to the words starting in lower case.
            Case::Caps => {
                let shouted = all_capitals(&text);
                text.split_inclusive(char::is_whitespace)
                    .map(|word| title_case(word, shouted))
                    .collect()
            }
        }
    }

    /// Whether Word may write `text` otherwise than [`Case::apply`] does:
    /// a character whose other case is several (`ß`), a word starting with
    /// punctuation or a digit and holding letters, or for `Caps` a word
    /// [`unmeasured_caps`] names.
    fn uncertain(self, text: &str) -> bool {
        match self {
            Case::AsIs => false,
            Case::Upper => text.chars().any(|ch| ch.to_uppercase().count() > 1),
            Case::Lower => text.chars().any(|ch| ch.to_lowercase().count() > 1),
            Case::FirstCap => text.split_whitespace().next().is_some_and(|word| {
                let mut chars = word.chars();
                chars.next().is_some_and(|first| {
                    if first.is_alphabetic() {
                        first.to_uppercase().count() > 1
                    } else {
                        chars.any(char::is_alphabetic)
                    }
                })
            }),
            Case::Caps => {
                let shouted = all_capitals(text);
                text.split_whitespace()
                    .any(|word| unmeasured_caps(word, shouted))
            }
        }
    }
}

fn all_capitals(text: &str) -> bool {
    !text.chars().any(char::is_lowercase)
}

/// `word` as `Caps` writes it in a value that is all capitals or not.
fn title_case(word: &str, shouted: bool) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() && (shouted || first.is_lowercase()) => first
            .to_uppercase()
            .chain(chars.as_str().to_lowercase().chars())
            .collect(),
        _ => word.to_string(),
    }
}

/// Whether Word was not measured on `Caps` for `word`: it starts with
/// punctuation or a digit and holds letters, changes length in the other
/// case, or has a letter `Caps` may or may not capitalise after a hyphen
/// or the like. Measured are `o'neil` (`O'neil`) and, left as written,
/// `JEAN-PAUL`.
fn unmeasured_caps(word: &str, shouted: bool) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_alphabetic() {
        return chars.any(char::is_alphabetic);
    }
    let rewritten = shouted || first.is_lowercase();
    if rewritten
        && (first.to_uppercase().count() > 1
            || chars.clone().any(|ch| ch.to_lowercase().count() > 1))
    {
        return true;
    }
    let mut previous = first;
    chars.any(|ch| {
        let after = std::mem::replace(&mut previous, ch);
        let apostrophe = after == '\'' && !shouted;
        let in_question = if rewritten {
            ch.is_alphabetic()
        } else {
            ch.is_lowercase()
        };
        !after.is_alphabetic() && !apostrophe && in_question
    })
}

pub(crate) fn roman(mut n: i64) -> String {
    const DIGITS: [(i64, &str); 13] = [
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
    for (value, digits) in DIGITS {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    out
}

/// A field whose value layout computes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FieldKind {
    Page(NumberFormat),
    NumPages(NumberFormat),
    SectionPages(NumberFormat),
    PageRef {
        bookmark: String,
        format: NumberFormat,
    },
    /// A document property, read when the model is built.
    Text(Arc<str>),
}

/// A field instruction read: its kind when layout computes it, the case
/// its value is written in, and the warnings it gives with their subjects.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Instruction {
    pub kind: Option<FieldKind>,
    pub case: Case,
    pub warnings: Vec<(&'static str, &'static str)>,
}

/// An instruction's words: quoted operands as written, and unquoted ones
/// split before each switch, so `PAGE\\*roman` reads as `PAGE \\* roman`.
fn words(code: &str) -> Option<Vec<(String, bool)>> {
    let mut out = Vec::new();
    for token in fieldcode::tokens(code).ok()? {
        if token.quoted {
            out.push((token.value, true));
            continue;
        }
        let mut rest = token.value.as_str();
        while !rest.is_empty() {
            let end = match rest.strip_prefix('\\') {
                Some(after) => 1 + after.chars().next().map_or(0, char::len_utf8),
                None => rest.find('\\').unwrap_or(rest.len()),
            };
            out.push((rest[..end].to_string(), false));
            rest = &rest[end..];
        }
    }
    Some(out)
}

/// Whether `code` has a `\* MERGEFORMAT` switch.
pub(crate) fn merge_format(code: &str) -> bool {
    words(code).is_some_and(|words| {
        words.windows(2).any(|pair| {
            !pair[0].1 && pair[0].0 == "\\*" && pair[1].0.eq_ignore_ascii_case("MERGEFORMAT")
        })
    })
}

/// The command of `code`, upper-cased, when its first word is one.
fn command(words: &[(String, bool)]) -> Option<String> {
    words
        .first()
        .filter(|(_, quoted)| !quoted)
        .map(|(word, _)| word.to_ascii_uppercase())
}

/// Reads `instruction` (a `w:instrText` run's text or `w:fldSimple`'s
/// `w:instr`).
pub(crate) fn instruction(code: &str, properties: &Properties) -> Instruction {
    let Some(words) = words(code) else {
        return Instruction::default();
    };
    let Some(command) = command(&words) else {
        return Instruction::default();
    };
    let mut format = NumberFormat::Section;
    let mut case = Case::AsIs;
    let mut operands = Vec::new();
    let mut warnings = Vec::new();
    // What a document property's text is not formatted by: a number format
    // or picture, a date picture, a second case, or another switch.
    let (mut unformatted, mut unread) = (false, false);
    let mut rest = words[1..].iter();
    while let Some((word, quoted)) = rest.next() {
        if *quoted || !word.starts_with('\\') {
            operands.push(word.as_str());
            continue;
        }
        match word.as_str() {
            "\\*" => {
                let Some((value, _)) = rest.next() else {
                    continue;
                };
                if let Some(switch) = Case::of_switch(value) {
                    unformatted |= case != Case::AsIs && case != switch;
                    case = switch;
                    continue;
                }
                let number = NumberFormat::of_switch(value);
                unformatted |= number != Ok(None);
                match number {
                    Ok(Some(f)) => format = f,
                    Err(()) => {
                        format = NumberFormat::Arabic;
                        warnings.push((FIELD_FORMAT_APPROXIMATED, "page field"));
                    }
                    Ok(None) => {}
                }
            }
            "\\#" => {
                rest.next();
                unformatted = true;
                warnings.push((FIELD_FORMAT_APPROXIMATED, "page field"));
            }
            "\\@" => {
                rest.next();
                unformatted = true;
            }
            s if s.eq_ignore_ascii_case("\\p") => {
                unread = true;
                warnings.push((FIELD_SWITCH_IGNORED, "page reference"))
            }
            _ => unread = true,
        }
    }
    let kind = match (command.as_str(), operands.as_slice()) {
        ("PAGE", []) => FieldKind::Page(format),
        ("NUMPAGES", []) => FieldKind::NumPages(format),
        ("SECTIONPAGES", []) => FieldKind::SectionPages(format),
        ("PAGEREF", [bookmark, ..]) => FieldKind::PageRef {
            bookmark: bookmark.to_string(),
            format,
        },
        ("DATE" | "TIME" | "PRINTDATE", _) => {
            return Instruction {
                warnings: cached(&command)
                    .map(|s| (FIELD_CACHED, s))
                    .into_iter()
                    .collect(),
                ..Instruction::default()
            };
        }
        // With an operand, these set the property instead.
        ("TITLE" | "AUTHOR" | "SUBJECT" | "KEYWORDS", []) => {
            match properties.get(&command.to_ascii_lowercase()) {
                Some(value) => FieldKind::Text(value.clone()),
                None => return Instruction::default(),
            }
        }
        ("DOCPROPERTY", [name, ..]) => match properties.get(&name.to_lowercase()) {
            Some(value) => FieldKind::Text(value.clone()),
            None => return Instruction::default(),
        },
        _ => return Instruction::default(),
    };
    // Word lowering a page number's capitals is unmeasured.
    if case == Case::Caps && !matches!(kind, FieldKind::Text(_)) {
        case = Case::FirstCap;
    }
    if let FieldKind::Text(value) = &kind {
        // The switches above are read as a page number's.
        warnings.clear();
        if unformatted || case.uncertain(value) {
            warnings.push((FIELD_FORMAT_APPROXIMATED, PROPERTY));
        }
        if unread {
            warnings.push((FIELD_SWITCH_IGNORED, PROPERTY));
        }
    }
    Instruction {
        kind: Some(kind),
        case,
        warnings,
    }
}

/// The page, date, merge and picture fields a PDF shows as saved when
/// layout does not compute them, as subjects.
fn cached(command: &str) -> Option<&'static str> {
    [
        "PAGE",
        "NUMPAGES",
        "SECTIONPAGES",
        "PAGEREF",
        "DATE",
        "TIME",
        "PRINTDATE",
        "MERGEFIELD",
        "INCLUDEPICTURE",
    ]
    .into_iter()
    .find(|known| *known == command)
}

/// Whether the field begun by `node` (`w:fldChar` or `w:fldSimple`) is
/// locked; [`lock_holds`] says whether that keeps its result.
pub(crate) fn locked(tree: &crate::xml::XmlTree, node: NodeId) -> bool {
    crate::wml::w_attr(tree, node, "fldLock").is_some_and(crate::styles::on_off)
}

/// Whether a locked field of `code` in a `story` ([`StoryId::kind`]) keeps
/// its result. Word for Mac updates only PAGE and NUMPAGES in headers and
/// footers though locked.
pub(crate) fn lock_holds(code: &str, story: &str) -> bool {
    let updated = matches!(
        instruction(code, &Properties::new()).kind,
        Some(FieldKind::Page(_) | FieldKind::NumPages(_))
    );
    !(updated && matches!(story, "header" | "footer"))
}

/// The property fields Word for Mac's PDF export leaves as saved in the body
/// and in footnotes, showing nothing for one with no saved result, while it
/// updates them in headers and footers. The fields [`Unmeasured`] names show
/// the current property, with a warning; endnotes follow footnotes,
/// unmeasured.
const SAVED_IN_BODY: [&str; 5] = ["TITLE", "SUBJECT", "AUTHOR", "KEYWORDS", "DOCPROPERTY"];

/// Whether a PDF shows the saved result of the field of `code` in a `story`
/// though layout reads its property.
pub(crate) fn saved_in_body(code: &str, story: &str, properties: &Properties) -> bool {
    matches!(story, "body" | "footnotes" | "endnotes")
        && words(code)
            .and_then(|words| command(&words))
            .is_some_and(|command| SAVED_IN_BODY.contains(&command.as_str()))
        && matches!(instruction(code, properties).kind, Some(FieldKind::Text(_)))
}

/// The subject of a body property field that shows the current property
/// because Word's result for it was not measured.
pub(crate) const UNMEASURED_PROPERTY: &str = "unmeasured document property";

/// Which of the body's fields Word was not measured on: one marked
/// `w:dirty`, any in a document with `w:updateFields`, and one whose saved
/// result is empty.
#[derive(Debug, Default)]
pub(crate) struct Unmeasured {
    update_all: bool,
    /// Found reading on from the field's beginning: an empty result, or
    /// `w:dirty` on a later mark.
    marked: HashSet<NodeId>,
}

impl Unmeasured {
    pub(crate) fn read(body: &XmlTree, settings: Option<&XmlTree>) -> Unmeasured {
        let update_all = settings.is_some_and(|s| {
            w_child(s, s.root(), "updateFields")
                .is_some_and(|n| w_attr(s, n, "val").is_none_or(crate::styles::on_off))
        });
        let mut marked = HashSet::new();
        mark_fields(body, body.root(), &mut Vec::new(), &mut marked);
        Unmeasured { update_all, marked }
    }

    /// Of the field begun by `node` (`w:fldChar` or `w:fldSimple`); `body`:
    /// in the tree read, else the marks found reading on are not known.
    pub(crate) fn holds(&self, tree: &XmlTree, node: NodeId, body: bool) -> bool {
        self.update_all || body && self.marked.contains(&node) || dirty(tree, node)
    }
}

fn dirty(tree: &XmlTree, mark: NodeId) -> bool {
    w_attr(tree, mark, "dirty").is_some_and(crate::styles::on_off)
}

/// A complex field open in [`mark_fields`].
struct Open {
    begin: NodeId,
    separated: bool,
    shown: bool,
}

/// Something a result can show: it is in every field whose result is open.
fn shows_something(open: &mut [Open]) {
    for field in open.iter_mut().filter(|f| f.separated) {
        field.shown = true;
    }
}

/// Adds to `marked` the fields under `node` whose saved result shows nothing
/// (a field without a `separate` has none), and those dirty on a later mark.
fn mark_fields(tree: &XmlTree, node: NodeId, open: &mut Vec<Open>, marked: &mut HashSet<NodeId>) {
    for child in first_choice_children(tree, node) {
        if tree.is(child, M, "t") {
            shows_something(open);
        }
        if tree.ns_uri(child) != Some(W) {
            mark_fields(tree, child, open, marked);
            continue;
        }
        match tree.local_name(child).unwrap_or("") {
            "del" | "moveFrom" | "pPr" | "rPr" | "instrText" => {}
            "fldSimple" => {
                shows_something(open);
                open.push(Open {
                    begin: child,
                    separated: true,
                    shown: false,
                });
                mark_fields(tree, child, open, marked);
                if open.pop().is_some_and(|f| !f.shown) {
                    marked.insert(child);
                }
            }
            "fldChar" => match w_attr(tree, child, "fldCharType") {
                Some("begin") => {
                    shows_something(open);
                    open.push(Open {
                        begin: child,
                        separated: false,
                        shown: false,
                    });
                }
                Some("separate") => {
                    if let Some(field) = open.last_mut() {
                        field.separated = true;
                        if dirty(tree, child) {
                            marked.insert(field.begin);
                        }
                    }
                }
                Some("end") => {
                    if let Some(field) = open.pop()
                        && (field.separated && !field.shown || dirty(tree, child))
                    {
                        marked.insert(field.begin);
                    }
                }
                _ => {}
            },
            "t" => {
                if !tree.text_content(child).is_empty() {
                    shows_something(open);
                }
            }
            "tab" | "ptab" | "br" | "cr" | "sym" | "noBreakHyphen" | "softHyphen" | "pgNum"
            | "drawing" | "pict" | "object" | "footnoteReference" | "endnoteReference" => {
                shows_something(open)
            }
            _ => mark_fields(tree, child, open, marked),
        }
    }
}

/// How a PDF shows a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shown {
    /// Computed from the PDF's pages (a page reference once its bookmark
    /// is placed).
    Computed,
    /// A document property's current value.
    Property(Arc<str>),
    /// Its saved result, though Word would compute it: the subject.
    Cached(&'static str),
    /// Its saved result; the PDF engine does not draw it yet.
    Other,
}

/// How a PDF shows the field with instruction `code`, as layout reads it.
#[cfg_attr(
    not(feature = "pdf"),
    allow(dead_code, reason = "the PDF preflight asks")
)]
pub(crate) fn shown(code: &str, properties: &Properties) -> Shown {
    match instruction(code, properties).kind {
        Some(FieldKind::Text(value)) => return Shown::Property(value),
        Some(_) => return Shown::Computed,
        None => {}
    }
    let command = code
        .split(|c: char| c.is_whitespace() || c == '\\')
        .find(|word| !word.is_empty())
        .unwrap_or("")
        .to_ascii_uppercase();
    let property = PROPERTY_FIELDS
        .contains(&command.as_str())
        .then_some(PROPERTY);
    cached(&command)
        .or(property)
        .map_or(Shown::Other, Shown::Cached)
}

/// The subject of a property field layout cannot compute: a property the
/// document lacks or not written as text, or a field that sets one.
pub(crate) const PROPERTY: &str = "document property";

const PROPERTY_FIELDS: [&str; 5] = ["TITLE", "AUTHOR", "SUBJECT", "KEYWORDS", "DOCPROPERTY"];

/// The names `DOCPROPERTY` reads a built-in property by, which a custom
/// property of the same name does not stand for.
const BUILT_IN: [&str; 26] = [
    "author",
    "bytes",
    "category",
    "characters",
    "characterswithspaces",
    "comments",
    "company",
    "createtime",
    "hyperlinkbase",
    "keywords",
    "lastprinted",
    "lastsavedby",
    "lastsavedtime",
    "lines",
    "manager",
    "nameofapplication",
    "odmadocid",
    "pages",
    "paragraphs",
    "revisionnumber",
    "security",
    "subject",
    "template",
    "title",
    "totaleditingtime",
    "words",
];

/// Document properties by lower-cased name: the core properties under
/// their field names, then the custom ones not named as a built-in one.
pub(crate) type Properties = HashMap<String, Arc<str>>;

/// A longer property is not read, so its fields keep their saved results.
const MAX_PROPERTY_BYTES: usize = 4096;

pub(crate) fn properties(txn: &Txn<'_>) -> crate::Result<Properties> {
    let mut out = Properties::new();
    if let Some(tree) = related(txn, rt::CORE_PROPERTIES)? {
        let core = read_core_properties(tree, None);
        for (name, property) in [
            ("title", CoreProperty::Title),
            ("author", CoreProperty::Author),
            ("subject", CoreProperty::Subject),
            ("keywords", CoreProperty::Keywords),
            ("comments", CoreProperty::Comments),
            ("category", CoreProperty::Category),
            ("lastsavedby", CoreProperty::LastModifiedBy),
        ] {
            out.insert(name.to_string(), on_one_line(core.text(property)).into());
        }
    }
    if let Some(tree) = related(txn, CUSTOM_PROPERTIES)? {
        // Word formats dates, booleans and the like; only text and numbers
        // are shown as written.
        const PLAIN: &[&str] = &[
            "lpwstr", "lpstr", "bstr", "i1", "i2", "i4", "i8", "int", "ui1", "ui2", "ui4", "ui8",
            "uint", "r4", "r8", "decimal",
        ];
        for property in tree.child_elements(tree.root()) {
            let plain = tree
                .child_elements(property)
                .next()
                .and_then(|value| tree.local_name(value))
                .is_some_and(|kind| PLAIN.contains(&kind));
            let name = tree.attr(property, None, "name").map(str::to_lowercase);
            if let Some(name) = name.filter(|n| plain && !BUILT_IN.contains(&n.as_str())) {
                out.entry(name)
                    .or_insert_with(|| on_one_line(&tree.text_content(property)).into());
            }
        }
    }
    out.retain(|_, value| value.len() <= MAX_PROPERTY_BYTES);
    Ok(out)
}

/// A property's value as a field shows it: no line breaks or other
/// controls.
fn on_one_line(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect()
}

fn related<'t>(txn: &'t Txn<'_>, rel: &str) -> crate::Result<Option<&'t crate::xml::XmlTree>> {
    use super::model::readable;
    let Some(part) = readable(txn.part_related_by("/", rel))?.flatten() else {
        return Ok(None);
    };
    readable(txn.tree(&part))
}

/// A live field's result in its paragraph, and the pen that writes it.
#[derive(Debug, Clone)]
pub(crate) struct FieldSpan {
    pub kind: FieldKind,
    pub case: Case,
    pub pieces: Range<u32>,
    pub pen: super::model::FieldPen,
}

impl FieldSpan {
    /// Every character the value can show, as its case writes it; a page
    /// number in its section's format may show any of `sections`'. A
    /// property's value is shown already, so it has none here.
    #[cfg(feature = "pdf")]
    pub(crate) fn value_chars(&self, sections: &[NumberFormat]) -> Vec<char> {
        let format = match &self.kind {
            FieldKind::Page(format)
            | FieldKind::NumPages(format)
            | FieldKind::SectionPages(format)
            | FieldKind::PageRef { format, .. } => *format,
            FieldKind::Text(_) => return Vec::new(),
        };
        let formats: Vec<NumberFormat> = if format == NumberFormat::Section {
            sections.to_vec()
        } else {
            vec![format]
        };
        // Arabic digits for every format: each writes some numbers in arabic.
        let mut chars: Vec<char> = ('0'..='9').collect();
        for format in formats {
            // 0 is written as a space. Word's error text past the format is
            // decided where it is drawn.
            if format.is_letters_or_roman() {
                chars.push(' ');
            }
            match format {
                NumberFormat::LowerRoman => chars.extend("ivxlcdm".chars()),
                NumberFormat::UpperRoman => chars.extend("IVXLCDM".chars()),
                NumberFormat::LowerLetter => chars.extend('a'..='z'),
                NumberFormat::UpperLetter => chars.extend('A'..='Z'),
                NumberFormat::NumberInDash => chars.extend(['-', ' ']),
                _ => {}
            }
        }
        let mut chars: Vec<char> = match self.case {
            Case::AsIs => chars,
            Case::Upper => chars.iter().flat_map(|c| c.to_uppercase()).collect(),
            Case::Lower => chars.iter().flat_map(|c| c.to_lowercase()).collect(),
            Case::FirstCap | Case::Caps => chars
                .iter()
                .flat_map(|c| std::iter::once(*c).chain(c.to_uppercase()))
                .collect(),
        };
        chars.sort_unstable();
        chars.dedup();
        chars
    }
}

/// The page a value is computed for: its shown number, its section's
/// format and its section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Number {
    pub shown: i64,
    pub format: NumberFormat,
    pub section: usize,
}

impl Number {
    pub(crate) fn write(self, format: NumberFormat) -> String {
        format.or(self.format).write(self.shown)
    }
}

/// What the previous pass found; empty before the first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Values {
    pub pages: Option<u32>,
    pub section_pages: Vec<u32>,
    pub bookmarks: HashMap<String, Number>,
    /// The pages of each body paragraph holding a page field: each line's
    /// first piece and its page, in order.
    pub paragraphs: HashMap<NodeId, Vec<(u32, Number)>>,
}

/// The page of each line of the body's paragraphs: the line's first piece
/// and its physical page, in order.
pub(crate) type LinePages = HashMap<NodeId, Vec<(u32, u32)>>;

/// The entry of the line holding piece `at`: the last starting at or
/// before it, else the first.
pub(crate) fn line_at<T: Copy>(lines: &[(u32, T)], at: u32) -> Option<T> {
    let holding = lines.partition_point(|(start, _)| *start <= at);
    lines.get(holding.saturating_sub(1)).map(|(_, page)| *page)
}

impl Values {
    /// What a pass gave: its page count and numbers, each bookmark's page
    /// and the page of each line of the body paragraphs in `page_fields`.
    pub(crate) fn of(
        pages: &Pages,
        bookmarks: &HashMap<String, u32>,
        placed: &[Placed],
        lines: &LinePages,
        page_fields: &HashSet<NodeId>,
    ) -> Values {
        let number = |page: u32| pages.numbers.get(page as usize - 1).copied();
        let mut section_pages = Vec::new();
        let counted = (1..).zip(&pages.numbers);
        for (_, page) in counted.filter(|(n, _)| !pages.blank.contains(n)) {
            if section_pages.len() <= page.section {
                section_pages.resize(page.section + 1, 0);
            }
            section_pages[page.section] += 1;
        }
        let mut paragraphs = HashMap::new();
        for entry in placed {
            if let Some(node) = entry.node.filter(|n| page_fields.contains(n))
                && let Some(first) = number(entry.page)
            {
                paragraphs.entry(node).or_insert_with(|| {
                    let by_line = lines.get(&node).into_iter().flatten();
                    let by_line: Vec<(u32, Number)> = by_line
                        .filter_map(|(start, page)| Some((*start, number(*page)?)))
                        .collect();
                    if by_line.is_empty() {
                        vec![(0, first)]
                    } else {
                        by_line
                    }
                });
            }
        }
        Values {
            pages: Some(pages.count),
            section_pages,
            bookmarks: bookmarks
                .iter()
                .filter_map(|(name, page)| Some((name.clone(), number(*page)?)))
                .collect(),
            paragraphs,
        }
    }
}

/// Whether one pass's values can change the next: any computed field but
/// a document property, and a page number outside the body (its page is
/// known as it is laid out).
pub(crate) fn feeds_back(model: &Model) -> bool {
    let feeds = |blocks: &[Block], body: bool| {
        spans(blocks).any(|span| match span.kind {
            FieldKind::Text(_) => false,
            FieldKind::Page(_) => body,
            _ => true,
        })
    };
    model
        .texts()
        .any(|(story, blocks)| feeds(blocks, story == StoryId::Body))
}

/// The body paragraphs holding a page number field.
pub(crate) fn page_field_nodes(blocks: &[Block]) -> HashSet<NodeId> {
    let mut out = HashSet::new();
    each_para(blocks, &mut |para| {
        if para
            .fields
            .iter()
            .any(|f| matches!(f.kind, FieldKind::Page(_) | FieldKind::SectionPages(_)))
            && let Some(node) = para.node
        {
            out.insert(node);
        }
    });
    out
}

fn spans(blocks: &[Block]) -> impl Iterator<Item = FieldSpan> {
    let mut out = Vec::new();
    each_para(blocks, &mut |para| out.extend(para.fields.iter().cloned()));
    out.into_iter()
}

fn each_para(blocks: &[Block], f: &mut dyn FnMut(&Para)) {
    for block in blocks {
        match block {
            Block::Para(para) => f(para),
            Block::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        each_para(&cell.blocks, f);
                    }
                }
            }
        }
    }
}

/// Values for one story: `page` for a header or footer, else each body
/// paragraph's own from the previous pass.
pub(crate) struct Context<'v> {
    pub values: &'v Values,
    pub page: Option<Number>,
}

impl Context<'_> {
    /// The value of a field at piece `at` of its paragraph `node`, as the
    /// previous pass laid it out, and what is unmeasured about it; `None`
    /// keeps the stored result.
    fn value(&self, kind: &FieldKind, node: Option<NodeId>, at: u32) -> Option<(String, Doubts)> {
        let values = self.values;
        let page = || {
            self.page.or_else(|| {
                let lines = values.paragraphs.get(&node?)?;
                line_at(lines, at)
            })
        };
        let (format, number) = match kind {
            FieldKind::Page(format) => {
                let page = page()?;
                (format.or(page.format), page.shown)
            }
            FieldKind::NumPages(format) => (format.or(NumberFormat::Arabic), values.pages?.into()),
            FieldKind::SectionPages(format) => {
                let pages = values.section_pages.get(page()?.section)?;
                (format.or(NumberFormat::Arabic), (*pages).into())
            }
            FieldKind::PageRef { bookmark, format } => {
                let page = values.bookmarks.get(bookmark)?;
                (format.or(page.format), page.shown)
            }
            FieldKind::Text(text) => return Some((text.to_string(), Doubts::default())),
        };
        let doubts = Doubts {
            past_format: format.is_past(number),
            zero_reference: matches!(kind, FieldKind::PageRef { .. })
                && number == 0
                && format.is_letters_or_roman(),
        };
        Some((format.write(number), doubts))
    }
}

/// What the values shown have that Word was not measured on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Doubts {
    /// A page number past roman 3999 or letters 780.
    pub past_format: bool,
    /// A page reference to page 0 in letters or roman numerals.
    pub zero_reference: bool,
}

impl Doubts {
    /// The warnings for `story`, on `page` if it is a header or footer.
    pub(crate) fn warnings(
        self,
        story: StoryId,
        page: Option<u32>,
    ) -> impl Iterator<Item = LayoutWarning> {
        [
            (self.past_format, PAGE_NUMBER_PAST_FORMAT),
            (self.zero_reference, PAGE_ZERO_REFERENCE),
        ]
        .into_iter()
        .filter(|(given, _)| *given)
        .map(move |(_, subject)| LayoutWarning {
            code: FIELD_FORMAT_APPROXIMATED,
            subject,
            story,
            page,
        })
    }
}

impl std::ops::BitOrAssign for Doubts {
    fn bitor_assign(&mut self, other: Doubts) {
        self.past_format |= other.past_format;
        self.zero_reference |= other.zero_reference;
    }
}

/// Write each live field's value in place of its result; what is
/// unmeasured about any.
pub(crate) fn show(blocks: &mut [Block], context: &Context<'_>) -> Doubts {
    let mut doubts = Doubts::default();
    for block in blocks {
        match block {
            Block::Para(para) => doubts |= show_para(para, context).1,
            Block::Table(table) => {
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        doubts |= show(&mut cell.blocks, context);
                    }
                }
            }
        }
    }
    doubts
}

/// Rebuilds the paragraph's pieces in one forward pass and gives how many
/// pieces it took or made doing so, and what is unmeasured about any value.
pub(crate) fn show_para(para: &mut Para, context: &Context<'_>) -> (usize, Doubts) {
    let mut doubts = Doubts::default();
    if para.fields.is_empty() {
        return (0, doubts);
    }
    let length = para.pieces.len();
    let moved = Cell::new(0);
    let count = |_: &Piece| moved.set(moved.get() + 1);
    let mut stored = std::mem::take(&mut para.pieces).into_iter().inspect(count);
    let mut pieces = Vec::with_capacity(length);
    // Of the stored pieces, how many are moved or replaced.
    let mut done = 0;
    // Each replaced result's stored end, and how far what follows it moved.
    let mut shifts: Vec<(usize, i64)> = Vec::new();
    for span in &mut para.fields {
        let (start, end) = (span.pieces.start as usize, span.pieces.end as usize);
        // Spans are in order and apart; one that is not keeps its result.
        if start < done || end < start || end > length {
            continue;
        }
        pieces.extend(stored.by_ref().take(start - done));
        done = end;
        let at = pieces.len() as u32;
        let result = stored.by_ref().take(end - start);
        // The span's start is where the previous pass laid the field out.
        match context.value(&span.kind, para.node, span.pieces.start) {
            Some((text, doubt)) => {
                doubts |= doubt;
                result.for_each(drop);
                let text = if text == PAST_FORMAT_TEXT {
                    text
                } else {
                    span.case.apply(text)
                };
                pieces.extend(text.chars().map(|ch| span.pen.piece(ch)).inspect(count));
                shifts.push((end, pieces.len() as i64 - end as i64));
            }
            None => pieces.extend(result),
        }
        span.pieces = at..pieces.len() as u32;
    }
    pieces.extend(stored);
    para.pieces = pieces;
    shift_marks(para, &shifts);
    (moved.get(), doubts)
}

/// Moves the equations, bookmarks and anchors after each replaced result.
fn shift_marks(para: &mut Para, shifts: &[(usize, i64)]) {
    let moved = |at: usize| {
        let passed = shifts.partition_point(|&(end, _)| end <= at);
        passed.checked_sub(1).map_or(0, |last| shifts[last].1)
    };
    let by = |at: usize, moved: i64| (at as i64 + moved) as usize;
    for equation in &mut para.equations {
        let moved = moved(equation.pieces.start);
        equation.pieces = by(equation.pieces.start, moved)..by(equation.pieces.end, moved);
    }
    let bookmarks = para.bookmarks.iter_mut().map(|b| &mut b.piece);
    for piece in bookmarks.chain(para.anchors.iter_mut().map(|a| &mut a.piece)) {
        *piece = by(*piece as usize, moved(*piece as usize)) as u32;
    }
}

/// Whether any of `blocks` has a field whose value depends on the page.
pub(crate) fn per_page(blocks: &[Block]) -> bool {
    spans(blocks).any(|span| !matches!(span.kind, FieldKind::Text(_)))
}

/// A warning layout gives, what it is about, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LayoutWarning {
    pub code: &'static str,
    pub subject: &'static str,
    pub story: StoryId,
    pub page: Option<u32>,
}

/// Whether a page field of `blocks` writes its number in its section's
/// format.
pub(crate) fn takes_section_format(blocks: &[Block]) -> bool {
    spans(blocks).any(|span| {
        matches!(
            span.kind,
            FieldKind::Page(NumberFormat::Section)
                | FieldKind::PageRef {
                    format: NumberFormat::Section,
                    ..
                }
        )
    })
}

/// Whether `blocks` have a page number or page reference field, in any
/// format.
pub(crate) fn takes_page_number(blocks: &[Block]) -> bool {
    spans(blocks).any(|span| matches!(span.kind, FieldKind::Page(_) | FieldKind::PageRef { .. }))
}

/// A page reference whose bookmark `values` do not place keeps its saved
/// result: one warning per story of `stories` holding one.
pub(crate) fn unplaced_references<'b>(
    stories: impl IntoIterator<Item = (StoryId, &'b [Block])>,
    values: &Values,
) -> Vec<LayoutWarning> {
    let mut warnings: Vec<_> = stories
        .into_iter()
        .filter(|(_, blocks)| {
            spans(blocks).any(|span| match &span.kind {
                FieldKind::PageRef { bookmark, .. } => !values.bookmarks.contains_key(bookmark),
                _ => false,
            })
        })
        .map(|(story, _)| LayoutWarning {
            code: FIELD_CACHED,
            subject: "PAGEREF",
            story,
            page: None,
        })
        .collect();
    warnings.dedup();
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(code: &str) -> Instruction {
        let properties = Properties::from([
            ("title".to_string(), "Annual report".into()),
            ("client".to_string(), "Acme".into()),
        ]);
        instruction(code, &properties)
    }

    #[test]
    fn page_fields_take_their_format_switch() {
        assert_eq!(
            kind(" PAGE \\* roman \\* MERGEFORMAT ").kind,
            Some(FieldKind::Page(NumberFormat::LowerRoman))
        );
        assert_eq!(
            kind("NUMPAGES \\* ALPHABETIC").kind,
            Some(FieldKind::NumPages(NumberFormat::UpperLetter))
        );
        assert_eq!(
            kind("page").kind,
            Some(FieldKind::Page(NumberFormat::Section))
        );
        assert_eq!(
            kind("SECTIONPAGES \\* Arabic").kind,
            Some(FieldKind::SectionPages(NumberFormat::Arabic))
        );
    }

    #[test]
    fn numbers_are_written_in_arabic_roman_and_letters() {
        let write = |format: NumberFormat, n| format.write(n);
        assert_eq!(write(NumberFormat::Arabic, 12), "12");
        assert_eq!(write(NumberFormat::LowerRoman, 1994), "mcmxciv");
        assert_eq!(write(NumberFormat::UpperRoman, 9), "IX");
        assert_eq!(write(NumberFormat::LowerLetter, 1), "a");
        assert_eq!(write(NumberFormat::LowerLetter, 28), "bb");
        assert_eq!(write(NumberFormat::UpperLetter, 26), "Z");
        for format in [
            NumberFormat::LowerRoman,
            NumberFormat::UpperRoman,
            NumberFormat::LowerLetter,
            NumberFormat::UpperLetter,
        ] {
            assert_eq!(write(format, 0), " ", "{format:?}");
        }
        assert_eq!(write(NumberFormat::Arabic, 0), "0");
    }

    #[test]
    fn numbers_past_letters_and_roman_numerals_are_written_as_word_writes_them() {
        let write = |format: NumberFormat, n| format.write(n);
        let ms = |count| "M".repeat(count);
        assert_eq!(write(NumberFormat::UpperRoman, 3999), "MMMCMXCIX");
        assert_eq!(write(NumberFormat::UpperRoman, 4000), ms(4));
        assert_eq!(write(NumberFormat::UpperRoman, 4999), ms(4) + "CMXCIX");
        assert_eq!(write(NumberFormat::LowerRoman, 5000), "mmmmm");
        assert_eq!(write(NumberFormat::UpperRoman, 10000), ms(10));
        assert_eq!(write(NumberFormat::UpperRoman, 32767), ms(32) + "DCCLXVII");
        assert_eq!(write(NumberFormat::LowerLetter, 780), "z".repeat(30));
        assert_eq!(write(NumberFormat::UpperLetter, 780), "Z".repeat(30));
        for (format, n) in [
            (NumberFormat::UpperRoman, 32768),
            (NumberFormat::LowerRoman, 100_000),
            (NumberFormat::UpperLetter, 781),
            (NumberFormat::LowerLetter, 1000),
            (NumberFormat::LowerLetter, 32767),
        ] {
            assert_eq!(write(format, n), PAST_FORMAT_TEXT, "{format:?} {n}");
        }
    }

    #[test]
    fn numbers_at_the_extremes_are_written_short() {
        let formats = [
            NumberFormat::Section,
            NumberFormat::Arabic,
            NumberFormat::LowerRoman,
            NumberFormat::UpperRoman,
            NumberFormat::LowerLetter,
            NumberFormat::UpperLetter,
            NumberFormat::NumberInDash,
            NumberFormat::DecimalZero,
        ];
        let extremes = [0, -1, i64::MIN, i32::MAX.into(), u32::MAX.into(), i64::MAX];
        for format in formats {
            for n in extremes {
                let written = format.write(n);
                assert!(
                    written.len() <= PAST_FORMAT_TEXT.len(),
                    "{format:?} {n}: {written}"
                );
            }
        }
    }

    #[test]
    fn page_references_warn_of_the_position_switch() {
        let read = kind(" PAGEREF _Toc1 \\h \\p ");
        assert_eq!(
            read.kind,
            Some(FieldKind::PageRef {
                bookmark: "_Toc1".to_string(),
                format: NumberFormat::Section
            })
        );
        assert_eq!(read.warnings, [(FIELD_SWITCH_IGNORED, "page reference")]);
        assert!(kind(" PAGEREF _Toc1 \\h ").warnings.is_empty());
    }

    #[test]
    fn a_switch_written_against_a_word_is_read() {
        assert_eq!(
            kind("PAGE\\* roman").kind,
            Some(FieldKind::Page(NumberFormat::LowerRoman))
        );
        assert_eq!(
            kind("PAGE \\*ROMAN").kind,
            Some(FieldKind::Page(NumberFormat::UpperRoman))
        );
    }

    #[test]
    fn a_case_switch_applies_to_the_written_number() {
        let read = kind(" PAGE \\* roman \\* Upper ");
        assert_eq!(read.kind, Some(FieldKind::Page(NumberFormat::LowerRoman)));
        assert_eq!(read.case.apply(NumberFormat::LowerRoman.write(14)), "XIV");
        assert_eq!(kind("PAGE \\* FirstCap").case.apply("xiv".into()), "Xiv");
        assert_eq!(kind("PAGE \\* Lower").case.apply("XIV".into()), "xiv");
        assert!(kind("PAGE \\* Upper").warnings.is_empty());
    }

    /// Word for Mac's PDF export of header property fields.
    #[test]
    fn caps_and_first_cap_write_what_word_was_measured_to() {
        for (value, caps, first) in [
            ("JOHN SMITH", "John Smith", "JOHN SMITH"),
            (
                "ACME Co mcDONALD o'neil JEAN-PAUL",
                "ACME Co Mcdonald O'neil JEAN-PAUL",
                "ACME Co mcDONALD o'neil JEAN-PAUL",
            ),
            (
                "iPhone dePAUL jOHN",
                "Iphone Depaul John",
                "IPhone dePAUL jOHN",
            ),
        ] {
            for (case, want) in [(Case::Caps, caps), (Case::FirstCap, first)] {
                assert_eq!(case.apply(value.to_string()), want);
                assert!(!case.uncertain(value), "{case:?} {value}");
            }
        }
    }

    #[test]
    fn caps_is_uncertain_where_word_was_not_measured() {
        for value in [
            "well-known",
            "Well-known",
            "JEAN-PAUL",
            "O'NEIL",
            "o\u{2019}neil",
            "(draft)",
            "3D",
            "b2b",
            "ßa",
        ] {
            assert!(Case::Caps.uncertain(value), "{value}");
        }
        for value in ["(draft)", "ßa"] {
            assert!(Case::FirstCap.uncertain(value), "{value}");
        }
        for value in ["SMITH, J.", "O'Neil", "McDonald", "2024 Report"] {
            assert!(!Case::Caps.uncertain(value), "{value}");
        }
    }

    #[test]
    fn caps_on_a_page_number_lowers_nothing() {
        let read = kind("PAGE \\* ROMAN \\* Caps");
        assert_eq!(read.case.apply("XIV".into()), "XIV");
        assert_eq!(kind("PAGE \\* Caps").case.apply("xiv".into()), "Xiv");
    }

    #[test]
    fn section_formats_in_dashes_and_two_digits_are_written() {
        let of = |fmt| NumberFormat::of_section(Some(fmt));
        assert_eq!(of("numberInDash").unwrap().write(3), "- 3 -");
        assert_eq!(of("decimalZero").unwrap().write(3), "03");
        assert_eq!(of("decimalZero").unwrap().write(12), "12");
        assert_eq!(of("decimal"), Some(NumberFormat::Arabic));
        assert_eq!(NumberFormat::of_section(None), Some(NumberFormat::Arabic));
        for fmt in ["cardinalText", "ordinal", "ordinalText", "hex", "chicago"] {
            assert_eq!(of(fmt), None, "{fmt}");
        }
    }

    /// The preflight and layout read a field alike: each probe of the
    /// PR 73 review.
    #[test]
    fn a_pdf_shows_a_field_computed_only_where_layout_computes_it() {
        for (code, want) in [
            (" PAGE ", Shown::Computed),
            (" PAGE\\* roman ", Shown::Computed),
            (" PAGE \\* roman \\* Upper ", Shown::Computed),
            (" NUMPAGES ", Shown::Computed),
            (" SECTIONPAGES \\* Arabic ", Shown::Computed),
            (" PAGEREF far \\h ", Shown::Computed),
            (" PAGE \\* Ordinal ", Shown::Computed),
            (" PAGE extra ", Shown::Cached("PAGE")),
            (" PAGE \" ", Shown::Cached("PAGE")),
            (" PAGEREF ", Shown::Cached("PAGEREF")),
            (" PAGEREF \\h ", Shown::Cached("PAGEREF")),
            (" NUMPAGES 3 ", Shown::Cached("NUMPAGES")),
            (" DATE \\@ \"d MMMM\" ", Shown::Cached("DATE")),
            (" TIME ", Shown::Cached("TIME")),
            (" PRINTDATE ", Shown::Cached("PRINTDATE")),
            (" REF _Ref1 \\h ", Shown::Other),
            (" TITLE ", Shown::Cached(PROPERTY)),
            (" DOCPROPERTY Client ", Shown::Cached(PROPERTY)),
            (" SEQ Figure ", Shown::Other),
        ] {
            assert_eq!(shown(code, &Properties::new()), want, "{code}");
        }
        let properties = Properties::from([("title".to_string(), "Plan".into())]);
        assert_eq!(
            shown(" TITLE ", &properties),
            Shown::Property("Plan".into())
        );
    }

    #[test]
    fn a_lock_holds_except_on_page_numbers_and_counts_in_headers_and_footers() {
        for story in ["header", "footer"] {
            assert!(!lock_holds(" PAGE \\* roman ", story));
            assert!(!lock_holds("numpages", story));
            for code in ["SECTIONPAGES", "PAGEREF far", "DATE", "TITLE", "PAGE extra"] {
                assert!(lock_holds(code, story), "{code}");
            }
        }
        for story in ["body", "footnotes", "endnotes"] {
            assert!(lock_holds("PAGE", story), "{story}");
            assert!(lock_holds("NUMPAGES", story), "{story}");
        }
    }

    #[test]
    fn dates_keep_their_stored_value_and_warn() {
        for (code, subject) in [
            (" DATE \\@ \"d MMMM yyyy\" ", "DATE"),
            ("TIME", "TIME"),
            ("PRINTDATE", "PRINTDATE"),
        ] {
            assert_eq!(
                kind(code),
                Instruction {
                    warnings: vec![(FIELD_CACHED, subject)],
                    ..Instruction::default()
                }
            );
        }
    }

    #[test]
    fn every_reference_to_a_property_shares_its_text() {
        let properties = Properties::from([("client".to_string(), "Acme".into())]);
        let text = || match instruction(" DOCPROPERTY Client ", &properties).kind {
            Some(FieldKind::Text(value)) => value,
            kind => panic!("{kind:?}"),
        };
        assert!(std::ptr::eq(text().as_ptr(), text().as_ptr()));
    }

    #[test]
    fn properties_are_read_and_nothing_else_is_computed() {
        assert_eq!(
            kind(" TITLE ").kind,
            Some(FieldKind::Text("Annual report".into()))
        );
        assert_eq!(
            kind(" DOCPROPERTY Client ").kind,
            Some(FieldKind::Text("Acme".into()))
        );
        for code in [
            " TITLE \"New title\" ",
            " DOCPROPERTY Missing ",
            " AUTHOR ",
            " LINK Excel.Sheet.12 \"https://example.com/a.xlsx\" ",
            " INCLUDETEXT \"https://example.com/a.docx\" ",
            " HYPERLINK \"https://example.com\" ",
            " REF _Ref1 \\h ",
        ] {
            assert_eq!(kind(code), Instruction::default(), "{code}");
        }
    }
}
