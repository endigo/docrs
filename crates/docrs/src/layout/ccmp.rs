use super::fonts::{Parsed, be16, be32};
use super::gpos::{charge, feature_lookups, offset};
use super::gsub::{covered, ligatures_of};

const SINGLE: u16 = 1;
const MULTIPLE: u16 = 2;
const LIGATURE_SUBSTITUTION: u16 = 4;
const CONTEXT: u16 = 5;
const CHAINED: u16 = 6;
const EXTENSION: u16 = 7;
const MAX_LOOKUPS: usize = 64;
const MAX_NESTING: u8 = 4;
const MAX_GLYPHS: usize = 64;
const MAX_STEPS: usize = 4096;

#[derive(Debug)]
pub(crate) struct Ccmp {
    applied: Box<[u16]>,
    lookups: Box<[(u16, Box<[Subtable]>)]>,
    advances: Box<[u16]>,
}

#[derive(Debug)]
enum Subtable {
    Single(Box<[(u16, u16)]>),
    Multiple(Box<[(u16, Box<[u16]>)]>),
    Ligature(Box<[LigatureRule]>),
    Context(Context),
}

#[derive(Debug)]
struct Context {
    first: Box<[u16]>,
    classes: [ClassDef; 3],
    rules: Box<[Rule]>,
}

type ClassDef = Box<[(u16, u16, u16)]>;

type LigatureRule = (u16, Box<[u16]>, u16);

#[derive(Debug)]
struct Rule {
    sequences: [Box<[Match]>; 3],
    records: Records,
}

type Records = Box<[(u16, u16)]>;

#[derive(Debug, Clone)]
enum Match {
    Class(u16),
    Covered(Box<[u16]>),
}

const BACKTRACK: usize = 0;
const INPUT: usize = 1;
const LOOKAHEAD: usize = 2;

pub(super) fn read(
    table: &[u8],
    glyphs: u32,
    advance: impl Fn(u16) -> u16,
    budget: &mut usize,
) -> Parsed<Option<Ccmp>> {
    let Some(features) = feature_lookups(table, &[(b"ccmp", 1)], budget)? else {
        return Ok(None);
    };
    let applied: Vec<u16> = features.iter().map(|(index, _, _)| *index).collect();
    let Some(list) = offset(table, 0, 8).filter(|_| !applied.is_empty()) else {
        return Ok(None);
    };
    let mut lookups: Vec<(u16, Box<[Subtable]>)> = Vec::new();
    let mut pending = applied.clone();
    while let Some(index) = pending.pop() {
        if lookups.len() == MAX_LOOKUPS || lookups.iter().any(|(known, _)| *known == index) {
            continue;
        }
        let subtables = read_lookup(table, list, index, glyphs, budget)?;
        pending.extend(subtables.iter().flat_map(Subtable::referenced));
        lookups.push((index, subtables.into()));
    }
    charge(budget, glyphs as usize)?;
    let glyphs = u16::try_from(glyphs).unwrap_or(u16::MAX);
    Ok(Some(Ccmp {
        applied: applied.into(),
        lookups: lookups.into(),
        advances: (0..glyphs).map(advance).collect(),
    }))
}

