use super::fonts::Face;

const DERIVED_CORE_PROPERTIES_15_1_DEFAULT_IGNORABLE_BUT_SOFT_HYPHEN: [(u32, u32); 16] = [
    (0x034F, 0x034F),
    (0x061C, 0x061C),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180F),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFF8),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0000, 0xE0FFF),
];

fn default_ignorable(ch: char) -> bool {
    let code = ch as u32;
    DERIVED_CORE_PROPERTIES_15_1_DEFAULT_IGNORABLE_BUT_SOFT_HYPHEN
        .iter()
        .any(|&(first, last)| (first..=last).contains(&code))
}

pub(crate) fn unmapped(face: &Face, ch: char) -> bool {
    default_ignorable(ch) && !face.has(ch)
}

pub(crate) fn glues(ch: char) -> bool {
    matches!(ch, '\u{200D}' | '\u{FEFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_property_holds_the_zero_width_characters_and_not_the_soft_hyphen_or_text() {
        for ch in [
            '\u{200B}',
            '\u{200C}',
            '\u{200D}',
            '\u{2060}',
            '\u{FEFF}',
            '\u{E0001}',
            '\u{E0FFF}',
        ] {
            assert!(default_ignorable(ch), "U+{:04X}", ch as u32);
        }
        for ch in [
            '\u{AD}',
            ' ',
            'a',
            '\u{200A}',
            '\u{2010}',
            '\u{2070}',
            '\u{E1000}',
        ] {
            assert!(!default_ignorable(ch), "U+{:04X}", ch as u32);
        }
    }
}
