# 0124 — Comments: one line at most, and only where needed

Status: accepted (2026-12-13)

## Context

Since 2026-12-09 (`c7e4eff`, no ADR) every comment block is held to three lines by
`tools/comment_blocks.py`, in CI, the pre-commit hook and Claude Code's after-edit hook. The
rule is kept to the letter: no block over three lines anywhere. It did not make the code less
commented. Comment lines stayed at 0.11 of the code lines (25,515 for 242,422 before the rule,
29,459 for 277,972 on 2026-12-13), and the code added since ran at 0.13 to 0.14: about one
block every 14 lines of code, most of them a `///` on each item, field and variant saying what
its name says. A limit on a block's length was taken as that and nothing more. Comments parted
by a blank line passed as two blocks (58 places). `missing_docs`, on in five crates, asked for
a doc comment on every public item.

## Decision

1. A comment is one line at most, and is written only where the code cannot say it: why, a
   unit, a trap, a reference. None restates a name or the code under it; no item gets a doc
   comment for its own sake. `CLAUDE.md` says so under Rules.
2. `missing_docs` is dropped from `shell`, `sound`, `shoal_audio`, `shoal_jobs` and `shoal_net`.
3. The hooks hold new comments to one line now: `comment_blocks.py --new-max 1` holds a block
   touching a line added or changed since HEAD to one line, comments parted only by blank lines
   counted as one block (`claude_after_edit.py` against the working tree, the pre-commit hook
   against what is staged). Old blocks elsewhere in a file stay held to three, so a fix in a
   file does not demand its whole cleanup.
4. The old comments are cut to one line or removed, crate by crate, code untouched (checked
   by comparing each file with its comments stripped). Once none is left over one line,
   `comment_blocks.py` holds every block to one line, blank lines parting none, and `--new-max`
   goes.
5. Still exempt: `SAFETY:` comments (clippy's `undocumented_unsafe_blocks`), `# Safety` doc
   sections, fenced code in doc comments (doctests) and doc tables.

## Consequences

- Rustdoc pages show far less prose; what a public item does is read from its name, its
  types and its code.
- A comment line wider than 100 columns counts as two, so a one-line comment fits in 100.
- Until step 4 ends, a session touching an old multi-line block must cut it to one line.
- The cleanup touches most files once; branches open meanwhile meet conflicts in comments only.
