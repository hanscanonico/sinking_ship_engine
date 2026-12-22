#!/usr/bin/env python3
"""The ADRs (ADR 0119): `python tools/adr.py find WORD...|next|check|renumber OLD [NEW]`.

find      the index's rows holding every WORD (any case; a WORD may be a number), each as
          number, date, status and decision: the index read for one part, not whole (ADR 0303)
next      the number for a new ADR: one past the highest any branch, remote or worktree of
          this repository holds, committed or not, or another worktree cites with its ADR
          still to be written, so sessions side by side do not collide
check     each number once (0055's pair excepted), each title its number, each ADR in the
          index once and each index link a file, each `ADR NNNN` in the repository an ADR
          (the index merges by union, ADR 0125: a row both sides changed comes out twice)
renumber  an ADR of this branch moved to NEW (by default `next`): its file, its title and
          every reference (bare numbers in docs/adr, `ADR OLD` and its file name elsewhere);
          run it before merging main into the branch, while OLD is still yours alone
"""

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ADRS = ROOT / "docs" / "adr"
INDEX = ADRS / "README.md"
FILE = re.compile(r"^(\d{4})-[^/\\]+\.md$")
SHARED = {"0055": 2}
# A number cited further than this past the last ADR is an example, not one a session took.
AHEAD = 20
MENTION = re.compile(r"\bADRs? \d{4}(?:(?:,| and| or|, and) \d{4})*")


def git(*args):
    run = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, check=False)
    return run.stdout.decode("utf-8", errors="replace") if run.returncode == 0 else ""


def adrs(folder=None):
    """{number: [file name, ...]} of the ADRs in a folder (this checkout's by default)."""
    folder = folder or ADRS
    found = {}
    for name in sorted(os.listdir(folder)) if folder.is_dir() else []:
        match = FILE.match(name)
        if match:
            found.setdefault(match.group(1), []).append(name)
    return found


def taken():
    """Every ADR number in use: committed on any ref, or on disk or cited in any worktree."""
    numbers = set(adrs())
    log = git("log", "--all", "--name-only", "--format=", "--", "docs/adr/")
    numbers.update(m.group(1) for m in re.finditer(r"docs/adr/(\d{4})-", log))
    listed = git("worktree", "list", "--porcelain").splitlines()
    trees = [Path(line[len("worktree ") :]) for line in listed if line.startswith("worktree ")]
    for tree in trees:
        numbers.update(adrs(tree / "docs" / "adr"))
    last = max(map(int, numbers), default=0)
    for tree in trees:
        # This checkout's own citations are of the ADR it is about to write.
        if tree.resolve() != ROOT.resolve():
            numbers.update(n for n in cited(tree) if last < int(n) <= last + AHEAD)
    return numbers


def cited(tree):
    """The ADR numbers a worktree's text files cite, tracked or new."""
    said = git("-C", str(tree), "grep", "-hoIE", "--untracked", "ADRs? [0-9]{4}", "--", ":!vendor")
    return set(re.findall(r"\d{4}", said))


def next_number():
    return "%04d" % (max(int(n) for n in taken()) + 1)


def text_files(pattern):
    """The repository's text files (tracked or new, not ignored) holding `pattern`: (path, text)."""
    said = git("grep", "-lzIE", "--untracked", pattern, "--", ".", ":!vendor")
    files = []
    for rel in sorted(set(said.split("\0")) - {""}):
        try:
            files.append((rel, (ROOT / rel).read_text(encoding="utf-8")))
        except (UnicodeDecodeError, OSError):
            continue
    return files


def find(words):
    """The index's rows holding every one of `words`: (number, date, status, decision)."""
    wanted = [w.lower() for w in words]
    found = []
    for line in INDEX.read_text(encoding="utf-8").splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        number = re.match(r"^\[(\d{4})\]", cells[0]) if cells else None
        if not number or len(cells) < 4 or not all(w in line.lower() for w in wanted):
            continue
        found.append((number.group(1), cells[2], cells[3], cells[1]))
    return found


