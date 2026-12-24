# 0494 — Foam is wet

Status: accepted (2026-12-24)

Summary: Foam on her indoor water shines as a wet film over bubbles does, where it had no shine at all: in a lamp and from the room about it (`FOAM_WET`, `FOAM_SHINES`, `FOAM_MIRRORS` in `clear.wgsl`), in bits a finger wide on what leans to the light, a third as much within a metre of the eye (`FOAM_LEANS`, `FOAM_BY_EYE`); 29 of 32 blind, where a whole shine got 18

Changes: extends 0462 (foam is lit by the waves it rides) and 0413 (glints in broken bits)

## Context

Reviewers called the foam matt, chalk or plaster. It was: whatever was white had its mirror and its glint of the sun
taken away, and a lamp met it at a roughness of 0.75.

## Decision

- White water has a film's roughness and shine of its own, in a lamp's light and in what it mirrors of the room.
- It comes in bits, by two noises that lie still in the room, so that water running through them twinkles.
- The intro film's torrent is left as it was.

## How it was judged

- A whole shine, with the foam's relief raised in it: 18 of 32. It won 8 of 8 in the freighter's hold and lost by the
  eye in the corridor, where the relief's edges drew long curling wires, like cling film.
- In bits: 29 of 32 (15 and 14, two new reviewers), realism 5.8 against 5.2; 15 of 16 in the two views it was not
  tuned on, the hold and the corridor from beside its walls. The hold had been judged with the first version too.
- The GPU's water pass took 5.5 ms against 5.9, one run each: no cost that can be told from the noise.

## Consequences

- A few bits still join to short curls within a metre of the eye, and a small patch may light up by itself for a tenth
  of a second.
- Foam still slides as one picture: this changes its light, not its motion.
