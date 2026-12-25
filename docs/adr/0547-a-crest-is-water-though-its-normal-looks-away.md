# 0547 — A crest is water though its normal looks away

Status: accepted (2026-12-25)

Summary: Her water's smooth normal is bent back to lean at least 0.05 towards the eye (`FACES_LEAST` in `clear.wgsl`): on a crest seen edge on it looked away from an eye that saw its face, the depth measured along it came out below nothing, and the water was left undrawn there in black slits; a repair, not held to the 24 of 32

Changes: extends 0077 (its edges thinned to nothing where it meets her)

## Context

Films of the freighter's hold showed short black slits along the crests of fast water, sharp and angular. No hole in
the mesh: painted in one colour the water covers them. Painted by what each pixel holds, its foam and its cover were nought
in the slits, and the smooth normal, read between corners, looked away from the eye there.

The water thins out to nothing where little of it stands over what is behind: `under`, measured along that normal. Looking
away, it is negative, and a crest over half a metre of water passed for its last film on a floor.

## Decision

- Only her field's water, and before anything is worked out from the normal, so that its light, its mirror and its depth agree.
- 0.05 is the lean of level water some 30 m off: nearer than that, only slopes turned from the eye are bent.

## Consequences

- The slits are gone or faint in the frames looked at. Dark specks in the hold's water, counted over 31 frames of each
  film, fall from 30 to 15 a frame near by and from 172 to 148 far off; what is left was not traced. The tug is as it was.
- Tried on a burst's sheet too: a dark line there stayed, so it has another cause, and the sheet was left alone.
- Dashes a pixel wide along some crests stay: they are in the light at the crest's outline, where the water is whole.
- Not blind reviewed: it is a hole mended. The GPU was not timed: it adds one dot product and one normalise a pixel.
