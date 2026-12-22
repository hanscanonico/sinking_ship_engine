# 0335 — Fast water froths at her walls, and a wet wall drains in streaks

Status: accepted (2026-12-22); extends 0159, 0316, 0331

Summary: Deep fast water froths in ragged patches where it runs by a wall (`wall_laps`), in place of a bright line like a pane's rim; a wall's tide line has laps of many sizes, and a wet wall drains to streaks with spots flung over the line (`soaked_at`); foam has heaps in its relief; the sea's spray does not glow in her rooms, where its drops were blue-white dots; preferred to main 25 times of 32

Changes: extends 0159, 0316, 0331

## Context

The reviewers of ADR 0331 named, in both versions, a waterline on walls and doors like a pane's
rim, a scalloped stain over it, foam as flat as a picture, and blue-white dots in the tug's air.

## Decision

1. **Deep fast water froths where it runs by a wall** (`wall_beaten`, `wall_laps` in
   `clear.wgsl`): ragged patches of the foam's own picture in place of the bright line, which they
   break. Only from about a quarter of a metre deep and 0.8 m/s, and never quite opaque.
2. **A wall's tide line has many sizes** (`soaked_at` in `wet_map.wgsl`): long laps, a few splashed
   peaks, runs in places, an edge now soft and now sharp.
3. **A wet wall is not one tint**: it is soaked through near the water, drains to streaks at its
   top, and has spots flung over the line.
4. **Foam has heaps** as well as bubbles in its relief (`HEAP_BUMP`, `HEAP_RELIEF`).
5. **The sea's spray does not glow in her rooms** (`sprites.wgsl`): it glows for the day behind it,
   and drops of it that came into the tug's engine room were the blue-white dots. A card of the open air
   that hangs in one of her rooms now takes that room's light; her own sparks still glow.

Held to main by blind reviews as ADR 0253 asks, 16 pairs and two new reviewers a round, over the
Titanic's court and corridor and the tug's engine room:

| Round | Chosen over main | Realism of ten, new and main | Why |
|---|---|---|---|
| 1 | 23 of 32 | 5.3, 5.1 | froth as white scraps on doors in calm, shin-deep water |
| 2 | 20 of 32 | 5.4, 5.4 | the stain one smooth tint, read as a cast shadow |
| 3 | **25 of 32** | 5.6, 5.0 | as merged, but for point 5, made after it |

By scene in round 3: the court 12 of 12, the corridor by a swimmer's eyes 4 of 6, wading in it 5
of 8, the tug's calm water 2 of 2, wading in the tug 2 of 4. Both reviewers marked the last down for
one white dot, which point 5 removes; that was seen on film and not reviewed again.

## Consequences

- Shaders alone, and no dearer: in the corridor the GPU was busy 19.0 ms a frame against main's 19.8,
  its see-through pass 6.5 ms at most against 6.2 (medians over the run, RTX 5070 laptop, 1920 by
  1080, alone on the GPU). The processor was shared with other work, so frame times say nothing.
- The gain is at the walls. Both reviewers of round 3 found the open water nearly the same in both
  rows, and several pairs a coin toss.
- No reviewer took any of it for footage. Named in both versions, and next: the corridor's far
  water as a smooth steep hill that neither breaks nor throws spray, foam that is flat and changes
  shape faster than it drifts, a hard rim where water ends at an open door, hard-edged
  reflections on a film, a wet wall without a sheen.
