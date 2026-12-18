# 0217 — Her halls' oak panels stand

Status: accepted (2026-12-18)

## Context

The panelling (ADR 0069) is a scan of framed panels packed as it was shot: each panel 1.05 m
wide and 0.42 m high, five rows to the 2.1 m tile. On a dado 0.9 m high that is two rows of
panels and reads as a dado. On the walls of her landings and entrances, lined with it from the
deck to the deckhead, it is seven rows of wide flat boards: a garage door, not a panelled hall.

## Decision

A second set, `panelling_tall`, is packed by `tools/pack_textures.py` from the same scan with
its `turn` option: a quarter turn, the normals turned with the picture. Its panels stand,
0.42 m wide and 1.05 m high.

The oak panelling (`ShipPaint::OakPanelling`: her landings and entrances, and the dado of her
lounge and her reading room) takes it. The panelling (`ShipPaint::Panelling`: a cabin's dado, the
smoking room, the wheelhouse, the restaurant) keeps the set as it was.

## Consequences

- One more texture set, 4.6 MB, from the scan already recorded in `assets/SOURCES.md`.
- The lounge's and the reading room's oak dado is cut from standing panels: stiles each 0.42 m
  and a rail where the tile's falls, as the rows' rails fell before.
- The smoking room's walls, full height in the panelling, still lie.
