#!/usr/bin/env python3
"""Claude Code's hook before a tool runs (.claude/settings.json): the main checkout stays on main.

Work is done in a worktree (`.claude/worktrees/NAME`, ADR 0115); the main checkout only follows
origin/main. Refused there, with the reason on stderr and exit 2 (Claude Code hands it back to
Claude): an Edit, Write or NotebookEdit of a file in it; a shell command that makes a branch or
switches to one other than main, commits, rebases, cherry-picks, reverts, applies a patch, pops a
stash or merges anything but main in it, or writes a file in it (`>`, `>>`, tee, sed -i, cp, mv,
touch, mkdir, Set-Content, Add-Content, Out-File, New-Item, Copy-Item, Move-Item). A command
holding `MAIN_CHECKOUT_OK=1` passes: for what the owner asked to have done in the main checkout.

A variable set in the command or the environment (`$TEMP`) is read as its value; a file under one
that is neither is let through, as where it lies is unknown.

The shell is read as words, not run: a command it cannot split (unbalanced quotes) is only held
to the branch rule, and what a script or a program writes is not seen. It is a guard against a
slip, not a sandbox.
"""

import json
import os
import re
import shlex
import sys
from pathlib import Path

ESCAPE = "MAIN_CHECKOUT_OK=1"
# Files of the main checkout a session may still write: its own, untracked settings.
EXEMPT = (".claude/settings.local.json",)
WORKTREES = ".claude/worktrees/"
REDIRECTS = {">", ">>", ">|", "&>", "&>>", ">&", "<", "<<", "<<<", "<&", "<>"}
NOT_FILES = {"/dev/null", "/dev/stdout", "/dev/stderr", "$null", "nul", "-"}
CD = {"cd", "chdir", "pushd", "set-location", "sl", "push-location"}
PS_SWITCHES = {
    "-force",
    "-recurse",
    "-append",
    "-nonewline",
    "-passthru",
    "-whatif",
    "-confirm",
    "-noclobber",
    "-container",
}
PS_WRITERS = {"set-content", "sc", "add-content", "ac", "out-file", "new-item", "ni", "md"}
PS_MOVERS = {"copy-item", "cpi", "copy", "move-item", "mi", "move"}
GIT_REFUSED = {
    "commit": "commits",
    "rebase": "rebases",
    "cherry-pick": "cherry-picks",
    "revert": "reverts",
    "am": "applies a patch",
    "apply": "applies a patch",
}


VARIABLE = re.compile(r"\$\{(\w+)\}|\$(?:env:)?(\w+)", re.I)


def expand(text, variables):
    """The variables in a word replaced by their values, where known."""

    def value(match):
        name = match.group(1) or match.group(2)
        return variables.get(name, os.environ.get(name, match.group(0)))

    return VARIABLE.sub(value, text)


def to_path(text, base, windows=os.name == "nt"):
    """A path as a shell wrote it, made absolute against `base` (Git Bash's /c/... on Windows)."""
    text = text.strip().strip("\"'")
    home = str(Path.home())
    for name in ("${HOME}", "$HOME", "$env:USERPROFILE", "$env:HOME"):
        text = text.replace(name, home)
    if text == "~" or text.startswith(("~/", "~\\")):
        text = home + text[1:]
    if windows:
        drive = re.match(r"^/([a-zA-Z])(?=/|$)", text)
        if drive:
            text = drive.group(1).upper() + ":" + (text[2:] or "/")
    path = Path(text)
    if not path.is_absolute():
        path = Path(base) / path
    return Path(os.path.normpath(str(path)))


def same(a, b):
    return os.path.normcase(os.path.normpath(str(a))) == os.path.normcase(os.path.normpath(str(b)))


def checkout_of(path):
    """The clone or worktree holding `path` (which need not exist), and its `.git`."""
    for folder in [Path(path), *Path(path).parents]:
        dot_git = folder / ".git"
        if dot_git.exists():
            return folder, dot_git
    return None, None


