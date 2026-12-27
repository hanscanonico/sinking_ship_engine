# 0101 — A replay watched at twice or four times its pace

Status: accepted (2026-12-11); revised by 0132; amended 2026-12-28

Summary: A replay watched at twice or four times its pace: the match thread's pace may change as it runs (`Ticking::set_pace`), and a replay's plate has a button that says it and steps through 1×, 2×, 4×

Changes: revises 0019 (a replay was stepped at 1× only)

## Context

ADR 0019 steps a replay on the match thread at 1×, with Pause and Back on its plate and
nothing else: "no seek bar, no speed ladder, no tick stepping". A match lasts five to twenty
minutes, and the moment a player wants to see again is rarely its first: they sat through
the rest.

The match thread already steps at any pace: a playtest's `--speed` sets it once, as the
thread is started.

## Decision

1. **The match thread's pace may change as it runs.** `Ticking` keeps a pace over the speed
   it was started at (`set_pace`, an atomic the thread reads when it asks for its next
   tick's time); the frame's blend between two ticks follows it. A tick too long for the
   pace asked delays the match as before: it never races to catch up.
2. **A replay's plate has a pace button**, beside Pause: it says the pace, "1×", and steps
   through `flow::REPLAY_PACES` (1, 2, 4) and back. `ReplayPress::Pace` to the flow, which
   keeps the choice and answers `Effect::PaceMatch`; a replay left, or another begun, is at
   its own pace again.
3. **No new words**: the button is a number, so the catalogues need nothing, and the keys'
   hint is as it was. No key steps the pace yet.

## Consequences

- Sounds follow the ticks, so a replay at 4× is heard at 4× its events (as a playtest at
  `--speed 4` is).
- A match whose ticks cost more than the pace asked leaves them (a crowd's, at 4×, on a
  slow machine) goes as fast as its ticks allow.
- Still left of ADR 0019's list: a seek bar, stepping by a tick, Home and End.
- Checked on a tug's replay with the playtest at `--speed 4` (120 ticks a second): 240 at
  2×, 480 at 4×, 120 again at 1×; the flow's presses are tested on the CPU.

## Amendment (2026-12-28): the data's paces are gone

`data/match/replay.json` still held the reference's six `speeds` and its `keyframe_every`, both
read and acted on by nobody: the paces are the code's (item 2), and a seek starts from what
ADR 0202 keeps. They are taken out; `keep_newest` stays, which the replays' store obeys.
