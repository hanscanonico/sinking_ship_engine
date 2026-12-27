# 0574 — A frame of the match heard is its ears, her sources and the score

Status: accepted (2026-12-27)

Summary: The match's sound is a folder (`audio/`): `hearing` on the match thread, `arriving` (how a sound reaches the ears), `aboard` (what of her sounds on), `turns` (the score's moments) and `match_audio`, whose frame gives back what the score needs, `ForScore`; a refactor is held to `listen`'s WAV, byte for byte

## Context

`audio.rs` held both threads' halves, the bench's match and their tests, and
`MatchAudio::on_frame` was 247 lines: how each sound reaches the ears, which engine, fire, seam or
lift is loudest, the room's echo and the score's moments were read in one pass. What the score
needed was left in five fields of the match for `Audio` to pick up after.

## Decision

- **`Arriving`** is the ears this frame: which piece they are on, the rooms about them, how a
  sound comes to them, the loudest of several. Nothing else asks the rooms.
- **`Sources`** is where she sounds from, whatever becomes of her, and what of it is heard now.
- **`on_frame` returns `ForScore`**: the moments to mark, how dulled the ears are, a replay sought
  back. A frame's news is not kept in the match for another to clear.
- What the match thread read of a step is shared (`Arc`), not copied for each frame drawn.
- A change here that means to change nothing is held to `listen`: the same match renders to the
  same bytes, so its WAV before and after are compared with `cmp` (`docs/tools/sound.md`).

## Consequences

- The same sound: 150 s of the Titanic and 200 s of a fast freighter came out byte for byte.
