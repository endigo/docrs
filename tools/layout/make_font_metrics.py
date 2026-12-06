#!/usr/bin/env python3
"""Write crates/docrs/src/layout/font_metrics.bin.

Width and line-height tables for estimating where Word breaks lines and
pages: for every font face Word for Mac can use, its units per em, hhea
ascender/descender/line gap (Word for Mac's single line height is their sum
times the size) and the advance width of each code point in CODEPOINTS.
Numbers only: no font file, outline or other glyph data is written.

Word for Mac's single line height is hhea ascender + descender + line gap
for almost every font; tools/layout/line_heights.tsv holds the line height
Word was measured to use for each family (40 pt lines, see
tools/layout/README.md). Where it differs from the formula by more than
0.004 em, the line gap is adjusted so the table gives the measured value.

Word for Mac lays out a font name it cannot resolve in Cambria (or Calibri,
see fonts.rs); a family measured at exactly Cambria's line height is such
a name (an Apple style face Word does not offer by that name) and is left
out, so layout substitutes it as Word does. "Times" is Times New Roman to
Word and is left to the alias.

Faces are taken in Word for Mac's order of precedence (an installed system
font wins over Word's own copy, which wins over a downloaded cloud font),
keyed the way documents name fonts: the family name, with a non-standard
style appended ("Calibri Light", "Aptos SemiBold") and the four standard
styles as bold/italic flags.

    python3 tools/layout/make_font_metrics.py [font directories...]

Symbol fonts (Symbol, Wingdings, Webdings) are measured over their
private-use range U+F020-F0FF, where documents' bullet characters land.

Pair kerning is kept for text faces between the code points of
KERN_CODEPOINTS, twice: compatibility mode 15's (the GPOS table's 'kern'
feature, else the classic 'kern' table) and the 'kern' table's alone, which
Word for Mac uses below mode 15. Documents written by recent Word turn
kerning on (`w:kern`), and it moves line breaks.

    python3 tools/layout/make_font_metrics.py --patch [--family NAME...] [font directories...]

extends the committed table instead (see patch()): a full run drops the
faces this machine lacks. A row of line_heights.tsv with a style in its
fourth column ("Bold") is that face's own measurement.

Ligatures are kept for text faces whose GSUB ligates kerning code points
('liga', 'calt', 'hlig' and 'dlig', as layout/gsub.rs reads them), and
the kerning pairs take in the ligature glyphs.

Format (little-endian, zlib-compressed): b"DCFM", u16 version (6), u16
code point set count, per set a u16 count and the code points (u32 each),
the kerning code points (u8 count, u32 each),
u16 face count, then per face a u8 name length and UTF-8 family name, u8
flags (1 bold, 2 italic, 4 symbol, 8 only in the fallback symbols'
cascade, 16 sans, 32 serif: PANOSE's serif style), u8 code point set,
u16 units per em, i16 ascender, i16 descender (positive), i16 line gap,
u16 average width, one u16 advance per
code point of its set (0xFFFF when missing, 0xFFFE when unknown), then
the ligatures (a u8 count and per ligature glyph a u16 advance and u8
flags, a u16 rule count and per rule a u8 lookup ordinal, u8 feature bits,
u8 key count, the u8 key indices and the u8 ligature index; a key index
past the kerning code points names a ligature glyph), then a u16 kerning
pair count and per pair the u8 indices of the left and right keys and the
i16 adjustment, sorted (mode 15's pairs), then the 'kern' table's pairs
the same way, or a count of 0xFFFF alone when they are mode 15's. The
'kern' table's pairs hold no ligature: a run that ligates kerns as mode 15.

A ligature with flag 1 kerns on its left side as its last letter does,
with flag 2 on its right side as its first letter does (the letters of the
first rule that forms it, followed through ligatures). The stored pairs are
the letters' pairs and those of a ligature's pairs that differ from what
the flags give, an adjustment of 0 included; a reader derives the rest.
"""

import glob
import os
import re
import struct
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ttf  # noqa: E402

OUT = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "../../crates/docrs/src/layout/font_metrics.bin"
)

