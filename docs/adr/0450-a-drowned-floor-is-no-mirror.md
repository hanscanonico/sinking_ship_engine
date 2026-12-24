# 0450 — A drowned floor is no mirror

Status: accepted (2026-12-24)

Summary: Floors, walls and wares some half a metre under her water no longer mirror the room as varnish in air does (`Soaked.drowned` in `wet_map.wgsl`, `wet_roughness` in `pbr.wgsl`): every lamp of the Titanic's corridor was mirrored whole in its drowned planks and seen through the flood, the white and orange "stray object" and the "turquoise fleck by the hand" of review after review; a repair, not held to the 24 of 32

Changes: extends 0159 (what her water has wet)

## Context

Reviewers named two things on the corridor's flood again and again: a small white and orange blob near the
eye, and a turquoise fleck by the right hand. Enlarged, each is a lamp's globe with its brass cap, upside
down. With the water left out of the picture, they lie in a row on the floor: what water has wet is given a
film's shine (0.05 rough), and a floor two feet under was given it too. Seen through the water, it is green.

Varnish against water mirrors about a tenth of what it does against air.

## Decision

- What is drowned is at least 0.6 rough, which is past what the screen's reflections are traced for, and
  mirrors a tenth as much. Metal is left its own mirror.
- It is drowned where water stands now (its damp is whole, and is not two seconds after it drains) and
  0.42 to 0.57 m under the mark. The map holds no level, only the mark, which a slap leaves up to 0.42 m
  over the water.

## How it was judged

By eye, on films before and after of the corridor, the squash court and the tug. Blob and fleck are gone.
A first build took a floor for drowned 0.12 m under its mark: the court's floor, under a thin film, lost
the runner's reflection.

## Consequences

- Water between a few centimetres and half a metre deep still shows its floor's false mirror. In the tug a
  trace of it is left near the eye. The level itself in the map would mend that.
- The bright turquoise patch under the Titanic's grand stair is something else, and is still there.
- It was not timed: two smoothsteps where a wet surface is drawn.
