# 0460 — Froth near the eye is drawn anew each frame

Status: accepted (2026-12-24)

Summary: TAA's filter and history halved the fine detail of churned foam: where froth covers her indoor water, is stirred or fast, faces the eye and lies within some 2.5 to 5 m (`CRISP_FOAM`, `CRISP_FACES`, `CRISP_FAR`, `CHURNED` in `clear.wgsl`), the reactive mask is whole and the resolve takes the pixel as drawn (`ANEW` in `taa.wgsl`), but not where an edge of depth crosses it (`ANEW_EDGE`); all else seen through writes 0.88 of its cover at most (`CALM_REACTIVE`); 25 of 32 blind at the film's own size

Changes: revises 0037 (what the reactive mask says, and what the resolve does with it)

## Context

Reviewers call her foam "soft", "smeared", "a picture laid on the surface" in every round. Some of that was not
the foam: the resolve filters each pixel with its neighbours and blends in a sixth of the last frame, found by
the camera's motion and not by the water's. With both off on water, its fine detail (a Laplacian's mean over a
window by the hands) went from 7 to 8 up to 12 to 17, and its bubbles showed.

## Decision

- Taken as drawn, a pixel moves with the frame's jitter, half a pixel at most. On a torrent it is not seen. On
  calm water it trembles, and on a crest's outline it is a flight of stairs: both keep the blend.
- A crest is told by depth: her water lays its own since ADR 0458.
- Undoing the jitter by a narrower filter was tried, a Gaussian and Catmull-Rom's: sharpness then goes with
  the jitter, 8 one frame and 15 the next.

## How it was judged

Blind, two new reviewers a round, 16 pairs each:

| | Pairs | Won |
|---|---|---|
| All churned water drawn anew | whole frames, shrunk to 41% | 17 of 32 |
| The same | windows at the film's own size | 19 of 32: froth like froth, dotted and stepped crests |
| Froth that faces the eye, not its edges | windows at the film's own size | 25 of 32 (15 and 10), realism 5.8 to 5.3 |

The windows came in after the first round, whose shrunk frames had lost what the change adds; the bar of 24
was set for them before they were seen. Calm water changes from frame to frame as it did (tug and court, to 0.01).

## Consequences

- Steep folds of foam show fine etched lines, which one reviewer took for wood grain.
- A change finer than two pixels is to be judged on windows, not on whole frames.
- No cost was measured, over the corridor's wave (1600x900, two runs each, alone, the order swapped): the resolve
  took 0.20 and 0.20 ms on average without it and 0.20 and 0.21 with it, the `clear` pass 6.97 and 5.56, then 6.35 and 5.87.