HOME = os.path.expanduser("~")
DIRECTORIES = [
    "/System/Library/Fonts/Supplemental",
    "/System/Library/Fonts",
    "/Library/Fonts",
    "/Applications/Microsoft Word.app/Contents/Resources/DFonts",
    HOME + "/Library/Group Containers/UBF8T346G9.Office/FontCache/4/CloudFonts",
]

CODEPOINTS = (
    list(range(0x20, 0x7F))
    + list(range(0xA0, 0x180))
    + list(range(0x2010, 0x2028))
    + list(range(0x2030, 0x203B))
    + [0x20AC, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x25A0, 0x25AA, 0x25CF, 0x2610, 0x2612, 0x2713]
)

FALLBACK_SYMBOLS = "\u2713\u2714\u2715\u2716\u2717\u2718\u2190\u2191\u2192\u2193\u2194\u21d2\u25a0\u25a1\u25aa\u25ab\u25b2\u25b3\u25b6\u25ba\u25bc\u25bd\u25c0\u25c6\u25c7\u25cb\u25cf\u25e6\u2605\u2606\u2610\u2611\u2612"
CODEPOINTS = sorted(set(CODEPOINTS) | {ord(c) for c in FALLBACK_SYMBOLS})

SYMBOL_CODEPOINTS = list(range(0xF020, 0xF100))

KERN_CODEPOINTS = list(range(0x20, 0x7F)) + [0xA0, 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026]
SYMBOL_FAMILIES = ("Symbol", "Wingdings", "Wingdings 2", "Wingdings 3", "Webdings")

BALLOT_BOX_FAMILIES = ("MS Gothic",)

CASCADE_FAMILIES = ("Apple Color Emoji", "Cambria Math", "Segoe UI Symbol")
KEPT_FAMILIES = BALLOT_BOX_FAMILIES + CASCADE_FAMILIES

VERSION = 6
SAME_PAIRS = 0xFFFF
MISSING = 0xFFFF
UNKNOWN = 0xFFFE

SKIP_PREFIXES = (".", "Apple Color Emoji", "LastResort", "Noto Sans", "Noto Serif", "STIX", "Zapf Dingbats", "Bodoni Ornaments", "Segoe UI Emoji", "Marlett", "MT Extra", "Bookshelf Symbol", "MS Reference Specialty", "Monotype Sorts")


SKIP_FAMILIES = re.compile(
    r"^(Hiragino|Songti|Heiti|ST[A-Z]|PingFang|MS (P?Gothic|P?Mincho|UI Gothic)|Yu (Gothic|Mincho)|Meiryo"
    r"|Malgun|Gulim|Dotum|Batang|Gungsuh|P?MingLiU|N?SimSun|SimHei|KaiTi|FangSong|DengXian|Microsoft "
    r"(YaHei|JhengHei|Himalaya|Yi Baiti|Tai Le|New Tai Lue)|HG|Apple SD Gothic|Apple Symbols|Kohinoor|Mukta"
    r"|Myanmar|Sukhumvit|Thonburi|Ayuthaya|Krungthep|Silom|Sathu|Angsana|Cordia|TH Sarabun|Mangal|Latha"
    r"|Gautami|Kartika|Tunga|Nyala|Mongolian Baiti|Plantagenet|Euphemia|Kefa|Shree Devanagari|Dubai|David"
    r"|Segoe UI (Historic|Symbol)|System Font|InaiMathi|Lao |Khmer|Arial Unicode|Cambria Math)"
    r"|(Sangam)? MN$"
)


def style_of(subfamily):
    """(extra style words, bold, italic) of a subfamily name."""
    words = subfamily.replace("Oblique", "Italic").split()
    italic = "Italic" in words
    words = [w for w in words if w != "Italic"]
    bold = words == ["Bold"]
    if words in (["Regular"], ["Roman"], ["Plain"], ["Book"], ["Normal"], ["Bold"], []):
        words = []
    return " ".join(words), bold, italic


