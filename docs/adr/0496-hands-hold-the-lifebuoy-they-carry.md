# 0496 — Hands hold the lifebuoy they carry

Status: accepted (2026-12-24); revised by 0570

Summary: A seat's own hands lie over the top of the ring it carries, where it is drawn, and stay there at rest, at a wall, in the air, swimming and staggered (`ArmMove::Carry`, `arm_poses::carrying`); another's figure has a palm on either side of it (`people::on_ring`, by `grasp::bring`); the ring is held 0.32 m ahead of the feet, its tube within a body's radius, so no wall cuts it, and further ahead and lower before another's chest at a run

Changes: extends 0459 (hands flat on a wall, now not with a ring in them), 0431 (`grasp` in matches too)

## Context

Filmed with a ring taken off the steamer's rail. Walked into a wall, both hands let go of it to press
on the wall, and the ring hung in the air by itself, its far side in the wall: it was drawn 0.45 m
ahead of a body that stops 0.4 m off. At rest the fists only happened to be before it. Seen from
outside nobody held one at all: the arms swung, and a runner's chest went through it.

## Decision

- **The hands are told where the ring is drawn** (`people::carried`, the same `loose_view::rings` as
  draws it), not posed for a ring that would be somewhere: they agree at any pitch and heel. They
  stop trailing the eye while on it, as the ring does not trail it.
- **A shove and its windup keep their own move**: the hands leave the ring to strike and come back.
- **The ring gives, not the arms**, for a runner: up to 0.22 m further ahead and 0.1 m lower at 4 m/s.
  A runner is by no wall it faces, so it is cut by none.

## Consequences

- Drawing only: no digest, golden or replay changes.
- A swimmer's figure still has its ring upright by its head at a swim; it should lie on the water.
