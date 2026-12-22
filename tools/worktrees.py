#!/usr/bin/env python3
"""The repository's worktrees, and those done with removed: `python tools/worktrees.py [prune [--yes] | remove NAME]`.

list (default)  each worktree: its branch, uncommitted files, commits not on origin/main, hours
                since git last touched it, and whether prune would take it
prune           what prune takes, shown; with --yes, removed (its folder, target/ included, and
                its branch). Taken: a worktree with nothing uncommitted whose branch (or detached
                HEAD) origin/main already holds, idle for --idle hours (default 2); and a folder
                in .claude/worktrees that is no worktree (what a removal or a stray output left),
                as idle. Never the main checkout, nor the one this runs in, nor one holding over
                200 MB of outputs git ignores (films, shots, soaks): look at them, move what is
                worth keeping, then remove it by name.
remove NAME     that one, by its folder's name, with its branch, however lately touched: for the
                session whose work it was, once merged. Refused with uncommitted files or commits
                not on origin/main. Files a program still holds (rust-analyzer: the proc macros'
                DLLs) are left for prune and the rest goes, where `git worktree remove` fails.

Each worktree builds its own target/ (4 to 9 GB); a session removes its own once its pull
request is merged (`git worktree remove`), and this sweeps up what was left (ADR 0125).
"""

import os
import shutil
import stat
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HOUR = 3600.0
# MB of outputs a sweep may take without asking: a session's shots and logs, not its films.
OUTPUTS = 200.0


def git(*args, cwd=None):
    run = subprocess.run(["git", *args], cwd=cwd or ROOT, capture_output=True, check=False)
    return run.stdout.decode("utf-8", errors="replace") if run.returncode == 0 else None


