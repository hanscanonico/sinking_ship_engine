# 0300 — A jump mounts a low thing

Status: accepted (2026-12-21)

Summary: A jumper with no floor a step under it and one a body's radius the way its stick goes steers as on its feet (`mount_control`), so a jump at a hatch or a crate lands on it from standing against it; in the air elsewhere as before

## Context

A jump rises 0.9 m, and her hatches, crates and coamings are 0.5 to 0.8 m high: the fleet
has 472 such boxes a body could stand on. A seat could land on one only by a run-up of the
right length, so that it met the box's face as its feet cleared the top. Stood against the
box, or a stride short, its speed was taken by the face, and in the air a jumper has a
tenth of a walk's quickening (`air_control`): it gained 0.35 m in the whole jump, came down
beside the box and was put back on the deck. A player pressed against a crate and jumping
at it hopped on the spot.

It showed in the bots first: on the steamer, crates slid off her hatch into the alley
beside it and boxed bots in there, between two crates, the hatch and her bridge stair.
Nothing they could do would have got them out: not even a jump.

## Decision

A jumper steering in the air, with no floor within a step under it and one within a step
of its feet a body's radius the way its stick goes, quickens as on its feet
(`mount_control`, 1.0 of a walk's; 0 in the reference's rules, where `air_control` stays).
That is the edge of something it can land on: it gets over the edge and lands.

- Only a jumper that steers: a fall, a body thrown or staggered flies where it was sent.
- Over an open deck, or with the floor still within a step under it, nothing changes.
- The same holds at a stair's side and at the far edge of a gap, a body's radius short.

## Consequences

- A seat against a hatch 0.6 or 0.8 m high, or 1.5 m back from it, lands on it; under the
  reference's rules it comes back down beside it (tests). In the game, on the steamer, a
  seat held by her hatch jumps and stands on it 0.4 s later.
- The reference's own jump test held a jump a stride short to fall back: it now holds that
  to the reference's rules and the landing to ours.
- Bots do not jump: every soak digest and golden is the same. A rule of the data is added,
  so the data's hash moves and a replay made before does not play.
- Not done: a bot boxed in does not jump yet. That is the next step.
