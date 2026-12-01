use std::rc::Rc;

use super::Styles;
use crate::layout::model::cascade::Part;
use crate::layout::model::theme::read_theme;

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
