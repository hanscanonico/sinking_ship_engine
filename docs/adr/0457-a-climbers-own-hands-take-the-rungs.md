# 0457 — A climber's own hands take the rungs

Status: accepted (2026-12-24); extended by 0545 (others see it too)

Summary: Seen from its own eyes, a climber goes up hand over hand: each fist closes on a rung (`RUNG_SPACING`, down from the deck it climbs to), stays on it as the eye rises and lets go for the rung two over, the other hand holding meanwhile; the deck's edge is the last hold; the hands stay on the rungs as the eye looks up or down (`arm_poses::climbing`)

Changes: nothing revised

## Context

A climber's own arms were held in one pose, the right fist up and the left down, for the whole of a
climb, and slid up her side past every rung. The figure others see does climb by turns. Found by
filming a climb from the climber's eyes: nothing the soak counts shows it.

## Decision

- **A hand holds a rung.** The ladder's rungs are drawn at `RUNG_SPACING` down from its deck, and the
  snapshot holds the place climbed to, so each rung's height over the eye is known. The left hand
  takes the even rungs and the right the odd ones; a hand takes hold 0.2 m over the eye and spends
  0.4 of its turn reaching, its fist open, so one hand at least is always on a rung.
- **The last hold is the deck's edge**, for both hands, which are left behind under the eye as it
  comes up over it. A pull up onto a ledge ends the same way.
- **The rungs are level ahead of the eye, whatever its pitch.** The hands do not follow a look to the
  side: they are ahead of the eye, as they were.
- One hanging by its hands, or scrambling up a steep deck, keeps the one pose: neither has rungs.

## Consequences

- Presentation only: no digest, golden or replay changes.
- `a_climbers_hands_hold_their_rungs_by_turns_as_it_rises` holds each held wrist to its rung
  within a hundredth of the spacing, and one hand at least to a rung at any time.
- The rungs are taken to be 0.35 m ahead of the eye. Where her side leans away the hands are a
  little off them.
