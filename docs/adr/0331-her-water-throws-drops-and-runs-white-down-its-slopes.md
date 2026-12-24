# 0331 — Her water throws drops where it strikes, and runs white down its own slopes

Status: accepted (2026-12-22); extends 0247, 0312, 0316; amended 2026-12-22 (the swimmer's foam, in Consequences); revised by 0390 (the speeds spray is thrown at); revised by 0443 (its limits, and how often a crest throws)

Summary: Her water throws fine drops where it strikes a wall or breaks at a crest (`flood_spray`), each a ball lens; a running step kicks a small sheet and drops out of water up to the calf; water losing height down its own slope is white (`Pool::froth`, `FALLS`), and past the ripples' mesh beaten water still heaps; foam thins to a film on calm or shallow water, and glints no longer lie in a grid; preferred to main 24 times of 32

Changes: extends 0247, 0312, 0316

## Context

The reviewers of ADR 0316 named what was left: no spray where her water strikes walls and feet,
a steep smooth slope at a corridor's far end, rafts of foam that change shape faster than real
ones, glints in rows.

## Decision

1. **Water that strikes or breaks throws drops** (`drawing::flood_spray`). A column running into
   a wall, or beaten to a crest, near the eye, lets go fine drops along a ridge for 0.1 to 0.3 s:
   3 to 12 mm, many small and few large, 6,000 at most. Drops only: no mist, no sheet.
2. **A drop is a ball lens** (`water_color` in `sprites.wgsl`): it shows what is behind it turned
   over, bright and dark at its rim; one a few pixels wide shows that lens's mean, and is round.
3. **A running step kicks** a small sheet (`Crown::size`) and many fine drops out of water up to
   the calf, and none out of deeper; its torn clots, which read as straws, are gone.
4. **Water losing height down its own slope is white** (`FALLS` in `Pool::froth`), if it is deep
   enough to be a chute and not a front spreading over a floor.
5. **Past the ripples' mesh, beaten water still heaps**: the corners of the field's coarse mesh are
   moved by a chop of their own (`chop_at`), and foam there covers what its lumps would.
6. **Foam holds together and has a body**: of its picture's two copies, the one the current has
   folded gives way to the younger; on calm or thin water it is a film seen through, on beaten
   water whole lumps; its bubbles are finer and its relief deeper.
7. **The fine ripples' crests wander**, so that glints do not lie in a grid.

Held to main by blind reviews as ADR 0253 asks, 16 pairs and two new reviewers a round, over the
Titanic's court and corridor and, but for round 1, the tug's engine room:

| Round | Chosen over main | Realism of ten, new and main | Why |
|---|---|---|---|
| 1 | 22 of 32 | 5.4, 4.8 | kicks of straws, foam kinked at a door |
| 2 | 21 of 32 | 5.2, 4.9 | foam an opaque sheet on calm water, a bare sill |
| 3 | 23 of 32 | 5.3, 4.9 | a white arc round a wader's legs, wide bubbles |
| 4 | **24 of 32** | 5.5, 4.9 | as merged; both chose the same 12 pairs of 16 |

By scene in round 4: down the corridor by a swimmer's eyes 6 of 6, the court's door 6 of 6, wading
in the tug 4 of 4, a run over the court 4 of 6, wading in the corridor 4 of 8, the tug's calm water
0 of 2.

Tried and taken back: puffs of mist, which read as a lens out of focus; one drop a column, which
read as scratches; round clumps; sheets off the walls, which read as cut lace; a foam carried 1.7 s
before it begins again, which sheared into marbling along a door.

## Consequences

- About as much of the GPU: over the court 21.9 ms busy against main's 21.5 to 21.8, in the corridor
  up to 26 ms against 28 (RTX 5070 laptop, 1920 by 1080, alone on the GPU). The processor was shared
  with other work: beside it the corridor's median frame was 26.1 and 27.1 ms against main's 24.2
  and 26.5, so the drops may cost up to 2 ms there; not measured on an idle machine.
- Lost to main in every review of round 4, and next: foam over a swimmer in the corridor (two
  moments; frame by frame it is mostly the eye and the swimmer passing a whole raft, not foam that
  comes and goes, as first written here), one large raft on the tug's calm water, a door's
  sill bare for a moment. Part of the arc round a wader's legs is left, its cause not found.
- No reviewer took any of it for footage. Named in both versions: foam as flat as a picture, a
  waterline on walls and doors like a pane's rim, hard-edged reflections on a film, a scalloped stain.