def main_root(start):
    """The main checkout of the repository `start` is in, from a worktree or the main one."""
    checkout, dot_git = checkout_of(Path(start).resolve())
    if checkout is None:
        return None
    if dot_git.is_dir():
        return checkout
    line = dot_git.read_text(encoding="utf-8").strip()
    if not line.startswith("gitdir:"):
        return None
    git_dir = to_path(line[len("gitdir:") :], checkout)
    common = git_dir / "commondir"
    if common.is_file():
        common_dir = to_path(common.read_text(encoding="utf-8").strip(), git_dir)
    else:
        common_dir = git_dir.parent.parent
    return common_dir.parent


def in_main(path, main):
    """Whether `path` lies in the main checkout itself, not in a worktree nested in it."""
    checkout, _ = checkout_of(path)
    if checkout is None or not same(checkout, main):
        return False
    rel = os.path.relpath(path, main).replace("\\", "/")
    # A worktree a command adds before it works there does not exist yet when the guard reads it.
    if os.path.normcase(rel).startswith(os.path.normcase(WORKTREES)):
        return False
    return not any(same(rel, exempt) for exempt in EXEMPT)


def strip_heredocs(command):
    """The command without the bodies of its here-documents and PowerShell here-strings."""
    command = re.sub(r"@'\r?\n.*?\r?\n'@", "''", command, flags=re.S)
    command = re.sub(r'@"\r?\n.*?\r?\n"@', "''", command, flags=re.S)
    out, ends = [], []
    for line in command.split("\n"):
        if ends:
            if line.strip() == ends[0]:
                ends.pop(0)
            continue
        out.append(line)
        ends.extend(re.findall(r"<<-?\s*['\"]?([A-Za-z_][A-Za-z0-9_]*)['\"]?", line))
    return "\n".join(out)


def segments(command, powershell):
    """The simple commands of a command line, each as (words, redirection targets)."""
    lex = shlex.shlex(
        strip_heredocs(command).replace("\n", " ; "), posix=True, punctuation_chars=";&|()<>"
    )
    lex.whitespace_split = True
    lex.commenters = ""
    if powershell:
        lex.escape = ""
    words, targets, out = [], [], []
    tokens = iter(list(lex))
    for token in tokens:
        if token in REDIRECTS:
            # The 2 of `2>&1` is a file descriptor, never a word of the command.
            if words and words[-1].isdigit():
                words.pop()
            target = next(tokens, "")
            if token[-1] == ">" and not (token == ">&" and target.isdigit()):
                targets.append(target)
        elif token and all(c in ";&|()" for c in token):
            out.append((words, targets))
            words, targets = [], []
        else:
            words.append(token)
    out.append((words, targets))
    return [(w, t) for w, t in out if w or t]


def git_refusal(args):
    """Why a git command run in the main checkout is refused there, or None."""
    sub, rest = (args[0], args[1:]) if args else ("", [])
    named = [a for a in rest if a == "-" or not a.startswith("-")]
    if sub == "checkout":
        if any(a in ("-b", "-B", "--orphan") for a in rest):
            return "`git checkout -b` makes a branch"
        if "--" in rest or not named or named[0] == "main":
            return None
        return f"`git checkout {named[0]}` switches the main checkout off main"
    if sub == "switch":
        if any(a in ("-c", "-C", "--create", "--force-create", "--orphan") for a in rest):
            return "`git switch -c` makes a branch"
        if any(a in ("-d", "--detach") for a in rest) or (named and named[0] != "main"):
            return f"`git switch {' '.join(rest)}` switches the main checkout off main"
        return None
    if sub in GIT_REFUSED:
        return f"`git {sub}` {GIT_REFUSED[sub]}"
    if sub == "stash" and named[:1] in (["pop"], ["apply"]):
        return f"`git stash {named[0]}` brings changes into it"
    if sub == "merge" and any(a not in ("main", "origin/main") for a in named):
        return f"`git merge {' '.join(named)}` merges more than main"
    return None


def git_dir_and_args(words, here):
    """The folder a git command runs in (`-C`) and its arguments from the subcommand on."""
    i = 1
    while i < len(words) and words[i].startswith("-"):
        if words[i] == "-C" and i + 1 < len(words):
            here = to_path(words[i + 1], here)
            i += 2
        elif words[i] in ("-c", "--git-dir", "--work-tree", "--namespace") and i + 1 < len(words):
            i += 2
        else:
            i += 1
    return here, words[i:]


