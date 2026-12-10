use super::fonts::{Parsed, be16, be32};
use super::gpos::charge;

const CONTEXTUAL: u32 = 1;
const LIGATURE: u32 = 2;
const NONCONTEXTUAL: u32 = 4;
const VERTICAL: u32 = 0x8000_0000;
const DESCENDING: u32 = 0x4000_0000;
const ANY_DIRECTION: u32 = 0x2000_0000;

const END_OF_TEXT: u16 = 0;
const OUT_OF_BOUNDS: u16 = 1;
const DELETED_CLASS: u16 = 2;
const DELETED: u16 = 0xFFFF;
const NO_SUBSTITUTION: u16 = 0xFFFF;

const DONT_ADVANCE: u16 = 0x4000;
const SET_MARK: u16 = 0x8000;
const SET_COMPONENT: u16 = 0x8000;
const PERFORM_ACTION: u16 = 0x2000;
const LAST: u32 = 0x8000_0000;
const STORE: u32 = 0x4000_0000;
const COMPONENT_OFFSET: u32 = 0x3FFF_FFFF;

const MAX_CHAINS: u32 = 16;
const MAX_SUBTABLES: u32 = 256;
const MAX_KEPT_BYTES: usize = 1 << 20;
const MAX_GLYPHS: usize = 64;
const MAX_COMPONENTS: usize = 64;
const MAX_STEPS: usize = 4096;

#[derive(Debug)]
pub(crate) struct Morx {
    subtables: Box<[Subtable]>,
    advances: Box<[u16]>,
}

#[derive(Debug)]
struct Subtable {
    kind: u32,
    data: Box<[u8]>,
}

pub(super) fn read(
    table: &[u8],
    glyphs: u32,
    advance: impl Fn(u16) -> u16,
    budget: &mut usize,
) -> Parsed<Option<Morx>> {
    let (Some(2 | 3), Some(chains)) = (be16(table, 0), be32(table, 4)) else {
        return Ok(None);
    };
    if chains > MAX_CHAINS {
        return Ok(None);
    }
    let mut subtables = Vec::new();
    let mut kept = 0usize;
    let mut chain = 8usize;
    for _ in 0..chains {
        let (Some(defaults), Some(length), Some(features), Some(count)) = (
            be32(table, chain),
            be32(table, chain + 4),
            be32(table, chain + 8),
            be32(table, chain + 12),
        ) else {
            return Ok(None);
        };
        let end = chain.saturating_add(length as usize).min(table.len());
        let mut at = (features as usize)
            .saturating_mul(12)
            .saturating_add(chain + 16);
        if at > end || count > MAX_SUBTABLES {
            return Ok(None);
        }
        for _ in 0..count {
            let (Some(length), Some(coverage), Some(flags)) =
                (be32(table, at), be32(table, at + 4), be32(table, at + 8))
            else {
                return Ok(None);
            };
            charge(budget, 1)?;
            let next = at.saturating_add(length as usize);
            if length < 12 || next > end {
                return Ok(None);
            }
            let horizontal = coverage & VERTICAL == 0 || coverage & ANY_DIRECTION != 0;
            if flags & defaults != 0 && horizontal {
                let kind = coverage & 0xFF;
                if coverage & DESCENDING != 0
                    || !matches!(kind, CONTEXTUAL | LIGATURE | NONCONTEXTUAL)
                {
                    return Ok(None);
                }
                kept += length as usize;
                if kept > MAX_KEPT_BYTES {
                    return Ok(None);
                }
                subtables.push(Subtable {
                    kind,
                    data: table[at + 12..next].into(),
                });
            }
            at = next;
        }
        if length < 16 || end == table.len() {
            break;
        }
        chain = end;
    }
    if subtables.is_empty() {
        return Ok(None);
    }
    charge(budget, glyphs as usize)?;
    let glyphs = u16::try_from(glyphs).unwrap_or(u16::MAX);
    Ok(Some(Morx {
        subtables: subtables.into(),
        advances: (0..glyphs).map(advance).collect(),
    }))
}

