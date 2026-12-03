//! Pair kerning from an OpenType `GPOS` table: the `kern` feature's pair
//! adjustment lookups (type 2, or type 9 extensions of them), read as the
//! first glyph's x advance between given glyphs. Lookup flags, value
//! record 2, device and variation tables are not read.

use std::collections::{BTreeSet, HashMap};

use super::fonts::{FontError, Parsed, be16, be32};

const PAIR_ADJUSTMENT: u16 = 2;
const EXTENSION: u16 = 9;

/// The `kern` feature's non-zero adjustments between pairs of `glyphs`
/// (sorted), in font units, lookups adding up; `None` when the table has
/// no `kern` feature for Latin text. Every feature and lookup index,
/// subtable and glyph looked up is charged to `budget`.
pub(super) fn kerning(
    table: &[u8],
    glyphs: &[u16],
    budget: &mut usize,
) -> Parsed<Option<HashMap<(u16, u16), i16>>> {
    let Some(lookups) = kern_lookups(table, budget)? else {
        return Ok(None);
    };
    let mut sums: HashMap<(u16, u16), i32> = HashMap::new();
    for lookup in lookups {
        let mut found = HashMap::new();
        for subtable in subtables(table, lookup, budget)? {
            pairs(table, subtable, glyphs, &mut found, budget)?;
        }
        for (pair, value) in found {
            *sums.entry(pair).or_default() += i32::from(value);
        }
    }
    Ok(Some(
        sums.into_iter()
            .filter(|(_, value)| *value != 0)
            .map(|(pair, value)| (pair, value.clamp(i16::MIN.into(), i16::MAX.into()) as i16))
            .collect(),
    ))
}

fn charge(budget: &mut usize, work: usize) -> Parsed<()> {
    *budget = budget.checked_sub(work).ok_or(FontError::TooLarge)?;
    Ok(())
}

/// `base` plus the 16-bit offset at `at`, when that lands inside the table.
fn offset(table: &[u8], base: usize, at: usize) -> Option<usize> {
    let to = base.checked_add(usize::from(be16(table, at)?))?;
    (to < table.len()).then_some(to)
}

/// The default language system of the Latin script, else of the default
/// script: text is set as Latin.
fn language_system(table: &[u8]) -> Option<usize> {
    let scripts = offset(table, 0, 4)?;
    let count = usize::from(be16(table, scripts)?);
    [b"latn", b"DFLT"].into_iter().find_map(|tag| {
        let record = (0..count)
            .map(|k| scripts + 2 + 6 * k)
            .find(|record| table.get(*record..record + 4) == Some(tag.as_slice()))?;
        let script = offset(table, scripts, record + 4)?;
        be16(table, script)
            .filter(|at| *at != 0)
            .and_then(|_| offset(table, script, script))
    })
}

/// The offsets of the lookups of the language system's `kern` features;
/// `None` when it has none.
fn kern_lookups(table: &[u8], budget: &mut usize) -> Parsed<Option<BTreeSet<usize>>> {
    let (Some(language), Some(features), Some(list)) = (
        language_system(table),
        offset(table, 0, 6),
        offset(table, 0, 8),
    ) else {
        return Ok(None);
    };
    let lookup_count = usize::from(be16(table, list).unwrap_or(0));
    let mut out = None;
    for k in 0..usize::from(be16(table, language + 4).unwrap_or(0)) {
        charge(budget, 1)?;
        let Some(index) = be16(table, language + 6 + 2 * k) else {
            break;
        };
        let record = features + 2 + 6 * usize::from(index);
        if table.get(record..record + 4) != Some(b"kern".as_slice()) {
            continue;
        }
        let lookups: &mut BTreeSet<usize> = out.get_or_insert_with(BTreeSet::new);
        let Some(feature) = offset(table, features, record + 4) else {
            continue;
        };
        for j in 0..usize::from(be16(table, feature + 2).unwrap_or(0)) {
            charge(budget, 1)?;
            let Some(index) = be16(table, feature + 4 + 2 * j).map(usize::from) else {
                break;
            };
            if let Some(lookup) = (index < lookup_count)
                .then(|| offset(table, list, list + 2 + 2 * index))
                .flatten()
            {
                lookups.insert(lookup);
            }
        }
    }
    Ok(out)
}

