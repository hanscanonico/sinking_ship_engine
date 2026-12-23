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

    def test_a_script_is_judged_by_the_files_it_writes(self):
        for command in (
            "python - <<'EOF'\np='notes.md'\ns=open(p,encoding='utf-8').read()\n"
            "s+='kept in movement.rs'\nopen(p,'w',encoding='utf-8',newline='\\n').write(s)\nEOF",
            "python - <<'EOF'\nfrom pathlib import Path\nPath('a.json').write_text('b.rs')\nEOF",
            "python - <<'EOF'\np='notes.md'; s=open(p,encoding='utf-8').read()\n"
            "s=s.replace('a.rs','b.rs')\nopen(p,'w').write(s)\nEOF",
            "cat >> game/sim/tests/chairs.rs.add <<'EOF'\nEOF",
        ):
            self.assertIsNone(shell(command), command)
        for command in (
            "python - <<'EOF'\np='notes.md'\nopen(p,'w').write('')\np='a.rs'\n"
            "open(p,'w').write('')\nEOF",
            "python - <<'EOF'\np='notes.md'; q=1; p='a.rs'; open(p,'w').write('')\nEOF",
            "python - <<'EOF'\np='a.md'; s=''\ndef put(p):\n    open(p,'w').write(s)\n"
            "put('a.rs')\nEOF",
            "python - <<'EOF'\np='notes' + ext; open(p,'w').write('a.rs')\nEOF",
            "python - <<'EOF'\nfor p in ('a.rs','b.rs'):\n    open(p,'w').write('')\nEOF",
            "python - <<'EOF'\nimport os\np=os.path.join('src','a.rs')\nopen(p,'w').write('')\nEOF",
            "python - <<'EOF'\nopen('a.md','w').write('')\nq.write_text('a.rs')\nEOF",
            "python - <<'EOF'\nn='a'\nopen(f'{n}.rs','w').write('')\nEOF",
        ):
            self.assertIsNotNone(shell(command), command)

    def test_a_script_whose_paths_cannot_be_told_is_judged_by_the_source_paths_in_it(self):
        helper = "def sub(p,a,b):\n    s=open(p).read()\n    open(p,'w').write(s.replace(a,b))\n"
        for command in (
            f"python - <<'EOF'\n{helper}sub('CLAUDE.md','x','kept in movement.rs, as `a.rs` is')\nEOF",
            "python - <<'EOF'\nS='C:/x/'\nopen(S+'told.md','w').write('see lens.rs')\nEOF",
            "python - <<'EOF'\np='tools/rework.py'; t='for p in ring: # as kit.rs has it'\n"
            "open(p,'w').write(t)\nEOF",
        ):
            self.assertIsNone(shell(command), command)
        for command in (
            f"python - <<'EOF'\n{helper}sub('CLAUDE.md','x','y')\nsub('game/a.rs','x','y')\nEOF",
            "python - <<'EOF'\nfor p in '''game/a.rs b.md\ngame/b.rs'''.split():\n"
            "    open(p,'w').write('')\nEOF",
            "python - <<'EOF'\nS='shoal/'\nopen(S+'src/a.wgsl','w').write('')\nEOF",
            "python - <<'EOF'\nimport glob\nfor p in glob.glob('game/**/*.rs'):\n"
            "    open(p,'w').write('')\nEOF",
        ):
            self.assertIsNotNone(shell(command), command)

    def test_a_copy_in_a_scratch_folder_is_no_source(self):
        show = "git show origin/main:game/sim/src/currents.rs > "
        for command in (
            show + "/tmp/old.rs",
            show + "contacts-out/turn/currents_old.rs",
            show + '"C:/Users/x/AppData/Local/Temp/claude/s/1/scratchpad/old.rs"',
            'S="C:/x/scratchpad"; ' + show + '"$S/old.rs"',
            "python - <<'EOF'\nopen('C:\\\\x\\\\Temp\\\\a.rs','w').write('')\nEOF",
        ):
            self.assertIsNone(shell(command), command)
        for command in (
            show + "game/sim/src/currents.rs",
            show + '"$S/old.rs"',
            "S=game/sim/src; " + show + "${S}/old.rs",
            show + "/tmp/old.rs; echo 'fn a() {}' >> game/sim/src/lib.rs",
        ):
            self.assertIsNotNone(shell(command), command)

    def test_a_cd_into_a_scratch_folder_is_followed(self):
        write = "python - <<'EOF'\np='src/bin/a.rs'\nopen(p,'w').write('')\nEOF"
        for command in (
            f"cd /c/Temp/claude/s/1/scratchpad/ask && {write}\ncd /c/game; ls",
            f'S="C:/x/scratchpad"; cd "$S"; cd ask; {write}',
            "cd /tmp/ask && cat > src/main.rs <<'EOF'\nfn main() {}\nEOF",
            "(cd /tmp/ask && echo 'fn a() {}' >> src/lib.rs)",
        ):
            self.assertIsNone(shell(command), command)
        for command in (
            f"cd /c/game && {write}",
            f"cd /tmp/ask; ls; cd /c/game; {write}",
            f"(cd /tmp/ask && ls); {write}",
            f"cd /tmp/../game; {write}",
            f"{write}\ncd /tmp/ask",
            "cd /tmp/ask && echo 'fn a() {}' >> /c/game/src/lib.rs",
            "cd /tmp/ask && python - <<'EOF'\nopen('../../game/a.rs','w').write('')\nEOF",
            "cd /tmp/ask && python - <<'EOF'\nopen(R+'game/a.rs','w').write('')\nEOF",
            "cd /tmp/ask && python - <<'EOF'\nimport os\nos.chdir(R)\nopen('a.rs','w').write('')\nEOF",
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
