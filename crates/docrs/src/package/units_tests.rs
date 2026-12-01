use super::Package;
use crate::Limits;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// A package whose main part holds `paragraphs` empty paragraphs.
fn package(paragraphs: usize) -> Vec<u8> {
    let document = format!(
        "<w:document xmlns:w=\"{W}\"><w:body>{}</w:body></w:document>",
        "<w:p/>".repeat(paragraphs)
    );
    let parts = [
        ("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>".to_string()),
        ("_rels/.rels", "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>".to_string()),
        ("word/document.xml", document),
    ];
    let members = parts.iter().map(|(name, data)| (*name, data.as_bytes()));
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