def faces():
    """Every readable face, by (name, bold, italic): its copies in
    precedence order."""
    found = {}
    for source, directory in enumerate(DIRECTORIES):
        paths = sorted(glob.glob(os.path.join(directory, "**", "*"), recursive=True))
        for path in paths:
            if not path.lower().endswith((".ttf", ".ttc", ".otf")):
                continue
            try:
                data = open(path, "rb").read()
                count = ttf.face_count(data)
            except OSError:
                continue
            for index in range(count):
                try:
                    face = ttf.Face(data, index)
                except Exception:  # noqa: BLE001 - unreadable faces are skipped
                    continue
                family, subfamily = face.name(1), face.name(2)
                if not family or not subfamily:
                    continue
                skipped = family.startswith(SKIP_PREFIXES) or SKIP_FAMILIES.search(family)
                if skipped and family not in KEPT_FAMILIES:
                    continue
                symbol = family in SYMBOL_FAMILIES
                letters = all(face.advance(c) for c in range(0x41, 0x5B))
                if not symbol and not letters and family not in CASCADE_FAMILIES:
                    continue
                extra, bold, italic = style_of(subfamily)
                name = f"{family} {extra}" if extra and not family.endswith(extra) else family
                copies = found.setdefault((name.lower(), bold, italic), [])
                if not any(c[5] == source for c in copies):
                    copies.append((name, bold, italic, face, symbol, source))
    return found


def kerning_pairs(face, codepoints, table_only=False, ligature_glyphs=()):
    """Kerning between code points of the set and the ligature glyphs
    after them, as (left index, right index, value), sorted: mode 15's, or
    the 'kern' table's alone."""
    by_glyph = {}
    for index, c in enumerate(codepoints):
        glyph = face.cmap.get(c)
        if glyph:
            by_glyph.setdefault(glyph, []).append(index)
    for index, glyph in enumerate(ligature_glyphs):
        by_glyph.setdefault(glyph, []).append(len(codepoints) + index)
    try:
        kern = face.kern_table() if table_only else face.kerning(list(by_glyph))
    except Exception:  # noqa: BLE001 - a malformed table kerns nothing
        kern = {}
    if not kern:
        return []
    pairs = []
    for (left, right), value in kern.items():
        if value == 0:
            continue
        for i in by_glyph.get(left, ()):
            for j in by_glyph.get(right, ()):
                pairs.append((i, j, value))
    return sorted(pairs)


def ligatures(face):
    """The face's ligature substitutions over the kerning code points:
    (ligature glyphs, rules), each rule (lookup ordinal, feature bits, key
    indices, ligature index); a key index past the kerning code points names
    a ligature glyph. A rule whose glyphs no kerning code point or earlier
    ligature reaches is left out."""
    try:
        rules = face.ligature_rules()
    except Exception:  # noqa: BLE001 - a malformed GSUB ligates nothing
        return [], []
    by_glyph = {}
    for index, c in enumerate(KERN_CODEPOINTS):
        glyph = face.cmap.get(c)
        if glyph:
            by_glyph.setdefault(glyph, []).append(index)
    outputs = []
    grown = True
    while grown:
        grown = False
        for _, _, glyphs, ligature in rules:
            if ligature not in outputs and all(g in by_glyph or g in outputs for g in glyphs):
                outputs.append(ligature)
                grown = True
    outputs = outputs[: 255 - len(KERN_CODEPOINTS)]
    keys = {glyph: list(by_glyph.get(glyph, [])) for glyph in by_glyph}
    for index, glyph in enumerate(outputs):
        keys.setdefault(glyph, []).append(len(KERN_CODEPOINTS) + index)
    reached = [rule for rule in rules if rule[3] in outputs and all(g in keys for g in rule[2])]
    ordinals = {lookup: k for k, lookup in enumerate(sorted({rule[0] for rule in reached}))}
    packed = []
    for lookup, features, glyphs, ligature in reached:
        sequences = [[]]
        for glyph in glyphs:
            sequences = [sequence + [key] for sequence in sequences for key in keys[glyph]]
        for sequence in sequences:
            packed.append((ordinals[lookup], features, sequence, outputs.index(ligature)))
    return outputs, packed


WORD_SOURCE = DIRECTORIES.index("/Applications/Microsoft Word.app/Contents/Resources/DFonts")