def check():
    """What is wrong with the ADRs' numbers: a list of lines, empty if nothing."""
    found = adrs()
    wrong = []
    for number, names in found.items():
        if len(names) > SHARED.get(number, 1):
            wrong.append(f"ADR {number} is taken by {len(names)} files: {', '.join(names)}")
        for name in names:
            title = (ADRS / name).read_text(encoding="utf-8").split("\n", 1)[0]
            if not re.match(rf"^# (ADR )?{number}\b", title):
                wrong.append(f"docs/adr/{name}: its title does not start `# {number}`")
    index = INDEX.read_text(encoding="utf-8")
    rows = re.findall(r"^\| \[\d{4}\]\((\d{4}-[^)]+\.md)\)", index, re.MULTILINE)
    for name in sorted({name for name in rows if rows.count(name) > 1}):
        wrong.append(
            f"docs/adr/README.md has {rows.count(name)} rows for {name}: a merge kept both "
            "sides' (union, ADR 0125); make them one"
        )
    linked = set(re.findall(r"\]\((\d{4}-[^)]+\.md)\)", index))
    names = {name for group in found.values() for name in group}
    for name in sorted(names - linked):
        wrong.append(f"docs/adr/{name} has no line in docs/adr/README.md")
    for name in sorted(linked - names):
        wrong.append(f"docs/adr/README.md links {name}, which is not there")
    for rel, text in text_files(r"ADRs? [0-9]{4}"):
        for line_no, line in enumerate(text.splitlines(), 1):
            for mention in MENTION.finditer(line):
                for number in re.findall(r"\d{4}", mention.group(0)):
                    if number not in found:
                        wrong.append(f"{rel}:{line_no}: ADR {number} does not exist")
    return wrong


def renumber(old, new):
    """Every change renumbering ADR `old` to `new`, made; the files changed."""
    found = adrs()
    if len(found.get(old, [])) != 1:
        raise SystemExit(
            f"adr: {len(found.get(old, []))} ADRs numbered {old} here; renumber yours on its "
            "branch before merging main, while it is the only one"
        )
    if new in taken():
        raise SystemExit(f"adr: {new} is taken (`python tools/adr.py next` gives a free one)")
    old_name = found[old][0]
    new_name = new + old_name[len(old) :]
    bare = re.compile(rf"(?<![\d.]){old}(?!\d)")
    changed = []
    for rel, text in text_files(old):
        if rel.startswith("docs/adr/"):
            out = bare.sub(new, text)
        else:
            out = MENTION.sub(lambda m: bare.sub(new, m.group(0)), text)
            out = out.replace(old_name, new_name).replace(old_name[:-3], new_name[:-3])
        if out != text:
            (ROOT / rel).write_bytes(out.encode("utf-8"))
            changed.append(rel)
    if git("ls-files", f"docs/adr/{old_name}").strip():
        subprocess.run(
            ["git", "-C", str(ROOT), "mv", f"docs/adr/{old_name}", f"docs/adr/{new_name}"],
            check=True,
        )
    else:
        (ADRS / old_name).rename(ADRS / new_name)
    return [f"docs/adr/{old_name} -> docs/adr/{new_name}", *changed]


def main(arguments):
    sys.stdout.reconfigure(errors="replace")
    command = arguments[0] if arguments else ""
    if command == "find" and len(arguments) > 1:
        rows = find(arguments[1:])
        for number, date, status, decision in rows:
            print(f"{number}  {date}  [{status}]  {decision}")
        print(f"adr: {len(rows)} of the index's rows" if rows else "adr: no row holds every word")
        return 0 if rows else 1
    if command == "next" and len(arguments) == 1:
        print(next_number())
        return 0
    if command == "check" and len(arguments) == 1:
        wrong = check()
        for line in wrong:
            print(line)
        print("adr: FAILED" if wrong else "adr: OK")
        return 1 if wrong else 0
    if command == "renumber" and len(arguments) in (2, 3):
        old = arguments[1].zfill(4)
        new = arguments[2].zfill(4) if len(arguments) == 3 else next_number()
        for line in renumber(old, new):
            print(line)
        print(
            f"adr: {old} is now {new}; the index row moved with it, its place in the table did not"
        )
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
