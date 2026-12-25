# 0398 — The film's great waters are simulated ahead and played back

Status: accepted (2026-12-23); revised by 0439, 0449, 0505, 0550, 0553

Summary: intro film's floods, splashes and the sea at her stern: a GPU particle solver (APIC and FLIP on NVIDIA Warp, `tools/film_water`) run about the film's own people, props and moving hull, packed to what the shot's eye sees (`assets/film/water/*.pour`), drawn by `intro/torrent.rs` with spray as hair-thin streaks that shade each other

Changes: extends 0369

## Context

The told floods of ADR 0369 are the game's own shallow water: a height a cell. It runs round
people and down stairs, but a bore that curls down a corridor, a stair's well filling, a seam that
gives or a hull coming down on the sea has faces that overhang and tear, and three reviewers who
did not know the game called those shots a pane of glass, a tree stump and a gas ring.

## Decision

1. **Seven waters are simulated once, on a developer's GPU** (`flip.py`, told in `waters.py`):
   particles on a grid of 3 to 5 cm in her rooms and 20 to 36 cm at sea, up to 26 million of
   them, in minutes each. A room's has her walls, stairs, door frames and beams in it; a `sea` is
   open to a still one on every side but its top.
2. **What moves in them is the game's.** Waders and what floats are read out of the reel. Her
   halves and her funnel go by the path the game gave them: the studio tells how each lies at every
   frame filmed, `paths.py` keeps it (`paths.json`). Where a hull leaves the water air gets in
   behind it: held to its speed the sea hung from her counter like wax.
3. **What is kept is what the shot sees** (`pack.py`): the skin's faces turned to the eye and in
   its frame, simplified by how far off they lie; at each corner its normal, speed, foam and how
   hollow it lies; drops, clots and froth with their birth, way and size. Of a sea, only what rises
   or foams, thinning out into the game's own ocean. 3 to 24 MB a shot, in Git LFS.
4. **A shot plays it by its own second** (`torrents`: `water`, `from`, `shifts`, `bears`), so it is
   as much a function of the time as the rest of the film. `bears` hangs props on what the solver
   floated. One run may be packed for two shots, near and far.
5. **Spray is streaks, not dots.** A drop is drawn along its flight, a fraction of the size told and
   never under a pixel wide: a finer one is fainter instead. Clots and mist lie soft under them, and
   each is told how much spray stands between it and the light. Drawn as told, 3 pixels wide, it
   read as confetti; froth near the lens read as snowballs, so there is little of it there.

## Consequences

- A match has none of it: the solver runs in no game, and its files are read only for the film.
- A shot whose eye moves is packed again (seconds); one whose walls, people or hull move is
  simulated again (a minute or more). `shifts` lays a water that only has to slide with her.
- A change to how she sinks moves her under a sea worked out before it. The stills of `crashes`,
  `stern`, `rears`, `falls` and `gone` show it: her side and the white water no longer meet.
- Packed floats lose what the eye does not see, so a torrent looked at from elsewhere has holes.
