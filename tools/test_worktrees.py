#!/usr/bin/env python3
"""What `tools/worktrees.py` prunes, on a made-up repository: `python tools/test_worktrees.py`."""

import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worktrees

IDENTITY = ["-c", "user.name=test", "-c", "user.email=test@example.com"]


class Worktrees(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name).resolve()
        self.saved = worktrees.ROOT
        worktrees.ROOT = self.root
        self.git("init", "-q", "-b", "main")
        self.git(*IDENTITY, "commit", "-qm", "first", "--allow-empty")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.trees = self.root / ".claude" / "worktrees"

    def tearDown(self):
        worktrees.ROOT = self.saved
        self.tmp.cleanup()

    def git(self, *args, cwd=None):
        subprocess.run(["git", "-C", str(cwd or self.root), *args], check=True)

    def add(self, name, hours_idle):
        path = self.trees / name
        self.git("worktree", "add", "-q", str(path), "-b", name)
        self.age(path, hours_idle)
        return path

    def age(self, path, hours):
        then = time.time() - hours * worktrees.HOUR
        git_dir = self.root / ".git" / "worktrees" / path.name
        for place in (path, git_dir / "index", git_dir / "HEAD"):
            if place.exists():
                os.utime(place, (then, then))

    def reasons(self):
        return {row["path"].name: row["why"] for row in worktrees.survey(2.0)}

    def test_what_prune_takes_and_keeps(self):
        self.add("merged", 5)
        ahead = self.add("ahead", 5)
        self.git(*IDENTITY, "commit", "-qm", "mine", "--allow-empty", cwd=ahead)
        self.age(ahead, 5)
        dirty = self.add("dirty", 5)
        (dirty / "new.txt").write_text("unsaved\n", encoding="utf-8")
        self.age(dirty, 5)
        self.add("busy", 0.5)
        stray = self.trees / "stray"
        (stray / "target").mkdir(parents=True)
        self.age(stray, 5)
        found = self.reasons()
        self.assertEqual(found["merged"], "")
        self.assertEqual(found["ahead"], "commits not on origin/main")
        self.assertEqual(found["dirty"], "uncommitted files")
        self.assertEqual(found["busy"], "in use in the last 2 h")
        self.assertEqual(found["stray"], "")
        self.assertNotIn(self.root.name, found, "the main checkout is never listed")
        self.assertEqual(self.reasons()["busy"], "in use in the last 2 h", "a survey ages none")

    def test_removed_with_its_branch(self):
        path = self.add("done", 5)
        (path / "target").mkdir()
        (path / "target" / "x.rlib").write_bytes(b"\0")
        row = next(r for r in worktrees.survey(2.0) if r["path"] == path)
        worktrees.remove(row)
        self.assertFalse(path.exists())
        branches = subprocess.run(
            ["git", "-C", str(self.root), "branch", "--list", "done"],
            capture_output=True,
            check=True,
        )
        self.assertEqual(branches.stdout.strip(), b"")


if __name__ == "__main__":
    unittest.main()
