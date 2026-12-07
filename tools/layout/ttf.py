"""Minimal TrueType/OpenType metric reader (standard library only).

Reads what text layout needs from a .ttf/.otf (or one face of a .ttc):
units per em, the hhea, OS/2 and head vertical metrics, the Unicode cmap
(formats 4 and 12) and the horizontal advances (hmtx).
"""

import struct


def face_count(data):
    """Faces in a font file (a .ttc holds several)."""
    if data[:4] == b"ttcf":
        return struct.unpack(">I", data[8:12])[0]
    return 1


class Face:
    def __init__(self, data, index=0):
        self.data = data
        offset = 0
        if data[:4] == b"ttcf":
            offset = struct.unpack(">I", data[12 + 4 * index : 16 + 4 * index])[0]
        num_tables = struct.unpack(">H", data[offset + 4 : offset + 6])[0]
        self.tables = {}
        for i in range(num_tables):
            rec = offset + 12 + 16 * i
            tag = data[rec : rec + 4].decode("latin-1")
            _, start, length = struct.unpack(">III", data[rec + 4 : rec + 16])
            self.tables[tag] = (start, length)
        head = self.table("head")
        self.units_per_em = struct.unpack(">H", head[18:20])[0]
        self.mac_style = struct.unpack(">H", head[44:46])[0]
        hhea = self.table("hhea")
        self.hhea_ascender, self.hhea_descender, self.hhea_line_gap = struct.unpack(">hhh", hhea[4:10])
        self.num_hmetrics = struct.unpack(">H", hhea[34:36])[0]
        os2 = self.table("OS/2")
        self.typo_ascender, self.typo_descender, self.typo_line_gap = struct.unpack(">hhh", os2[68:74])
        self.win_ascent, self.win_descent = struct.unpack(">HH", os2[74:78])
        self.fs_selection = struct.unpack(">H", os2[62:64])[0]
        self.x_avg_char_width = struct.unpack(">h", os2[2:4])[0]
        hmtx = self.table("hmtx")
        self.advances = [struct.unpack(">H", hmtx[4 * i : 4 * i + 2])[0] for i in range(self.num_hmetrics)]
        self.cmap = self._read_cmap()
        self.names = self._read_names()

    def name(self, name_id):
        return self.names.get(name_id)

    def _read_names(self):
        """Windows-platform English names by id (1 family, 2 subfamily)."""
        if "name" not in self.tables:
            return {}
        table = self.table("name")
        count, strings = struct.unpack(">HH", table[2:6])
        out = {}
        for i in range(count):
            platform, encoding, language, name_id, length, offset = struct.unpack(
                ">HHHHHH", table[6 + 12 * i : 18 + 12 * i]
            )
            raw = table[strings + offset : strings + offset + length]
            if platform == 3 and language in (0x409, 0) and name_id not in out:
                out[name_id] = raw.decode("utf-16-be", "replace")
            elif platform == 1 and language == 0 and name_id not in out:
                out.setdefault(-name_id, raw.decode("mac-roman", "replace"))
        for key in [k for k in out if k < 0]:
            out.setdefault(-key, out.pop(key))
        return out

    def table(self, tag):
        start, length = self.tables[tag]
        return self.data[start : start + length]

    def _read_cmap(self):
        cmap = self.table("cmap")
        count = struct.unpack(">H", cmap[2:4])[0]
        best = None
        for i in range(count):
            platform, encoding, offset = struct.unpack(">HHI", cmap[4 + 8 * i : 12 + 8 * i])
            fmt = struct.unpack(">H", cmap[offset : offset + 2])[0]
            rank = {(3, 10): 3, (0, 4): 3, (3, 1): 2, (0, 3): 2, (3, 0): 1}.get((platform, encoding), 0)
            if fmt in (4, 12) and (best is None or rank > best[0]):
                best = (rank, offset, fmt)
        if best is None:
            return {}
        _, offset, fmt = best
        out = {}
        if fmt == 4:
            seg_x2 = struct.unpack(">H", cmap[offset + 6 : offset + 8])[0]
            segs = seg_x2 // 2
            ends = offset + 14
            starts = ends + seg_x2 + 2
            deltas = starts + seg_x2
            ranges = deltas + seg_x2
            for s in range(segs):
                end = struct.unpack(">H", cmap[ends + 2 * s : ends + 2 * s + 2])[0]
                start = struct.unpack(">H", cmap[starts + 2 * s : starts + 2 * s + 2])[0]
                delta = struct.unpack(">h", cmap[deltas + 2 * s : deltas + 2 * s + 2])[0]
                range_offset = struct.unpack(">H", cmap[ranges + 2 * s : ranges + 2 * s + 2])[0]
                for c in range(start, end + 1):
                    if c == 0xFFFF:
                        continue
                    if range_offset == 0:
                        glyph = (c + delta) & 0xFFFF
                    else:
                        at = ranges + 2 * s + range_offset + 2 * (c - start)
                        glyph = struct.unpack(">H", cmap[at : at + 2])[0]
                        if glyph:
                            glyph = (glyph + delta) & 0xFFFF
                    if glyph:
                        out[c] = glyph
        else:
            groups = struct.unpack(">I", cmap[offset + 12 : offset + 16])[0]
            for g in range(groups):
                at = offset + 16 + 12 * g
                start, end, glyph = struct.unpack(">III", cmap[at : at + 12])
                for c in range(start, end + 1):
                    out[c] = glyph + c - start
        return out

    def kerning(self, glyphs):
        """Pair kerning between `glyphs`: {(left glyph, right glyph): value in
        font units} in compatibility mode 15: from the GPOS table's 'kern'
        feature when it has one, else from the classic 'kern' table (Word for
        Mac takes GPOS alone where it has the feature; as layout/fonts.rs)."""
        if "GPOS" in self.tables:
            pairs = gpos_kerning(self.table("GPOS"), sorted(set(glyphs)))
            if pairs is not None:
                return pairs
        return self.kern_table()

    def kern_table(self):
        """Pair kerning from the classic 'kern' table: {(left glyph, right
        glyph): value in font units}. Horizontal format 0 subtables of the
        Microsoft (version 0) and Apple (version 1) layouts."""
        if "kern" not in self.tables:
            return {}
        table = self.table("kern")
        out = {}
        version = struct.unpack(">H", table[0:2])[0]
        if version == 0:
            count = struct.unpack(">H", table[2:4])[0]
            at = 4
            for _ in range(count):
                _, length, coverage = struct.unpack(">HHH", table[at : at + 6])
                fmt = coverage >> 8
                horizontal = coverage & 1 and not coverage & 6
                if fmt == 0 and horizontal:
                    self._kern_pairs(table, at + 6, out)
                at += length
        elif struct.unpack(">I", table[0:4])[0] == 0x00010000:
            count = struct.unpack(">I", table[4:8])[0]
            at = 8
            for _ in range(count):
                length, coverage = struct.unpack(">IH", table[at : at + 6])
                fmt = coverage & 0xFF
                if fmt == 0 and not coverage & 0xE000:
                    self._kern_pairs(table, at + 8, out)
                at += length
        return out

    @staticmethod
    def _kern_pairs(table, at, out):
        pairs = struct.unpack(">H", table[at : at + 2])[0]
        at += 8
        for i in range(pairs):
            left, right, value = struct.unpack(">HHh", table[at + 6 * i : at + 6 * i + 6])
            out.setdefault((left, right), value)

    def glyph_advance(self, glyph):
        return self.advances[min(glyph, self.num_hmetrics - 1)]

    def ligature_rules(self):
        """The GSUB ligature substitutions (lookup type 4, or type 7
        extensions of it) of the 'liga', 'calt', 'hlig' and 'dlig' features
        for the default language system of the Latin script, else of the
        default script: (lookup index, feature bits, glyphs, ligature glyph)
        in lookup order (as layout/gsub.rs)."""
        if "GSUB" not in self.tables:
            return []
        return gsub_ligatures(self.table("GSUB"))

    def advance(self, codepoint):
        glyph = self.cmap.get(codepoint)
        if glyph is None:
            return None
        return self.advances[min(glyph, self.num_hmetrics - 1)]


