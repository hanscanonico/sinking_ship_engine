#!/usr/bin/env python3
"""The comment-block checker's own tests: `python tools/test_comment_blocks.py`."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from comment_blocks import added_lines, blocks, over, spans


def sizes(text, width=100):
    return [size for _, size in blocks(text, width)]


def lines(*rows):
    return "\n".join(rows) + "\n"


class CommentBlocks(unittest.TestCase):
    def test_three_lines_pass_four_fail(self):
        self.assertEqual(sizes(lines("// a", "// b", "// c", "fn f() {}")), [3])
        self.assertEqual(sizes(lines("/// a", "/// b", "/// c", "/// d", "fn f() {}")), [4])

    def test_code_parts_blocks(self):
        self.assertEqual(sizes(lines("// a", "// b", "let x = 1; // c", "// d", "// e")), [2, 2])

    def test_wide_line_counts_as_several(self):
        wide = "// " + "x" * 220
        self.assertEqual(sizes(lines(wide)), [3])
        self.assertEqual(sizes(lines(wide, "// b")), [4])
        self.assertEqual(sizes(lines(wide), width=0), [1])

    def test_safety_exempt(self):
        text = lines("// SAFETY: the pointer", "// is", "// held", "// alive", "unsafe {}")
        self.assertEqual(sizes(text), [0])
        doc = lines(
            "/// One.", "///", "/// # Safety", "///", "/// a", "/// b", "/// c", "fn f() {}"
        )
        self.assertEqual(sizes(doc), [2])

    def test_licence_notice_exempt(self):
        text = lines("//! Header.", "", "// Copyright 1993 Sun.", "// Permission is", "// granted.")
        self.assertEqual([s for _, s in blocks(text, join=True)], [1, 0])

    def test_fenced_code_exempt(self):
        text = lines(
            "/// One.", "/// ```", "/// a();", "/// b();", "/// c();", "/// ```", "/// Two."
        )
        self.assertEqual(sizes(text), [2])

    def test_table_rows_exempt_prose_still_counts(self):
        table = ["//! | a | b |", "//! |---|---|", "//! | 1 | 2 |", "//! | 3 | 4 |"]
        text = lines("//! One.", "//! Two.", "//!", *table, "//!", "//! Three.")
        self.assertEqual(sizes(text), [2, 1])
        prose = ["//! p1", "//! p2", "//! p3", "//! p4"]
        self.assertEqual(sizes(lines(*prose, "//!", *table)), [4])
        self.assertEqual(sizes(lines(*table, "//!", *prose)), [4])

    def test_table_rows_only_in_doc_comments(self):
        self.assertEqual(sizes(lines("// | a |", "// | b |", "// | c |", "// | d |")), [4])

    def test_block_comments(self):
        self.assertEqual(sizes(lines("/* a", "b", "c", "d */", "fn f() {}")), [4])

    def test_comment_markers_in_strings_are_code(self):
        self.assertEqual(sizes(lines('let s = "// no";', "// a")), [1])

    def test_wgsl(self):
        wgsl = lines(
            "// The sea's height.",
            "// Summed from three cascades,",
            "// each a tile of its own,",
            "// blended by distance.",
            "fn height(p: vec2<f32>) -> f32 {",
            "    return 0.0; // flat",
            "}",
        )
        self.assertEqual(sizes(wgsl), [4])

    def test_join_lets_no_blank_line_part_a_block(self):
        text = lines("// a", "", "// b", "fn f() {}", "// c")
        self.assertEqual(sizes(text), [1, 1, 1])
        self.assertEqual([s for _, s in blocks(text, join=True)], [2, 1])
        self.assertEqual(spans(text, join=True), [(1, 3, 2), (5, 5, 1)])

    def test_join_keeps_safety_apart(self):
        text = lines("// a", "", "// SAFETY: held", "// alive", "", "// b", "unsafe {}")
        self.assertEqual([s for _, s in blocks(text, join=True)], [1, 0, 1])

    def test_over_holds_new_blocks_to_new_max(self):
        text = lines("// a", "// b", "fn f() {}", "// c", "// d", "fn g() {}", "// e")
        self.assertEqual(over(text, 3), [])
        self.assertEqual(over(text, 3, 1, {5}), [(4, 2, 1)])
        self.assertEqual(over(text, 3, 1, {7}), [])
        old = lines("// 1", "// 2", "// 3", "// 4", "fn f() {}")
        self.assertEqual(over(old, 3, 1, set()), [(1, 4, 3)])
        self.assertEqual(over(old, 3, 1, {2}), [(1, 4, 1)])

    def test_added_lines(self):
        diff = "@@ -1,0 +2,2 @@\n+a\n+b\n@@ -9 +11 @@\n-x\n+y\n@@ -20,3 +23,0 @@\n"
        self.assertEqual(added_lines(diff), {2, 3, 11})


if __name__ == "__main__":
    unittest.main()
