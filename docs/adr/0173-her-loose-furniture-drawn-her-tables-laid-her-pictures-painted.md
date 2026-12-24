# 0173 — Her loose furniture drawn, her tables laid, her pictures painted

Status: accepted (2026-12-17); revised by 0407 (her silver), 0428 (the restaurant's tables)

Summary: Her loose furniture drawn, her tables laid, her pictures painted: the saloons' 590 loose tables and chairs and the fleet's cargo crates drawn where the match has them, china, silver and flowers on every table, eight seascapes painted from the game's own ships in gilt frames, a woven Axminster carpet

Changes: brings back what 0156 took out (loose props)

## Context

The match has 118 dining tables and 472 chairs loose in the Titanic's saloons and restaurant, and
crates of cargo on six other ships. They are solid, they slide, float and are shoved, and nothing
drew them: the port's drawing was never called and went with ADR 0156, which says it comes back in
the change that draws it. The saloons stood as bare floors, where a body stopped against nothing.
Beside that, every picture frame held two flat blocks of colour, and her carpets one plain red.

## Decision

1. **Every loose prop of a modelled kind is drawn** (`loose_view::MODELLED`: cargo, dining tables,
   dining chairs) where the two snapshots have it, in its box's size, turned `DRIFT_TURN` a metre
   slid, as Unity's `PropModels`. Afloat it leans, growing with how far it has drifted, so it never
   snaps. A prop at rest shares its snapshot entry from tick to tick: its place and whether it is
   indoors are kept until the entry changes (`Rested`). Their meshes are one a part, instanced.
2. **A dining table is laid** (`table_laid`, `tools/models/saloon.py`): four covers of china and
   silver, goblets, folded napkins, a vase of carnations. It is drawn as a part of the table, so it
   goes where the table goes, and stays on it: the match knows nothing of it.
3. **Her pictures are seascapes painted from the game** (`tools/paint_pictures.py`): the game sits
   its own ships at an hour, and the tool paints each still over in strokes, broad to fine, along
   its forms. Eight, in one atlas (`Finish::Painting`), framed in gilt in the box of `picture`.
   Wherever a family hangs a `picture`, `pictures::hung` picks one by its place, so a match hangs
   the same one there each time. They hang larger in the smoking rooms, and in the reception rooms.
4. **Her carpet is an Axminster of our own drawing** (`tools/weave_carpet.py`): an ogee trellis and
   palmettes, tuft by tuft, 1.6 m to a repeat, under the pile of the `carpet` scan.

## Consequences

- Nothing the match plays changes: the goldens and the soak's digests are held.
- Looking down the whole dining saloon costs about 0.7 ms a frame more (RTX 5070 laptop).
- They are not drawn until her plan is built, a moment into a match: without it nothing says they
  are indoors, and they took the sun.
- Table silver is a finish of its own (`Finish::Silver`), not all metal: the rooms' probes are dim,
  and bare metal stood black in them.
- The looks gain `titanic-dining`.
- A prop of a kind with no model is not drawn; the kit's missing part is logged.
- The paintings show the ships as they looked when they sat. `--exe` sits them again.
- Each tool's pictures are made by hand, not by a build; no generator and no third party's work.
