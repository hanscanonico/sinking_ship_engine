# 0343 — The sea is held out of her houses dragged under

Status: accepted (2026-12-22); extends 0066, 0100, 0250

Summary: The sea is held out of her houses over the deck too, each closed cell out of the hull's boxes a dry box of its own: dragged under with their air, they showed the open sea across the room; the eye's own arms are lit by the space its eye is in, not its feet

Changes: extends 0066, 0100, 0250

## Context

The boxes the open sea is held off in ran along her hull, from keel to sheer. A house over her
deck stood in none. Dragged under with its air still in it, which is when it strains and bursts
(ADR 0311), it was open sea to the drawing: the freighter's pilothouse, filmed as the deck tore up
into it (seed 11, 516 s), had the sea swept across the room in 27 single frames of a 10 s film,
and the eye was lifted to the waves as if it swam outside her (`over_sea`).

The eye's own arms took their light from where its feet were. She heels 35° by then, and a
swimmer's feet hang in another space than its eye: the arms glowed white and cyan in a dim room.

## Decision

Each closed cell of hers whose top stands out of the hull's boxes is a box of its own (`DryHull`),
placed by its piece as they are. The sea shader takes 40 boxes for 16; the Titanic needs the most.
An open well is no box: the sea comes into it.

The eye's own arms are lit by the space its eye is in.

## Consequences

- The same film has none of those frames, and the arms look as they do anywhere else inside her.
- An eye in a flooded house is left under its water, as one in her flooded hull is.
- The deck torn up into the pilothouse has now been seen (ADR 0339 had not): planks thrown past
  the eye, a body knocked over, a hole with its plates curled up.
