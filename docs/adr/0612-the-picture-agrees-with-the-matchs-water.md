# 0612 — What the eye sees agrees with the match's water

Status: accepted (2026-12-30)

Summary: Seven faults a free camera found where the picture belied the match's water: the water over an eye is told straight up in the world however she lies (`ShipPose::water_over`), and a room's drawn depth starts at its own ceiling, not the flooded deck's over it; the eye is in her by her plating (`eye_in_hull`), not by the dry boxes that reach past her bow; a pane under the sea is dim green water with no salt on it; the sea's sheets of spray stand outside her as she lies (`SeaLine`) and none of its grains is drawn in her rooms (`Indoors::holds_grain`); wreckage out of a boil rises through the sea's face (`Flotsam::rise`), and what floats slides out of her (`Bulk`, `keep_out`)

Changes: revises 0024 (a piece knows her hull), 0034 (a pane under the sea), 0100 (what is her hull to a free eye), 0161 (which water is over the eye)

## Context

A pass with a free camera, which asked at each picture what the match held at that place, found
seven places where the two disagree: dry rooms drawn full of water, windows under the sea showing a
pale sky, spray and crates in closed rooms, the sea gone beside the ferry's bow, wreckage in the air.
Each is seen by a player in some match, not only by a free camera: an eye 40 cm under a flooded deck,
a cabin whose ports are under the sea, a ship that rolls over.

## Decision

- **The water over a point** is `ShipPose::water_over`: world metres, straight up, none in no
  room. It is the greater of the room's own level and `water_height`'s walk up through full rooms;
  that walk goes along her own upright, which lies on its side near 90° and points down past it, so
  there the room's level alone tells it. The rules of the match still ask `water_height`.
- **Drawn soundings** (`FloodSoundings`) tell a room's water only from under its own floor above:
  10 cm for a deck, 40 cm in a hatch, where the water does hang through.
- **In her** is within her plating or a house (`Bulk`, one answer for the eye and the wreckage). The dry boxes stay:
  they hold the sea's drawing off, and must be boxes.
- **A pane under the sea** has no salt (it is washed off), and its water is lit by the day's
  brightness, not the sky's blue.
- **A sheet of spray** starts where the sea lies under or over the deck's edge, runs level along
  that side, and stands 30 cm outside all of her that is near the sea there. Where none of her is
  near the sea it is not thrown.
- **The sea's grains** fly on without her: one that is in a room of hers is left out as the frame is
  filled. Its answer is kept by half-metre cubes within each cell, since grains by the thousand are
  each somewhere new every frame: by the 12.5 cm cubes the worst frame took 7 ms, by these 0.7 ms, and
  0.04 to 0.1 ms in the middle.
- **Wreckage out of a boil** starts under the sea's face where the boil is seen. It was thrown from
  the boil's place in her space, which stands high in the air as her stern rises.
- **Wreckage afloat** slides out of her the shortest level way, at 4 m/s at most, so that a deck
  coming up under a crate sheds it and does not throw it.

## Left

- A pane smashed by the sea (ADR 0311) is a black hole with shards in its frame beside panes of
  green water.
- Water poured on by a camera that was elsewhere a second ago (rain about the old eye) is seen from
  the new one until it lands.