def word_copies(found):
    """Word's own copy of each face, by key: Word for Mac ligates with it
    (its Times New Roman draws 'dlig' ligatures the system copy lacks)."""
    return {key: copy[3] for key, copies in found.items() for copy in copies if copy[5] == WORD_SOURCE}


def pairs_with_ligatures(face, shaper, table_only, ligature_glyphs):
    """The face's kerning pairs, and the shaping copy's pairs that involve
    a ligature glyph."""
    limit = len(KERN_CODEPOINTS)
    pairs = kerning_pairs(face, KERN_CODEPOINTS, table_only)
    if ligature_glyphs:
        found = kerning_pairs(shaper, KERN_CODEPOINTS, table_only, ligature_glyphs)
        pairs += [pair for pair in found if pair[0] >= limit or pair[1] >= limit]
    return sorted(pairs)


def formula(face):
    return (face.hhea_ascender - face.hhea_descender + face.hhea_line_gap) / face.units_per_em


def choose(found, measured):
    """One copy per face. Word for Mac takes the system copy before its
    own, except where Word's measured line height shows it uses another
    copy (Symbol: its bundled copy; the system one is Apple's): the first
    source whose regular face matches the measurement wins."""
    chosen = []
    for key in sorted(found):
        family = key[0]
        copies = found[key]
        target = measured.get(family)
        pick = copies[0]
        if target is not None:
            regular = found.get((family, False, False), copies)
            sources = [c[5] for c in regular if abs(formula(c[3]) - target) <= 0.004]
            for copy in copies:
                if sources and copy[5] == sources[0]:
                    pick = copy
                    break
        chosen.append(pick[:5])
    return chosen


LINE_HEIGHTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "line_heights.tsv")


STYLES = {"regular": (False, False), "bold": (True, False), "italic": (False, True), "bold italic": (True, True)}


def measured_rows():
    """Family rows by family, and rows with a style column by (family,
    bold, italic)."""
    families, faces = {}, {}
    if os.path.exists(LINE_HEIGHTS):
        for line in open(LINE_HEIGHTS, encoding="utf-8"):
            parts = line.rstrip("\n").split("\t")
            if len(parts) < 2 or line.startswith("#"):
                continue
            try:
                em = float(parts[1])
            except ValueError:
                continue
            style = parts[3].lower() if len(parts) > 3 and parts[3] else None
            if style is None:
                families[parts[0].lower()] = em
            elif style in STYLES:
                faces[(parts[0].lower(), *STYLES[style])] = em
    return families, faces


def face_target(rows, name, bold, italic):
    """A face's own measured line height (a row with its style), else its
    family's; whether it is its own."""
    families, faces = rows
    own = faces.get((name.lower(), bold, italic))
    return (own, True) if own is not None else (families.get(name.lower()), False)


def measured_gap(face_metrics, target):
    units_per_em, ascender, descender = face_metrics[:3]
    return round(target * units_per_em) - (ascender + descender)


def measured_entries():
    """Every face this machine has, as records, in table order."""
    rows = measured_rows()
    measured = rows[0]
    substituted = {
        family
        for family, em in measured.items()
        if abs(em - measured.get("cambria", 0)) < 0.0003 and not family.startswith("cambria")
    }
    substituted.add("times")
    found = faces()
    shaping = word_copies(found)
    entries = [e for e in choose(found, measured) if e[0].lower() not in substituted]
    regular = {name.lower(): face for name, bold, italic, face, _ in entries if not bold and not italic}
    records = []
    adjusted = 0
    for name, bold, italic, face, symbol in entries:
        line_gap = face.hhea_line_gap
        target, own = face_target(rows, name, bold, italic)
        base = face if own else regular.get(name.lower(), face)
        formula = (base.hhea_ascender - base.hhea_descender + base.hhea_line_gap) / base.units_per_em
        if target and abs(target - formula) > 0.004:
            line_gap = measured_gap((face.units_per_em, face.hhea_ascender, -face.hhea_descender), target)
            adjusted += 1
        codepoints = SYMBOL_CODEPOINTS if symbol else CODEPOINTS
        advances = [face.advance(c) for c in codepoints]
        shaper = shaping.get((name.lower(), bold, italic), face)
        ligature_glyphs, rules = ([], []) if symbol else ligatures(shaper)
        records.append(
            {
                "name": name,
                "flags": (1 if bold else 0)
                | (2 if italic else 0)
                | (4 if symbol else 0)
                | (8 if name in CASCADE_FAMILIES else 0)
                | serif_flags(face),
                "set": 1 if symbol else 0,
                "metrics": (
                    face.units_per_em,
                    face.hhea_ascender,
                    -face.hhea_descender,
                    max(min(line_gap, 32767), -32768),
                    max(face.x_avg_char_width, 0),
                ),
                "advances": [MISSING if a is None else min(a, UNKNOWN - 1) for a in advances],
                "ligatures": ([shaper.glyph_advance(g) for g in ligature_glyphs], rules),
                "pairs": [] if symbol else pairs_with_ligatures(face, shaper, False, ligature_glyphs),
                "table_pairs": [] if symbol else pairs_with_ligatures(face, shaper, True, ligature_glyphs),
            }
        )
    return records, adjusted


