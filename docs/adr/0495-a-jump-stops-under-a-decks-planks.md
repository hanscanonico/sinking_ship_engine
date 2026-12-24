# 0495 — A jump stops under a deck's planks

Status: accepted (2026-12-24)

Summary: A body rising in the air stops with its head under a deck's planks as they are drawn, `deck_thickness` under the deck's height (`Surfaces::planked_ceiling`), not at the height itself, 0.2 m up inside them, where its eye saw the deck above through her planks; ours only (`foot_round`), and under a deck too low for it standing it rises no further and is not put down

## Context

Filmed in the steamer's hold, 2.6 m high: at the top of every jump the view went into the main
deck and showed the open sky for two or three ticks. A deck is a plane to the sim and a slab 0.2 m
deep as drawn. On its feet a body's eye ducks for the slab (ADR 0079); in the air it had its whole
height.

## Decision

- **The body stops**, not the eye alone: a head that meets planks and goes on into them is what was
  wrong, and an eye that ducks in a jump would hide it from the player only.
- Only a rise is stopped so (`Movement::ceilings`). Head room to walk, crawl, swim or climb out is
  still told to the deck's height: taking 0.2 m there would shut ways she has.
- Ramps, blockers, stows and lifts already end where they are drawn.

## Consequences

- A jump in a room under 2.8 m high is up to 0.2 m lower, and shorter with it: 0.7 m, not 0.9, in
  the steamer's hold; 0.3 m, not 0.5, in her wheelhouse.
- The quick soak's 20 digests and the bots' goldens are the same, so no long soak was run.
