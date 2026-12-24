# 0043 — Her houses dressed on her open decks

Status: accepted (2026-12-06); revised by 0065, 0428 (a house's own windows, room by room), 0434 (the Titanic's windows and trim)

Summary: Her houses dressed on her open decks

## Context

Seen from her boat deck the Titanic's houses were blank white boxes (looks `titanic-deck`,
`titanic-dusk`): her boat deck's casings (funnel casings, the boxes between her houses, those
standing up through the raised roofs over her lounge and smoking room) have no room of her
data's behind them, so `house_trim` (ADR 0038) gave them a coaming, a capping and straps but
no window, no door; their roofs a covering of planks and nothing on it. Every other ship's
houses had their data's windows and doors and nothing else. A 1912 liner's boat deck is busy:
rows of windows with blinds in them, teak doors with brass furniture at the houses' ends, deck
lamps on the walls, teak benches along the houses, fire buckets, skylights, cowl and mushroom
vents on the roofs. Her rudder (ADR 0041) was her bottom's red all the way up, so a red slab
showed over the sea under her counter.

## Decision

1. **`drawing::house_dressing`, a family of her fittings** (`HouseDressing`, after
   DeckFittings, keeping clear of her doors' leaves). From her data's walls alone, on each face
   `house_trim::faces` finds (a house's or a casing's, the open air before it), and each roof
   `house_trim::is_roof` finds, but a boat's and a named piece of her gear's:
   - **The deck before a face** (`Dressing::floor`) is the highest of her decks at its middle,
     0.3 m out, between the wall's foot and RAISED_MOST (1.5 m) over it: the deck it stands on,
     or a raised roof's round a casing standing up through it (the Titanic's lounge and smoking
     room). Every piece stands on it and is set over it.
   - **Clear before it**: a piece is set only where her deck lies under its front all along it
     and out as far as it asks (WINDOW_BEFORE, DOOR_BEFORE, LAMP_BEFORE, BUCKETS_BEFORE; a
     bench BENCH_DEEP + CLEAR_WAY), the open air is before it, and none of her boxes or
     cylinders, stairs, rails, ladders, door leaves or openings (in the face, at its heights)
     stands there. A boat, a vent, a davit's boat, a hatch, a winch all are her boxes.
   - **A casing's face** at least DOOR_WALL (2.25 m) over its deck: a shut teak door
     (`wood_leaf` in `wood_frame_bar`, `wood_frame_block`, `wood_sill`, DOOR_WIDE × DOOR_HIGH)
     in the middle of an end face DOOR_END long, and every DOOR_PITCH along a side, moved up to
     DOOR_SHIFT to find a clear place; fire buckets (`fire_buckets`) BUCKETS_ASIDE beside an end's
     door on an end BUCKETS_FACE long; windows (`window_frame`, the kit's size) at house_trim's
     WINDOW_PITCH and WINDOW_UP, WINDOW_DOOR_GAP clear of a door. Lower (PORT_WALL to
     WINDOW_WALL), a row of round ports (`porthole_outer`, the kit's size) PORT_PITCH apart,
     PORT_UNDER_TOP under its top. `house_trim` keeps its straps clear of all of them.
   - **Their glass** (Finish::Curtained) is the dark of a room, a little warm, drawn as a dark
     pane (ADR 0034's `Window(DARK_PANE)`: it mirrors the open air by its Fresnel only); a
     window has a blind (Finish::Blind, a buff holland) drawn BLIND_LEAST to BLIND_MOST of the
     way down behind its glass, each window's own by a hash of its place: a quad in front of the
     pane, inside the frame's depth.
   - **Every face**: a deck lamp (`bulkhead_light`, its glass and bulb Finish::DeckLamp) every
     LAMP_PITCH, its middle LAMP_UP over its deck or LAMP_UNDER_TOP under the wall's top, over a
     door or a window as it comes; none under LAMP_LOWEST.
   - **A passenger ship's** (BENCHED: the Titanics, the steamer, the ferry) face along her
     length: a teak bench (`deck_bench`, the kit's size) every BENCH_PITCH, BENCH_END from its
     ends, clear of its doors, with CLEAR_WAY (0.9 m, more than a body's 0.4 radius each side
     of its middle) clear before it: the sim's bodies, which nothing here holds off, pass it by.
   - **A roof** at least ROOF_NARROWEST across: skylights (`skylight_bay` × SKYLIGHT_BAYS
     between two `skylight_end`, the kit's size) down its middle, one every SKYLIGHT_PITCH,
     each where it is wanted or the nearest of SKYLIGHT_SHIFTS that is clear; a mushroom vent
     (`mushroom_vent`, the kit's size) at each corner; on a roof COWL_ROOF long a cowl vent
     (`cowl_vent` at COWL_SCALE) at each end, mouth to her bow. All ROOF_EDGE in from its edges
     and ROOF_CLEAR clear of her funnels, masts and whatever else stands on it, and of each other.
2. **Lit with her ports**: the client's kit gives Curtained, Blind and DeckLamp no glow of their
   own; `KitGpu::lit_with_her_ports` hands their materials to the frame with their glow lit
   (`kit::lit_with_her_ports`: a lit port's `paints::port_glow` times CURTAINED_GLOW (0.35) and
   BLIND_GLOW (0.9); the lamps' filament colour times DECK_LAMP_NITS (2500)), and `light_ports`
   writes each's emission as `paints::ports_lit` times it, when it writes her shell's: dark by
   day, lit as the day goes on the share of her cells her lamps light, dimmed on her emergency
   power, out with it.
3. **Her rudder and its stern frame's arch are painted by height** (`SternGear::by_height`):
   each face cut along her boot line, her bottom's paint under it and her topsides' over it,
   laid out `v` up from her boot line as her shell's and `u` from RUDDER_U (−4000 m), so her
   livery's bands run onto them at their heights (black over her boot line on the Titanic, the
   freighter's red boot-topping) and nothing laid along her shell by `u` (ports, names, draft
   marks) falls on them. Her deadwood and sole piece, under her bottom, keep her bottom's paint.

## Not done

- **No lifebuoys on her rails**: the lifebuoys hung on her rails are the match's props, which a
  seat grabs (`loose_view`); a ring drawn beside them would read as one to grab.
- **No real lights** for her deck lamps: the Titanic's rooms already plan more lamps than the
  renderer's MAX_LIGHTS (1024) nearest; they are emissive only.
- **No rails on her roofs**: a roof dressed is one with no deck of hers on it, which no body
  reaches; a roof that is a deck is railed by her data.
- **No vents along her deck edges**: they would stand where her seats walk.

## Consequences

- Placements added (EveryPart, the HouseDressing family; quads are the blinds):

  | ship | windows | ports | doors | lamps | benches | buckets | skylights | mushrooms | cowls |
  | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
  | titanic | 19 | 53 | 6 | 91 | 39 | 5 | 6 | 28 | 10 |
  | small_titanic | 69 | 0 | 13 | 101 | 22 | 1 | 0 | 0 | 0 |
  | steamer | 0 | 0 | 0 | 3 | 2 | 0 | 0 | 0 | 0 |
  | ferry | 0 | 0 | 0 | 22 | 0 | 0 | 0 | 0 | 0 |
  | freighter | 0 | 0 | 0 | 36 | 0 | 0 | 0 | 0 | 0 |
  | tug | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 0 | 0 |
  | trawler, barque | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |

  In placements: the Titanic 311 (and 19 blinds), the small Titanic 284 (69 blinds), the rest
  2 to 36. A door is seven placements (its leaf, sill, three frame bars and two blocks, as
  `door_fittings`'s wooden frame), a skylight four. Most of the Titanic's boat-deck casings
  stand up through her raised roofs only 1.4 m and take ports; the small Titanic's houses are
  decked over, so her casings' faces take windows and doors and she has no roof to dress.
  Gathered with the rest of her fittings (`fitted::gather_ship`) the Titanic has 7 doors.

  Each piece is the kit's at its own size (instanced: one draw per piece's mesh and material
  for the whole ship) but the shut leaf, its frame and sill (to DOOR_WIDE × DOOR_HIGH) and the
  cowl (COWL_SCALE), drawn at sizes of their own, shared or baked into her stretches by
  `fitted`'s rules; the blinds are quads baked into her stretches. Six materials more in the
  kit (three finishes, casting and not), written with her shell's when her ports' light moves
  by `paints::PORTS_SETTLED`. The steamer's fittings gather to 2287 placements (2282 before).
- Her casings' shut leaves are not hinged: `fitted`'s leaf test counts them apart.
- Her body: `house_trim` works a casing face's dressing out once more for its straps (her
  boxes, stairs, rails, decks and openings near it filtered once a face).
- Drawing only: nothing here is read by the match or held off by a body.
- Deterministic: her data alone, and a hash of each window's place for its blind.
- The looks' baseline changes where her houses are seen from her decks (`titanic-deck`,
  `titanic-dusk`, `small-titanic-deck`, `steamer-deck`, `tug-deck`, `barque-deck`) and where
  her stern is (`titanic-menu`, `titanic-outside-sinking`, `steamer-late`).
- Tests: `house_dressing` (every ship dressed, counts; clear before each piece, her deck under
  it; a roof's pieces on it and apart; the same each time), `stern_frame` (her rudder painted by
  height, `v` up from her boot line, `u` far from her shell's).
