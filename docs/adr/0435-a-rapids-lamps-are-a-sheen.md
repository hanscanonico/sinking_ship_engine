# 0435 — A rapid's lamps are a sheen, not chips

Status: accepted (2026-12-24); revised by 0440 (what its white patch at the post was); extended by 0506 (tighter in shoals); extended by 0522 (tight near the eye); extended by 0530 (near the eye its mirror goes at any look)

Summary: On deep water that rushes (0.3 to 1 m/s) a lamp's highlight is spread to a sheen (`RUSH_SHEEN` in `clear.wgsl`) and the frame's mirror fades wherever it is looked down on, cloudy or not: each ripple had thrown its own hard white fleck and its own scrap of cream wall, "confetti"; 28 of 32 blind, in the Titanic's corridor. Three changes to the shape of its waves lost first, one of them on those flecks

Changes: extends 0410 (what its mirror believes, looked down on), 0413 (its glints at a low look)

## Context

ADR 0428's halls changed where the corridor's flood runs. Judged alone on it, two reviewers gave
main's water 5.0 and 4.7 of ten. They named foam with no thickness, smooth humps, and a cut line at walls.

The humps were looked for first, by painting. The flood is level across the corridor within 2 to
5 cm; they are the ripples' own waves, gathered into swells half a metre to a metre wide. Three
builds changed them, and each was held to main by two blind reviewers:

| Build | Won |
|---|---|
| Swells calmed (6 a second), chop pushed half as hard again | 19 of 32 |
| Swells calmed (16), chop shorter and over twice as strong | 10 of 32: rows of like pyramids |
| Swells calmed (16), chop as on main | 9 of 32: flat bare water, strewn with flecks |

What both reviewers of the last chose by was the flecks, which main has too.

## Decision

- Painted apart, the white flecks were the lamps' own highlights, and the tan ones the screen's mirror,
  which meets the cream wall from one ripple and misses it from the next.
- Where deep water rushes, it is at least 0.42 rough to a lamp.
- There its mirror of the frame fades as cloudy water's does (ADR 0410), and for both from a lower
  look: from 0.15 to 0.45 of the look's cosine, for 0.3 to 0.6.
- The froth painted along a wall is broken finer. In the crevice by a door's post it was one white patch.

## How it was checked

- Blind, 16 pairs each to two reviewers, against main at 3326dbc4: 14 and 14. Realism 5.9 and 5.9, for 5.1
  and 5.3. Two reviewers are one model, so nearer one opinion than two.
- The build they saw also clouded water at walls. That moved under half a percent of the pixels of any
  frame compared, and was taken out before the merge.
- The squash court's fast water loses its flecks too; the tug's still water keeps its lamp's long reflection.
- The first of the four rounds held six pairs from the start of the corridor's film, three of them all but
  alike; the later ones take them from frame 25 on.

## Consequences

- A lamp hangs whole and alone on dark water near the eye in one shot (`ga` 2). It does on main too, but
  there glints round it told what it was: both reviewers marked it.
- The patch at the door's post is broken up and still to be seen, and so is the clear lip of water by the hand.
- The cost is not timed. It is a few sums a pixel, and two reads of noise where froth meets a wall.
- The three lost builds are on local branches only: `attempt/short-strong-chop`, `attempt/calm-swells`.
