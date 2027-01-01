# 0199 — A replay sought

Status: accepted (2026-12-18); revised by 0202, 0641

Summary: A replay sought: a timeline on its plate (a click is a moment), Left and Right ten seconds back and on while the eye is a seat's; the replay made again and stepped there as `--at` makes it, its pace, pause and eyes kept, the one before up until then

Changes: revised by 0202

## Context

A replay could be stood still, sped up to four times and left (ADR 0019, 0127), and opened
at a moment from the command line (`--replay FILE --at T`). In the game it only went forward:
to see again what happened ten seconds ago, the player left it and watched from its start;
to see the end of a five-minute match, they waited over a minute at its fastest.

## Decision

1. **Its plate has a timeline**: a line under the buttons, filled as far as the replay has
   gone. A click on it asks for that moment of the match; a click just past an end is that end.
2. **Left and Right step it ten seconds** back and on (the keyboard's arrows, a pad's), within
   its match, while the eye is a seat's. Flown free, they fly the eye as before; the timeline
   still seeks. The plate's hints say them only where they seek.
3. **A moment asked is the replay made again and stepped there**, as `--at` makes it: the one
   way a replay is put at a tick, back or on. Its pace, its pause, the seat in its eyes and a
   free eye are kept. The one before stays on screen until the new one is made, its clock
   saying "…"; one is asked at a time.
4. A view's switch cannot be bound to Left or Right, as it cannot to Space or Escape
   (`REPLAY_KEYS`).

## Consequences

- A seek costs every tick from the match's start, whichever way it goes: 0.6 to 0.8 s to the
  last minutes of a five-minute match of eight seats, and its first frame there is slow
  (250 ms seen). A long match of 64 seats will take seconds; the clock says "…" meanwhile.
  Stepping on from where it is, and keeping moments to go back to, would be the next step.
- The sound starts again at the moment sought, with nothing owed from before it.
- A script's `wait` counts the match's seconds: after a seek it has elapsed or will not
  (at the end). `until 03:59 20` waits on the plate's clock instead, and `--quit-after`
  counts the match's seconds too.
