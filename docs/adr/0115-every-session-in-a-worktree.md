# 0115 — Every session in a worktree, the main checkout guarded

Status: accepted (2026-12-12); revised by 0303

Summary: Every session in a worktree, the lead included; the main checkout stays on `main`, following origin/main; a PreToolUse hook (`tools/hooks/claude_main_checkout_guard.py`) refuses files written, branches made or switched to, commits and rebases there (`MAIN_CHECKOUT_OK=1` for what the owner asked)

## Context

The rule was that sub-agents work in worktrees of their own (CLAUDE.md, "Working with
sub-agents"; the owner's standing note of 2026-12-10, after strays such as `target-main/` and
`target-merge-tests.txt` were found in the main checkout). It said nothing of the lead session,
and it held by being remembered.

On 2026-12-12 a lead session asked to fix a graphic fault when the ship breaks ran
`git checkout -b fix/parted-pieces-whole` in the main checkout and appended a diagnostic test to
`game/client/src/sinking/tests.rs` there: the main checkout left `main`, with another session's
uncommitted work in it, under any other session that fast-forwards it or builds from it.

## Decision

1. Every session works in a worktree of its own, the lead session included:
   `git worktree add .claude/worktrees/NAME -b BRANCH origin/main` (or EnterWorktree). Its
   edits, branches, builds and outputs are all there.
2. The main checkout stays on `main` and only follows origin/main: fetch, `merge --ff-only`,
   `pull --ff-only`, `checkout main`, `checkout -- PATH`, worktrees added and removed, branches
   deleted.
3. A PreToolUse hook in `.claude/settings.json` (`tools/hooks/claude_main_checkout_guard.py`,
   on Bash, PowerShell, Edit, MultiEdit, Write and NotebookEdit) refuses, in the main checkout:
   a file written (by those tools, or by a shell's `>`, `>>`, tee, sed -i, cp, mv, touch, mkdir,
   Set-Content, Add-Content, Out-File, New-Item, Copy-Item, Move-Item); a branch made or switched
   to other than `main`; a commit, rebase, cherry-pick, revert, `am`, `apply`, `stash pop` or
   `apply`; a merge of anything but `main`. It tells Claude why and how to start a worktree.
4. A shell command holding `MAIN_CHECKOUT_OK=1` passes, for what the owner asked to have done in
   the main checkout (deleting strays, say). `.claude/settings.local.json` may be written there.
5. Its tests (`tools/test_main_checkout_guard.py`) run in CI and in `./play check`.

## Consequences

- A slip like the one above is refused before it lands, with the way out in the refusal.
- The hook reads a shell command as words (shlex), following `cd`, `Set-Location` and
  `git -C`; it does not run it. What a program or script writes is not seen, nor a command it
  cannot split (it then holds only the branch rule). A guard against a slip, not a sandbox.
- Builds in the main checkout (`cargo`, the looks, playtests) are not refused: a worktree builds
  its own `target/` from cold, and that cost is a choice of its own.
- About 0.4 s before each shell command or edit on Windows, almost all of it Python starting.
