# 0121 — Recorded runs, frame by frame, and trailers cut from them

Status: accepted (2026-12-12)

## Context

The owner asked for trailers. The game had stills (`shot`, `--grab`) but no way to film: a
playtest runs by the wall clock, the match steps on its own thread by the wall clock (ADR 0007),
and saving a 1080p frame costs more than a frame, so frames saved as the game runs would come
unevenly spaced and the match would stutter through them. No video tool was in the repository
or on the machine.

## Decision

1. `--record DIR` (dev build): every frame is the same length of the run's own clock (`--fps`,
   30 unless said); `shoal_app`'s `AppConfig::fixed_frame` makes `Ctx::time` the frames' sum.
   `game/client/src/record.rs` holds that clock (`record::now`, the wall's in any other run);
   the match thread steps by it, and a frame waits for the match to have stepped every tick due
   (`Ticking::catch_up`), so what is drawn is the same however slow the frame. No audio is made
   (its clock is the speakers'); the FPS counter is not drawn.
2. A playtest's script films: `rec NAME` / `rec off` save frames into `DIR/NAME/000001.png`… on
   four threads; `glide` eases the free eye to a place over seconds, `track SEAT` keeps it
   behind a seat, `pace` changes the match's pace mid-run (fast-forward between shots),
   `hud off` hides the overlay, `fov` sets the eye's field. `camera` and `glide` take points
   from where she floats, across the sea (she sails before she is holed).
3. `tools/trailer.py` cuts a trailer from an edit list (`scripts/trailers/*.json`): stretches of
   the shots with cuts, dissolves and fades, words in the menu's type, title cards in its
   wordmark, the game's own music and sounds (all CC0) under them, encoded by ffmpeg (H.264,
   AAC; `FFMPEG`, imageio-ffmpeg's or the PATH). The shots' scripts are `scripts/trailers/*.txt`.
4. Frames and films go to `trailers-out/` (not tracked): a trailer is remade from the scripts.

## Consequences

- A minute of 1080p footage takes about four minutes to record; the time between shots runs at
  `pace 10` to `20`.
- A recorded run is not bit-identical to an unrecorded one: the autopilot's look is eased by the
  frame's time. Two passes over the same match (`announce.txt`, `announce_b.txt`) agree on its
  course (her sinking, who falls when) within a second or so, enough to film one match twice.
- A `track` eye has no collision: on a heeling deck it can sit in a wall; such stretches are cut.