def serif_flags(face):
    """16 when the face's PANOSE serif style is a sans one (11-15), 32
    when it is a serif one (2-10): Word for Mac's cascade for a fallback
    symbol takes Arial or Times New Roman by it."""
    try:
        style = face.table("OS/2")[33]
    except (KeyError, IndexError):
        return 0
    return 16 if 11 <= style <= 15 else 32 if 2 <= style <= 10 else 0


def key(record):
    return (record["name"].lower(), record["flags"] & 3)


def write(records):
    sets = [CODEPOINTS, SYMBOL_CODEPOINTS]
    out = bytearray(b"DCFM")
    out += struct.pack("<HH", VERSION, len(sets))
    for codepoints in sets:
        out += struct.pack("<H", len(codepoints))
        out += b"".join(struct.pack("<I", c) for c in codepoints)
    out += struct.pack("<B", len(KERN_CODEPOINTS))
    out += b"".join(struct.pack("<I", c) for c in KERN_CODEPOINTS)
    out += struct.pack("<H", len(records))
    for record in records:
        encoded = record["name"].encode("utf-8")[:255]
        out += struct.pack("<B", len(encoded)) + encoded
        out += struct.pack("<BB", record["flags"], record["set"])
        out += struct.pack("<HhhhH", *record["metrics"])
        out += b"".join(struct.pack("<H", a) for a in record["advances"])
        advances, rules = record["ligatures"]
        flags = ligature_flags(len(advances), rules, record["pairs"])
        ends = ligature_ends(len(advances), rules)
        out += pack_ligatures(advances, rules, flags)
        out += pack_pairs(stored_pairs(record["pairs"], ends, flags))
        table_pairs = letter_pairs(record["table_pairs"])
        if table_pairs == letter_pairs(record["pairs"]):
            out += struct.pack("<H", SAME_PAIRS)
        else:
            out += pack_pairs(table_pairs)
    packed = zlib.compress(bytes(out), 9)
    with open(OUT, "wb") as handle:
        handle.write(packed)
    families = {record["name"] for record in records}
    kerned = sum(len(record["pairs"]) for record in records)
    print(f"{os.path.normpath(OUT)}: {len(records)} faces, {len(families)} families, {kerned} kerning pairs, {len(out)} bytes, {len(packed)} compressed")


def ligature_ends(count, rules):
    """Each ligature's last and first letter, as kerning code point indices."""
    kerned = len(KERN_CODEPOINTS)
    first, last = {}, {}
    for _, _, keys, ligature in rules:
        first.setdefault(kerned + ligature, keys[0])
        last.setdefault(kerned + ligature, keys[-1])

    def letter(key, side):
        for _ in range(count + 1):
            if key < kerned:
                return key
            key = side.get(key, kerned + 255)
        return None

    return [(letter(kerned + k, last), letter(kerned + k, first)) for k in range(count)]


