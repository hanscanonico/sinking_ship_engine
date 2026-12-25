# 0499 — People are drawn into a film's lamp shadows, and their eyes glint

Status: accepted (2026-12-25); revised by 0550

Summary: a lamp whose `LightShadow::people` is set (every lamp of the intro film's that casts) has the skinned figures drawn into its cube shadow (`SkinGpu::lamp_shadow`, the ball each figure is held by from its joints' own), and the six round limbs of `BodyShape` no longer shade it; a film's soft light is seen itself in the wet of an eye (`Soft::seen`, `soft_in_eye`); with both, the flat light on people is less than half of what it was and each shot's lamps model its faces; a match's lamps are as they were

Changes: revises 0379 (for a film's lamps), extends 0481 (what is drawn into them), extends 0368 (the soft light)

## Context

No skinned figure was ever drawn into a lamp's shadow (ADR 0379 draws a body's as six capsules, and a body's own faces
skip those). Close to, that showed: no cap shaded a brow, no chin a neck, no arm a breast, and a lamp behind an
officer's head lit the inside of his open mouth blue-white. To hide the hard, hollow look of it every shot had a strong
soft light by the lens, and a face lit from the lens is flat: reviewers called the people waxen. Their eyes were dead
too. A lamp glints in a cornea only when it stands within some 25° of the lens, and none does that is there to give a
face shape.

## Decision

- **A lamp says whether it holds people** (`LightShadow::people`). The figures that cast are drawn into each face of its
  shadow that sees them. What a figure takes up is told by its joints: at load each has the ball of the corners it
  bears, and posed those balls give the figure's own (`posed`), so a face draws only who stands in it.
- **Such a lamp takes no capsules**: a bit beside its layers (`HOLDS_PEOPLE`) has the lit pass skip `past_bodies`.
- **Only the film's lamps do.** A match keeps its capsules: her lamps' shadows are kept from tick to tick, and twenty
  walking people would have every one of them drawn anew each frame.
- **An eye shows the soft light itself**: a small round of its own brightness where the cornea mirrors it, about white
  at the shot's exposure whatever little light it gives (`seen`). It stands on the side each face looks to.
- **Then the lamps do the lighting.** The soft light fell from about 0.35 of a mid grey's to about 0.16, and the dinner,
  the parting, his face at the rail and hers in the boat are lit again: one lamp for shape, one for an edge, cold
  against warm. On deck she stands in the ship's warm light and he in the cold off the sea.
- **The dinner is seen across the table's corner**, both in profile with the lit saloon behind them, not him before a
  blank wall: she stays leant to him, her hand on his breast, where she used to sit back.

## Consequences

- A person has several parts, each a draw in each face of a lamp that sees it.
- A lamp of the film's set within a person would light nothing.
