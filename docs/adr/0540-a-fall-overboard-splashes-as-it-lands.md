# 0540 — A fall overboard splashes as it lands, and its water falls in

Status: accepted (2026-12-25); extended by 0628 (clear peaks fall in too); extended by 0640 (what is too steep falls, holes too)

Summary: A seat's splash waits until its feet as drawn are in the drawn sea, 6 ticks at most (`SinkingScene::splashes`); the crater it leaves is about a body wide, and white water heaped over the sea loses its height at once (`HEAP_FALLS`, `wakes.wgsl`), so no smooth white heap stands up where someone fell; drawn only

Changes: extends 0167 (the sea stirred by what moves in it)

## Context

Filmed close by on the steamer, someone falling overboard had two faults.

- The whole splash was there a frame before them, their feet still over the sea. A step's cues
  play as its drawing starts, from where the step before left the body, and a fall from a deck goes
  half a metre a step.
- Then the crater closed as a smooth white heap, half a metre high and wider than a person,
  for half a second. The sea near the eye is waves alone: what is driven down comes up as high.

## Decision

1. **A seat's splash waits for its feet.** Told, it is held until the feet drawn are under the
   drawn sea's swell, or 6 ticks past its own. Its sound does not wait: it is one tick early.
2. **The crater is 0.3 to 0.5 m in radius**, from 0.35 to 0.8, driven down at 2 m/s, from 2.6.
3. **White water over 6 cm high falls in on itself**, all the faster up to 25 cm. It is half air.
   Clear water is waves as before, and so is foam that lies flat.

## Consequences

- Crates and wreckage splash through the same crater, and so are narrower too.
- The heap's fall holds for all the sea near the eye, the intro film's as well: where it is white
  and high along her side, it now stands lower.
- Tried first: the narrower crater alone. The heap was a cone, as high as before.