def derived_pairs(pairs, ends, flags):
    """The letters' pairs with each flagged ligature kerning as its letters."""
    kerned = len(KERN_CODEPOINTS)
    out = {}
    for left, right, value in pairs:
        if left >= kerned or right >= kerned:
            continue
        lefts = [left] + [kerned + k for k, end in enumerate(ends) if flags[k] & 1 and end[0] == left]
        rights = [right] + [kerned + k for k, end in enumerate(ends) if flags[k] & 2 and end[1] == right]
        for a in lefts:
            for b in rights:
                out[(a, b)] = value
    return out


def ligature_flags(count, rules, pairs):
    """Per ligature and side, whether kerning as its letters gets more of
    its pairs with the letters right than no kerning does."""
    kerned = len(KERN_CODEPOINTS)
    ends = ligature_ends(count, rules)
    plain = {(a, b): v for a, b, v in pairs if a < kerned and b < kerned}
    actual = {(a, b): v for a, b, v in pairs}
    flags = []
    for k, (last, first) in enumerate(ends):
        ligature = kerned + k
        bits = 0
        for bit, end in ((1, last), (2, first)):
            if end is None:
                continue
            like = none = 0
            for other in range(kerned):
                pair, letters = ((ligature, other), (end, other)) if bit == 1 else ((other, ligature), (other, end))
                like += actual.get(pair, 0) == plain.get(letters, 0)
                none += actual.get(pair, 0) == 0
            bits |= bit if like > none else 0
        flags.append(bits)
    return flags


def stored_pairs(pairs, ends, flags):
    """The pairs a reader cannot derive."""
    kerned = len(KERN_CODEPOINTS)
    derived = derived_pairs(pairs, ends, flags)
    actual = {(a, b): v for a, b, v in pairs}
    stored = [p for p in pairs if p[0] < kerned and p[1] < kerned]
    for key in sorted(set(actual) | set(derived)):
        if (key[0] >= kerned or key[1] >= kerned) and actual.get(key, 0) != derived.get(key, 0):
            stored.append((*key, actual.get(key, 0)))
    return sorted(stored)


def full_pairs(stored, ends, flags):
    """The pairs `stored_pairs` left out, derived again."""
    pairs = derived_pairs(stored, ends, flags)
    pairs.update({(a, b): v for a, b, v in stored})
    return sorted((a, b, v) for (a, b), v in pairs.items() if v)


def letter_pairs(pairs):
    kerned = len(KERN_CODEPOINTS)
    return sorted(p for p in pairs if p[0] < kerned and p[1] < kerned)


def pack_ligatures(advances, rules, flags):
    out = struct.pack("<B", len(advances)) + b"".join(struct.pack("<HB", a, f) for a, f in zip(advances, flags))
    out += struct.pack("<H", len(rules))
    for lookup, features, keys, ligature in rules:
        out += struct.pack("<BBB", lookup, features, len(keys)) + bytes(keys) + struct.pack("<B", ligature)
    return out


def read_ligatures(data, at):
    count = data[at]
    packed = [struct.unpack_from("<HB", data, at + 1 + 3 * k) for k in range(count)]
    advances, flags = [a for a, _ in packed], [f for _, f in packed]
    at += 1 + 3 * count
    (count,) = struct.unpack_from("<H", data, at)
    at += 2
    rules = []
    for _ in range(count):
        lookup, features, length = data[at], data[at + 1], data[at + 2]
        keys = list(data[at + 3 : at + 3 + length])
        rules.append((lookup, features, keys, data[at + 3 + length]))
        at += 4 + length
    return (advances, rules), flags, at


def pack_pairs(pairs):
    return struct.pack("<H", len(pairs)) + b"".join(struct.pack("<BBh", *pair) for pair in pairs)


def read_pairs(data, at):
    (count,) = struct.unpack_from("<H", data, at)
    return [struct.unpack_from("<BBh", data, at + 2 + 4 * k) for k in range(count)], at + 2 + 4 * count


