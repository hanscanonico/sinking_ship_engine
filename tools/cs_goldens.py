"""Moves a C# `*Goldens.cs` table (a `string[] Lines` of plain literals) to
`game/sim/tests/golden/<name>.txt`, one literal a line, unchanged (docs/port-plan.md: a
golden moves by script, never by hand).

    python tools/cs_goldens.py ../sinking_ship_unity/sim/Core.Tests/LinearSystemGoldens.cs linear_system
"""

import pathlib
import re
import sys

LITERAL = re.compile(r'^\s*"((?:[^"\\]|\\.)*)",?\s*$')
ESCAPES = {'\\"': '"', "\\\\": "\\", "\\n": "\n", "\\t": "\t"}


def unescape(text):
    return re.sub(r"\\.", lambda m: ESCAPES[m.group(0)], text)


def main(source, name):
    lines = []
    inside = False
    for raw in pathlib.Path(source).read_text(encoding="utf-8").splitlines():
        if "string[] Lines" in raw:
            inside = True
            continue
        if not inside:
            continue
        if raw.strip() == "};":
            break
        if raw.strip() in ("{", ""):
            continue
        match = LITERAL.match(raw)
        if not match:
            sys.exit(f"not a plain literal line: {raw!r}")
        lines.append(unescape(match.group(1)))
    target = (
        pathlib.Path(__file__).resolve().parent.parent / "game/sim/tests/golden" / f"{name}.txt"
    )
    target.write_text("".join(line + "\n" for line in lines), encoding="utf-8", newline="\n")
    print(f"{target}: {len(lines)} lines")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
