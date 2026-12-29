# 0600 — A hard bot charges before you are in reach

Status: accepted (2026-12-28); revises 0356 (when a bot charges, and which edges it keeps off)

Summary: Hard bots ambush: with a seat within 5 m where a charge would throw it, they charge while it is still out of reach, face it, walk in with it held up to 3 s and let go once it lands (`ambush_read`, `ambush_m`, `ambush_s`); they keep off edges a stronger shove than a quick one would reach (`throw_fear`); a bot its lean takes to and fro stands; 59.4% of wins against the hard bots before, over 500 matches; `rivals` tells places ahead with their error

Changes: revises 0356 (points 2 and 3), extends 0598 (a lean that gets a bot nowhere)

## Context

The owner asked for better bots, hard above all. ADR 0598 left none stuck, but hard won no more than
before, and its knobs were at a plateau: each of nine moved either way won nothing.

What throws a hard bot was counted over 120 matches, 56,110 shoves landed:

- 2.4% of shoves send anybody in; four in five of those that do land within 4 m of an edge;
- there, a quick shove from the front sends 11% in and a charged one 38%;
- yet 3% of the shoves were charged: a bot charged only at a seat already in reach, with nobody
  facing it, and let go the tick the charge was full, whoever was there;
- the rules let a charge be held for good at no cost till it is let go, and it then lands with no
  windup (`fire`). Players do it.

## Decision

1. **An ambush** (`lies_in_wait`). Its own target first, or else anybody seen on their feet within
   `ambush_m`, no wall between, where a charge from here would throw them: it presses, faces them, and
   goes on its way with the charge held. It lets go the tick it would land on anybody, or after `ambush_s`. Not while
   it spars.
2. **It keeps off the edges a charge would reach** (`throw_fear`): the lean inboard (ADR 0356) was
   worked out for a quick shove, 2.9 m of slide; a charge carries 4.8 m. Hard fears one half way
   between the two, and leans harder (`inboard_weight` 0.9, from 0.6).
3. **Hard only.** Easy and normal have 0 of each.
4. **A lean that gets a bot nowhere is stood at**, on every tier that leans. Fearing more edges, two
   hard bots of 1,000 matches went to and fro to the end: leaning off one edge, then off another.
   ADR 0598 stood a bot sent back the way it came, but counted afresh each time the lean was nothing
   or the bot walked a step of its own. Now a second of leaning within three body radii, seen, not
   reckoned, is enough.
5. **`rivals` tells the places ahead**, with their error over seeds. A win is one seat of eight: the
   same change read 50% and 60.5% of wins over 200 matches each, and 0.2 to 0.3 places both times.

## Alternatives

Each played against hard with what is above, 200 to 300 matches; places ahead, or wins where that
was all there was yet.

| Tried | Came to |
|---|---|
| Stand braced where somebody could throw it | 53% ± 3: a charge breaks the brace; shoving from it, 44% |
| Press Grab in time to catch the rail when thrown | 44% ± 3: a staggered seat's press is dropped, and six in seven leave the deck staggered |
| Step off the line of a seat seen charging | 53% and 49.5% ± 3 |
| No shove that throws nobody, by an edge; anywhere | -0.02 ± 0.10; -0.18 ± 0.08 |
| Guard climbers from 8 m, not 4 | -0.06 ± 0.08 |
| Ambush whoever comes, thrown or not | -0.17 ± 0.08 |
| Let go only for a sure throw | -0.09 ± 0.09 |

## Consequences

All on seeds nothing was picked on, 500 matches each (15001 to 15050, five ships, sides swapped), on
the bots as they are after ADR 0601. "Before" is hard's profile as it was, in the same build.

| | Before | Now |
|---|---|---|
| Hard now against hard before: wins | 40.6% | 59.4% ± 2.0 |
| the same: places ahead | | 0.49 ± 0.06 |
| the same: others sent into the sea, a bot a match | 1.20 | 1.81 |
| the same: sent in itself | 1.55 | 1.46 |
| Hard against normal: places ahead | 0.77 ± 0.07 | 0.94 ± 0.07 |
| Hard against normal: wins | 78.0% ± 1.9 | 81.8% ± 1.8 |
| One normal among seven hard: wins | 4.2% ± 0.9 | 2.8% ± 0.7 |
| the same: its places ahead | -0.61 ± 0.10 | -0.84 ± 0.10 |

Hard now against hard before was played four times over, each on seeds of its own, as ADR 0601's
mends came in: 62.6, 58.6, 59.8 and 59.4% of wins.

- Against normal it gains less, for hard had about four in five already; a lone normal seat, the
  nearest there is here to somebody playing alone, does worse.
- 24 hard matches on the freighter and the Titanic: no bot stuck. For the others see ADR 0601.
- It can be seen: a seat with a charge held stands with its arms drawn back, sparks off its fists
  (`figure_moves`, `seat_charge`). What is gone is the windup between letting go and landing.
- Nobody has played against it yet: whether it is fair to somebody at the rail is the owner's to
  feel. `ambush_read` below 1 makes it rarer.
