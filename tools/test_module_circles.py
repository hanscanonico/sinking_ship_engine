#!/usr/bin/env python3
"""module_circles.py on crates written for it: `python tools/test_module_circles.py`."""

import tempfile
import unittest
from pathlib import Path

import module_circles


def circles_of(files, inside=""):
    with tempfile.TemporaryDirectory() as folder:
        for name, text in files.items():
            file = Path(folder) / "src" / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8")
        found = module_circles.links(Path(folder) / "src" / inside, Path(folder) / "src")
        return found, module_circles.circles(found)


class Circles(unittest.TestCase):
    def test_a_line_of_modules_is_no_circle(self):
        _, sets = circles_of({"a.rs": "use crate::b::B;\n", "b.rs": "use crate::c;\n", "c.rs": ""})
        self.assertEqual(sets, [])

    def test_a_circle_is_found_however_it_is_named(self):
        for back in (
            "use crate::a::A;\n",
            "use crate::{a::{self, A}, c};\n",
            "use super::a::A;\n",
            "fn f() { crate::a::go(); }\n",
        ):
            _, sets = circles_of({"a.rs": "use crate::b::{B, C};\n", "b.rs": back, "c.rs": ""})
            self.assertEqual(sets, [["a", "b"]], back)

    def test_a_folder_is_one_module_and_its_own_super_is_itself(self):
        files = {
            "a/mod.rs": "mod x;\nuse crate::b::B;\n",
            "a/x.rs": "use super::b::Y;\n",
            "b.rs": "",
        }
        found, sets = circles_of(files)
        self.assertEqual(sets, [])
        self.assertEqual(found["a"]["b"], {"B"})
        files["b.rs"] = "use crate::a::x::X;\n"
        self.assertEqual(circles_of(files)[1], [["a", "b"]])

    def test_a_folders_files_are_held_too_but_not_to_the_folder(self):
        files = {"a/mod.rs": "mod x;\nmod y;\nuse x::X;\n", "a/y.rs": "use super::{x::X, A};\n"}
        for back in ("use super::y::Y;\n", "use crate::a::y;\n", "fn f() { super::y::go(); }\n"):
            files["a/x.rs"] = back
            self.assertEqual(circles_of(files)[1], [], back)
            self.assertEqual(circles_of(files, "a")[1], [["x", "y"]], back)
        files["a/x.rs"] = "use super::A;\nuse super::super::y::Y;\n"
        self.assertEqual(circles_of(files, "a")[1], [])

    def test_tests_and_comments_need_nothing(self):
        tests = "#[cfg(test)]\nmod tests {\n    use crate::a::A;\n}\n"
        for text in (tests, "// crate::a::go\n", "/// As `crate::a::go`.\n"):
            _, sets = circles_of({"a.rs": "use crate::b::B;\n", "b.rs": text})
            self.assertEqual(sets, [], text)
        after = "#[cfg(test)]\nmod tests;\nuse crate::a::A;\n"
        self.assertEqual(circles_of({"a.rs": "use crate::b::B;\n", "b.rs": after})[1], [["a", "b"]])

    def test_the_lighter_link_is_the_one_to_open(self):
        found, sets = circles_of({"a.rs": "use crate::b::{B, C};\n", "b.rs": "use crate::a::A;\n"})
        self.assertEqual(module_circles.openers(found, sets[0]), [("b", "a", ["A"])])


if __name__ == "__main__":
    unittest.main()
