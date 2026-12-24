# 0442 — No light leaks along a deckhead

Status: accepted (2026-12-24)

Summary: Three leaks of daylight under a deck stopped: a cut face's blocks are drawn through each other's corners (`MeshBuilder::merged`) and a strip lies hidden behind each joint of two slabs (`ship_drawing::joined`), so no point of sky shows where one's corner stands along another's edge; the sun's shadow is held off a face for its slope by 2 cm at most (`SUN_MOST_LEAN`), and its casters by some 5 to 10 (`SUN_CASTER_MOST`), less than a deck is thick; a seam between two rooms lights only a face it stands before (`room_seam`), not the deckhead round a stairwell

Changes: revises 0037 (its shadows' bias grew with the cascade's texels alone) and 0153 (a face near a seam took both rooms' light whichever way it looked)

## Context

White points showed along the Titanic's deckheads by day (left open by ADR 0428), with a ragged bright line along the
heads of walls and the sides of beams some ten metres off, and a cold patch with a curved edge on the ceiling round
each open stairwell. Each read as a hole in her.

- **The points** were her own mesh's: a face cut at its seams is merged into blocks, and one block's corner lies in the
  middle of another's edge. Rounded to the picture's grid the two part by less than a pixel, now and then by one.
- **The line** was the sun's bias. It was set in shadow texels, 1 cm by the eye and 30 in the last cascade, times the
  slope: past the first cascade it was more than the 10 cm of a deck, and what stood right under one was lit through it.
- **The patch** was the seam's blend, measured by nearness alone: the deckhead round a well sees nothing up it.

## Decision

- **Blocks share their corners.** Each merged block is drawn through every other's corner along its edges, one more
  triangle for each. Two slabs are faces apart: behind the line they share a strip lies 0.2 mm inside each face, 2 cm
  to either side, and never past a free edge. (Lapping both by 1 mm was tried first: at a well's edge, and where the
  paint changed at a cut, the lap itself showed as a row of bright points.)
- **The sun's bias is bounded in metres.** What a slope adds stops at 2 cm, and the casters' own bias is clamped at a
  share of the cascade's depth. A test reads the shader's numbers and lets an afternoon's sun light nothing under a
  10 cm deck, in all but the last cascade, whose texels are 23 cm: even a third of a pixel of it is drawn, in dots.
- **A seam lights what it stands before.** Beside it, its share falls off as the face turns from the opening or sees it
  only edge on. Before it, and over it, the blend is as it was.

## Consequences

- Looked at on her decks, hull, funnels, halls and stairs by afternoon and dusk: no point, line or patch left, and no
  acne on a face the sun grazes. On the ferry a few specks stay, where her deck's edge stands off her side.
- The Titanic's body has 2% more triangles outside and 6% more inside (863,000 in all).
- Every ship's looks may move by a hair where a shadow meets a wall.
- The clamp needs a device that clamps a depth bias: DX12 and desktop Vulkan do.
