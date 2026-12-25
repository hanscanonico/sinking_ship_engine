# 0526 — A film's hand works what it holds, and an order is seen given

Status: accepted (2026-12-25); revised by 0556

Summary: intro film's things and hands: a prop may be `worked` (degrees about its own axes by seconds) and a hand take hold `on` a prop at a point of it (`{"prop": n, "at": [x, y, z]}`) and go with it; so the order is seen rung down in a shot of its own (`rings`, a telegraph with dials to be read, `film_telegraph.py`) and the wheel turns under the helmsman's hands (her wheelhouse's gear built by `wheelhouse.py` for match and film alike); lifebelts are flat boards of cork in white canvas (`boards` in `film_wear.py`); breath leaves the lips in torn curls

Changes: revises 0369 (the lifebelt's quilting, breath), extends 0431 (`grasps`), extends 0370 (a track for the new shot)

## Context

The order that turns her was a man shouting beside a telegraph whose dial nobody could read, and a helmsman whose fists
closed on air above a wheel that stood still. A hand could hold a point, a person or a thing it carried, but nothing that
is worked where it stands. In the same reviews the lifebelt was four different objects, one of them a moulded
breastplate, and a breath a grey slab or a moustache.

## Decision

- **`worked`** is a list of seconds and degrees; between two of them it runs smoothly and never past what it is told, so
  a lever stops where it is thrown and a wheel runs on from hand to hand.
- **A hand on a prop** is told in that part's own space, its `ways` too, and goes and turns with it. A wheel's spoke is
  let go and the next one taken by grasps that follow one another.
- **An order is told by the thing worked**: a close picture of a hand throwing the lever from full ahead to full astern,
  1.7 s, between the officer coming in and the wheel going over. The words are heard over it.
- **One wheelhouse.** The film's turning wheel and the match's fixed stand come from the same makers; the match's is the
  same to the point.
- **Cork does not give.** Each block of a lifebelt is a flat board that leans as what it lies on does, by a tenth of its
  height at most, no two alike, its tape pressed into the edges it crosses.
- **Breath** is a few ragged curls that take the light of the lamps about, at a third of the strength in a close-up.

## Consequences

- Brass is black unless something stands where it mirrors it: a dim lamp with a wide `globe`.
- `worked` is one part turning in one place. What goes along as it turns is `tumbles` and `goes`.
