// Fingerprints each text line of a PDF the way `docrs layout --stories
// --line-fingerprints` does a document's, to match Word's PDF with docrs'
// layout without the text. macOS only: pieces are the system PDF renderer's
// (`selectionsByLine` of each page's text); pieces whose boxes share most
// of their height are on one baseline and make one line, in x order, as a
// list label and its text do in docrs' `lines` and a table row's cells in
// its `table_lines`.
//
//   swift tools/layout/pdf-line-fingerprints.swift FILE.pdf SALT_FILE
//
// Prints one JSON object a line: page (from 1), top, height, x and width
// (points from the page's top-left corner), letters and fingerprint, and,
// when PDFKit gave the line in several pieces, `pieces` with each one's x,
// width, letters and fingerprint. Never prints the text or the salt.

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
    0x2010: "-", 0x2011: "-", 0xA7: "\u{25AA}", 0xFB00: "ff", 0xFB01: "fi", 0xFB02: "fl",
    0xFB03: "ffi", 0xFB04: "ffl", 0xFB05: "st", 0xFB06: "st",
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

struct Piece {
    let text: String
    let top: CGFloat
    let bottom: CGFloat
    let x: CGFloat
    let right: CGFloat

    /// On `other`'s baseline: their boxes share at least half the smaller height.
    func shares(_ other: Piece) -> Bool {
        let overlap = min(bottom, other.bottom) - max(top, other.top)
        return overlap >= min(bottom - top, other.bottom - other.top) / 2
    }
}

/// The letters and fingerprint fields of `text`.
func textFields(_ text: String) -> String {
    let scalars = normalise(text)
    var fingerprint = "null"
    if !scalars.isEmpty {
        var kept = String.UnicodeScalarView()
        kept.append(contentsOf: scalars)
        let code = HMAC<SHA256>.authenticationCode(for: Data(String(kept).utf8), using: key)
        fingerprint = "\"\(code.map { String(format: "%02x", $0) }.joined().prefix(16))\""
    }
    return "\"letters\":\(scalars.count),\"fingerprint\":\(fingerprint)"
}

func across(_ x: CGFloat, _ right: CGFloat) -> String {
    "\"x\":\(round(x)),\"width\":\(round(right - x))"
}

for index in 0..<pdf.pageCount {
    guard let page = pdf.page(at: index) else { continue }
    let box = page.bounds(for: .mediaBox)
    var lines: [[Piece]] = []
    for selection in page.selection(for: box)?.selectionsByLine() ?? [] {
        let bounds = selection.bounds(for: page)
        let piece = Piece(
            text: selection.string ?? "", top: box.maxY - bounds.maxY, bottom: box.maxY - bounds.minY,
            x: bounds.minX, right: bounds.maxX)
        if let at = lines.firstIndex(where: { $0[0].shares(piece) }) {
            lines[at].append(piece)
        } else {
            lines.append([piece])
        }
    }
    for line in lines.map({ $0.sorted { $0.x < $1.x } }).sorted(by: { $0[0].top < $1[0].top }) {
        let top = line.map(\.top).min()!
        let bottom = line.map(\.bottom).max()!
        let x = line[0].x
        let right = line.map(\.right).max()!
        var fields = "\"page\":\(index + 1),\"top\":\(round(top)),\"height\":\(round(bottom - top)),"
        fields += "\(across(x, right)),\(textFields(line.map(\.text).joined()))"
        if line.count > 1 {
            let pieces = line.map { "{\(across($0.x, $0.right)),\(textFields($0.text))}" }
            fields += ",\"pieces\":[\(pieces.joined(separator: ","))]"
        }
        print("{\(fields)}")
    }
}
