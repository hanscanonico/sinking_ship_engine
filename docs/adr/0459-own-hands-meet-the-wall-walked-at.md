# 0459 — Own hands meet the wall walked at

Status: accepted (2026-12-24)

Summary: Seen from its own eyes, a seat that walks at a wall or a shut door that stops it puts its open hands flat on it (`ArmMove::Press`, `arm_poses::pressing`): each as far ahead as the wall is there, the palms along its face, the same as the eye turns or looks up and down; drawn from the seat's own stick and her surfaces, the sim unchanged

Changes: nothing revised

## Context

A seat walking into a wall stood at it with its fists hung in the air, as if nothing were there.

## Decision

- **Which wall.** The contacts of a body 0.15 m wider than the seat's, over 1.3 m from its feet, with
  the one its stick presses into most, by half at least (`people::walked_at`). So a rail, a crate or
  a table is none, and neither is a wall it only stands by.
- **Only one that stops it**: at over 0.8 m/s it goes by. Without this the hands flicked up at every
  doorpost brushed on the way through.
- **Only hands at rest** come up: a shove, a brace, a stagger go before it.
- **Only on her first piece, on her own decks**: the client keeps her surfaces for no other.
- The pose is held to the crosshair's and the readouts' clear zones as the others are.

## Consequences

- Presentation only: no digest, golden or replay changes. Other seats' figures are as they were.
- Hands are not laid on a rail or a crate, which are lower than they reach with the eye level.
- One more question to her surfaces a frame, for the seat looked out of, while it stands still.
