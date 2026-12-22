# 0008 — The match heard across its two threads

Status: accepted (2026-12-06); revised by 0060, 0176

Summary: The match heard across its two threads

## Context

The Unity game's MatchAudio plans each step's cues with CuePlanner on the step, and reads the
match every frame for the beds, the hums and the finder. Here the match steps on its own
thread (ADR 0007), CuePlanner (`game/drawing`) asks her `SinkSchedule`, which answers one
thread at a time, and Shoal's audio output (`AudioEngine`, a cpal stream) is not `Send`.

## Decision

- `game/client/src/audio.rs` is cut in two. `Hearing`, on the match thread, owns the
  CuePlanner (made at the first step, once the match has built the schedule) and is told of
  each step by `MatchLoop::step` with the two `Seen`s and the step's events. It also reads
  there what needs the schedule: her pose a second ago, and the piece of her each bonus lies
  along. It publishes the cues and those readings under a mutex held only to append and swap,
  dropping the oldest past 256 cues.
- `MatchAudio`, on the window thread, owns the output, the kit and the mix. Each frame it takes
  what was published, places each positional cue by the world matrix of its piece as drawn
  this frame, and moves the listener (the camera), the beds, the hums and the ping.
- The window thread reads only `ShipPose`s and snapshots (plain data), never the schedule.
- What MatchAudio reads off the sim is ported as pure functions into `game/sound`
  (`sound::readings`), which now depends on `sim` and `drawing` (both engine-free).
- The kit decodes on a thread of its own while the match is made; cues before it is in are
  dropped.

## Consequences

- A cue sounds at the next frame after its step, up to a frame late (~16 ms).
- The tests mix a bot match on the trawler offline (`MatchAudio::offline`, a `Mixer` pulled by
  hand): no device is opened.
- The kit's levels sum past full scale now and then (about 1 % of samples clip on the
  trawler's fast clock, mostly the sea, the rush and the wind together): the mixer clamps.
  A master level or a limiter is left to a later change.
