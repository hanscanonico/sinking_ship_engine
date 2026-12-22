#!/usr/bin/env python3
"""The main checkout's guard hook, on a made-up clone and worktree: `python tools/test_main_checkout_guard.py`."""

import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "hooks"))
import claude_main_checkout_guard as guard


class Guard(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name).resolve()
        self.main = base / "repo"
        self.tree = self.main / ".claude" / "worktrees" / "w"
        self.outside = base / "elsewhere"
        git_dir = self.main / ".git" / "worktrees" / "w"
        git_dir.mkdir(parents=True)
        (git_dir / "commondir").write_text("../..\n", encoding="utf-8")
        self.tree.mkdir(parents=True)
        (self.tree / ".git").write_text(f"gitdir: {git_dir.as_posix()}\n", encoding="utf-8")
        self.outside.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def shell(self, command, cwd=None, tool="Bash"):
        event = {
            "tool_name": tool,
            "tool_input": {"command": command},
            "cwd": str(cwd or self.main),
        }
        return guard.refusal(event, self.main)

    def edit(self, path, tool="Edit"):
        event = {"tool_name": tool, "tool_input": {"file_path": str(path)}, "cwd": str(self.main)}
        return guard.refusal(event, self.main)

    def test_main_root_is_found_from_either_checkout(self):
        self.assertEqual(guard.main_root(self.tree / "tools"), self.main)
        self.assertEqual(guard.main_root(self.main / "tools"), self.main)

    def test_edits_in_the_main_checkout_are_refused(self):
        self.assertIsNotNone(self.edit(self.main / "game" / "src" / "new.rs"))
        self.assertIsNotNone(self.edit(self.main / "CLAUDE.md", "Write"))
        self.assertIsNone(self.edit(self.tree / "CLAUDE.md"))
        self.assertIsNone(self.edit(self.outside / "notes.md", "Write"))
        self.assertIsNone(self.edit(self.main / ".claude" / "settings.local.json"))

    def test_branches_in_the_main_checkout_are_refused(self):
        for command in (
            "git checkout -b fix/x",
            "git switch -c fix/x",
            "git checkout fix/x",
            "git switch fix/x",
            "git commit -m 'a > b'",
            "git rebase origin/main",
            "git merge fix/x",
            "git stash pop",
        ):
            self.assertIsNotNone(self.shell(command), command)

    def test_following_origin_main_is_allowed(self):
        for command in (
            "git status",
            "git fetch -q origin && git merge --ff-only origin/main",
            "git pull --ff-only origin main",
            "git checkout main",
            "git checkout -- game/src/a.rs",
            "git worktree add .claude/worktrees/x -b fix/x origin/main",
            "git branch -d fix/x",
            "git log --format='%h > %s' -3",
            "cargo test -p sim 2>&1 | tail -5",
            "echo hi > /dev/null 2>&1",
            "git fetch -q origin && git merge --ff-only origin/main 2>&1 | tail -1",
            "git merge --ff-only -q origin/main 2>/dev/null",
        ):
            self.assertIsNone(self.shell(command), command)

    def test_a_worktree_added_and_worked_in_by_one_command(self):
        command = (
            "git worktree add .claude/worktrees/new -b fix/new origin/main && "
            "cd .claude/worktrees/new && mkdir -p playtest-out/t && ls > playtest-out/t/a.txt"
        )
        self.assertIsNone(self.shell(command))
        self.assertIsNone(self.shell("mkdir -p .claude/worktrees/old/target"))
        self.assertIsNotNone(self.shell("mkdir -p .claude/other"))

    def test_the_command_that_started_it_is_refused(self):
        command = (
            f"cd {self.main.as_posix()} && git checkout -b fix/parted-pieces-whole 2>&1; "
            "cat >> game/client/src/sinking/tests.rs <<'EOF'\n\nfn f<'a>(x: &'a str) {}\nEOF"
        )
        self.assertIsNotNone(self.shell(command, cwd=self.outside))

    def test_the_folder_a_command_runs_in_counts(self):
        tree = self.tree.as_posix()
        self.assertIsNone(self.shell(f"cd {tree} && git checkout -b fix/x"))
        self.assertIsNone(self.shell(f"git -C {tree} commit -m x"))
        self.assertIsNone(self.shell("git checkout -b fix/x", cwd=self.tree))
        self.assertIsNotNone(self.shell(f"git -C {self.main.as_posix()} commit -m x", self.tree))
        self.assertIsNone(self.shell(f"cd {tree} && cat >> a.rs <<'EOF'\nfn a() {{}}\nEOF"))

    def test_shell_writes_in_the_main_checkout_are_refused(self):
        for command in (
            "ls > listing.txt",
            "echo x | tee out.log",
            "sed -i 's/a/b/' CLAUDE.md",
            "cp /etc/hosts notes.txt",
            "mkdir -p target-mine",
        ):
            self.assertIsNotNone(self.shell(command), command)
        self.assertIsNone(self.shell(f"ls > {self.outside.as_posix()}/listing.txt"))
        self.assertIsNone(self.shell("ls > listing.txt", cwd=self.tree))

    def test_variables_are_read_as_their_values(self):
        outside = self.outside.as_posix()
        os.environ["GUARD_TEST_OUT"] = str(self.outside)
        self.addCleanup(os.environ.pop, "GUARD_TEST_OUT")
        for command in (
            "gh pr view 1 > $GUARD_TEST_OUT/b.md",
            "sed -i 's/a/b/' \"${GUARD_TEST_OUT}/b.md\"",
            f'S="{outside}"; ls > "$S/listing.txt" && mkdir -p $S/a',
            f"export S={outside} && cp notes.txt $S/",
            f"S={outside}; cd $S && ls > listing.txt",
            "ls > $NOT_SET_ANYWHERE/listing.txt",
        ):
            self.assertIsNone(self.shell(command), command)
        for command in (
            f"M={self.main.as_posix()}; ls > $M/listing.txt",
            f"M={self.main.as_posix()}; git -C $M commit -m x",
            "cd $NOT_SET_ANYWHERE && git commit -m x",
            "N=a; ls > $N.txt",
        ):
            self.assertIsNotNone(self.shell(command), command)

    def test_powershell(self):
        tree = str(self.tree)
        self.assertIsNone(
            self.shell(f'Set-Location "{tree}"; git checkout -b x', tool="PowerShell")
        )
        for command in (
            "Set-Content -Path a.txt -Value 1",
            "New-Item -ItemType Directory -Force out",
            "Copy-Item a.txt -Destination b.txt",
            "git commit -m @'\nIt's a message\n'@",
        ):
            self.assertIsNotNone(self.shell(command, tool="PowerShell"), command)

    def test_the_owner_can_ask_for_it(self):
        self.assertIsNone(self.shell("MAIN_CHECKOUT_OK=1 git checkout -b fix/x"))

    @unittest.skipUnless(os.name == "nt", "a drive letter makes an absolute path only on Windows")
    def test_git_bash_drive_paths(self):
        self.assertEqual(guard.to_path("/c/Users/a", "D:/"), Path("C:/Users/a"))
        self.assertEqual(guard.to_path("/tmp/x", "D:/", windows=False), Path("D:/tmp/x"))


if __name__ == "__main__":
    unittest.main()