def load(path, index=0):
    with open(path, "rb") as handle:
        return Face(handle.read(), index)


def _u16(data, at):
    return struct.unpack(">H", data[at : at + 2])[0]


def _search(count, entry, glyph):
    """Binary search of `count` sorted ranges, entry(k) -> (first, last, value)."""
    low, high = 0, count
    while low < high:
        middle = (low + high) // 2
        first, last, value = entry(middle)
        if glyph < first:
            high = middle
        elif glyph > last:
            low = middle + 1
        else:
            return first, value
    return None


def _coverage(data, at, glyph):
    fmt, count = _u16(data, at), _u16(data, at + 2)
    if fmt == 1:
        found = _search(count, lambda k: (_u16(data, at + 4 + 2 * k),) * 2 + (k,), glyph)
        return None if found is None else found[1]
    if fmt == 2:
        r = lambda k: (_u16(data, at + 4 + 6 * k), _u16(data, at + 6 + 6 * k), _u16(data, at + 8 + 6 * k))
        found = _search(count, r, glyph)
        return None if found is None else found[1] + glyph - found[0]
    return None


def _class(data, at, glyph):
    fmt = _u16(data, at)
    if fmt == 1:
        start, count = _u16(data, at + 2), _u16(data, at + 4)
        return _u16(data, at + 6 + 2 * (glyph - start)) if start <= glyph < start + count else 0
    if fmt == 2:
        r = lambda k: (_u16(data, at + 4 + 6 * k), _u16(data, at + 6 + 6 * k), _u16(data, at + 8 + 6 * k))
        found = _search(_u16(data, at + 2), r, glyph)
        return 0 if found is None else found[1]
    return 0


