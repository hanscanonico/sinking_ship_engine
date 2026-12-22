# 0160 — A body the water wets stays wet

Status: accepted (2026-12-16); revised by 0170

Summary: A body the water wets stays wet: `soak` a seat in the sim, dry in 40 s; up to 12 % slower, warming 60 % slower, stopping 35 % later (`brawl.json`'s `soak_*`); clothes dark and shining up to its mark, drips, splashes a step, wet footprints (`wet_bodies`)

Changes: revises 0059 (a rule the reference lacks, off in its goldens)

## Context

Water slowed and chilled only while a body stood in it: one stride out and it was as dry as
the last one standing. The game is called *Last One Dry*.

## Decision

1. **A `soak` from 0 to 1 a seat, in the sim** (`PlayerState::soak`): at once the share of the
   body under water, 1 swimming or under a pour; dry again after `soak_dries` (40 s from
   soaked through).
2. **It weighs**, by `data/rules/brawl.json`: a soaked body walks and runs up to 12 % slower
   (`soak_slow`; wading keeps its own cap and is not slowed twice), warms up to 60 % slower
   (`soak_chill`), and stops on its feet up to 35 % later, so it is shoved further (`soak_slide`).
   `soak_dries` at 0 turns all of it off; the reference's goldens are played so.
3. **It is seen** (`drawing::wet_bodies`): clothes darker and shining up to where the water
   reached, hair and face too past 85 %, the arms before the eye; drops off it, a splash at each
   step in water, a crown where it falls in, and wet soles printed on a dry floor till they have
   walked dry.

## Consequences

- The snapshot (16) and the wire (protocol 16) carry `soak`: an older client or replay is
  refused as before.
- The bots' own goldens, the data's numbers, the default matches' hashes and the soak's digests
  were taken again: bots that get wet are slower after it.
- Keeping one's feet dry is now worth something, and shoving a soaked rival is easier.
