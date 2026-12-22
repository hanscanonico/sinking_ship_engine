# 0292 — A body on a stair ducks under no rail of that stair

Status: accepted (2026-12-20)

Summary: A body on a stair ducks under no rail of that stair: her stairs' handrails are boxes hung a head over the deck below, and a body low on the stair leaned out under them (the deck beside it a floor to duck onto) until, a step higher, the rail threw it back 0.2 to 0.4 m; standing on a stair it now meets that stair's rail by its end; the rails lowered or lengthened in her data stuck twice the bots and closed ways

## Context

An open stair's handrails are, to the sim, thin boxes stepped down its side, their undersides
hung 1.71 m over the deck below so that a body on that deck walks under them. A body ducks
under a box that has a floor beyond it within a step of its feet (`crawls_under`). For a body
low on the stair that floor is the deck beside the stair: it leaned out under the rail, its
middle still on the stair and most of its width past the rail. One step's height up, the deck
was no longer within a step, the rail held, and the body was put back whole in that tick:
0.2 to 0.4 m sideways, on every open stair of the fleet. Where two stairs run side by side
the floor beyond is the other stair, and it happened higher up.

What does not put it right, both tried in her data and put back:

- The rails' boxes lowered onto their stairs. A rail then stands 0.1 m out of the stair's
  side at deck level, and a body slid along that side stops dead on the rail's end: over
  1,920 matches 352 distinct bots stuck against 174 (the barque 124 against 16).
- Boxes added down to the rails' feet. Most rails have none over their lowest metre, and that
  is the way on and off: on the steamer two stairs meet foot to foot, and the boxes closed her
  main deck to whoever came down one of them.

## Decision

Under our rules (a body on its feet, `end_bevel` over 0), a body standing on a stair ducks
under no thin box that lies along that stair's side within its run: the stair's own rail. It
meets the rail's first box by its end, as a corner, and is turned in along it. A body on a
deck is as it was, and so is her data.

## Consequences

- The probe: 396 findings against 520; the barque and the ferry are clean.
- A test in `loose_furniture`: a seat climbing a railed stair aslant, from thirteen starts, is
  nowhere put 0.2 m by no speed of its own (0.21 m before).
- The bots' goldens of ours and the quick soak's digests move.
- What the probe still finds most: bodies on a stair under a deck's edge (the steamer, the
  Titanic), her cargo, and the Titanic's buzzes.
- Not seen by the owner.
