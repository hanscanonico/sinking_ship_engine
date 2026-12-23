# 0418 — Fast water slaps the walls it runs by

Status: accepted (2026-12-23)

Summary: Beaten water that runs along a wall slaps it: bursts at 0.7 of its speed along, mostly drops with 0.45 of a blow's froth (`SLAPS`, `SLAPS_WHITE` in `flood_spray.rs`), where only a wall it ran into threw any; it wets the wall up to 30 cm higher where it runs at 0.4 to 1.2 m/s (`SLAPS` in `flood_pool.rs`), as the crests drawn since ADR 0410 hid the wet band; a wall's wet top fades over 20 cm; 32 of 32 blind, in the Titanic's corridor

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
- **A wall's wet top fades out** over 20 cm (6 before), less or more along it. A floor's edge is as it was.

## How it was judged

Blind against main's water, two new reviewers a round:

1. **32 of 32**, but both named two faults of it: wet marks with a crisp edge, "shadows", also where
   water hardly ran, and froth lying on the water as "confetti". Both were eased.
2. **32 of 32**, what is merged: 5.9 of ten for realism to 5.1.

In the second round both gave the same letters and the same scores for all 16 pairs. They are two
runs of one model: take them as less than two opinions.

Taken back, not reviewed: runs of water down the wet wood. They were as fine as grain, and the film
under them smoothed her mouldings away.

## Consequences

- One look changed: the flooded freighter's tide line fades out softer (121 pixels), accepted.
- The squash court's films differ by 0.2 % of their pixels at most, the tug's not at all. The swimmer is
  the same in the four frames of the corridor's `wade` film that were compared.
- Left to do, as they named it: froth near the eye is still hard white flakes of one size, and a few
  wet marks have jagged tops; the water is one sculpted sheet; foam is a texture that slides whole.
