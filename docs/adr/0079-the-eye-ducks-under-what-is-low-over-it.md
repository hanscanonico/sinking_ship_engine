# 0079 — The eye ducks under what is low over it

Status: accepted (2026-12-10); revised by 0308 (the floor of every duck is `SQUEEZED_EYE`)

Summary: The eye ducks under what is low over it: one rule in the sim (`EyeRoom::eye_height`), a crawler's eye at `CRAWL_EYE`, the view easing it in time and never over it

Changes: revises 0054 (item 3: crawl spaces held too; the check and the ratchet test the ducked eye, its list empty)

## Context

ADR 0054 built the geometry of the eye against her solids as drawn, listed the 62 places of
her ships where the eye, 1.6 m over the feet, stands in a deck or a stair drawn over it
(`eye_headroom_known.txt`), and left them: fixing her data moves it from the Unity reference.
Of crawl spaces it said "a matter for the view (an eye that follows the body's height), not
for her data". The quick soak went on reporting them: 29 `eye_in_solid` in its 20 matches, the
steamer's stokehold under her lower deck for hundreds of seat-ticks (1.6 m of headroom as
drawn: the eye in the near plane of the deck over it all the way across), her stairs under
the edges of her forecastle, poop and lower decks, the trawler's deckhouse roof, the tug's
forecastle deck. The sim has no fault there, and its results must not move.

## Decision

1. **How high the eye may stand is one rule in the sim** (`game/sim/src/eye_clearance.rs`,
   engine-free, layout order): `EyeRoom::eye_height(feet, underfoot)` is `EYE_HEIGHT` where
   there is room, and under what is drawn low over the feet (its underside more than a step
   up) the near plane and `DUCK_CLEAR` (0.05) under that underside, never under `CRAWL_EYE`
   (0.5). The lowest of her solids near the feet decides. The eye is ducked all the way
   within `DUCK_FULL` (0.22: the near plane and a tick's walk) of a solid's edge, eased in
   from `DUCK_REACH` (0.38) off it, so its height has no jump as the feet come under an edge.
   `DUCK_REACH` is under a body's radius: a body a solid holds back never ducks for it.
2. **A crawler's eye stands at `CRAWL_EYE`** (`settled`): where the sim makes a body crawl
   the eye follows it down. 0.5 m is clear in the lowest space the sim lets a body into
   (0.8 m to a deck drawn 0.2 m deep), and is the floor of every duck.
3. **The eye looks ahead** (`eye_height_ahead`): the lowest it may stand along the next
   `LOOK_AHEAD` (0.25 s) of its going, `LOOKED` (1.76 m) at the most, so the view starts
   down before the feet are under. Ahead, only what a standing body stoops under counts
   (`STOOP`, 1.3): a deck at the chest holds a body back, and a crawl space is ducked into
   only at its edge, so walking up to a ledge does not squat the eye.
4. **The view eases it in time** (`game/client`). The match thread asks the rule each tick for
   the seat looked through (`match_loop::EyeHeights`): `Seen::eye_room`, how high it may
   stand, and `Seen::eye_wanted`, lower for what is ahead or where it crawls. The window
   draws it at `view::EyeDuck`'s height: eased toward what it wants by an exponential
   (`DUCK_TIME` 0.07 s down, `RISE_TIME` 0.15 s up, the same at any frame rate), and never
   over its room, which between two ticks is the lower of theirs. A seat's first frame, or a
   cut to another seat's eyes, starts where it wants to stand. So the eye is never drawn over
   the rule's height: it goes under an edge already ducked, and rises smoothly once clear.
5. **On a listing ship** the world's up carries the eye less far up its body's upright, and it
   ducks only as far as it still has to (`rise`, `reach`); `eye_hold` leans the ducked eye.
6. **Only a seat on its feet, not climbing, ducks**, as the eye check has it: a body aloft,
   afloat or on a ladder stands its 1.6 m, and the view eases across the change.
7. **The check and the ratchet hold the ducked eye.** `bots::checks` tests each seat's eye at
   the rule's height, unsmoothed: the highest the view may draw it, its ease and a crawler's
   eye only ever lower. Along the way from the tick before it tests the lower of the two
   heights, as the view takes it. The layout test (`eye_headroom.rs`) asks the same of every
   place a body stands or crawls, crawl spaces no longer left out; what it lists is where
   even the ducked eye is clipped.

## Consequences

- No ship's data changed, and nothing of the sim's: the quick soak's digests are the same.
  Its `eye_in_solid` went from 29 to 1: a seat for one tick on the steamer's stair 13, out of
  her double bottom, pressed under the edge of the stokehold's floor where the sim itself
  leaves no room to crawl (0.74 m), its eye at `CRAWL_EYE` within the near plane of the slab.
- `eye_headroom_known.txt` is empty: all 62 places of ADR 0054 have their eye clear ducked,
  the steamer's cabin stair 20 among them (its test now holds that), and every crawl space.
- A playtest's state line carries `eye`: the room and what it wants, for the seat looked
  through (`python tools/log.py --fields tick,feet,eye`).
- The duck's distances lean on her rules (a body's radius, its walk in a tick, the room the
  sim asks to stand and to crawl): `the_ducks_distances_fit_her_rules` holds them to her data.
- Left reading `EYE_HEIGHT` as they did: the sound's height over the sea and the sinking's
  slide cue (the feet reckoned 1.6 m under the eye: a ducked eye reads up to 0.25 m lower, a
  crawler's 1.1 m, and a crawler misses a slide's runnel), the seat marks' line of sight, the
  room probe, the deck debris. The first-person arms ride the camera and duck with it.
- As before (ADR 0054): the check and the rule reckon the eye on its body's upright, not
  leant; and a collapsed deck is still solid to them, so the eye ducks under where one was.
- A swimmer's or a jumper's eye under a low deck is not ducked.
