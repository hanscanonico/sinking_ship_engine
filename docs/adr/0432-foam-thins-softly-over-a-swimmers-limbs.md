# 0432 — Foam thins softly over a swimmer's limbs

Status: accepted (2026-12-24)

Summary: Foam and cloud over somebody in the water thin by how near a look passes their six limbs (`somebody_seen` in `clear.wgsl`, off the `BodyShape` rows that shade her lamps), eased over 16 cm, where they had gone wherever the drawn body or any wall within a metre lay behind the face; 32 of 32 blind, on the wading film of the Titanic's corridor

Changes: revises 0390 (how foam is thinned over whoever is seen through it), extends 0379 (what the limbs are for)

## Context

A swimmer just under foam looked like a ragged stencil cut in it, and reviewers of four rounds said so.
Foam was dropped where the point behind the face was somebody, asked by the pixel (`water_body`): their
outline, bent by the chop, was cut in it. That test is a cylinder about their feet, so a wall
within it was somebody too, and a foamless wedge ran down the wall beside them.

## Decision

- The look from the face to what lies behind it is held to each limb's line. It thins the foam whole
  within the limb's radius and not at all 16 cm outside it.
- Only bodies the water knows count (`water_body_near`): the seat looked out of is in the same rows.
- `water_body` still steadies the bend over somebody, where a soft edge is not wanted.

## What was tried first

- The old test, blurred over ten looks and left out on flat ground: the swimmer all but vanished.
- The same, with flatness read off raw depth: bright streaks ran along the skirting and between the legs.

## How it was checked

- Blind, 16 pairs each to two reviewers, on the wading film: 16 and 16. Realism 4.9 and 5.7, for 3.6 and
  3.8. Two reviewers are one model, so nearer one opinion than two.
- Asked how easily the swimmer is found, they had main clearer in some pairs of the rough water and this
  in others: about even, and faint in both.
- The three corridor films with nobody else in the water, the squash court and the tug do not change.

## Consequences

- A soft dark halo lies round the swimmer, wider than their arms, and in rough water they are an oval blur.
  Both reviewers named it.
- The foam still neither parts round a swimmer nor piles against them: no bow wave, no wake in it.
- Its cost is not settled. Over the held wave in the corridor, 1600x900, alone on the card, the water's pass
  took 9.51 and 9.14 ms on main and 10.56 and 9.50 ms here: 0.7 ms more on average, where two runs of
  this one build lay 1.1 ms apart.