def read():
    """The committed table's records, each advance keyed by code point."""
    data = zlib.decompress(open(OUT, "rb").read())
    at = 4
    version, set_count = struct.unpack_from("<HH", data, at)
    at += 4
    sets = []
    for _ in range(set_count):
        (count,) = struct.unpack_from("<H", data, at)
        sets.append(struct.unpack_from(f"<{count}I", data, at + 2))
        at += 2 + 4 * count
    at += 1 + 4 * data[at]
    (count,) = struct.unpack_from("<H", data, at)
    at += 2
    records = []
    for _ in range(count):
        length = data[at]
        name = data[at + 1 : at + 1 + length].decode("utf-8")
        at += 1 + length
        flags, codepoint_set = data[at], data[at + 1]
        metrics = struct.unpack_from("<HhhhH", data, at + 2)
        at += 12
        codepoints = sets[codepoint_set]
        advances = dict(zip(codepoints, struct.unpack_from(f"<{len(codepoints)}H", data, at)))
        at += 2 * len(codepoints)
        ligature_record, ligature_flags_read = ([], []), []
        if version >= 6:
            ligature_record, ligature_flags_read, at = read_ligatures(data, at)
        ends = ligature_ends(len(ligature_flags_read), ligature_record[1])
        pairs, at = read_pairs(data, at)
        pairs = full_pairs(pairs, ends, ligature_flags_read)
        table_pairs = pairs
        if version >= 5:
            if struct.unpack_from("<H", data, at)[0] == SAME_PAIRS:
                at += 2
            else:
                table_pairs, at = read_pairs(data, at)
        records.append(
            {"name": name, "flags": flags, "metrics": metrics, "advances": advances, "ligatures": ligature_record, "pairs": pairs, "table_pairs": table_pairs}
        )
    return records


def patch(families=()):
    """Extends the committed table to this script's code points, kerning,
    cascade faces and `families`, face by face. A face this machine has
    whose committed metrics and advances it reproduces gains its new
    advances and takes its kerning from this script; any other keeps its own
    and records the new advances as UNKNOWN. A face with a measured line
    height of its own (a row naming its style) takes it; no other committed
    number changes."""
    rows = measured_rows()
    wanted = {family.lower() for family in families}
    local = {key(record): record for record in measured_entries()[0]}
    out = []
    extended = 0
    for record in read():
        symbol = record["flags"] & 4
        codepoints = SYMBOL_CODEPOINTS if symbol else CODEPOINTS
        mine = local.get(key(record))
        new = dict(zip(codepoints, mine["advances"])) if mine else {}
        reproduced = (
            mine is not None
            and mine["metrics"] == record["metrics"]
            and all(new.get(c) == a for c, a in record["advances"].items())
        )
        if not reproduced:
            new = {}
        extended += reproduced
        advances = [record["advances"].get(c, new.get(c, UNKNOWN)) for c in codepoints]
        flags = record["flags"] | (mine["flags"] & 48 if reproduced else 0)
        metrics = record["metrics"]
        target, own = face_target(rows, record["name"], bool(flags & 1), bool(flags & 2))
        units_per_em, ascender, descender, gap = metrics[:4]
        if own and abs(target - (ascender + descender + gap) / units_per_em) > 0.004:
            metrics = (*metrics[:3], measured_gap(metrics, target), metrics[4])
        source = mine if reproduced else record
        out.append(
            {
                **record,
                "flags": flags,
                "set": 1 if symbol else 0,
                "advances": advances,
                "metrics": metrics,
                "ligatures": source["ligatures"],
                "pairs": source["pairs"],
                "table_pairs": source["table_pairs"],
            }
        )
    known = {key(record) for record in out}
    added = [
        record
        for k, record in local.items()
        if k not in known and (record["flags"] & 8 or k[0] in wanted)
    ]
    write(out + added)
    print(f"{extended} of {len(out)} faces measured here, {len(added)} faces added")


def main():
    args = sys.argv[1:]
    if "--patch" in args:
        args.remove("--patch")
        families = []
        while "--family" in args:
            at = args.index("--family")
            families.append(args[at + 1])
            del args[at : at + 2]
        DIRECTORIES.extend(args)
        patch(families)
        return
    DIRECTORIES.extend(args)
    records, adjusted = measured_entries()
    write(records)
    print(f"{adjusted} line heights from measurement")


if __name__ == "__main__":
    main()
