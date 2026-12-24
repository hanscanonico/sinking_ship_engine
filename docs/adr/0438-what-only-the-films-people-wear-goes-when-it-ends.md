# 0438 — What only the film's people wear goes when it ends

Status: accepted (2026-12-24)

Summary: the parts of a figure no seat of a match ever wears (`figure_look::filmed_only`: greatcoat, peaked and knitted caps, muffler, lifebelt, teeth, tongue, hair in locks) are read only when the game opens on the film and let go as it ends (`People::dismiss`), 335 meshes of 831; the light through thin skin is found by a ray gone cell by cell and stops once it is sure (`Clothes::meets`), so the seven figures are ready in 1.2 s, not 4.1

Changes: extends 0400 (the film's hair, teeth and clothes), extends 0421 (soaked hair)

## Context

Hair in locks is up to 112,000 triangles a head, and the seven figures carried some 75 MB of parts a
match never draws, in every match, whether the film had been seen or not. And the shading worked out
for a figure as it is loaded had grown with the film: for each corner of the skin twenty rays were cast
through all of a figure's cloth to tell how much light comes through an ear or a nostril, each ray
gathering every triangle in a box round its whole length.

## Decision

- **`filmed_only(part)`** names them. Their place in a figure's list is kept, so a part's number means
  the same with them or without; the mesh itself is empty, and an empty mesh takes nothing of the GPU.
- **Read when the film will play** (`opens_on_the_film`): no saved skip, no script, no `--play`.
- **Let go in `end_film`**: the extras are dismissed, their meshes removed, the figures shed.
- **A ray meets the first thing in its way**, cell by cell. The ways nearest straight out are tried
  first, and once enough of them are open the skin there is not thin.

## Consequences

- A match opened with the game reads the same figures as before the film was made.
- A part of these once worn in a match must leave the list, or the match draws nothing there.
- The files stay whole: 160 MB of figures ship, 40 of them for the film.
