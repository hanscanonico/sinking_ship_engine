#!/usr/bin/env python3
"""The ADR numbers' tool on a made-up repository: `python tools/test_adr.py`."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import adr

IDENTITY = ["-c", "user.name=test", "-c", "user.email=test@example.com"]


class Adr(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name).resolve()
        self.adrs = self.root / "docs" / "adr"
        self.adrs.mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.saved = (adr.ROOT, adr.ADRS, adr.INDEX)
        adr.ROOT, adr.ADRS, adr.INDEX = self.root, self.adrs, self.adrs / "README.md"
        self.write("0001-first.md", "# 0001 — First\n")
        self.write("0002-second.md", "# 0002 — Second\n\nRevises 0001.\n")
        self.write("README.md", "| [0001](0001-first.md) |\n| [0002](0002-second.md) | 0002 |\n")
        (self.root / "code.rs").write_text("// See ADR 0002 and ADR 0001.\n", encoding="utf-8")

    def tearDown(self):
        adr.ROOT, adr.ADRS, adr.INDEX = self.saved
        self.tmp.cleanup()

    def write(self, name, text):
        (self.adrs / name).write_text(text, encoding="utf-8")

    def test_a_sound_set_passes(self):
        self.assertEqual(adr.check(), [])
        self.assertEqual(adr.next_number(), "0003")

    def test_find_reads_the_rows_holding_every_word(self):
        self.write(
            "README.md",
            "| ADR | Decision | Date | Status | Changes |\n|---|---|---|---|---|\n"
            "| [0001](0001-first.md) | The sea is drawn | 2026-12-05 | revised by 0002 | — |\n"
            "| [0002](0002-second.md) | The sea foams by her | 2026-12-06 | accepted | revises 0001 |\n",
        )
        self.assertEqual(
            adr.find(["SEA", "foams"]), [("0002", "2026-12-06", "accepted", "The sea foams by her")]
        )
        self.assertEqual([row[0] for row in adr.find(["sea"])], ["0001", "0002"])
        self.assertEqual(adr.find(["sky"]), [])

    def test_what_check_finds(self):
        self.write("0002-twin.md", "# 0002 — Twin\n")
        self.write("0003-untitled.md", "Nothing\n")
        (self.root / "more.md").write_text("ADRs 0001 and 0009\n", encoding="utf-8")
        found = "\n".join(adr.check())
        self.assertIn("ADR 0002 is taken by 2 files", found)
        self.assertIn("0003-untitled.md: its title", found)
        self.assertIn("0003-untitled.md has no line", found)
        self.assertIn("ADR 0009 does not exist", found)
        self.assertNotIn("0001 does not exist", found)

    def test_a_worktree_on_disk_holds_its_numbers(self):
        tree = self.root / ".claude" / "worktrees" / "w"
        subprocess.run(
            ["git", "-C", str(self.root), *IDENTITY, "commit", "-qm", "x", "--allow-empty"],
            check=True,
        )
        subprocess.run(
            ["git", "-C", str(self.root), "worktree", "add", "-q", str(tree)], check=True
        )
        (tree / "docs" / "adr").mkdir(parents=True)
        (tree / "docs" / "adr" / "0007-elsewhere.md").write_text("# 0007\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0008")
        (tree / "code.rs").write_text(f"// ADR 0009, not written; ADR {9999}\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0010", "cited there, its file still to come")
        (self.root / "code.rs").write_text("// Mine: ADR 0010.\n", encoding="utf-8")
        self.assertEqual(adr.next_number(), "0010", "this checkout's own is still its own")

    def test_renumber_moves_every_reference(self):
        adr.renumber("0002", "0005")
        self.assertFalse((self.adrs / "0002-second.md").exists())
        moved = (self.adrs / "0005-second.md").read_text(encoding="utf-8")
        self.assertEqual(moved, "# 0005 — Second\n\nRevises 0001.\n")
        index = (self.adrs / "README.md").read_text(encoding="utf-8")
        self.assertIn("| [0005](0005-second.md) | 0005 |", index)
        code = (self.root / "code.rs").read_text(encoding="utf-8")
        self.assertEqual(code, "// See ADR 0005 and ADR 0001.\n")
        self.assertEqual(adr.check(), [])

    def test_renumber_refuses_a_number_held_twice_or_taken(self):
        with self.assertRaises(SystemExit):
            adr.renumber("0002", "0001")
        self.write("0002-twin.md", "# 0002 — Twin\n")
        with self.assertRaises(SystemExit):
            adr.renumber("0002", "0009")

    def test_a_row_twice_is_found(self):
        self.write("README.md", "| [0001](0001-first.md) |\n| [0002](0002-second.md) | a |\n")
        self.assertEqual(adr.check(), [])
        with (self.adrs / "README.md").open("a", encoding="utf-8") as index:
            index.write("| [0002](0002-second.md) | b |\n")
        self.assertIn("2 rows for 0002-second.md", "\n".join(adr.check()))

    def test_rows_added_side_by_side_merge_by_union(self):
        attributes = (Path(__file__).resolve().parent.parent / ".gitattributes").read_text()
        line = next(line for line in attributes.splitlines() if "docs/adr/README.md" in line)
        (self.root / ".gitattributes").write_text(line + "\n", encoding="utf-8")

        def commit(*names):
            run = ["git", "-C", str(self.root), *IDENTITY]
            subprocess.run([*run, "add", "-A"], check=True)
            subprocess.run([*run, "commit", "-qm", "x"], check=True)

        def row(number):
            with (self.adrs / "README.md").open("a", encoding="utf-8") as index:
                index.write(f"| [{number}]({number}-more.md) |\n")

        git = ["git", "-C", str(self.root)]
        commit()
        subprocess.run([*git, "checkout", "-qb", "side"], check=True)
        row("0003")
        commit()
        subprocess.run([*git, "checkout", "-q", "-"], check=True)
        row("0004")
        commit()
        merged = subprocess.run([*git, *IDENTITY, "merge", "-q", "side"], check=False)
        self.assertEqual(merged.returncode, 0, "the rows' merge stopped on a conflict")
        index = (self.adrs / "README.md").read_text(encoding="utf-8")
        self.assertIn("[0003]", index)
        self.assertIn("[0004]", index)


if __name__ == "__main__":
    unittest.main()
