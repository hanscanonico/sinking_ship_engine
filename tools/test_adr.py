#!/usr/bin/env python3
"""The ADR numbers' tool on a made-up repository: `python tools/test_adr.py`."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import adr

IDENTITY = ["-c", "user.name=test", "-c", "user.email=test@example.com"]


FIRST = """# 0001 — First

Status: accepted (2026-12-05); revised by 0002

Summary: The sea is drawn

## Context

Summary: not the head's
"""
SECOND = """# 0002 — Second

Status: accepted (2026-12-06)

Summary: The sea foams by her

Changes: revises 0001
"""


class Adr(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name).resolve()
        self.adrs = self.root / "docs" / "adr"
        self.adrs.mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.saved = (adr.ROOT, adr.ADRS, adr.PAGE)
        adr.ROOT, adr.ADRS, adr.PAGE = self.root, self.adrs, self.adrs / "README.md"
        self.write("0001-first.md", FIRST)
        self.write("0002-second.md", SECOND)
        (self.root / "code.rs").write_text("// See ADR 0002 and ADR 0001.\n", encoding="utf-8")

    def tearDown(self):
        adr.ROOT, adr.ADRS, adr.PAGE = self.saved
        self.tmp.cleanup()

    def write(self, name, text):
        (self.adrs / name).write_text(text, encoding="utf-8")

    def test_a_sound_set_passes(self):
        self.assertEqual(adr.check(), [])
        self.assertEqual(adr.next_number(), "0003")

    def test_find_reads_the_adrs_holding_every_word(self):
        self.assertEqual(
            adr.find(["SEA", "foams"]), [("0002", "2026-12-06", "accepted", "The sea foams by her")]
        )
        self.assertEqual([row[0] for row in adr.find(["sea"])], ["0001", "0002"])
        self.assertEqual([row[2] for row in adr.find(["drawn"])], ["revised by 0002"])
        self.assertEqual(adr.find(["sky"]), [])

    def test_find_tells_what_revised_an_adr_that_does_not_say_so(self):
        third = (
            "# 0003 — Third\n\nStatus: accepted (2026-12-07), revises ADR 0002 (as 0001 had it)\n"
        )
        fourth = "# 0004 — Fourth\n\nStatus: accepted (2026-12-08)\n\nSummary: Foam lies\n\n"
        self.write("0003-third.md", third + "\nSummary: Foam runs\n")
        self.write(
            "0004-fourth.md", fourth + "Changes: extends 0001, replaces 0002; amended 0003\n"
        )
        since = {row[0]: row[2] for row in adr.find(["0"])}
        self.assertEqual(since["0001"], "revised by 0002", "said once, and extended is not revised")
        self.assertEqual(since["0002"], "accepted; revised by 0003, 0004")
        self.assertEqual(since["0003"], "accepted")

    def test_what_check_finds(self):
        self.write("0002-twin.md", SECOND)
        self.write("0003-untitled.md", "Nothing\n")
        (self.root / "more.md").write_text("ADRs 0001 and 0009\n", encoding="utf-8")
        found = "\n".join(adr.check())
        self.assertIn("ADR 0002 is taken by 2 files", found)
        self.assertIn("0003-untitled.md: its title", found)
        self.assertIn("0003-untitled.md: not one dated line", found)
        self.assertIn("0003-untitled.md: 0 lines `Summary", found)
        self.assertNotIn("0001-first.md", found)
        self.assertIn("ADR 0009 does not exist", found)
        self.assertNotIn("0001 does not exist", found)

    def worktree(self, name):
        tree = self.root / ".claude" / "worktrees" / name
        subprocess.run(
            ["git", "-C", str(self.root), *IDENTITY, "commit", "-qm", "x", "--allow-empty"],
            check=True,
        )
        subprocess.run(
            ["git", "-C", str(self.root), "worktree", "add", "-q", str(tree)], check=True
        )
        (tree / "docs" / "adr").mkdir(parents=True)
        return tree

    def in_worktree(self, tree):
        adr.ROOT, adr.ADRS = tree, tree / "docs" / "adr"

    def test_a_worktree_on_disk_holds_its_numbers(self):
        tree = self.worktree("w")
        (tree / "docs" / "adr" / "0007-elsewhere.md").write_text("# 0007\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0008")
        self.release("0008")
        (tree / "code.rs").write_text(f"// ADR 0009, not written; ADR {9999}\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0010", "cited there, its file still to come")
        self.release("0010")
        (self.root / "code.rs").write_text("// Mine: ADR 0010.\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0010", "this checkout's own is still its own")

    def release(self, number):
        (self.root / ".git" / "adr-held" / number).unlink()

    def test_a_number_given_is_held_for_its_worktree(self):
        tree = self.worktree("w")
        self.assertEqual(adr.next_number(), "0003")
        self.assertEqual(adr.next_number(), "0003", "asked again, not written yet: the same")
        self.in_worktree(tree)
        self.assertEqual(adr.next_number(), "0004", "the first is another's, written or not")
        self.in_worktree(self.root)
        self.write("0003-third.md", SECOND.replace("0002", "0003"))
        self.assertEqual(adr.next_number(), "0005", "written: the next one")
        with self.assertRaises(SystemExit):
            adr.renumber("0003", "0004")

    def test_a_number_never_written_is_free_again(self):
        tree = self.worktree("w")
        self.assertEqual(adr.next_number(), "0003")
        held = self.root / ".git" / "adr-held" / "0003"
        old = held.stat().st_mtime - (adr.HELD + 1) * 3600
        os.utime(held, (old, old))
        self.in_worktree(tree)
        self.assertEqual(adr.next_number(), "0003")

    def test_renumber_moves_every_reference(self):
        adr.renumber("0002", "0005")
        self.assertFalse((self.adrs / "0002-second.md").exists())
        moved = (self.adrs / "0005-second.md").read_text(encoding="utf-8")
        self.assertEqual(moved, SECOND.replace("0002", "0005"))
        self.assertIn("revised by 0005", (self.adrs / "0001-first.md").read_text(encoding="utf-8"))
        code = (self.root / "code.rs").read_text(encoding="utf-8")
        self.assertEqual(code, "// See ADR 0005 and ADR 0001.\n")
        self.assertEqual(adr.check(), [])

    def test_renumber_refuses_a_number_held_twice_or_taken(self):
        with self.assertRaises(SystemExit):
            adr.renumber("0002", "0001")
        self.write("0002-twin.md", "# 0002 — Twin\n")
        with self.assertRaises(SystemExit):
            adr.renumber("0002", "0009")

    def test_a_row_left_in_the_page_is_found(self):
        self.write("README.md", "| [0002](0002-second.md) | a |\n")
        self.assertIn("a row for 0002-second.md: delete it", "\n".join(adr.check()))


if __name__ == "__main__":
    unittest.main()
