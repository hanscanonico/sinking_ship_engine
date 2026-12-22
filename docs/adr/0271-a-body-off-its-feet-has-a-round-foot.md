# 0271 — A body off its feet has a round foot

Status: accepted (2026-12-20)

Summary: A body off its feet has a round foot: in the air it meets a top its feet are under by a ball's reach (`foot_round`), so it slides off a ledge it drops past and is not thrown a radius out in a tick; the probe counts `thrown` (20 cm in a tick by no speed of its own)

## Context

A body is a cylinder 0.4 m in radius, and whatever its height meets holds it by that radius. A
body walking off a deck's edge stays on its feet until its middle is past the edge, then is off
them; a tick later its feet are under the deck's top, the deck's edge is a wall beside it, and
the body stands up to a radius inside that wall. It was put out of it in that tick: 0.2 to
0.4 m sideways in a thirtieth of a second, at every ledge it left. A deck's edge, a raised
roof, a hatch cover, the side of a stair.

The probe of her contacts (ADR 0264) counted a walk that ended a tick a centimetre inside her
as `sunk_in`: 5,925 of some 197,000 walks, 2,740 of them over 10 cm in. It did not count what
the player feels of it, the tick that puts the body out.

## Decision

- **Off its feet a body's foot is round** (`BrawlRules.foot_round`, 0.4 m: its radius; 0, flat,
  as the reference). A body in the air meets a top its feet are `drop` under (a box's, a round
  blocker's, a deck's edge, a ramp's side) by the reach of a ball of that radius it stands on:
  `sqrt(drop * (2 * round - drop))`, and by its whole radius from `round` under
  (`ObstacleContacts::contacts_round`, asked by `BodyHold::contacts`).
- So a body dropping past an edge is put out of it as it drops, a little each tick, as a ball
  rolls off a corner.
- A body on its feet or swimming, a prop, and what the bots ask of her floors are met as before.
- Ours: off in `reference_rules()`, so the reference's goldens are untouched.
- **The probe counts the throw**: `thrown`, a walk with a tick that moved the body 20 cm or
  more in her plane beyond its own speed. `sunk_in` is held to 10 cm: under that a round foot
  is over an edge it is dropping past. Both kinds are listed by how far.

## Consequences

Walks with a finding, of some 197,000:

| | sunk_in, 10 cm | thrown |
|---|---:|---:|
| flat-footed | 2,740 | 2,154 |
| round-footed | 447 | 1,637 |

Snags, buzzes as they were (4, 121); the steamer's two hops are gone.

- A body flying into a ledge just under its top rides in over its edge by a part of its radius,
  and is put back out as it drops: it lands against the edge as before, its middle never over
  it. The reference's two tests of that fall hold flat-footed; the steamer's holds its end on
  the round foot too.
- The bots' matches move: every soak digest and the bots' own goldens are retaken. Over 1,920
  matches (seeds 1 to 384, ADR 0228), against the same build flat-footed: 145 bots stuck for
  144 (87 for 67 on the first 192 seeds, 58 for 77 on the next: the count swings by a match's
  cargo), an eye in her solids 160 times for 252, shoves landed, bonuses taken and seats out
  within 2%.
- The data's hash is retaken (a rule added): a replay recorded before this plays only from a
  build of its commit.
- Left, and what `thrown` still counts. A railing holds within its span and ends on nothing
  (ADR 0264): a body that enters its span beside its end, as onto a stairwell's top step by
  its corner, is met up to a radius deep and put out in the tick (all 132 of the ferry's). And
  a body stepping off a stair's side where the stair is about a step high never leaves its
  feet: it is stood on the deck beside the stair, inside its side, and put out at once.
