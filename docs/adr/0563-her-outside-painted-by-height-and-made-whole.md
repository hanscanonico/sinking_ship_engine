# 0563 — Her outside painted by height, and her ends made whole

Status: accepted (2026-12-27), amended 2026-12-27

Summary: her bands, names, draft marks and rust are laid by each fragment's own height over her boot line, not by the girth of her plating, so a stripe runs level round her stern; her raked stem goes on up at her keel's rake to her sheer; a deck is plated out to her very end inside a bulwark; her rudder hangs under her stern with a screw small enough to turn before it, her screw dull bronze; her bow name clears her sheer and her anchor, in a colour that stands out; the wreckage afloat is the kit's own wood; a lantern lights what stands by it only a little, and softly

Changes: revises 0038 (what her paint's `v` places), 0041 (her rudder's length and place, her stem's foot), 0042 (what a lantern lights), 0066 (a material extension is told its fragment's height)

## Context

A play through of the fleet found, from outside: the steamer's stripe diving to her waterline at the quarter and an arch
across her stern, the ferry's boot band a black box in the middle of hers, a name cut in two at a fold, a box of plating
past her stem, jagged triangles in the tug's bulwark, a rudder like a barn door off behind the tug and the trawler, a
gold screw, wreckage of blank white boxes, and at night a pink ensign over a white half circle.

## Decision

- **Height is height.** What is painted at a height is tested against `VsOut.high`, the vertex's own y: her shell's
  meshes and her pieces' are kept in her own space, so it is her height whatever her heel. Her girth stays for the
  plates, seams, ports and wear, which follow the steel. The rule that shifted `v` over a counter is gone.
- **One boot line across a flat floor.** Two stations whose floors lie either side of the boot line by a hand's breadth
  were lofted paint to paint, so a floor's edge met a side's: that was the tug's black triangles. Such a floor now keeps
  its share of the bottom's paint (`level`).
- **Her ends.** `cut` keeps a corner at the very height it cuts at. A hull with neither a clipper bow nor a frame of her
  builders' carries her keel's rake on to her stem, its foot a V. A deck stopping up to 1 m short of her end inside a
  bulwark is plated on to it (`run_out`), and no lid is laid over the slot.
- **Her rudder** may stand a tenth of its length past her stern, no more: the screw shrinks till at least half a rudder
  fits under her. The propeller's finish is `Bronze`, not the polished `Brass` of her fittings.
- **Her name** hangs from her drawn sheer (not a house's roof), abaft her anchor where the two would meet, and a test
  holds it to 4.5 to 1 against the paint behind it: the ferry's is navy. After draft marks stand where her side is upright.
- **Wreckage** is drawn from the kit (`broken_board`, `stores_crate`, `steamer_chair`), fitted to the boxes it had.
- **A lantern** is seen, and lights little: a lens throws its light out level. `SPILL` (0.02) of it falls on what stands
  by, its cone soft over most of its arc.

## Consequences

Only what is drawn changes: nothing here is read by the match. The drawn snapshots (`game/drawing/tests/drawn`) of six
ships were rewritten for the names, port rows and hawse pipes that moved. A raked stem's down-turned plates still take a
faint warm light on the ferry, as before.

## Amended 2026-12-27: a small ship's ensign

In the afternoon's sun, the default, a tug's ensign laid its shadow over the last letter of VIGILANT, which read VIGILAN from
any distance though the letter was whole. A tug's and a trawler's ensign is now 0.5 m on the hoist (`SMALL_ENSIGN`; 0.81 before):
its shadow ends over the name. The other ships' sterns stand high enough for theirs.
