# 0400 — What a close lens asked of people and panes

Status: accepted (2026-12-23); revised by 0421, 0431, 0438, 0527, 0557

Summary: intro film's faces a metre from the lens: hair laid in locks the shader parts into hairs (`Shading::Hair { locks }`, `film_hair.py`), hair cut at ears and nape, teeth and tongue hung from the lips, moves and features of their own; and what a match keeps of it: sheer brows and lashes, light through ears and nostrils only, a sheen that faces its lamp, a room behind each lit pane

Changes: extends 0369, revises 0039 (thin skin, the cloth's sheen, hair cut out of its alpha), revises 0034 (what a lit pane shows)

## Context

The figures were made to be brawled with at five metres. A film cuts to a face at one: reviewers
wrote of lacquered shells for hair, grey pegs for teeth, wax for skin, a black hole where a coat
faced its lamp, and windows that were blank peach boxes.

## Decision

For the film's people alone:

1. **Hair in locks.** Over a head's shell lie strips combed the way it grows, from a little before
   its line so that it has no edge. A strip's `u` is its number and how far across it, its `v`
   how far from its root; the shader draws hairs of their own breadth, length and tone in it, by
   twos and fours as they get finer than a pixel, and settles to their mean past that. A bare head
   is cut at the ears and the nape, sideburns feathered; under a cap a fringe of short locks.
2. **Faces that move**: MakeHuman's own expression targets laid on each figure (`film_faces.py`),
   teeth and a tongue hung from where the lips meet, their picture freed of the shade painted on
   it (`film_teeth.py`): the light is ours to cast.
3. **Moves made for the shot** (`film_moves.py`), told as one would say them (where a limb points,
   where a hand is held), over the free library's.

In a match too:

4. **Skin lets light through where there is air behind it**: an ear, a nostril's wing. Its
   thinness was measured to the next face behind, so lips over a mouth and lids over a socket
   glowed; now rays from there must get out of the head.
5. **A dark coat facing both its lamp and the eye keeps a sheen** (`SHEEN_FILL`): the fibres' ends
   stand up to the light too.
6. **Brows and lashes are as thin as their alpha** (`Hair::sheer`), drawn in that share of frames.
7. **A lit pane shows a room**: walls, a dado, a lamp and tied curtains worked out from the way it
   is looked through, whose mean is the light the pane was told to give. Past 6 cm to a pixel it is
   the plain glow it was.

## Consequences

- A lock costs a strip of a few faces: a head is 6 to 10 thousand, worn by the film's people only.
- One head in locks serves one figure: a new cut is made in `film_hair.py` and exported again.
- The looks' lit panes and dark coats changed with 5 and 7 (`looks/baseline`).