impl Morx {
    pub(crate) fn substitute(&self, glyphs: &mut Vec<u16>) -> bool {
        if glyphs.len() > MAX_GLYPHS {
            return false;
        }
        let mut steps = MAX_STEPS;
        let count = self.advances.len();
        for subtable in &self.subtables {
            let done = match subtable.kind {
                NONCONTEXTUAL => noncontextual(&subtable.data, glyphs, count, &mut steps),
                kind => Machine::new(&subtable.data, count).and_then(|machine| match kind {
                    CONTEXTUAL => machine.contextual(glyphs, &mut steps),
                    _ => machine.ligature(glyphs, &mut steps),
                }),
            };
            if done.is_none() {
                return false;
            }
        }
        glyphs.retain(|glyph| *glyph != DELETED);
        true
    }

    pub(crate) fn advance(&self, glyph: u16) -> Option<u16> {
        self.advances.get(usize::from(glyph)).copied()
    }
}

fn noncontextual(data: &[u8], glyphs: &mut [u16], count: usize, steps: &mut usize) -> Option<()> {
    for glyph in glyphs.iter_mut().filter(|glyph| **glyph != DELETED) {
        *steps = steps.checked_sub(1)?;
        if let Some(to) = lookup(data, 0, *glyph, count) {
            *glyph = to;
        }
    }
    Some(())
}

fn lookup(data: &[u8], at: usize, glyph: u16, count: usize) -> Option<u16> {
    let table = data.get(at..)?;
    match be16(table, 0)? {
        0 if usize::from(glyph) < count => be16(table, 2 + 2 * usize::from(glyph)),
        format @ (2 | 4) => {
            let segment = search(table, 6, glyph)?;
            if be16(table, segment)? < glyph {
                return None;
            }
            let index = glyph.checked_sub(be16(table, segment + 2)?)?;
            let value = be16(table, segment + 4)?;
            if format == 2 {
                return Some(value);
            }
            be16(table, usize::from(value) + 2 * usize::from(index))
        }
        6 => {
            let single = search(table, 4, glyph)?;
            (be16(table, single)? == glyph).then(|| be16(table, single + 2))?
        }
        8 => {
            let index = glyph.checked_sub(be16(table, 2)?)?;
            (index < be16(table, 4)?).then(|| be16(table, 6 + 2 * usize::from(index)))?
        }
        _ => None,
    }
}

fn search(table: &[u8], least: u16, glyph: u16) -> Option<usize> {
    let unit = usize::from(be16(table, 2).filter(|unit| *unit >= least)?);
    let count = usize::from(be16(table, 4)?);
    let record = |index: usize| index.checked_mul(unit)?.checked_add(12);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if be16(table, record(middle)?)? < glyph {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    (low < count).then(|| record(low))?
}

struct Machine<'d> {
    data: &'d [u8],
    classes: u32,
    class_table: usize,
    states: usize,
    entries: usize,
    count: usize,
}

impl<'d> Machine<'d> {
    fn new(data: &'d [u8], count: usize) -> Option<Self> {
        Some(Self {
            data,
            classes: be32(data, 0).filter(|classes| *classes >= 4)?,
            class_table: be32(data, 4)? as usize,
            states: be32(data, 8)? as usize,
            entries: be32(data, 12)? as usize,
            count,
        })
    }

    fn class(&self, glyph: Option<&u16>) -> u16 {
        match glyph {
            None => END_OF_TEXT,
            Some(&DELETED) => DELETED_CLASS,
            Some(glyph) => {
                lookup(self.data, self.class_table, *glyph, self.count).unwrap_or(OUT_OF_BOUNDS)
            }
        }
    }

