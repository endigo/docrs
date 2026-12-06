use std::collections::BTreeMap;

use super::fonts::{Parsed, be16, be32};
use super::gpos::{charge, language_system, offset};

pub(crate) const LIGA: u8 = 1;
pub(crate) const CALT: u8 = 2;
pub(crate) const HLIG: u8 = 4;
pub(crate) const DLIG: u8 = 8;

const FEATURES: [(&[u8; 4], u8); 4] = [
    (b"liga", LIGA),
    (b"calt", CALT),
    (b"hlig", HLIG),
    (b"dlig", DLIG),
];

const LIGATURE_SUBSTITUTION: u16 = 4;
const EXTENSION: u16 = 7;

pub(super) struct GlyphRule {
    pub(super) lookup: u16,
    pub(super) features: u8,
    pub(super) glyphs: Vec<u16>,
    pub(super) ligature: u16,
}

pub(super) fn ligature_rules(table: &[u8], budget: &mut usize) -> Parsed<Vec<GlyphRule>> {
    let mut out = Vec::new();
    for (index, (lookup, features)) in ligature_lookups(table, budget)? {
        for subtable in subtables(table, lookup, budget)? {
            read_subtable(table, subtable, index, features, &mut out, budget)?;
        }
    }
    Ok(out)
}

fn ligature_lookups(table: &[u8], budget: &mut usize) -> Parsed<BTreeMap<u16, (usize, u8)>> {
    let mut out = BTreeMap::new();
    let (Some(language), Some(features), Some(list)) = (
        language_system(table),
        offset(table, 0, 6),
        offset(table, 0, 8),
    ) else {
        return Ok(out);
    };
    let lookup_count = be16(table, list).unwrap_or(0);
    for k in 0..usize::from(be16(table, language + 4).unwrap_or(0)) {
        charge(budget, 1)?;
        let Some(index) = be16(table, language + 6 + 2 * k) else {
            break;
        };
        let record = features + 2 + 6 * usize::from(index);
        let Some(bit) = FEATURES
            .iter()
            .find(|(tag, _)| table.get(record..record + 4) == Some(tag.as_slice()))
            .map(|(_, bit)| *bit)
        else {
            continue;
        };
        let Some(feature) = offset(table, features, record + 4) else {
            continue;
        };
        for j in 0..usize::from(be16(table, feature + 2).unwrap_or(0)) {
            charge(budget, 1)?;
            let Some(index) = be16(table, feature + 4 + 2 * j).filter(|i| *i < lookup_count) else {
                break;
            };
            if let Some(lookup) = offset(table, list, list + 2 + 2 * usize::from(index)) {
                out.entry(index).or_insert((lookup, 0)).1 |= bit;
            }
        }
    }
    Ok(out)
}

fn subtables(table: &[u8], lookup: usize, budget: &mut usize) -> Parsed<Vec<usize>> {
    let kind = be16(table, lookup);
    let mut out = Vec::new();
    for k in 0..usize::from(be16(table, lookup + 4).unwrap_or(0)) {
        charge(budget, 1)?;
        let Some(at) = offset(table, lookup, lookup + 6 + 2 * k) else {
            continue;
        };
        let subtable = match kind {
            Some(LIGATURE_SUBSTITUTION) => Some(at),
            Some(EXTENSION) if be16(table, at + 2) == Some(LIGATURE_SUBSTITUTION) => {
                be32(table, at + 4)
                    .and_then(|to| at.checked_add(usize::try_from(to).ok()?))
                    .filter(|to| *to < table.len())
            }
            _ => None,
        };
        out.extend(subtable);
    }
    Ok(out)
}

