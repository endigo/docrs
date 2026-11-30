"""Usage: python3 -I tools/pdf/linecompare.py DIR (tools/pdf/README.md)."""

import collections
import difflib
import json
import os
import sys

OURS = ".ours.lines.json"
WORD = ".word.lines.json"
JOIN = 4


def joined(page):
    """A page's lines with the pieces the system PDF renderer splits one into (at a highlight
    or a font change) put back: same baseline, each starting within JOIN of where the one
    before ends."""
    out = []
    for line in sorted(page["lines"], key=lambda l: (l["baseline"] or l["top"], l["x"])):
        last = out[-1] if out else None
        if (last and line["baseline"] is not None and last["baseline"] == line["baseline"]
                and abs(line["x"] - last["x"] - last["width"]) <= JOIN):
            last["text"] += line["text"]
            last["width"] = line["x"] + line["width"] - last["x"]
        else:
            out.append(dict(line))
    return out


def lines(document):
    """Each line with a letter or digit, as (page, baseline, left, letters and digits, every
    baseline in it)."""
    out = []
    for page in document["pages"]:
        for line in joined(page):
            text = "".join(ch for ch in line["text"].lower() if ch.isalnum())
            if text:
                every = line.get("baselines") or [line["baseline"]]
                out.append((page["page"], line["baseline"], line["x"], text, every))
    return out


def stream(rows):
    return "".join(row[3] for row in rows), [i for i, row in enumerate(rows) for _ in row[3]]


def distance(a, b):
    """Pages apart, then points apart."""
    return abs(a[0] - b[0]), abs((a[1] or 0) - (b[1] or 0)) + abs(a[2] - b[2])


def matches(ours, word):
    """For each of Word's lines, the index of our line that shows it: lines with the same text
    pair up closest first; the rest by the characters left over."""
    same = collections.defaultdict(list)
    for index, line in enumerate(ours):
        same[line[3]].append(index)
    pairs = sorted((distance(ours[i], line), w, i) for w, line in enumerate(word) for i in same[line[3]])
    found, used = {}, set()
    for _, w, i in pairs:
        if w not in found and i not in used:
            found[w] = i
            used.add(i)
    rest = [i for i in range(len(ours)) if i not in used]
    missing = [i for i in range(len(word)) if i not in found]
    (a, a_line), (b, b_line) = stream([ours[i] for i in rest]), stream([word[i] for i in missing])
    for block in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks():
        for at in range(block.size):
            found.setdefault(missing[b_line[block.b + at]], rest[a_line[block.a + at]])
    return found


def baseline_gap(mine, theirs):
    """Points between two lines' baselines. Where the system PDF renderer merges text on
    several, such as two cells' in one row, it picks the one it reports by how each PDF writes
    the spaces, so lines with as many baselines are compared at the one picked for Word's."""
    if mine[1] is None or theirs[1] is None:
        return 0.0
    at = mine[1]
    if len(mine[4]) == len(theirs[4]):
        at = mine[4][theirs[4].index(theirs[1])]
    return abs(at - theirs[1])


def compare(ours, word):
    a, b = lines(ours), lines(word)
    result = {"pages_ours": len(ours["pages"]), "pages_word": len(word["pages"]), "lines": len(b),
              "on_page": 0, "same_break": 0, "dy": 0.0, "dx": 0.0, "first": ""}
    found = matches(a, b)
    for index, theirs in enumerate(b):
        page, _, left, text, _ = theirs
        mine = a[found[index]] if index in found else None
        if mine and mine[0] == page:
            result["on_page"] += 1
        same = mine is not None and mine[3] == text
        if same:
            result["same_break"] += 1
            if mine[0] == page:
                result["dx"] = max(result["dx"], abs(mine[2] - left))
                result["dy"] = max(result["dy"], baseline_gap(mine, theirs))
        if not result["first"] and not (same and mine[0] == page):
            result["first"] = f"p{page} {text[:30]}"
    return result


def load(path):
    with open(path) as handle:
        return json.load(handle)


def raster(path):
    """rasterdiff's per-page shares, as (median, maximum)."""
    if not os.path.exists(path):
        return None
    with open(path) as handle:
        shares = sorted(float(row.split("\t")[2]) for row in handle if row.startswith("page\t"))
    if not shares:
        return None
    middle = len(shares) // 2
    median = shares[middle] if len(shares) % 2 else (shares[middle - 1] + shares[middle]) / 2
    return median, shares[-1]


def table(rows):
    out = [
        "| Case | Pages ours/Word | Lines on Word's page | Same break | Worst baseline Δ (pt) "
        "| Worst left Δ (pt) | Rasterdiff p50/max | First difference |",
        "| -- | -- | -- | -- | -- | -- | -- | -- |",
    ]
    for case, row, shares in rows:
        shown = f"{shares[0]:.2f}/{shares[1]:.2f}" if shares else "n/a"
        out.append(
            f"| {case} | {row['pages_ours']}/{row['pages_word']} | {row['on_page']}/{row['lines']} "
            f"| {row['same_break']}/{row['lines']} | {row['dy']:.2f} | {row['dx']:.2f} | {shown} "
            f"| {row['first']} |"
        )
    return out


def totals(rows):
    results = [row for _, row, _ in rows]
    count = sum(row["lines"] for row in results)
    return [
        f"- Documents: {len(results)}; with Word's page count: "
        f"{sum(row['pages_ours'] == row['pages_word'] for row in results)}",
        f"- Word's lines: {count}; on Word's page: {sum(row['on_page'] for row in results)}; "
        f"with the same break: {sum(row['same_break'] for row in results)}",
        f"- Documents with every line on Word's page: {sum(row['on_page'] == row['lines'] for row in results)}",
        f"- Documents with no matched baseline over 0.5 pt off: {sum(row['dy'] <= 0.5 for row in results)}",
    ]


def main():
    directory = sys.argv[1]
    rows = []
    for name in sorted(os.listdir(directory)):
        if not name.endswith(OURS):
            continue
        case = name[: -len(OURS)]
        path = os.path.join(directory, case)
        result = compare(load(path + OURS), load(path + WORD))
        rows.append((case, result, raster(path + ".raster.txt")))
    print("\n".join(totals(rows) + [""] + table(rows)))


if __name__ == "__main__":
    main()
