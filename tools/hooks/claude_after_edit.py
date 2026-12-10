#!/usr/bin/env python3
"""Claude Code's hook after an Edit or Write (.claude/settings.json): what CI holds a file to.

A .rs file is put through rustfmt in place (one file through stdin, as the pre-commit hook does,
so no `mod` is followed), and Claude is told it changed. A .rs or .wgsl file with a comment block
over 3 lines is reported on stderr with exit 2, which Claude Code hands back to Claude. Code that
does not parse yet (an edit of several steps) is left alone: cargo will say so.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from comment_blocks import blocks

MAX_LINES = 3


def checkout_root(path):
    """The clone or worktree the file is in: the folder holding rust-toolchain.toml."""
    for folder in path.parents:
        if (folder / "rust-toolchain.toml").is_file():
            return folder
    return None


def edition(root):
    for line in (root / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        if line.startswith("edition = "):
            return line.split('"')[1]
    return "2021"


def rustfmt(path, root, text):
    """The text as rustfmt writes it, or None if rustfmt cannot (it does not parse)."""
    env = dict(os.environ)
    env["PATH"] = str(Path.home() / ".cargo" / "bin") + os.pathsep + env.get("PATH", "")
    try:
        run = subprocess.run(
            ["rustfmt", "--edition", edition(root), "--emit", "stdout"],
            input=text.encode("utf-8"),
            capture_output=True,
            check=False,
            cwd=root,
            env=env,
            timeout=60,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if run.returncode != 0:
        return None
    return run.stdout.decode("utf-8").replace("\r\n", "\n")


def main():
    event = json.load(sys.stdin)
    name = (event.get("tool_input") or {}).get("file_path")
    if not name:
        return 0
    path = Path(name).resolve()
    if path.suffix not in (".rs", ".wgsl") or not path.is_file():
        return 0
    root = checkout_root(path)
    if root is None or "vendor" in path.relative_to(root).parts:
        return 0
    raw = path.read_bytes().decode("utf-8", errors="replace")
    text = raw.replace("\r\n", "\n")
    told = []
    if path.suffix == ".rs":
        formatted = rustfmt(path, root, text)
        if formatted is not None and formatted != text:
            newline = "\r\n" if "\r\n" in raw else "\n"
            path.write_bytes(formatted.replace("\n", newline).encode("utf-8"))
            text = formatted
            told.append(f"rustfmt reformatted {name}: read it again before the next Edit.")
    over = [(line, size) for line, size in blocks(text, 100) if size > MAX_LINES]
    if over:
        for line, size in over:
            print(
                f"{name}:{line}: comment block of {size} lines (CI allows {MAX_LINES})",
                file=sys.stderr,
            )
        if told:
            print(" ".join(told), file=sys.stderr)
        return 2
    if told:
        context = {"hookEventName": "PostToolUse", "additionalContext": " ".join(told)}
        print(json.dumps({"hookSpecificOutput": context}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
