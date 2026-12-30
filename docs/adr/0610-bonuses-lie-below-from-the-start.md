# 0610 — Bonuses lie below from the start

Status: accepted (2026-12-30)

Summary: Bonuses lie in her low rooms as play begins, one to two seats (`below_per_seat`), mostly the strong kinds (`below_odds`), at spots her data marks (`from_start`), never in a room wet within 20 s (`below_dry`); the water takes those nobody fetched; one feed line tells of them (`BonusesBelow`); bots look twice as far for them (`below_range_share`); a bot reads a room's corner that lies in no cell of hers in the room's own, no longer as the sea (the trawler's engine room read as flooded); the `below` tool measures who fetches them

Changes: extends 0104 (the supply's times and kinds are as they were)

## Context

The owner thought a match would be more fun with objects at the bottom of her as it starts. Nothing lay aboard then: the first bonus came
8 s in, and on her smaller ships seldom below (2 places of 14 on the freighter, 2 of 12 on the ferry, 2 of 8 on the tug). Nothing sent
anybody down into the rooms the water reaches first.

## Decision

1. **One to two seats**, rounded up, laid as the match is made (`MatchSim::lay_below`), by a seed stream of its own (`"bonus below"`):
   the
   plan's draws are what they were, so the supply comes when it did and of the kinds it did. Only its place may shift, as a spot that holds
   one of these is not free.
2. **Where her data says.** A spot's `from_start` is 0 (never), 1 (also: the supply comes there too) or 2 (only from the start: a second
   spot in a big hold, which the supply leaves alone, so that its share below stays what it was). A room still has one spot of the supply.
   Marked are her lowest rooms that are not crawled in. On the Titanic it is 16 halls, passages and stairs' feet on E and F decks, all
   along her: her keel is 65 to 145 m from a spawn, these 28 to 68 m from the nearest.
3. **The strong kinds mostly**: Double life and Heavy hands three times as likely as most, Steady, Strong arms and Sprint twice; High jump
   and Finder never.
4. **The water is the clock.** A bonus at a spot is lost with its room, as before. A room wet within 20 s of play gets none: the schedule
   is asked for the pose then.
5. **One line tells of them**, as play begins: "Bonuses lie below, until the water takes them". One line each would fill the feed.
6. **Bots** look for them twice as far as for others. Which of them go is their temper's doing, with no rule for it.
7. **None in the film, nor in a match jumped to past its start** (`MatchJump`, for looks and playtests): by then they are fetched or drowned.
8. **A bot reads a room's corner that lies in no cell in the room's own cell** (`ShipPose::above_water_held_in`), as the match reads a
   room's floor by its middle's (`Surfaces::floor_wet`). No bot ever went for a bonus in the trawler's engine room, nor through it to her
   steering gear (0 of 64): a bot asks whether a room is dry at its corners, a body's radius in from its walls, and two of that room's lay
   in a crack 0.05 mm wide between two sections of her hull, which counts as outside her, so as the sea.

## Consequences

- Replays of matches with bonuses from before are refused, as the rules and the ships' data changed; a server and its players need the
  same build.
- `cargo run --profile play -p bots --example below` (`docs/tools/soak.md`) says who fetches them. Normal bots, 8 seats (6 on the tug,
  16 on the Titanic), 40 seeds (6 on the Titanic), the first two minutes:

  | ship | fetched | half of them by | taken by the water | went below, before → after |
  |---|---|---|---|---|
  | barque | 97% | 11.3 s | 2% | 53 → 82% |
  | ferry | 99% | 5.2 s | 1% | 21 → 43% |
  | freighter | 99% | 9.3 s | 1% | 20 → 48% |
  | steamer | 89% | 6.8 s | 7% | 39 → 47% |
  | trawler | 85% | 11.6 s | 5% | 39 → 75% |
  | tug | 98% | 5.6 s | 1% | 45 → 63% |
  | titanic | 96% | 23.9 s | 0% | 34 → 66% |

  Easy bots fetch 2 to 59% and leave the rest to the player; hard ones nearly all, half of them within 4 to 9 s.
- 960 matches of normal bots and 960 of hard ones (barque, ferry, steamer, trawler, tug; 8 seats) against main's: none stuck before or
  after, seats that pace 3 → 2 and 0 → 1, a match as long (500 → 502 s, 496 → 502 s), bonuses taken 108 → 132 and 104 → 130 a match.
  Swimmers bob and are shaken in a few seats more (bob 227 → 235 and 135 → 159, shaken 36 → 47 and 18 → 35, of some 7,300 seats): no
  cause found.
- On the Titanic (32 matches of 16 seats a side) 2 seats paced on main and 3 here, all on the two stairs from B deck up to A deck by
  x -89.5: their foot lies 19 cm from a railing, and a bot finds no way off it. An old fault, left. Her ticks cost 6% more at the median
  in the first 90 s, the slowest no more.
- Her hull's sections part by 0.05 or 0.1 mm where her data rounds them: one place on the trawler, two on the ferry, some twenty on the
  freighter, a hundred on the Titanic. Left as it is: with the cracks closed in `ShipStructure::section_at` the freighter's sinkings
  left the reference's, which the sim is held to.
