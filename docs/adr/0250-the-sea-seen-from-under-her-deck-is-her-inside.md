# 0250 — The sea seen from under her deck is her inside

Status: accepted (2026-12-19)

Summary: The sea seen from under her deck is her inside: a point of the sea in one of her dry boxes, seen from below by an eye in one, is not drawn whatever the sea mask says (the barque's companionway showed the sea's underside across its hatch)

Changes: revises 0017 (the sea held off only where the mask says her inside)

## Context

ADR 0017 holds the sea off only where two things are true: the pixel's nearest surface is her
inside (`LAYER_NO_SEA`, the sea mask), and the sea's point lies in one of her dry boxes. The
owner filed a report from the barque (seed 779697166, 03:41.8). Standing 2 m under the sea at
the foot of a companionway, they looked up the stair and saw a ragged white sheet across the
hatch: the sea's surface, seen from below, inside her. Behind the hatch the nearest surface is
the sky, not her inside, so the mask was 0 there and the sea was drawn. The sim had her dry
there, and so did her drawn flood field.

## Decision

1. **The sea is not drawn at a point inside one of her dry boxes that is seen from below by an
   eye inside one of her dry boxes** (`under_her_deck` in `ocean.wgsl`). This holds whatever the
   mask says. Her water inside is drawn by the flood field (ADR 0159), not by the open sea.
2. Only there can the eye be under the sea: outside her boxes the eye is lifted back over the
   waves (`over_sea`, ADR 0100). So the rule never cuts the sea for a swimmer or for the free eye
   at sea. An eye on her deck stands over the water, so the sea over an awash deck stays drawn.
3. With no boxes, nothing is cut by this rule. `in_dry_box` still lets the mask cut anywhere,
   as before.

## Consequences

- From inside her below the waterline, an open hatch, skylight or companionway shows what is
  above it, not the underside of the sea.
- A point of the sea just outside her hull, within a box's overshoot at her bow or stern and
  seen from below from inside her, is cut too. Only an eye inside her sees it, through a port.
- The looks shots have no eye under the sea and are unchanged.
