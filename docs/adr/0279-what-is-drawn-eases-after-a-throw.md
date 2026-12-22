# 0279 — What is drawn of a seat eases after a throw

Status: accepted (2026-12-20)

Summary: What is drawn of a seat eases after a throw: the eye and each figure keep their place as the sim moves a seat 10 cm to 1.5 m across its floor beyond its speed (`view::throw`), and ease after it in 0.15 s (`view::ThrowEase`, one with the step's). Her contacts stay whole or nothing: a deck's edge holding by less over a stair was tried and bared the next wall's corner

## Context

The sim holds a body out of her solids and out of other bodies by moving it there within the
tick. Mostly that is a slide nobody sees; sometimes it is a throw (ADR 0278): 20 cm and more
in a thirtieth of a second, 9 m/s and over, by no speed of the body's own. The soak counts 15
a match: bodies parting in a crush, a deck's edge beside a stairwell taking hold of a body
once it is too tall to crawl under it, a fall among her cargo, a swimmer at her hull. A
player sees each as their view jerked sideways, or as another seat blinking a step aside.

ADR 0271 and 0275 took the worst of them out of the sim, each by a rule of ours. The stairs
were tried the same way and not taken: a deck's edge holding a body by less while its head
comes up to it took the probe's thrown walks from 134 to 96 and raised its snags from 11 to
37 and its buzzes from 70 to 92. A wall holding by less than the wall beside it bares that
one's corner, and a body catches on it. Her contacts stay whole or nothing.

## Decision

- **A throw is told as the soak tells it**, from two ticks as the client sees them:
  `view::throw` is what a tick moved a seat across its floor beyond the nearer of the speed
  it had and the speed it has (`SeatSeen::vel`), in her piece's space; nought under 10 cm
  (a slide), over 1.5 m (a seat put elsewhere), across a piece or a frame, out, or carried
  by a scramble or a hit-stop (`SeatSeen::carried`). Its rise is not in it: a step is
  ADR 0269's.
- **What is drawn rides it** (`view::ThrowEase`): the eye and each seat's figure and head
  keep their place as the sim moves the seat, and ease after it with the step's time
  constant, 0.15 s, taken evenly over the frames that draw the tick. The step's ease and
  the throw's are one (`Ride`), of a height and of a vector.
- Only what is drawn: the sim, the bots, replays, the soak and its count are untouched, and
  what reads a seat's place (splashes, scuffs, cover, the wet line) keeps the sim's.

## Consequences

- Up the tug's wheelhouse stair off its middle, on the GPU: the feet are thrown 0.30 m in a
  tick under the forecastle deck's edge; the eye moves 0.053 m a tick at most and is there
  in half a second. In a match of bots what is drawn moves under a third as far in a frame
  as the throw moves the seat (a test holds it).
- For that half second the eye and the figure stand off the seat's place by what is left of
  the throw, 0.3 m at most on the way: where the body stood a tick before, so in no solid.
  A shove aimed in those frames is the sim's, from the seat's own place.
- One seat in thirty seconds of play is moved 10 cm or more so; under that nothing eases.
