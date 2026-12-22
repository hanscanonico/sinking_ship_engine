# 0211 — A bun is wound in hair with no gap

Status: accepted (2026-12-18)

Summary: A bun is wound in hair with no gap: the women's bun was a ball wrapped in the hair's whole sheet, 44 % of it cut away, a hollow shell in slats; the export lays it in a patch that is hair all over, its strands wound round, and `check_gltf.py` holds it

## Context

The women's hair worn up (`HairUp`, on the woman, the slender and the fuller figure) is
MakeHuman's: a cap of hair, loose strands, a ribbon, and the bun, a ball at the back of the
head. The ball's texture coordinates are a plain grid over the whole of the hair's sheet, which
is the cap unfolded with empty sheet between its parts. Under the material's alpha cutoff 44 % of
the ball's triangles were cut away: from the side and from behind a bun was a hollow shell in
five slats, its dark inside showing. Every woman aboard wears it, a hat or none.

The art is the Unity repo's, which is read and never written from here.

## Decision

`tools/export_gltf.py` winds the bun as it exports a figure (`wind_bun`). In a mesh of the
`HairUp` material, a part that hangs together and spans over 0.85 of the sheet both ways is the
ball. Its coordinates are laid in a patch of the sheet that is hair all over
(`gltf_art.BUN_HAIR`, the largest such rectangle, in the cap's left wing):

- round the ball goes along the patch's strands, there and back, so the strands wind round the
  bun and meet where the grid's seam was;
- from the head outward goes across them.

An export that finds a mesh of worn-up hair and no ball to wind fails.
`tools/check_gltf.py` holds it: no part of a `HairUp` mesh spans its whole sheet.

## Consequences

- The three figures are exported again. Only their four hair meshes differ (eight vertices
  more each, where the fold parts a coordinate), and one to three of a body's tangents by 0.0001,
  which Blender's export does not hold from one run to the next.
- Triangles of worn-up hair cut away, woman: 288 to 148 of 2,332. Those left are the cap's
  and the strands' own edges.
- The ribbon under the bun stays as it was: dark, in the hair's sheet.
- The bun's strands are one patch mirrored, not hair modelled as a coil.
