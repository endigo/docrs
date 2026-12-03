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

Format (little-endian, zlib-compressed): b"DCFM", u16 version (5), u16
code point set count, per set a u16 count and the code points (u32 each),
the kerning code points (u8 count, u32 each),
u16 face count, then per face a u8 name length and UTF-8 family name, u8
flags (1 bold, 2 italic, 4 symbol, 8 only in the fallback symbols'
cascade, 16 sans, 32 serif: PANOSE's serif style), u8 code point set,
u16 units per em, i16 ascender, i16 descender (positive), i16 line gap,
u16 average width, one u16 advance per
code point of its set (0xFFFF when missing, 0xFFFE when unknown), then a
u16 kerning pair count and per pair the u8 indices of the left and right
code points among the kerning code points and the i16 adjustment, sorted
(mode 15's pairs), then the 'kern' table's pairs the same way, or a count
of 0xFFFF alone when they are mode 15's.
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

# Symbols a run's font may lack that Word draws from the next face of its
# cascade (layout/fonts.rs, FALLBACK_SYMBOLS); every text face records them.
FALLBACK_SYMBOLS = "\u2713\u2714\u2715\u2716\u2717\u2718\u2190\u2191\u2192\u2193\u2194\u21d2\u25a0\u25a1\u25aa\u25ab\u25b2\u25b3\u25b6\u25ba\u25bc\u25bd\u25c0\u25c6\u25c7\u25cb\u25cf\u25e6\u2605\u2606\u2610\u2611\u2612"
CODEPOINTS = sorted(set(CODEPOINTS) | {ord(c) for c in FALLBACK_SYMBOLS})

SYMBOL_CODEPOINTS = list(range(0xF020, 0xF100))

# Kerning is kept between these (printable ASCII and the typographic
# quotes and dashes): nearly all of running text, at a tenth of the size.
KERN_CODEPOINTS = list(range(0x20, 0x7F)) + [0xA0, 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026]
SYMBOL_FAMILIES = ("Symbol", "Wingdings", "Wingdings 2", "Wingdings 3", "Webdings")

# Converted ballot boxes are set in it, so it is kept despite SKIP_FAMILIES.
BALLOT_BOX_FAMILIES = ("MS Gothic",)

# Word for Mac draws a fallback symbol from these when the run's font and
# the faces before them lack it; they are kept despite the skips, and only
# that cascade measures them.
CASCADE_FAMILIES = ("Apple Color Emoji", "Cambria Math", "Segoe UI Symbol")
KEPT_FAMILIES = BALLOT_BOX_FAMILIES + CASCADE_FAMILIES

VERSION = 5
SAME_PAIRS = 0xFFFF
MISSING = 0xFFFF
# An advance a face's font was not at hand to measure.
UNKNOWN = 0xFFFE

# System fonts that are user-interface, emoji or non-Latin script fonts;
# their Latin glyphs are not what a document using them is about.
SKIP_PREFIXES = (".", "Apple Color Emoji", "LastResort", "Noto Sans", "Noto Serif", "STIX", "Zapf Dingbats", "Bodoni Ornaments", "Segoe UI Emoji", "Marlett", "MT Extra", "Bookshelf Symbol", "MS Reference Specialty", "Monotype Sorts")


# CJK, Indic, Thai and other script fonts: documents name them for that
# script, not for Latin text.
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


def kerning_pairs(face, codepoints, table_only=False):
    """Kerning between code points of the set, as (left index, right
    index, value), sorted: mode 15's, or the 'kern' table's alone."""
    glyphs = [face.cmap[c] for c in codepoints if face.cmap.get(c)]
    try:
        kern = face.kern_table() if table_only else face.kerning(glyphs)
    except Exception:  # noqa: BLE001 - a malformed table kerns nothing
        kern = {}
    if not kern:
        return []
    by_glyph = {}
    for index, c in enumerate(codepoints):
        glyph = face.cmap.get(c)
        if glyph:
            by_glyph.setdefault(glyph, []).append(index)
    pairs = []
    for (left, right), value in kern.items():
        if value == 0:
            continue
        for i in by_glyph.get(left, ()):
            for j in by_glyph.get(right, ()):
                pairs.append((i, j, value))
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
    entries = [e for e in choose(faces(), measured) if e[0].lower() not in substituted]
    # The family's regular face decides whether its line height deviates.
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
                "pairs": [] if symbol else kerning_pairs(face, KERN_CODEPOINTS),
                "table_pairs": [] if symbol else kerning_pairs(face, KERN_CODEPOINTS, True),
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
        out += pack_pairs(record["pairs"])
        if record["table_pairs"] == record["pairs"]:
            out += struct.pack("<H", SAME_PAIRS)
        else:
            out += pack_pairs(record["table_pairs"])
    packed = zlib.compress(bytes(out), 9)
    with open(OUT, "wb") as handle:
        handle.write(packed)
    families = {record["name"] for record in records}
    kerned = sum(len(record["pairs"]) for record in records)
    print(f"{os.path.normpath(OUT)}: {len(records)} faces, {len(families)} families, {kerned} kerning pairs, {len(out)} bytes, {len(packed)} compressed")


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
        pairs, at = read_pairs(data, at)
        table_pairs = pairs
        if version >= 5:
            if struct.unpack_from("<H", data, at)[0] == SAME_PAIRS:
                at += 2
            else:
                table_pairs, at = read_pairs(data, at)
        records.append(
            {"name": name, "flags": flags, "metrics": metrics, "advances": advances, "pairs": pairs, "table_pairs": table_pairs}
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
    # Extra directories (e.g. Liberation, a common leftover of another office suite)
    # are searched after Word's own.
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
