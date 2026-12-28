# 0431 — The film's people hold what they hold

Status: accepted (2026-12-24); revised by 0439, 0449, 0479, 0527, 0551, 0556, 0558, 0597

Summary: intro film's hands and acts: a hand brought to a point, another's hand or breast, their own mouth or breast (`grasps`, `grasp.rs`), its fingers a clip's; moments done once, keyed as poses each part of a body reaches a little after the one that bears it (`film_acts.py`); nobody quite still, and `shivers`; moustaches, brows and hair in locks with the skin dark where they stand; a white carnation that goes from her hand to his coat and back (`holds`' `during`); breath from the mouth, in a match too

Changes: extends 0369 (the film's people), revises 0400 (hair laid in locks), revises 0030 (where a breath leaves the mouth)

## Context

The film's people were moved by a library's loops: they waved, walked, sat. Nothing they did was
done to one another. Hands meant to hold hands passed through them or closed on air beside them,
a man who called through his hands held them by his ears, and everyone not in a clip that moved
stood like a shop's dummy. Reviewers followed no one from the first act to the last.

## Decision

1. **A thing goes through it.** She pins a white carnation to his coat at their table; he wears it up
   the flooded stairs; at the boat's side he puts it in her hand; she has it when the ship is gone.
   Every shot of the two tells where it is.
2. **`grasps` bring a hand to what it holds** over what its clip does: a point, the hand of one stood
   before it (told toward that thumb, along the fingers, out of the palm, so either hand reads
   alike), a breast, its own mouth. The arm is bent as for a fighter's reach (`arm_reach`), the
   wrist turned to the way the palm must look, half of that turn taken by the forearm, and the
   fingers closed as a clip has them (`HandFlat`, `HandWraps`, `HandFist`, `HandPinches`). A hand goes
   no further than its arm: who holds must stand near enough.
3. **What is done once is keyed, not looped** (`tools/figures/film_acts.py`): hail, pin, haul and be
   hauled, step into the boat, lean over the rail, lose him, keep the flower, flinch, order, rise,
   bow. An act is poses told in words; a body passes between two of them hips first, hands last.
4. **Nobody is still.** Trunk and head stray by a degree or so on every one of them, and those in the
   cold shake by fits (`shivers`, 0 to 1).
5. **Hair stands in skin.** Moustaches and brows are in locks as heads are; each lock has a rank of its
   own, so those that overlap hide more; under them lies a sheet streaked as they lie; and the skin
   is darkened by how many of their feet stand near (`Roots`, in `uv1.y` under a half). A parting
   and a hairline are no longer the edge of a cap.
6. **A breath leaves the lips**, 3 cm under the head's joint and not 4 over it, at the nose's bridge.

## Consequences

- `slim` (`tools/gltf_art.py`) drops from a figure's file what no one reads (the tangents of combed
  strands, their blend shapes' normals) and writes weights as bytes; the seven are still three
  times what they were, most of it locks that only the film draws.
- A test over the reel holds each hand's holder to have been stood before it, and each clip and
  shape to be known to every figure.
- An act solved in Blender while another is active on the rig is bent by it, its first keys metres
  under the deck: `film_acts.py` solves them all first, and a test holds every figure's hips over
  the floor through every clip.
