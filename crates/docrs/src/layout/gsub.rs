use super::fonts::{Parsed, be16};
use super::gpos::{charge, feature_lookups, offset, subtables};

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
const MAX_GLYPH_RULES: usize = 1 << 16;
const MAX_RULES: usize = 1024;

pub(super) struct GlyphRule {
    pub(super) lookup: u16,
    pub(super) features: u8,
    pub(super) glyphs: Vec<u16>,
    pub(super) ligature: u16,
}

pub(super) fn ligature_rules(
    table: &[u8],
    glyphs: u32,
    budget: &mut usize,
) -> Parsed<Vec<GlyphRule>> {
    let mut out = Vec::new();
    let lookups = feature_lookups(table, &FEATURES, budget)?.unwrap_or_default();
    for (index, lookup, features) in lookups {
        for subtable in subtables(table, lookup, LIGATURE_SUBSTITUTION, EXTENSION, budget)? {
            let rules = Rules {
                lookup: index,
                features,
                glyphs,
            };
            read_subtable(table, subtable, rules, &mut out, budget)?;
        }
    }
    Ok(out)
}

pub(super) fn ligatures_of(
    table: &[u8],
    at: usize,
    glyphs: u32,
    budget: &mut usize,
) -> Parsed<Vec<(Vec<u16>, u16)>> {
    let rules = Rules {
        lookup: 0,
        features: 0,
        glyphs,
    };
    let mut out = Vec::new();
    read_subtable(table, at, rules, &mut out, budget)?;
    Ok(out
        .into_iter()
        .map(|rule| (rule.glyphs, rule.ligature))
        .collect())
}

#[derive(Clone, Copy)]
struct Rules {
    lookup: u16,
    features: u8,
    glyphs: u32,
}

fn read_subtable(
    table: &[u8],
    at: usize,
    rules: Rules,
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
            let glyphs = [vec![first], rest].concat();
            let known = |glyph: &u16| u32::from(*glyph) < rules.glyphs;
            if !known(&glyph) || !glyphs.iter().all(known) {
                continue;
            }
            if out.len() == MAX_GLYPH_RULES {
                return Ok(());
            }
            out.push(GlyphRule {
                lookup: rules.lookup,
                features: rules.features,
                glyphs,
                ligature: glyph,
            });
        }
    }
    Ok(())
}

