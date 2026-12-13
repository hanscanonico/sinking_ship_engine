#!/usr/bin/env python3
"""Lists comment blocks longer than --max lines in the tracked .rs and .wgsl files.

A block is a run of lines holding nothing but comments (`//`, `///`, `//!`, `/* */`); a line
wider than --width counts as the lines it would wrap to, so a one-line paragraph is caught.
Not counted: `# Safety` doc sections, blocks holding `SAFETY:` or a licence's `Copyright` notice,
fenced code in doc comments,
and markdown table rows in doc comments (a table parts the prose around it into blocks of their
own; the blank lines at its edges are not counted). Prints `path:line: N lines` per block; exits
1 if any. `--staged` checks what is staged of the staged files (the pre-commit hook).

`--new-max N` holds a block touching a line added since HEAD to N lines, comments parted only by
blank lines counted as one (ADR 0124: the hooks hold new comments to one line).
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path


def comment_lines(text):
    """For each line: its comment text if the line holds only comments, else None."""
    lines = text.split("\n")
    out = []
    depth = 0  # nesting of /* */
    in_str = None  # None, '"' or the closing of a raw string ('"' + hashes)
    for line in lines:
        code = False
        comment = []
        i, n = 0, len(line)
        while i < n:
            c = line[i]
            if depth:
                if line.startswith("*/", i):
                    depth -= 1
                    i += 2
                elif line.startswith("/*", i):
                    depth += 1
                    i += 2
                else:
                    i += 1
                comment.append(c)
                continue
            if in_str is not None:
                code = True
                if in_str == '"' and c == "\\":
                    i += 2
                elif line.startswith(in_str, i):
                    i += len(in_str)
                    in_str = None
                else:
                    i += 1
                continue
            if c.isspace():
                i += 1
            elif line.startswith("//", i):
                comment.append(line[i:])
                break
            elif line.startswith("/*", i):
                depth = 1
                comment.append("/*")
                i += 2
            elif c == '"':
                code, in_str = True, '"'
                i += 1
            elif c == "r" and (line.startswith('r"', i) or line.startswith("r#", i)):
                j = i + 1
                while j < n and line[j] == "#":
                    j += 1
                if j < n and line[j] == '"':
                    in_str = '"' + "#" * (j - i - 1)
                    i = j + 1
                else:
                    i += 1
                code = True
            elif c == "'":
                # A char literal ('x', '\n', '"') or a lifetime ('a).
                if line.startswith("\\", i + 1):
                    j = line.find("'", i + 3)
                    i = n if j < 0 else j + 1
                elif i + 2 < n and line[i + 2] == "'":
                    i += 3
                else:
                    i += 1
                code = True
            else:
                code = True
                i += 1
        out.append("".join(comment) if comment and not code else None)
    return out


def exempt(comment):
    """A `SAFETY:` comment, or a licence's notice (kept word for word, as it asks)."""
    return "SAFETY:" in comment or "Copyright" in comment


def blocks(text, width=100, join=False):
    """(first line, counted lines) per comment block; with `join`, blank lines part no block."""
    return [(first, size) for first, _, size in spans(text, width, join)]


def spans(text, width=100, join=False):
    """(first line, last line, counted lines) per comment block."""
    pieces, piece = [], []
    for number, (line, comment) in enumerate(zip(text.split("\n"), comment_lines(text)), 1):
        if comment is not None:
            piece.append((number, comment))
            continue
        if piece:
            pieces.append(piece)
            piece = []
        if not (join and not line.strip()):
            pieces.append(None)
    if piece:
        pieces.append(piece)
    found, run = [], []
    for piece in [*pieces, None]:
        safe = piece is not None and any(exempt(c) for _, c in piece)
        if piece is None or safe:
            if run:
                found.extend(counted(run, width))
            run = []
            if safe:
                found.extend(counted(piece, width))
        else:
            run += piece
    return found


