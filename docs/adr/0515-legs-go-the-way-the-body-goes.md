# 0515 — Legs go the way the body goes

Status: accepted (2026-12-25)

Summary: A figure's hips and legs have a mix of clips of their own (`FigureFrame::legs`, `people::over_legs`): while a wind-up, a shove, a brace or a stagger is on a moving body its legs walk or run on, they turn to where the body goes and step backwards once that is behind it (`Gait`), and they hold still in a hit-stop; the chest faces as it did; a stagger comes in over 0.1 s, not 0.05

Changes: none

## Context

Every drawn body's joints were printed each frame over 90 s of a trawler match and a barque one,
eight seats each, and what jumped was counted.

- A move played on the whole body. Three wind-ups in four, half the shoves and two staggers in
  three are on a body going over 1 m/s: its running legs were put in a standing stance, feet up to
  0.77 m away in one frame, and slid under it.
- The walk and the run always stepped ahead. Of the time a body goes, it goes over 30 degrees off
  the way it faces for 58 in 100, as a seat keeps its eyes on another: the legs ran one way and the
  body slid the other.
- A stagger came in over 0.05 s: a head was thrown up to 0.8 m in one frame.

## Decision

1. **Two mixes.** `SeatFigure` keeps weights for the legs beside those of the whole
   (`Weights`). They are the same but in the four moves of `figure_moves::over_legs` over 0.4 m/s,
   where the legs keep the walk and the run. A standing body plants its feet for a shove as before,
   over 0.15 s.
2. **The legs turn** under the back to where the body goes, up to 75 degrees, over 0.35 s. Over
   115 degrees off its way ahead they turn to the opposite and the stride goes backwards, until
   that is under 97: square aside is always a stride ahead. With the change either side of 90
   degrees a seat could go aside on a stride backwards, feet planted and all wrong to the eye. A turn over 0.2 s threw feet over 0.4 m in a frame three times as often.
3. **The back keeps its own turn**: hips and all under them are taken from the legs' mix, and the
   lowest joint of the spine is turned to face as it did (`people::over_legs`). Palms land where
   they landed.
4. **A hit-stop holds the legs**, mix, turn and stride, as it holds the body.
5. A stagger comes in over 0.1 s, about the length of the hit-stop before it.

## Consequences

Over 90 s of five matches (trawler, barque, ferry, steamer, freighter), eight seats each:

| | Before | After |
|---|---|---|
| Feet moved over 0.4 m in a frame, in those four moves | 239 | 92 |
| Hips over 0.18 m | 190 | 0 |
| Heads over 0.4 m | 397 | 289 |
| A foot's slide on the deck, body backing (0.2 s or more on one course) | 101% | 77% |
| Body going aside | 107% | 97% |
| Aslant | 101% | 94% |
| Ahead | 85% | 85% |

- 100% is a foot that goes with the body. On a pace held for seconds it is 14 to 47%, whichever way
  the body goes, and a test holds it under 50% in eight directions.
- So in a fight, where a body changes its course several times a second, feet still slide: the legs
  now go the right way, but nothing holds a planted foot where it came down. That is the next thing.
- A median over ten frames read 36% in one trace and 98% in the next: judge a slide over hundreds.
