# 0577 — Water on an open deck is the sea's

Status: accepted (2026-12-27)

Summary: water in a cell open to the sky (`CellKind::OpenWell`: the trawler's working deck, the tug's towing deck) is drawn apart from her rooms' (`OPEN_FLOOD`, `OPEN_PAINT`), lit by the sky and the deck's lamps, not as her inside is, and takes the sea's scatter (`shipped`, `SHIPPED_PALE` 0.6 of it), also where it is beaten full of air; it was near black at night and grey mud beside a teal sea by day

Changes: extends 0159 (her decks' water by cell), 0424 and 0426 (their hues are her rooms')

## Context

At night on the trawler, flat black shapes swept over the working deck as she flooded, and hid whoever lay in them. All of her
water was drawn in `LAYER_INSIDE`, where the sky is dimmed to almost nothing. A seat standing in such a well had been given the sky
before; the water had not. Lit by the sky, its body was black still: a room's hue (`AIR_HUE`) scatters a sixth of what the sea does.

## Decision

- A cell's kind says whether its water is under the sky (`inner_water::open`). Near the eye it is a mesh of its own, far off a paint of
  its own with a lip of its own, and what runs down its stairs goes with the falls outdoors.
- Its scatter is read from `OceanSettings`, so the two change together: 0.6 is what `ocean.wgsl` keeps of the sea's where it is churned.

## Consequences

- Only the trawler and the tug have such a cell; the other ships' water is as it was.
- A room's lamps no longer reach the water of a well through its walls, as they do not reach its planks.
