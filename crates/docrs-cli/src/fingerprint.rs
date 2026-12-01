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
pub(crate) const DIGITS: usize = 16;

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
/// Unicode hyphens ASCII and drops leader runs of three or more `.`, `·`,
/// `-` or `_`.
pub fn normalise(text: &str) -> String {
    let mut spelled = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' => {}
            c if c.is_whitespace() => {}
            '\u{2010}' | '\u{2011}' => spelled.push('-'),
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

pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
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