def ps_args(args):
    """A PowerShell cmdlet's arguments: its named parameters' values, and its plain words."""
    named, plain, i = {}, [], 0
    while i < len(args):
        key = args[i].lower()
        if key.startswith("-"):
            if key in PS_SWITCHES or i + 1 >= len(args):
                i += 1
            else:
                named[key] = args[i + 1]
                i += 2
            continue
        plain.append(args[i])
        i += 1
    return named, plain


def written(name, args):
    """The files a command writes, by its words (cp/mv and their kin: the last one)."""
    plain = [a for a in args if not a.startswith("-")]
    if name == "tee" or name in ("touch", "mkdir"):
        return plain
    if name == "sed" and any(a.startswith("-i") or a == "--in-place" for a in args):
        has_script = any(
            a in ("-e", "-f") or a.startswith(("--expression", "--file")) for a in args
        )
        return plain if has_script else plain[1:]
    if name in ("cp", "mv", "install"):
        return plain[-1:] if len(plain) > 1 else []
    if name in PS_WRITERS:
        named, plain = ps_args(args)
        given = [named[k] for k in ("-path", "-filepath", "-literalpath") if k in named]
        return given[:1] or plain[:1]
    if name in PS_MOVERS:
        named, plain = ps_args(args)
        return [named["-destination"]] if "-destination" in named else plain[1:2]
    return []


def shell_refusal(command, cwd, main, powershell):
    """Why a shell command is refused, or None."""
    if ESCAPE in command:
        return None
    try:
        parts = segments(command, powershell)
    except ValueError:
        if in_main(Path(cwd), main) and re.search(
            r"git\s+(checkout\s+-[bB]\b|switch\s+(-c|-C|--create)\b|commit\b)", command
        ):
            return "a git command making a branch or a commit"
        return None
    here = Path(cwd)
    variables = {}

    def writes_in_main(target):
        target = expand(target, variables)
        if target.startswith("$"):
            return False
        return in_main(to_path(target, here), main)

    for words, targets in parts:
        words = [w for i, w in enumerate(words) if not (w == "export" and i == 0)]
        while words and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", words[0]):
            name, value = words[0].split("=", 1)
            variables[name] = expand(value, variables)
            words = words[1:]
        while words and words[0] in ("command", "time", "exec", "env", "sudo", "nohup"):
            words = words[1:]
        for target in targets:
            if target.lower() not in NOT_FILES and writes_in_main(target):
                return f"writing `{target}`"
        if not words:
            continue
        name = re.sub(r"\.exe$", "", os.path.basename(words[0].replace("\\", "/")).lower())
        args = words[1:]
        if name in CD:
            dest = [a for a in args if not a.startswith("-")]
            here = to_path(expand(dest[0], variables), here) if dest else Path.home()
            continue
        if name == "git":
            where, git_args = git_dir_and_args([expand(w, variables) for w in words], here)
            why = git_refusal(git_args)
            if why and in_main(where, main):
                return why
            continue
        for target in written(name, args):
            if writes_in_main(target):
                return f"`{name}` writing `{target}`"
    return None


def refusal(event, main):
    """Why the tool call in `event` is refused in the main checkout `main`, or None."""
    tool = event.get("tool_name", "")
    data = event.get("tool_input") or {}
    cwd = event.get("cwd") or os.getcwd()
    if tool in ("Edit", "MultiEdit", "Write", "NotebookEdit"):
        name = data.get("file_path") or data.get("notebook_path")
        if name and in_main(to_path(name, cwd), main):
            return f"{tool} of `{name}`"
        return None
    if tool in ("Bash", "PowerShell"):
        return shell_refusal(data.get("command") or "", cwd, main, tool == "PowerShell")
    return None


def main():
    event = json.load(sys.stdin)
    root = main_root(Path(__file__).resolve().parent)
    if root is None:
        return 0
    why = refusal(event, root)
    if why is None:
        return 0
    print(
        f"Refused by tools/hooks/claude_main_checkout_guard.py (ADR 0115): {why} in the main "
        f"checkout ({root}). It only follows origin/main; every session works in a worktree: "
        "`git worktree add .claude/worktrees/NAME -b BRANCH origin/main`, then cd there "
        "(or EnterWorktree). If the owner asked for this very thing in the main checkout, "
        f"put {ESCAPE} in the shell command.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
