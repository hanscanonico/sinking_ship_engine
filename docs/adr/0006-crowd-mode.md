# 0006 — Crowd mode: her layout crowded, her match unchanged

Status: accepted (2026-12-06); revised by 0056

Summary: Crowd mode: her layout crowded, her match unchanged

## Context

ADR 0001 promised Crowd mode: the Titanic played by 64 to 128 seats, the showcase of an
engine built for agents working side by side. Her data takes 4 to 16 seats and has 16
spawns. The sim is held to the C# goldens, so the crowd must not change any rule, and must
not touch a match of 16 seats or fewer.

## Decision

1. **A crowd is a layout, not a rule.** `sim::crowd::crowded(layout, seats, rules)` copies
   her layout with her seat cap lifted and more spawns. Her own 16 come first. The rest are
   found ring by ring round each of hers, on the deck it stands on: a place 1.25 m from every
   other start, 0.9 m in from the deck's edges, and clear of each blocker standing across a
   body's height. The order is fixed and it reads her layout alone, so the crowd is the same
   on every machine and thread count.
2. **`crowd_config(config, seats)`** makes the same match (seed, rules, scenario, tier,
   goal, bonuses) on the crowded layout, for 64..=128 seats only. `bots::config(ship, seed,
   seats)` makes one whenever it is asked for 64 seats or more. The game's `--seats 128` is
   all it takes.
3. Every bot still has floors of its own (ADR 0005). On a 128-seat Titanic they cost about
   40 s of CPU, built side by side on the pool.

## Consequences

- No sim rule, golden or 16-seat match changes. `game/bots/tests/crowd.rs` holds the crowd
  to her decks and apart, and to the same places every time.
- A crowd's ticks cost what 128 bots cost, so they must not run between two frames on the
  main thread. ADR 0007 covers where they run instead.
- Deep-cloning one built walk graph would cut the floors' 40 s of CPU. Done in ADR 0010.