/// The offsets of a lookup's pair adjustment subtables.
fn subtables(table: &[u8], lookup: usize, budget: &mut usize) -> Parsed<Vec<usize>> {
    let kind = be16(table, lookup);
    let mut out = Vec::new();
    for k in 0..usize::from(be16(table, lookup + 4).unwrap_or(0)) {
        charge(budget, 1)?;
        let Some(at) = offset(table, lookup, lookup + 6 + 2 * k) else {
            continue;
        };
        let subtable = match kind {
            Some(PAIR_ADJUSTMENT) => Some(at),
            Some(EXTENSION) if be16(table, at + 2) == Some(PAIR_ADJUSTMENT) => be32(table, at + 4)
                .and_then(|to| at.checked_add(usize::try_from(to).ok()?))
                .filter(|to| *to < table.len()),
            _ => None,
        };
        out.extend(subtable);
    }
    Ok(out)
}

/// A subtable's adjustments, for pairs no earlier subtable of its lookup
/// gave one (format 1 only for the pairs it lists, format 2 for every pair
/// whose first glyph it covers).
fn pairs(
    table: &[u8],
    at: usize,
    glyphs: &[u16],
    found: &mut HashMap<(u16, u16), i16>,
    budget: &mut usize,
) -> Parsed<()> {
    charge(budget, glyphs.len())?;
    let field = |offset: usize| be16(table, at + offset);
    let (Some(format), Some(coverage), Some(first), Some(second)) =
        (field(0), offset(table, at, at + 2), field(4), field(6))
    else {
        return Ok(());
    };
    let advance = (first & 4 != 0).then(|| 2 * (first & 3).count_ones() as usize);
    let record = 2 * ((first & 0xFF).count_ones() + (second & 0xFF).count_ones()) as usize;
    let pair_sets = usize::from(field(8).unwrap_or(0));
    for &left in glyphs {
        let Some(covered) = coverage_index(table, coverage, left) else {
            continue;
        };
        charge(budget, glyphs.len())?;
        let set = match format {
            1 if covered < pair_sets => offset(table, at, at + 10 + 2 * covered),
            1 => continue,
            2 => None,
            _ => return Ok(()),
        };
        for &right in glyphs {
            if found.contains_key(&(left, right)) {
                continue;
            }
            let values = match set {
                Some(set) => pair_set_record(table, set, right, 2 + record),
                None if format == 1 => break,
                None => class_record(table, at, left, right, record),
            };
            let Some(values) = values else {
                continue;
            };
            let value = advance
                .and_then(|offset| be16(table, values.checked_add(offset)?))
                .unwrap_or(0) as i16;
            found.insert((left, right), value);
        }
    }
    Ok(())
}

/// The values of `right`'s record in a format 1 pair set.
fn pair_set_record(table: &[u8], set: usize, right: u16, size: usize) -> Option<usize> {
    let count = usize::from(be16(table, set)?);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        let record = set.checked_add(2 + middle.checked_mul(size)?)?;
        match be16(table, record)?.cmp(&right) {
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
            std::cmp::Ordering::Equal => return Some(record + 2),
        }
    }
    None
}

/// The values of the class pair of `left` and `right` in a format 2 subtable.
fn class_record(table: &[u8], at: usize, left: u16, right: u16, size: usize) -> Option<usize> {
    let first = class_of(table, offset(table, at, at + 8)?, left);
    let second = class_of(table, offset(table, at, at + 10)?, right);
    let (classes1, classes2) = (be16(table, at + 12)?, be16(table, at + 14)?);
    if first >= classes1 || second >= classes2 {
        return None;
    }
    let index = usize::from(first)
        .checked_mul(usize::from(classes2))?
        .checked_add(usize::from(second))?;
    at.checked_add(16)?.checked_add(index.checked_mul(size)?)
}