fn read_subtable(
    table: &[u8],
    at: usize,
    lookup: u16,
    features: u8,
    out: &mut Vec<GlyphRule>,
    budget: &mut usize,
) -> Parsed<()> {
    let (Some(1), Some(coverage), Some(sets)) = (
        be16(table, at),
        offset(table, at, at + 2),
        be16(table, at + 4),
    ) else {
        return Ok(());
    };
    for (index, first) in covered(table, coverage, budget)? {
        if index >= usize::from(sets) {
            continue;
        }
        let Some(set) = offset(table, at, at + 6 + 2 * index) else {
            continue;
        };
        for j in 0..usize::from(be16(table, set).unwrap_or(0)) {
            charge(budget, 1)?;
            let Some(ligature) = offset(table, set, set + 2 + 2 * j) else {
                continue;
            };
            let (Some(glyph), Some(count)) = (be16(table, ligature), be16(table, ligature + 2))
            else {
                continue;
            };
            charge(budget, usize::from(count))?;
            let rest: Option<Vec<u16>> = (1..usize::from(count))
                .map(|m| be16(table, ligature + 2 + 2 * m))
                .collect();
            let Some(rest) = rest.filter(|rest| !rest.is_empty()) else {
                continue;
            };
            out.push(GlyphRule {
                lookup,
                features,
                glyphs: [vec![first], rest].concat(),
                ligature: glyph,
            });
        }
    }
    Ok(())
}

fn covered(table: &[u8], at: usize, budget: &mut usize) -> Parsed<Vec<(usize, u16)>> {
    let count = usize::from(be16(table, at + 2).unwrap_or(0));
    charge(budget, count)?;
    let mut out = Vec::new();
    match be16(table, at) {
        Some(1) => {
            for k in 0..count {
                out.extend(be16(table, at + 4 + 2 * k).map(|glyph| (k, glyph)));
            }
        }
        Some(2) => {
            for k in 0..count {
                let range = at + 4 + 6 * k;
                let (Some(start), Some(end), Some(index)) = (
                    be16(table, range),
                    be16(table, range + 2),
                    be16(table, range + 4),
                ) else {
                    break;
                };
                charge(budget, usize::from(end.saturating_sub(start)))?;
                for glyph in start..=end {
                    out.push((usize::from(index) + usize::from(glyph - start), glyph));
                }
            }
        }
        _ => {}
    }
    Ok(out)
}

pub(crate) const LIGATURE: u32 = 0x8000_0000;

pub(super) struct KeyRule {
    pub(super) lookup: u16,
    pub(super) features: u8,
    pub(super) keys: Vec<u32>,
    pub(super) ligature: u16,
}

#[derive(Debug, Clone, Copy)]
struct Rule {
    first: u32,
    rest: u32,
    count: u16,
    lookup: u16,
    features: u8,
    ligature: u16,
}

#[derive(Debug)]
pub(crate) struct Ligatures {
    rules: Box<[Rule]>,
    components: Box<[u32]>,
    advances: Box<[u16]>,
    glyphs: Box<[u16]>,
    features: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cluster {
    pub(crate) key: u32,
    pub(crate) chars: usize,
}

impl Ligatures {
    pub(super) fn new(
        rules: Vec<KeyRule>,
        advances: Vec<u16>,
        glyphs: Vec<u16>,
    ) -> Option<Ligatures> {
        let mut components = Vec::new();
        let mut packed: Vec<Rule> = rules
            .into_iter()
            .filter(|rule| rule.keys.len() >= 2 && usize::from(rule.ligature) < advances.len())
            .map(|rule| {
                let rest = components.len() as u32;
                components.extend_from_slice(&rule.keys[1..]);
                Rule {
                    first: rule.keys[0],
                    rest,
                    count: (rule.keys.len() - 1) as u16,
                    lookup: rule.lookup,
                    features: rule.features,
                    ligature: rule.ligature,
                }
            })
            .collect();
        packed.sort_by_key(|rule| (rule.lookup, rule.first));
        let features = packed.iter().fold(0, |all, rule| all | rule.features);
        (features != 0).then(|| Ligatures {
            rules: packed.into(),
            components: components.into(),
            advances: advances.into(),
            glyphs: glyphs.into(),
            features,
        })
    }

