# 0396 — Water comes into a hole over its whole rim

Status: accepted (2026-12-23)

Summary: The current toward a floor's hole is its flow over the hole's rim and the ring the place lies on (`Currents::drawn`, rim + 2πr by the depth), not over the ring alone; that drew at the most the hole passes (4 m/s) at its very edge and at nothing over it, so a swimmer leaving a stair's hole was thrown back several times a second and stayed on its edge, shaking; ours only, the reference's rules keep theirs

Changes: none

## Context

Filmed in the Titanic's flooded reception room, a swimmer pressing ahead for four seconds stayed where
it was, shaking by 10 cm, with nothing there. It was at the corner of a stair's hole: over the hole
the current was 0.8 m/s, 3 cm past its edge 4.1, and a swimmer swims at 2.2.

The reference takes a hole for a point at its nearest edge: flow / (2πr · depth), endless as r goes to
nothing and capped at the speed through the hole. Its flow comes in over all its rim: 8 m there.

## Decision

- **flow / ((rim + 2πr) · depth)** toward a hole in a floor, by `foot_round` ours only. Far off it is
  much as it was; at that hole's edge about 0.9 m/s for 4.1.
- Doorways keep the reference's: their pull grows into the jet through them, with no step.
- `sink_schedule_golden` is held to Godot's by `reference_rules`, as the other goldens are.

## Consequences

- A stair's hole still draws an idle swimmer to it; one who swims leaves it.
- Replays from before play no more where a seat swims by a hole. The drawn water runs by the same
  currents.
