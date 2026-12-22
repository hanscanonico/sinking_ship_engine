# 0017 — The sea held off only inside her hull

Status: accepted (2026-12-06); revised by 0066, 0250

Summary: The sea held off only inside her hull

Changes: revises 0004 item 3 (the sea held off only inside her hull)

## Context

The depth prepass writes a mask where the nearest surface is drawn on `LAYER_NO_SEA` (her
inside), and the ocean is not drawn there: a dry room under her waterline must not show the
sea's surface cutting through it. Unity did the same with water excluders on her hull.

Once a deckhouse goes under, a ray from outside crosses real sea before it reaches her inside
through a door or a window. The mask still held the sea off, and her drowned doorways showed
as black holes in the sea (captures `steamer_12000.png` against `steamer_dry_12000.png`).

## Decision

- The ocean takes up to 16 boxes, `DryHold { to_local, half }` (`Renderer::set_dry_holds`). It
  holds the sea off where the mask is set **and** the sea's surface there lies inside one of
  them. With no boxes given, the mask alone decides, as before (the menu, tests).
- The client (`game/client/src/dry.rs`) cuts her drawn shell (`HullShape`) along her into 12
  stretches. Each runs from her keel to her sheer, as wide as she is anywhere in it. Each frame
  it is placed by the piece of her standing under its middle (`SinkingView::matrix_along`), so
  the boxes part with her.

## Consequences

- Rooms above her sheer (deckhouses) are never held dry. When one goes under, the sea shows in
  it, which is right once it floods; the inner water (ADR 0016) is drawn there too.
- A box is as wide as her widest point in its stretch, so near her ends it reaches past her
  shell. The sea there is held off only where her inside is the nearest surface, which from
  outside needs an opening, so it is rarely seen.
- A box that straddles a break goes with the piece under its middle.
