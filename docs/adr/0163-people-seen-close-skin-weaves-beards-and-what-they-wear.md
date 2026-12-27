# 0163 — People seen close: skin, weaves, beards and what they wear

Status: accepted (2026-12-17); revises 0039; revised by 0473, 0565, 0566

Summary: People seen close: skin's relief, flush and stubble, irises, weaves and patterns in the shader (`figure_detail.wgsl`), told by the seat (`figure_look`); beards, moustaches and hair under caps as fur shells, belts, chains, neckerchiefs, spectacles and skirt folds made at load (`trimmings`); a part with no texture takes its tint as its colour; the `portraits` example

Changes: revises 0039 (hair's highlights, what a material holds)

## Context

ADR 0039 gave skin, hair and cloth each a lighting of their own, but not a surface. Up close
every garment was one flat colour, every face one skin tone with brown eyes, and dark hair
blew out to white under the sun. Collars, ties, hatbands and buttons were near black: their
tint was multiplied over the file's grey, which stood in for it. Skirts were plain cones, the
shirt front showed the sky under its hem, bare scalp showed under caps, and skin came through
shirts at the shoulder. The owner asked for better graphics and more detail on the characters.

The seven figures are MakeHuman files we do not want to make again, and a generated model
costs the owner credits. They share one skin map, so a place on the face is the same place in
uv on all of them.

## Decision

1. **Detail in the shader** (`figure_detail.wgsl`), by the material's kind and no new texture:
   skin's relief from its own base colour, flush on nose, cheeks and ears, stubble; an iris
   colour; threads and twill; patterns (pinstripe, stripe, herringbone, check, spots). Bars
   are integrated over the pixel and the weave fades out, so neither shimmers far off.
2. **What each seat looks like** stays in `figure_look`, from the seat alone: complexion,
   flush, iris, beard, pattern and scale a garment, neckerchief, chemisette, spectacles.
3. **Patterns hang down a limb** (`figure_shading::grain`): each piece's map lies its own way,
   so at load each is marked in uv1 with the way it hangs, sleeves and halves apart.
4. **Geometry made at load** (`trimmings`), laid on the clothes as the braces are (ADR 0032)
   and weighted like what it lies on: beards, belts and buckles, watch chains, neckerchiefs,
   chemisettes and brooches, spectacles, folds in skirts. Skin every outfit covers is drawn in
   12 mm, and the shirt goes on up under its front.
5. **Beards, moustaches and the hair under a cap are fur**: shells of the face's own skin, so
   they take its nine shapes. uv1 holds how far out a shell stands and how thick it grows;
   hairs part it by a hash, and past a pixel a hair by blue noise.
6. **A part with no texture takes its tint as its colour.** Hair's highlights are lower and
   follow each strand's own brightness.
7. **`portraits`**, an example, draws all 16 seats close, whole, from behind, wet and by their
   hands, to judge a change to them by.

## Consequences

- A near man with a full beard costs some 20 000 triangles more, a skirt 16 000; far ones have
  four shells. Eight in a match on the steamer ran at 170 to 200 frames a second.
- The material block is 16 bytes longer. Skinned meshes now use uv1, which was free on them.
- A new figure needs the same skin map, or its own landmarks in `figure_shading`.
- The wide stripes of a shirt meet in a seam down its middle, where its two halves are cut.
