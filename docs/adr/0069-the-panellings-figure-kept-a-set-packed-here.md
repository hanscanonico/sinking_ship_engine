# 0069 — The panelling's figure kept: a set packed here from its scan

Status: accepted (2026-12-10)

Summary: The panelling's figure kept: a set packed here from its scan (`tools/pack_textures.py`); no set fetched larger

Changes: revises 0001 item 7 (a set packed here, not the port's packing)

## Context

Her rooms' paints are scanned sets tiled in metres under a tint (`game/client/src/paints.rs`),
the Unity port's own packing of Poly Haven's maps (`tools/fetch_textures.py` there) converted
here byte for byte (`tools/convert_textures.py`, ADR 0001 item 7). Asked to improve her
surfaces, the sets were measured first, and resolution is not where they fall short: laid at
their tile sizes they are 680 to 4100 texels a metre, the 1024 sets the finest of them (they
tile under a metre). A 2048 fetch of those would change no pixel a player sees.

One set does fall short, by how it was packed. `panelling` (Poly Haven's `wooden_panels`, the
smoking room's mahogany, the wheelhouse's and the saloons' oak) was packed "plain": its base
colour made its luminance at a fifth of the scan's swing, so the tint alone gives the wood its
colour. A fifth leaves levels 184 to 255 of 255: the grain and the shade under the mouldings
are all but gone, and a wall of it reads as a flat orange wash with lines pressed in (the
looks' `titanic-smoking`). The Unity repo is a reference, read and never edited from here.

## Decision

1. **A set may be packed here from its scan** (`tools/pack_textures.py`, its `SETS` table),
   the same way the port packs one (the scan's `diff`, `nor_gl` and `arm` maps, nothing
   painted or generated; the ORM stepped as the port's mask was) but for what its row says.
   `tools/convert_textures.py` leaves such a set alone and no longer lists it;
   `tools/export_assets.py` runs the packing with the other sets. The scans are fetched once
   into `target/texture-fetch`, with a generic User-Agent and nothing of this project.
2. **`panelling` is packed here, its figure kept**: plain still (the tint gives the colour),
   about a level of 0.86 with 0.55 of the scan's swing, its lights rolled off softly to
   white. Levels 100 to 255, the mean 217 for 230: the grain and the mouldings' shade show
   under both tints. Its normal map and ORM come out byte for byte as they were.
3. **The tints stay** (`ShipPaint::Panelling`, `OakPanelling`): the smoking room's wall is 4%
   darker on the screen, within what the grain itself now swings.
4. **No set is fetched larger.** The 1024 sets stay 1024.

## Alternatives not taken

- **The 1024 sets at 2048** (`painted_iron`, `chequer_plate`, `canvas`, `carpet`, `damask`,
  `tweed`). Already 1000 to 4100 texels a metre as laid: four times the memory for texels
  under a pixel at any distance the eye comes to.
- **The scan's own colour** for the panelling, untinted. One scan could not be both mahogany
  and oak, and the paints' tints are the Unity paints' (ADR 0001).
- **Changing the port's table** and converting again. The port is read-only from here, and
  its HDRP look was tuned to the pale packing.
- **A different scan.** `wooden_panels` has the right mouldings at the right size (2.1 m to
  a tile); only its packing lost them.

## Consequences

- `assets/textures/panelling/base_color.jpg` is this repo's packing; `assets/SOURCES.md`
  says so. Packing it again needs the network once, then `target/texture-fetch`.
- The looks' `titanic-smoking` moved (accepted with this), and by 22 pixels `steamer-deck`,
  where a doorway shows panelling beyond.
- A set to repack later is a row in `SETS`, and a line here or in an ADR of its own.
