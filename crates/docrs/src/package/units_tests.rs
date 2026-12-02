use std::collections::BTreeSet;
use std::sync::atomic::Ordering;

use super::Package;
use crate::xml::{self, parse_counted};
use crate::{ErrorKind, Limits};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// A package whose main part holds `paragraphs` empty paragraphs.
fn package(paragraphs: usize) -> Vec<u8> {
    package_with(paragraphs, &[])
}

/// [`package`] with these members too.
fn package_with(paragraphs: usize, more: &[(&str, String)]) -> Vec<u8> {
    let document = format!(
        "<w:document xmlns:w=\"{W}\"><w:body>{}</w:body></w:document>",
        "<w:p/>".repeat(paragraphs)
    );
    let parts = [
        ("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>".to_string()),
        ("_rels/.rels", "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>".to_string()),
        ("word/document.xml", document),
    ];
    let members = parts
        .iter()
        .map(|(name, data)| (*name, data.as_bytes()))
        .chain(more.iter().map(|(name, data)| (*name, data.as_bytes())));
    super::zip_write::write_archive(members, &Limits::default()).unwrap()
}

#[test]
fn a_part_removed_and_added_again_gives_its_units_back() {
    let limits = Limits {
        max_xml_units: 150,
        ..Limits::trusted()
    };
    let mut package = Package::open(&package(100), &limits).unwrap();
    let name = "word/document.xml";
    let bytes = package.part(name).unwrap().current_bytes().into_owned();
    let tree = package.xml(name).unwrap().clone();
    package.remove_part(name);
    package.add_xml_part(name, "application/xml", tree).unwrap();
    package.commit_bytes(name, bytes).unwrap();
    package.xml(name).unwrap();
}

fn charged(package: &Package) -> u64 {
    package.units.0.load(Ordering::Relaxed)
}

fn recorded(package: &Package) -> u64 {
    package
        .parts
        .iter()
        .filter_map(|part| part.units.get())
        .sum()
}

fn paragraphs(count: usize) -> String {
    format!("<w:x xmlns:w=\"{W}\">{}</w:x>", "<w:p/>".repeat(count))
}

#[test]
fn relationships_and_content_types_are_charged_once() {
    let package = Package::open(&package(0), &Limits::default()).unwrap();
    let opened = charged(&package);
    let types = package
        .part("[Content_Types].xml")
        .unwrap()
        .units
        .get()
        .copied();
    let root = package.part("_rels/.rels").unwrap().units.get().copied();
    assert!(types.is_some_and(|u| u > 0) && root.is_some_and(|u| u > 0));
    for _ in 0..3 {
        package.relationships_at("/").unwrap();
    }
    assert_eq!(charged(&package), opened);
    assert_eq!(recorded(&package), opened);
}

#[test]
fn a_committed_tree_gives_the_replaced_trees_units_back() {
    let limits = Limits {
        max_xml_units: 150,
        ..Limits::trusted()
    };
    let more = [("word/theme.xml", paragraphs(100))];
    let mut package = Package::open(&package_with(100, &more), &limits).unwrap();
    let name = "word/document.xml";
    package.xml(name).unwrap();
    assert!(package.xml("word/theme.xml").is_err());
    package
        .commit_tree(
            name,
            xml::parse(b"<w:document xmlns:w='x'/>", &limits).unwrap(),
        )
        .unwrap();
    package.xml("word/theme.xml").unwrap();
    assert_eq!(charged(&package), recorded(&package));
}

#[test]
fn a_copy_is_charged_what_its_parts_record() {
    let package = Package::open(&package(100), &Limits::default()).unwrap();
    package.xml("word/document.xml").unwrap();
    let copy = package.clone();
    assert_eq!(charged(&copy), recorded(&copy));
    assert_eq!(charged(&copy), charged(&package));
}