fn read_lookup(
    table: &[u8],
    list: usize,
    index: u16,
    glyphs: u32,
    budget: &mut usize,
) -> Parsed<Vec<Subtable>> {
    let index = usize::from(index);
    let lookup = (index < usize::from(be16(table, list).unwrap_or(0)))
        .then(|| offset(table, list, list + 2 + 2 * index))
        .flatten();
    let Some(lookup) = lookup else {
        return Ok(Vec::new());
    };
    let kind = be16(table, lookup);
    let mut out = Vec::new();
    for k in 0..usize::from(be16(table, lookup + 4).unwrap_or(0)) {
        charge(budget, 1)?;
        let Some(at) = offset(table, lookup, lookup + 6 + 2 * k) else {
            continue;
        };
        let (kind, at) = match kind {
            Some(EXTENSION) => {
                let to = be32(table, at + 4).and_then(|to| at.checked_add(to as usize));
                (be16(table, at + 2), to.filter(|to| *to < table.len()))
            }
            kind => (kind, Some(at)),
        };
        let (Some(kind), Some(at)) = (kind, at) else {
            continue;
        };
        let glyphs = Glyphs(glyphs);
        out.extend(match (kind, be16(table, at)) {
            (SINGLE, Some(2)) => single(table, at, glyphs, budget)?,
            (MULTIPLE, Some(1)) => multiple(table, at, glyphs, budget)?,
            (LIGATURE_SUBSTITUTION, Some(1)) => ligature(table, at, glyphs, budget)?,
            (CONTEXT | CHAINED, Some(2)) => {
                class_sets(table, at, kind == CHAINED, budget)?.map(Subtable::Context)
            }
            (CONTEXT | CHAINED, Some(3)) => {
                covered_rule(table, at, kind == CHAINED, budget)?.map(Subtable::Context)
            }
            _ => None,
        });
    }
    Ok(out)
}

#[derive(Clone, Copy)]
struct Glyphs(u32);

impl Glyphs {
    fn has(self, glyph: u16) -> bool {
        u32::from(glyph) < self.0
    }
}

fn single(table: &[u8], at: usize, glyphs: Glyphs, budget: &mut usize) -> Parsed<Option<Subtable>> {
    let (Some(coverage), Some(count)) = (offset(table, at, at + 2), be16(table, at + 4)) else {
        return Ok(None);
    };
    let pairs = covered(table, coverage, budget)?
        .into_iter()
        .filter(|(index, _)| *index < usize::from(count))
        .filter_map(|(index, glyph)| Some((glyph, be16(table, at + 6 + 2 * index)?)))
        .filter(|(_, to)| glyphs.has(*to))
        .collect();
    Ok(Some(Subtable::Single(pairs)))
}

fn multiple(
    table: &[u8],
    at: usize,
    glyphs: Glyphs,
    budget: &mut usize,
) -> Parsed<Option<Subtable>> {
    let (Some(coverage), Some(count)) = (offset(table, at, at + 2), be16(table, at + 4)) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for (index, glyph) in covered(table, coverage, budget)? {
        let Some(sequence) = (index < usize::from(count))
            .then(|| offset(table, at, at + 6 + 2 * index))
            .flatten()
        else {
            continue;
        };
        let length = usize::from(be16(table, sequence).unwrap_or(0));
        charge(budget, length)?;
        let substitutes: Option<Box<[u16]>> = (0..length)
            .map(|k| be16(table, sequence + 2 + 2 * k).filter(|g| glyphs.has(*g)))
            .collect();
        out.extend(substitutes.map(|substitutes| (glyph, substitutes)));
    }
    Ok(Some(Subtable::Multiple(out.into())))
}

fn ligature(
    table: &[u8],
    at: usize,
    glyphs: Glyphs,
    budget: &mut usize,
) -> Parsed<Option<Subtable>> {
    let rules = ligatures_of(table, at, glyphs.0, budget)?
        .into_iter()
        .map(|(sequence, ligature)| (sequence[0], sequence[1..].into(), ligature))
        .collect();
    Ok(Some(Subtable::Ligature(rules)))
}

