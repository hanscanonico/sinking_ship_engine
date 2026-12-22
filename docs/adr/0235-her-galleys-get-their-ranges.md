# 0235 — Her galleys get their ranges

Status: accepted (2026-12-19)

Summary: Her galleys get their ranges: the furnisher gives a galley a range (`range_bay`, 2.4 m) to each 30 m² and a counter to each 15 m² along its walls, and a galley 6 m or more across ranges standing free along its middle (up to 6 m long, rows 4 m apart, found as any piece against a wall of no thickness); a scullery and the galley's store get counters; the check asks no range of a scullery or store and no oven of the bakers' bedrooms; the Titanic refurnished, 13 ranges and 20 counters more, her findings 288 → 280

Changes: revises 0134 (a galley's plan; a piece standing free), 0148 (what a galley and a bakery are)

## Context

Every galley on the Titanic was an empty tiled room: her first-class galley, 190 m² of bare
floor under its pot racks, her restaurant galley, her crew's and her third-class galleys. The
furnisher (ADR 0134) had no plan for them, and the room check (ADR 0148) said so: "a galley
with no range", six times. The kit already holds a range (`range_bay`), drawn so far only for
boxes the smaller ships' data shape like one.

The check also asked a range of a scullery and of the galley's store, and an oven of the
bakers' sleeping rooms, by the words in their names.

## Decision

1. **A galley has ranges and counters along its walls**, by its size: a range 2.4 m long (two
   bays) to each 30 m² of its floor, four at most, then a counter to each 15 m², six at most
   (`Plan::Galley`).
2. **A wide galley has ranges standing free**: where a galley is 6 m or more across, a range
   up to 6 m long stands along its middle, 2 m clear of each end, with a body's lane before
   it; rows 4 m apart, three at most, in a galley wide enough (`Fitter::islands`). It is found
   as any piece is, against a wall of no thickness along the row, so every rule a piece is
   held to (doorways, leaves, stairs, spots, a way kept to each doorway) holds it too.
3. **A scullery and the galley's store get counters**, as a pantry does.
4. **The check asks what the room is**: no range of a scullery or a galley store, and an oven
   only of a service room that bakes, not of the bakers' cabin or quarters.

## Consequences

- The Titanic's data holds 13 ranges and 20 counters more (1,128 → 1,161 furnished boxes); one
  bonus spot moved.
- Room findings on her 288 → 280: no galley without a range, no bakery asked of a bedroom.
- 64 bots' matches on her (seeds 1 to 64, 8 seats) before and after: no hard finding, 26 and
  24 distinct bots stuck, none in a galley; shoves landed 135 and 137 a minute, bonuses taken
  9.6 and 10.2.
- Seen in game: her first-class galley and her restaurant galley, ranges' doors to the room.
- The smaller ships' galleys are still bare (five findings): their rooms are not the
  furnisher's (`only_the_titanic_is_furnished_by_name`).
- The looks: `titanic-restaurant` shows a range and a counter through the galley's doorway,
  accepted. `freighter-flooding`'s baseline is put back to the shot ADR 0232 accepted: ADR
  0234's change replaced it with one taken beside a soak, and that shot's wet edge depends on
  how busy the machine is (the same picture twice idle, another under load). Not yet fixed.
- `drawn/titanic.txt` is rewritten for the new pieces.