def main_checkout():
    common = git("rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(common.strip()).parent.resolve()


def worktrees():
    """Every worktree but the main checkout: [{path, branch, head}]."""
    found, entry = [], {}
    for line in (git("worktree", "list", "--porcelain") or "").splitlines() + [""]:
        if not line:
            if entry:
                found.append(entry)
            entry = {}
        elif line.startswith("worktree "):
            entry = {"path": Path(line[len("worktree ") :]).resolve(), "branch": None}
        elif line.startswith("HEAD "):
            entry["head"] = line[len("HEAD ") :]
        elif line.startswith("branch refs/heads/"):
            entry["branch"] = line[len("branch refs/heads/") :]
    main = main_checkout()
    return [w for w in found if w["path"] != main]


def idle_hours(path, now):
    """Hours since git last touched the worktree: its index, HEAD, or the folder itself."""
    git_dir = git("rev-parse", "--absolute-git-dir", cwd=path)
    places = [path] + ([Path(git_dir.strip()) / n for n in ("index", "HEAD")] if git_dir else [])
    times = [p.stat().st_mtime for p in places if p.exists()]
    return (now - max(times)) / HOUR if times else float("inf")


def megabytes(path):
    """What a file or folder holds, links not followed."""
    if path.is_file():
        return path.stat().st_size / 1e6
    total = 0
    for folder, _, names in os.walk(path):
        for name in names:
            try:
                total += os.lstat(os.path.join(folder, name)).st_size
            except OSError:
                continue
    return total / 1e6


def outputs(path, stray):
    """What a worktree holds that git ignores, its build left out: (MB, the largest's name)."""
    if stray:
        names = [p.name for p in path.iterdir()]
    else:
        said = git("--no-optional-locks", "status", "--porcelain", "--ignored", "-z", cwd=path)
        names = [e[3:].rstrip("/") for e in (said or "").split("\0") if e.startswith("!! ")]
    sizes = {name: megabytes(path / name) for name in names if name != "target"}
    return sum(sizes.values()), max(sizes, key=sizes.get, default="")


def outputs_reason(row):
    """Why a sweep that would take `row` leaves it for its outputs, or ""."""
    size, largest = outputs(row["path"], row["stray"])
    return (
        f"{size / 1000:.1f} GB of outputs ({largest}): look, then `remove`"
        if size > OUTPUTS
        else ""
    )


def survey(idle_limit, now=None):
    """Each worktree and stray folder, with what prune makes of it."""
    now = now or time.time()
    here = Path.cwd().resolve()
    rows = []
    for tree in worktrees():
        path = tree["path"]
        row = {"path": path, "branch": tree["branch"], "stray": False}
        if not path.is_dir():
            row.update(dirty=0, ahead=0, idle=float("inf"), why="missing (git worktree prune)")
            rows.append(row)
            continue
        row["idle"] = idle_hours(path, now)
        # Without optional locks, status leaves the index as it found it: its time is the idle clock.
        status = git("--no-optional-locks", "status", "--porcelain", cwd=path)
        row["dirty"] = len(status.splitlines()) if status is not None else -1
        ahead = git("rev-list", "--count", "origin/main.." + tree["head"])
        row["ahead"] = int(ahead) if ahead else -1
        row["why"] = keep_reason(row, idle_limit, here)
        rows.append(row)
    known = {r["path"] for r in rows}
    folder = main_checkout() / ".claude" / "worktrees"
    for path in sorted(folder.iterdir()) if folder.is_dir() else []:
        if path.is_dir() and path.resolve() not in known and not (path / ".git").exists():
            idle = (now - path.stat().st_mtime) / HOUR
            row = {"path": path.resolve(), "branch": None, "stray": True, "dirty": 0}
            row.update(ahead=0, idle=idle, why="" if idle >= idle_limit else "touched lately")
            rows.append(row)
    return rows


def keep_reason(row, idle_limit, here):
    """Why prune keeps a worktree, or "" if it takes it."""
    if row["path"] == here or row["path"] in here.parents:
        return "this session's"
    if row["dirty"]:
        return "uncommitted files" if row["dirty"] > 0 else "status unreadable"
    if row["ahead"]:
        return "commits not on origin/main" if row["ahead"] > 0 else "head unknown"
    if row["idle"] < idle_limit:
        return f"in use in the last {idle_limit:g} h"
    return ""


def delete(path):
    """Delete a folder, read-only files too; the files in it a program still holds, which stay."""
    held = []

    def again(function, at, _):
        try:
            os.chmod(at, stat.S_IWRITE)
            function(at)
        except OSError:
            if not os.path.isdir(at):
                held.append(at)

    shutil.rmtree(path, onexc=again)
    return held


def remove(row):
    """Remove a worktree or stray folder; a line saying what came of it."""
    path = row["path"]
    if not row["stray"]:
        if git("worktree", "remove", "--force", str(path)) is None:
            git("worktree", "prune")
        if row["branch"] and row["branch"] != "main":
            git("branch", "-D", row["branch"])
    held = delete(path) if path.exists() else []
    said = f"removed {path}" + (f" and branch {row['branch']}" if row["branch"] else "")
    if held:
        said += f"; {len(held)} files still held stay for prune ({Path(held[0]).name})"
    return said


def remove_named(name):
    """Remove one worktree by its folder's name; the exit code."""
    row = next((r for r in survey(0.0) if r["path"].name == name and not r["stray"]), None)
    if row is None:
        print(f"no worktree named {name}: python tools/worktrees.py lists them")
        return 1
    if row["why"]:
        print(f"kept {row['path']}: {row['why']}")
        return 1
    size, largest = outputs(row["path"], row["stray"])
    if size > OUTPUTS:
        print(f"with its outputs, {size / 1000:.1f} GB ({largest})")
    print(remove(row))
    return 0


def main(arguments):
    sys.stdout.reconfigure(errors="replace")
    if arguments[:1] == ["remove"] and len(arguments) == 2:
        git("fetch", "--quiet", "origin", "main")
        return remove_named(arguments[1])
    idle_limit = 2.0
    if "--idle" in arguments:
        at = arguments.index("--idle")
        idle_limit = float(arguments[at + 1])
        arguments = arguments[:at] + arguments[at + 2 :]
    command = arguments[0] if arguments else "list"
    if command not in ("list", "prune") or set(arguments[1:]) - {"--yes"}:
        print(__doc__)
        return 2
    git("fetch", "--quiet", "origin", "main")
    rows = survey(idle_limit)
    for row in rows:
        row["why"] = row["why"] or outputs_reason(row)
    for row in rows:
        mark = "prune" if not row["why"] else "keep "
        what = "stray folder" if row["stray"] else (row["branch"] or "(detached)")
        idle = "-" if row["idle"] == float("inf") else f"{row['idle']:.0f}h"
        print(f"{mark} {row['path'].name:28} {what:36} idle {idle:>5}  {row['why']}")
    taken = [row for row in rows if not row["why"]]
    if command == "prune" and "--yes" in arguments:
        for row in taken:
            print(remove(row))
    else:
        print(f"worktrees: {len(taken)} of {len(rows)} to prune (`prune --yes` removes them)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
