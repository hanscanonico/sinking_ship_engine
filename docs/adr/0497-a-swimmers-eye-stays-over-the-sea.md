# 0497 — A swimmer's eye stays over the sea

Status: accepted (2026-12-25)

Summary: The eye, the hands' waterline and a carried ring ride the open sea's long swell with the swimmer, as others' figures did (`People::bear`, one height a seat a frame, eased over 0.2 s); a body heaps the sea with a tenth of its speed (`BODY_HEAPS`) and the eye's own with a twentieth, 0.8 m behind it the way it swims (`OWN_HEAPS`, `OWN_TRAILS`); another's ring lies over on the water ahead of it at a swim

Changes: extends 0496 (the ring at a swim), 0030 and 0167 (how hard a swimmer pushes the sea)

## Context

Filmed off the steamer: a swimmer who set off went under within half a second and stayed there, in 39
of 65 frames, though the rules had it at the face of the sea. Two things covered the eye. It kept a
flat sea's height while the swell, and everybody else's figure, rose past it. And its own push heaped
the sea up before it: a swim goes about as fast as the waves it makes, so the heap never left but grew.
Seen from outside, others swam under the same hill of water, up to half a metre high.

## Decision

- **One height for all that floats with a seat**, worked out once a frame before the eye is placed. It
  is the long swell only, which the CPU knows; the short waves still lap at the eye. None under her
  decks or inside her, where the water is her own.
- **Less heap, not a higher eye.** With no push of its own the eye was never covered; lifted over its
  heap it would have flown. Foam is kept as it was, so a swimmer still leaves a white trail.
- **Behind, and the way it swims, not looks**: backing or going sideways it met its own heap.
- **The ring lies 62° over**, not flat: past that `RingPlace::turn` takes another up, and it would spin.

## Consequences

- Swimming ahead, aslant and back, on the steamer and the tug: no frame under the sea in 438.
- Backing through one's own wake for long, and her side's thrown-back chop, are not measured.
- Drawing only: no digest, golden or replay changes.