    fn run(
        &self,
        glyphs: &mut [u16],
        entry_size: usize,
        steps: &mut usize,
        mut act: impl FnMut(&mut [u16], usize, usize, u16) -> Option<()>,
    ) -> Option<()> {
        let mut state = 0usize;
        let mut at = 0;
        loop {
            *steps = steps.checked_sub(1)?;
            let mut class = u32::from(self.class(glyphs.get(at)));
            if class >= self.classes {
                class = u32::from(OUT_OF_BOUNDS);
            }
            let cell = state
                .checked_mul(self.classes as usize)?
                .checked_add(class as usize)?;
            let index = be16(self.data, self.states.checked_add(cell.checked_mul(2)?)?)?;
            let entry = self.entries.checked_add(usize::from(index) * entry_size)?;
            let next = be16(self.data, entry)?;
            let flags = be16(self.data, entry + 2)?;
            act(glyphs, at, entry, flags)?;
            state = usize::from(next);
            if at == glyphs.len() {
                return Some(());
            }
            if flags & DONT_ADVANCE == 0 {
                at += 1;
            }
        }
    }

    fn substitution(&self, index: u16, glyph: u16) -> Option<u16> {
        let list = be32(self.data, 16)? as usize;
        let table =
            list.checked_add(be32(self.data, list.checked_add(4 * usize::from(index))?)? as usize)?;
        lookup(self.data, table, glyph, self.count)
    }

    fn contextual(&self, glyphs: &mut [u16], steps: &mut usize) -> Option<()> {
        let mut mark = None;
        self.run(glyphs, 8, steps, |glyphs, at, entry, flags| {
            if at == glyphs.len() && mark.is_none() {
                return Some(());
            }
            let current = at.min(glyphs.len().checked_sub(1)?);
            for (field, target) in [(4, mark.unwrap_or(0)), (6, current)] {
                let index = be16(self.data, entry + field)?;
                let Some(glyph) = glyphs
                    .get_mut(target)
                    .filter(|glyph| index != NO_SUBSTITUTION && **glyph != DELETED)
                else {
                    continue;
                };
                if let Some(to) = self.substitution(index, *glyph) {
                    *glyph = to;
                }
            }
            if flags & SET_MARK != 0 {
                mark = Some(at);
            }
            Some(())
        })
    }

