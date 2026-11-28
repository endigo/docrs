"""Word for Mac's superscript and subscript shifts against docrs (tools/pdf/README.md).

python3 -I tools/pdf/scriptshifts.py
python3 -I tools/pdf/scriptshifts.py CORPUS NAME=DIR [NAME=DIR...]
"""

import collections
import glob
import math
import os
import re
import sys
import zlib

# Font: (hhea ascender, descender and line gap, OS/2 script size, superscript and
# subscript offsets, in 2048 units), {size: (Word's rise, Word's drop)}. Word for Mac
# 16.115.2's baselines, on its PDFs' 0.24 pt grid, from #52 round 2, #53's script-size
# PDF and the corpus.
WORD = {
    "Arial": ((1854, 434, 67, 1331, 977, 283), {5: (1.92, 0.48), 8: (3.12, 0.48), 10: (3.6, 0.48), 10.5: (4.08, 0.48), 11: (4.56, 0.96), 12: (4.08, 0.96), 15: (5.52, 0.96), 24: (8.4, 1.44), 25: (9.12, 1.92), 72: (24.96, 5.52)}),
    "Times New Roman": ((1825, 443, 87, 1331, 928, 293), {8: (3.12, 0.48), 10: (3.6, 0.48), 11: (4.56, 0.96), 12: (4.08, 0.96), 24: (8.4, 1.92), 72: (24.96, 5.52)}),
    "Georgia": ((1878, 449, 0, 1331, 542, 155), {8: (1.92, 0.48), 10: (2.4, 0.48), 10.5: (3.12, 0.96), 11: (3.12, 0.96), 12: (3.12, 0.96), 24: (6.48, 1.92), 72: (18.96, 5.52)}),
    "Courier New": ((1705, 615, 0, 1331, 865, 285), {8: (2.4, 0.96), 10: (3.12, 0.96), 11: (3.12, 1.44), 12: (3.6, 0.96), 24: (6.96, 1.92), 72: (21.12, 7.44)}),
    "Calibri": ((1950, 550, 0, 1331, 976, 286), {10: (3.6, 0.96), 11: (4.08, 0.96)}),
    "Cambria": ((1946, 455, 0, 1331, 503, 156), {10: (2.4, None), 12: (3.12, 0.96)}),
    "Garamond": ((1765, 539, 0, 1331, 469, 189), {10: (2.4, None), 11.5: (2.4, 0.96)}),
    "Helvetica": ((1577, 471, 0, 1331, 976, 286), {10: (2.4, 0.96)}),
    "Inter": ((1984, 494, 0, 1229, 717, 154), {11: (4.08, 0.96), 24: (8.4, 1.92)}),
}


def half(points):
    return math.floor(points * 2 + 0.5) / 2


def shift(metrics, size, superscript):
    """`script()` in crates/docrs/src/layout/model/build.rs."""
    ascender, descender, gap, script, up, down = (units / 2048 for units in metrics)
    small = half(script * size)
    if superscript:
        room = half((ascender + gap) * size) - half(ascender * small)
    else:
        room = half(descender * size) - half(descender * small)
    return min(half((up if superscript else down) * size), room)


def fit():
    total, misses = 0, []
    for font, (metrics, sizes) in WORD.items():
        for size, measured in sizes.items():
            for superscript, word in zip((True, False), measured):
                if word is None:
                    continue
                total += 1
                ours = shift(metrics, size, superscript)
                if abs(ours - word) > 0.17:
                    kind = "superscript" if superscript else "subscript"
                    misses.append(f"  {font} {size} pt {kind}: rule {ours}, Word {word}")
    print(f"{total - len(misses)} of {total} rises and drops on Word's grid; off:")
    print("\n".join(misses))


# A reader for the PDFs Word and docrs write; not a general one.