fn class_sets(
    table: &[u8],
    at: usize,
    chained: bool,
    budget: &mut usize,
) -> Parsed<Option<Context>> {
    let Some(coverage) = offset(table, at, at + 2) else {
        return Ok(None);
    };
    let first = covered(table, coverage, budget)?;
    let mut classes: [ClassDef; 3] = Default::default();
    let mut head = at + 4;
    let sequences: &[usize] = if chained {
        &[BACKTRACK, INPUT, LOOKAHEAD]
    } else {
        &[INPUT]
    };
    for sequence in sequences {
        classes[*sequence] = match nullable(table, at, head) {
            Some(def) => class_def(table, def, budget)?,
            None => Box::new([]),
        };
        head += 2;
    }
    let count = be16(table, head).unwrap_or(0);
    charge(budget, usize::from(count))?;
    let mut rules = Vec::new();
    for class in 0..count {
        let Some(set) = nullable(table, at, head + 2 + 2 * usize::from(class)) else {
            continue;
        };
        for k in 0..usize::from(be16(table, set).unwrap_or(0)) {
            charge(budget, 1)?;
            let Some(at) = nullable(table, set, set + 2 + 2 * k) else {
                continue;
            };
            let value = |at: usize, _: &mut usize| Ok(be16(table, at).map(Match::Class));
            if let Some(mut rule) = rule(table, at, chained, true, value, budget)? {
                let input = std::mem::take(&mut rule.sequences[INPUT]);
                rule.sequences[INPUT] = std::iter::once(Match::Class(class)).chain(input).collect();
                rules.push(rule);
            }
        }
    }
    Ok(Some(Context {
        first: first.into_iter().map(|(_, glyph)| glyph).collect(),
        classes,
        rules: rules.into(),
    }))
}

fn nullable(table: &[u8], base: usize, at: usize) -> Option<usize> {
    offset(table, base, at).filter(|to| *to != base)
}

fn covered_rule(
    table: &[u8],
    at: usize,
    chained: bool,
    budget: &mut usize,
) -> Parsed<Option<Context>> {
    let value = |field: usize, budget: &mut usize| {
        let Some(coverage) = offset(table, at, field) else {
            return Ok(None);
        };
        let glyphs = covered(table, coverage, budget)?;
        Ok(Some(Match::Covered(
            glyphs.into_iter().map(|(_, glyph)| glyph).collect(),
        )))
    };
    let Some(rule) = rule(table, at + 2, chained, false, value, budget)? else {
        return Ok(None);
    };
    let Some(Match::Covered(first)) = rule.sequences[INPUT].first() else {
        return Ok(None);
    };
    Ok(Some(Context {
        first: first.clone(),
        classes: Default::default(),
        rules: Box::new([rule]),
    }))
}

fn rule(
    table: &[u8],
    mut at: usize,
    chained: bool,
    first_implied: bool,
    value: impl Fn(usize, &mut usize) -> Parsed<Option<Match>>,
    budget: &mut usize,
) -> Parsed<Option<Rule>> {
    let order: &[usize] = if chained {
        &[BACKTRACK, INPUT, LOOKAHEAD]
    } else {
        &[INPUT]
    };
    let mut sequences: [Box<[Match]>; 3] = Default::default();
    let mut records_count = None;
    for &sequence in order {
        let Some(count) = be16(table, at) else {
            return Ok(None);
        };
        at += 2;
        if !chained {
            records_count = be16(table, at);
            at += 2;
        }
        let implied = usize::from(sequence == INPUT && first_implied);
        let length = usize::from(count).saturating_sub(implied);
        charge(budget, length)?;
        let mut values = Vec::with_capacity(length);
        for k in 0..length {
            let Some(found) = value(at + 2 * k, budget)? else {
                return Ok(None);
            };
            values.push(found);
        }
        sequences[sequence] = values.into();
        at += 2 * length;
    }
    let count = match records_count {
        Some(count) => count,
        None => {
            let Some(count) = be16(table, at) else {
                return Ok(None);
            };
            at += 2;
            count
        }
    };
    let Some(records) = records(table, at, count, budget)? else {
        return Ok(None);
    };
    Ok(Some(Rule { sequences, records }))
}

fn records(table: &[u8], at: usize, count: u16, budget: &mut usize) -> Parsed<Option<Records>> {
    charge(budget, usize::from(count))?;
    Ok((0..usize::from(count))
        .map(|k| Some((be16(table, at + 4 * k)?, be16(table, at + 4 * k + 2)?)))
        .collect())
}

