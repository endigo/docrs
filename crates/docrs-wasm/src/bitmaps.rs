use std::collections::BTreeSet;

const MAX_COLLECTION_FACES: usize = 64;
const MAX_TABLES: usize = 1024;
const MAX_STRIKES: u64 = 256;
const CBLC_SIZE_BYTES: u64 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Range {
    start: u64,
    end: u64,
}

impl Range {
    fn len(self) -> u64 {
        self.end - self.start
    }

    fn overlap(self, other: Range) -> u64 {
        self.end
            .min(other.end)
            .saturating_sub(self.start.max(other.start))
    }
}

struct Table {
    tag: [u8; 4],
    range: Range,
}

#[derive(Default)]
struct Directory {
    headers: Vec<Range>,
    faces: Vec<Vec<Table>>,
}

const SFNT_VERSIONS: [&[u8; 4]; 4] = [b"\0\x01\0\0", b"OTTO", b"true", b"typ1"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bitmaps {
    pub total: u64,
    pub fewest_in_a_face: u64,
}

fn be(bytes: &[u8], from: usize, width: usize) -> u64 {
    bytes[from..from + width]
        .iter()
        .fold(0, |value, byte| value << 8 | u64::from(*byte))
}

fn read(at: &impl Fn(usize, usize) -> Option<Vec<u8>>, from: u64, length: u64) -> Option<Vec<u8>> {
    at(usize::try_from(from).ok()?, usize::try_from(length).ok()?)
}

fn directory(at: &impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<Directory> {
    let head = at(0, 12)?;
    let mut directory = Directory::default();
    let offsets: Vec<u64> = if head.starts_with(b"ttcf") {
        let count = (be(&head, 8, 4) as usize).min(MAX_COLLECTION_FACES);
        let offsets = at(12, 4 * count)?;
        directory.headers.push(Range {
            start: 0,
            end: 12 + 4 * count as u64,
        });
        (0..count).map(|face| be(&offsets, 4 * face, 4)).collect()
    } else {
        vec![0]
    };
    for offset in offsets {
        let head = read(at, offset, 12)?;
        let count = be(&head, 4, 2) as usize;
        if count > MAX_TABLES
            || !SFNT_VERSIONS
                .iter()
                .any(|version| head.starts_with(*version))
        {
            return Some(Directory::default());
        }
        let records = read(at, offset + 12, 16 * count as u64)?;
        directory.headers.push(Range {
            start: offset,
            end: offset + 12 + 16 * count as u64,
        });
        let tables = records
            .as_chunks::<16>()
            .0
            .iter()
            .map(|record| {
                let start = be(record, 8, 4);
                Table {
                    tag: [record[0], record[1], record[2], record[3]],
                    range: Range {
                        start,
                        end: start + be(record, 12, 4),
                    },
                }
            })
            .collect();
        directory.faces.push(tables);
    }
    Some(directory)
}

fn lists(tables: &[Table], tag: &[u8; 4]) -> bool {
    tables.iter().any(|table| &table.tag == tag)
}

fn candidate(table: &Table, tables: &[Table]) -> bool {
    &table.tag == b"sbix" || &table.tag == b"CBDT" && lists(tables, b"CBLC")
}

pub fn listed(at: impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<u64> {
    let ranges: BTreeSet<Range> = directory(&at)?
        .faces
        .iter()
        .flat_map(|tables| {
            tables
                .iter()
                .filter(|table| candidate(table, tables))
                .map(|table| table.range)
        })
        .collect();
    Some(covered(&ranges))
}

pub fn exempt(length: u64, at: impl Fn(usize, usize) -> Option<Vec<u8>>) -> Bitmaps {
    let Some(Directory { headers, faces }) = directory(&at) else {
        return Bitmaps::default();
    };
    let valid: Vec<Vec<bool>> = faces
        .iter()
        .map(|tables| {
            tables
                .iter()
                .map(|table| {
                    candidate(table, tables)
                        && headers
                            .iter()
                            .all(|header| table.range.overlap(*header) == 0)
                        && well_formed(table, tables, length, &at)
                })
                .collect()
        })
        .collect();
    let records = || {
        faces
            .iter()
            .zip(&valid)
            .flat_map(|(tables, valid)| tables.iter().zip(valid))
    };
    let bitmaps: BTreeSet<Range> = records()
        .filter(|(_, valid)| **valid)
        .map(|(table, _)| table.range)
        .collect();
    let ordinary: Vec<Range> = records()
        .filter(|(_, valid)| !**valid)
        .map(|(table, _)| table.range)
        .chain(headers.iter().copied())
        .map(|range| Range {
            start: range.start.min(length),
            end: range.end.min(length),
        })
        .collect();
    let sole = sole(&bitmaps, &ordinary);
    let within = |(tables, valid): (&Vec<Table>, &Vec<bool>)| -> u64 {
        let ranges: BTreeSet<Range> = tables
            .iter()
            .zip(valid)
            .filter(|(_, valid)| **valid)
            .map(|(table, _)| table.range)
            .collect();
        ranges
            .iter()
            .map(|range| sole.iter().map(|part| range.overlap(*part)).sum::<u64>())
            .sum()
    };
    Bitmaps {
        total: sole.iter().map(|part| part.len()).sum(),
        fewest_in_a_face: faces.iter().zip(&valid).map(within).min().unwrap_or(0),
    }
}

fn covered(ranges: &BTreeSet<Range>) -> u64 {
    let mut total = 0;
    let mut reached = 0;
    for range in ranges {
        let start = range.start.max(reached);
        total += range.end.saturating_sub(start);
        reached = reached.max(range.end);
    }
    total
}

fn sole(bitmaps: &BTreeSet<Range>, ordinary: &[Range]) -> Vec<Range> {
    let mut edges: Vec<(u64, i64, i64)> = Vec::new();
    for range in bitmaps {
        edges.push((range.start, 1, 0));
        edges.push((range.end, -1, 0));
    }
    for range in ordinary.iter().filter(|range| range.len() > 0) {
        edges.push((range.start, 0, 1));
        edges.push((range.end, 0, -1));
    }
    edges.sort_unstable();
    let (mut bitmap, mut other, mut from) = (0, 0, 0);
    let mut parts = Vec::new();
    for (at, bitmap_step, other_step) in edges {
        if bitmap == 1 && other == 0 && at > from {
            parts.push(Range {
                start: from,
                end: at,
            });
        }
        bitmap += bitmap_step;
        other += other_step;
        from = at;
    }
    parts
}

fn well_formed(
    table: &Table,
    tables: &[Table],
    length: u64,
    at: &impl Fn(usize, usize) -> Option<Vec<u8>>,
) -> bool {
    let inside = |table: &Table| table.range.end <= length;
    inside(table)
        && match &table.tag {
            b"sbix" => sbix(table.range, at).is_some(),
            _ => {
                cbdt(table.range, at).is_some()
                    && tables.iter().any(|other| {
                        &other.tag == b"CBLC" && inside(other) && cblc(other.range, at).is_some()
                    })
            }
        }
}

fn sbix(range: Range, at: &impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<()> {
    let head = read(at, range.start, 8).filter(|_| range.len() >= 8)?;
    let strikes = be(&head, 4, 4);
    let header = 8 + 4 * strikes;
    (be(&head, 0, 2) == 1 && (1..=MAX_STRIKES).contains(&strikes) && header <= range.len())
        .then_some(())?;
    let offsets = read(at, range.start + 8, 4 * strikes)?;
    (0..strikes as usize)
        .map(|strike| be(&offsets, 4 * strike, 4))
        .all(|offset| offset >= header && offset + 4 <= range.len())
        .then_some(())
}

fn cbdt(range: Range, at: &impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<()> {
    let head = read(at, range.start, 4).filter(|_| range.len() >= 4)?;
    matches!(be(&head, 0, 2), 2 | 3).then_some(())
}

fn cblc(range: Range, at: &impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<()> {
    let head = read(at, range.start, 8).filter(|_| range.len() >= 8)?;
    let sizes = be(&head, 4, 4);
    (matches!(be(&head, 0, 2), 2 | 3) && sizes >= 1 && 8 + CBLC_SIZE_BYTES * sizes <= range.len())
        .then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::tests::{CBDT, CBLC, SBIX, collection, font};

    fn sfnt(records: &[(&[u8; 4], u32, u32)], length: usize, tables: &[(usize, &[u8])]) -> Vec<u8> {
        let mut out = vec![0, 1, 0, 0];
        out.extend_from_slice(&(records.len() as u16).to_be_bytes());
        out.resize(12, 0);
        for (tag, offset, size) in records {
            out.extend_from_slice(*tag);
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&offset.to_be_bytes());
            out.extend_from_slice(&size.to_be_bytes());
        }
        out.resize(length, 0);
        for (at, bytes) in tables {
            out[*at..at + bytes.len()].copy_from_slice(bytes);
        }
        out
    }

    fn reader(file: &[u8]) -> impl Fn(usize, usize) -> Option<Vec<u8>> + '_ {
        |offset, length| Some(file.get(offset..offset.checked_add(length)?)?.to_vec())
    }

    fn exempt_of(file: &[u8]) -> u64 {
        exempt(file.len() as u64, reader(file)).total
    }

    #[test]
    fn a_well_formed_sbix_is_left_out_whole() {
        let file = sfnt(&[(b"sbix", 100, 400)], 500, &[(100, &SBIX)]);
        assert_eq!(exempt_of(&file), 400);
    }

    #[test]
    fn a_bitmap_range_reaching_past_the_end_of_the_file_is_not_left_out() {
        let at_end = sfnt(&[(b"sbix", 500, 9)], 500, &[]);
        assert_eq!(exempt_of(&at_end), 0);
        let over = sfnt(&[(b"sbix", 100, 401)], 500, &[(100, &SBIX)]);
        assert_eq!(exempt_of(&over), 0);
    }

    #[test]
    fn bytes_two_tables_share_are_not_left_out() {
        let bitmaps = sfnt(
            &[(b"sbix", 100, 100), (b"CBDT", 196, 100), (b"CBLC", 400, 56)],
            500,
            &[(100, &SBIX), (196, &CBDT), (400, &CBLC)],
        );
        assert_eq!(exempt_of(&bitmaps), 100 + 100 - 2 * 4);
        let ordinary = sfnt(
            &[(b"sbix", 100, 100), (b"glyf", 150, 100)],
            500,
            &[(100, &SBIX)],
        );
        assert_eq!(exempt_of(&ordinary), 50);
    }

    #[test]
    fn a_table_every_face_lists_counts_once() {
        let face = sfnt(&[(b"sbix", 100, 400)], 500, &[(100, &SBIX)]);
        let shared = collection(&face, 2, 0);
        let bitmaps = exempt(shared.len() as u64, reader(&shared));
        assert_eq!(
            bitmaps,
            Bitmaps {
                total: 400,
                fewest_in_a_face: 400
            }
        );
    }

    #[test]
    fn a_lone_cbdt_or_cblc_leaves_nothing_out() {
        let cbdt = sfnt(&[(b"CBDT", 100, 300)], 500, &[(100, &CBDT)]);
        assert_eq!(exempt_of(&cbdt), 0);
        let cblc = sfnt(&[(b"CBLC", 100, 300)], 500, &[(100, &CBLC)]);
        assert_eq!(exempt_of(&cblc), 0);
        let pair = sfnt(
            &[(b"CBDT", 100, 300), (b"CBLC", 400, 56)],
            500,
            &[(100, &CBDT), (400, &CBLC)],
        );
        assert_eq!(exempt_of(&pair), 300);
    }

    #[test]
    fn an_ill_formed_bitmap_record_over_a_well_formed_table_leaves_nothing_out() {
        let file = sfnt(
            &[(b"sbix", 100, 300), (b"CBDT", 100, 300)],
            500,
            &[(100, &SBIX)],
        );
        assert_eq!(exempt_of(&file), 0);
        let twice = sfnt(
            &[(b"sbix", 100, 300), (b"sbix", 100, 300)],
            500,
            &[(100, &SBIX)],
        );
        assert_eq!(exempt_of(&twice), 300);
    }

    #[test]
    fn a_cbdt_whose_cblc_lies_outside_the_file_leaves_nothing_out() {
        let file = sfnt(
            &[(b"CBDT", 100, 300), (b"CBLC", 480, 56)],
            500,
            &[(100, &CBDT)],
        );
        assert_eq!(exempt_of(&file), 0);
        assert_eq!(listed(reader(&file)), Some(300));
    }

    #[test]
    fn a_zero_filled_or_malformed_sbix_leaves_nothing_out() {
        let zeros = sfnt(&[(b"sbix", 100, 400)], 500, &[]);
        assert_eq!(exempt_of(&zeros), 0);
        let mut strike_past_end = SBIX;
        strike_past_end[8..12].copy_from_slice(&400_u32.to_be_bytes());
        let past = sfnt(&[(b"sbix", 100, 400)], 500, &[(100, &strike_past_end)]);
        assert_eq!(exempt_of(&past), 0);
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        assert_eq!(exempt_of(&serif), 0);
    }

    #[test]
    fn a_bitmap_record_over_the_table_directory_or_in_an_unknown_sfnt_leaves_nothing_out() {
        let whole = sfnt(&[(b"sbix", 0, 500)], 500, &[]);
        assert_eq!(exempt_of(&whole), 0);
        let staggered = sfnt(
            &[(b"sbix", 0, 300), (b"sbix", 1, 300), (b"sbix", 2, 300)],
            500,
            &[],
        );
        assert_eq!(exempt_of(&staggered), 0);
        let mut unknown = sfnt(&[(b"sbix", 100, 400)], 500, &[(100, &SBIX)]);
        unknown[..4].copy_from_slice(b"wOFF");
        assert_eq!(exempt_of(&unknown), 0);
        assert_eq!(listed(reader(&unknown)), Some(0));
    }

    #[test]
    fn listed_bytes_are_unknown_until_every_directory_is_read() {
        let face = sfnt(&[(b"sbix", 100, 400)], 500, &[(100, &SBIX)]);
        let file = collection(&face, 2, 0);
        let directories = 12 + 8 + 2 * (12 + 16);
        let prefix = |length: usize| listed(reader(&file[..length]));
        assert_eq!(prefix(directories - 1), None);
        assert_eq!(prefix(directories), Some(400));
    }
}
