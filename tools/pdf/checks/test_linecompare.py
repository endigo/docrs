"""Usage: python3 -I tools/pdf/checks/test_linecompare.py"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import linecompare  # noqa: E402


def document(*pages):
    return {"pages": [{"page": n, "lines": [{"text": t, "baseline": y, "x": x, "width": 6 * len(t)} for t, y, x in lines]}
                      for n, lines in enumerate(pages, 1)]}


class LineCompare(unittest.TestCase):
    def test_cells_read_in_another_order_still_match_by_position(self):
        ours = document([("0", 100, 200), ("0", 100, 300), ("Total", 80, 72)])
        word = document([("Total", 80, 72), ("0", 100.5, 300), ("0", 100, 200)])
        result = linecompare.compare(ours, word)
        self.assertEqual((result["on_page"], result["same_break"], result["dy"], result["dx"]), (3, 3, 0.5, 0))

    def test_a_different_break_and_a_line_on_another_page_are_counted(self):
        ours = document([("Mainla", 100, 72), ("nd", 112, 72)], [("Last", 72, 72)])
        word = document([("Mainl", 100, 72), ("and", 112, 72), ("Last", 700, 72)], [])
        result = linecompare.compare(ours, word)
        self.assertEqual((result["lines"], result["on_page"], result["same_break"]), (3, 2, 1))
        self.assertEqual(result["first"], "p1 mainl")

    def test_pieces_of_a_split_line_are_one_line(self):
        ours = document([("shaded", 100, 72), ("yellow", 100, 111), ("cell", 100, 300)])
        word = document([("shaded yellow", 100, 72), ("cell", 100, 300)])
        result = linecompare.compare(ours, word)
        self.assertEqual((result["lines"], result["same_break"]), (2, 2))


if __name__ == "__main__":
    unittest.main()
