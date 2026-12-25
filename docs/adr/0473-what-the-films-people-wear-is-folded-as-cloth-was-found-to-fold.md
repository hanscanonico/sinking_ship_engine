# 0473 — What the film's people wear is folded as cloth was found to fold

Status: accepted (2026-12-24); revised by 0480, 0481, 0557

Summary: Every garment on the film's people is folded by one picture, `textures/garment_folds/folds.png` (slopes and how open it lies), draped by Blender's cloth solver over a bending arm, leg and trunk (`tools/figures/film_folds.py`) and read on a map uv1 now holds (`LaidOut`, metres round and along each limb; `Folds`, `draped` in `coat.wgsl`); the way a pattern hangs goes from uv1 to the tangent's w; soaked cloth clings in small creases and shines (`CLOTH_WET`); a match's people are drawn as before

Changes: revises 0163 (what uv1 holds on cloth), 0369 (the greatcoat's folds drawn from noise)

## Context

Blind reviewers of the film gave its people's clothing the lowest mark of all, 4 of 10: only the greatcoat had folds,
and every jacket, sleeve and trouser leg read as rubber. A figure's garments are smooth shells, and their uv maps
are cut in pieces, so nothing could be painted across them.

Folds from noise were tried first, ridges along lines a tailor would expect. Broad ones read as swellings, sharp ones
as veins. Cloth folds where it is pushed: shut in the crook of an arm and fanned out from there, drawn from an armpit
to a button, broken over a boot.

## Decision

- `figure_shading.rs` lays every garment out once at load (`LaidOut`): a trunk by its turn from the front and its
  height, a sleeve and a trouser leg round their own middle line and along it, the right limb beside the left. uv1
  holds that, in metres over `WORN_WIDE` and `WORN_HIGH`, on any figure and any garment.
- `tools/figures/film_folds.py` drapes a tube of cloth as stiff as wool over each limb in Blender, bends the limb, and
  keeps how far the cloth stands off its own smooth form: five pieces, two minutes each, on a picture of 1024 by 512.
- A cloth brings that picture with it (`Weave.folds`), bound where a fitting's wear would be. The greatcoat takes it
  too, under its own seams and nap.
- The way a pattern hangs (stripes down a limb) was in uv1; it is now 1 to 1.4 in the tangent's w, whose sign alone
  was used on cloth.
- Wet cloth is folded smaller, and has a gloss (`CLOTH_WET`), as wet wool has.
- Only a look with a `costume` is given folds: a match shows nobody from as near.

## Consequences

- One lookup a pixel in place of some twenty of noise.
- A fold does not move: the crook's stay in the crook of a straight arm, as in cloth that has been worn a while. The
  outline of a sleeve is as smooth as before.
- A garment cut otherwise than on these limbs (a cape, a dress let fall from the shoulders) would need a piece of its
  own.
