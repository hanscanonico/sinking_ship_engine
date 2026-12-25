# 0418 — Fast water slaps the walls it runs by

Status: accepted (2026-12-23); revised by 0467 (its edge torn there); extended by 0492 (a front strikes them too)

Summary: Beaten water that runs along a wall slaps it: bursts at 0.7 of its speed along, mostly drops with at most 0.45 of a blow's froth, none over dark or shallow water (`SLAPS`, `SLAPS_WHITE` in `flood_spray.rs`), where only a wall it ran into threw any; it wets the wall up to 30 cm higher where it runs at 0.4 to 1.2 m/s (`SLAPS` in `flood_pool.rs`), as the crests drawn since ADR 0410 hid the wet band; a wall's wet top fades over 20 cm; froth is a sprite of its own, lit as foam is and not as clear drops (`Sprite::froth`), and faint within 1.2 to 3.6 m of the eye; 32 of 32 blind, in the Titanic's corridor

Changes: extends 0331, 0390 (where a wall throws spray), 0335 (its tide line), 0410 (whose crests hid it)

## Context

Reviewers of round after round named how water meets her walls: a clean cut line against dry wood. Two
causes were found. A wall was wet 2 to 12 cm over the water's level, and since ADR 0410 crests stand
some 15 cm over it: the band was there, under the waves. And spray was thrown only off a wall water ran
into, while along a corridor it runs by them.

## Decision

- **Slaps.** Where water is beaten, 0.7 of its speed along a wall counts as speed into it. The burst
  goes on with the water and off the wall. A slap is softer than a blow and has less froth.
- **Wet higher**, with how beaten the water is and how fast it runs. Calm water wets as before.
- **Froth lit as foam.** A lump was shaded as a clear drop: an opaque cover with little white in it,
  so grey as gravel beside the foam it left. It is now white through, lit as from over it, by one pass
  over the lamps where a drop takes two.
- **Fainter near the eye.** Lumps come to their whole cover from 1.2 to 3.6 m (0.7 to 2.1 before),
  and a wall throws its froth from 1.6 to 4 m: nearer, each is a flake.
- **A wall's wet top fades out** over 20 cm (6 before), less or more along it. A floor's edge is as it was.

## How it was judged

Blind against main's water, two new reviewers a round:

1. **32 of 32**, but both named two faults of it: wet marks with a crisp edge, "shadows", also where
   water hardly ran, and froth lying on the water as "confetti". Both were eased.
2. **32 of 32**, with those eased. Froth near the eye was still flakes.
3. **30 of 32**, with less froth near. The spray at a door was "gravel": the froth's light, above.
4. **32 of 32**, with froth lit as foam: 6.1 of ten for realism to 5.25. Both named a patch of flakes
   over calm water, "the most artificial thing in the set".

What is merged is the fourth but for that patch: slaps now follow the crests' own rule, no froth over
dark or shallow water. That last change was filmed and looked at, not reviewed.

In every round the two reviewers chose the same letter for every pair. They are two runs of one
model: take them as less than two opinions.

Taken back, not reviewed: runs of water down the wet wood. They were as fine as grain, and the film
under them smoothed her mouldings away.

## Consequences

- One look changed: the flooded freighter's tide line fades out softer (121 pixels), accepted.
- The squash court's films differ by 0.4 % of their pixels at most, the tug's by 0.3 %: its froth is
  lit anew. The swimmer is the same in the four frames of the corridor's `wade` film compared.
- It costs some 0.8 ms of the GPU while the corridor's wave is watched: the `clear` pass, where sprites
  are drawn, took 6.9 and 7.0 ms on average with the slaps and 5.8 and 6.4 without, in the same build
  (1600x900, two runs each, alone). At the pass's dearest moment they were level, some 9 ms.
- Left to do, as they named it: froth near the eye is still flakes of one size, with no mist between,
  and a few wet marks have jagged tops; the water is one sculpted sheet; foam is a texture that slides whole.
