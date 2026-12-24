# 0485 — Room beneath an open stair

Status: accepted (2026-12-24)

Summary: A stair drawn as treads on stringers, with head room under its head for a body's whole width, is `open` in her data (`ShipRamp::open`): a body walks in under it to where its own head meets the stringers, 0.25 m under the treads, which are a ceiling to it and hide only what they are between; every other stair stays a solid wedge; 91 stairs of four ships

## Context

A ramp was solid from its slope down to its foot, however high its head stood. In the steamer's
hold a seat walking by the companion's head was stopped by nothing it could see, its hands flat on
the air. The eye already met a stair as a slab of its stringers' depth (`eye_clearance`).

## Decision

- **Where**: a stair with treads (not a grand one, nor a deck that climbs) with 0.8 m of its run
  or more over a standing body. Under less, a body is only wedged between its low part and her
  walls: tried on the tug, her stuck bots went from 5 to 20. A test holds the data to it.
- **Two stay solid** on the Titanic, walled in beneath: one's head in a nook off No. 2 hold, one
  by her engine room's pumps.
- **What holds a body** is the part of the stair too low for its head, from the foot up
  (`ShipRamp::too_low_for`), met as any wall. Beside it 5 cm of its corner is forgiven, coming
  back as its head goes over the stringer: a flight narrower than a body runs by another's.
- **Sight and ceilings** meet the slab: a line from under it to beside it is clear, one through
  the treads is not. Risers and gaps between treads make no difference.
- **Bots** keep a body's width off a stair's low part where they lean past corners
  (`Surfaces::by_stairs_foot`), and find ways under a stair where one is.

## Consequences

- The contact probe has 2,500 more walks over the fleet, and 364 findings (360 before).
- 1,536 matches on the steamer and the ferry: stuck 128 (122), shaken 307 (316), thrown 10 (7),
  an eye in a solid 22 (31), outs as before. Beside the steamer's two bridge stairs, where a
  boat's railing ends 0.5 m off them, bots stuck went from 20 to 31: it held them before too.
- The barque, trawler and tug have no such stair and play as before.
- Crates and other props still meet a body's rule: they too go in under a stair.