fn class_def(table: &[u8], at: usize, budget: &mut usize) -> Parsed<ClassDef> {
    let mut ranges = Vec::new();
    match be16(table, at) {
        Some(1) => {
            let start = be16(table, at + 2).unwrap_or(0);
            let count = be16(table, at + 4).unwrap_or(0);
            charge(budget, usize::from(count))?;
            for k in 0..count {
                let (Some(glyph), Some(class)) = (
                    start.checked_add(k),
                    be16(table, at + 6 + 2 * usize::from(k)),
                ) else {
                    break;
                };
                ranges.push((glyph, glyph, class));
            }
        }
        Some(2) => {
            let count = usize::from(be16(table, at + 2).unwrap_or(0));
            charge(budget, count)?;
            for k in 0..count {
                let record = at + 4 + 6 * k;
                let (Some(start), Some(end), Some(class)) = (
                    be16(table, record),
                    be16(table, record + 2),
                    be16(table, record + 4),
                ) else {
                    break;
                };
                ranges.push((start, end, class));
            }
        }
        _ => {}
    }
    Ok(ranges.into())
}

impl Subtable {
    fn referenced(&self) -> Vec<u16> {
        match self {
            Subtable::Context(context) => context
                .rules
                .iter()
                .flat_map(|rule| rule.records.iter().map(|(_, lookup)| *lookup))
                .collect(),
            _ => Vec::new(),
        }
    }
}

fn class_of(classes: &ClassDef, glyph: u16) -> u16 {
    classes
        .iter()
        .find(|(start, end, _)| (*start..=*end).contains(&glyph))
        .map_or(0, |(_, _, class)| *class)
}

impl Match {
    fn holds(&self, classes: &ClassDef, glyph: u16) -> bool {
        match self {
            Match::Class(class) => class_of(classes, glyph) == *class,
            Match::Covered(set) => set.contains(&glyph),
        }
    }
}

