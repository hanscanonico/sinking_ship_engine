# 0601 — A bot that paces is held

Status: accepted (2026-12-29); revises 0598 (what counts as getting nowhere)

Summary: `stuck` in the soak saw only bots that stood nearly still, so ADR 0598's "none in 1,000" was not so: 37 of 1,000 hard matches had a bot going to and fro within 1.5 m for 40 s, some for minutes; the soak now tells of them (`paces`), a bot within 2 m for 3 s counts as held, on its feet or swimming, and its causes are mended: a way through a room to its own deck is kept to, a stairwell's corner is no floor to cut across, cargo a rail holds is not dodged, a search that found none looks between the squares, a swimmer holds to a way out it has seen, swims round a dry stairwell, and lets be what it fell in short of

Changes: revises 0598 (the circle of `BotUnstick`), extends 0225 (a lane no square fits), extends 0059 (which cargo is dodged)

## Context

One of 24 hard matches on the freighter and the Titanic had a bot held in a niche on the Titanic's C
deck. Put there alone it never came out, sliding a metre up and down. Only a fight that held it still
had made the soak see it: `stuck` is under 0.5 m in 20 s. Asked instead for under 1.5 m in 40 s, the
soak told of bots in 37 of 1,000 hard matches as main had them, 55 times over, and of none in 500
normal ones: a hard bot thinks twice as often, and turns back at once.

Traced, one of each:

- **To a point on its own deck through a room** (six in ten). The way over the floor goes by the
  cabin, for it is shortest; in the cabin the route, which goes by zones, led out by the door it had
  come in by; outside, the way led in again.
- **Across a stairwell's corner.** A walk straight was looked at every 0.4 m, and stepped over the
  corner. On the stair another rule sends a bot back up to its head.
- **Out of the way of a crate that a stairwell's railing holds**: back down the stair it was climbing,
  each time it came near.
- **Behind chairs jammed in a doorway, or a crate slid into a stairwell.** A held bot shoves what is
  in its way (ADR 0598), but its circle was 0.7 m, and a metre of pacing passed for headway.
- **By a doorway of 0.84 m.** A body asks 0.76 m of a square, which leaves its middle a lane of 8 cm;
  the squares' middles are 12.5 cm apart at the finest, and none fell in it.
- **In the water, below a ledge seen from one stroke and hidden from the next.** Which ledges a
  swimmer can climb hangs on its own height in the water, and on what stands between, looked at anew
  every second tick. One swam to and fro over 60 cm along the ferry's side for 45 s; on one tilt of
  her, 24 of the places tried by her stern were such.
- **In the water, round a stairwell still dry.** On its own route a swimmer went straight at the next
  leg, over the stairwell a walker goes round: it dropped in, climbed the stair, and swam at it
  again, 15 times in 20 s on the barque's main deck awash.

- **Up a stair out of her flood.** A bot wades when its floor and every dry way go under. Near the
  head of a stair its feet were clear, so it waded no more, and the one dry way led back down; at the
  foot it waded again. 40 s on the trawler, and it would have gone on.

- **Below two crates at the head of a stair.** A held bot shoves what holds it (ADR 0598), but its
  count began afresh whenever it was 0.9 m higher or lower, meant for a fall to another floor: 1.4 m
  to and fro on the ferry's stair is 1.2 m up and down.

## Decision

1. **Pacing is no headway.** Within five body radii (2 m) for 3 s of walking, a bot searches its way
   afresh (`BotHeadway`); within 4.5 (1.8 m) it goes up `BotUnstick`'s ladder. At a walk it is out of
   either in half a second. Higher or lower counts only past what a stair as steep as any gives for
   the way walked.
2. **A way to a point of its goal's own zone is kept to through any room**, while the bot is within a
   metre of it, as a way to a leg already was (`BotBrain::route`).
3. **A walk straight is looked at for stairs four times a stride.**
4. **Cargo against a rail or a wall that way is not dodged**, however steep she lies.
5. **A third search**, when the first two found no way: squares of 0.125 m again, but a square holds
   a body that stands at its middle or a third of a square off it, so no lane over 4.2 cm is missed.
   The way goes by the point that holds the body.
6. **A swimmer holds to a way out it has seen straight** (`BotSwim::swims_at`), though the next look
   does not find it, till it has got no nearer for a second or another is nearer.
7. **To and fro within 2 m for 3 s of strokes is no headway either**: the way out itself is let be,
   for the first leg of the way round to it is another at every look.
8. **Round a hold still dry.** On its route a swimmer goes round what a walker goes round
   (`BotFloorWay`), and a leg of open water that passes a body's breadth over a dry drop is none.
9. **A swim that ends on a dry floor by no climb was in vain**: a bonus or a way out it swam for is
   let be, as when it is held off it (ADR 0598). Dry is `above_water_held`: `above_water` takes a
   hold with no water in it for one under the sea.
10. **A wade is gone on with though its feet come clear** (`BotRefuge::wade_out`), till it is in a zone
    clear all over.
11. **The soak tells of `paces`**, and takes a bonus picked up for headway: twice it called a normal
   bot stuck that was taking the bonuses at its feet as others knocked them loose again.

## Alternatives

- A way found while on a stair forgotten once off it: made no difference (9 matches of 1,000 without
  it, 16 with it, before point 1's wider circle); taken out.
- Only a wider circle, the causes left: a bot would pace 3 s at each before it was let off.
- The water rules one at a time: with points 6 and the first half of 8 alone, 94 swims that got
  nowhere in 1,000 matches; with them all, 53; main had 58.
- Squares of 6 cm: four times the squares over the whole floor, for what a wall's edge needs.
- A narrower body for the search: ways through gaps no body fits.

## Consequences

1,000 hard matches a line, five small ships, 200 seeds each; matches with such a bot, and times told.

| | `paces` | `stuck` | `treads` | `bobs` |
|---|---|---|---|---|
| Main, seeds 6001 to 6200 | 37 (55) | 0 | not told | not told |
| Main, seeds 8001 to 8200 | 36 (45) | 1 (1) | 49 (58) | 129 (238) |
| Now, seeds 14001 to 14200, unseen before | 2 (2) | 0 | 41 (46) | 119 (216) |
| Now, normal, 960 matches, 14001 to 14192 | 1 (1) | 0 | 45 (47) | 191 (359) |

- The three that still pace, each traced, are held by nothing: one is in a fight of 34 shoves in the
  tug's wheelhouse, two stand on the steamer's highest roof, where they were going, by a rival.
- Swims that get nowhere for 4 s, and dips four times in 20 s, are not told apart from before: what
  was mended were the long ones, 45 s along the ferry's side, 35 dips by the barque's stairwell.
  Nearly all dips left are on a deck 8° and more over and awash, where the swell takes their feet.
- Seats lifted (ADR 0375) went from 313 to 666 a 1,000 matches: swimmers that hold to their way cross
  more sunken edges. What is drawn eases after them.
- Every tier plays differently for it: the bots' goldens, the quick soak's digests and the looks with
  bots in them are new. Four of the floor ways' golden changed: three go round a stairwell's corner,
  one goes straight to its point by another room.
- The new match of the determinism test has a seat lean on a crate that a resumed match lays one
  rounding of single precision off (ADR 0598); the test now allows the seat that one too.
