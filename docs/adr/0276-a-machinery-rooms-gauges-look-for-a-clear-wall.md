# 0276 — A machinery room's gauges look for a clear wall

Status: accepted (2026-12-20)

Summary: A machinery room's gauges look for a clear wall: the gauge board and fire buckets were tried at one place of an after bulkhead with a room behind it, so 3 boards hung in the fleet's 24 engine and boiler rooms; each now looks along the room's sides (a bulkhead between rooms first; aft, then forward, then the others) for a place a wall backs, clear of doorways, glass, stairs, set-in boilers and machines

## Context

An engine or boiler room owes a gauge board and a rack of fire buckets
(`machinery_fittings`). Each was tried at one place: 0.6 m either side of the middle of the
room's after bulkhead, and only where that bulkhead had a room behind it. Where her shell, a
void or a bunker lay aft, or a doorway stood at that place, the room went without: 3 gauge
boards and 2 bucket racks in the fleet's 24 engine and boiler rooms. The Titanic's
reciprocating and turbine engine rooms, her six boiler rooms and her refrigerating plant had
none; nor had the engine rooms of the tug, the barque, the ferry and the freighter.

## Decision

Each looks for a place along the room's sides, from where it was tried first outwards in
steps of 0.2 m: a bulkhead between rooms before her side or a house's wall, and of each the
after one, then the forward, then the others. A boiler room's forward bulkhead is its coal
face and is left out. The buckets hang on the board's side where they can.

A place is fit where:

- a wall backs it: her shell where she is beyond the side, else her walls themselves, so
  nothing hangs across a doorway of a house (the first try put the tug's gauges in her engine
  casing's door to the deck);
- no light or window of hers is in it;
- no stair stands within reach of it, no boiler is set into the bulkhead there, and no
  machine stands within 0.6 m before it;
- nothing else of the two already hangs there.

## Consequences

- All 24 rooms have one of each
  (`every_engine_and_boiler_room_has_a_gauge_board_and_buckets_on_a_wall_clear_of_glass`).
- The trawler's board moves: its old place does not pass the tests above.
- The drawn snapshots of the seven ships are rewritten for these placements.
- Drawn only, and walked through as before: nothing of the sim changes.
