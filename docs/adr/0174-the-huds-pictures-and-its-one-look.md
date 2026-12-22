# 0174 — The HUD's pictures, and its one look

Status: accepted (2026-12-17), revised by 0336 (the dial, the gauge and six icons)

Summary: The HUD's pictures, and its one look: brass clinometers and gauges rendered by a script, filled icons, words on fading ribbons with gold hairlines, the controls as keycaps along the bottom; `shoal_ui` draws images turned and mipped; plain shapes where a file is missing

## Context

The match's HUD was the Unity stylesheet's: flat grey boxes, outlines for icons, a ring with a
polygon in it for the clinometers, and the controls as one long line under the countdown, over the
crosshair. Beside the menus (Playfair, gold hairlines, ivory) it read as a placeholder, and over a
bright sky its plain words were hard to read.

## Decision

1. **Its pictures are made here, by a script** (`tools/hud_art.py`, into `assets/ui`). The brass,
   a clinometer and a gauge's frame, is modelled and rendered by Blender on the CPU
   (`tools/models/hud.py`, its seed fixed); the rest is drawn by Pillow: hulls and icons as white
   shapes the game tints, and soft plates of alpha alone. No generator, no third party's work.
2. **`shoal_ui` draws an image turned** (`Ui::image_turned`) **and shrunk without sparkle**
   (`UiRenderer::add_image_mipped`: copies halved in premultiplied light, read a little sharper than
   the hardware would choose, `SHARPER`). `soft.rs` does the same, so `hud_shots` shows what the game
   draws. A nine-slice's lines fall on whole physical pixels: two soft edges meeting on a part of
   one showed as a seam.
3. **One look.** Words lie on ribbons that fade out at their ends, between gold hairlines, or on a
   dark whose edges are let go; no box has corners. Places, banners, the countdown and the goal are
   in Playfair; numbers and what is read at a glance stay in Inter, its figures tabular. Colours
   keep their meanings: amber steep, red low or spent, ice blue freezing, boot red for warnings.
4. **The controls are keycaps along the bottom**, wrapped between the readouts and the right side,
   never over the crosshair. `Words::hints` gives them one by one, and `Words::controls` joins the
   same list, so no string changed.
5. **Marks too dark to read are lifted toward white** (`legible`), in their own hue: a bonus's colour
   was chosen for a thing lit in the world, not for a word on a plate.
6. **A shove's wedge is drawn under the HUD**, not over its words.
7. **A missing picture is no panic.** `UiArt` loads whole or not at all: with a file missing, the
   HUD draws its plain shapes, and the log says which file.

## Consequences

- The looks' shots that hold a HUD change, and their baseline goes with the merge.
- `assets/ui` ships with the rest of `assets` (ADR 0014); its files are in LFS.
- The Finder's rows keep their geometry: `finder_marks::row_box` still says what they cover.
- `hud_shots` takes a frame of the game as a backdrop, to judge the HUD over a sky and a dark room,
  and draws a HUD with everything up at once (`hud_busy`).
- A new kind of bonus needs its `icon_NAME.png`, else it shares the picture its data names.