def gpos_kerning(data, glyphs):
    """The GPOS 'kern' feature's pair adjustments (lookup type 2, or type 9
    extensions of it) for the default language system of the Latin script,
    else of the default script, between `glyphs`: the first glyph's x
    advance, lookups adding up, the first subtable of a lookup that has the
    pair winning; non-zero ones only. None when there is no 'kern' feature
    (as layout/gpos.rs)."""
    scripts, features, lookups = _u16(data, 4), _u16(data, 6), _u16(data, 8)
    records = {data[scripts + 2 + 6 * k : scripts + 6 + 6 * k]: scripts + _u16(data, scripts + 6 + 6 * k) for k in range(_u16(data, scripts))}
    language = next((records[tag] + _u16(data, records[tag]) for tag in (b"latn", b"DFLT") if tag in records and _u16(data, records[tag])), None)
    if language is None:
        return None
    offsets = None
    for k in range(_u16(data, language + 4)):
        record = features + 2 + 6 * _u16(data, language + 6 + 2 * k)
        if data[record : record + 4] == b"kern":
            offsets = offsets or set()
            feature = features + _u16(data, record + 4)
            for j in range(_u16(data, feature + 2)):
                index = _u16(data, feature + 4 + 2 * j)
                if index < _u16(data, lookups):
                    offsets.add(lookups + _u16(data, lookups + 2 + 2 * index))
    if offsets is None:
        return None
    sums = {}
    for lookup in sorted(offsets):
        kind = _u16(data, lookup)
        found = {}
        for j in range(_u16(data, lookup + 4)):
            at = lookup + _u16(data, lookup + 6 + 2 * j)
            if kind == 9 and _u16(data, at + 2) == 2:
                at += struct.unpack(">I", data[at + 4 : at + 8])[0]
            elif kind != 2:
                continue
            _pair_subtable(data, at, glyphs, found)
        for pair, value in found.items():
            sums[pair] = sums.get(pair, 0) + value
    return {pair: max(-32768, min(32767, v)) for pair, v in sums.items() if v}


