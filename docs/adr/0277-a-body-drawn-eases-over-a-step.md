# 0277 — A body drawn eases over a step

Status: accepted (2026-12-20)

Summary: A body drawn eases over a step as the eye does (ADR 0269): each seat's figure and head are drawn along its upright by a `view::StepEase` of its own, within a step either way; what reads the seat's place keeps the sim's feet

## Context

The eye eases over a step its seat takes (ADR 0269); what it left: the people drawn. A body
seen from outside still took the step with the sim's feet, 0.3 m up or down in a thirtieth
of a second: over a weather door's sill a figure jumped up and down again within three
ticks, and in her mirrors the player's own body did so while their eye did not.

## Decision

- **Each seat's body rides its step as the eye does**: `People` keeps a `view::StepEase` a
  seat, stepped each frame by that seat's `view::step_rise`, and draws the body (`Stand`)
  and its head (`Head`, where a look and a shove's mark aim) along the body's own upright by
  it. The same time constant, 0.15 s, and the same cuts: a fall, a climb, a swim, a ramp, a
  tick not the next.
- **Within a step either way**: no more than `step_height` over or under its feet.
- Only the figure moves. What reads the seat's place keeps the sim's feet: its splashes and
  scuffs, its wet line, whether it stands under cover, the sea over a swimmer.

## Consequences

- For a third of a second after a step up, a figure's feet are drawn in the step's edge by
  what it has yet to rise; after a step down, over the floor by as much. Feet placed by the
  legs (a foot lifted onto the step) would mend it and is not done.
- Only what is drawn changes: the sim, the bots, replays and the soak are untouched.
