#!/usr/bin/env python3
"""The after-edit hook on a made-up checkout (git, rustfmt): `python tools/test_after_edit.py`."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "hooks"))
import claude_after_edit as hook

UGLY = "fn  main( ){let x=1;}\n"
TOOLCHAIN = (Path(__file__).resolve().parent.parent / "rust-toolchain.toml").read_text(
    encoding="utf-8"
)
LONG = "// one\n// two\n// three\n// four\nfn main() {}\n"


@unittest.skipUnless(shutil.which("git") and hook.rustfmt(Path("."), "fn a() {}\n"), "git, rustfmt")
class AfterShell(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name).resolve() / "repo"
        (self.root / "src").mkdir(parents=True)
        (self.root / "rust-toolchain.toml").write_text(TOOLCHAIN, encoding="utf-8")
        (self.root / "Cargo.toml").write_text('edition = "2021"\n', encoding="utf-8")
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)

    def tearDown(self):
        self.tmp.cleanup()

    def shell(self, command="true", cwd=None):
        return hook.after_shell(command, str(cwd or self.root), False)

    def test_a_file_written_by_the_shell_is_formatted_once(self):
        path = self.root / "src" / "a.rs"
        path.write_text(UGLY, encoding="utf-8")
        told, over = self.shell("sed -i s/a/a/ src/a.rs")
        self.assertEqual(path.read_text(encoding="utf-8"), "fn main() {\n    let x = 1;\n}\n")
        self.assertEqual((len(told), over), (1, []))
        self.assertEqual(self.shell(), ([], []))

    def test_a_long_comment_block_is_reported_when_its_file_moves(self):
        path = self.root / "src" / "b.rs"
        path.write_text(LONG, encoding="utf-8")
        self.assertEqual(len(self.shell()[1]), 1)
        self.assertEqual(self.shell(), ([], []))
        path.write_text(LONG + "fn b() {}\n", encoding="utf-8")
        self.assertEqual(len(self.shell()[1]), 1)

    def test_a_new_comment_is_held_to_one_line_an_old_one_to_three(self):
        path = self.root / "src" / "e.rs"
        path.write_text("// one\n// two\nfn main() {}\n", encoding="utf-8")
        self.assertIn("ADR 0124", self.shell()[1][0])
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)
        who = ["-c", "user.name=t", "-c", "user.email=t@t"]
        subprocess.run(["git", "-C", str(self.root), *who, "commit", "-qm", "a"], check=True)
        path.write_text("// one\n// two\nfn main() {}\nfn b() {}\n", encoding="utf-8")
        self.assertEqual(self.shell(), ([], []))
        path.write_text("// one\n// two\nfn main() {}\n// three\n\n// four\nfn b() {}\n", "utf-8")
        self.assertEqual(len(self.shell()[1]), 1)

    def test_the_checkout_a_command_goes_to_counts(self):
        elsewhere = self.root.parent / "elsewhere"
        elsewhere.mkdir()
        (self.root / "src" / "c.rs").write_text(UGLY, encoding="utf-8")
        self.assertEqual(self.shell("ls", cwd=elsewhere), ([], []))
        told, _ = self.shell(f"cd {self.root.as_posix()} && python fix.py", cwd=elsewhere)
        self.assertEqual(len(told), 1)

    def test_a_worktree_path_named_in_the_command_counts(self):
        tree = self.root / ".claude" / "worktrees" / "w"
        (tree / "src").mkdir(parents=True)
        (tree / "rust-toolchain.toml").write_text(TOOLCHAIN, encoding="utf-8")
        (tree / "Cargo.toml").write_text('edition = "2021"\n', encoding="utf-8")
        subprocess.run(["git", "init", "-q", str(tree)], check=True)
        (tree / "src" / "d.rs").write_text(UGLY, encoding="utf-8")
        elsewhere = self.root.parent
        told, _ = self.shell(f"python - < {tree.as_posix()}/fix.py", cwd=elsewhere)
        self.assertEqual(len(told), 1)


if __name__ == "__main__":
    unittest.main()