def objects(data):
    out = {}
    for m in re.finditer(rb'(?<![0-9])(\d+) 0 obj\b(.*?)endobj', data, re.S):
        body = m.group(2)
        s = re.search(rb'stream\r?\n', body)
        stream = None
        if s:
            head, stream = body[:s.start()], body[s.end():body.rfind(b'endstream')]
            if b'FlateDecode' in head:
                stream = zlib.decompressobj().decompress(stream)
            body = head
        out[int(m.group(1))] = (body, stream)
    for body, stream in list(out.values()):
        if b'/ObjStm' in body:
            n = int(re.search(rb'/N (\d+)', body).group(1)); first = int(re.search(rb'/First (\d+)', body).group(1))
            nums = stream[:first].split()
            for i in range(n):
                at = first + int(nums[2*i+1]); end = first + int(nums[2*i+3]) if i+1 < n else len(stream)
                out[int(nums[2*i])] = (stream[at:end], None)
    return out

def resolve(objs, body, key):
    """The value of /key in dictionary text: a following reference is followed."""
    m = re.search(rb'/' + key + rb'(?![A-Za-z0-9])\s*', body)
    if not m: return None
    rest = body[m.end():]
    r = re.match(rb'(\d+) 0 R', rest)
    if r: return objs[int(r.group(1))][0]
    if rest.startswith(b'<<') or rest.startswith(b'['):
        depth = 0
        for t in re.finditer(rb'<<|>>|\[|\]', rest):
            depth += 1 if t.group() in (b'<<', b'[') else -1
            if depth == 0: return rest[:t.end()]
    return re.match(rb'/?[^\s/<>\[\]()]*', rest).group()

def cmap(stream):
    out = {}
    uni = lambda h: bytes.fromhex(h.decode()).decode('utf-16-be', 'replace')
    for block in re.findall(rb'beginbfchar(.*?)endbfchar', stream, re.S):
        for a, b in re.findall(rb'<(\w+)>\s*<(\w+)>', block): out[int(a, 16)] = uni(b)
    for block in re.findall(rb'beginbfrange(.*?)endbfrange', stream, re.S):
        for a, b, c in re.findall(rb'<(\w+)>\s*<(\w+)>\s*(<\w+>|\[[^\]]*\])', block):
            a, b = int(a, 16), int(b, 16)
            if c.startswith(b'['):
                for i, h in enumerate(re.findall(rb'<(\w+)>', c)): out[a+i] = uni(h)
            else:
                base = int(c[1:-1], 16)
                for i in range(b-a+1): out[a+i] = chr(base+i)
    return out

def font(objs, body):
    name = resolve(objs, body, b'BaseFont').decode().split('+')[-1].lstrip('/')
    m = re.search(rb'/ToUnicode (\d+) 0 R', body)
    uni = cmap(objs[int(m.group(1))][1]) if m else {}
    widths, two = {}, b'/Type0' in body
    if two:
        d = resolve(objs, body, b'DescendantFonts')
        d = objs[int(re.search(rb'(\d+) 0 R', d).group(1))][0] if re.match(rb'\[\s*\d+ 0 R', d) else d
        w = resolve(objs, d, b'W') or b'[]'
        tok = re.findall(rb'\[|\]|-?[\d.]+', w)[1:-1]
        i = 0
        while i < len(tok):
            a = int(tok[i])
            if tok[i+1] == b'[':
                i += 2
                while tok[i] != b']': widths[a] = float(tok[i]); a += 1; i += 1
                i += 1
            else:
                for c in range(a, int(tok[i+1])+1): widths[c] = float(tok[i+2])
                i += 3
    else:
        first = resolve(objs, body, b'FirstChar'); w = resolve(objs, body, b'Widths')
        if w:
            for i, v in enumerate(re.findall(rb'-?[\d.]+', w)): widths[int(first)+i] = float(v)
    return name, uni, widths, two

def mul(a, b):
    return (a[0]*b[0]+a[1]*b[2], a[0]*b[1]+a[1]*b[3], a[2]*b[0]+a[3]*b[2], a[2]*b[1]+a[3]*b[3],
            a[4]*b[0]+a[5]*b[2]+b[4], a[4]*b[1]+a[5]*b[3]+b[5])

TOK = re.compile(rb'\((?:\\.|[^\\()]|\((?:\\.|[^\\()])*\))*\)|<<|>>|<[0-9A-Fa-f\s]*>|\[|\]|/[^\s/<>\[\]()]*|[^\s/<>\[\]()]+')