    pub(crate) fn offers(&self, features: u8) -> bool {
        self.features & features != 0
    }

    pub(super) fn advance(&self, key: u32) -> Option<u16> {
        self.advances.get(ligature_index(key)?).copied()
    }

    pub(super) fn glyph(&self, key: u32) -> Option<u16> {
        self.glyphs.get(ligature_index(key)?).copied()
    }

    pub(super) fn with_advances(&self, advance: impl Fn(u16) -> u16) -> Ligatures {
        Ligatures {
            rules: self.rules.clone(),
            components: self.components.clone(),
            advances: self.glyphs.iter().map(|glyph| advance(*glyph)).collect(),
            glyphs: self.glyphs.clone(),
            features: self.features,
        }
    }

    pub(super) fn glyphs(&self) -> &[u16] {
        &self.glyphs
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        size_of::<Ligatures>()
            + self.rules.len() * size_of::<Rule>()
            + self.components.len() * 4
            + (self.advances.len() + self.glyphs.len()) * 2
    }

    pub(crate) fn ligate(&self, features: u8, text: &[u32]) -> Option<Vec<Cluster>> {
        let mut clusters: Vec<Cluster> =
            text.iter().map(|&key| Cluster { key, chars: 1 }).collect();
        let mut formed = false;
        for lookup in self.rules.chunk_by(|a, b| a.lookup == b.lookup) {
            if lookup[0].features & features == 0 {
                continue;
            }
            let mut out = Vec::with_capacity(clusters.len());
            let mut at = 0;
            while at < clusters.len() {
                match self.matching(lookup, &clusters[at..]) {
                    Some(rule) => {
                        let taken = &clusters[at..=at + usize::from(rule.count)];
                        out.push(Cluster {
                            key: LIGATURE + u32::from(rule.ligature),
                            chars: taken.iter().map(|c| c.chars).sum(),
                        });
                        at += taken.len();
                        formed = true;
                    }
                    None => {
                        out.push(clusters[at]);
                        at += 1;
                    }
                }
            }
            clusters = out;
        }
        formed.then_some(clusters)
    }

