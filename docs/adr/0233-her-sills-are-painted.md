# 0233 — Her sills are painted

Status: accepted (2026-12-18)

Summary: Her sills are painted: the low sill of ADR 0227, in the kit's bare iron, read to a blind reviewer as the dark face of a slab of water; its iron is recoated white as her bulkheads' ironwork is

Changes: revises 0227 (a sill's finish)

## Context

ADR 0227 draws a bulkhead's low top as the kit's `steel_sill`, in its bare iron: nearly black.
Across a corridor of white walls and mahogany, with water standing to its brim behind it, a
reviewer who did not know the game read it as part of the water: "a hard black band across the
corridor, like the face of a slab", the water held behind it "a detached rectangular sheet".

## Decision

A sill's iron is painted white, as her bulkheads' ironwork is (`Finish::Iron` recoated to
`Finish::White`). Its shape and where it stands are ADR 0227's.

## Consequences

- A sill reads as a step of her own that holds water, and the water behind it as held.
- Seen in two stills of the same sill before and after; no looks shot holds a sill.
- `drawn/titanic.txt` is rewritten for the family's new coat.
