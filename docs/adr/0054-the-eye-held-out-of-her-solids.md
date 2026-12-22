# 0054 — The eye held out of her solids: one geometry, a ratchet and a check each tick

Status: accepted (2026-12-08); revised by 0079 and 0140 (the eye checked through `bots::watch`)

Summary: The eye held out of her solids: one geometry, a ratchet and a check each tick

## Context

A replay showed the camera going through a floor: on the steamer, ramp 20 runs under the edge
of platform 46 (the cabin corridor's deck). The eye stands 1.6 m over the feet, a deck is drawn
`deck_thickness` (0.2 m) deep under its top, and the camera's near plane is 0.05 m: near the
deck's edge the eye passes within the near plane of the slab, or into it. The Unity reference
data has the same stair. Our checks only looked at the feet: the soak (ADR 0020) and the replay
checker said nothing was wrong. The sim itself has no fault here: it has a deck's underside at
its height, so a body stands there with 1.8 m over it.

## Decision

1. **One geometry, in the sim** (`game/sim/src/eye_clearance.rs`, engine-free, layout order,
   no hashing): `EYE_HEIGHT` (1.6), `NEAR` (0.05), `STAIR_DEPTH` (0.25, a stair's stringers)
   and `NEEDED` (eye height plus near plane) live there. The client's `view::EYE_HEIGHT`, the
   drawing's `eye::EYE_HEIGHT` and `eye::NEAR`, the room probe's height, the sound's readings
   and the stair's drawn stringer depth all read them. `EyeRoom` holds a layout's solids as
   they are **drawn**, not as the rules have them: a deck a slab `deck_thickness` deep under its
   height, a stair its treads with `STAIR_DEPTH` under them, a blocker from its bottom to its
   top (box or round). It answers `headroom(feet, underfoot)` (the lowest underside directly
   over a point more than a step up) and `clipped(eye)` (the first solid the eye is in or
   within `NEAR` of). Both the game's crates and the bots reach it through `sim`.
2. **The layout test is a ratchet** (`game/sim/tests/eye_headroom.rs`): every ship in
   `data/ships/`, every stair sampled 5 cm along and 10 cm across, every deck under whatever
   is over it, wherever a body stands upright (the sim's headroom leaves it room to stand, and
   no deck edge, stair or blocker it is held back by is within its radius). The eye has its
   room where the headroom over the feet is `NEEDED` or more and the eye, `EYE_HEIGHT` over
   them, is clear of every solid beside it. The places that fail are listed in
   `tests/eye_headroom_known.txt` with their worst headroom; the test fails on one not listed,
   one worse than listed and one listed that no longer fails. Fixing them changes her data away
   from the Unity reference: a decision of its own, after which the list shrinks.
3. **Crawl spaces are left out of the list.** Where the sim makes a body crawl, the view still
   puts the eye 1.6 m over its feet, through the deck over it: a matter for the view (an eye
   that follows the body's height), not for her data. The checks each tick report them, marked
   `(crawling)`.
4. **The soak and the replay checker check the eye each tick** through `bots::checks`, which
   both examples share (outside her decks, off its floor, the eye): each seat on its feet, not
   climbing, has its eye — on its own upright, as high as the world's up carries it 1.6 m —
   tested in the frame it stands in (Faces), at the tick and along the way from the tick
   before, as the window draws it between them. The soak counts it as **eye_in_solid**, soft,
   once a match a place (what the seat stands on, what its eye is in), and its report lists the
   places across matches, one line each with a repro; the replay checker prints a line with the
   clock each time a seat's eye goes in, and a summary by place.

## Consequences

- The steamer's stair 20 and the rest of her lower stairs are known and listed, not fixed.
- The eye check reports the upright eye; the client leans it toward her high side as far as
  no wall stands (`eye_hold`), so on a listing ship the drawn eye may differ by its lean.
- A collapsed deck is still solid to the check (the layout does not know the pose).
- A fallen funnel's blocker stands, to the check, only to where it broke off, as the sim has
  it (`Surfaces::blocker_top`, `EyeRoom::clipped_with`; amended 2026-12-08): bodies walk
  through the stump's round, and the first soak of every ship reported their eyes "in" the
  freighter's blocker 60 and the small Titanic's funnel (blocker 36) until it did.
