# 0099 — Her glow as the deck she carries

Status: accepted (2026-12-11)

Summary: Her glow as the deck she carries: a ship's long glow at night is the Titanic's a metre times her deck a metre over the Titanic's (`dusk::GLOW_FLOOR`), so a tug or a steamer seen from outside, and in the night's menu, is a lit ship on a starlit sea and not lost in her own haze

Changes: revises 0042 (the glow was the Titanic's a metre for every ship)

## Context

ADR 0042 gave a lit ship a long glow at night: one line of light down her length that lights
the fog round her, the sea under her and the clouds over, `dusk::GLOW_LUMENS` (600 lm) a
metre. The figure is the Titanic's: ten thousand lamps over her 269 m, a tenth of their light
out through her glass. Every ship took it by the metre, so a tug glowed, metre for metre, as
a liner of ten decks does.

It shows wherever the eye is off her: the free eye of a seat that is out, and the menu when
the time of day is night. There the meter rests on the
night's floor (EV −5), and the tug and the steamer sat in a beige murk that hid their hulls
and drowned the stars; the Titanic's far shot, the one the glow was tuned on, read well.
Tried and left: the fog's lamp gain (no visible part in it), a higher floor for the meter
(it dims everything alike: the hull stays lost).

## Decision

1. **A ship glows as the deck she carries.** `GlowLine` measures the deck a metre of her
   length carries (her platforms' area over her length); her glow is `GLOW_LUMENS` times
   that over the Titanic's (`dusk::GLOW_FLOOR`, 189 m² a metre), never more than 1. Her
   floor stands in for her glass and lamps: the steamer glows 13% of the Titanic's light a
   metre, the ferry 20%, the tug and the trawler 8%, the small Titanic 73%.
2. **One figure for all its uses**: the fog's halo, the streak down the sea and the light on
   the clouds dim together, as they are one light.
3. **The Titanic is as she was**: `GLOW_FLOOR` is a hair under her own floor, so her share
   is exactly 1.

## Consequences

- From outside at night a small ship is a lit ship on a starlit sea with a faint halo and
  warm water under her; her hull reads against the sky. The night menu shows her so.
- On her decks the night reads well, checked on the steamer: the stars over, faces lit by
  her deck lamps.
- The fixed shots are the same (the night's is the Titanic's).
- A ship of many decks and few lamps would glow too much by this: none of the fleet is.
