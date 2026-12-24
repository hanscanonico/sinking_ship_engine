# 0046 — Her working spaces stowed

Status: accepted (2026-12-07); revised by 0242, 0254, 0412 (a hold traced in strips stowed as one), 0486 (her goods are solid)

Summary: Her working spaces stowed

## Context

Her working spaces were bare boxes. The trawler's fish hold (looks `trawler-hold`) was an empty
planked room: HoldFittings dresses a hold's hull sides (frames, stringers, racks over a head's
height), but the trawler's hold has side passages, not her shell, beyond its sides, so it had
nothing at all but its stairs and its door. A survey of the fleet (every placement of every
family counted by the room it stands in, rooms by `room_kinds`) found the same everywhere a ship
works:

| ship | room (kind) | what stood in it |
| --- | --- | --- |
| trawler | fish hold (Hold, 46 m²) | stairs, its door: nothing else |
| trawler | fore stores (Hold, 10 m²) | two stairs fill it: left |
| steamer | forward hold, lower hold, stores, aft stores (Hold) | frames and stringers on her shell |
| steamer | bosun's store, lower aft stores (Hold) | stairs fill them: left |
| steamer | stokehold (Engine, 53 m²) | stairs only (cramped by its ladders: left) |
| barque | hold (Hold, 106 m²) | frames and stringers |
| barque | sail locker (Steerage, 20 m²) | nothing |
| barque | cadets' berths, cadets' mess ('tween deck) | slung berths; the mess nothing |
| ferry | car deck (Vehicle, 608 m²) | lanes, lashing points, stiffeners, hose boxes |
| ferry | crew quarters (Berths, under her main deck) | slung berths |
| tug | crew mess (Steerage, 8.5 m²) | nothing |
| freighter | her three holds | **no rooms of hers**: cells under twenty shut hatches, no floor, no way in, never seen |
| small Titanic, Titanic | her holds, stores, coal bunkers | frames, stringers, racks |

Engine and boiler rooms are dressed by MachineryFittings, SteamLines and EngineGratings; none
but the steamer's stokehold read as empty.

## Decision

`drawing::hold_dressing`, a family of her fittings (**HoldDressing**, after VehicleFittings,
keeping clear of her doors' leaves). What a room holds (`Stowage`) is read off its kind and name:

- **Fish** (a hold named a fish hold): pounds along her sides along her length, bay by bay
  (BAY 1.25 m, POUND_DEEP 0.7 m off the side): a steel stanchion (`hold_frame`) floor to
  deckhead at each bay's end, three pound boards (`stair_riser`) stacked to POUND_HIGH 0.95 m
  along its front and a board across at each stanchion; seven bays in ten filled with crushed ice
  (`growler_a` in Finish::Ice, cut at the floor) to between ICE_LEAST and ICE_MOST of the
  boards, two stacked with fish boxes, one empty. At her ends, stacks of wooden fish boxes
  (`stores_crate` at FISH_BOX) two deep and three to six high, coils of tarred warp
  (`rope_coil` in Tarpaulin) and heaps of net (`growler_a` in Tarpaulin).
- **Cargo** (any other hold or store): slots of CARGO_SLOT along each side — crates on two
  dunnage boards one to three high, canvas bales, two rows of sacks (`mail_sack`), a stow under
  a tarred tarpaulin, crates with coils. A bosun's store more coils; a mail or baggage room sacks
  and trunks (crates in Leather).
- **Coal** (a bunker, a stokehold): heaps of coal (`growler_a` in Finish::Coal) against its sides.
- **Sails** (a sail locker): sails furled in their bundles (`furled_sail`), two with one on top.
- **Cars** (a car deck): two lashing chains (`chain_cable`) and a stack of wheel chocks along the
  foot of each side along her, CAR_DEEP (0.3 m) deep, inside the lashing points VehicleFittings
  sets LASHING_OFF (0.45 m) off the side. No car or van: the kit has none, and none is made.
- **Chests** (quarters or a mess under her main deck, not a liner's): sea chests along its walls,
  in Wood or Tread, clear of the washstands and lockers CabinFittings stands on its floor.

**Out of every way of hers.** A stow stands against a side, its back WALL_OFF off the face
(SHELL_OFF off her shell, clear of her frames), and only where all of it is: over her deck at the
room's floor, inside her cells (none through her shell), under her deckhead by UNDER_DECKHEAD,
clear of every box of hers, STAIR_CLEAR (0.6 m) of every stair up from the floor or down through
it, HOLE_CLEAR of a hatch in the floor, RAIL_CLEAR of a rail or ladder, PROP_CLEAR past the
match's props, off her doors' leaves, and DOORWAY_CLEAR (1.3 m) before any stretch of a side no
wall stands behind (a doorway, a side open to the next room). The middle of each room is left as
her data has it. The sim reads none of it and holds no body off it, so the stows are kept to the
walls, never deeper than their stowage's slot (0.3 m on a car deck, 0.7 m a pound, 0.8 m cargo,
1.1 m coal).

**Deterministic.** Each slot's stow, its heights, its small turns and shifts are an FNV hash of
the room's index, the side's and the slot's: her data alone.

**Kit parts only, no new model.** Every piece is a part of the kit already baked (no
`generate_3d`, no new texture): the boxes and boards scaled draw their paint laid on again in
metres (`fittings::stretched`), so the crate's planks and the hold's are the same planks; the
growler, scaled and cut at the floor, is a heap. Unscaled pieces (crates, coils, chains) are
instances of their piece's mesh; scaled ones of one size share a shape where it pays
(`fitted::SHARE_SAVING`), the rest bake into her stretches. They stand in her rooms, so FarCull
(`far_cull::METRES`) leaves them undrawn more than 60 m from the eye, and ride her pose and her
flooding as every fitting does.

## Consequences

- What each ship gathers more (the client's `fitted::gather_ship` with and without the family,
  the real kit): placements, instances (one draw per mesh and finish in all), the instances'
  triangles, and baked stretches' items and triangles. The steamer's `fitted::STEAMER` count
  moves by her row.

  | ship | placements | instances | instanced triangles | baked items | baked triangles |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | trawler | +80 | +30 | +17,336 | +5 | +3,399 |
  | steamer | +123 | +68 | +63,392 | +7 | +8,196 |
  | barque | +128 | +66 | +38,464 | +7 | +13,528 |
  | ferry | +98 | +80 | +49,936 | +6 | +5,112 |
  | tug | +4 | 0 | 0 | +2 | +1,136 |
  | freighter | 0 | 0 | 0 | 0 | 0 |
  | small Titanic | +1,219 | +901 | +383,468 | +20 | +89,337 |
  | Titanic | +613 | +408 | +253,456 | +23 | +57,745 |

  No new mesh to the kit: the unscaled pieces (crates, sacks, coils, chains) are instances of
  meshes already drawn instanced elsewhere, and the scaled ones add a shape or two (a pound
  board, a fish box: under 2,000 triangles held on the card) and a few baked items. The liners
  add most (the small Titanic 7 % of her instanced triangles), all of it deep in her holds and
  bunkers: FarCull leaves it undrawn beyond 60 m of the eye, so crowd mode's outside shots, from
  well off her, draw none of it. Should a liner's below-decks view cost too much, the liners'
  cargo rows are the place to thin.
- The looks' baseline changes where a stowed room is seen: `trawler-hold` (her pounds, ice, boxes),
  `ferry-car-deck` (chains and chocks at the foot of its sides). Seen through no open hatch
  elsewhere, the outside shots do not change.
- Drawing only: no sim, bot or golden change. No shader touched.
- Not seen on a GPU here: a full-size game still on WARP did not finish in 2.5 hours, so the
  pieces were checked from the kit's own meshes set down at their places on the CPU (flat-shaded,
  from inside the trawler's hold, the steamer's forward hold, the barque's hold and the ferry's
  car deck). The lead takes `trawler-hold` and `ferry-car-deck` on the GPU.
- Tests: `hold_dressing` (every ship's spaces stowed with what they held, counts told; every
  piece in its room, over its floor, off her stairs and floor hatches; the trawler's door and
  alley clear; the same every time, set down as a family); the family count (23).

## Not done

- **No cars or vans** on the ferry's car deck, no barrels: the kit has neither, and the owner's
  credits are not spent on a model.
- **No hammocks**: the barque's 'tween deck has CabinFittings' slung berths over a head's height.
- **The freighter's holds** stay undressed: no room of hers, never seen.
- **Nothing in the middle of a room** (a stow on her hatch square, cargo nets slung over it): it
  would stand where the sim walks bodies.
