# 0557 — The lead has a face of his own

Status: accepted (2026-12-25)

Summary: intro film's two leads: his face is modelled with the figure maker's own shapes (`SCULPTS` in `film_faces.py`) as a way of the face, `Sculpted`, that is baked into the figure as he is hired (`faced`), with brows and hair that go with it; men's brows end blunt; women have brows of their own shapes; a lock is let down over her brow and none is rooted on bare skin; a woman's lifebelt strap lies on her cloth and goes with her shoulder

Changes: revises 0473 (what they wear), 0527 (her hair), extends 0400 (faces for a close lens)

## Context

Hers came near 7 of 10 and his stayed at 4: "a shop window's", "the same man as the lookout". He was the figure maker's
average man, and so were six others in the film.

## Decision

- **One man is not the average**: a shorter nose, larger eyes set deeper under a lower brow, cheekbones, a narrower chin with
  a cleft, by 22 of the maker's modelling shapes, none of them whole.
- **It is a way of the face, as a smile is**, so the figure, its clothes and its rig stay one for all seven men; it is
  worked into his own skin once, when he is hired, and costs a frame nothing.
- **Whatever grows on the skin moves with it.** Hair and brows are given the same way, or stand off the new bone.

## Consequences

- After any change of hair the ways of the face are laid again (`move_faces`), and the figures exported.
- The other men are still brothers. Close to the lens stand only those who have a face.
