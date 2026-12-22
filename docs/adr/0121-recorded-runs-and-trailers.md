# 0121 — Recorded runs, frame by frame, and trailers cut from them

Status: accepted (2026-12-12); revised by 0132, 0143, 0179, 0344

Summary: Recorded runs and trailers: `--record DIR` films a playtest frame by frame on a clock of its own (`shoal_app`'s `fixed_frame`, `record::now`; the match stepped to each frame), its script's `rec NAME`, `glide`, `track`, `pace`, `hud off` and `fov` shooting it; `tools/trailer.py` cuts trailers from `scripts/trailers/*.json` with the game's own music, ffmpeg encoding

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
2. A playtest's script films: `rec NAME` / `rec off` save frames into `DIR/NAME/000001.jpg`…
   (JPEG at 95, a tenth of a PNG) on four threads; `glide` eases the free eye to a place over
   seconds, `track SEAT [BACK] [UP]` keeps it behind a seat (a BACK below 0: before it, looking
   back), `pace` changes the match's pace mid-run (fast-forward between shots), `hud off` hides
   the overlay, `fov` sets the eye's field. `camera` and `glide` take points from where she
   floats, across the sea (she sails before she is holed). `put SEAT X Y Z` drops a seat at a
   point of piece 0 to stage a shot; like `give` (ADR 0112) it leaves the match unrecorded.
3. A replay is filmed as it plays (`--replay FILE --at T --record DIR`): the same match, shot
   from as many eyes as needed. Its script is timed by `wait` (an `at` there waits for the
   replay's end), and it keeps its own pace, so slow motion is a higher `--fps` played at 30.
   `scripts/trailers/epic/` holds the replay and the shots of the one-minute trailer cut to
   Emma_MA's CC0 "Generic trailer music" (`scripts/trailers/music/`), with no words but its
   last card.
4. `tools/trailer.py` cuts a trailer from an edit list (`scripts/trailers/*.json`): stretches of
   the shots with cuts, dissolves and fades, words in the menu's type, title cards in its
   wordmark, the game's own music and sounds (all CC0) under them, encoded by ffmpeg (H.264,
   AAC; `FFMPEG`, imageio-ffmpeg's or the PATH). The shots' scripts are `scripts/trailers/*.txt`.
5. Frames and films go to `trailers-out/` (not tracked): a trailer is remade from the scripts.

## Consequences

- A minute of 1080p footage takes about four minutes to record; the time between shots runs at
  `pace 10` to `20`.
- A recorded run is not bit-identical to an unrecorded one: the autopilot's look is eased by the
  frame's time. Two passes over the same match (`announce.txt`, `announce_b.txt`) agree on its
  course (her sinking, who falls when) within a second or so, enough to film one match twice.
- A free eye has no collision: on a heeling deck it can sit in a wall; such stretches are cut.
  Inside her rooms a free eye draws no people; the seats' own eyes do, so indoor shots are
  first-person.
- A replay stops loading once her data changes (its hash): `titanic_16.replay` records what was
  shot; filming it again takes a new match on the new data.
- Bots never crowd her stairs on their own (they make for the stern early), so the staircase
  shot is staged with `put`.
