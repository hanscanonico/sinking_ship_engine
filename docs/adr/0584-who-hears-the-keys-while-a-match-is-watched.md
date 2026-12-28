# 0584 — Who hears the keys while a match is watched, and what it is seen as

Status: accepted (2026-12-28), revises ADR 0583

Summary: each screen over a match gives the view its own share of the keys, the mouse and the pad (`hears::Hears`): none behind a menu, flight alone in the photo mode, all but the plate's own in a replay; Q and E fly the free eye while it follows no one; Q never quits; a replay is sought by a pad's shoulders and looked round in with the right mouse button; one phrase says how the match is seen (`Words::viewing`), in the HUD's line and the replay's plate; an eye with no seat is on the piece of her it is by, for her water and her sound

## Context

A QA pass of watching, the free camera, the ghost and replays (2026-12-27) found 27 faults. Most came from three causes.

- Every key reached everyone. Behind the pause the ghost still walked, in the photo mode E left the framing for a bot's eyes, in a
  replay Space paused and jumped, and Q, "the seat before", quit the game once the results were up.
- What the HUD said of the view was made at a tick, in three places. A match standing still kept the last line, and the replay's
  plate said "through Bot 2's eyes" to a ghost.
- What is drawn round an eye was that of a seat. A ghost had the frost, the breath and the shove warnings of the seat it had left,
  and was taken to be on her whole ship after she had parted.

## Decision

- `hears::Hears::of` tells by the flow's screen what the view hears, and `Play::steer` hands on no other input. A plate over a match
  keeps the arrows, a replay's plate Space, Escape, the arrows, the left button and a pad's A, B, Start, shoulders and d-pad up.
- While the free eye follows no one, E and Q fly it and do not switch the seat; the line says so. Following, they switch (ADR 0583).
- The results have no key to quit: their button does it.
- In a replay a pad's d-pad switches the seat as in a match, so its ten seconds are on the shoulders. The pointer stays the plate's; the
  mouse turns the view while its right button is held. Play at the end plays it again from its first tick.
- The line along the bottom says the view's keys, and in a replay the plate says whose eyes. Both are made again when the view
  changes, the match standing or not (`MatchLoop::look_again`). A seat that is out is said to be, and so is a ghost with no floor.
- A match newly made begins with no ghost and no eye followed (`MatchView::begin`); after another, from off the whole ship.
- With no seat, the eye's and the ears' piece of her is the ghost's, or the standing one nearest a free eye.
- The free eye's step back from a head stops 0.3 m short of a wall. A body is not drawn round an eye in its head, on a slope as well.
- After a match's last tick what was thrown in the air comes down by the frame's clock. Paused, it hangs: a pause is a still.

## Consequences

A key added to a screen over a match is given its share in `hears.rs`, or it reaches the view as well. The settings refuse a switch of
view on a replay's key (`bindings::REPLAY_KEYS`, now with Up and Down). They do not for the mouse's left and right buttons or a pad's:
a switch put on one of those works in a match, and in a replay does what the replay has it for.