    fn ligature(&self, glyphs: &mut [u16], steps: &mut usize) -> Option<()> {
        let actions = be32(self.data, 16)? as usize;
        let components = be32(self.data, 20)? as usize;
        let ligatures = be32(self.data, 24)? as usize;
        let mut stack: Vec<usize> = Vec::new();
        self.run(glyphs, 6, steps, |glyphs, at, entry, flags| {
            if flags & SET_COMPONENT != 0 {
                if stack.last() == Some(&at) {
                    stack.pop();
                }
                if stack.len() == MAX_COMPONENTS {
                    return None;
                }
                stack.push(at);
            }
            if flags & PERFORM_ACTION == 0 || at >= glyphs.len() {
                return Some(());
            }
            let mut action_at =
                actions.checked_add(4 * usize::from(be16(self.data, entry + 4)?))?;
            let mut cursor = stack.len();
            let mut ligature = 0usize;
            loop {
                let Some(below) = cursor.checked_sub(1) else {
                    stack.clear();
                    return Some(());
                };
                cursor = below;
                let position = stack[cursor];
                let action = be32(self.data, action_at)?;
                let offset = ((action & COMPONENT_OFFSET) << 2) as i32 >> 2;
                let component = i64::from(*glyphs.get(position)?) + i64::from(offset);
                let component = usize::try_from(component).ok()?;
                ligature += usize::from(be16(
                    self.data,
                    components.checked_add(component.checked_mul(2)?)?,
                )?);
                if action & (LAST | STORE) != 0 {
                    glyphs[position] = be16(self.data, ligatures.checked_add(2 * ligature)?)?;
                    while stack.len() > cursor + 1 {
                        let deleted = stack.pop()?;
                        *glyphs.get_mut(deleted)? = DELETED;
                    }
                }
                if action & LAST != 0 {
                    return Some(());
                }
                action_at += 4;
            }
        })
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod sample {
    const FIRST_CLASS: u16 = 4;
    const SET_COMPONENT: u16 = 0x8000;
    const PERFORM_ACTION: u16 = 0x2000;
    const LAST: u32 = 0x8000_0000;

    pub(super) fn be(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    pub(super) fn be32(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    fn singles(pairs: &[(u16, u16)]) -> Vec<u8> {
        let mut pairs = pairs.to_vec();
        pairs.sort_unstable();
        let flat: Vec<u16> = pairs
            .iter()
            .flat_map(|&(glyph, value)| [glyph, value])
            .collect();
        [be(&[6, 4, pairs.len() as u16, 0, 0, 0]), be(&flat)].concat()
    }

    fn segments(pairs: &[(u16, u16)]) -> Vec<u8> {
        let mut pairs = pairs.to_vec();
        pairs.sort_unstable();
        let flat: Vec<u16> = pairs
            .iter()
            .flat_map(|&(glyph, value)| [glyph, glyph, value])
            .collect();
        [be(&[2, 6, pairs.len() as u16, 0, 0, 0]), be(&flat)].concat()
    }

    pub(super) fn subtable(kind: u32, body: &[u8]) -> Vec<u8> {
        let head = [12 + body.len() as u32, 0x2000_0000 | kind, 1];
        [be32(&head), body.to_vec()].concat()
    }

    pub fn morx(replaced: &[(u16, u16)], ligatures: &[(&[u16], u16)]) -> Vec<u8> {
        let mut subtables = Vec::new();
        if !replaced.is_empty() {
            subtables.push(subtable(4, &singles(replaced)));
        }
        subtables.push(subtable(2, &ligature(ligatures)));
        chain(&subtables)
    }

    pub(super) fn chain(subtables: &[Vec<u8>]) -> Vec<u8> {
        let body = subtables.concat();
        let chain = [1, 16 + body.len() as u32, 0, subtables.len() as u32];
        [be(&[2, 0]), be32(&[1]), be32(&chain), body].concat()
    }

    fn ligature(ligatures: &[(&[u16], u16)]) -> Vec<u8> {
        let mut glyphs: Vec<u16> = ligatures
            .iter()
            .flat_map(|(seq, _)| seq.iter().copied())
            .collect();
        glyphs.sort_unstable();
        glyphs.dedup();
        let class =
            |glyph: u16| FIRST_CLASS + glyphs.iter().position(|g| *g == glyph).unwrap() as u16;
        let classes = FIRST_CLASS as usize + glyphs.len();
        let mut prefixes: Vec<&[u16]> = vec![&[], &[]];
        for (sequence, _) in ligatures {
            for end in 1..sequence.len() {
                if !prefixes[2..].contains(&&sequence[..end]) {
                    prefixes.push(&sequence[..end]);
                }
            }
        }
        let mut entries: Vec<[u16; 3]> = vec![[0, 0, 0]];
        let mut actions: Vec<u32> = Vec::new();
        let mut components: Vec<u16> = Vec::new();
        let mut states = Vec::new();
        for (state, prefix) in prefixes.iter().enumerate() {
            let mut row = vec![0u16; classes];
            entries.push([state as u16, 0, 0]);
            row[2] = entries.len() as u16 - 1;
            for &glyph in &glyphs {
                let longer: Vec<u16> = prefix.iter().copied().chain([glyph]).collect();
                let taken = if prefixes[2..].contains(&&longer[..])
                    || ligatures.iter().any(|(seq, _)| *seq == &longer[..])
                {
                    longer
                } else {
                    vec![glyph]
                };
                let entry = match ligatures.iter().position(|(seq, _)| *seq == &taken[..]) {
                    Some(rule) => {
                        let first = actions.len() as u16;
                        for (k, &part) in taken.iter().rev().enumerate() {
                            let slot = components.len() as i64;
                            components.push(if k + 1 == taken.len() { rule as u16 } else { 0 });
                            let offset = (slot - i64::from(part)) as u32 & 0x3FFF_FFFF;
                            actions.push(offset | if k + 1 == taken.len() { LAST } else { 0 });
                        }
                        [0, SET_COMPONENT | PERFORM_ACTION, first]
                    }
                    None => {
                        let next = prefixes[2..].iter().position(|p| *p == &taken[..]);
                        [next.map_or(0, |at| at as u16 + 2), SET_COMPONENT, 0]
                    }
                };
                entries.push(entry);
                row[usize::from(class(glyph))] = entries.len() as u16 - 1;
            }
            states.extend(row);
        }
        let class_table = segments(&glyphs.iter().map(|&g| (g, class(g))).collect::<Vec<_>>());
        let parts = [
            class_table,
            be(&states),
            be(&entries.concat()),
            be32(&actions),
            be(&components),
            be(&ligatures
                .iter()
                .map(|(_, glyph)| *glyph)
                .collect::<Vec<_>>()),
        ];
        let mut offsets = Vec::new();
        let mut at = 28;
        for part in &parts {
            offsets.push(at as u32);
            at += part.len();
        }
        [
            be32(&[classes as u32]),
            be32(&offsets[..3]),
            be32(&offsets[3..]),
            parts.concat(),
        ]
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: u16 = 1;
    const SELECTOR: u16 = 2;
    const KEYCAP: u16 = 3;
    const MAN: u16 = 4;
    const JOINER: u16 = 5;
    const GIRL: u16 = 6;
    const M: u16 = 7;
    const N: u16 = 8;
    const OTHER: u16 = 9;
    const FAMILY: u16 = 20;
    const FLAG: u16 = 21;
    const ONE_KEYCAP: u16 = 22;
    const GLYPHS: u32 = 32;

    fn emoji_morx() -> Vec<u8> {
        sample::morx(
            &[(SELECTOR, DELETED)],
            &[
                (&[MAN, JOINER, GIRL], FAMILY),
                (&[M, N], FLAG),
                (&[ONE, KEYCAP], ONE_KEYCAP),
            ],
        )
    }

    fn read_all(table: &[u8]) -> Option<Morx> {
        let mut budget = usize::MAX;
        read(table, GLYPHS, |glyph| 100 + glyph, &mut budget).unwrap()
    }

    fn shaped(morx: &Morx, glyphs: &[u16]) -> Vec<u16> {
        let mut glyphs = glyphs.to_vec();
        assert!(morx.substitute(&mut glyphs));
        glyphs
    }

    fn patched(table: &[u8], at: usize, value: u32) -> Vec<u8> {
        let mut table = table.to_vec();
        table[at..at + 4].copy_from_slice(&value.to_be_bytes());
        table
    }

    #[test]
    fn a_ligature_subtable_joins_two_and_three_glyph_sequences_into_one_glyph_with_one_advance() {
        let morx = read_all(&emoji_morx()).unwrap();
        for (input, output) in [
            (&[MAN, JOINER, GIRL][..], &[FAMILY][..]),
            (&[M, N], &[FLAG]),
            (&[ONE, SELECTOR, KEYCAP], &[ONE_KEYCAP]),
            (
                &[OTHER, M, N, MAN, JOINER, GIRL, OTHER],
                &[OTHER, FLAG, FAMILY, OTHER],
            ),
            (&[M, M, N], &[M, FLAG]),
            (&[MAN, JOINER], &[MAN, JOINER]),
            (&[MAN, JOINER, M, N], &[MAN, JOINER, FLAG]),
            (&[N, M], &[N, M]),
        ] {
            assert_eq!(shaped(&morx, input), output, "{input:?}");
        }
        assert_eq!(morx.advance(FAMILY), Some(120));
        assert_eq!(morx.advance(GLYPHS as u16), None);
    }

    #[test]
    fn lookup_tables_of_each_format_emoji_fonts_use_map_and_miss() {
        let be =
            |values: &[u16]| -> Vec<u8> { values.iter().flat_map(|v| v.to_be_bytes()).collect() };
        let tables = [
            be(&[0, 10, 11, 12, 13]),
            be(&[2, 6, 2, 0, 0, 0, 2, 1, 11, 3, 3, 13]),
            be(&[4, 6, 2, 0, 0, 0, 2, 1, 24, 3, 3, 28, 11, 12, 13]),
            be(&[6, 4, 3, 0, 0, 0, 1, 11, 2, 12, 3, 13]),
            be(&[8, 1, 3, 11, 12, 13]),
        ];
        for table in &tables {
            let format = be16(table, 0).unwrap();
            assert_eq!(lookup(table, 0, 1, 4), Some(11), "format {format}");
            assert_eq!(lookup(table, 0, 3, 4), Some(13), "format {format}");
            assert_eq!(lookup(table, 0, 9, 4), None, "format {format}");
            if format != 0 {
                assert_eq!(lookup(table, 0, 0, 4), None, "format {format}");
            }
            for end in 0..table.len() {
                lookup(&table[..end], 0, 3, 4);
            }
            assert_eq!(lookup(table, usize::MAX, 3, 4), None, "format {format}");
        }
        assert_eq!(lookup(&tables[2], 0, 12, 4), None);
        let followed = [tables[1].clone(), be(&[20, 0, 0])].concat();
        assert_eq!(lookup(&followed, 0, 9, 16), None);
        let unsorted = be(&[2, 6, 2, 0, 0, 0, 9, 5, 11, 3, 1, 13]);
        assert_eq!(lookup(&unsorted, 0, 4, 16), None);
    }

    #[test]
    fn a_glyph_no_class_table_holds_is_out_of_bounds() {
        let table = emoji_morx();
        let data = &table[ligature_subtable(&table) + 12..];
        let machine = Machine::new(data, GLYPHS as usize).unwrap();
        assert_eq!(machine.class(Some(&OTHER)), OUT_OF_BOUNDS);
        assert_eq!(machine.class(Some(&M)), 4 + 5);
        assert_eq!(machine.class(None), END_OF_TEXT);
        assert_eq!(machine.class(Some(&DELETED)), DELETED_CLASS);
    }

    #[test]
    fn unknown_versions_too_many_chains_or_subtables_and_too_few_classes_join_nothing() {
        let table = emoji_morx();
        let ligature = ligature_subtable(&table);
        for version in [1u16, 4] {
            let mut other = table.clone();
            other[..2].copy_from_slice(&version.to_be_bytes());
            assert!(read_all(&other).is_none(), "version {version}");
        }
        assert!(read_all(&patched(&table, 4, MAX_CHAINS + 1)).is_none());
        assert!(read_all(&patched(&table, 20, MAX_SUBTABLES + 1)).is_none());
        assert!(read_all(&patched(&table, 16, u32::MAX)).is_none());
        let few = read_all(&patched(&table, ligature + 12, 3)).unwrap();
        assert!(!few.substitute(&mut vec![M, N]));
    }

    #[test]
    fn subtables_off_by_default_or_vertical_are_skipped_and_other_kinds_on_by_default_refuse() {
        let table = emoji_morx();
        let ligature_coverage = ligature_subtable(&table) + 4;
        let ligature_flags = ligature_coverage + 4;
        let off = read_all(&patched(&table, ligature_flags, 2)).unwrap();
        assert_eq!(shaped(&off, &[M, N]), [M, N]);
        let vertical = read_all(&patched(&table, ligature_coverage, VERTICAL | LIGATURE)).unwrap();
        assert_eq!(shaped(&vertical, &[M, N]), [M, N]);
        for kind in [0, 5, 3] {
            assert!(read_all(&patched(&table, ligature_coverage, ANY_DIRECTION | kind)).is_none());
        }
        assert!(read_all(&patched(&table, ligature_coverage, DESCENDING | LIGATURE)).is_none());
        assert!(read_all(&[0, 1, 0, 0, 0, 0, 0, 1]).is_none());
    }

    #[test]
    fn subtables_and_advances_are_charged_to_the_budget_and_kept_bytes_are_capped() {
        let table = emoji_morx();
        let mut budget = usize::MAX;
        read(&table, GLYPHS, |_| 0, &mut budget).unwrap();
        assert_eq!(usize::MAX - budget, 2 + GLYPHS as usize);
        let mut short = 1 + GLYPHS as usize;
        assert!(read(&table, GLYPHS, |_| 0, &mut short).is_err());
        let large = sample::subtable(NONCONTEXTUAL, &vec![0; MAX_KEPT_BYTES]);
        assert!(read_all(&sample::chain(&[large])).is_none());
    }

    #[test]
    fn a_cut_looping_or_out_of_range_state_table_stops_within_the_limit_without_joining() {
        let table = emoji_morx();
        for end in 0..table.len() {
            if let Some(morx) = read_all(&table[..end]) {
                morx.substitute(&mut vec![MAN, JOINER, GIRL, M, N, ONE, SELECTOR, KEYCAP]);
            }
        }
        let ligature = ligature_subtable(&table) + 12;
        let entries = ligature + be32(&table, ligature + 12).unwrap() as usize;
        let states = ligature + be32(&table, ligature + 8).unwrap() as usize;
        let mut looping = table.clone();
        let mut entry = entries;
        while entry < ligature + be32(&table, ligature + 16).unwrap() as usize {
            looping[entry..entry + 4].copy_from_slice(&[0, 0, 0x40, 0]);
            entry += 6;
        }
        let mut far = table.clone();
        far[states..entries].fill(0xFF);
        let mut deep = table.clone();
        let mut entry = entries;
        while entry < ligature + be32(&table, ligature + 16).unwrap() as usize {
            deep[entry..entry + 2].copy_from_slice(&[0x7F, 0xFF]);
            entry += 6;
        }
        for broken in [looping, far, deep] {
            let morx = read_all(&broken).unwrap();
            assert!(!morx.substitute(&mut vec![M, N]));
        }
        let morx = read_all(&table).unwrap();
        assert!(!morx.substitute(&mut vec![M; MAX_GLYPHS + 1]));
        let mut long = vec![MAN; MAX_GLYPHS];
        assert!(morx.substitute(&mut long));
    }

    #[test]
    fn a_contextual_subtable_replaces_the_marked_and_the_current_glyph_only_in_context() {
        const MARKED: u16 = 10;
        const CURRENT: u16 = 11;
        let classes = sample::be(&[8, M, 2, 4, 5]);
        let states = sample::be(&[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 2]);
        let entries = sample::be(&[0, 0, 0xFFFF, 0xFFFF, 2, 0x8000, 0xFFFF, 0xFFFF, 0, 0, 0, 1]);
        let list = sample::be32(&[8, 16]);
        let lookups = sample::be(&[8, M, 1, MARKED, 8, N, 1, CURRENT]);
        let head = sample::be32(&[6, 20, 30, 66, 90]);
        let body = [head, classes, states, entries, list, lookups].concat();
        let morx = read_all(&sample::chain(&[sample::subtable(1, &body)])).unwrap();
        assert_eq!(shaped(&morx, &[M, N]), [MARKED, CURRENT]);
        assert_eq!(
            shaped(&morx, &[OTHER, M, N, N]),
            [OTHER, MARKED, CURRENT, N]
        );
        assert_eq!(shaped(&morx, &[N, M]), [N, M]);
        assert_eq!(shaped(&morx, &[M, OTHER, N]), [M, OTHER, N]);
        assert_eq!(shaped(&morx, &[M]), [M]);
    }

    fn ligature_subtable(table: &[u8]) -> usize {
        24 + be32(table, 24).unwrap() as usize
    }
}