/// A glyph's index in a coverage table (formats 1 and 2, sorted).
fn coverage_index(table: &[u8], at: usize, glyph: u16) -> Option<usize> {
    let count = usize::from(be16(table, at + 2)?);
    match be16(table, at)? {
        1 => search(
            count,
            |k| {
                let g = be16(table, at + 4 + 2 * k)?;
                Some((g, g, k))
            },
            glyph,
        )
        .map(|(_, index)| index),
        2 => search(
            count,
            |k| {
                let range = at + 4 + 6 * k;
                Some((
                    be16(table, range)?,
                    be16(table, range + 2)?,
                    usize::from(be16(table, range + 4)?),
                ))
            },
            glyph,
        )
        .map(|(start, index)| index + usize::from(glyph - start)),
        _ => None,
    }
}

/// A glyph's class (formats 1 and 2; 0 when it is not listed).
fn class_of(table: &[u8], at: usize, glyph: u16) -> u16 {
    let class = || -> Option<u16> {
        match be16(table, at)? {
            1 => {
                let start = be16(table, at + 2)?;
                let index = glyph.checked_sub(start)?;
                (index < be16(table, at + 4)?).then_some(())?;
                be16(table, at + 6 + 2 * usize::from(index))
            }
            2 => {
                let count = usize::from(be16(table, at + 2)?);
                search(
                    count,
                    |k| {
                        let range = at + 4 + 6 * k;
                        Some((
                            be16(table, range)?,
                            be16(table, range + 2)?,
                            be16(table, range + 4)?,
                        ))
                    },
                    glyph,
                )
                .map(|(_, class)| class)
            }
            _ => None,
        }
    };
    class().unwrap_or(0)
}

