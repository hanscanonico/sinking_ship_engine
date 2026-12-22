# 0171 — Her water's drawn faults, as a stranger's eye found them

Status: accepted (2026-12-17); revised by 0172, 0179

Summary: Her water's faults as a stranger saw them: the decks' water laid far to near, water on under open stairs, reflections without holes, clouds soft in a rough sea, a pocket lit from under, drops shaded by thickness, murk with specks, foam gathered

Changes: revises 0028 (a pocket's glow; order within a mesh), 0159 (under stairs), 0161 (the murk), 0167 (the sky mirrored), 0169 (foam, small pours) and 0170 (drops; what it said of falls)

## Context

Four rounds on the water (ADR 0167 to 0170) were judged by whoever had made them. Twelve stills
given to a reviewer told only what each showed came back as below the bar, with faults that had
stood for days: some plain errors, some of taste.

## Decision

1. **The decks' water is laid far to near** (`FloodMesher::add` takes the eye). Water writes no
   depth (ADR 0028), which was harmless while it lay flat; since ADR 0159 a wave stands before the
   trough behind it, and the trough was drawn over it. On a grid, working in from both ends to the
   eye's own column is the painter's order, with nothing sorted.
2. **Water lies on under an open stair** (`Deck::under_stairs`). A column has one bed, the stair's,
   so water can run down it; the floor beneath was left dry however high the steps hung. The
   drawn face is carried under from either side. The pool's volumes do not change.
3. **A mirrored ray gone behind something takes that thing's colour** (`MIRROR_BEHIND`): giving
   none cut holes of its shape in the reflection.
4. **A cloud's edge in the sea is as wide as the sea's look is** (`CLOUD_EDGE`, `SKY_BLURRED`).
   The blur only dropped octaves, so each facet showed blue sky or brown cloud and nothing
   between: camouflage.
5. **A pocket's water is lit from under, not painted** (`pocketed`): it glowed a flat 1.5 nits
   over its whole face. The light now passes the face (less where it mirrors), in a faint net, at
   0.16 nits, and the water laps.
6. **Thrown water is shaded by its thickness**, not outlined at its rims, which made every drop a
   ringed disc.
7. **Under water is as thick as it looks from over it** (`THICK`), with specks adrift in it.
8. **Foam gathers** into streets with open water between; a pour's froth fades seen edge-on, and a
   pour falling under 12 cm is not drawn: each was a ruled line across the water before it.

9. **The eye's waterline is the drawn surface's** (`Immersion::lean`, `Soundings` read as the mesh
   smooths). It was level in her rooms, and the mesh is cut by the near plane: 5 cm from the eye,
   3 cm apart left a third of the view neither over the water nor in it.
10. **A look in her water is as wide as its slopes smear it**, up and down most (`MIRROR_WIDE`):
    one ray a pixel tore wherever rays side by side parted.
11. **Foam is bounded by how hard water breaks**, not by how long: a body well under whitens
    nothing (`SUNK`), deep water heaped up rolls on (`SPILLS_UNDER`), and water about to pass an
    opening churns on its near side too (`draw_off`), or foam ended at the bulkhead as if ruled.
12. **A pour is a body of water**, glassy off its lip and white as it falls (`FALL_BODY`,
    `FALL_WHITENS`), not a veil of threads.
13. **A landing's dust takes its room's light** (`DustInside`) and none rises from a wet floor: it
    was lit by the open sky, and shone white at their feet.
14. **Thrown water is clear** (`Sprite::wet`): its picture holds a normal and a thickness, so a
    drop is seen through, with a bright rim and a glint, and a sheet whitens only where thick. It
    was painted white, and read as pebbles. A stroke throws along the arm's sweep, not a tuft from
    one point.
15. **Rays are thrown a little aside each frame** (the mirror's, the bend's halving), so TAA blurs
    what one ray a pixel cut in steps; water climbs a wall it meets and catches the light there.

## Consequences

- ADR 0170 said a fall goes to spray on whatever stands across it. It fades there, on faces turned
  to the eye, and goes on beneath. Splitting falls round solids was measured and left: over ten
  minutes of the Titanic 5 of 20 falls met one, in 5% of the updates looked at, and of the
  freighter none poured.
- A look at the water is worth giving to someone who did not make it.
