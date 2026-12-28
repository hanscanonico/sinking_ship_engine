#!/usr/bin/env python3
"""The ADRs (ADR 0119): `python tools/adr.py find WORD...|list|next|check|renumber OLD [NEW]`.

find      the ADRs whose name, status, summary or changes hold every WORD (any case; a WORD
          may be a number), each as number, date, status and summary (ADR 0303); an ADR that
          says it revises or replaces one is told beside it, whether or not that one says so
list      every ADR so: the index, read from the ADRs themselves (ADR 0364)
next      the number for a new ADR: one past the highest any branch, remote or worktree of
          this repository holds, committed or not, or another worktree cites with its ADR
          still to be written, so sessions side by side do not collide. It is held for this
          worktree till its ADR is written, HELD hours at most: asked again, the same number,
          and the next one to every other worktree (ADR 0387)
check     each number once (0055's pair excepted), each title its number, each ADR with one
          dated `Status:` line and one `Summary:` line, each `ADR NNNN` in the repository an ADR
renumber  an ADR of this branch moved to NEW (by default `next`): its file, its title and
          every reference (bare numbers in docs/adr, `ADR OLD` and its file name elsewhere);
          run it before merging main into the branch, while OLD is still yours alone
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ADRS = ROOT / "docs" / "adr"
PAGE = ADRS / "README.md"
DATE = re.compile(r"\d{4}-\d\d-\d\d")
FILE = re.compile(r"^(\d{4})-[^/\\]+\.md$")
SHARED = {"0055": 2}
# A number cited further than this past the last ADR is an example, not one a session took.
AHEAD = 20
# How long a number asked for and not written is kept from the others.
HELD = 12
REVISES = re.compile(r"\b(?:revises|replaces|supersedes)\b((?:(?!\bextend|\brevised|\bamend|;).)*)")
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


def worktrees():
    listed = git("worktree", "list", "--porcelain").splitlines()
    return [Path(line[len("worktree ") :]) for line in listed if line.startswith("worktree ")]


def written():
    """Every number with an ADR: committed on any ref, or on disk in any worktree."""
    numbers = set(adrs())
    log = git("log", "--all", "--name-only", "--format=", "--", "docs/adr/")
    numbers.update(m.group(1) for m in re.finditer(r"docs/adr/(\d{4})-", log))
    for tree in worktrees():
        numbers.update(adrs(tree / "docs" / "adr"))
    return numbers


def taken():
    """Every ADR number in use: written, or cited in another worktree or held for it."""
    numbers = written()
    last = max(map(int, numbers), default=0)
    for tree in worktrees():
        # This checkout's own citations are of the ADR it is about to write.
        if tree.resolve() != ROOT.resolve():
            numbers.update(n for n in cited(tree) if last < int(n) <= last + AHEAD)
    return numbers | {n for n, tree in claims().items() if tree != str(ROOT)}


def claims_folder():
    """One for the repository, all its worktrees together: a file a number, its worktree in it."""
    return Path(git("rev-parse", "--path-format=absolute", "--git-common-dir").strip()) / "adr-held"


def claims():
    """{number: worktree} of the numbers given out, neither written nor too old since."""
    folder, found = claims_folder(), {}
    done = written() if folder.is_dir() else set()
    for file in sorted(folder.glob("[0-9]" * 4)):
        try:
            if file.name in done or time.time() - file.stat().st_mtime > HELD * 3600:
                file.unlink()
            else:
                found[file.name] = file.read_text(encoding="utf-8")
        except OSError:
            continue
    return found


def cited(tree):
    """The ADR numbers a worktree's text files cite, tracked or new."""
    said = git("-C", str(tree), "grep", "-hoIE", "--untracked", "ADRs? [0-9]{4}", "--", ":!vendor")
    return set(re.findall(r"\d{4}", said))


def next_number():
    """The number held for this worktree, or the first free one, held from now."""
    mine = [number for number, tree in claims().items() if tree == str(ROOT)]
    if mine:
        return mine[0]
    folder = claims_folder()
    folder.mkdir(exist_ok=True)
    number = max(map(int, taken()), default=0)
    while True:
        number += 1
        try:
            # Made only if it is not there: two asking at once cannot both have it.
            with open(folder / f"{number:04d}", "x", encoding="utf-8") as file:
                file.write(str(ROOT))
        except FileExistsError:
            continue
        return f"{number:04d}"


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


def page():
    return PAGE.read_text(encoding="utf-8") if PAGE.exists() else ""


def said(name, word):
    """The lines `WORD: ...` of an ADR's head, above its first section, without the word."""
    head = (ADRS / name).read_text(encoding="utf-8").split("\n## ", 1)[0]
    return re.findall(rf"^{word}: *(\S.*)$", head, re.MULTILINE)


def revisers():
    """{number: [the ADRs whose `Status:` or `Changes:` say they revise or replace it]}."""
    found = {}
    for number, names in adrs().items():
        for name in names:
            changes = "; ".join(said(name, "Status") + said(name, "Changes"))
            # What stands in brackets is which part, and may name others.
            changes = DATE.sub("", re.sub(r"\([^()]*\)", "", changes))
            for clause in REVISES.findall(changes):
                for old in re.findall(r"\b\d{4}\b", clause):
                    if number not in found.setdefault(old, []):
                        found[old].append(number)
    return found


def find(words):
    """The ADRs holding every one of `words`: (number, date, status, summary)."""
    wanted = [w.lower() for w in words]
    found = []
    later = revisers()
    for number, names in adrs().items():
        for name in names:
            status, summary, changes = (
                " ".join(said(name, word)) for word in ("Status", "Summary", "Changes")
            )
            if all(w in f"{name} {status} {summary} {changes}".lower() for w in wanted):
                date = DATE.search(status)
                since = (status.split("); ", 1)[1:] or ["accepted"])[0]
                unsaid = [n for n in later.get(number, []) if n not in since]
                if unsaid:
                    since += f"; revised by {', '.join(unsaid)}"
                found.append((number, date.group() if date else "undated", since, summary))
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
            status, summary = said(name, "Status"), said(name, "Summary")
            if len(status) != 1 or not DATE.search(status[0]):
                wrong.append(f"docs/adr/{name}: not one dated line `Status: accepted (DATE)`")
            if len(summary) != 1:
                wrong.append(f"docs/adr/{name}: {len(summary)} lines `Summary: ...`, not one")
    for row in re.findall(r"^\| \[\d{4}\]\(([^)]+)\)", page(), re.MULTILINE):
        wrong.append(
            f"docs/adr/README.md has a row for {row}: delete it, its words are the ADR's own "
            "lines `Status:`, `Summary:` and `Changes:` (ADR 0364)"
        )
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
    if (command == "find" and len(arguments) > 1) or arguments == ["list"]:
        rows = find(arguments[1:])
        for number, date, status, decision in rows:
            print(f"{number}  {date}  [{status}]  {decision}")
        print(f"adr: {len(rows)} ADRs" if rows else "adr: none holds every word")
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
        print(f"adr: {old} is now {new}")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
