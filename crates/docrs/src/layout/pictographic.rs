const EMOJI_DATA_15_1_EXTENDED_PICTOGRAPHIC: [(u32, u32); 78] = [
    (0x00A9, 0x00A9),
    (0x00AE, 0x00AE),
    (0x203C, 0x203C),
    (0x2049, 0x2049),
    (0x2122, 0x2122),
    (0x2139, 0x2139),
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x2388, 0x2388),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x2605),
    (0x2607, 0x2612),
    (0x2614, 0x2685),
    (0x2690, 0x2705),
    (0x2708, 0x2712),
    (0x2714, 0x2714),
    (0x2716, 0x2716),
    (0x271D, 0x271D),
    (0x2721, 0x2721),
    (0x2728, 0x2728),
    (0x2733, 0x2734),
    (0x2744, 0x2744),
    (0x2747, 0x2747),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2763, 0x2767),
    (0x2795, 0x2797),
    (0x27A1, 0x27A1),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
    (0x1F000, 0x1F0FF),
    (0x1F10D, 0x1F10F),
    (0x1F12F, 0x1F12F),
    (0x1F16C, 0x1F171),
    (0x1F17E, 0x1F17F),
    (0x1F18E, 0x1F18E),
    (0x1F191, 0x1F19A),
    (0x1F1AD, 0x1F1E5),
    (0x1F201, 0x1F20F),
    (0x1F21A, 0x1F21A),
    (0x1F22F, 0x1F22F),
    (0x1F232, 0x1F23A),
    (0x1F23C, 0x1F23F),
    (0x1F249, 0x1F3FA),
    (0x1F400, 0x1F53D),
    (0x1F546, 0x1F64F),
    (0x1F680, 0x1F6FF),
    (0x1F774, 0x1F77F),
    (0x1F7D5, 0x1F7FF),
    (0x1F80C, 0x1F80F),
    (0x1F848, 0x1F84F),
    (0x1F85A, 0x1F85F),
    (0x1F888, 0x1F88F),
    (0x1F8AE, 0x1F8FF),
    (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945),
    (0x1F947, 0x1FAFF),
    (0x1FC00, 0x1FFFD),
];

const EMOJI_DATA_15_1_EMOJI_MODIFIER: (u32, u32) = (0x1F3FB, 0x1F3FF);
const PROP_LIST_15_1_REGIONAL_INDICATOR: (u32, u32) = (0x1F1E6, 0x1F1FF);
const COMBINING_ENCLOSING_KEYCAP: u32 = 0x20E3;

pub(crate) fn emoji(ch: char) -> bool {
    let code = ch as u32;
    let within = |(first, last): (u32, u32)| (first..=last).contains(&code);
    pictographic(ch)
        || within(EMOJI_DATA_15_1_EMOJI_MODIFIER)
        || within(PROP_LIST_15_1_REGIONAL_INDICATOR)
        || code == COMBINING_ENCLOSING_KEYCAP
}

pub(crate) fn pictographic(ch: char) -> bool {
    let code = ch as u32;
    EMOJI_DATA_15_1_EXTENDED_PICTOGRAPHIC
        .binary_search_by(|&(first, last)| {
            if last < code {
                std::cmp::Ordering::Less
            } else if first > code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_property_holds_the_probed_emoji_and_not_text_or_neighbours() {
        for ch in [
            '\u{2705}',
            '\u{274C}',
            '\u{1F534}',
            '\u{1F4B0}',
            '\u{A9}',
            '\u{1FFFD}',
        ] {
            assert!(pictographic(ch), "U+{:04X}", ch as u32);
        }
        for ch in [
            'a',
            ' ',
            '\u{2713}',
            '\u{2706}',
            '\u{274D}',
            '\u{FE0F}',
            '\u{1F3FB}',
            '\u{1FFFE}',
        ] {
            assert!(!pictographic(ch), "U+{:04X}", ch as u32);
        }
    }

    #[test]
    fn the_emoji_set_adds_skin_tones_flag_letters_and_the_keycap_but_not_selectors_or_joiners() {
        for ch in [
            '\u{2705}',
            '\u{1F3FB}',
            '\u{1F3FF}',
            '\u{1F1E6}',
            '\u{1F1FF}',
            '\u{20E3}',
        ] {
            assert!(emoji(ch), "U+{:04X}", ch as u32);
        }
        for ch in [
            '1',
            '\u{20E2}',
            '\u{20E4}',
            '\u{FE0E}',
            '\u{FE0F}',
            '\u{200D}',
            '#',
            '\u{E0067}',
            '\u{E007F}',
        ] {
            assert!(!emoji(ch), "U+{:04X}", ch as u32);
        }
    }
}