pub(super) fn covered(table: &[u8], at: usize, budget: &mut usize) -> Parsed<Vec<(usize, u16)>> {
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
pub(crate) const JOINED: u32 = 0x4000_0000;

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
    by_first: Box<[u16]>,
    components: Box<[u32]>,
    advances: Box<[u16]>,
    glyphs: Box<[u16]>,
    kerns_like: Box<[u8]>,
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
        kerns_like: Vec<u8>,
    ) -> Option<Ligatures> {
        let mut components = Vec::new();
        let packed: Vec<Rule> = rules
            .into_iter()
            .filter(|rule| rule.keys.len() >= 2 && usize::from(rule.ligature) < advances.len())
            .take(MAX_RULES)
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
        let mut by_first: Vec<u16> = (0..packed.len() as u16).collect();
        by_first.sort_by_key(|at| {
            (
                packed[usize::from(*at)].lookup,
                packed[usize::from(*at)].first,
            )
        });
        let features = packed.iter().fold(0, |all, rule| all | rule.features);
        (features != 0).then(|| Ligatures {
            rules: packed.into(),
            by_first: by_first.into(),
            components: components.into(),
            advances: advances.into(),
            glyphs: glyphs.into(),
            kerns_like: kerns_like.into(),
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

    pub(super) fn kerns_as(&self, key: u32, side: usize) -> Option<u32> {
        let index = ligature_index(key);
        if index.is_some_and(|index| {
            self.kerns_like
                .get(index)
                .is_none_or(|flags| flags & (1 << side) == 0)
        }) {
            return None;
        }
        let mut key = key;
        for _ in 0..=self.rules.len() {
            let Some(index) = ligature_index(key) else {
                return Some(key);
            };
            let rule = self
                .rules
                .iter()
                .find(|rule| usize::from(rule.ligature) == index)?;
            key = match side {
                0 => self.components[(rule.rest + u32::from(rule.count) - 1) as usize],
                _ => rule.first,
            };
        }
        None
    }

    pub(super) fn with_advances(&self, advance: impl Fn(u16) -> u16) -> Ligatures {
        Ligatures {
            rules: self.rules.clone(),
            by_first: self.by_first.clone(),
            components: self.components.clone(),
            advances: self.glyphs.iter().map(|glyph| advance(*glyph)).collect(),
            glyphs: self.glyphs.clone(),
            kerns_like: self.kerns_like.clone(),
            features: self.features,
        }
    }

    pub(super) fn glyphs(&self) -> &[u16] {
        &self.glyphs
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        size_of::<Ligatures>()
            + self.rules.len() * (size_of::<Rule>() + 2)
            + self.components.len() * 4
            + (self.advances.len() + self.glyphs.len()) * 2
            + self.kerns_like.len()
    }

    pub(crate) fn ligate(&self, features: u8, text: &[u32]) -> Option<Vec<Cluster>> {
        let mut clusters: Vec<Cluster> =
            text.iter().map(|&key| Cluster { key, chars: 1 }).collect();
        let mut formed = false;
        let rule = |at: &u16| &self.rules[usize::from(*at)];
        for lookup in self
            .by_first
            .chunk_by(|a, b| rule(a).lookup == rule(b).lookup)
        {
            if rule(&lookup[0]).features & features == 0 {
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

    fn matching(&self, lookup: &[u16], clusters: &[Cluster]) -> Option<Rule> {
        let first = clusters[0].key;
        let rule = |at: &u16| &self.rules[usize::from(*at)];
        let from = lookup.partition_point(|at| rule(at).first < first);
        let to = lookup.partition_point(|at| rule(at).first <= first);
        lookup[from..to]
            .iter()
            .map(rule)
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
    let mut glyphs: Vec<u16> = Vec::new();
    let mut reached = GlyphSet::default();
    let mut formed = GlyphSet::default();
    for (_, glyph) in mapping {
        reached.insert(*glyph);
    }
    let work = rules.iter().map(|rule| rule.glyphs.len()).sum::<usize>();
    let mut grown = true;
    while grown {
        grown = false;
        charge(budget, work)?;
        for rule in &rules {
            let ready = rule.glyphs.iter().all(|glyph| reached.has(*glyph));
            if glyphs.len() < most && ready && !formed.has(rule.ligature) {
                glyphs.push(rule.ligature);
                formed.insert(rule.ligature);
                reached.insert(rule.ligature);
                grown = true;
            }
        }
    }
    let index_of = |glyph: u16| glyphs.iter().position(|g| *g == glyph);
    let keys_of = |glyph: u16| -> Vec<u32> {
        let letters = mapping.iter().filter(|(_, mapped)| *mapped == glyph);
        let ligature = index_of(glyph).map(|index| LIGATURE + index as u32);
        letters.map(|(c, _)| *c).chain(ligature).collect()
    };
    let mut out = Vec::new();
    for rule in rules {
        let Some(ligature) = index_of(rule.ligature) else {
            continue;
        };
        let ligature = ligature as u16;
        let mut sequences: Vec<Vec<u32>> = vec![Vec::new()];
        for (length, glyph) in rule.glyphs.iter().enumerate() {
            let keys = keys_of(*glyph);
            let written = sequences.len() * keys.len();
            if out.len() + written > MAX_RULES {
                return Ok(finish(out, glyphs, advance));
            }
            charge(budget, written * (length + 1))?;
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
    Ok(finish(out, glyphs, advance))
}

fn finish(
    rules: Vec<KeyRule>,
    glyphs: Vec<u16>,
    advance: impl Fn(u16) -> u16,
) -> Option<Ligatures> {
    let advances = glyphs.iter().map(|glyph| advance(*glyph)).collect();
    Ligatures::new(rules, advances, glyphs, Vec::new())
}

struct GlyphSet(Vec<u64>);

impl Default for GlyphSet {
    fn default() -> GlyphSet {
        GlyphSet(vec![0; 1 << 10])
    }
}

impl GlyphSet {
    fn insert(&mut self, glyph: u16) {
        self.0[usize::from(glyph >> 6)] |= 1 << (glyph & 63);
    }

    fn has(&self, glyph: u16) -> bool {
        self.0[usize::from(glyph >> 6)] & (1 << (glyph & 63)) != 0
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::layout::gpos::tests::{be, table};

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
        ligature_rules(table, u32::MAX, &mut budget)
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
    fn ccmp_lookups_are_not_read_as_ligatures() {
        let gsub = table(
            &[(b"DFLT", Some(&[0, 1]))],
            &[(b"ccmp", &[0]), (b"liga", &[1])],
            &[
                (4, &[ligature_subtable(&[(1, &[(&[2], 10)])])]),
                (4, &[ligature_subtable(&[(3, &[(&[4], 11)])])]),
            ],
        );
        assert_eq!(rules(&gsub), [(1, LIGA, vec![3, 4], 11)]);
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