#[test]
fn first_reads_on_threads_stay_within_the_total() {
    let more = [
        ("word/a.xml", paragraphs(100)),
        ("word/b.xml", paragraphs(100)),
    ];
    let bytes = package_with(0, &more);
    let opened = charged(&Package::open(&bytes, &Limits::default()).unwrap());
    let limits = Limits {
        max_xml_units: opened + 150,
        ..Limits::default()
    };
    for _ in 0..50 {
        let package = Package::open(&bytes, &limits).unwrap();
        let read = std::thread::scope(|scope| {
            let a = scope.spawn(|| package.xml("word/a.xml").is_ok());
            let b = scope.spawn(|| package.xml("word/b.xml").is_ok());
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert!(!(read[0] && read[1]), "both read");
        assert!(charged(&package) <= limits.max_xml_units);
        assert_eq!(charged(&package), recorded(&package));
    }
}

#[test]
fn long_names_are_charged_as_text() {
    let units = |name: &str, attribute: &str| {
        let xml = format!("<{name} {attribute}=\"\"/>");
        parse_counted(xml.as_bytes(), &Limits::trusted(), 0)
            .unwrap()
            .1
    };
    assert_eq!(units(&"e".repeat(32), &"a".repeat(32)), 1);
    assert_eq!(units(&"e".repeat(32 + 160), &"a".repeat(32)), 11);
    assert_eq!(units(&"e".repeat(32), &"a".repeat(32 + 320)), 21);
}

#[test]
fn staged_relationships_past_the_limits_are_refused_before_the_commit() {
    let limits = Limits {
        max_xml_nodes: 50,
        ..Limits::default()
    };
    let package = Package::open(&package(0), &limits).unwrap();
    let rels = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
        (0..60)
            .map(|i| format!("<Relationship Id=\"r{i}\" Type=\"t\" Target=\"x{i}.xml\"/>"))
            .collect::<String>()
    );
    let tree = xml::parse(rels.as_bytes(), &Limits::trusted()).unwrap();
    let staged = [("word/_rels/document.xml.rels", &tree)];
    let err = package
        .preflight_commit([], [], &BTreeSet::new(), None, staged)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ResourceLimit);
}

#[test]
fn reachability_is_not_computed_from_unreadable_relationships() {
    let limits = Limits {
        max_xml_nodes: 50,
        ..Limits::default()
    };
    let mut package = Package::open(&package(0), &limits).unwrap();
    let rels = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
        "<Relationship Id=\"r\" Type=\"t\" Target=\"x.xml\"/>".repeat(60)
    );
    package
        .commit_bytes("_rels/.rels", rels.into_bytes())
        .unwrap();
    assert!(package.refresh_reachability().is_err());
    assert!(package.part("word/document.xml").unwrap().is_reachable());
}

#[test]
fn diagnosis_reports_relationships_past_the_limits() {
    let opened = package(0);
    let mut members = super::zip_read::read_archive(&opened, &Limits::default())
        .unwrap()
        .members;
    let rels = members
        .iter_mut()
        .find(|m| m.name == "_rels/.rels")
        .unwrap();
    let extra = "<Relationship Id=\"x\" Type=\"t\" Target=\"x.xml\"/>".repeat(60);
    let text = String::from_utf8(rels.data.clone()).unwrap();
    rels.data = text
        .replace("</Relationships>", &format!("{extra}</Relationships>"))
        .into_bytes();
    let bytes = super::zip_write::write_archive(
        members.iter().map(|m| (m.name.as_str(), m.data.as_slice())),
        &Limits::default(),
    )
    .unwrap();
    let limits = Limits {
        max_xml_nodes: 50,
        ..Limits::default()
    };
    let diagnosis = super::diagnose::diagnose_bytes("x.docx", &bytes, &limits);
    assert!(!diagnosis.readable);
    assert_eq!(diagnosis.kind, "resource-limit");
}

#[test]
fn a_part_charged_at_open_is_not_charged_again_as_a_tree() {
    let opened = charged(&Package::open(&package(0), &Limits::default()).unwrap());
    let limits = Limits {
        max_xml_units: opened,
        ..Limits::default()
    };
    let package = Package::open(&package(0), &limits).unwrap();
    package.xml("_rels/.rels").unwrap();
    package.xml("[Content_Types].xml").unwrap();
    assert_eq!(charged(&package), opened);
    assert_eq!(recorded(&package), opened);
}

