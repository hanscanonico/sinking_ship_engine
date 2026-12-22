# 0218 — Her water is clearer, and a film carries no foam

Status: accepted (2026-12-18); revised by 0223

Summary: Her water is clearer, and a film carries no foam: murk blurring half as wide (`WATER_MURK_PX`), foam clouding the water under it less (`MILK_MOST`), no foam on water under 1.5 cm on a floor and all of it from 9 cm (`FOAM_FILM_DEEP`), the shader only; four ways of ending her water and caustics tried and taken back

Changes: revises 0169 items 1 and 4 (the milk under foam, the murk's blur)

## Context

After ADR 0197 four more changes to how her water ends were filmed and shown blind beside it: a
face as thick as its depth with an edge counted in pixels, a feathered and lapping front, a seam
and a sill between two rooms' water, and a damp band creeping ahead of a front. Each lost or
drew, and was taken back. Light gathered under the ripples (caustics) was tried next: five plane
ripples gave zebra stripes on the floor and on a swimmer's shirt, and a net of noise lines read
as a pattern laid on the planks; neither was shown to a reviewer.

What every reviewer had named, whichever set they were shown, was nearer the eye: a body under
water was "a milky ghost", foam had "a milky halo", and a floor with a few millimetres of water
on it wore "a lace" or "cobweb" of white.

## Decision

1. **Murk blurs half as wide** (`WATER_MURK_PX` 8 to 4 pixels). A swimmer a hand under the face
   was smeared over a disc as wide as their arm.
2. **Foam clouds the water under it less** (`MILK_MOST` 0.38 to 0.24).
3. **Water on a floor carries its foam only once it has depth** (`FOAM_FILM_DEEP`): none under
   1.5 cm, all of it from 9 cm, over a floor lying flat only (a wall or a leg under the face
   changes nothing). Rafts lying on a film were a picture on the planks. The scum line at the
   water's edge is not foam and stays.

Only the field's shader changes (`clear.wgsl`): no pool, mesh, or rule of the sim.

## Consequences

- Blind, against ADR 0197's water, a first reviewer (22 stills, items 1 and 2 with foam shed
  under 3 cm only) found it marginally better: five stills for it, a stair's falls "a hair"
  softer in one, the rest the same. A second (15 stills, the state kept) found it clearly
  better: ten for it, five the same, none against. The swimmer keeps skin and outline, the
  planks show sharp through shallow water, and the lace is gone from wet floors.
- Against it, as the second saw: a film is now almost invisible, "varnished boards" where the
  lace at least said wet; one foam patch ends on a straight cut where it used to fade. The first
  missed the swimmer's wobble as the one sign of movement.
- The cost a pixel is as before: the same twelve taps over a smaller disc, the floor's lie read
  from the taps the edge already took.
- Still no against a shipped game, to both: a face pulled up at a door or an arm like a dragged
  mesh, foam a lumpy carpet with no flow in it, a body under water a flat overlay cut at the
  waterline, a stair's falls streaks on its risers.
