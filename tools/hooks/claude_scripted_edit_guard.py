#!/usr/bin/env python3
"""Claude Code's hook before a shell command runs (.claude/settings.json, ADR 0303).

The Rust and WGSL sources are changed with Edit or Write: rust-analyzer's diagnostics come back
after them, and an edit whose old text is not there says so before anything is written. Refused,
with the reason on stderr and exit 2: a shell command whose inline script (`python - <<EOF`,
`python -c "..."`, perl, node, ruby) writes a `.rs` or `.wgsl` file, and a shell redirect (`>`,
`>>`) into one. A script whose every write is to a path it spells out is judged by those paths; any
other (a helper that writes, a joined path) by whether a string in it is a source's path (or a list of them), not by
prose that mentions one. A copy under a scratch folder (`SCRATCH`), reached by its path or by a `cd`
before it, is no source. A command holding
`SCRIPTED_EDIT_OK=1` passes: for one change over many files (a rename) that Edit would take a call
a file for.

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
SOURCE = re.compile(r"[\w*/\\.}-]\.(?:rs|wgsl)(?![\w.])")
# A string of nothing but paths, or the end of one: 'game/a.rs', S+"/b.wgsl", f"{n}.rs", 'a.rs b.rs'.
PATHS = re.compile(r"['\"]\s*((?:[^\s'\"]*\.\w+\s+)*[^\s'\"]*\.\w+)\s*(?=['\"])")
REDIRECT_INTO = re.compile(r"(?<![<\d&])>{1,2}\s*['\"]?([^\s;&|'\"]+\.(?:rs|wgsl))(?![\w.])")
# Where copies and builds lie: the system's temporary folder, `target/`, `contacts-out/` and its like.
SCRATCH = re.compile(r"(?:^|/)(?:tmp|temp|scratchpad|target|[\w-]+-out)/", re.I)
CD = re.compile(r"(?:^|[;&(\n])\s*cd\s+(\"[^\"]*\"|'[^']*'|[^\s;&|()]+)")
RELATIVE = re.compile(r"(?![/\\~$]|[A-Za-z]:)(?!.*\.\.)")
SHELL_VARIABLE = re.compile(r"\$(?:\{(\w+)\}|(\w+))")
# A write whose file is a string or a name: `open(p, 'w')`, `Path("a.md").write_text(`.
PLACE = r"[rbuf]?(\"[^\"\n]*\"|'[^'\n]*'|[A-Za-z_]\w*)"
PLACED_WRITES = (
    re.compile(r"\bopen\(\s*" + PLACE + r"\s*,\s*(?:mode\s*=\s*)?['\"][wax]b?\+?['\"]"),
    re.compile(r"\bPath\(\s*" + PLACE + r"\s*\)\.write_(?:text|bytes)\("),
)


def scripts(command):
    """The inline programs a command line hands an interpreter (here-documents and -c strings),
    each with the command before it."""
    found = [(command[: m.start()], m.group(1)[1:-1]) for m in INLINE.finditer(command)]
    lines = command.split("\n")
    i = 0
    while i < len(lines):
        line, before = lines[i], lines[:i]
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
            found.append(("\n".join([*before, line[: match.start()]]), "\n".join(body)))
    return found


def written_places(script):
    """The files a script writes, if it spells out every one; None where one cannot be told."""
    places, opened = [], 0
    for pattern in PLACED_WRITES:
        for match in pattern.finditer(script):
            opened += 1
            place = match.group(1)
            if place[0] in "\"'":
                if "{" in place:
                    return None
                places.append(place[1:-1])
                continue
            name = re.escape(place)
            given = re.findall(rf"(?:^|;)[ \t]*{name}[ \t]*=(?!=)[ \t]*(?=(.*)$)", script, re.M)
            texts = [re.match(r"r?(\"[^\"{]*\"|'[^'{]*')\s*(?:[;#]|$)", g) for g in given]
            bound_elsewhere = re.search(
                rf"\b(?:for|as|import|def|lambda)\b[^\n:]*\b{name}\b", script
            )
            if not given or not all(texts) or bound_elsewhere:
                return None
            places.extend(t.group(1)[1:-1] for t in texts)
    others = re.findall(r"\bopen\([^)]*['\"][wax]b?\+?['\"]|\bwrite_(?:text|bytes)\(", script)
    if not opened or len(others) != opened or re.search(r"writeFileSync|File\.write", script):
        return None
    return places


def is_a_source(path, folder=""):
    """Whether `path`, written from `folder`, is a source of the game's."""
    whole = f"{folder}/{path}" if RELATIVE.match(path) else path
    return bool(SOURCE.search(path)) and not SCRATCH.search(whole.replace("\\", "/"))


def folder_after(before):
    """Where the shell stands after the command `before`, by the `cd`s it spells out; "" untold."""
    line, folder = without_heredoc_bodies(before), ""
    # A closed subshell's `cd` ends with it.
    while (shorter := re.sub(r"\([^()]*\)", "", line)) != line:
        line = shorter
    for target in CD.findall(line):
        to = spelt_out(target.strip("\"'"), before)
        folder = f"{folder}/{to}" if RELATIVE.match(to) else to
    return "" if ".." in folder else folder


def writes_a_source(script, folder):
    if not (WRITES.search(script) and SOURCE.search(script)):
        return False
    places = written_places(script)
    if places is None:
        places = [path for paths in PATHS.findall(script) for path in paths.split()]
        folder = ""
    if "chdir" in script:
        folder = ""
    return any(is_a_source(place, folder) for place in places)


def spelt_out(path, command):
    """`path` with the shell variables that `command` itself sets put in."""

    def value(match):
        name = match.group(1) or match.group(2)
        given = re.findall(rf"(?:^|[\s;&]){name}=(\"[^\"]*\"|'[^']*'|[^\s;&|]*)", command)
        return given[-1].strip("\"'") if given else match.group(0)

    return SHELL_VARIABLE.sub(value, path)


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
    for before, script in scripts(command):
        if writes_a_source(script, folder_after(before)):
            return "an inline script writing a .rs or .wgsl file"
    line = without_heredoc_bodies(command)
    for match in REDIRECT_INTO.finditer(line):
        target = match.group(1)
        if is_a_source(spelt_out(target, line), folder_after(line[: match.start()])):
            return f"a shell redirect into `{target}`"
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
