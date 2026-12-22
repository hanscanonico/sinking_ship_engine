# 0255 — Her free-standing furniture is loose: box-shaped props

Status: accepted (2026-12-19); revised by 0280, 0281

Summary: Her free-standing furniture is loose: a blocker of her data marked `"loose": true` (tables, desks, benches, settees, armchairs, chairs) gets a prop of kind `furniture` for a match and is itself no longer solid (`ShipLayout::loosen`, `ShipBlocker::prop`); a prop may be a box that never turns (`ShipProp::half`), met by what it meets grown by its half, a circle's paths unchanged bit for bit; boxes flush with a wall or pinned by her slope rest, and are asked again only as their neighbours move; the client draws each where the match has it (the Titanic: 708 boxes loose beside 594 props)

## Context

The owner, in the Titanic's first-class lounge (report `2026-12-19_16-49-04`): "the objects in
this room should move". Her armchairs, settees and tables were blockers: a body walked into
them as into a wall, a shove passed nothing to them, and they stood where her data put them
while she listed and flooded round them. Only her dining saloon's tables and chairs, her cargo
and her lifebuoys were props, and a prop was a circle.

## Decision

- **A blocker of her data may be marked `"loose": true`.** Her data keeps one list of boxes.
  The furnisher writes the mark on the loose kinds it makes; `cargo run -p drawing --example
  loosen -- --write` marks those placed by hand.
- **Loose kinds**: table, card table, writing desk, mess table, bench, settee, armchair, chair
  (`FurnitureKind::loose`). Fixed: berths, baths, basins, WCs, counters, ranges, ovens,
  shelves, presses, machines, a barber's chair.
- **A match loads them as props** (`ShipLayout::loosen`, called by `Fleet::layout` and the
  match rules' own ship): each loose box gets one prop of kind `furniture`, the last of her
  props in her data's order. The box stays in `blockers`, where it was, holding its prop's
  index (`ShipBlocker::prop`): the drawing, the furnisher, the room check and everything keyed
  by a blocker's place in the list read her as written. The sim passes by a box a prop stands
  for (`ShipBlocker::is_solid`): its grid of solids, the eye's clearance, the bots' floors, a
  fallen funnel's rest.
- **A prop may be a box** (`ShipProp::half`): its inner half along her x and z, its corners
  rounded by its radius. It never turns. It meets the world by what it meets grown by its half
  (a box against a box is a point against a larger box), so the routines a circle uses serve it:
  her blockers, slabs and their seams, her rails (each by how far the box reaches across it),
  other props, bodies, shoves (landing on its near side, not its middle), lids, the sea. A
  circle has a half of nought and takes the paths it took, bit for bit: the reference's goldens
  and the digests of ships without loose furniture do not move.
- **Its weight, grip and friction are its kind's** (`PropKind::loosened`,
  `data/props/furniture.json`): its mass its box's volume by a density (80 kg/m³), a friction
  of 8 m/s² and a grip of 24°, the slope at which her gravity (20 m/s²) first outdoes that
  friction. It floats once `sunk_share` of its height is under: a kind's draft is a length, and
  furniture is of every height.
- **Boxes cost what they do, not what they number** (`Hazards`). Three rules, for boxes only:
  - *Flush is at rest.* Her data stands furniture against her walls and against its
    neighbours. A box no more than 0.1 mm into what it touches rests (`FLUSH`); a round prop
    touching anything never did, and still does not.
  - *Pinned is at rest.* A box her slope pulls, held from both sides of the pull by what it
    met this tick and no further on than it was, rests where it is (`pinned`); afloat, it is
    left where it is and only rides the water (`still`). Each is looked at again every 8 ticks,
    square by square of 8 m (`NAP`, `NAP_SQUARE`), and at once when something moves it.
  - *Asked once, then as its neighbours move.* A round prop is asked what holds it in each of
    the four contact passes while any prop is held, as the reference does. A box is asked in
    the first, and after it only while it or a prop standing by it was moved (`due`).
  The sub-steps of a tick are counted by a box's thinner side, not by its corners' rounding.
  A resting prop wakes only its neighbours at its own height: her decks lie one over another.
- **It is drawn by its own models where the match has it**: a loose box's placements carry its
  prop (`Placement::loose`), are never baked into her stretches, and the client moves them by
  the prop's slide from where it stood (`loose_furniture`), turned a little by how far it slid
  and leaning afloat; within 60 m of the eye, as her rooms' contents are. Outside a match they
  stand where her data has them.

## Consequences

- The Titanic: 708 loose boxes (267 armchairs, 145 settees, 81 mess tables, 78 tables, 72
  writing desks, 42 chairs, 15 card tables, 8 benches) beside her 594 props; the freighter 36,
  the ferry 12, the barque 4, the trawler 2. The steamer, the tug and the flat deck have none.
- A seat walking into an armchair pushes it along and is slowed by its weight; a shove sends
  it; it slides when she lists past its grip, piles against her walls, and floats off.
- The bots walk her rooms as open floor and meet her furniture as they meet her saloon's
  tables.
- Three Titanic matches of eight bots, each tick timed (p50 / p99 / longest): 1.33 / 11.94 /
  21.4 ms with her furniture fixed; 7.59 / 55.7 / 107.8 ms loose before the three rules; 2.35 /
  17.66 / 34.0 ms with them. Half the difference at the median is in the bots' frames (1.3
  against 0.8 ms for the eight); the rest is her plunge, where every prop she has is adrift.
- The soak's digests move for the barque, the ferry and the trawler (their matches differ from
  the first push); the steamer's and the tug's are the same. Our own goldens for the bots'
  floors and ways are rewritten: a loose box is floor to them.
- Known limits: a box meets a door leaf and a fallen funnel as the circle within its shorter
  side; it never turns, so a long table slid across a room keeps its heading; fast, it breaks
  a rail as her cargo does; a pinned box whose hold leaves it starts after it by up to 8 ticks.
