# 0113 — A bonus knocked loose settles before it is taken; the feed tells the own seat's alone

Status: accepted (2026-12-12)

Summary: A bonus knocked loose settles before it is taken: 1 s before anyone may (`loose_settle`), 3 s for the seat it came from (`loser_waits`), 2 s for its shover (`knocker_waits`), kept on the bonus (`loosed`, `loser`, `knocker`); bots close in and wait, let one they lost or knocked lie, and let be for 15 s one they get no nearer for 6 s; the feed tells a bonus taken or knocked loose only to the seat in it

Changes: revises 0105 (a bonus knocked loose is not taken at once)

## Context

A landed shove knocks one of the shoved seat's bonuses loose, 1.5 m along the shove, for anyone
to take (ADR 0105, Q8). On the GPU, a 12-minute Titanic match of eight had 2212 feed lines,
Double life knocked loose about 780 times and taken about 690: the seat it came from, or its
shover, took it straight back with a Grab, so one bonus passed between the same two brawlers,
and the feed said each pass.

Measured on the CPU first (`cargo run --release -p bots --example loose_churn`: bots only,
seeds 1–3, the Titanic and the steamer at 8 seats, the tug at 6, played to their end), a bonus
knocked loose lay a median of 1.0 s and was taken by the seat it was knocked from 28–45% of
the time, by its shover 15–20%, by a third seat only 35–56%.

## Decision

1. **It settles.** A bonus knocked loose lies `loose_settle` (1.0 s) before anyone may take it,
   so the seats round it can close in. The seat it was knocked from waits `loser_waits` (3.0 s)
   and its shover `knocker_waits` (2.0 s), so neither takes it straight back; then either may.
   It is still a pickup anyone contests (Q8): a shover that wins the scramble still steals it.
   Numbers in `data/rules/bonuses.json`, chosen from four tried (settle 1 alone; 1/3/3; 1/3/2;
   1.5/4/1.5): 1/3/2 cut the retakes by the seat it came from most for the least time lying,
   and left the shover a better chance than a late third seat.
2. **Where it is kept.** `BonusState` gains `loosed` (the tick it landed), `loser` and `knocker`
   (-1 for one that came any other way); `BonusState::open_to` gives the first tick a seat may
   take it by `LooseWaits`, the rules' waits in ticks. `GrabReach::bonus_taken` reads it, a
   `Grabber` now carrying its tick, so the sim, the HUD's prompt and the bots agree.
3. **Bots** respect it the same way: no Grab until a press would take it. A bot goes for one
   settling (it closes in), but lets one knocked from it or by it lie while its own wait is
   longer than its walk there by more than the settle. A bot that has gone for a bonus
   `bonus_give_up_s` (6 s) without its way there getting `bonus_nearer_m` (0.25 m) shorter — held off in a crowd,
   shoved back — lets it be, and every bonus within `bonus_by_it_m` (2 m) of it, for `bonus_forsake_s` (15 s)
   (`data/bots/*.json`). Without that, eight bots closing in on bonuses lying in the steamer's
   narrow way between her hatch and her stair jammed there (the wide soak, every ship, seeds
   1–3, 8 seats: 11 soft stuck reports going for a bonus, against 4 before; none with it).
4. **The feed** posts a bonus taken or knocked loose only where the own seat is in it ("You
   took…", "Bot 3 knocked X loose from you", "You knocked X loose from Bot 2"), as ADR 0112 does
   for the powers' lines; a bonus come (spawned or spilled: "X is up for grabs") and one dropped
   by a seat going out are still said for all. A watcher is told none of them.

## Consequences

- Before → after (loose_churn, all seeds of each ship; "taken by" of the loosed bonuses taken):

  | ship | knocks/min | median lay | by the seat it came from | by its shover | by a third seat |
  |---|---|---|---|---|---|
  | titanic (8) | 22.2 → 23.5 | 0.97 → 1.90 s | 28% → 8% | 15% → 9% | 56% → 83% |
  | steamer (8) | 11.4 → 14.5 | 1.13 → 2.40 s | 45% → 14% | 20% → 16% | 35% → 70% |
  | tug (6) | 20.3 → 20.0 | 1.00 → 2.20 s | 32% → 11% | 20% → 19% | 48% → 70% |

- Not changed: how often a shove knocks one loose (bot aggression is unchanged, Q21), so
  bonuses change hands as often as before, now mostly to a third seat. A seat that takes one in
  a brawl is still often shoved and loses it again within 15 s (about a third of knocks, as
  before). Should that still read as churn, a later change could hold a bonus just taken fast
  for a few seconds.
- A few more loosed bonuses are lost to the sea while they lie (18 → 23 on the Titanic's three).
- The snapshot's bonus rows carry `loosed`, `loser`, `knocker`: `MatchSim::SNAPSHOT_VERSION`
  15. The three knobs are in the data hash, so replays from before are refused.
- The knobs default to 0, so the Unity goldens (rules built by hand) play the reference's rules.
- Tested in `game/sim/tests/bonus_loose.rs` (settles, the two seats wait, none without a
  settle), `game/sim/tests/bot_bonuses.rs` (closes in and takes it as it settles, lets one it
  lost or knocked loose lie, lets one it is held off be) and `game/shell/tests/session.rs`.

## Confirmed

Confirmed by the owner, 2026-12-12: the seat that lost a bonus waits 3 s, its shover 2 s,
anyone else 1 s; the bots' give-up rule; the feed's takes and knocks loose for the own seat only.
