# 0548 — Hair has two sides, and a soaked lock is whole

Status: accepted (2026-12-25); revised by 0550

Summary: hair in locks is drawn from both its sides (`Sided` in `skinned.rs`), since a strip that hangs turns and every other centimetre of it was gone, a dotted line beside a cheek and beads round a pompadour; finer than a pixel it is the lock's mean and not that of the hair met there (`LOCK_FILLS`, `LOCK_ENDS`); a soaked lock's strands hold all its hairs in less room (`strands_tight`, `strands_cover`), so they are whole; and hair's edges are laid over a film's simulated water, not under it

Changes: revises 0447 (when hair's edges are drawn, and from which side), 0502 (soaked hair's strands)

## Context

Blind reviewers called the wet hair a moulded cap with two straps, and its loose strands speckle. I
had taken the speckle for noise twice (ADR 0447, 0536) and for the shutter's dither once. Enlarged,
with the shutter shut, the dots stood 1 cm apart on her scale: the length of one piece of a strip.

## Decision

1. **Both sides are drawn** of what `Shading::fringed` says is hair, in the prepass, the lit pass and
   the blended one. A body keeps its one side.
2. **Finer than a pixel, a lock is an even mean**, by how far along it a place is. It had been the
   width of whichever hair the pixel's middle fell on, and that is noise.
3. **A soaked strand holds the hairs of the room it left.** Drawn together 2.5 times as tight, each
   covers 2.5 times as much, where before it stayed as thin as dry hair and the skin showed through.
4. **Before simulated water, hair's edges come last.** That water is whole where it is drawn and hides
   what was laid before it; the edges are tested against its own nearest faces. A match's water, that
   is seen through, still comes after them.

## Consequences

- Her hair on the flooded stair hangs down both sides of her face and over her shoulder; it had
  been there all the time.
- It is so in a match, for whoever has hair in locks. Hair's edges under a film's simulated water are
  not drawn: nobody can tell.
- A dotted line is not always sampling: measure its step in metres before smoothing it.
