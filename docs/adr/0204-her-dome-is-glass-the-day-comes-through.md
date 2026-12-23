# 0204 — Her dome is glass the day comes through

Status: accepted (2026-12-18); revised by 0404 (milk glass, a light box of its own)

Summary: Her dome is glass the day comes through: the grand staircase's dome is recoated as a daylit pane, showing the sky over her, and lets the day into the stairwell as a pane of her daylit panes

## Context

The dome over the Titanic's grand staircase on her boat deck was drawn in the kit's plain glass:
from under it a flat grey-green disc in its iron frame, as dark by day as by night, in the one
room of hers a visitor looks up in. A porthole's glass already shows the open air beyond it
(`Finish::Daylight`, ADR 0034) and lets the day into its room (ADR 0045).

## Decision

Her dome's glass is recoated as a daylit pane (`Finish::Glass` to `Finish::Daylight`), so it
shows the sky over her, and a pane the size of its glass, facing down just under her deckhead,
is added to her daylit panes: the day falls into the stairwell through it, shut out by night
and by the sea as any pane's is.

## Consequences

- Her drawn snapshot holds one more pane (1,037) and her public fittings' digest moves.
- The glass is clear, not the frosted glass the ship's own was: the sky and its clouds show
  through it.
