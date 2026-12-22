# 0299 — A riding bot held by a wall stands

Status: accepted (2026-12-21)

Summary: A bot walking from her low side on a lurch's warning stands once it has stayed 3 s within a body's radius of one place, where it pushed at a wall the whole warning (the steamer's pocket between a stairwell's rail and her bridge stair)

## Context

Warned of a lurch, a bot within `ride_margin_m` of a drop on her low side walks straight
away from it until the lurch is over. A warning lasts up to half a minute. Where a wall
stands in its way the bot pushed at it the whole time: its heading is turned a quarter by
`clear_heading`, and turned a quarter again by the stuck rule, back at the wall.

On the steamer a body walks in by the free end of a stairwell's rail to a pocket half a
metre wide between that rail and the bridge stair's side, and can only leave the way it
came. 19 of the 67 distinct bots stuck there in 1,920 matches were riding in that pocket.

## Decision

A bot walking from her low side that has stayed within a body's radius of one place for 3 s
(`HELD_S`) stands there: it is as far from the low side as it gets. It watches its mark,
and braces when the lurch comes, as a bot far from the low side does.

- Not at the first thinks stuck: on the trawler a crate the slope pins on a bot at her low
  rail is left by turning aside within a second or two. Standing at once kept 17 more bots
  there (stuck 23 to 40).
- Not for every intent: a stuck bot turning back the way it came as its third try was
  measured on the steamer and left more stuck (46 to 53).

## Consequences

- 1,920 matches against the same main: see the commit. The steamer's riding bots stuck go
  from 19 to 5.
- Left on the steamer: bots boxed between two crates in the alley beside her bridge stair
  (they do not jump the hatch beside them), and a bot forward by her forecastle that hunts
  into its wall whenever it is just out of the margin.
- The bots' own golden and two soak digests move.
