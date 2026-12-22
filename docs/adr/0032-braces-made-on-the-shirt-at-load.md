# 0032 — A hand's braces made on his shirt as his figure is loaded

Status: accepted (2026-12-06)

Summary: A hand's braces made on his shirt as his figure is loaded

## Context

Close up (0.5–1.5 m, in a fight), a hand's braces read as dark paper strips floating in front
of him: a gap between strap and shirt, straps cutting straight across the shirt's folds, their
lower ends loose rectangles over the trousers, and straps left where the chest was as the arms
came up.

The figures' `Braces` mesh is the Unity repo's (`tools/figures/dress.py`, `braces()`), cast onto
the T-posed shirt: per strap a row of two corners 34 mm apart every 3 cm along a fixed path (up
the front from 1.045 m to 1.30 m, over the shoulder, down the back), each row lifted along the
shirt's normal at its middle. Measured on the four men's files (CPU, bind pose and posed by the
clips and a bend; `straps::tests` print it):

- **Offset** (the cause of the gap): the 9 mm lift meant for where the strap crosses the shirt's
  front was used along the whole strap; with each row's two corners on a straight line across a
  curved chest, corners stood 9 mm off the cloth (median), 15 mm (95th hundredth), 16 mm at most,
  and the same posed: 9–10 mm, 13–17 mm.
- **Coarse rows** (the folds): one row each 3 cm, straight quads over the folds between.
- **Short ends** (the rectangles): the path stopped at 1.045 m, 2–5 cm over the trousers' top,
  a square end in the air.
- **Broken strips** on the stout and the slight: some rays went through gaps in the shirt (where it
  is open under its front, and between its front and its neckband) and met its inside; the rows
  are joined out of order, so sheets 41–43 cm long run from the small of the back through the
  body to the shoulder.
- Not the cause: skinning. Each corner has the weights of the shirt corner nearest its row's
  middle, within 0.05 (median) of the shirt's own there; the straps are drawn with the shirt's
  palette, so the sway's bend (ADR 0023) moves them with it. Nor morphs: each build is its own
  file with its own braces, and the face shapes touch only the head. The other made pieces were
  checked too and are left: the cap, bowler and hat are rigid on the head as hats are, the
  waistcoat a shell weighed from its four nearest shirt corners, the cuffs tubes weighed to the
  forearm and hand, the skirt hung by its own (`skirt_hang`).

## Decision

`game/client/src/straps.rs`, run on each figure as `People::new` loads it, before it is
uploaded (`lay_braces`):

- Each strap is cast again along `dress.py`'s path onto the hand's clothes as the game has them
  (`Hand`, `HandFront`, `HandBand`), each ray's middle the first of the clothes met if seen from
  outside (a ray through a gap meets their inside first and is passed over, as is one landing
  further from the last middle than its steps could carry it). The path runs from 15 mm under
  the trousers' top in front, where braces button on, to the same behind.
- Each corner is cast along the strap's normal onto the outermost of the clothes and put 2.5 mm
  off them along their normal there, with that normal, and with the clothes' own skin at that
  point: the hit triangle's three corners' weights blended by the point's shares, the four
  heaviest kept.
- The near strap (`Braces`) has each quad split in four twice (8 mm); each corner so made is
  settled as a taut strap lies, onto the cloth where it is at most 6 mm under the line between
  its laid neighbours (a fold) or over it, and left on the line over a deeper drop (the step at
  the top of the shirt's front, about 2.5 cm). The far strap (`Braces_LOD1`, which the file never
  had) is the rows as cast, 4 mm off for the thinned shirt it is drawn with.
- Only the file's material for the braces is kept. It is all plain arithmetic in a fixed order:
  the same files make the same braces.

## Consequences

- Bind pose: corners 2.5 mm off (median and 95th hundredth), triangles' middles 2.5 / 3.0–3.3 mm;
  up to 13–26 mm only where a strap bridges the step at the top of the shirt's front. Posed (the
  Brace guard, Windup, Shove, Climb, Walk and Stagger, with and without arms raised 50° by a
  bend): 2.3–2.5 mm median, 2.6–3.3 mm at the 95th hundredth. Up to 1.5% of corners, at a
  strap's outer edge where the shirt bunches as the arms come forward, have the shirt come over
  them by up to 1 cm.
- Each strap ends over the waistband, 2–6 cm below the trousers' top.
- The near braces are 2,528–2,624 triangles a man (were 136), the far 158–164; a hand in braces
  far off draws the far ones (`worn_parts` picks `Braces_LOD1` as it does any `_LOD1`).
- The asset cache is unchanged (the braces are remade at load, a few milliseconds a figure), so
  nothing rebakes. A file whose braces or shirt change is remade the same way the next time it
  loads.
- The looks baseline changes wherever a hand in braces is in a shot.
