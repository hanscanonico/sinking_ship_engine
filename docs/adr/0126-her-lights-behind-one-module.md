# 0126 — Her lights behind one module: a frame of them as plain values

Status: accepted (2026-12-13)

Summary: Her lights behind one module: `client/src/her_lights` takes her placing, the pose shown, the eye, the sun, her mains and the night, and gives a frame of her lights as plain values (`Lit`: local lights, the eye's fill, materials' glows, her long glow, the day's rooms), applied by `her_lights::apply`; photometry in one place, light ids from one table (the sinking view's fires and pocket among them), her lamps' swing paired with their glass inside it; a pure refactor

Changes: revises 0042 (where her glow, panes, deck lamps and mains dimming live)

## Context

Her lights are one thing to the player: her lamps and their glass, the lights on her open decks,
her lit panes, her ports and what glows behind them, her long glow at night, the day let into her
rooms and the eye's fill. `game/drawing` plans each of them (`ship_lamps`, `lamp_hang`,
`lamp_swing`, `deck_lights`, `lit_panes`, `dusk`, `room_daylight`, `eye_fill`), and those
planners stay as they are. The client put them back together across a dozen modules:
`lamps.rs`, `deck_lamps.rs`, `lit_panes.rs`, `night.rs`, `daylight.rs`, the lamps' half of
`swinging.rs`, `paints.rs`'s ports, `kit.rs`'s finishes lit with them, and `Dressing` and `Play`
calling each in turn (`lit_and_lamps`, `swing`, `lights`, `light_ports`, `light_night`,
`light_rooms`, `light_lamps`, `eye_fill`, `set_mains`).

- The same photometry was written out again and again: `kelvin(ship_lamps::KELVIN)` in seven
  places, the emergency's share of a lamp's lumens in two, candelas over a disc of glass in two.
- Light ids were kept apart by hand and a comment: lamps `2 × lamp`, deck lights from `1 << 36`,
  furnace fires from `1 << 41` (`sinking/gpu.rs`), the pocket's `1 << 42` (`sinking/water.rs`),
  the eye's fill `1 << 44` (`play.rs`).
- `Lamps` and `Swinging` were wired to each other both ways through closures in `Dressing`: the
  swing asked the lamps what power each glass shows, the lamps asked the swing where each light
  hangs.
- Her mains dimming a glass (`lamps::mains_power`, ADR 0042 item 9) and the pairing of a swung
  fitting with its lamp were in no one's interface; the deck lights and the daylight had no tests,
  only the looks' baseline saw them.

## Decision

1. **`game/client/src/her_lights/`** is her lights. `HerLights::frame(&Now, &mut items) -> Lit`
   takes her placing (her matrix, the piece of her at a length, `swinging::Rolling`), the match's
   pose shown (none before a match), the eye, the sun's height, her mains (`dusk::mains`), night or
   not, and whether her panes, ports, deck lights and glow are shown at all (a shot's only with
   `--time`, as before: ADR 0042 item 10). It pushes her lamps' fittings, deck lamps and panes into
   the frame's items, in the order they were drawn before, and returns the rest as plain values:
   her local lights, the eye's fill apart (the window lights it before her sinking's lights, a shot
   after them, as before), the materials' glows written again (`Emission`: an emissive, or her
   livery's ports lit), her long glow at night (`Glow`), and the rooms and openings the day comes
   in by. `HerLights::tick` reads her power at each tick shown.
2. **The edge is thin**: `her_lights::apply(r, &lit, &mut lighting)` writes the glows into the
   materials, the long glow into the `Lighting` and the rooms into the renderer; `Play` and the
   shot set her local lights with her sinking's. Her CPU half is made off the window
   (`her_lights::Planned`: her lamps planned, her rooms' daylight, her glow's line); her GPU half
   is sewn where it was (`Planned::hanging` and `Panes::sew` with her fittings, `DeckLooks::sew`
   after them), so every mesh and material is made in the order it was.
3. **Photometry in one place** (`her_lights::photometry`): a lamp's colour from its kelvin, her
   lining's colour, the emergency's share, nits as candelas over an area, a disc's area, a lamp's
   glass on each power, the power a glass shows under her mains (`shown_power`, `MAINS_DIM`), a
   port's glow. What glows with her ports (`ports_lit`, the finishes behind them, `PORTS_SETTLED`)
   moved from `paints.rs` and `kit.rs` to `her_lights::ports`; her livery's block stays the
   client's, in `livery.rs` (ADR 0066).
4. **Light ids from one table** (`her_lights::ids`): the ranges `LAMPS`, `DECK`, `FIRES`,
   `POCKET` and `EYE_FILL` declared together, the same numbers as before; the sinking view's fires
   and pocket take theirs from it. A test holds the ranges apart and every ship's lamps and deck
   lights within theirs; another, that no two lights of a frame share an id.
5. **The swing and the glass paired inside the module**: her lamps' pendulums left `Swinging` for
   `her_lights::Hanging`, which asks `Lamps` for each glass's power and gives `Lamps` each light's
   swung place, both inside `HerLights::frame`. `Swinging` keeps the hinged things; what both feel
   of her motion is `swinging::Felt`, one each, ticked alike, and the placing both are swung by is
   `swinging::Rolling`, made once a frame by `Placed::rolling`.
6. `lamps.rs`, `deck_lamps.rs`, `lit_panes.rs`, `night.rs` and `daylight.rs` moved into the
   folder; `Dressing`'s seven fields and five methods for her lights became one
   (`Dressing::lights`, `Dressing::light`), `Play`'s `eye_fill` field and its `lights`,
   `eye_fill`, `light_ports`, `light_rooms` and `ports_lit` went, `light_night` kept only the
   night's exposure (`Play::expose`).

## Consequences

- A pure refactor: the same lights, in the same order, with the same ids, the same floats
  computed in the same order; the looks' baseline is to show no pixel changed.
- In the window, three things now happen a frame sooner than before, none in a shot: her panes
  are drawn with the glow written that frame (they waited a frame for it), her panes and deck lamps
  show from the first frame she is worn (`lit_shown` was set by the first frame's ports), and the
  day's rooms are placed with the piece plan as it stood before her sinking's frame rather than
  after it (one frame, the frame her parting plan arrives). The eye's fill lives with her drawing,
  not the window: a spare drawing taken back keeps its own.
- `her_lights` is tested on the CPU through `HerLights::frame`: ids, her mains out darkening her
  lamps, glass, panes, ports and glow, her deck lights placed on her piece and halved with her
  mains, a shot without `--time` lit by her lamps alone, the day coming into the eye's room only in
  a match.
- Her frame's lights as one plain value is the shape a later change to `Dressing` (her whole frame
  as one value applied in one place) consumes.
- Revises 0042 (items 6, 8 and 9: where her glow, panes, deck lamps and mains dimming live).
