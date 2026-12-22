# 0142 — Undertow swims faster

Status: accepted (2026-12-13)

Summary: Undertow swims faster: a bonus kind's `swim_pace_mult` (Undertow 1.35) is a swimmer's pace, each copy adding its share over 1, times Sprint's (`SeatRules::swim_pace`), top speed and acceleration alike; the bots' swims read it; the reference's bonuses keep 1, `bonuses/undertow.json` listed as reworked

Changes: revises 0109 (Undertow speeds the swim), 0117 (a bonus kind reworked)

## Context

Undertow let a swimmer shove, 1.5 m higher than a shove reaches, and so pull a seat standing
over it into the sea (ADR 0109); it did nothing for the swim itself, which only Sprint sped up.
The owner: "Undertow should also allow swimming faster".

## Decision

1. **A swim pace.** A bonus kind gains `swim_pace_mult` (1 or more, required in every bonus
   file): a swimmer's pace, each copy adding its share over 1, as Sprint's `pace_mult` does.
2. **Undertow swims ×1.35.** Its `swim_pace_mult` is 1.35, Sprint's figure; its reach is
   unchanged. Walking, wading, crawling and climbing are as before.
3. **On top of Sprint.** `SeatRules::swim_pace` is the seat's pace times the swim pace: one
   Undertow and one Sprint swim at ×1.35², two Undertows at ×1.7. It moves a swimmer's top
   speed and its acceleration alike, so it reaches its pace as soon (as Sprint does).
4. **The bots know it.** Their reach in the sea (`BotSwim::find`) and their swim to a bonus
   afloat read `swim_pace` where they read `pace`.
5. **The reference keeps its Undertow.** `game/sim/tests/fixtures/reference/bonuses/*.json`
   hold `swim_pace_mult: 1.0`; `bonuses/undertow.json` is listed as reworked in
   `reference_data.rs`.

## Consequences

- Undertow is now the swimmer's power whole: faster to a deck's edge, then pulling its seat in.
  The bots' worth of it is left as it was.
- The data hash moves (a field more in every bonus kind): no replay recorded before plays;
  `data_numbers.txt`, the survival hashes, `ours/golden_1701_8.txt`, `ours/survival_1_8.txt`
  and the quick soak's digests retaken.
- Tested in `game/sim/tests/powers.rs` (`undertow::an_undertow_holder_swims_faster_on_top_of_a_sprint`,
  `undertow::an_undertow_holder_walks_at_the_plain_pace`).
