# 0096 — Regions exposed apart by day

Status: accepted (2026-12-11); amended 2026-12-11; revised by 0097

Summary: Regions exposed apart by day: the engine may move a region standing far off middle grey part of the way back (`shoal_render::LocalExposure`), the light round each pixel found by a blur that keeps to its side of an edge, so no halo; the game's day and dusk lift a dark region by three quarters of its stops past three under grey, five at most, and lower a bright one by half its stops past two over, three at most, so the day through a door reads from a room, and a stairwell or a windowless room from the deck; none at night

Changes: revises 0037 (a step of the post stack before the tone curve; bloom's chain drawn part of the way down without bloom)

## Context

The frame has one exposure (ADR 0002, 0037): the meter puts the middle of its histogram at
middle grey. By day her rooms stand eight to ten stops under her sunlit decks, as a real
room does under a real sun (her rooms' daylight comes through their openings: ADR 0045,
0072), and the tone curve shows some six stops over middle grey and five readable under.
So from a room the day through an open door was a white sheet, with nothing of the deck
the door leads to; from the deck a stairwell or a doorway was black. A camera shows the
same; an eye does not, because it adapts to the part of the view it looks at.

A wide blur of the picture as the measure of "the part of the view" draws a halo along
every edge between a room and the day.

## Decision

1. **The engine may expose a frame's regions apart** (`shoal_render::LocalExposure`, on
   `Lighting::local_exposure`; none by default, costing nothing). The light round each
   pixel is gathered from the scene at an eighth of its size, as the mean of its stops, and
   blurred across and then down, the taps counting by how near they are and by how near
   their light is to the texel's own (`local.wgsl`, `local.rs`): a room and the day beside
   it each keep their own. The tonemap reads the four texels round a pixel, those on the
   pixel's own side of an edge first, and moves the pixel by a share of the stops its
   surroundings stand off middle grey, past a spare amount, up to a most; each side of
   middle grey has its own three (`LocalSide`; `tonemap.wgsl`'s `local_stops`, mirrored for
   the tests in `LocalExposure::stops`). A region lowered takes its bloom down with it; one
   lifted leaves its bloom as it is, so glare is never lifted into a dark doorway.
2. **It reads the scene, not the bloom chain** (amended: first it read the chain's
   eighth-size level). The chain's first level holds no light over eight times white and
   weighs bright texels down, both for the bloom's sake, so a region more than five and a
   half stops over grey was measured short and never lowered by its most. Its own gather
   also needs no bloom: the Low preset keeps it, and what a seat sees through a door is the
   same at every preset.
3. **The game's day and dusk use it** (`dusk::DAY_LOCAL_EXPOSURE`, `Sky::local_exposure`,
   `applied::local_exposure`): a dark region is lifted by three quarters of its stops past
   three under grey, five at most (amended: first by half, three at most); a bright one
   lowered by half its stops past two over, three at most. The night has none: its dark is
   meant (ADR 0042), and its highlights are the meter's to hold (ADR 0095).
4. **A shot's first light is the day's too** (`lib.rs`): the fleet's shots without `--time`
   never pass through a sky, and would not have shown it.

## Consequences

- The tug's wheelhouse by day, the same bot match off and on: the deck, the rail and the
  deckhouse outside its door read where there was a white sheet, its windows show the sky's
  clouds, and the stairwell's floor reads. No halo at the door's frame.
- Lamp-lit rooms are nearly as they were (a first try with two spare stops on the dark side
  lifted the trawler's fish hold a full stop over 44% of its shot and took its mood; three
  leaves it 1.3%).
- A windowless room seen through its door from the sunlit deck (the tug's casing, the door
  ADR 0045 was written for) stands eight to eleven stops under the sunlit wall beside it,
  by the room light's own sums: one doorway facing away from the sun, a dark lining. With
  three stops of lift it stayed black (9 of 255). Amended the same day: with three quarters
  of its stops past three, five at most, its far door, its lamp, its walls and its grating
  read from the deck, with no noise brought up; the trawler's lamp-lit hold is lifted three
  quarters of a stop where it stood four under. `tug-deck` and `trawler-hold` accepted
  again with the amendment.
- Of the fleet's 17 shots seven move past the tolerance, all by a few hundred to a few
  thousand pixels (`trawler-hold` the most: 18,518, the most 55 of 255) and six more under
  it; the thirteen are accepted with this. The night's and the two from far outside are as
  they were.
- Amended the same day, with the gather: through the tug's wheelhouse door the sky's
  clouds, the horizon and the deckhouse's shading read where they were near white. A thin
  bright thing over a dark region (a handrail over a stairwell) no longer makes the region
  count as bright, and is lifted with it. Thirteen of the fleet's shots move past the
  tolerance by small scattered parts (`tug-deck` the most, 9,223 pixels), accepted again.
- The cost is three passes at an eighth of the scene's size and four reads in the tonemap,
  and two more small pipelines at the start.
