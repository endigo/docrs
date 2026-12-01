//! Keyed line fingerprints for `layout --stories --line-fingerprints`:
//! a line's letter count and an HMAC-SHA-256 of its normalised text keyed
//! with the caller's salt, so lines can be matched with another layout's
//! without the text. `tools/layout/pdf-line-fingerprints.swift` computes the
//! same for a PDF's lines.

use std::path::Path;

use docrs::{Error, Result};
use sha2::{Digest, Sha256};

/// The fewest salt bytes accepted.
const MIN_SALT: usize = 16;
/// Hex digits of the HMAC kept.
const DIGITS: usize = 16;

/// The caller's key. Never printed.
pub struct Salt(Vec<u8>);

impl Salt {
    /// A salt file's bytes, less one trailing line end.
    pub fn read(path: &Path) -> Result<Salt> {
        let mut bytes = std::fs::read(path).map_err(|err| {
            Error::io(
                "salt_unreadable",
                format!("reading the --line-fingerprints salt file: {err}"),
                err,
            )
        })?;
        for end in *b"\n\r" {
            if bytes.last() == Some(&end) {
                bytes.pop();
            }
        }
        if bytes.len() < MIN_SALT {
            return Err(Error::invalid_argument(
                "salt_too_short",
                format!("the --line-fingerprints salt file needs at least {MIN_SALT} bytes"),
            ));
        }
        Ok(Salt(bytes))
    }

    /// The letters `text` keeps once normalised, and its fingerprint when
    /// it keeps any.
    pub fn line(&self, text: &str) -> (usize, Option<String>) {
        let normal = normalise(text);
        let letters = normal.chars().count();
        let digest = hmac_sha256(&self.0, normal.as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        (letters, (letters > 0).then(|| hex[..DIGITS].to_string()))
    }
}

/// Drops invisible characters and white space, spells out ligatures, makes
/// Unicode hyphens ASCII, reads `§` as `▪` and drops leader runs of three
/// or more `.`, `·`, `-` or `_`.
pub fn normalise(text: &str) -> String {
    let mut spelled = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' => {}
            c if c.is_whitespace() => {}
            '\u{2010}' | '\u{2011}' => spelled.push('-'),
            // Word for Mac's PDFs carry Wingdings' bullet U+F0A7 as its low
            // byte; docrs' carry the ▪ it draws.
            '\u{A7}' => spelled.push('\u{25AA}'),
            '\u{FB00}' => spelled.push_str("ff"),
            '\u{FB01}' => spelled.push_str("fi"),
            '\u{FB02}' => spelled.push_str("fl"),
            '\u{FB03}' => spelled.push_str("ffi"),
            '\u{FB04}' => spelled.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => spelled.push_str("st"),
            c => spelled.push(c),
        }
    }
    let chars: Vec<char> = spelled.chars().collect();
    let mut out = String::with_capacity(spelled.len());
    let mut start = 0;
    while start < chars.len() {
        let c = chars[start];
        let end = start + chars[start..].iter().take_while(|&&d| d == c).count();
        if !(matches!(c, '.' | '\u{B7}' | '-' | '_') && end - start >= 3) {
            out.extend(&chars[start..end]);
        }
        start = end;
    }
    out
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// RFC 4231 test cases 2 and 6 (a key longer than a block).
    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn normalising_drops_spacing_invisibles_and_leaders() {
        assert_eq!(
            normalise("1.\tIntro\u{AD}duc\u{2011}tion  \u{FB01}ne . . . . . 12\u{A0}"),
            "1.Introduc-tionfine12"
        );
        assert_eq!(normalise("Wait... no—ok"), "Waitno—ok");
        assert_eq!(normalise("a..b"), "a..b");
        assert_eq!(normalise("\u{A7} item"), normalise("\u{25AA} item"));
    }

    #[test]
    fn a_line_s_fingerprint_is_keyed_and_short() {
        let salt = Salt(b"0123456789abcdef".to_vec());
        let other = Salt(b"fedcba9876543210".to_vec());
        let (letters, print) = salt.line("Hello  world");
        assert_eq!(letters, 10);
        let print = print.unwrap();
        assert_eq!(print.len(), DIGITS);
        assert_eq!(salt.line("Hello world").1.unwrap(), print);
        assert_ne!(other.line("Hello world").1.unwrap(), print);
        assert_eq!(salt.line(" \t"), (0, None));
    }
}