def string(t):
    if t.startswith(b'<'): return bytes.fromhex(t[1:-1].decode())
    esc = {b'n': b'\n', b'r': b'\r', b't': b'\t', b'b': b'\b', b'f': b'\f'}
    def sub(m):
        g = m.group(1)
        if g[:1].isdigit(): return bytes([int(g, 8) & 255])
        return esc.get(g, b'' if g in b'\r\n' else g)
    return re.sub(rb'\\([0-7]{1,3}|.)', sub, t[1:-1], flags=re.S)

def pages(path):
    data = open(path, 'rb').read(); objs = objects(data)
    kids = []
    def walk(n, inherited):
        body = objs[n][0]
        res = resolve(objs, body, b'Resources') or inherited
        if re.search(rb'/Type\s*/Pages', body):
            for k in re.findall(rb'(\d+) 0 R', resolve(objs, body, b'Kids')): walk(int(k), res)
        else: kids.append((body, res))
    root = next(b for b, _ in objs.values() if re.search(rb'/Type\s*/Catalog', b))
    walk(int(re.search(rb'/Pages (\d+) 0 R', root).group(1)), None)
    for body, res in kids:
        fonts = {}
        fd = resolve(objs, res, b'Font') or b''
        for name, ref in re.findall(rb'/([^\s/<>]+)\s+(\d+) 0 R', fd): fonts[name] = font(objs, objs[int(ref)][0])
        c = re.search(rb'/Contents\s*(\[[^\]]*\]|\d+ 0 R)', body)
        content = b'\n'.join(objs[int(k)][1] for k in re.findall(rb'(\d+) 0 R', c.group(1))) if c else b''
        yield runs(content, fonts)

def runs(content, fonts):
    out, stack, args = [], [], []
    ctm = (1,0,0,1,0,0); tm = lm = ctm; f = None; size = tc = tw = lead = 0; th = 1; ts = 0
    for t in TOK.findall(content):
        if t[:1] in b'(<[]/' or re.match(rb'[-+.\d]', t): args.append(t); continue
        n = lambda: [float(a) for a in args[-6:] if re.match(rb'[-+.\d]+$', a)]
        if t == b'q': stack.append((ctm, f, size, tc, tw, th, ts))
        elif t == b'Q': ctm, f, size, tc, tw, th, ts = stack.pop()
        elif t == b'cm': ctm = mul(tuple(n()), ctm)
        elif t == b'BT': tm = lm = (1,0,0,1,0,0)
        elif t == b'Tf': f = fonts.get(args[-2][1:]); size = float(args[-1])
        elif t == b'Tc': tc = float(args[-1])
        elif t == b'Tw': tw = float(args[-1])
        elif t == b'Tz': th = float(args[-1])/100
        elif t == b'Ts': ts = float(args[-1])
        elif t == b'TL': lead = float(args[-1])
        elif t == b'Tm': tm = lm = tuple(n()[-6:])
        elif t in (b'Td', b'TD'):
            x, y = n()[-2:]
            if t == b'TD': lead = -y
            lm = tm = mul((1,0,0,1,x,y), lm)
        elif t == b'T*': lm = tm = mul((1,0,0,1,0,-lead), lm)
        elif t in (b'Tj', b'TJ', b"'", b'"') and f:
            if t in (b"'", b'"'): lm = tm = mul((1,0,0,1,0,-lead), lm)
            name, uni, widths, two = f
            start = mul(mul((1,0,0,1,0,ts), tm), ctm); text = ''
            for a in args:
                if a[:1] in b'(<' and a != b'<<':
                    s = string(a); step = 2 if two else 1
                    for i in range(0, len(s), step):
                        code = int.from_bytes(s[i:i+step], 'big'); text += uni.get(code, '?')
                        adv = (widths.get(code, 1000 if two else 500)/1000*size + tc + (tw if code == 32 and not two else 0))*th
                        tm = mul((1,0,0,1,adv,0), tm)
                elif re.match(rb'[-+.\d]+$', a) and t == b'TJ':
                    tm = mul((1,0,0,1,-float(a)/1000*size*th,0), tm)
            end = mul(tm, ctm)
            out.append((start[4], start[5], size*abs(start[3]), name, text, end[4]-start[4]))
        args = []
    return out


