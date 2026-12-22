# 0281 — A box is pushed up a stair onto the deck at its head

Status: accepted (2026-12-20)

Summary: A box is pushed up a stair onto the deck at its head: a box prop clears a blocker's top by the stair's height at the blocker itself, not at its own near end, so a long ware no longer stops under the deck's edge and shuts the stair

Changes: revises 0255 (how a box meets a wall at a stair's head)

## Context

A prop with a box for a shape (ADR 0255: her loose furniture; ADR 0280: her wares) meets her
blockers as the middle of its inner rectangle, each blocker grown by the box's half. A body on
a stair clears a blocker whose top lies within a step of the stair's height at the blocker:
that is how it walks off a stair's head onto a deck whose edge stands on a wall.

For a box that height was read at the nearest point of the blocker grown, which is the box's
near end, half its length short of the wall and so lower on the stair. A box 1.1 m long on a
stair of 39 degrees read it 0.45 m low, more than a step, and stopped against the wall under
the deck with its end over the head. A seat behind it stopped with it, and no bot jumps a box:
a ware pushed onto a stair shut it for the match (ADR 0280's known limit).

## Decision

A box clears a blocker's top by the stair's height at the blocker itself, nearest its middle,
as a body's point does and as a deck's edge is already read for a box. Only the contact that
follows is taken against the blocker grown.

## Consequences

- A long box and a short one are pushed up a staged stair onto the roof at its head
  (`a_long_box_is_pushed_up_a_stair_onto_the_deck_at_its_head`); before, the long one stopped
  0.6 m short of the head, 0.49 m under it.
- No golden of the reference's nor of the bots' moved; one soak digest of 20 did (the barque,
  seed 4) and is accepted.
- The probe is the same, 615 findings of 195,872 walks. Over 1,920 bot matches 140 distinct
  bots stuck against 145 (the barque 17 against 21, the tug 13 against 14, the others the
  same), shoves, bonuses and seats out within 0.1%.
- A box still lies where it is left on a stair's steps, and the bots still take it for floor.
- Not fixed here: the Titanic's doorway to port of her second-class entrance on B deck opens
  on a railed stair's head and leaves a slot 0.36 m wide where seven walks of the probe stop
  dead. Moving the doorway moves its flood opening and the reference's flooding golden with
  it; a low solid in the slot is a wall across an opening, which her lint refuses.
