# 0420 — The film's sea goes by her, and her stem tears it open

Status: accepted (2026-12-24); revised by 0437, 0478, 0555; extended by 0611

Summary: intro film's water, second round: a shot `steams` and the whole sea, its foam, her smoke and her flags go by a hull held still (`OceanSettings.gone`, `going`); her bow wave simulated round her own moving stem (`stem.pour`), the meshed one gone; a water seen by several shots and eyes (`then`, `also`), its lone blobs told as spray; froth streaked, pressed low and mirrored; a film's sea mirrors by four rays; a thing keeps its own motion while others of its frame's list come and go

Changes: revises 0369 (the meshed bow wave), revises 0037 (a list that changed had no motion), revises 0048 (her waterline's skirt), revises 0162 (smoke and flags know her way), revises 0167 (one mirrored ray), extends 0398

## Context

Blind reviewers, asked to hold the film to the best AAA cinematics, put its water at 6.5 of 10.
What they named: a bow wave like a moulded ploughshare; froth like cotton wool that floated over
the sea and was not mirrored in it; a shelf of white glued along her side; smoke that stood
straight up from a liner at 22 knots; ice along her side blurred as if it stood still while she ran
past it; and at her stern's fall, a splash that went up as fast as a depth charge's.

## Decision

1. **The sea goes by her.** A shot says what she makes (`steams`, m/s). She is held where she
   stands, as her layout, lamps and probes want, and the ocean's waves, foam and mirrored
   light are taken at `gone` metres further on each frame. Her smoke and her flags feel the wind of
   her way on top of the night's: a plume's puffs live longer the faster she goes, so it is laid out
   a hundred metres astern of her, climbing a little.
2. **Her bow wave is simulated** as the great waters of 0398 are: a sea that streams at 11.4 m/s
   on a hull whose own plates are the solid (`moves=("stem",)`), over a warm-up in which it finds
   its shape, calmed at the box's edge so it meets the game's own sea without a step. The sea
   lays no foam of its own along the stem's first 24 m (`OceanSettings.told`): one water has it.
   From there on her waterline's skirt is torn into tongues that run by with the sea.
3. **One water may be seen in several shots** and by more than one eye: `then` lists the shots that
   go on with it and when, `also` those that see it again from its start. The packer keeps what any
   of their eyes sees and drops what her hull hides from all of them; the people of each shot wade
   in it.
4. **A lone blob is spray.** What the solver leaves of a few cells is drawn as a drop's streak
   and never as a faceted lump (`pack.py`, `LONE`).
5. **Froth is water with air in it.** At a sea's scale it is streaked with dark water drawn long
   down a heap's sides; where it lies thick it has a core drawn with the opaque things, so the
   sea's screen-space mirror, which knows only what was drawn before it, has it too. Mist is drawn
   far to near and falls out in curtains; powder is billows and torn sheets of grains.
6. **A film's sea mirrors by four rays**, spread evenly over the slopes the pixel has lost, where a
   match throws one and lets the frames average them: a cut has no frames before it.
7. **What moves keeps its motion.** The last place of a thing is looked up by its mesh and material
   where the frame's list has changed, and by where it was among the few that share both (64 at
   most, 1.5 m at most). Before, one lump of ice more or less took the motion of everything drawn,
   and all of it was smeared by the shutter as if it stood in the world.
8. **Her stern falls at half the pace** the first cut had. A mass of 25,000 tons heaps the sea up
   and rolls it outward; it does not burst. What a match throws from her as she breaks, a toy's
   planks for a ship of her size, is not drawn in the film until it is afloat.

## Consequences

- `assets/film/water` is 180 MB in eight waters; `stern.pour` and `staircase.pour` are 35 MB each.
- A shot whose eye moves must have its water packed again; one whose people take another way must
  have it simulated again (`docs/tools/film.md`).
- 7 is the match's too: wreckage and wares that come and go no longer stop the others' blur.
