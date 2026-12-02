use std::rc::Rc;

use super::Styles;
use crate::layout::model::cascade::Part;
use crate::layout::model::props::FontRef;
use crate::layout::model::theme::{FontTable, read_theme};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn styles(body: &str) -> Styles {
    let xml = format!("<w:styles xmlns:w=\"{W}\">{body}</w:styles>");
    let tree = crate::xml::parse_str(&xml).unwrap();
    Styles::read(Some(&tree), &read_theme(None), false)
}

/// A table style resolved for a table holds its chain's formats, not
/// copies of them, unless two styles of the chain set the same part.
#[test]
fn a_resolved_table_style_shares_its_bases_formats() {
    let mut styles = styles(concat!(
        r#"<w:style w:type="table" w:styleId="base"><w:tblStylePr w:type="firstRow"><w:rPr><w:b/></w:rPr></w:tblStylePr><w:tblStylePr w:type="lastRow"/></w:style>"#,
        r#"<w:style w:type="table" w:styleId="a"><w:basedOn w:val="base"/></w:style>"#,
        r#"<w:style w:type="table" w:styleId="b"><w:basedOn w:val="base"/></w:style>"#,
        r#"<w:style w:type="table" w:styleId="c"><w:basedOn w:val="base"/><w:tblStylePr w:type="firstRow"><w:rPr><w:i/></w:rPr></w:tblStylePr></w:style>"#,
    ));
    let [a, b, c] = ["a", "b", "c"].map(|id| styles.table_style(Some(id)));
    let first = Part::FirstRow as usize;
    let last = Part::LastRow as usize;
    let shared = |x: &super::TableStyle, y: &super::TableStyle, part: usize| {
        Rc::ptr_eq(
            x.parts[part].as_ref().unwrap(),
            y.parts[part].as_ref().unwrap(),
        )
    };
    assert!(shared(&a, &b, first));
    assert!(shared(&a, &b, last));
    assert!(Rc::ptr_eq(
        a.parts[last].as_ref().unwrap(),
        &styles.empty_part
    ));
    assert!(!shared(&a, &c, first));
    let merged = c.parts[first].as_ref().unwrap();
    assert_eq!(
        (merged.rpr.bold, merged.rpr.italic),
        (Some(true), Some(true))
    );
}

/// A format that clears a stop the table style sets leaves the stop, as
/// before formats were shared: only a style below it holds the clear.
#[test]
fn a_formats_clear_tab_stop_keeps_the_table_styles_stop() {
    let mut styles = styles(concat!(
        r#"<w:style w:type="table" w:styleId="t"><w:pPr><w:tabs><w:tab w:val="left" w:pos="4000"/></w:tabs></w:pPr>"#,
        r#"<w:tblStylePr w:type="firstRow"><w:pPr><w:tabs><w:tab w:val="clear" w:pos="4000"/></w:tabs></w:pPr></w:tblStylePr></w:style>"#,
    ));
    let style = styles.table_style(Some("t"));
    let first = style.part(Part::FirstRow).unwrap();
    assert!(first.ppr.tabs.is_empty());
    let mut ppr = style.ppr.clone();
    ppr.merge(&first.ppr);
    assert_eq!(
        ppr.tabs.iter().map(|tab| tab.pos).collect::<Vec<_>>(),
        [200.0]
    );
}

/// Styles based on one share its font name and tab stops; a font name
/// longer than any font's is not read.
#[test]
fn derived_styles_share_their_bases_font_name_and_tab_stops() {
    let long = "F".repeat(256);
    let mut styles = styles(&format!(
        concat!(
            r#"<w:style w:styleId="base"><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs></w:pPr><w:rPr><w:rFonts w:ascii="Base" w:hAnsi="{0}"/></w:rPr></w:style>"#,
            r#"<w:style w:styleId="a"><w:basedOn w:val="base"/></w:style>"#,
            r#"<w:style w:styleId="b"><w:basedOn w:val="base"/></w:style>"#,
        ),
        long
    ));
    let [a, b] = ["a", "b"].map(|id| styles.chain(id));
    let (Some(FontRef::Name(x)), Some(FontRef::Name(y))) = (&a.1.ascii, &b.1.ascii) else {
        panic!("a font name: {:?}", a.1.ascii);
    };
    assert_eq!(&**x, "Base");
    assert!(Rc::ptr_eq(x, y));
    assert!(Rc::ptr_eq(&a.0.tabs, &b.0.tabs));
    assert_eq!(a.1.hansi, None);
}

/// A font name of 255 bytes is read, in a style or the theme; one longer
/// is not.
#[test]
fn font_names_are_read_up_to_255_bytes() {
    let [fits, long] = [255, 256].map(|len| "F".repeat(len));
    let mut styles = styles(&format!(
        r#"<w:style w:styleId="s"><w:rPr><w:rFonts w:ascii="{fits}" w:hAnsi="{long}"/></w:rPr></w:style>"#
    ));
    let chain = styles.chain("s");
    let rpr = &chain.1;
    assert!(matches!(&rpr.ascii, Some(FontRef::Name(name)) if name.len() == 255));
    assert_eq!(rpr.hansi, None);
    let theme = |name: &str| {
        let xml = format!(
            r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:minorFont><a:latin typeface="{name}"/></a:minorFont></a:theme>"#
        );
        read_theme(Some(&crate::xml::parse_str(&xml).unwrap())).minor
    };
    assert_eq!(theme(&fits).map(|name| name.len()), Some(255));
    assert_eq!(theme(&long), None);
    let fonts = format!(
        r#"<w:fonts xmlns:w="{W}"><w:font w:name="a"><w:altName w:val="{fits}"/></w:font><w:font w:name="b"><w:altName w:val="{long}"/></w:font><w:font w:name="{long}"/></w:fonts>"#
    );
    let table = FontTable::read(Some(&crate::xml::parse_str(&fonts).unwrap()));
    assert_eq!(table.alt_name("a").map(str::len), Some(255));
    assert_eq!(table.alt_name("b"), None);
    assert_eq!(table.kind("a"), table.kind("b"));
    assert_ne!(table.kind(&long), table.kind("a"));
}
