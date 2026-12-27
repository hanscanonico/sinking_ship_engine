# 0480 — The film's men are starched, and no coat parts under an arm

Status: accepted (2026-12-24); revised by 0502, 0556, 0565

Summary: every man's shirt front, collar, tie and waistcoat are made again close on his breast (`starched` in `tools/figures/film_wear.py`: `Throat`, `Breast`, `Opening`), the collar off his neck by `NECK_ROOM` and turned by it more at its top (`STIFF`); his coats, like a blouse, are finer under the arms, their sheets lapped, lined, borne by where they are and lit as one cloth (`armpits`, `lapped`, `lined`, `lit_as_one`), and a jacket's cuff goes with its sleeve (`cuffed`); a lifebelt is tied for the thinnest coat, its straps lie out on the shoulder, and skin beneath them is drawn in deeper (`BELT_TUCK`); teeth take the light by the row (`lit_in_rows`), the lower ones less of it; what lies at one place in a garment is moved and borne as one (`as_one`), and a man's locks end at his ears (`Ear` in `film_hair.py`); a match's people wear the same coats, collars and fronts

Changes: revises 0333 (fronts, collars and a coat's armpits), revises 0369 (the film's lifebelt), extends 0400 (hair in locks)

## Context

The port's shirt front and waistcoat stood 4 to 5 cm off a man's chest and his collar was borne partly by his head:
from the film's distance a funnel, ragged at its foot as he looked round. Its coats are several sheets of cloth, each
borne by its own neighbours' bones, so an arm raised to a rail opened slits in them, and one held out to a wheel
stood a fin of cloth up under it. The lifebelt was fitted over the bridge coat, the thickest thing worn under one,
and stood 25 to 50 mm off a dinner jacket.

## Decision

- **Starch is made, not moved.** Front, collar, wings, the tie's band and the waistcoat are built from his own breast
  and neck, for the two outfits that have them, on each of the four men. `Throat` keeps the collar 5 mm off the skin
  at the sides and behind at every height, and inside his coat's collar: measured in nine turns of the head, no part of
  the neck comes through it (5 mm did).
- **What lies together goes together.** Under the arms a cloth's weights are told by where it is alone, on triangles
  of 15 mm; each sheet's open edge is carried 10 mm under the next, dyed as the edge it goes on from; and the cloth
  has an inside there and in the crook of an elbow, since the game draws no back of a face. All of it takes its light
  as one surface: each scrap by its own lie, what folds there shone like foil.
- **A cuff goes with its sleeve.** The port's went with the forearm and its sleeve half with the hand, and they came
  through one another in a ragged line. Both take one share of the hand, and the cuff lies 4.5 mm within.
- **A lifebelt is tied for the thin coats.** The bridge coat's wool is pressed in under it instead. Its straps bow out
  18 mm on the way over, clear of a coat's collar, which had borne them up like a bridge. A collar beside a strap is
  not pressed down with the coat there. A shoulder goes with its arm and a strap with the breast: skin every outfit
  covers is drawn in 32 mm under a strap, not 12, or a corner of a white yoke stood up through the canvas.
- **What lies at one place is borne as one.** The two sides of a seam are two corners. Under a lifebelt each asked by
  itself which face of it was nearest, and a hair's breadth between them sent them to two: triangles stood a millimetre
  adrift beside a strap, her white yoke in the slits. Now one mean moves them and one set of bones bears them, in every
  garment and after every easing. A woman's straps also pass 11 mm further from her neck: bowed, it came through them.
- **Only what is marked is a lining.** A lining was taken out again by a guess, one of any two faces back to back: a hem
  has two sides too, and a coat lost the one, a collar 72 faces, a blouse 437 beside the strap: black ticks on a
  shoulder at the film's end. A lining's faces are marked as they are made. The women's blouses, thinned so two rounds
  ago, begin again from the cloth of ADR 0333.
- **A man's hair ends at his ears.** A lock is walked over the skull, which has a hole where the ear was: it stuck at
  the hole's edge, was never cut, and hung over the lobe like an earring. Told the ear's outline from aside, a lock
  that meets it ends there, half its own width before the ear and a little under its rim.
- **Teeth are lit by the row.** Each tooth's normals are led 0.7 of the way to its row's: lit one by one they were a
  string of beads. A lower tooth has a third of an upper one's light, and the tongue less than it had: the engine
  casts no shadow of a lip, and a lamp by the face made a white slab of them.

## Consequences

- A jacket is 18,000 to 20,000 triangles in place of 9,000, near the eye, its linings among them; its far mesh is as it was.
- A flag on the mesh in the `.blend` says it is starched and its armpits are done: to try another cut, begin from the
  file as committed before.
