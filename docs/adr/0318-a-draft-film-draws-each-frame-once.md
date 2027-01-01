# 0318 — A draft film draws each frame once

Status: accepted (2026-12-22); extends 0121; extended by 0371, 0648

Summary: A draft film draws each frame once: `--draft` beside `--record DIR` (`Renderer::capture_live`, the history kept, as the window draws), not metered and averaged over 16 samples; clips in a fifth of the time, for seeing a change move; trailers and `flicker.py` stay on the averaged frames

Changes: extends 0121

## Context

`--record` (ADR 0121) saves each frame as a still is taken (ADR 0037): one draw to meter the
light, then 16 jittered ones averaged. That is right for a trailer. But most films are not
trailers: a session changing the water films the same few seconds after every edit, to see it
move. The sessions' transcripts of 2026-12-15 to 12-22 hold 215 such calls, 11 hours of waiting.

## Decision

1. `--draft`, beside `--record DIR`: a recorded frame is drawn once, by
   `Renderer::capture_live`, with the temporal history kept from the frame before, as the
   window draws it. The clock, the match and the water made for each frame are as in any
   recorded run.
2. It is asked for, not the default: the trailers and `tools/flicker.py` stay on the averaged
   frames they were made and tuned on.
3. A frame that also takes a `shot`, a photo or a bug report's picture is drawn in full.

## Consequences

- The same script on the Titanic (`pace 20` to 86 s, then two clips, 108 frames at 1600x900),
  one run after the other on a shared machine: the clips take 8.5 s and not 41.5 s, the run
  43 s and not 72 s. What is left of a frame, some 65 ms, is mostly the water made for it.
- A draft shows what a player sees, the history's faults with it: a fast drop is fainter than
  in the averaged frame, an edge in motion a little softer. A film is compared with one filmed
  the same way.
- The fast-forward before a clip is quicker at `pace 50`, the most there is, than at 20: 35 s
  for the same run. An `at` in it then falls up to 1.7 s late, so the pace is brought down
  before the first one that must be exact.
