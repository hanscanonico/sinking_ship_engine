# 0596 — Each bot is after something of its own

Status: accepted (2026-12-28); revises 0356 (its tempers)

Summary: Ten tempers in place of four, each after something of its own: bruiser, stalker, survivor, scavenger, thief, avenger, vulture, rover, warden, king; dealt by the match's seed, none twice till all ten sit; a draw brings a bot off its perch after one seat, a roam walks it round her rooms, and ground others stand on counts for less; past 30% of her decks under all play for their lives; the `tempers` tool counts what each does

Changes: revises 0356 (point 7: four tempers that leaned a few knobs each), extends 0113 (a lifebuoy is given up as a bonus is)

## Context

The owner saw bots often doing the same things, and all in the same place because of it, and
asked for bots with characters of their own: one after her bonuses, one careful, one that goes
at the others to be rid of them or to take what they hold, and more besides.

Counted by a new tool (`tempers`), they were right. Of eight normal bots, the fullest place held
70 to 76% of the seats still in, a bot had 2.7 others within 4 m, and was alone 6% of the time.
The four tempers of ADR 0356 threw the same 19 shoves a minute each. Three things made it so:

- every bot goes to the one highest perch it can reach;
- off that perch, going at a seat is worth a tenth (`survival_hunt_scale`), whoever the seat is;
- every bot goes for the same bonus, the one worth most near all of them.

A temper only multiplied a few knobs, so it changed none of the three.

## Decision

1. **Ten tempers** (`BotTemper`), each a goal and not a strength:

   | Temper | What it is after |
   |---|---|
   | Bruiser | anyone, anywhere; pays every shove back |
   | Stalker | a seat with nobody near it, best by an edge; keeps off a fight |
   | Survivor | ground of its own, away from whoever comes near |
   | Scavenger | her bonuses, and her rooms between them |
   | Thief | whoever holds bonuses, for what a shove knocks loose |
   | Avenger | nobody, till one shoves it; then that one, for 40 s |
   | Vulture | the staggered, the winded, and those at blows with another |
   | Rover | her rooms and decks, seldom where the others are |
   | Warden | a low open deck, to send back whoever climbs out |
   | King | her highest ground, held against all comers |

   They are dealt by a shuffle of the match's seed: none sits twice till all ten do.
2. **A draw** (`brawl_draw`, `prize_draw`, `lone_draw`, `weak_draw`): what of a seat is worth
   leaving the perch for. A seat that draws a bot is gone at off the perch at its whole worth.
3. **A roam** (`BotRoam`, `Intent::Roam`): a walk round her rooms and decks, a stop at a time,
   those not yet seen first, on a stream of its own. A bot that hides (`keep_off_m`) goes to the
   stop farthest from the others and stays till somebody comes.
4. **Ground others stand on counts for less** (`perch_share_m`): each seat on a perch takes that
   many metres off its height. A bot leaves its own only for one a metre better.
5. **A bonus somebody else is nearer to is worth less** (`bonus_yield`).
6. **It ends at 30% of her decks under** (`BotTemper::UNTIL`): from there no draw and no roam.
   A temper that kept on hiding below while she went would only drown.
7. **They know no more than bots did.** All of it comes through `BotView`: a seat in sight, one
   within earshot, or one as last seen. What a thief reads, a player sees too, as the bands a
   seat's bonuses show as (ADR 0112); within earshot it reads them through a wall, which a player
   cannot.

8. **A ring it gets no nearer to is let be** (`BotChase`), by the count a bonus had (ADR 0113,
   0306). Bots that walk her rooms met one slid behind a stairwell's railing, and walked at that
   railing to the end of the match, as main's would have.

The new knobs are 0 in every tier and set by tempers alone, so they are not in `data/bots`. A
`temper_spread` of 0 gives the tier as it was.

## Alternatives

- **Wider multipliers on the old knobs.** The three causes above are choices, not weights: ten
  times nothing is nothing, and one highest perch is still one.
- **Tempers in the tiers' data.** Ten more tables a tier, for numbers no tier would differ in.