#[test]
fn two_first_reads_of_one_part_on_threads_both_succeed() {
    let more = [("word/a.xml", paragraphs(20_000))];
    let bytes = package_with(0, &more);
    let probe = Package::open(&bytes, &Limits::default()).unwrap();
    let opened = charged(&probe);
    probe.xml("word/a.xml").unwrap();
    let limits = Limits {
        max_xml_units: charged(&probe) + 10_000,
        ..Limits::default()
    };
    let refused = (0..200)
        .filter(|_| {
            let package = Package::open(&bytes, &limits).unwrap();
            let barrier = std::sync::Barrier::new(2);
            let read = || {
                barrier.wait();
                package.xml("word/a.xml").is_ok()
            };
            let both = std::thread::scope(|scope| {
                let a = scope.spawn(read);
                let b = scope.spawn(read);
                a.join().unwrap() && b.join().unwrap()
            });
            assert_eq!(charged(&package), recorded(&package));
            assert!(charged(&package) > opened);
            !both
        })
        .count();
    assert_eq!(refused, 0, "a read was refused in {refused} of 200 rounds");
}

#[test]
fn a_copy_holding_a_parts_units_without_its_tree_reads_it() {
    let more = [("word/a.xml", paragraphs(20_000))];
    let bytes = package_with(0, &more);
    let probe = Package::open(&bytes, &Limits::default()).unwrap();
    probe.xml("word/a.xml").unwrap();
    let limits = Limits {
        max_xml_units: charged(&probe) + 10_000,
        ..Limits::default()
    };
    let package = Package::open(&bytes, &limits).unwrap();
    let units = charged(&probe) - charged(&package);
    // What a copy taken between another reader's charge and its tree holds.
    let part = package.part("word/a.xml").unwrap();
    part.units.set(units).unwrap();
    package.units.0.fetch_add(units, Ordering::Relaxed);
    let copy = package.clone();
    copy.xml("word/a.xml").unwrap();
    assert_eq!(charged(&copy), recorded(&copy));
}

/// Whether `read` succeeds when it starts while another reader of `member`
/// has added its units to the total and not yet recorded them.
fn reads_while_another_admits(
    more: &[(&str, String)],
    member: &str,
    read: impl Fn(&Package) -> bool + Sync,
) -> bool {
    let bytes = package_with(0, more);
    let probe = Package::open(&bytes, &Limits::default()).unwrap();
    assert!(read(&probe));
    let units = *probe.part(member).unwrap().units.get().unwrap();
    let limits = Limits {
        max_xml_units: charged(&probe) + units / 2,
        ..Limits::default()
    };
    let package = Package::open(&bytes, &limits).unwrap();
    std::thread::scope(|scope| {
        let held = package.units.1.lock().unwrap();
        package.units.0.fetch_add(units, Ordering::Relaxed);
        let reader = scope.spawn(|| read(&package));
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = package.part(member).unwrap().units.set(units);
        drop(held);
        reader.join().unwrap()
    })
}

#[test]
fn a_read_while_another_admits_the_part_succeeds() {
    let more = [("word/a.xml", paragraphs(50))];
    assert!(reads_while_another_admits(&more, "word/a.xml", |package| {
        package.xml("word/a.xml").is_ok()
    }));
}

#[test]
fn a_relationships_read_while_another_admits_them_succeeds() {
    let rels = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
        (0..50)
            .map(|i| format!("<Relationship Id=\"r{i}\" Type=\"t\" Target=\"x{i}.xml\"/>"))
            .collect::<String>()
    );
    let more = [
        ("word/a.xml", paragraphs(1)),
        ("word/_rels/a.xml.rels", rels),
    ];
    assert!(reads_while_another_admits(
        &more,
        "word/_rels/a.xml.rels",
        |package| { package.relationships_at("/word/a.xml").is_ok() }
    ));
}
