#!/usr/bin/env python3
"""Claude Code's hook before a shell command runs (.claude/settings.json, ADR 0303).

The Rust and WGSL sources are changed with Edit or Write: rust-analyzer's diagnostics come back
after them, and an edit whose old text is not there says so before anything is written. Refused,
with the reason on stderr and exit 2: a shell command whose inline script (`python - <<EOF`,
`python -c "..."`, perl, node, ruby) writes a file and names a `.rs` or `.wgsl` one, and a shell
redirect (`>`, `>>`) into one. A command holding `SCRIPTED_EDIT_OK=1` passes: for one change
over many files (a rename) that Edit would take a call a file for.

The command is read as text, not run: a script kept in a file (`python tools/x.py`) is not seen.
"""

import json
import re
import sys

ESCAPE = "SCRIPTED_EDIT_OK=1"
INTERPRETERS = re.compile(r"(?:^|[\s;&|(/\\])(?:python3?|py|perl|node|ruby)(?:\.exe)?\b[^;&|]*$")
HEREDOC = re.compile(r"<<-?\s*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")
INLINE = re.compile(
    r"(?:^|[\s;&|(/\\])(?:python3?|py|perl|node|ruby)(?:\.exe)?\s+(?:-\w+\s+)*-[ce]\s+"
    r"(\"(?:[^\"\\]|\\.)*\"|'[^']*')"
)
WRITES = re.compile(
    r"\.write\(|\bwrite_(?:text|bytes)\(|\bopen\([^)]*['\"][wax]b?\+?['\"]|writeFileSync|File\.write"
)
SOURCE = re.compile(r"[\w*/\\.-]\.(?:rs|wgsl)\b")
REDIRECT_INTO = re.compile(r"(?<![<\d&])>{1,2}\s*['\"]?([^\s;&|'\"]+\.(?:rs|wgsl))\b")


def scripts(command):
    """The inline programs a command line hands an interpreter: here-documents and -c strings."""
    found = [m.group(1)[1:-1] for m in INLINE.finditer(command)]
    lines = command.split("\n")
    i = 0
    while i < len(lines):
        line = lines[i]
        match = HEREDOC.search(line)
        i += 1
        if not match:
            continue
        end, body = match.group(2), []
        while i < len(lines) and lines[i].strip() != end:
            body.append(lines[i])
            i += 1
        i += 1
        if INTERPRETERS.search(line[: match.start()]):
            found.append("\n".join(body))
    return found


def without_heredoc_bodies(command):
    out, ends = [], []
    for line in command.split("\n"):
        if ends:
            if line.strip() == ends[0]:
                ends.pop(0)
            continue
        out.append(line)
        ends.extend(m.group(2) for m in HEREDOC.finditer(line))
    return "\n".join(out)


def refusal(event):
    """Why the shell command in `event` is refused, or None."""
    if event.get("tool_name") not in ("Bash", "PowerShell"):
        return None
    command = (event.get("tool_input") or {}).get("command") or ""
    if ESCAPE in command:
        return None
    for script in scripts(command):
        if WRITES.search(script) and SOURCE.search(script):
            return "an inline script writing a .rs or .wgsl file"
    target = REDIRECT_INTO.search(without_heredoc_bodies(command))
    if target:
        return f"a shell redirect into `{target.group(1)}`"
    return None


def main():
    why = refusal(json.load(sys.stdin))
    if why is None:
        return 0
    print(
        f"Refused by tools/hooks/claude_scripted_edit_guard.py (ADR 0303): {why}. Change Rust "
        "and WGSL with Edit (Write for a new file): rust-analyzer's diagnostics come back after "
        "it, and a missed old text fails before anything is written. For one change over many "
        f"files (a rename), put {ESCAPE} in the shell command.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
