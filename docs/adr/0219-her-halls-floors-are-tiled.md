# 0219 — Her halls' floors are tiled

Status: accepted (2026-12-18)

## Context

The Titanic's landings and entrances were floored as her cabins are: dark planks
(`ShipPaint::CabinFloor`), 150 to 190 m² of them a deck with nothing standing in the middle.
Her grand staircase and entrances were laid in tiles, cream and black, and the kit holds such a
floor already: the chequered tile of her baths and pantries (`ShipPaint::FloorTile`, 0.2 m
squares).

## Decision

A landing's or an entrance's floor is `ShipPaint::FloorTile`. Nothing else of its lining moves.

## Consequences

- Her drawn snapshot's `rooms linings` is rewritten.
- The tile is the baths': grey with wear, not the halls' own cream and black.
- A step there sounds as the lining's floor says it does.