    fn matching(&self, lookup: &[Rule], clusters: &[Cluster]) -> Option<Rule> {
        let first = clusters[0].key;
        let start = lookup.partition_point(|rule| rule.first < first);
        lookup[start..]
            .iter()
            .take_while(|rule| rule.first == first)
            .find(|rule| {
                let rest = rule.rest as usize;
                let wanted = &self.components[rest..rest + usize::from(rule.count)];
                clusters.len() > wanted.len()
                    && wanted.iter().zip(&clusters[1..]).all(|(w, c)| *w == c.key)
            })
            .copied()
    }
}

fn ligature_index(key: u32) -> Option<usize> {
    key.checked_sub(LIGATURE).map(|index| index as usize)
}

pub(super) fn by_code_point(
    rules: Vec<GlyphRule>,
    mapping: &[(u32, u16)],
    most: usize,
    advance: impl Fn(u16) -> u16,
    budget: &mut usize,
) -> Parsed<Option<Ligatures>> {
    let mapped: std::collections::HashSet<u16> = mapping.iter().map(|(_, glyph)| *glyph).collect();
    let mut ligatures: BTreeMap<u16, u16> = BTreeMap::new();
    let mut glyphs = Vec::new();
    let mut grown = true;
    while grown {
        grown = false;
        charge(budget, rules.len())?;
        for rule in &rules {
            let reached = rule
                .glyphs
                .iter()
                .all(|glyph| mapped.contains(glyph) || ligatures.contains_key(glyph));
            if glyphs.len() < most && reached && !ligatures.contains_key(&rule.ligature) {
                ligatures.insert(rule.ligature, glyphs.len() as u16);
                glyphs.push(rule.ligature);
                grown = true;
            }
        }
    }
    let wanted: std::collections::HashSet<u16> = rules
        .iter()
        .flat_map(|rule| rule.glyphs.iter().copied())
        .collect();
    let mut code_points: std::collections::HashMap<u16, Vec<u32>> = Default::default();
    for (c, glyph) in mapping {
        if wanted.contains(glyph) {
            code_points.entry(*glyph).or_default().push(*c);
        }
    }
    let keys_of = |glyph: u16| -> Vec<u32> {
        let mut keys = code_points.get(&glyph).cloned().unwrap_or_default();
        keys.extend(
            ligatures
                .get(&glyph)
                .map(|index| LIGATURE + u32::from(*index)),
        );
        keys
    };
    let mut out = Vec::new();
    for rule in rules {
        let Some(&ligature) = ligatures.get(&rule.ligature) else {
            continue;
        };
        let mut sequences: Vec<Vec<u32>> = vec![Vec::new()];
        for glyph in &rule.glyphs {
            let keys = keys_of(*glyph);
            charge(budget, sequences.len() * keys.len())?;
            sequences = sequences
                .iter()
                .flat_map(|sequence| {
                    keys.iter()
                        .map(move |key| [sequence.as_slice(), &[*key]].concat())
                })
                .collect();
        }
        out.extend(sequences.into_iter().map(|keys| KeyRule {
            lookup: rule.lookup,
            features: rule.features,
            keys,
            ligature,
        }));
    }
    let advances = glyphs.iter().map(|glyph| advance(*glyph)).collect();
    Ok(Ligatures::new(out, advances, glyphs))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::layout::gpos::tests::table;

    fn be(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    type Set<'a> = &'a [(&'a [u16], u16)];

    pub(in crate::layout) fn ligature_subtable(firsts: &[(u16, Set)]) -> Vec<u8> {
        let head = 6 + 2 * firsts.len();
        let coverage = [
            be(&[1, firsts.len() as u16]),
            be(&firsts.iter().map(|(g, _)| *g).collect::<Vec<_>>()),
        ]
        .concat();
        let sets: Vec<Vec<u8>> = firsts
            .iter()
            .map(|(_, ligatures)| {
                let mut at = 2 + 2 * ligatures.len();
                let mut set = be(&[ligatures.len() as u16]);
                let mut bodies = Vec::new();
                for (rest, glyph) in *ligatures {
                    set.extend(be(&[at as u16]));
                    let body = [be(&[*glyph, rest.len() as u16 + 1]), be(rest)].concat();
                    at += body.len();
                    bodies.extend(body);
                }
                [set, bodies].concat()
            })
            .collect();
        let mut out = be(&[1, head as u16, firsts.len() as u16]);
        let mut at = head + coverage.len();
        for set in &sets {
            out.extend(be(&[at as u16]));
            at += set.len();
        }
        [out, coverage, sets.concat()].concat()
    }

    fn extension(subtable: Vec<u8>) -> Vec<u8> {
        [be(&[1, LIGATURE_SUBSTITUTION, 0, 8]), subtable].concat()
    }

    fn rules(table: &[u8]) -> Vec<(u16, u8, Vec<u16>, u16)> {
        let mut budget = 1 << 20;
        ligature_rules(table, &mut budget)
            .unwrap()
            .into_iter()
            .map(|rule| (rule.lookup, rule.features, rule.glyphs, rule.ligature))
            .collect()
    }

    #[test]
    fn ligature_lookups_of_the_wanted_features_are_read_through_extensions() {
        let gsub = table(
            &[(b"latn", Some(&[0, 1, 2]))],
            &[(b"liga", &[0]), (b"dlig", &[1]), (b"smcp", &[2])],
            &[
                (
                    4,
                    &[ligature_subtable(&[(1, &[(&[2], 10), (&[1, 2], 11)])])],
                ),
                (7, &[extension(ligature_subtable(&[(3, &[(&[4], 12)])]))]),
                (4, &[ligature_subtable(&[(5, &[(&[6], 13)])])]),
            ],
        );
        assert_eq!(
            rules(&gsub),
            [
                (0, LIGA, vec![1, 2], 10),
                (0, LIGA, vec![1, 1, 2], 11),
                (1, DLIG, vec![3, 4], 12),
            ]
        );
    }

    #[test]
    fn a_table_cut_short_reads_what_it_holds() {
        let gsub = table(
            &[(b"DFLT", Some(&[0]))],
            &[(b"liga", &[0])],
            &[(4, &[ligature_subtable(&[(1, &[(&[2], 10)])])])],
        );
        for end in 0..gsub.len() {
            rules(&gsub[..end]);
        }
        assert_eq!(rules(&gsub).len(), 1);
    }

    fn shaped(ligatures: &Ligatures, features: u8, text: &str) -> Option<Vec<(u32, usize)>> {
        let text: Vec<u32> = text.chars().map(|c| c as u32).collect();
        ligatures
            .ligate(features, &text)
            .map(|clusters| clusters.iter().map(|c| (c.key, c.chars)).collect())
    }

    #[test]
    fn lookups_apply_in_turn_and_a_later_one_joins_an_earlier_ligature() {
        let mapping = [('f' as u32, 1), ('i' as u32, 2), ('l' as u32, 3)];
        let glyph_rules = vec![
            GlyphRule {
                lookup: 0,
                features: LIGA,
                glyphs: vec![1, 1],
                ligature: 10,
            },
            GlyphRule {
                lookup: 1,
                features: LIGA,
                glyphs: vec![10, 2],
                ligature: 11,
            },
            GlyphRule {
                lookup: 2,
                features: DLIG,
                glyphs: vec![1, 3],
                ligature: 12,
            },
        ];
        let mut budget = 1 << 20;
        let ligatures = by_code_point(glyph_rules, &mapping, 8, |glyph| glyph * 100, &mut budget)
            .unwrap()
            .unwrap();
        let (ff, ffi) = (LIGATURE, LIGATURE + 1);
        assert_eq!(shaped(&ligatures, LIGA, "ffi"), Some(vec![(ffi, 3)]));
        assert_eq!(
            shaped(&ligatures, LIGA, "ff fi"),
            Some(vec![
                (ff, 2),
                (' ' as u32, 1),
                ('f' as u32, 1),
                ('i' as u32, 1)
            ])
        );
        assert_eq!(shaped(&ligatures, LIGA, "fl"), None);
        assert_eq!(shaped(&ligatures, DLIG, "ffi"), None);
        assert_eq!(shaped(&ligatures, LIGA, "f\u{AD}fi"), None);
        assert_eq!(ligatures.advance(ffi), Some(1100));
        assert_eq!(ligatures.glyph(ffi), Some(11));
    }

    #[test]
    fn only_ligatures_the_mapped_letters_reach_are_kept_up_to_the_cap() {
        let rule = |glyphs: Vec<u16>, ligature| GlyphRule {
            lookup: 0,
            features: LIGA,
            glyphs,
            ligature,
        };
        let mapping = [('f' as u32, 1), ('i' as u32, 2)];
        let rules = || {
            vec![
                rule(vec![1, 9], 10),
                rule(vec![1, 2], 11),
                rule(vec![1, 1], 12),
            ]
        };
        let kept = |most| {
            let mut budget = 1 << 20;
            by_code_point(rules(), &mapping, most, |_| 500, &mut budget)
                .unwrap()
                .map(|ligatures| ligatures.glyphs().to_vec())
        };
        assert_eq!(kept(8), Some(vec![11, 12]));
        assert_eq!(kept(1), Some(vec![11]));
        assert_eq!(kept(0), None);
    }
}
