# 0371 — A draft film skips ahead undrawn

Status: accepted (2026-12-23); extends 0318

Summary: On its way to a moment (`pace 4` or more, `hud off`, not saving), a `--draft` film steps the match and hears it but draws nothing; the first frame drawn after is a cut; the water session's clip took 82 and 123 s, not 178 and 201

Changes: extends 0318 (what a draft leaves out)

## Context

A clip of a change to the water is some 60 frames at 7 minutes into a match. Of the 80 s one took
(2026-12-23), 73 went to getting there at `pace 20`: 670 frames, each drawn whole for a window
nobody sees, after the 20 ticks it waits for. Batches of four such films held a session for ten
minutes at a time.

## Decision

1. A frame of a run with `--record --draft` is not drawn while its script has the match at 4 times
   its pace or more, the HUD off, and nothing to save (`Play::skips_ahead`). The match steps, the
   sound is mixed, and what is made off the frame (her torn body, the berg) is taken in as before.
2. The first frame drawn after is a cut (`Renderer::cut`): exposed for what it sees.
3. Films without `--draft`, trailers above all, are drawn as they were: their scripts save from
   the frame the fast-forward ends.

## Consequences

- The same script and build, beside other sessions' work, from the match made to the end: 82 and
  123 s, against 178 and 201 s drawn all the way.
- Two films by one script are as alike as before (2.4 levels apart, as drawn all the way), and the water is the
  same. What hangs or swings is settled where it was stepped through frames 20 ticks long: a
  door in the corridor filmed stands less open. So compare a draft with one that skipped too.
- What gathers over frames (foam, wakes, drops) starts at the first drawn: a second or two at
  `pace 1` before `rec`.
- The match's own ticks are what is left: 13,670 at 3 to 6 ms.
