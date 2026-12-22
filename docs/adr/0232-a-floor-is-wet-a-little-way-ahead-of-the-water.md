# 0232 — A floor is wet a little way ahead of the water

Status: accepted (2026-12-18)

Summary: A floor is wet a little way ahead of the water: a column was wet only where water stood or had stood, so her rising water's edge lay on boards dry to the last pixel, and the floor between a pool and the sill above it was dry; a dry column now takes its wettest neighbour's dampness less 0.3 (`LAPS_LESS`), three columns out, round walls and over what the water stands to

Changes: revises 0159 item 4 (what is wet)

## Context

A reviewer shown her water without knowing the game named "a ruler-straight water edge on dry
boards" at her low sill (ADR 0227), with "a detached rectangular sheet of water beyond it".
Both are as her water stands: trimmed by the bow, the pool forward of the sill ends on the
rising floor a metre short of it, and the water the sill holds stands against its other side.
A floor that is one plane gives a straight edge.

What was wrong is what lay round them. A column of floor was wet only where water stood on it
or had stood (ADR 0159 item 4), and her water rises: its edge moved onto boards that had never
been wet, bright and dry to the last pixel beside it, and the metre of floor between the pool
and the sill above it was as dry.

## Decision

Water laps ahead of its edge. A dry column takes the dampness of its wettest neighbour less
0.3 (`LAPS_LESS`), where that neighbour is wet higher than what parts the two: three columns,
0.75 m, each drier than the last, drawn by the wet map as it draws a floor drying in patches.
It goes round a wall and over a threshold or a sill the water stands to, and dries with the
floor it came from.

## Consequences

- The edge of her water lies on a floor that darkens and shines toward it; the boards between
  a pool and the sill above it are wet.
- `freighter-flooding` of the looks moved (13218 pixels along the water's edge) and is
  accepted; five others differ from the baseline as main already does, and are left.
- A blind review of 11 stills was not decided by it: its staged stills differed by their
  moment, and of those alike, two were better for it and two the same.
- A wall's foot is marked wet 10 cm up along that margin, as beside any wet floor.
