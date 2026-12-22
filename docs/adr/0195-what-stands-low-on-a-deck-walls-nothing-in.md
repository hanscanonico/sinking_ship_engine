# 0195 — What stands low on a deck walls nothing in

Status: accepted (2026-12-18)

Summary: What stands low on a deck walls nothing in: a locker, a bench or a coaming is no wall to her eaves, so a bench on a covered deck is drawn as a bench in the day's light, not a bare box of her inside in a black patch of deck

## Context

Pressed against the house on the Titanic's A deck, a seat saw a black rectangle fill the foot of
its screen. From a few metres off it was a bare slate box against the wall, standing in a black
patch of deck and skirting. `view grid` (ADR 0136) named it: the patch was in the sea mask, so
what showed there was a surface of her inside, lit by no sun and no sky.

Her faces are sorted in or out of doors by a point just off each (ADR 0004), and a point in a
cell's box is out of doors where it lies under her eaves: where a way leads from it to the open
air past the cell's side with no wall across (`eaves`). Every blocker of the height was taken for
such a wall. The box was a bench of her data, 1.8 by 0.55 m and 0.45 m high. A point inside it,
or on the deck under it, has that box across every way out, so it was sorted indoors, and with it:

- the bench itself, which `deck_furniture` leaves to her rooms' furnisher when its middle is
  indoors: no room held it, so it was drawn as the bare box of a blocker, in her inside's paint;
- the deck's and the skirting's faces whose middles fell under it, drawn as her inside to their
  full size, well past the box.

## Decision

A blocker that stands low on a deck (`ship_drawing::gear`: under 1.2 m, its foot on a deck,
bearing none) is no wall to the eaves: it is left out of the boxes a way is tried against, and
of what stops a step out along a promenade. A locker, a bench or a coaming never parted her
inside from the open air; her walls do, and they are still asked.

## Consequences

- The Titanic's deck fittings go from 202 placements to 216: fourteen benches and lockers of her
  covered promenades are drawn as what they are, lit by the day, on a deck that is whole
  (`tests/drawn/titanic.txt`). No other ship's snapshot moved.
- `a_bench_on_her_promenade_walls_nothing_in` holds the spot.
- A point inside a low box in a room is still indoors: the room's walls are across its ways.
- The fault was found by standing a seat against a wall, not by the 19 fixed shots, none of which
  looks along a covered deck from near. A shot that does is worth adding when one is next taken.
