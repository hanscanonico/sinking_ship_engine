# 0555 — The collision is seen from aboard her, and the ice is rounded where it was cut in steps

Status: accepted (2026-12-25)

Summary: intro film's iceberg, seventh round: the blow is told by `grinds`, ice coming down on her well deck in the light of a cold lamp behind it, and `passes`, an officer at the bridge's rail as the ice goes by over him, in the place of a close picture of two hulls; the berg's field is eased before it is meshed (`eased` in `film_berg.py`), so that no ridge is a stair; a key's shadow on it is `wide`; `rings` are laid on the sea where something small touches it, and the sea's mirror goes on past the picture's sides as past its top

Changes: revises 0407 (the berg's shape), 0523 (how falling ice is lit), extends 0420 (the sea's mirror)

## Context

The two shots of ship and ice side by side were plate against rock with nothing between them to say how large either
was, and which way she was going was anybody's guess. The ridge against the sky had steps. I called those a shadow's
texels, then a lamp's, then the grade's; switched off one at a time, none of them took the steps away. They were 0.24 m
apart: the cells the ice is made of.

## Decision

- **From aboard**: a deck, a rail and a man are the measure of the ice, and she goes ahead past it in both shots.
- **Falling ice is black against a night** until a lamp of 10000 K stands behind it.
- **The field is blurred by a cell or two and then meshed.** A sharp edge that leans across the cells is a stair however
  fine they are; the cracks are in its picture.
- **A flower on the sea makes rings.** Under two millimetres they are lost in the sea's own ripples.

## Consequences

- Before naming what draws a mark, film it with each thing switched off, and work its step out in metres.