def _pair_subtable(data, at, glyphs, found):
    fmt, coverage, first, second = (_u16(data, at + 2 * k) for k in range(4))
    advance = 2 * bin(first & 3).count("1") if first & 4 else None
    size = 2 * (bin(first & 0xFF).count("1") + bin(second & 0xFF).count("1"))
    for left in glyphs:
        covered = _coverage(data, at + coverage, left)
        if covered is None:
            continue
        for right in glyphs:
            if (left, right) in found:
                continue
            if fmt == 1:
                if covered >= _u16(data, at + 8):
                    break
                pair_set = at + _u16(data, at + 10 + 2 * covered)
                hit = _search(_u16(data, pair_set), lambda k: (_u16(data, pair_set + 2 + k * (2 + size)),) * 2 + (k,), right)
                if hit is None:
                    continue
                values = pair_set + 2 + hit[1] * (2 + size) + 2
            elif fmt == 2:
                c1, c2 = _class(data, at + _u16(data, at + 8), left), _class(data, at + _u16(data, at + 10), right)
                count1, count2 = _u16(data, at + 12), _u16(data, at + 14)
                if c1 >= count1 or c2 >= count2:
                    continue
                values = at + 16 + (c1 * count2 + c2) * size
            else:
                return
            value = struct.unpack(">h", data[values + advance : values + advance + 2])[0] if advance is not None else 0
            found[(left, right)] = value


LIGATURE_FEATURES = {b"liga": 1, b"calt": 2, b"hlig": 4, b"dlig": 8}


def _language_system(data):
    scripts = _u16(data, 4)
    records = {data[scripts + 2 + 6 * k : scripts + 6 + 6 * k]: scripts + _u16(data, scripts + 6 + 6 * k) for k in range(_u16(data, scripts))}
    return next((records[tag] + _u16(data, records[tag]) for tag in (b"latn", b"DFLT") if tag in records and _u16(data, records[tag])), None)


def _covered(data, at):
    fmt, count = _u16(data, at), _u16(data, at + 2)
    if fmt == 1:
        return [(k, _u16(data, at + 4 + 2 * k)) for k in range(count)]
    if fmt == 2:
        out = []
        for k in range(count):
            start, end, index = (_u16(data, at + 4 + 6 * k + 2 * j) for j in range(3))
            out.extend((index + glyph - start, glyph) for glyph in range(start, end + 1))
        return out
    return []


def gsub_ligatures(data):
    language = _language_system(data)
    if language is None:
        return []
    features, lookups = _u16(data, 6), _u16(data, 8)
    wanted = {}
    for k in range(_u16(data, language + 4)):
        record = features + 2 + 6 * _u16(data, language + 6 + 2 * k)
        bit = LIGATURE_FEATURES.get(bytes(data[record : record + 4]))
        if bit is None:
            continue
        feature = features + _u16(data, record + 4)
        for j in range(_u16(data, feature + 2)):
            index = _u16(data, feature + 4 + 2 * j)
            if index < _u16(data, lookups):
                wanted[index] = wanted.get(index, 0) | bit
    rules = []
    for index in sorted(wanted):
        lookup = lookups + _u16(data, lookups + 2 + 2 * index)
        kind = _u16(data, lookup)
        for k in range(_u16(data, lookup + 4)):
            at = lookup + _u16(data, lookup + 6 + 2 * k)
            if kind == 7 and _u16(data, at + 2) == 4:
                at += struct.unpack(">I", data[at + 4 : at + 8])[0]
            elif kind != 4:
                continue
            if _u16(data, at) != 1:
                continue
            sets = _u16(data, at + 4)
            for covered, first in _covered(data, at + _u16(data, at + 2)):
                if covered >= sets:
                    continue
                ligature_set = at + _u16(data, at + 6 + 2 * covered)
                for j in range(_u16(data, ligature_set)):
                    ligature = ligature_set + _u16(data, ligature_set + 2 + 2 * j)
                    glyph, count = _u16(data, ligature), _u16(data, ligature + 2)
                    if count >= 2:
                        rest = [_u16(data, ligature + 2 + 2 * m) for m in range(1, count)]
                        rules.append((index, wanted[index], [first] + rest, glyph))
    return rules
