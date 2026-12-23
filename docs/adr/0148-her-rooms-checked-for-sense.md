# 0148 — Her rooms checked for sense

Status: accepted (2026-12-14); revised by 0151 (a doorway led to a piece), 0235, 0236, 0237, 0412 (`shut_away`, railings across a doorway, curtains)

Summary: Her rooms checked for sense: `drawing::room_check` reads each room as the game draws it (the walk graph's portals, her framed doorways and leaves, her solid pieces, every family's parts filed under the floor below them) and holds it to eleven named rules (`no_way_in`, `cut_off`, `no_door`, `doorway_blocked`, `pieces_overlap`, `faces_a_wall`, `out_of_place`, `closets_side_by_side`, `desk_without_chair`, `table_without_seats`, `missing`); `examples/rooms.rs` runs it over the fleet into `rooms-out/` (`--rule`, `--room`, `--show`), ending on "rooms: CLEAN" or "N findings"; not held in CI yet: 1,000 findings, 993 on the Titanic

## Context

The owner found rooms that make no sense: rooms with no door, WCs side by side, a desk with no
chair. Each family of fittings (ADR 0141) and the furnisher (ADR 0134) keep their own pieces
clear of doorways and lanes. Nothing asks of a whole room whether what it holds goes together,
or whether a body could walk in through a door.

## Decision

1. **A checker reads each room as the game draws it: `drawing::room_check`.** It takes her
   layout and her rules and gives findings (rule, room, place in plan, a line saying what). It
   reads the same things the game uses:
   - the bots' walk graph (`WalkGraph::portals`), for whether a body can walk in;
   - `door_fittings::lay`, for her framed doorways and the leaves hung in them;
   - `room_furniture::of`, for her solid pieces, their kinds and their fronts;
   - every family's placements with every part (`EveryPart`), each filed under the room whose
     floor is the highest at or under it (`RoomIndex::room_around`), indoor parts only.

   Pieces of one name on one floor open to each other are one room (`furnishing::whole_rooms`).
2. **Its rules**, each named, so a run can ask for some only:

   | Rule | A finding where |
   |---|---|
   | `no_way_in` | no doorway, stair or opening of the walk graph leads into the room |
   | `cut_off` | its ways in reach no spawn, only rooms as shut |
   | `no_door` | a cabin, dormitory, bathroom (not the Turkish or swimming bath) or lavatory has no framed doorway with a leaf |
   | `doorway_blocked` | something solid between shin and head leaves a way to another room or her deck narrower than a body (0.8 m) or than it was |
   | `pieces_overlap` | a piece stands 5 cm or more into another box |
   | `faces_a_wall` | a WC, bath, basin, linen press, oven, desk, settee or armchair has a wall or a piece within 0.5 m of its front (a table before a seat, a seat before a desk, are fine) |
   | `out_of_place` | a WC or bath outside a washing room, a basin outside one or a sleeping room, a berth outside a sleeping room or hospital, an oven outside a galley or bakery, a linen press outside a service room |
   | `closets_side_by_side` | two WCs stand less than 0.6 m apart with no partition 1.2 m high between them |
   | `desk_without_chair` | no seat (armchair, settee, bench, drawn chair) stands within 1 m of a desk's front |
   | `table_without_seats` | no seat stands within 0.8 m of a table |
   | `missing` | a room's name or kind promises a piece it has none of: a lavatory a WC, a wash place a basin, a bathroom a bath, a galley a range, a bakery an oven, a linen room a press, a dining room or mess a table, a cabin or dormitory a berth (drawn or folded ones count) |
3. **A tool runs it over the fleet**: `cargo run --release -p drawing --example rooms -- [SHIP…]
   [--rule a,b] [--room WORDS|#N] [--limit N] [--out DIR]`. It prints each ship's findings by
   rule, writes all of them to `rooms-out/report.md` and `rooms-out/findings.json`, and ends on
   "rooms: CLEAN" (exit 0) or "rooms: N findings in M rooms" (exit 1). `--show` lists what the
   rooms asked for hold, as the rules read them; `--rules` lists the rules. It runs on the CPU in
   about 2 s for the fleet.
4. **Not held in CI yet.** The fleet has findings today; the tests hold only the checker:
   every rule fires on a case made for it on the steamer and clears when the case is mended,
   the steamer passes every rule, and every room of the fleet has a way in that leads out.

## Consequences

- On the day it was written: 1,000 findings in 725 rooms, 993 of them on the Titanic: 491 rooms
  with a frame but no leaf (`no_door`, the leaf finds no wall to lie open against), 110
  doorways narrowed (a berth or settee across the way between a parlour suite and the
  stateroom beside it), 36 lavatories of WCs side by side, 45 desks with no chair (every one the
  furnisher's), 56 tables with no seat (her third-class dining saloons' mess tables), 249 rooms
  missing what their name says (126 sleeping rooms with no berth, most of her third-class
  rooms; 92 bathrooms with no bath), 6 settees facing a berth. The small ships' galleys draw no
  range. Every room of the fleet is in reach.
- Mending them is later work, each in the family or the furnisher that sets the piece down. Once
  a rule is clean on the fleet a test can hold it there.
