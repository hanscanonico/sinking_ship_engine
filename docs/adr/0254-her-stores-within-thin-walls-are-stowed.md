# 0254 — Her stores within thin walls are stowed

Status: accepted (2026-12-19)

Summary: Her stores within thin walls are stowed: the search for doorways leaves out a side's last 10 cm (a 6 cm wall ends at its corner) and counts a wall up to 20 cm behind the side's face (a pier stands proud); the Titanic's G deck provision stores, bare till now, hold crates and sacks (rooms with goods 153 to 169, placements 858 to 1,280), the steamer's aft stores 10 pieces for 4; drawn only

Changes: revises 0046 (what is a doorway)

## Context

Her working spaces are stowed along their walls, clear of their doorways (ADR 0046): a
stretch of a side with no wall behind it is a doorway, and 1.3 m before it stay free. On the
Titanic 90 of her 243 stowed rooms held no goods, among them her G deck provision stores: the
egg store, 3.1 by 2.4 m with one door, was a bare planked room, and so were the milk and
butter store, the ice store, the thawing store (25 m²) and two refrigerated holds.

Two readings of her walls made doorways where there are none:

- The search looked 5 cm past each end of a side. Her G deck walls are 6 cm thick and end at
  their corners, where the next wall takes over: past the corner there is no wall, so each
  corner was a doorway, and four of them fill a small room.
- A side's face is its nearest wall's. Where a pier 20 cm thick stands at a side's end, the
  wall itself lies 7 cm behind that face, and the search, looking 5 cm behind it, found none:
  the whole side was one doorway.

## Decision

1. A side's last 10 cm at each end are left out of the search for doorways (`CORNER`): her
   walls are at most 20 cm thick, and no door is hung in a corner.
2. In that search a wall counts that lies up to 20 cm behind the side's face (`PIER`,
   `Side::backed_within`). `Side::backed` stays as it was for every other family: a picture
   hung on a face 7 cm proud of its wall would float.
3. Nothing else of the stowing changes: the slots, what clears a doorway, a stair, a hatch.
   The goods are drawn, not the sim's: no match plays otherwise.

## Consequences

- The Titanic: rooms holding goods 153 to 169, the stowage's placements 858 to 1,280. Newly
  stowed, 16: the egg, bacon, milk and butter, ice (two), thawing, paint and a fish store,
  the stewards' working stores, two refrigerated holds, the after hold, a store entry, two
  small stores and a coal bunker; 27 more hold more than they did. The steamer's aft stores hold 10 pieces for 4; no other ship
  changes. With `CORNER` at −5 cm and `PIER` at none, every room is stowed as before.
- Stills of eight of those stores show crates, sacks and covered stacks along the walls and
  the doors free. A test holds four of the stores stowed and the egg store's doorway clear.
- The room check stays at 229 findings; the looks are the same, 19 of 19 (no shot looks into
  these stores); the drawn snapshots of the Titanic and the steamer and the steamer's
  gathered counts are rewritten.
- Still without goods: 74 rooms, most of them the middle cells of a hold cut in strips (no
  wall on either long side, by ADR 0046) or stores under 5 m² where no slot of 1.5 by 0.8 m
  clears the door; the deck chair store is refused for its deckhead, not looked into here.
