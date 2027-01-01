# 0111 — Bots use every power

Status: accepted (2026-12-12); revised by 0641

Summary: Bots use every power: worths for the six kinds, Finder widening their bonus range (`finder_range_share`), Brace held through a kick, a swimmer's Undertow pulling a seat in, their reckoning, edges and swims at their own pace

## Context

The owner wants bots to use every new power (spec Q18). Most of them work by themselves; a bot
needs to know only where its own play changes.

## Decision

1. **What it wants.** Each tier values the six kinds in `bonus_worth` (Sprint and Heavy hands
   0.7, Brace kick 0.6, Slide tackle 0.5, Undertow 0.4, Finder 0.3).
2. **Finder.** Each Finder held widens its bonus range and its swim for a bonus afloat by its
   tier's `finder_range_share` (0.5): `BotProfile::finding`.
3. **Brace kick.** Holding one, it holds Brace from its shove's press, or through a charge,
   until the shove is past its active ticks, so every shove lands as a kick.
4. **Undertow.** A swimming bot holding it, not climbing, not sparring, turns to a seat out of
   the water within a shove's reach that its shove would reach up to and presses Shove once its
   look lands it, before it swims for a bonus or a way out.
5. **Sprint.** Its reckoning walks and eases at its own pace, its escape from an edge is cut to
   its own top speed, and its swim's reach and a bonus afloat's cost are timed at its own swim.
6. **Slide tackle** needs nothing of its own: a sprinting bot hunting its mark runs into it, and
   one sliding down a deck slides into whoever is below.

## Consequences

- `data/bots/*.json` gain `finder_range_share` and the six worths; the bots' goldens and the
  soak's digests moved with them and with ADR 0109.
- Bots with none of the new kinds play as before.
- Tested in `game/sim/tests/bot_powers.rs` and `game/sim/tests/bot_bonuses.rs`.
- Soak: see ADR 0110's, run with the bots using every power (no hard finding).

## Confirmed

Confirmed by the owner, 2026-12-12: an Undertow bot pulling seats off her edges is an accepted
exception to "bot aggression unchanged" (Q21).