def counted(run, width):
    """(first line, last line, counted lines) per block of a run of comment lines: one, or one per
    stretch of prose between tables."""
    if any(exempt(c) for _, c in run):
        return [(run[0][0], run[-1][0], 0)]
    found = []
    first, last, total, blank = run[0][0], run[0][0], 0, 0
    fenced = safety = after_table = False
    for number, comment in run:
        body = comment.lstrip("/!").strip()
        if body.startswith("```"):
            fenced = not fenced
            continue
        if fenced:
            continue
        if body.startswith("#"):
            safety = body.lstrip("#").strip().lower() == "safety"
        if safety:
            continue
        if comment.startswith(("///", "//!")) and body.startswith("|"):
            # A table row: the prose before it is a block of its own, its blank margin dropped.
            if total:
                found.append((first, last, total))
            total, blank, after_table = 0, 0, True
            continue
        if not body:
            if not after_table:
                blank += 1
                last = number
            continue
        if after_table:
            first, after_table = number, False
        total += blank + (max(1, -(-len(comment) // width)) if width else 1)
        blank, last = 0, number
    if not after_table:
        found.append((first, last, total + blank))
    return found


HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@", re.M)


def added_lines(diff):
    """The new side's line numbers a `git diff -U0` adds or changes."""
    lines = set()
    for m in HUNK.finditer(diff):
        start, count = int(m.group(1)), int(m.group(2) or 1)
        lines.update(range(start, start + count))
    return lines


def over(text, most, new_most=None, new_lines=(), width=100):
    """(first line, size, limit) per block over its limit: `most`, or `new_most` for a block
    touching `new_lines` (blank lines then part no block); ADR 0124."""
    found = [(first, last, size, most) for first, last, size in spans(text, width) if size > most]
    if new_most is not None:
        for first, last, size in spans(text, width, join=True):
            if size > new_most and any(n in new_lines for n in range(first, last + 1)):
                found = [b for b in found if not first <= b[0] <= last]
                found.append((first, last, size, new_most))
    return sorted((first, size, limit) for first, _, size, limit in found)


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, check=True).stdout


def tracked(paths, staged=False):
    """The tracked .rs and .wgsl files (or the staged ones) under `paths`, vendor/ left out."""
    kinds = ["--", "*.rs", "*.wgsl"]
    if staged:
        listed = git("diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z", *kinds)
    else:
        listed = git("ls-files", "-z", *kinds)
    names = listed.decode().split("\0")
    roots = [p.replace("\\", "/").rstrip("/") + "/" for p in paths or []]
    for name in sorted(filter(None, names)):
        if name.startswith("vendor/") or "/vendor/" in name:
            continue
        if roots and not any(name.startswith(r) or name + "/" == r for r in roots):
            continue
        yield name


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--max", type=int, default=3, help="longest block allowed (3)")
    parser.add_argument(
        "--width", type=int, default=100, help="a wider line counts as several (100; 0: off)"
    )
    parser.add_argument("--paths", nargs="*", help="only files under these folders")
    parser.add_argument(
        "--staged", action="store_true", help="the staged files, as staged (the pre-commit hook)"
    )
    parser.add_argument(
        "--new-max",
        type=int,
        help="longest block touching a line added since HEAD (staged, with --staged), blank lines "
        "parting none (ADR 0124)",
    )
    parser.add_argument(
        "--join", action="store_true", help="blank lines part no block (as --new-max counts)"
    )
    args = parser.parse_args()
    count = 0
    for name in tracked(args.paths, args.staged):
        if args.staged:
            text = git("show", f":{name}").decode("utf-8", errors="replace")
        else:
            text = Path(name).read_text(encoding="utf-8", errors="replace")
        new = set()
        if args.new_max is not None:
            diff = ["diff", "--cached"] if args.staged else ["diff", "HEAD"]
            new = added_lines(git(*diff, "-U0", "--", name).decode("utf-8", errors="replace"))
        if args.join:
            found = [(f, s, args.max) for f, s in blocks(text, args.width, True) if s > args.max]
        else:
            found = over(text, args.max, args.new_max, new, args.width)
        for line, size, limit in found:
            said = "" if limit == args.max else f" (a new comment: {limit} allowed)"
            print(f"{name}:{line}: {size} lines{said}")
            count += 1
    print(f"comment_blocks: {count} over their limit", file=sys.stderr)
    return 1 if count else 0


if __name__ == "__main__":
    sys.exit(main())
