# 0124 — Comments: one line at most, and only where needed

Status: accepted (2026-12-13)

Summary: Comments one line at most, only where the code cannot say it (why, a unit, a trap); `missing_docs` dropped; every comment block held to one line by `comment_blocks.py` in CI and both hooks, blank lines parting none (`SAFETY:`, licence notices, doctests, tables exempt); the old comments cut, 29,512 lines to 13,860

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
3. While the old comments were cut, the hooks held only the comments on lines changed since HEAD
   to one line (`comment_blocks.py --new-max 1`, gone since), CI the rest to three.
4. The old comments were cut to one line or removed, code untouched: each file compared with its
   comments stripped, the one difference a trailing comma rustfmt put back on a variant in
   `net/src/room_client.rs`. Comment lines went from 29,512 to 13,860 (0.11 of the code lines to
   0.05). Since, `comment_blocks.py` holds every block to one line, comments parted only by
   blank lines counted as one, in CI, the pre-commit hook and `claude_after_edit.py`.
5. Exempt: `SAFETY:` comments (clippy's `undocumented_unsafe_blocks`), a licence's `Copyright`
   notice (fdlibm's in `exact_math.rs` asks to be kept word for word), `# Safety` doc sections,
   fenced code in doc comments (doctests) and doc tables.

## Consequences

- Rustdoc pages show far less prose; what a public item does is read from its name, its
  types and its code.
- A comment line wider than 100 columns counts as two, so a one-line comment fits in 100.
- rustfmt keeps a short enum's variants on one line each only while all carry a doc comment, so
  a few one-line docs stay to keep it so (`atlas.rs`, `wgsl.rs`, `drawing_reached.rs`).
- Branches open during the cleanup meet conflicts in comments only.
