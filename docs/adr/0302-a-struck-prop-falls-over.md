# 0302 — A struck prop falls over

Status: accepted (2026-12-21)

Summary: A light, slender prop (a chair, luggage, folded chairs, a mop and bucket) a shove, a thrown body or her cargo sends at 3 m/s falls over along her x or z and lies in the box it lies in, drawn going over in 10 ticks with a thud; walked into, it stands

## Context

A prop had a place and a speed and nothing else: shoved, hit by a thrown body or by her
cargo, a dining chair slid away upright, as a block on ice would. ADR 0283 leans what is
drawn of it the way it slides, by 4 degrees at most. Nothing she carries ever went over,
and a saloon after a brawl looked as it did before it.

## Decision

A light, slender prop a strike sends fast enough falls over, and stays fallen.

- **Which.** A prop of a solid, `harmless` kind (what is too light to strike anyone),
  taller than 1.7 times its width along her x or her z (`ShipProp::lying`). In her data
  today: her 472 dining chairs, luggage, folded chairs, a mop and bucket. A table, a
  barrel, a crate, a deck chair are too squat; her loosened furniture (kind `furniture`)
  is boxes of one piece and never falls.
- **When.** A shove landing on it, a staggered body flying into it, or another prop
  striking it changes its speed by `fall_over_speed` (3 m/s; 0 under the reference's
  rules: never) along a way it can lie. A body walking into it pushes it and it stands.
- **How it lies.** `PropState.fell` says the way: toward her x, back along it, toward
  her z, back (1 to 4), and `fell_at` the tick. Its box becomes the one it lies in
  (`ShipProp::laid`): half its height each way along the fall, its own width across, as
  high as it was wide. `PropStands` and the hazards read that box, so her walls, other
  props, bodies and shoves meet what is drawn. It is not stood up again.
- **Drawn.** Over 10 ticks it goes over about its middle, its low edge on her floor,
  turning square to her as it goes (a slid chair is drawn turned; its box is not). A
  thud sounds as it meets her floor.

Four ways, not any: her boxes are along her axes, and a chair drawn lying across a box
that does not turn would lie in her wall.

Tried first: the fall as drawn only, over an unchanged round box. The chair's back lay
0.2 m into the wall it slid to.

## Consequences

- Two more rows in a prop's snapshot (`fell`, `fell_at`): the wire's pinned bytes, the
  bots' own goldens, every soak digest and the rules' hashes move; replays recorded
  before no longer play, as with every rule added.
- Bots over 1,920 matches against the same main: distinct bots stuck 98 to 94, shoves
  landed +0.3%, bonuses taken +0.3%, seats out the same, thrown +0.2%.
- A fallen chair is 0.5 m high where it stood 0.9: still over a step, so it is walked
  round or pushed as before.
- Owed: the wares' fall seen in the game (their drawing is held by a test only); a
  thing falling as she lists, or pulled over by water.
