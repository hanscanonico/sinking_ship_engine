# 0469 — Her furnaces are seen to burn

Status: accepted (2026-12-24)

Summary: her boiler fronts' fires are drawn (`sinking/coals.rs`): the coals behind each grate and in each ashpit glow as strongly as their fire burns and are black once the water has put it out; two fronts in ten are `boiler_front_fired`, the middle firing door up on its stay, with the film's flames (`Blaze`) over the coals and a beam of its own down onto the plates

Changes: extends 0422 (the film's open furnace), extends 0182 (the furnaces heard)

## Context

A front's `Fire` pieces were left out of her dressing "for FurnaceFires to burn and to put out", and
nothing drew them: a lit stokehold had black grates, though its fires lit the room, roared and hissed
as they drowned. The intro film's stokehold has an open furnace that a match could use.

The film's own prop cannot stand in a match. Its casting is 27 cm out of the boiler and its door
swings 90 cm into the stokehold, over a shut door it hides. A body comes within 12 cm of a front
(`FRONT_DEPTH`), so it would walk through both.

## Decision

1. **A front's coals are drawn by the match**, from the kit's `Fire` pieces, in one of 16 shades of
   the same glow by how much of the fire the water has left. Every front is stood mirrored, so they
   are uploaded mirrored: as they are in the kit, only their backs were drawn, behind the plate.
2. **`boiler_front_fired`** (`fired_door` in `tools/models/machinery.py`) is the front with the
   firing door of its middle furnace open. The door is hinged along its top and lies up against the
   plate, clinker is banked on the sill, and all of it is within the front's 12 cm.
3. **Of every ten fronts the first two are open**, both ends of one boiler. The Titanic's boilers are
   each of their own size, and a size is a set of meshes: one end open alone added seven draw calls,
   and ten such took her fittings past the 2,000 they are held to. None is behind the film's set.
4. **Its flames are the film's** (`Blaze`), drawn within 20 m of the eye.
5. **An open door has a beam** aimed down at the plates, 6 m long. Fires cast no shadow. The mouth's
   light made seven times as strong lit the ferry's car deck through the deck between them.
6. **The film leaves them out** (`LeftOut.coals`): its set has coals of its own.

## Consequences

- An open front costs some 2,000 triangles more than a shut one, 70 sprites near the eye and a light.
- What a body meets is unchanged, and so is the sim.
- The machinery's wear is baked anew with the part in it, so the chips on her engines, gratings and
  fire buckets lie elsewhere.
