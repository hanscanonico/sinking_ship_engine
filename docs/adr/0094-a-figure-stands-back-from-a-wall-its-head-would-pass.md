# 0094 — A figure stands back from a wall its head would pass

Status: accepted (2026-12-11)

Summary: A figure stands back from a wall its head would pass: a lunge carries a head past the body's radius, so the drawn figure is moved back, level, by what its crown as last posed would pass what blocks sight (`eye_hold::crown_held`, `Crowd::back`); drawn only, on its feet on her decks

## Context

The sim holds a body off her walls by its radius (0.4 m), and a figure is drawn with its
feet where the sim has the body. A pose carries the head further than that: a shove's lunge
bends a figure forward at the waist, its head some 0.9 m ahead of its feet. A bot shoving at
a seat that stands at a wall, or shoved against one, is drawn with its head and shoulders
through the wall: from inside the room it has no head, from outside one sticks out of the
plating. Seen in a trawler match at 00:20, eight seats in her wheelhouse.

The eye of the seat looked out of already has this care: it leans as she lists and is held
short of what blocks sight (`eye_hold::held`).

## Decision

1. **A drawn figure is moved back, level, by as much as its head's crown would pass a
   wall** (`eye_hold::crown_held`, the eye's hold with a clearance of its own): the crown as
   the figure was last posed (its head's joint and 0.2 m along the head), asked along its
   lean from over its feet with `Surfaces::line_of_sight`, kept 0.14 m short of what blocks
   it, at most back over its feet. A lean under 0.2 m is not asked about: with the
   clearance it is within the body's radius.
2. **Drawn only, in the crowd** (`Crowd::back`, `people.rs`): the figure's place in its
   piece and its holder (its charge's sparks) are moved; the sim's body, the heads others
   look at and the seat's own eye are not. Held at once, let go at 2 m/s, so a figure that
   leaves the ground mid-lunge does not jump forward.
3. **Only where the people's own surfaces answer**: a body on its feet, on her decks'
   frame, on her first piece (`Stand::held`), over the surfaces the scuffs already had made
   off the frame (now `People::ground`), with her doors as far shut as her pose has them.
   A swimmer, a climber, a body in the air or on a wall she has rolled onto is drawn as
   before.

## Consequences

- The trawler's wheelhouse at 00:20: the lunging figure's head is this side of the wall,
  its hand on it, its feet up to half a metre further into the room than its body is.
- Its feet may stand in another figure's: figures overlap in a lunge already.
- One sight line a leaning figure a frame, seven more for one that is held: nothing to measure in a
  frame (a steamer match of 15,000 frames with no slow one past its load).
- The fleet's 17 shots are the same.
- Left: hands and elbows still pass a wall (a shove's arms reach further than its head);
  a swimmer's head in a flooded room's wall.
