#!/usr/bin/env python3
"""Claude Code's hook before a shell command runs (.claude/settings.json, ADR 0582).

Refused, with the reason on stderr and exit 2:

- `gh pr merge N` unless every check of N has ended and passed, asked of GitHub as the command is
  about to run. `--auto` and `--admin` are held to the same: `--admin` would go
  past the protection of main. Checks still running pass where the command itself waits on them and
  merges only if they pass: `gh pr checks N --watch && gh pr merge N`,
  `if gh pr checks N; then gh pr merge N; fi`.
- `gh pr merge N` when N changes what a check outside CI judges (`OWED`) and its description says
  nothing of that check: neither its result nor why it was not run.
- `git reset --soft origin/main` (or --mixed): main moves under a worktree, and the commit made
  after it undoes what main gained.

A command holding `MERGE_OK=1` passes: for what the owner asked to have merged as it stands.

The command is read as text, not run: a merge inside a quoted script or a file is not seen.
"""

import json
import re
import shlex
import subprocess
import sys
from pathlib import Path

from claude_main_checkout_guard import strip_heredocs

ESCAPE = "MERGE_OK=1"
PASSED = {"SUCCESS", "SKIPPED", "NEUTRAL"}
KEYWORDS = {"if", "then", "else", "do", "{", "time", "command", "exec", "env"}
WITH_VALUE = {"-b", "--body", "-F", "--body-file", "-t", "--subject", "-A", "--author-email"}
WITH_VALUE |= {"--match-head-commit", "-R", "--repo"}
MAIN = {"main", "origin/main", "origin", "origin/HEAD"}
# Where a body meets her: what the contact probe judges.
CONTACTS = (
    "data/ships/",
    "game/sim/src/body_headroom.rs",
    "game/sim/src/body_hold.rs",
    "game/sim/src/hang_holds.rs",
    "game/sim/src/hazards.rs",
    "game/sim/src/movement.rs",
    "game/sim/src/obstacle_contacts.rs",
    "game/sim/src/prop_kind.rs",
    "game/sim/src/prop_stands.rs",
    "game/sim/src/prop_state.rs",
    "game/sim/src/rail_contacts.rs",
    "game/sim/src/surfaces.rs",
)
# The sim too: where seats stand late in a match is in the shots.
DRAWN = ("data/ships/", "game/drawing/src/", "game/sim/src/", "shoal/shoal_render/src/")
# What CI does not run: the check, the paths it judges, a word of it in the description, its page.
OWED = (
    ("contacts", CONTACTS, re.compile(r"contact|probe", re.I), "docs/tools/her-checks.md"),
    ("looks", DRAWN, re.compile(r"\blooks?\b|baseline", re.I), "docs/tools/looks.md"),
)


def commands(text, powershell=False):
    """The simple commands of a command line, each as (the operator before it, its words)."""
    lex = shlex.shlex(
        strip_heredocs(text).replace("\n", " ; "), posix=True, punctuation_chars=";&|()<>"
    )
    lex.whitespace_split = True
    lex.commenters = ""
    if powershell:
        lex.escape = ""
    out, before, words = [], "", []
    for token in lex:
        if token and all(c in ";&|()" for c in token):
            if words:
                out.append((before, words))
                before, words = token, []
            else:
                before = token
        else:
            words.append(token)
    if words:
        out.append((before, words))
    return out


def plain(words):
    """A command's words without the shell's keywords and the variables set before it."""
    while words and (words[0] in KEYWORDS or re.match(r"[A-Za-z_]\w*=", words[0])):
        words = words[1:]
    return words


def merged(words):
    """The pull request a `gh pr merge` names ("" if it names none); None for another command
    or another repository's."""
    if words[:3] != ["gh", "pr", "merge"] or {"-R", "--repo", "--help"} & set(words):
        return None
    rest = iter(words[3:])
    for word in rest:
        if word in WITH_VALUE:
            next(rest, None)
        elif word in ("<", ">", ">>", ">&", "&>"):
            break
        elif not word.startswith("-") and not word.isspace():
            return word
    return ""