impl Ccmp {
    pub(crate) fn substitute(&self, glyphs: &mut Vec<u16>) -> bool {
        let mut shaping = Shaping {
            ccmp: self,
            steps: MAX_STEPS,
        };
        for lookup in &self.applied {
            let mut at = 0;
            while at < glyphs.len() {
                at = shaping.apply(*lookup, glyphs, at, 0).unwrap_or(at + 1);
                if shaping.steps == 0 || glyphs.len() > MAX_GLYPHS {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn advance(&self, glyph: u16) -> Option<u16> {
        self.advances.get(usize::from(glyph)).copied()
    }

    fn lookup(&self, index: u16) -> &[Subtable] {
        self.lookups
            .iter()
            .find(|(i, _)| *i == index)
            .map_or(&[], |(_, subtables)| subtables)
    }
}

struct Shaping<'c> {
    ccmp: &'c Ccmp,
    steps: usize,
}

impl Shaping<'_> {
    fn apply(&mut self, lookup: u16, glyphs: &mut Vec<u16>, at: usize, depth: u8) -> Option<usize> {
        for subtable in self.ccmp.lookup(lookup) {
            self.steps = self.steps.checked_sub(1)?;
            if let Some(next) = self.apply_subtable(subtable, glyphs, at, depth) {
                return Some(next);
            }
        }
        None
    }

    fn apply_subtable(
        &mut self,
        subtable: &Subtable,
        glyphs: &mut Vec<u16>,
        at: usize,
        depth: u8,
    ) -> Option<usize> {
        let glyph = *glyphs.get(at)?;
        match subtable {
            Subtable::Single(pairs) => {
                glyphs[at] = pairs.iter().find(|(g, _)| *g == glyph)?.1;
                Some(at + 1)
            }
            Subtable::Multiple(sequences) => {
                let (_, substitutes) = sequences.iter().find(|(g, _)| *g == glyph)?;
                glyphs.splice(at..=at, substitutes.iter().copied());
                Some(at + substitutes.len())
            }
            Subtable::Ligature(rules) => {
                let (_, rest, ligature) = rules.iter().find(|(first, rest, _)| {
                    *first == glyph && glyphs[at + 1..].starts_with(rest)
                })?;
                glyphs.splice(at..=at + rest.len(), [*ligature]);
                Some(at + 1)
            }
            Subtable::Context(context) => self.apply_context(context, glyphs, at, depth),
        }
    }

    fn apply_context(
        &mut self,
        context: &Context,
        glyphs: &mut Vec<u16>,
        at: usize,
        depth: u8,
    ) -> Option<usize> {
        if !context.first.contains(glyphs.get(at)?) {
            return None;
        }
        let rule = context
            .rules
            .iter()
            .find(|rule| context.matches(rule, glyphs, at))?;
        let mut end = at + rule.sequences[INPUT].len();
        for (sequence, lookup) in &rule.records {
            let position = at + usize::from(*sequence);
            if depth >= MAX_NESTING || position >= end.min(glyphs.len()) {
                continue;
            }
            let before = glyphs.len();
            self.apply(*lookup, glyphs, position, depth + 1);
            end = (end + glyphs.len()).saturating_sub(before);
        }
        Some(end.max(at))
    }
}

impl Context {
    fn matches(&self, rule: &Rule, glyphs: &[u16], at: usize) -> bool {
        let [backtrack, input, lookahead] = &rule.sequences;
        let end = at + input.len();
        let fits = backtrack.len() <= at && end + lookahead.len() <= glyphs.len();
        let all = |sequence: &[Match], classes, glyphs: &mut dyn Iterator<Item = &u16>| {
            sequence
                .iter()
                .zip(glyphs)
                .all(|(wanted, glyph)| wanted.holds(classes, *glyph))
        };
        fits && all(
            backtrack,
            &self.classes[BACKTRACK],
            &mut glyphs[..at].iter().rev(),
        ) && all(input, &self.classes[INPUT], &mut glyphs[at..].iter())
            && all(
                lookahead,
                &self.classes[LOOKAHEAD],
                &mut glyphs[end..].iter(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::gpos::tests::{be, table};
    use crate::layout::gsub::tests::ligature_subtable;

    const ONE: u16 = 1;
    const SELECTOR: u16 = 2;
    const KEYCAP: u16 = 3;
    const MAN: u16 = 4;
    const JOINER: u16 = 5;
    const WOMAN: u16 = 6;
    const GIRL: u16 = 7;
    const THUMB: u16 = 8;
    const TONE: u16 = 9;
    const M: u16 = 10;
    const N: u16 = 11;
    const FAMILY: u16 = 20;
    const ONE_KEYCAP: u16 = 21;
    const THUMB_TONE: u16 = 22;
    const FLAG_MN: u16 = 23;
    const UNKNOWN_FLAG: u16 = 24;

    enum Field {
        Value(u16),
        Child(usize),
    }
    use Field::{Child, Value};

    fn packed(fields: &[Field], children: &[Vec<u8>]) -> Vec<u8> {
        let mut at = 2 * fields.len();
        let mut starts = Vec::new();
        for child in children {
            starts.push(at as u16);
            at += child.len();
        }
        let head: Vec<u16> = fields
            .iter()
            .map(|field| match field {
                Value(value) => *value,
                Child(index) => starts[*index],
            })
            .collect();
        [be(&head), children.concat()].concat()
    }

    fn coverage(glyphs: &[u16]) -> Vec<u8> {
        [be(&[1, glyphs.len() as u16]), be(glyphs)].concat()
    }

    fn classes(ranges: &[(u16, u16, u16)]) -> Vec<u8> {
        let flat: Vec<u16> = ranges.iter().flat_map(|&(a, b, c)| [a, b, c]).collect();
        [be(&[2, ranges.len() as u16]), be(&flat)].concat()
    }

    fn single(pairs: &[(u16, u16)]) -> Vec<u8> {
        let (from, to): (Vec<u16>, Vec<u16>) = pairs.iter().copied().unzip();
        let mut fields = vec![Value(2), Child(0), Value(to.len() as u16)];
        fields.extend(to.iter().map(|glyph| Value(*glyph)));
        packed(&fields, &[coverage(&from)])
    }

    fn multiple(pairs: &[(u16, &[u16])]) -> Vec<u8> {
        let mut fields = vec![Value(1), Child(0), Value(pairs.len() as u16)];
        fields.extend((1..=pairs.len()).map(Child));
        let mut children = vec![coverage(&pairs.iter().map(|(g, _)| *g).collect::<Vec<_>>())];
        children.extend(
            pairs
                .iter()
                .map(|(_, to)| [be(&[to.len() as u16]), be(to)].concat()),
        );
        packed(&fields, &children)
    }

    fn records(records: &[(u16, u16)]) -> Vec<u16> {
        records.iter().flat_map(|&(a, b)| [a, b]).collect()
    }

    fn covered_context(input: &[&[u16]], records_: &[(u16, u16)]) -> Vec<u8> {
        let mut fields = vec![
            Value(3),
            Value(input.len() as u16),
            Value(records_.len() as u16),
        ];
        fields.extend((0..input.len()).map(Child));
        fields.extend(records(records_).into_iter().map(Value));
        let children: Vec<Vec<u8>> = input.iter().map(|set| coverage(set)).collect();
        packed(&fields, &children)
    }

    fn covered_chain(sequences: [&[&[u16]]; 3], records_: &[(u16, u16)]) -> Vec<u8> {
        let mut fields = vec![Value(3)];
        let mut children = Vec::new();
        for sequence in sequences {
            fields.push(Value(sequence.len() as u16));
            for set in sequence {
                fields.push(Child(children.len()));
                children.push(coverage(set));
            }
        }
        fields.push(Value(records_.len() as u16));
        fields.extend(records(records_).into_iter().map(Value));
        packed(&fields, &children)
    }

    fn class_context(first: &[u16], class_defs: &[Vec<u8>], sets: &[&[Vec<u16>]]) -> Vec<u8> {
        let mut fields = vec![Value(2), Child(0)];
        let mut children = vec![coverage(first)];
        for def in class_defs {
            if def.is_empty() {
                fields.push(Value(0));
                continue;
            }
            fields.push(Child(children.len()));
            children.push(def.clone());
        }
        fields.push(Value(sets.len() as u16));
        for rules in sets {
            if rules.is_empty() {
                fields.push(Value(0));
                continue;
            }
            fields.push(Child(children.len()));
            let mut set_fields = vec![Value(rules.len() as u16)];
            set_fields.extend((0..rules.len()).map(Child));
            let bodies: Vec<Vec<u8>> = rules.iter().map(|rule| be(rule)).collect();
            children.push(packed(&set_fields, &bodies));
        }
        packed(&fields, &children)
    }

    fn deletions_and_unknown_flags() -> [(u16, Vec<Vec<u8>>); 3] {
        [
            (2, vec![multiple(&[(SELECTOR, &[]), (M, &[]), (N, &[])])]),
            (1, vec![single(&[(M, UNKNOWN_FLAG), (N, UNKNOWN_FLAG)])]),
            (
                4,
                vec![ligature_subtable(&[
                    (MAN, &[(&[JOINER, WOMAN, JOINER, GIRL], FAMILY)]),
                    (ONE, &[(&[KEYCAP], ONE_KEYCAP)]),
                    (THUMB, &[(&[TONE], THUMB_TONE)]),
                    (M, &[(&[N], FLAG_MN)]),
                ])],
            ),
        ]
    }

    const DELETE: u16 = 0;
    const UNKNOWN: u16 = 1;

    fn emoji_gsub(format: u16) -> Vec<u8> {
        let flags = [M, N];
        let (chain, context) = match format {
            2 => (
                class_context(
                    &[SELECTOR],
                    &[
                        classes(&[(ONE, ONE, 1)]),
                        classes(&[(SELECTOR, SELECTOR, 1)]),
                        classes(&[(KEYCAP, KEYCAP, 1)]),
                    ],
                    &[&[], &[vec![1, 1, 1, 1, 1, 1, 0, DELETE]]],
                ),
                class_context(
                    &flags,
                    &[classes(&[(M, N, 1)])],
                    &[&[], &[vec![2, 2, 1, 0, UNKNOWN, 1, DELETE]]],
                ),
            ),
            _ => (
                covered_chain([&[&[ONE]], &[&[SELECTOR]], &[&[KEYCAP]]], &[(0, DELETE)]),
                covered_context(&[&flags, &flags], &[(0, UNKNOWN), (1, DELETE)]),
            ),
        };
        let [delete, unknown, ligatures] = deletions_and_unknown_flags();
        table(
            &[(b"DFLT", Some(&[0, 1]))],
            &[(b"ccmp", &[2, 3, 4]), (b"liga", &[3])],
            &[
                (delete.0, &delete.1),
                (unknown.0, &unknown.1),
                (6, &[chain]),
                (ligatures.0, &ligatures.1),
                (5, &[context]),
            ],
        )
    }

    fn read_all(gsub: &[u8]) -> Option<Ccmp> {
        let mut budget = 1 << 20;
        read(gsub, 100, |glyph| glyph * 10, &mut budget).unwrap()
    }

    fn shaped(ccmp: &Ccmp, glyphs: &[u16]) -> Vec<u16> {
        let mut glyphs = glyphs.to_vec();
        assert!(ccmp.substitute(&mut glyphs));
        glyphs
    }

    #[test]
    fn sequences_join_through_ligature_contextual_and_chained_lookups_of_each_format() {
        for format in 2..=3 {
            let ccmp = read_all(&emoji_gsub(format)).unwrap();
            let cases: [(&[u16], &[u16]); 9] = [
                (&[MAN, JOINER, WOMAN, JOINER, GIRL], &[FAMILY]),
                (&[M, N], &[FLAG_MN]),
                (&[ONE, SELECTOR, KEYCAP], &[ONE_KEYCAP]),
                (&[ONE, KEYCAP], &[ONE_KEYCAP]),
                (&[THUMB, TONE], &[THUMB_TONE]),
                (&[N, M], &[UNKNOWN_FLAG]),
                (&[ONE, SELECTOR], &[ONE, SELECTOR]),
                (&[MAN, JOINER, WOMAN], &[MAN, JOINER, WOMAN]),
                (&[THUMB], &[THUMB]),
            ];
            for (input, output) in cases {
                assert_eq!(shaped(&ccmp, input), output, "format {format}: {input:?}");
            }
            assert_eq!(ccmp.advance(FAMILY), Some(200));
        }
    }

    #[test]
    fn formats_no_emoji_font_uses_are_skipped_not_misread() {
        let delta = packed(&[Value(1), Child(0), Value(14)], &[coverage(&[M, N])]);
        let glyph_sets = packed(
            &[Value(1), Child(0), Value(1), Child(1)],
            &[
                coverage(&[M]),
                packed(&[Value(1), Child(0)], &[be(&[2, 1, N, 0, 0])]),
            ],
        );
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"ccmp", &[0, 1])],
            &[(1, &[delta]), (5, &[glyph_sets])],
        );
        assert_eq!(shaped(&read_all(&gsub).unwrap(), &[M, N]), [M, N]);
    }

    #[test]
    fn a_table_without_ccmp_has_none() {
        let [_, _, ligatures] = deletions_and_unknown_flags();
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(ligatures.0, &ligatures.1)],
        );
        assert!(read_all(&gsub).is_none());
    }

