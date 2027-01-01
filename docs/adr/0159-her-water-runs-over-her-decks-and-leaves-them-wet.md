# 0159 — Her water runs over her decks, and leaves them wet

Status: accepted (2026-12-16); revised by 0167, 0169, 0170, 0171, 0172, 0179, 0197, 0229, 0232, 0369, 0382, 0416, 0646

Summary: Her water runs over her decks, and leaves them wet: shallow water solved on 25 cm columns within 26 m of the eye (`flood_field`, 120 steps a second, fed by the sim's flows, eased to its volumes), fronts, foam, slosh and bodies' wakes in place of a plane a room; a wet map of how high it stood, floors and walls dark and shining until dry; presentation only

Changes: revises 0055 (the sheets stand only where the field is not), 0077 (its edge)

## Context

The sim floods a cell by its volume: one level a cell, and since ADR 0055 a front creeping over
its floor. Drawn, that was a plane a room, its edge a straight line across the floor and the
walls, rising like a lift. Nothing the water touched showed it had been there. The owner asked
for water as realistic as it can be, circulating, with no "horizontal line", and wet.

## Decision

1. **A field of water near the eye** (`drawing::flood_field`): her decks within 26 m of the
   eye, at most four of them, cut into columns of 25 cm (`flood_plan`: floors, walls, sills,
   furniture, stairs, the hull's shell) and the shallow-water equations run over them 120 times
   a second of match (`flood_pool`; Stelling and Duinmeijer 2003, momentum kept, wetting and
   drying, her trim and list in the slope). Water pours in at the openings the sim passes it
   through, at the sim's rate and speed, runs, breaks on walls, goes round furniture, falls
   through holes, and sloshes as she rolls. Bodies push it aside.
2. **It is presentation only.** The sim's levels stay the truth for every rule: each deck's
   water is eased to the volume its cell holds (off by a few centimetres on the mean). Water
   wells up through a hole at most 22 cm over its deck's level. A teleport, a seek or a new deck starts it from the sim's levels, so it needs no history. Where
   the field is not (far off, or steeper than 60°) the sheets of ADR 0055 stand as they were.
3. **Its own look** (`Flow::Field`): foam made where it breaks, carried and settling, from lace
   to a white front; ripples by how stirred it is; a ragged, thin leading edge.
4. **What it leaves**: each column keeps the height the water last reached and how damp it is,
   given to the GPU as a picture a deck (`shoal_render::WetMap`). Floors and walls under that
   mark are darker and shinier, the line ragged with runs, a film standing on the floor first;
   they dry in patches over some 150 s.
5. The field runs on the water's thread, and is planned on another (2 s for the Titanic) while
   the sheets stand in for it.

`cargo run --release -p last_one_dry --example flood_map` holds the field to the sim on the CPU
and draws it from above.

## Consequences

- 1 to 4 ms a step on the water's thread for the Titanic's lower decks; the frame waits for none
  of it.
- What is seen may lead or lag the sim's front by a step or two of a walk. Splashes, the view
  under water and what else meets the water drawn ask `flood_soundings` first.
- A match recorded and replayed shows the same water only where watched from the same moment.