def waits(parts, at, number):
    """Whether the merge at `at` runs only if `gh pr checks` of the same number passed."""
    before, words = parts[at]
    if words[0] == "then" and at and parts[at - 1][1][0] == "if":
        before = "&&"
    while before == "&&" and at:
        at -= 1
        before, words = parts[at]
        if plain(words)[:4] == ["gh", "pr", "checks", number]:
            return True
    return False


def ask(number):
    """The pull request as GitHub has it, or None if it cannot be asked."""
    fields = "number,statusCheckRollup,files,body"
    try:
        done = subprocess.run(
            ["gh", "pr", "view", number, "--json", fields],
            cwd=Path(__file__).resolve().parent,
            capture_output=True,
            check=False,
            timeout=20,
        )
        return json.loads(done.stdout) if done.returncode == 0 else None
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


def unmet(pull):
    """The checks not passed, each as "name: state"; a check run again counts by its last run."""
    last = {}
    for check in sorted(
        pull.get("statusCheckRollup") or [], key=lambda c: c.get("startedAt") or ""
    ):
        name = check.get("name") or check.get("context") or "?"
        state = check.get("conclusion") or check.get("state") or check.get("status") or "?"
        last[(check.get("workflowName"), name)] = f"{name}: {state}"
    if not last:
        return ["no check has started"]
    return [said for said in last.values() if said.rsplit(": ", 1)[1] not in PASSED]


def owed(pull):
    """The checks outside CI the change owes and its description does not name."""
    paths = [f["path"] for f in pull.get("files") or []]
    body = pull.get("body") or ""
    return [
        f"{name} ({page})"
        for name, judged, told, page in OWED
        if any(p.startswith(judged) for p in paths) and not told.search(body)
    ]


def merge_refusal(number, waited, asked):
    if not number or number.startswith("$"):
        return f"`gh pr merge {number}`: write the number itself, so its checks can be asked for"
    pull = asked(number)
    if pull is None:
        return f"GitHub did not say how the checks of {number} stand; try again"
    name = f"#{pull['number']}"
    left = [] if waited else unmet(pull)
    if left:
        return (
            f"{name} has not passed its checks ({'; '.join(left[:4])}"
            f"{f'; {len(left) - 4} more' if len(left) > 4 else ''}). Mend what failed; for what "
            f"still runs, `gh pr checks {pull['number']} --watch && gh pr merge {pull['number']} "
            "--merge` in the background"
        )
    silent = owed(pull)
    if silent:
        return (
            f"{name} changes what these checks judge and CI does not run them: "
            f"{', '.join(silent)}. Say in its description what each found, or `NAME: not run, "
            "because …` (`gh pr edit`)"
        )
    return None


def refusal(event, asked=ask):
    """Why the tool call in `event` is refused, or None."""
    text = (event.get("tool_input") or {}).get("command") or ""
    tool = event.get("tool_name", "")
    if tool not in ("Bash", "PowerShell") or ESCAPE in text:
        return None
    if not re.search(r"\bpr\s+merge\b|\breset\b", text):
        return None
    try:
        parts = commands(text, tool == "PowerShell")
    except ValueError:
        # Unbalanced quotes, an apostrophe in a comment: the lines that start with a merge.
        parts = [
            ("", ["gh", "pr", "merge", n])
            for n in re.findall(r"(?:^|[;&]\s*)gh pr merge\s+(\d+)", text, re.M)
        ]
    for at, (_, whole) in enumerate(parts):
        words = plain(whole)
        if words[:1] == ["git"] and "reset" in words:
            after = words[words.index("reset") + 1 :]
            if "--hard" not in after and "--" not in after and MAIN & set(after):
                return (
                    "a reset onto main keeps this worktree's files, so the next commit undoes "
                    "what main gained since. Squash onto the merge base: "
                    "`git reset --soft $(git merge-base HEAD origin/main)`"
                )
        number = merged(words)
        if number is not None:
            why = merge_refusal(number, waits(parts, at, number), asked)
            if why:
                return why
    return None


def main():
    sys.stderr.reconfigure(encoding="utf-8")
    why = refusal(json.load(sys.stdin))
    if why is None:
        return 0
    print(
        f"Refused by tools/hooks/claude_merge_guard.py (ADR 0582): {why}. If the owner asked for "
        f"this very thing, put {ESCAPE} in the shell command.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
