use super::pictographic::pictographic;

pub(crate) const TEXT_UNSUPPORTED: &str = "pdf_text_unsupported";
pub(crate) const RTL: &str = "right-to-left text";

pub(crate) fn unsupported(previous: Option<char>, ch: char) -> Option<&'static str> {
    let lone_joiner = ch == '\u{200D}' && !previous.is_some_and(joins_emoji);
    let emoji_selector = ch == '\u{FE0F}' && previous.is_some_and(pictographic);
    script(ch).filter(|_| !lone_joiner && !emoji_selector)
}

fn joins_emoji(ch: char) -> bool {
    matches!(u32::from(ch), 0x2600..=0x27BF | 0xFE0F | 0x1F000..=0x1FAFF)
}

fn script(ch: char) -> Option<&'static str> {
    match u32::from(ch) {
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x1AB0..=0x1AFF
        | 0x1CD0..=0x1CFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F
        | 0x1D165..=0x1D169
        | 0x1D16D..=0x1D172
        | 0x1D17B..=0x1D182
        | 0x1D185..=0x1D18B
        | 0x1D1AA..=0x1D1AD
        | 0x1D242..=0x1D244 => Some("combining marks"),
        0x0590..=0x08FF
        | 0x200F
        | 0x202B
        | 0x202E
        | 0x2067
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFC
        | 0x10800..=0x10FFF
        | 0x1E800..=0x1EFFF => Some(RTL),
        0x0900..=0x0FFF
        | 0x1000..=0x109F
        | 0x1700..=0x18AF
        | 0x1900..=0x1AAF
        | 0x1B00..=0x1C4F
        | 0xA800..=0xA8FF
        | 0xA980..=0xAAFF
        | 0xABC0..=0xABFF
        | 0x11000..=0x11FFF => Some("complex script"),
        0x1100..=0x11FF
        | 0x2E80..=0x2FFF
        | 0x3000..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF => Some("CJK text"),
        0x200D | 0xFE0F | 0x1F1E6..=0x1F1FF | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F => {
            Some("emoji sequence")
        }
        _ => None,
    }
}
