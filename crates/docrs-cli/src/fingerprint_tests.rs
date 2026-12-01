//! `fingerprint`'s unit tests, apart so that the parity test, which
//! includes `fingerprint.rs`, does not run them again.

use crate::fingerprint::{DIGITS, Salt, hmac_sha256, normalise};

/// The salt read from a file holding `bytes`.
fn salt_of(bytes: &[u8]) -> Salt {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("salt");
    std::fs::write(&path, bytes).unwrap();
    Salt::read(&path).unwrap()
}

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
}

#[test]
fn a_line_s_fingerprint_is_keyed_and_short() {
    let salt = salt_of(b"0123456789abcdef");
    let other = salt_of(b"fedcba9876543210");
    let (letters, print) = salt.line("Hello  world");
    assert_eq!(letters, 10);
    let print = print.unwrap();
    assert_eq!(print.len(), DIGITS);
    assert_eq!(salt.line("Hello world").1.unwrap(), print);
    assert_ne!(other.line("Hello world").1.unwrap(), print);
    assert_eq!(salt.line(" \t"), (0, None));
}
