# 0145 — Blinks found by filming a replay

Status: accepted (2026-12-14)

Summary: Blinks found by filming a replay (`tools/flicker.py`): the replay filmed in chunks, a blink is where the frames either side of one to three frames agree and those frames leave them; the light's told from the eye's (the watched seat's facing zigzagging, logged every tick, else a shift that fits), a patch from edges shimmering; episodes with their time, kind, share, box, the seat's state, a close-up and a repro line; `--buffers` films each under `view grid` for the buffers that blink at its frames; `--against` an earlier report: each kind's seconds blinking before and now, the stretches gone and new; the playtest's state is the watched seat's in a replay

## Context

The owner saw everything blink as they moved in a match (ADR 0138, 0143). Finding it took
filming their replay by hand, a throwaway script to look for frames that jump and come back,
then the buffer grid (ADR 0136) at each moment, then the same again after the fix to count what
was left. None of it was kept, so the next blink starts from nothing, and a fix has no number to
show it worked.

## Decision

1. **`tools/flicker.py`** films a replay (`--record`, ADR 0121) in chunks of 30 s, a game run
   each opened `--at` the chunk's start, the HUD off, and reads the frames as they come. A
   **blink** is where the frames on either side of one to three frames agree (`--calm`, 6 grey
   levels on the frame shrunk to 320 px wide) and those frames leave them by more than `--jump`
   (14). A pan is not one, as the frames either side then differ, and an exposure easing is
   not one, as it never comes back. A frame counts once over 0.3 % of the picture blinks, and
   frames closer than 0.3 s make one episode.
2. **The light or the eye.** A blink is the eye's when the seat watched turned one way and
   back across it. The state is logged every tick while filming (`every`), and a watched
   seat's eye turns with its facing (`view.rs`). A bot's steering zigzags tick by tick, and a
   replay shows it as the whole picture flipping on alternate frames. Without the log, the
   pixels decide: it is the eye's when some shift of the blink frame fits the frame before far
   better than none, over the blinking pixels or the whole frame. The light's and the eye's
   are separate episodes, and `--buffers` looks only at the light's. The light's are a
   **patch** when a third of the blinking pixels survive a 3×3 erosion (a lamp, a room, a
   wall), else **edges shimmering**. The playtest's state is
   now the watched seat's in a replay, not always seat 0's.
3. Each episode is reported with its time, what it was (one frame, a flash of n, n frames over
   a time; brighter or darker), its peak share, its box, the seat's state then from the game's
   log, a close-up (before | blink | after | difference) and the line that opens the replay
   there under the grid. The run ends on `flicker: NONE` or `flicker: N episodes (P patches,
   worst X%; S edges shimmering; E of the eye)`. It exits 1 when there are any.
4. **`--buffers`** films each light episode again under `view grid` and reads each tile at the
   episode's own blink frames, timed by that run's log, since an eye zigzag nearby blinks
   every tile. It lists the buffers that blink there over the least share and over three
   times their usual. Depth or normals among them means what she shows moved, not the light.
5. **`--against OLD.json`** holds this run to an earlier report, kind by kind: the seconds of
   match blinking (counted in half-second stretches) before and now, and the stretches gone
   and new. Whole episodes are not paired, because a long one splits or joins from run to run
   when a single frame falls under the least share. This is the before and after of a fix.
6. `--frames DIR` reads frames already filmed, with no game. `--exe` films with another build,
   run from the checkout it was built in, for a replay made on older data.

## Consequences

- A playtest's `hud off` stops a replay hearing Space and Esc. The tool unpauses first and hides
  the HUD after, and the playtest's command table says so.

- A blink the owner reports is found, located and counted by one command, and a fix is shown by
  the count it removes.
- It reads only what a replay shows: a blink that depends on the window's size, or on the
  frame's length in play, may not come back in a recording (the recording is fixed at 30 frames
  a second, ADR 0143).
- The reading has tests on made-up frames (`tools/test_flicker.py`, run in CI with the looks
  tool's).
