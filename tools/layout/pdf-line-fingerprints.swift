// Fingerprints each text line of a PDF the way `docrs layout --stories
// --line-fingerprints` does a document's, to match Word's PDF with docrs'
// layout without the text. macOS only: lines are PDFKit's (`selectionsByLine`
// of each page's text), in its reading order.
//
//   swift tools/layout/pdf-line-fingerprints.swift FILE.pdf SALT_FILE
//
// Prints one JSON object a line: page (from 1), top and height (points from
// the page's top-left corner), letters and fingerprint. Never prints the
// text or the salt.

import CryptoKit
import Foundation
import PDFKit

func fail(_ message: String) -> Never {
    FileHandle.standardError.write("pdf-line-fingerprints: \(message)\n".data(using: .utf8)!)
    exit(2)
}

let args = CommandLine.arguments
guard args.count == 3 else { fail("usage: pdf-line-fingerprints.swift FILE.pdf SALT_FILE") }
guard let pdf = PDFDocument(url: URL(fileURLWithPath: args[1])) else { fail("cannot read the PDF") }
guard var salt = FileManager.default.contents(atPath: args[2]) else { fail("cannot read the salt file") }
for end in [UInt8(ascii: "\n"), UInt8(ascii: "\r")] where salt.last == end {
    salt.removeLast()
}
guard salt.count >= 16 else { fail("the salt file needs at least 16 bytes") }
let key = SymmetricKey(data: salt)

let invisible: Set<UInt32> = [0xAD, 0x200B, 0x200C, 0x200D, 0x2060, 0xFEFF]
let spelled: [UInt32: String] = [
    0x2010: "-", 0x2011: "-", 0xFB00: "ff", 0xFB01: "fi", 0xFB02: "fl", 0xFB03: "ffi",
    0xFB04: "ffl", 0xFB05: "st", 0xFB06: "st",
]
let leaders: Set<Unicode.Scalar> = [".", "\u{B7}", "-", "_"]

/// The same normalisation as docrs-cli's `fingerprint::normalise`.
func normalise(_ text: String) -> [Unicode.Scalar] {
    var kept: [Unicode.Scalar] = []
    for scalar in text.unicodeScalars {
        if invisible.contains(scalar.value) || scalar.properties.isWhitespace { continue }
        if let spelling = spelled[scalar.value] {
            kept.append(contentsOf: spelling.unicodeScalars)
        } else {
            kept.append(scalar)
        }
    }
    var out: [Unicode.Scalar] = []
    var start = 0
    while start < kept.count {
        var end = start
        while end < kept.count && kept[end] == kept[start] { end += 1 }
        if !(leaders.contains(kept[start]) && end - start >= 3) {
            out.append(contentsOf: kept[start..<end])
        }
        start = end
    }
    return out
}

func round(_ value: CGFloat) -> Double { (Double(value) * 100).rounded() / 100 }

for index in 0..<pdf.pageCount {
    guard let page = pdf.page(at: index) else { continue }
    let box = page.bounds(for: .mediaBox)
    let lines = page.selection(for: box)?.selectionsByLine() ?? []
    for line in lines {
        let scalars = normalise(line.string ?? "")
        var text = String.UnicodeScalarView()
        text.append(contentsOf: scalars)
        let letters = scalars.count
        var fingerprint = "null"
        if letters > 0 {
            let code = HMAC<SHA256>.authenticationCode(for: Data(String(text).utf8), using: key)
            let hex = code.map { String(format: "%02x", $0) }.joined()
            fingerprint = "\"\(hex.prefix(16))\""
        }
        let bounds = line.bounds(for: page)
        let top = box.maxY - bounds.maxY
        print("{\"page\":\(index + 1),\"top\":\(round(top)),\"height\":\(round(bounds.height)),\"letters\":\(letters),\"fingerprint\":\(fingerprint)}")
    }
}
