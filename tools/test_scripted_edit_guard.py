#!/usr/bin/env python3
"""The scripted-edit guard hook: `python tools/test_scripted_edit_guard.py`."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "hooks"))
import claude_scripted_edit_guard as guard


def shell(command, tool="Bash"):
    return guard.refusal({"tool_name": tool, "tool_input": {"command": command}})


class ScriptedEdits(unittest.TestCase):
    def test_inline_scripts_writing_sources_are_refused(self):
        for command in (
            "export PATH=x && python - <<'EOF'\np='game/drawing/src/flood_pool.rs'\n"
            "s=open(p,encoding='utf-8').read()\nopen(p,'w',encoding='utf-8').write(s)\nEOF",
            "python3 <<EOF\nfrom pathlib import Path\n"
            "Path('shoal/shoal_render/src/shaders/clear.wgsl').write_text('x')\nEOF",
            "cd game && python -c \"open('src/a.rs','w').write('fn a() {}')\"",
            "cat > game/sim/src/new.rs <<'EOF'\nfn a() {}\nEOF",
            "echo 'fn b() {}' >> game/sim/src/lib.rs",
        ):
            self.assertIsNotNone(shell(command), command)

    def test_reading_and_other_files_pass(self):
        for command in (
            "python - <<'EOF'\nprint(open('game/sim/src/lib.rs').read()[:100])\nEOF",
            "python - <<'EOF'\nopen('out.json','w').write('{}')\nEOF",
            "python - <<'EOF'\nimport json\njson.dump({}, open('playtest-out/a.json','w'))\nEOF",
            "cat > playtest-out/walk.txt <<'EOF'\nshot a.png\nEOF",
            "cargo test -p sim 2>&1 | tail -5",
            "grep -n 'fn ' game/sim/src/lib.rs > notes.txt",
            "python tools/comment_blocks.py game/sim/src/lib.rs",
            "cat > notes.md <<'EOF'\nwrite to a.rs with Edit; open(p,'w')\nEOF",
        ):
            self.assertIsNone(shell(command), command)

    def test_a_rename_over_many_files_can_be_asked_for(self):
        command = "SCRIPTED_EDIT_OK=1 python - <<'EOF'\nopen('a.rs','w').write('')\nEOF"
        self.assertIsNone(shell(command))

    def test_only_shell_tools(self):
        self.assertIsNone(guard.refusal({"tool_name": "Edit", "tool_input": {"file_path": "a.rs"}}))


if __name__ == "__main__":
    unittest.main()
