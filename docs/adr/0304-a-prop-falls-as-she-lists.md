# 0304 — A prop falls as she lists

Status: accepted (2026-12-21)

Summary: Her slope lays a light, slender prop downhill once its tangent passes the prop's width over its height (a chair at 29 degrees), each a little after the last, asked of every prop each tick so a continued match goes on the same; a fallen prop rests only where it is into nothing at all

## Context

ADR 0302 lets a strike send a light, slender prop over. As she lists, the same chair
slides at 20 degrees and then stands on a 45 degree deck to the end: only a blow lays it.

## Decision

Her slope lays it too, downhill, where a strike can (`fall_over_speed` over 0).

- **When.** Along her x or her z, her slope's tangent that way passes the prop's width
  over its height: a dining chair (0.5 m of 0.9) at 29 degrees, luggage at 28.5, folded
  chairs at 16, a mop and bucket at 13. Each prop holds 2.5% longer than the one before
  it, by its index over eight, so a roomful goes over one after another, not on one tick.
- **Where it is asked.** In the pass that reads every prop aboard a piece each tick,
  not among the props stepped: one at rest goes over on the same tick as one that
  slides, so a match continued from a snapshot goes on the same. It is laid at once and
  taken from rest, so what rests beside it is asked up by the box it lies in.
- **A fallen prop rests only where it is into nothing at all.** A box rests flush
  against what holds it, up to a tenth of a millimetre in. A fallen one comes flush by
  being put out of its neighbour, a rounding short, and stepping it then moves it by
  that rounding: resting there, a match continued from a snapshot went on a last digit
  apart. That held for ADR 0302's struck props too, and is put right here. Stepped
  whenever it touched (as a round prop is), a match cost 11% more to run; resting at
  nought in, it costs what it did.
- **Heard.** At most three thuds a tick: a saloon going over is not 400 sounds at once.

## Consequences

- Bots over 1,920 matches against the same main: distinct bots stuck 94 to 92, shoves
  landed -0.5%, bonuses taken -0.3%, seats out the same, thrown -0.7%. Forty matches
  take as long to run as before (35.8 s against 35.9 s, each twice).
- The bots' own goldens and the soak's digests move: her wares fall as she lists.
- Seen in the looks: in `steamer-late` the folded chairs that stood by her deckhouse
  now lie on her deck.
- Owed: a saloon of chairs going over seen in the game; a thing pulled over by water.
