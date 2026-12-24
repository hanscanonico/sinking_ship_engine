# 0179 — Water has a body where it is thrown, where it is touched, and where it steps down

Status: accepted (2026-12-17); revised by 0185, 0197, 0231, 0247, 0437

Summary: Water has a body where it is thrown, where it is touched, and where it steps down: a sheet flung up round a landing (`crown`, `Flow::Thrown`), rings from every touch (`water_rings`), a stairwell's water run down its treads (`flood_stairs`, `stair_steps`), spray at a pour's foot (`pour_spray`), one shimmering mirror from under, wet edges without teeth; a filmed run waits for its water

Changes: revises 0121 (what `--record` waits for), 0159 (froth, the wet map's reading, stairwells), 0161 (the face from below), 0169 (a fall's strands), 0170 (the crown), 0171 (under stairs) and 0172 (where a pour hangs; hands)

## Context

A reviewer who knew nothing of the game was shown stills of it beside ADR 0172's work, and named
what still gave the water away: splashes were scratches, bodies stood in it without a mark round
them, a stairwell's pour hung in the air beside its stair, falls were ruled lines with sticks at
their feet, and from under, the surface was a torn picture of the room.

## Decision

1. **A fall throws up a sheet** (`drawing::crown`). Round a body that lands in water stands a mesh
   whose every point flies on its own path: its rim leaves first and fastest, folds, and falls
   back. `Flow::Thrown` draws it clear, torn from the rim down into threads (`thrown_face`), by
   the share of its life gone; its torn edge is a round cord, not a white line. Drops and torn sheets (ADR 0170) fly off it, fewer than before.
2. **What touches the water sends out rings**: steps, strokes, landings, drips, and a body that
   only stands. So do the player's own hands, which a stroke inside her now reaches under the face
   with, as at sea (`size_of`), to at most 1.6 of their pose and
   0.2 m lower (`short_of`). The 24 best seen go to `wet_map`'s uniform and bend the face (`water_rings`).
   They are not in the sim's water, nor the field's: they push nothing.
3. **Water over a stairwell runs down its stair.** The field takes it in at the stair's head by
   how high it stands over the hole, not by the sim's flow, which is nought once both are full;
   strings hold it on the flight. `flood_stairs` lays it on each tread, over the nosing and down
   to the next, from the steps `stair_fittings` draws (`stair_steps`); each riser's sheet goes in
   the falls' mesh and is drawn as one. No pour hangs where a stair takes the water, nor between
   two drawn waters less than 0.4 m apart, and the floor's own water is laid under it.
4. **Pours throw spray** where they land inside (`pour_spray`): drops, a few torn sheets, a low
   mist. A fall's strands wander, cross and come over the lip in lumps.
5. **From under, the face is one mirror**: rays off the frame fold back into it and shimmer, the
   swimmer's own arms left out: a ray hid by them meets the upright that
   stands over them, where it goes on down. From over, a look that meets a hand goes on past it.
6. **The water's edges lie still.** A floor's wetness is read round each point, not at its column,
   whose steps showed as teeth. Froth is compared only over the sill between two columns, so water
   beyond a wall does not whiten this side's. Standing water is calm at the eye (`flood_calm`), and
   bodies sweep only the depth they stand in.
7. **Foam stays sharp.** Its two copies, carried by the flow, are blended without losing contrast
   (`field_foam`); its bumps light the foam only, not the water's mirror.
8. **A lit ship's streaks part.** Cabins are lit unevenly (`side_lights`), so the sea mirrors
   streaks, not one sheet. What stands in the sea, ice or wreckage, has a torn wash about it
   (`off_solid`); her own side keeps its skirt (ADR 0048) and takes none.
9. **A filmed run waits for its water.** With `--record`, each frame takes the water made for it,
   so two films of one moment are the same and can be compared; live, it takes the latest made.

## Consequences

- The rings cost a walk over at most 24 of them at each pixel of her water, none past the last.
- A stair too small to be given steps (`StairSteps::of`) is plain floor to the field.
- A pour that a stair replaces is silent in `pour_spray` too: the stair throws no spray yet.