def scripts(path):
    """Each run set small and off the baseline next to a larger one; `dy` is its rise."""
    for number, page in enumerate(pages(path), 1):
        for x, y, size, font, text, width in page:
            if not text.strip():
                continue
            best = None
            for x2, y2, size2, font2, _, width2 in page:
                if size2 <= size * 1.15 or not 0.55 <= size / size2 <= 0.72:
                    continue
                if abs(y - y2) < 0.2 or abs(y - y2) > size2 * 0.6:
                    continue
                gap = min(abs(x - (x2 + width2)), abs(x2 - (x + width)))
                if gap < 1.0 and (best is None or gap < best[0]):
                    best = (gap, y2, size2, font2)
            if best:
                _, y2, size2, font2 = best
                yield dict(page=number, x=x, y=y, base=round(size2 * 2) / 2, dy=y - y2,
                           font=font, base_font=font2, text=text)


def corpus(word_dir, ours):
    """CORPUS holds <case>/word.pdf, each DIR <case>.pdf. Equation scripts are left out."""
    rows = {name: [] for name, _ in ours}
    for path in sorted(glob.glob(os.path.join(glob.escape(word_dir), "*", "word.pdf"))):
        case = os.path.basename(os.path.dirname(path))
        word = [run for run in scripts(path) if run["font"] != "CambriaMath"]
        for name, directory in ours:
            mine = list(scripts(os.path.join(directory, case + ".pdf")))
            for w in word:
                near = [m for m in mine
                        if m["page"] == w["page"] and ("?" in w["text"] or m["text"].strip() == w["text"].strip())
                        and abs(m["x"] - w["x"]) < 3 and abs(m["y"] - w["y"]) < 8]
                m = min(near, key=lambda m: abs(m["x"] - w["x"]) + abs(m["y"] - w["y"]), default=None)
                rows[name].append((case, w, m and m["dy"] - w["dy"], m and m["y"] - w["y"]))
    table = collections.defaultdict(lambda: collections.defaultdict(list))
    for name, found in rows.items():
        got = [row for row in found if row[2] is not None]
        print(name, "Word scripts", len(found), "matched", len(got), "documents", len({row[0] for row in got}))
        for superscript in (True, False):
            kind = [row for row in got if (row[1]["dy"] > 0) == superscript]
            if not kind:
                continue
            off = sorted(abs(row[2]) for row in kind)
            baseline = sorted(abs(row[3]) for row in kind)
            print("  %s %d shift residual: median %.2f max %.2f, over 0.25: %d, over 0.6: %d (documents %d)"
                  " | page baseline: median %.2f max %.2f" % (
                      "superscript" if superscript else "subscript", len(kind), off[len(off) // 2], off[-1],
                      sum(o > 0.25 for o in off), sum(o > 0.6 for o in off),
                      len({row[0] for row in kind if abs(row[2]) > 0.6}), baseline[len(baseline) // 2], baseline[-1]))
        for _, w, residual, _ in got:
            table[w["base_font"], w["base"], "sup" if w["dy"] > 0 else "sub"][name].append(residual)
    print("\nfont size kind n, then ours minus Word (pt, mean):", " ".join(rows))
    for key, by_name in sorted(table.items()):
        means = " ".join("%+6.2f" % (sum(by_name[n]) / len(by_name[n])) if by_name[n] else "   n/a" for n in rows)
        print("%-18s %5s %s %3d %s" % (*key, max(map(len, by_name.values())), means))


if __name__ == "__main__":
    if len(sys.argv) == 1:
        fit()
    elif len(sys.argv) > 2 and all("=" in arg for arg in sys.argv[2:]):
        corpus(sys.argv[1], [arg.split("=", 1) for arg in sys.argv[2:]])
    else:
        sys.exit(__doc__)
