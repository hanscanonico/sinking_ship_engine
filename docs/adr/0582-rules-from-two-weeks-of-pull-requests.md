# 0582 — Rules from two weeks of pull requests: a guard on merges, and questions for a diff

Status: accepted (2026-12-27); amended 2026-12-27

Summary: a hook refuses `gh pr merge` until every check has passed and the description tells of the contacts and looks the change owes, and refuses `git reset --soft origin/main` (`MERGE_OK=1`); main is protected on GitHub, its eleven `ci` checks required by name; what only judgement can hold is ten questions in `REVIEW.md`, asked of every diff before its pull request

Changes: extends 0115, 0303

## Context

431 pull requests were merged from 2026-12-13 to 2026-12-27. Their descriptions, their checks as they stood at the merge, CI's 20
failed runs and the sessions' own merge commands were read for what went wrong more than once.

- **Merged before the checks had passed: six** (#130, #157, #170, #227, #280, #541). #541 had two failed, and main stayed red until
  #542. The command printed how the checks stood and merged in the same breath; #227 used `--auto`, which waits for nothing where main
  is not protected, as it was not then.
- **A check CI does not run, not run and not told of.** #330 and #332 made props fall over; the contact probe, run only after both,
  had gone from 477 findings to 1,667 (#333). Looks gone stale on main from an earlier change were found by a later one (#294, #322).
- **A squash onto `origin/main`** after main had moved, which undoes what main gained: three times, once pushed.
- **The same faults in the code**, each in several places: `REVIEW.md` lists them with their pull requests.

## Decision

1. `tools/hooks/claude_merge_guard.py`, before each shell command, refuses:
   - `gh pr merge N` unless every check of N has ended and passed, asked of GitHub at that moment. Checks still running pass where the
     command merges only if they pass: `gh pr checks N --watch && gh pr merge N`.
   - `gh pr merge N` when N changes where a body meets her (contacts) or what is drawn (looks), and its description names no such check.
     "looks: not run, because …" is an answer: what is held is that it is told.
   - `git reset --soft origin/main`; `$(git merge-base HEAD origin/main)` is the way.
   `MERGE_OK=1` in the command passes, for what the owner asked for.
2. `REVIEW.md` holds what only judgement can: ten questions, each with the pull requests it comes from. `CLAUDE.md` points to it.
   A question a tool learns to answer leaves it for the tool.

## Not made a rule

- **Clippy without `dev` before each push.** It failed CI for #142, #466 and #541: three times in 431, about ten minutes each. Run
  before every push it would cost more than it saves. The guard keeps it off main, and `CLAUDE.md` now names the command.
- **ADR numbers taken twice** (three failed runs): 0387 holds a number from when it is asked for, and it has not happened since.
- **The soak told of in the description**: of the 48 latest changes to the sim or the bots five said nothing of it, and CI plays the quick one.

## Consequences

- Played over the 485 commands with a merge or a reset in those two weeks, the guard refuses all six early merges and the three resets.
  Of the last 222 pull requests, 25 would have been asked for a line more in their description.
- A merge asks GitHub once, a second or two; when GitHub does not answer, it is refused.
- A word in the description is all that is looked for, so "it looks better" passes for the looks. It is a guard against forgetting.
- The hook sees Claude Code's sessions only; GitHub holds the rest (below).

## Amendment, 2026-12-27: main is protected on GitHub

The owner had it turned on. A pull request merges into `main` once the eleven checks of `ci.yml` have passed: `deny`, `lint`, and the
tests' four parts on Linux and five on Windows. Force pushes to `main` and its deletion are refused.

- They are required by name: a job or part of `ci.yml` renamed, added or taken away is changed in the protection too, or every pull
  request waits for a check that never comes. Miri is not among them, as it runs only when its crate changes (ADR 0345).
- A branch need not hold the latest main: with several sessions merging, each merge would have the others run CI again.
- The owner's account may still pass it by (`gh pr merge --admin`), and every session here merges by that account: the hook
  holds `--admin` to the same checks.
