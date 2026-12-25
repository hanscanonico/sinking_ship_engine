# 0077 — Her water's edges: thinned where it meets her, kept in its room, clear of what stands in it

Status: accepted (2026-12-10); revised by 0159, 0169; extended by 0547 (nor thinned on a crest that looks away)

Summary: Her water's edges: thinned to nothing where it meets her (a scum line, not a plate), its sheet run to its waterline, a pour cut to its room, what stands in it kept out of its blur, ripples in groups

Changes: revises 0028 item 4 (its edge, its ripples, its murk) and 0055 (a pour's room)

## Context

The owner saw her water inside as buggy, in a Titanic match (the replay
`2026-12-10_20-41-18_titanic_1518050930`, E deck, 06:17 to 06:40). Opened there, it showed:

- **A jagged edge** wherever her water met a wall or a floor. The sheet is cut by the depth
  test alone, a hard edge; water writes the reactive mask (ADR 0037), so TAA keeps no history
  on it and the edge stays stepped.
- **A pale plate over a shallow deck.** The scum (ADR 0028 item 4) lay wherever the floor was
  within `contact` (5 cm) under the face. She trims 1 to 3 degrees for most of a match: a deck
  comes out of her water at 2 to 5 cm a metre, and the "line" was metres wide.
- **The sheet stopped short of its waterline.** `InnerWater::sheet` joins stations 0.5 m apart
  and dropped the last strip, where the water runs out between two of them.
- **A cream disc hanging in a dry passage.** A leaking pocket's bubbles lie on the water of the
  cell over it, 1.2 m wide, "kept in its room" (`Placed::room`). The client never read the
  room: the disc lay across the passage beside that cell, a metre over its floor.
- **A halo round a hand or a leg in the water.** The murk's blur took its taps from whatever
  was drawn there, the hand in front of the water included; and a bent view that landed on the
  hand fell back at once to the straight one, a wide band of unbent floor round it.
- **Ripples in ranks.** Five waves of fixed heights and lines: a wall's foot seen through them
  was a regular zigzag.

## Decision

1. **Its edge thins to nothing** (`clear.wgsl`, `water_out`). The depth under the face is read
   at the next pixel across and the next down as well (two more depth loads, only within
   `contact` and a little more of the edge). That gives how fast the water deepens across its
   face. The scum's band is as deep as makes it `SCUM_WIDE` (5 cm) wide on the face, at least
   `SCUM_PX` (2) pixels, at most `contact`: a line on a deck as on a wall. The water's own
   alpha rises from nothing over `EDGE_THIN` (half) of that band, never over less than
   `EDGE_PX` (1.5) pixels. A step over `EDGE_STEP_MOST` (5 cm) a pixel is another surface, not
   a slope.
2. **A sheet runs to its waterline** (`InnerWater::waterline`). Where a cell's water spans
   something at one station and nothing at the next, the station where it ends is found
   between them by halving, to `WATERLINE` (5 mm), and the sheet is drawn to it.
3. **A pour is cut to its room** (`sinking::water::pour_meshes`). A sheet whose corners do not
   all lie in its room's box (2 cm of slack) has its triangles cut to the box, each new
   corner's flow and uv read between the two it lies between. `pour_plan::ANYWHERE` cuts
   nothing, and a sheet wholly inside is written as before.
4. **What stands in front of the water stays out of it.** A tap of the murk's blur that lands
   on something nearer than the face (its depth against the fragment's) takes the middle tap's
   colour. A bent view that lands in front of the water is tried again half as far, then a
   quarter (`BEND_TRIES` 3), before the straight view.
5. **Ripples in groups** (`water_ripples`). Two slow noises, `GROUP` (2.7) times the longest
   wave across and drifting, give each wave its height there (`GROUP_LOW` 0.45 to 1.55 of its
   mean) and bend its crests (`GROUP_BEND`, 0.35 of a turn at most). The mean steepness is as
   before.

## Consequences

- Cost, on water's fragments only: two noise taps a ripple set (four where it flows), four
  depth loads for the murk, two more near an edge, and up to two more bent views where
  something stands in the water.
- Water thinner than its edge's band shows less: a film a few millimetres deep at the very
  waterline is not drawn.
- The bent view's steps show as fine bands close round a hand; far narrower than the halo was.
- The 17 fixed looks are unchanged (none shows water inside her). Checked by eye on the replay
  above, before and after, at 06:17.5, 06:31.4, 06:36, 14:25.4 and 16:21.4, and in
  `examples/water_shots.rs`.
- A spreading cell's sheet (`InnerWater::layer`, strips 0.125 m) still ends squared at a
  strip's middle where its spans part.
