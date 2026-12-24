# 0134 — Her plain rooms furnished in her data

Status: accepted (2026-12-13); revised by 0149 (a berth cut short where no whole one fits), 0150 (WCs in cubicles), 0151 (a doorway's lane; what is an opening), 0198 (her halls, sitting rooms and pantries), 0201 (her gymnasium), 0248 (a room's plain cells, beside her own pieces), 0234, 0235, 0237, 0412 (working rooms, dormitories, bars and stores), 0428 (her halls by name)

Summary: Her plain rooms furnished in her data: `drawing::furnishing` (run by `examples/furnish.rs`) gives the Titanic's bare messes, cabins, bathrooms, lavatories, wash places, linen rooms and bakery solid boxes named for their furniture, each against a full wall with a lane a body wide before it, its room's doorways and door leaves clear and every doorway and bonus spot still meeting; a body's sizes from her rules; the Titanic listed as reworked, the reference's goldens on its own copy

Changes: revises 0117 (the Titanic is reworked)

## Context

ADR 0123 dressed the bare walls of the Titanic's plain rooms and made five washroom, linen and
bakery models, each chosen only by a box's name. No box in her data was named yet, so her messes,
cabins, bathrooms, lavatories, linen rooms and bakery still had nothing standing on their floors.

The owner chose solid furniture over drawn: anything at body height that stands out more than
about 30 cm from its wall is a box in her data, which bodies are pushed out of and shoves do not
pass. Flat or high pieces stay drawn only (ADR 0123). Solid furniture must never block a doorway,
leave a room too narrow to walk through, or cut a room off from the bots' walk graph.

ADR 0117 left the Titanic as the reference laid her out. Her data's JSON has no generator in this
repo, and the reference's goldens read their own frozen copy of her.

## Decision

1. **A furnisher writes her furniture into her data.** `drawing::furnishing` reads her layout
   with the drawing's room kinds and wall runs, and gives each plain room the pieces its plan
   holds that fit. `cargo run --release -p drawing --example furnish` writes them as the last of
   `data/ships/titanic.json`'s blockers, each named for its kind (`FurnitureKind::name`), through
   `furnishing::refurnished`. A rerun strips the boxes it named and writes them again, the same
   on every run. Every box her data names for furniture is the furnisher's, and none stands
   before her own boxes. A body's sizes come from her rules (`body_radius`, `step_height`,
   `body_height`, and the walk graph's `BotFloorWay::SNUG`), so a change to them moves her
   furniture with them, and the test below asks for the furnisher to be run again.
2. **What each room gets, if it is still bare.** A room counts as bare when no box stands on the
   floor of any of its pieces (pieces of one name joined by an open gap are one room):

   | Room | Pieces |
   |---|---|
   | A mess, a third-class general or smoking room | mess tables, a bench either side, as many as fit |
   | A cabin (`Cabin`: a stateroom, a third-class room, a crew's or officer's own room) | as many berths as its name says (one if none), and a writing desk unless a stateroom |
   | A bathroom | a bathtub and a wash basin |
   | A lavatory, W.C. | up to four WCs and two basins |
   | A wash place | up to six basins |
   | A linen room | up to four linen presses |
   | A bakery | two ovens and two counters |

   A berth is the reference's own size (1.9 × 0.7 × 0.44 m), so `CabinFittings` counts it among
   a stateroom's lower berths and draws that many fewer folded berths. A crew's dormitory
   (`Berths`: "quarters", "berths") is not plain: `CabinFittings` fills it with a drawn block of
   berths, which stays as it is.
3. **Every piece stands against a full wall, and keeps its room passable.** It is placed only
   where:
   - a lane a body wide (0.8 m, `body_radius` twice) stays clear in front of it, inside its room,
     and it stands in no lane of a piece placed before it;
   - it stands off each doorway: nothing within a lane of the gap, nor 0.1 m past either jamb;
   - it stands off where each door's leaf lies open, as `door_fittings::lay` lays the leaves on
     her bare floors, so every leaf keeps its place;
   - it stands clear of every box, stair and wall up to 2 m over its floor, on her floor, and
     more than a body's radius off a spawn or a bonus spot;
   - on a 10 cm grid of the room, every box and wall grown by the walk graph's reach
     (`body_radius` times `SNUG`), every doorway and bonus spot that could reach another before
     still can, and no floor a doorway reached is walled off.

   A piece that fits nowhere is left out. A cabin narrower than a berth and its lane (most of her
   third-class rooms) keeps its drawn folded berths.
4. **The Titanic is listed as reworked** (`reference_data.rs`'s `REWORKED`). This revises 0117:
   the reference's goldens keep reading their own copy of her, and `data/` is ours. Her decks and
   stairs are as the reference laid them, so she stays on `LAID_OUT_BY_THE_REFERENCE` for the
   two-ways-up lint.

## Consequences

- 507 pieces on her floors: 32 berths, 45 writing desks, 13 mess tables and 26 benches, 55
  bathtubs, 153 WCs, 161 basins, 16 linen presses, 4 ovens and 2 counters.
- `titanic_furnished::every_room_she_had_in_reach_is_in_reach_furnished` holds the bots' walk
  graph to the reference's: every room reached dry from her first spawn is still reached.
  `drawing`'s `furnishing` tests hold her data to the furnisher's output, keep each piece clear of
  every other box and every spot, and check the drawing reads each box as the kind it is named.
- A soak of her furnished (seeds 1 to 6, 8 and 16 seats) ends every match with no hard finding.
  Its soft ones (bots stuck in her second-class entrance, an eye under a ramp and a crawl way)
  stand nowhere near her furniture, and the same match on her unfurnished data has more of them.
- Her data hash changed, so a replay recorded on the Titanic before this change is refused.
  Replays on other ships still play.
- Of ours (ADR 0059) only her drawn snapshot moved: her walk graph, floor ways and whole
  matches are as they were. Every door leaf and corridor and cabin fitting keeps its place; 13
  of the flat pieces ADR 0123 hangs give way to a solid piece on their wall.
  `fittings::the_titanics_mess_tables` counts the reference's own tables, not the furnisher's.
- Of the looks shots only her two late ones moved, by a body standing elsewhere among her
  furniture at tick 9000 (seat 0's height over the sea in the HUD, a person on her deck).
- Her furniture is changed by changing the furnisher and running it again, not by hand in the
  JSON. Any other change to her data needs the furnisher run after it, since the test refuses
  furniture the furnisher would not place there.
