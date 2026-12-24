# 0474 — A swimmer's hands meet what stops it

Status: accepted (2026-12-24)

Summary: A swimmer stopped by what it swims at lays its own hands on it as a seat on its feet does (`people::walked_at`, `ArmMove::Press`): a wall or shut door of a flooded room, or her side from the open sea; its stroke goes on along a wall and in open water; the sim unchanged

Changes: ADR 0459, whose hands on a wall were for a seat on its feet only

## Context

A stroke reaches 0.6 m ahead and more, and a body is stopped 0.4 m off a wall. Filmed in the
tug's flooded hold and at her side, a swimmer pressing on had no hands: they stroked inside the
wall.

## Decision

- A swimmer under 0.8 m/s with its stick into a wall has its hands on it, by the same share of
  the stick, reach and height as a walker.
- Her side counts for a swimmer as it holds one (`Surfaces::her_side`, ADR 0461), and lets go
  where the swimmer can come in over her bulwark or climbs.
- Slower than that and pressing at nothing, or going along a wall, it strokes.

## Consequences

- Presentation only: no digest, golden or replay changes. Others' figures are as they were.
- On her first piece, on her own decks, as for a walker.
