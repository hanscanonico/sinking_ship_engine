#!/usr/bin/env python3
"""Claude Code's hook after an edit (.claude/settings.json): what CI holds a file to (ADR 0119).

A .rs file is put through rustfmt in place (one file through stdin, as the pre-commit hook does,
so no `mod` is followed), and Claude is told it changed. A .rs or .wgsl file with a comment block
over 3 lines, or over 1 where it touches a line changed since HEAD (ADR 0124), is reported on
stderr with exit 2, which Claude Code hands back to Claude. Code that does not parse yet (an edit
of several steps) is left alone: cargo will say so.

After an Edit, MultiEdit or Write, the file it wrote. After a Bash or PowerShell command, every
.rs and .wgsl file git sees changed or new in the checkouts the command touched (where it ran,
where it `cd`s, any worktree path it names) whose size or time moved since this hook last saw it
(kept in the checkout's git dir, `claude-after-shell.json`): a file written by sed, a heredoc or
a script is held to the same as one written by Edit.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from claude_main_checkout_guard import CD, segments, to_path
from comment_blocks import added_lines, over

MAX_LINES = 3
NEW_MAX_LINES = 1
SUFFIXES = (".rs", ".wgsl")
STATE = "claude-after-shell.json"
WORKTREE_PATH = re.compile(
    r"""(?:(?:[A-Za-z]:)?[\\/][^\s'"`;|&<>]*?[\\/])?\.claude[\\/]worktrees[\\/][^\\/\s'"`;|&<>]+"""
)


def checkout_root(path):
    """The clone or worktree the file is in: the folder holding rust-toolchain.toml."""
    for folder in [path, *path.parents]:
        if (folder / "rust-toolchain.toml").is_file():
            return folder
    return None


def edition(root):
    for line in (root / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        if line.startswith("edition = "):
            return line.split('"')[1]
    return "2021"


def rustfmt(root, text):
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


def new_lines(root, path):
    """The lines of a file added or changed since HEAD: every line of one git does not track."""
    rel = str(path.resolve().relative_to(root.resolve()))
    if git(root, "ls-files", "--error-unmatch", "--", rel) is None:
        return set(range(1, path.read_bytes().count(b"\n") + 2))
    return added_lines(git(root, "diff", "HEAD", "-U0", "--", rel) or "")


def check(path, root, name):
    """A file formatted in place: (what to tell Claude, the comment blocks over the limit)."""
    raw = path.read_bytes().decode("utf-8", errors="replace")
    text = raw.replace("\r\n", "\n")
    told = []
    if path.suffix == ".rs":
        formatted = rustfmt(root, text)
        if formatted is not None and formatted != text:
            newline = "\r\n" if "\r\n" in raw else "\n"
            path.write_bytes(formatted.replace("\n", newline).encode("utf-8"))
            text = formatted
            told.append(f"rustfmt reformatted {name}: read it again before the next Edit.")
    found = over(text, MAX_LINES, NEW_MAX_LINES, new_lines(root, path))
    said = [
        f"{name}:{line}: comment block of {size} lines (CI allows {MAX_LINES})"
        if limit == MAX_LINES
        else f"{name}:{line}: a new comment of {size} lines: one line at most, and only where "
        "the code cannot say it (ADR 0124)"
        for line, size, limit in found
    ]
    return told, said


def git(root, *args):
    run = subprocess.run(["git", "-C", str(root), *args], capture_output=True, check=False)
    return run.stdout.decode("utf-8", errors="replace") if run.returncode == 0 else None


def changed(root):
    """The .rs and .wgsl files git sees modified, added or untracked in a checkout."""
    said = git(
        root, "status", "--porcelain=v1", "-z", "--untracked-files=all", "--", "*.rs", "*.wgsl"
    )
    entries = iter((said or "").split("\0"))
    files = []
    for entry in entries:
        if len(entry) < 4:
            continue
        if entry[0] in "RC":
            next(entries, None)
        rel = entry[3:]
        if rel.endswith(SUFFIXES) and not rel.startswith("vendor/") and (root / rel).is_file():
            files.append(rel)
    return files


def roots_of(command, cwd, powershell):
    """The checkouts of this repository a shell command ran in, went to or names."""
    places = [Path(cwd)]
    try:
        parts = segments(command, powershell)
    except ValueError:
        parts = []
    here = Path(cwd)
    for words, _ in parts:
        if words and words[0].lower() in CD:
            dest = [a for a in words[1:] if not a.startswith("-")]
            here = to_path(dest[0], here) if dest else Path.home()
            places.append(here)
        elif words and words[0] == "git" and "-C" in words[:-1]:
            places.append(to_path(words[words.index("-C") + 1], here))
    places += [to_path(m, cwd) for m in WORKTREE_PATH.findall(command)]
    roots = []
    for place in places:
        root = checkout_root(Path(os.path.normpath(str(place))))
        if root is not None and root not in roots:
            roots.append(root)
    return roots


def stamp(path):
    info = path.stat()
    return [info.st_mtime_ns, info.st_size]


def after_shell(command, cwd, powershell):
    """Every changed file not seen since it last moved, checked: (told, over)."""
    told, over = [], []
    for root in roots_of(command, cwd, powershell):
        git_dir = git(root, "rev-parse", "--absolute-git-dir")
        if not git_dir:
            continue
        state_path = Path(git_dir.strip()) / STATE
        try:
            seen = json.loads(state_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            seen = {}
        now = {}
        for rel in changed(root):
            path = root / rel
            if seen.get(rel) != stamp(path):
                more, worse = check(path, root, str(path))
                told += more
                over += worse
            now[rel] = stamp(path)
        if now != seen:
            state_path.write_text(json.dumps(now), encoding="utf-8")
    return told, over


def main():
    event = json.load(sys.stdin)
    tool = event.get("tool_name", "")
    data = event.get("tool_input") or {}
    if tool in ("Bash", "PowerShell"):
        cwd = event.get("cwd") or os.getcwd()
        told, over = after_shell(data.get("command") or "", cwd, tool == "PowerShell")
    else:
        name = data.get("file_path")
        if not name:
            return 0
        path = Path(name).resolve()
        if path.suffix not in SUFFIXES or not path.is_file():
            return 0
        root = checkout_root(path.parent)
        if root is None or "vendor" in path.relative_to(root).parts:
            return 0
        told, over = check(path, root, name)
    if over:
        for line in over:
            print(line, file=sys.stderr)
        if told:
            print(" ".join(told), file=sys.stderr)
        return 2
    if told:
        context = {"hookEventName": "PostToolUse", "additionalContext": " ".join(told)}
        print(json.dumps({"hookSpecificOutput": context}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
