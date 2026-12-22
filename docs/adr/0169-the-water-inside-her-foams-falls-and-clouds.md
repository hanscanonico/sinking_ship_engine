# 0169 — The water inside her foams, falls and clouds as water does

Status: accepted (2026-12-17); revised by 0170, 0171, 0179, 0218

Summary: The water inside her foams, falls and clouds as water does: foam with a thickness over clouded water, falls streaked by how long they have fallen (`t - v / g`), the field whitened where they land, light lost on its way down

Changes: revises 0055 items 1, 2 and 4 (how whitewater and falls look), 0077 (the murk's blur) and 0159 item 3 (the field's foam)

## Context

The field of ADR 0159 runs well, but was drawn poorly up close. Its foam went from nothing to
white over a hair's width, like torn paper. A fall was a few flat white shards, and the froth
where it landed was combed into rings. A pale rail under water showed as several copies of
itself, and drowned things shone as brightly as dry ones.

## Decision

All in `clear.wgsl` but item 3.

1. **Foam has a thickness**: a thin film at its edges, white only where bubbles lie on bubbles,
   darker in its dips. Water under it is clouded with the air beaten into it (`field_milk`). The
   field, the flowing sheets and the froth share it.
2. **A fall is drawn by how long it has fallen.** Water at speed v fell for v / g, so a streak set
   in `t - v / g` rides down as it fell, with no phases to blend. It leaves its lip whole, tears
   into streaks as it gains speed, and goes to spray where it strikes a floor.
3. **The field is told where falls land** (`Flooding::landings`) and whitens there.
4. **Light is lost on its way down too** to what is drowned, and the murk blurs over a disc of
   twelve taps, not a cross of four.

## Consequences

- A steep fall's streaks are long and smooth: it has no single drops of its own, the sprites do.
- A fall wider than its room's clear floor is still cut by what stands in its way.
