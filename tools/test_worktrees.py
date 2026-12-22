#!/usr/bin/env python3
"""What `tools/worktrees.py` prunes, on a made-up repository: `python tools/test_worktrees.py`."""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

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

    def test_a_sweep_leaves_a_worktree_with_films_in_it(self):
        for name in ("films", "shots"):
            self.add(name, 5)
        stray = self.trees / "stray"
        for folder, size in (
            (self.trees / "films" / "trailers-out", 3000),
            (self.trees / "films" / "target", 9000),
            (self.trees / "shots" / "playtest-out", 100),
            (self.trees / "shots" / "target", 9000),
            (stray / "looks-out", 3000),
        ):
            folder.mkdir(parents=True)
            (folder / "a.bin").write_bytes(b"\0" * size)
        (self.root / ".git" / "info" / "exclude").write_text("*-out/\ntarget/\n", encoding="utf-8")
        for path in (self.trees / "films", self.trees / "shots", stray):
            self.age(path, 5)
        with (
            mock.patch.object(worktrees, "OUTPUTS", 0.001),
            contextlib.redirect_stdout(io.TextIOWrapper(io.BytesIO())) as said,
        ):
            worktrees.main(["prune", "--yes"])
            said.seek(0)
            told = said.read()
        self.assertTrue((self.trees / "films" / "trailers-out" / "a.bin").exists())
        self.assertTrue((stray / "looks-out" / "a.bin").exists())
        self.assertFalse((self.trees / "shots").exists())
        self.assertIn("(trailers-out): look", told)

    def test_one_removed_by_name_unless_it_holds_work(self):
        done = self.add("done", 0)
        dirty = self.add("dirty", 0)
        (dirty / "new.txt").write_text("unsaved\n", encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(worktrees.remove_named("done"), 0)
            self.assertEqual(worktrees.remove_named("dirty"), 1)
            self.assertEqual(worktrees.remove_named("unknown"), 1)
        self.assertFalse(done.exists())
        self.assertTrue((dirty / "new.txt").exists())

    def test_a_file_held_open_does_not_fail_the_removal(self):
        path = self.add("held", 0)
        with (
            mock.patch.object(worktrees, "git", lambda *a, **k: None),
            mock.patch.object(worktrees, "delete", return_value=["target/serde_derive.dll"]),
            contextlib.redirect_stdout(io.StringIO()) as said,
        ):
            row = {"path": path, "branch": "held", "stray": False}
            print(worktrees.remove(row))
        self.assertIn("1 files still held stay for prune (serde_derive.dll)", said.getvalue())

    def test_a_deletion_goes_on_past_a_held_file(self):
        target = self.root / "target"
        for name in ("a/first.rlib", "b/held.dll", "b/beside.rlib", "c/last.rlib"):
            (target / name).parent.mkdir(parents=True, exist_ok=True)
            (target / name).write_bytes(b"\0")
        (target / "c" / "last.rlib").chmod(0o444)
        unlink = os.unlink

        def unless_held(at, **options):
            if str(at).endswith("held.dll"):
                raise PermissionError("held by another program")
            unlink(at, **options)

        with mock.patch.object(os, "unlink", unless_held):
            held = worktrees.delete(target)
        self.assertEqual([Path(h).name for h in held], ["held.dll"])
        left = [p.name for p in target.rglob("*") if p.is_file()]
        self.assertEqual(left, ["held.dll"])
        self.assertEqual(worktrees.delete(target), [])
        self.assertFalse(target.exists())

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