/// Binary search over `count` sorted ranges, each `(first, last, value)`.
fn search<T>(
    count: usize,
    range: impl Fn(usize) -> Option<(u16, u16, T)>,
    glyph: u16,
) -> Option<(u16, T)> {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        let (first, last, value) = range(middle)?;
        if glyph < first {
            high = middle;
        } else if glyph > last {
            low = middle + 1;
        } else {
            return Some((first, value));
        }
    }
    None
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn be(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    fn n(value: i16) -> u16 {
        value as u16
    }

    /// A list: its count, each record (an optional tag and the offset of its
    /// body from the list's start), then the bodies.
    fn list(records: Vec<(Option<&[u8; 4]>, Vec<u8>)>) -> Vec<u8> {
        let record = if records.iter().any(|(tag, _)| tag.is_some()) {
            6
        } else {
            2
        };
        let mut at = 2 + record * records.len();
        let mut head = be(&[records.len() as u16]);
        let mut bodies = Vec::new();
        for (tag, body) in records {
            head.extend(tag.map(|tag| tag.to_vec()).unwrap_or_default());
            head.extend(be(&[at as u16]));
            at += body.len();
            bodies.extend(body);
        }
        [head, bodies].concat()
    }

    /// A `GPOS` table: scripts (tag, the default language system's feature
    /// indices, or none), features (tag, lookup indices) and lookups (type,
    /// subtables).
    pub(in crate::layout) fn table(
        scripts: &[(&[u8; 4], Option<&[u16]>)],
        features: &[(&[u8; 4], &[u16])],
        lookups: &[(u16, &[Vec<u8>])],
    ) -> Vec<u8> {
        let scripts = list(
            scripts
                .iter()
                .map(|(tag, features)| {
                    let body = match features {
                        Some(f) => [be(&[4, 0, 0, 0xFFFF, f.len() as u16]), be(f)].concat(),
                        None => be(&[0, 0]),
                    };
                    (Some(*tag), body)
                })
                .collect(),
        );
        let features = list(
            features
                .iter()
                .map(|(tag, lookups)| {
                    (
                        Some(*tag),
                        [be(&[0, lookups.len() as u16]), be(lookups)].concat(),
                    )
                })
                .collect(),
        );
        let lookups = list(
            lookups
                .iter()
                .map(|(kind, subtables)| {
                    let mut at = 6 + 2 * subtables.len();
                    let mut head = be(&[*kind, 0, subtables.len() as u16]);
                    for subtable in *subtables {
                        head.extend(be(&[at as u16]));
                        at += subtable.len();
                    }
                    (None, [head, subtables.concat()].concat())
                })
                .collect(),
        );
        let (s, f) = (10 + scripts.len(), 10 + scripts.len() + features.len());
        [
            be(&[1, 0, 10, s as u16, f as u16]),
            scripts,
            features,
            lookups,
        ]
        .concat()
    }

    /// A second glyph and its value records 1 and 2.
    type Pair<'a> = (u16, &'a [i16], &'a [i16]);

    /// A format 1 pair subtable: per first glyph, its pairs (second glyph,
    /// value record 1, value record 2).
    pub(in crate::layout) fn pair_list(formats: (u16, u16), firsts: &[(u16, &[Pair])]) -> Vec<u8> {
        let head = 10 + 2 * firsts.len();
        let coverage = [
            be(&[1, firsts.len() as u16]),
            firsts.iter().flat_map(|(g, _)| be(&[*g])).collect(),
        ]
        .concat();
        let sets: Vec<Vec<u8>> = firsts
            .iter()
            .map(|(_, pairs)| {
                let mut set = be(&[pairs.len() as u16]);
                for (second, one, two) in *pairs {
                    set.extend(be(&[*second]));
                    set.extend(one.iter().flat_map(|v| be(&[n(*v)])));
                    set.extend(two.iter().flat_map(|v| be(&[n(*v)])));
                }
                set
            })
            .collect();
        let mut out = be(&[1, head as u16, formats.0, formats.1, firsts.len() as u16]);
        let mut at = head + coverage.len();
        for set in &sets {
            out.extend(be(&[at as u16]));
            at += set.len();
        }
        [out, coverage, sets.concat()].concat()
    }

    /// A format 2 pair subtable of x advances: coverage `first..=last`
    /// (format 2), first classes as ranges (format 2), second classes from
    /// glyph `start` (format 1), and `values` row by row.
    fn class_pairs(
        (first, last): (u16, u16),
        classes1: &[(u16, u16, u16)],
        (start, classes2): (u16, &[u16]),
        (count1, count2): (u16, u16),
        values: &[i16],
    ) -> Vec<u8> {
        let coverage = be(&[2, 1, first, last, 0]);
        let class1 = [
            be(&[2, classes1.len() as u16]),
            classes1
                .iter()
                .flat_map(|(a, b, c)| be(&[*a, *b, *c]))
                .collect(),
        ]
        .concat();
        let class2 = [be(&[1, start, classes2.len() as u16]), be(classes2)].concat();
        let head = 16 + 2 * values.len();
        let (c1, c2) = (head + coverage.len(), head + coverage.len() + class1.len());
        let records: Vec<u16> = values.iter().map(|v| n(*v)).collect();
        [
            be(&[2, head as u16, 4, 0, c1 as u16, c2 as u16, count1, count2]),
            be(&records),
            coverage,
            class1,
            class2,
        ]
        .concat()
    }

    fn extension(kind: u16, subtable: Vec<u8>) -> Vec<u8> {
        [be(&[1, kind, 0, 8]), subtable].concat()
    }

    fn read(table: &[u8], glyphs: &[u16]) -> Option<Vec<((u16, u16), i16)>> {
        let mut out: Vec<_> = kerning(table, glyphs, &mut super::super::fonts::FILE_BUDGET.clone())
            .unwrap()?
            .into_iter()
            .collect();
        out.sort_unstable();
        Some(out)
    }

    #[test]
    fn both_pair_formats_through_extensions_add_up_and_a_lookups_first_subtable_wins() {
        // Value record 1 with x placement before x advance, and a value
        // record 2, in a list of two pairs.
        let listed = pair_list(
            (5, 4),
            &[(1, &[(2, &[7, -30], &[99]), (3, &[7, -20], &[99])])],
        );
        let classes = class_pairs(
            (1, 2),
            &[(1, 1, 1)],
            (2, &[1, 2]),
            (2, 3),
            &[0, 0, 0, 0, -10, -5],
        );
        let later = pair_list((4, 0), &[(1, &[(2, &[-1000], &[])])]);
        let gpos = table(
            &[(b"latn", Some(&[0]))],
            &[(b"kern", &[0, 1])],
            &[
                (2, &[listed]),
                (9, &[extension(2, classes), extension(2, later)]),
            ],
        );
        assert_eq!(
            read(&gpos, &[1, 2, 3]),
            Some(vec![((1, 2), -40), ((1, 3), -25)])
        );
    }

    #[test]
    fn latin_text_takes_the_latin_scripts_kerning_else_the_default_scripts() {
        let pair = |value| pair_list((4, 0), &[(1, &[(2, &[value], &[])])]);
        let features: &[(&[u8; 4], &[u16])] = &[(b"kern", &[0]), (b"kern", &[1])];
        let lookups: &[(u16, &[Vec<u8>])] = &[(2, &[pair(-99)]), (2, &[pair(-10)])];
        let both = table(
            &[(b"DFLT", Some(&[0])), (b"latn", Some(&[1]))],
            features,
            lookups,
        );
        assert_eq!(read(&both, &[1, 2]), Some(vec![((1, 2), -10)]));
        let no_default = table(&[(b"DFLT", Some(&[0])), (b"latn", None)], features, lookups);
        assert_eq!(read(&no_default, &[1, 2]), Some(vec![((1, 2), -99)]));
        let no_kern = table(&[(b"latn", Some(&[0]))], &[(b"liga", &[0])], lookups);
        assert_eq!(read(&no_kern, &[1, 2]), None);
    }

    #[test]
    fn offsets_past_the_table_are_skipped() {
        let far = [be(&[1, 2]), be(&[0xFFFF, 0xFFF0])].concat();
        let classes = class_pairs(
            (1, 1),
            &[(1, 1, 0xFFFE)],
            (1, &[0xFFFE]),
            (0xFFFF, 0xFFFF),
            &[],
        );
        let gpos = table(
            &[(b"latn", Some(&[0]))],
            &[(b"kern", &[0, 7, 1])],
            &[(9, &[far]), (2, &[classes])],
        );
        assert_eq!(read(&gpos, &[1, 2]), Some(Vec::new()));
    }

    #[test]
    fn a_hostile_table_runs_out_of_budget_quickly() {
        let started = std::time::Instant::now();
        // 4,000 feature indices, each the feature of 4,000 lookup indices.
        let many: Vec<u16> = vec![0; 4_000];
        let indices = table(&[(b"latn", Some(&many))], &[(b"kern", &many)], &[(2, &[])]);
        // One lookup of 30,000 subtables, each a coverage of 10,000 ranges.
        let coverage: Vec<u8> = [
            be(&[2, 10_000]),
            (0..10_000u16)
                .flat_map(|k| be(&[2 * k + 200, 2 * k + 200, 0]))
                .collect(),
        ]
        .concat();
        let subtable = [be(&[1, 10, 4, 0, 0]), coverage].concat();
        let mut lookup = be(&[2, 0, 30_000]);
        lookup.extend((0..30_000).flat_map(|_| be(&[60_006])));
        let mut subtables = table(&[(b"latn", Some(&[0]))], &[(b"kern", &[0])], &[(2, &[])]);
        let at = subtables.len() - 6;
        subtables.truncate(at);
        subtables.extend(&lookup);
        subtables.resize(at + 60_006, 0);
        subtables.extend(&subtable);
        let glyphs: Vec<u16> = (1..96).collect();
        let mut budget = super::super::fonts::FILE_BUDGET;
        assert!(matches!(
            kerning(&indices, &glyphs, &mut budget),
            Err(FontError::TooLarge)
        ));
        let mut budget = super::super::fonts::FILE_BUDGET;
        assert_eq!(
            kerning(&subtables, &glyphs, &mut budget).unwrap(),
            Some(HashMap::new())
        );
        assert!(super::super::fonts::FILE_BUDGET - budget >= 30_000 * 96);
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }
}
