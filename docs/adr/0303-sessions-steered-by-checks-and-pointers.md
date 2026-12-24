# 0303 — Sessions steered by checks and pointers, not by a long CLAUDE.md

Status: accepted (2026-12-21); revised by 0364; amended 2026-12-23, 2026-12-24

Summary: Sessions steered by checks and pointers: the main checkout's guard reads `2>&1` and a worktree not yet made rightly; a hook refuses inline scripts and redirects writing `.rs`/`.wgsl` (`SCRIPTED_EDIT_OK=1`); `adr.py find WORD...` reads the index for one part; a playtest logs each shot written or not; each tool's reference out of CLAUDE.md into `docs/tools/`; Pillow and numpy where `python -I` finds them

Changes: revises 0115 (the guard's reading of fds and new worktrees), 0119 (`adr.py find`)

## Context

A look back over two days of sessions (2026-12-19 and 2026-12-20) found the same costs again
and again:

- The main checkout's guard (ADR 0115) refused `git fetch -q origin && git merge --ff-only
  origin/main 2>&1 | tail -1`, the very command CLAUDE.md names for it, about eight times: its
  shell reader split `2>&1` into `2`, `>&`, `1` and kept the `2` as a word, so `merge` seemed to
  name a second branch. It refused, too, `git worktree add .claude/worktrees/x … && cd
  .claude/worktrees/x && mkdir …`: the worktree is not there yet when the guard reads the
  command, so its folder seemed the main checkout's.
- The long sessions changed Rust and WGSL far more often by `python - <<EOF … s.replace(…)`
  than by Edit. Their asserts on the old text failed and were run again, and no rust-analyzer
  diagnostics came back after them. CLAUDE.md asked for Edit only of sub-agents.
- The ADR index, 110 KB on one table, was read whole each time a session looked for the
  decisions on a part (64 to 91 KB a read), and the long sessions were summarised 20 times or
  more each.
- About 20 pictures a playtest was asked to `shot` were read and were not there: nothing said
  which shots a run had written.
- CLAUDE.md had grown to 263 lines, two thirds of them one tool's reference each, all of it in
  every turn of every session.
- Pillow was installed for the user only, so `python -I` (asked for on downloaded files) could
  not import it.

## Decision

1. The guard drops a number standing just before a redirect (the `2` of `2>&1`), and a path
   under `.claude/worktrees/` is a worktree's even before the folder exists.
2. A second PreToolUse hook, `tools/hooks/claude_scripted_edit_guard.py`, refuses a shell
   command whose inline script (`python - <<EOF`, `python -c`, perl, node, ruby) writes a file
   and names a `.rs` or `.wgsl` one, and a shell redirect into one. `SCRIPTED_EDIT_OK=1` passes
   one change over many files. CLAUDE.md's rule to change code with Edit is every session's.
3. `python tools/adr.py find WORD...` prints the index's rows holding every word: number, date,
   status and decision. CLAUDE.md points at it in place of reading the index whole.
4. A playtest logs each shot written (`shot`), each that failed or that no frame was drawn
   after (`shot failed`), and as it ends how many were written (`shots: N of M written`);
   `tools/log.py` counts a failed shot among its problems.
5. Each tool's reference moves out of CLAUDE.md to `docs/tools/` (playtest, looks, replays,
   soak, her checks, sound); CLAUDE.md keeps one line for each, led by when to read it.
6. On Windows, `scripts/setup.ps1` installs the Python tools' packages into Python's own
   folder (`python -s -m pip`), and the user's only if that is refused; numpy joins Pillow in
   `tools/requirements.txt`, as `tools/make_sounds.py` and the art tools need it.

## Amendment, 2026-12-23: the hook goes by the path written, not by a mention

Of 32 commands refused in five days, 13 changed no source: an old copy put beside a build to
compare (`git show ... > contacts-out/old.rs`), or notes and Python written through a helper or a
joined path, whose text mentions a `.rs` file. A script whose paths cannot be told is now refused
only if a string in it is a source's path or a list of them, and a file in a scratch folder (the system's temporary
one, `target/`, `*-out/`) is no source. Played over the 15,382 commands of those days, it lets
through those 13 and two older ones, none of them a change to a source, and refuses nothing it
did not before.

The hook follows a `cd` into a scratch folder too: a session's own scratch crate, edited from
inside it by a path it spells out, was refused as a source. Played over five days' 16,026
commands, that one alone passes that did not.

## Amendment, 2026-12-24: an empty Python block ends at once

`python - <<'EOF'` with nothing before `EOF` never ended: Git Bash gives it the null device,
Windows calls that a terminal, and Python 3.13's prompt then fails to read its size, prints
the error and tries again, about 2 MB a second. In five days four such commands ran to their
limit of 2 or 10 minutes, went on in the background, and three left 3.3 GB of logs.
`.claude/settings.json` sets `PYTHON_BASIC_REPL=1` for every command: the plain prompt reads the
end of the file and leaves, in 0.2 s.

## Amendment, 2026-12-24: numpy keeps to one thread

numpy's OpenBLAS reserves memory for a thread a core as it is imported, used or not: a script
held 627 MB (1,264 MB with scipy beside it), against 16 MB (42 MB) on one thread. With games,
soaks and rust-analyzers on, memory is what runs out first: that morning Claude Code stopped a
3,840-match run at a moment when 1.5 GB was left. `.claude/settings.json` sets
`OPENBLAS_NUM_THREADS=1` for every command. OpenBLAS shares only large matrix products among
threads, and no tool here makes one; Fourier transforms over 100 MB took the same time and gave
the same bytes. A script that needs large products sets its own number.

## Consequences

- The guard's tests and the new hook's run in CI with the other hooks' (`ci.yml`).
- A script that rewrites `.rs` files for a rename says `SCRIPTED_EDIT_OK=1`; a script kept in a
  file (`python tools/x.py`) is not read by the hook, as the main checkout's guard does not
  read one either.
- A run killed before its window closed writes no `shots` record; its `shot` records still say
  which pictures are there.