    #[test]
    fn rules_and_contexts_are_charged_to_the_budget() {
        let gsub = emoji_gsub(2);
        let mut budget = 1 << 20;
        read(&gsub, 100, |_| 0, &mut budget).unwrap();
        let used = (1 << 20) - budget;
        assert!(used > 100, "{used}");
        let mut short = used - 1;
        assert!(read(&gsub, 100, |_| 0, &mut short).is_err());
    }

    #[test]
    fn malformed_contextual_lookups_do_not_panic_and_end() {
        let mut nested = vec![(0, 0); 9];
        nested.extend([(5, 0), (0, 9)]);
        let looping = covered_context(&[&[M]], &nested);
        let overlong = packed(
            &[Value(2), Child(0), Value(0), Value(0xFFFF)],
            &[coverage(&[M])],
        );
        let chained_overlong = packed(&[Value(3), Value(0xFFFF), Value(0xFFFF)], &[]);
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"ccmp", &[0, 1, 2])],
            &[(5, &[looping]), (5, &[overlong]), (6, &[chained_overlong])],
        );
        for end in 0..gsub.len() {
            if let Some(ccmp) = read_all(&gsub[..end]) {
                ccmp.substitute(&mut vec![M, N, M]);
            }
        }
        let ccmp = read_all(&gsub).unwrap();
        assert!(!ccmp.substitute(&mut vec![M, N, M]));
        let mut glyphs = vec![N, ONE];
        assert!(ccmp.substitute(&mut glyphs));
        assert_eq!(glyphs, [N, ONE]);
    }

    #[test]
    fn null_class_sets_and_class_definitions_are_absent_not_read_from_the_subtable_start() {
        for (kind, class_defs, rule) in [
            (
                5,
                vec![classes(&[(SELECTOR, SELECTOR, 1)])],
                vec![1, 1, 0, 0],
            ),
            (
                6,
                vec![vec![], classes(&[(SELECTOR, SELECTOR, 1)]), vec![]],
                vec![0, 1, 0, 1, 0, 0],
            ),
        ] {
            let context = class_context(&[SELECTOR], &class_defs, &[&[], &[rule]]);
            let gsub = table(
                &[(b"DFLT", Some(&[0]))],
                &[(b"ccmp", &[1])],
                &[(2, &[multiple(&[(SELECTOR, &[])])]), (kind, &[context])],
            );
            let ccmp = read_all(&gsub).unwrap();
            let [Subtable::Context(read)] = ccmp.lookup(1) else {
                panic!("type {kind}: {:?}", ccmp.lookup(1));
            };
            assert_eq!(read.rules.len(), 1, "type {kind}: {:?}", read.rules);
            assert!(read.classes[BACKTRACK].is_empty() && read.classes[LOOKAHEAD].is_empty());
            assert_eq!(shaped(&ccmp, &[ONE, SELECTOR, KEYCAP]), [ONE, KEYCAP]);
        }
    }

    #[test]
    fn a_contextual_deletion_does_not_skip_the_glyph_that_moves_into_its_place() {
        let chain = covered_chain([&[&[THUMB]], &[&[TONE]], &[]], &[(0, 0)]);
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"ccmp", &[1])],
            &[(2, &[multiple(&[(TONE, &[])])]), (6, &[chain])],
        );
        let ccmp = read_all(&gsub).unwrap();
        assert_eq!(shaped(&ccmp, &[THUMB, TONE, TONE, TONE]), [THUMB]);
        assert_eq!(shaped(&ccmp, &[TONE, THUMB, TONE, M]), [TONE, THUMB, M]);
    }

    #[test]
    fn a_lookup_that_keeps_growing_the_text_stops() {
        let growing = || multiple(&[(M, &[M; 40])]);
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"ccmp", &[0, 1])],
            &[(2, &[growing()]), (2, &[growing()])],
        );
        let ccmp = read_all(&gsub).unwrap();
        assert!(!ccmp.substitute(&mut vec![M]));
        assert!(ccmp.substitute(&mut vec![N]));
    }
}
