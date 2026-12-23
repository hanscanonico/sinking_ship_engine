# 0068 — Her fittings' wear baked from their shapes

Status: accepted (2026-12-10); revised by 0404 (a model of fine carving is shaded at its corners)

Summary: Her fittings' wear baked from their shapes: one atlas of occlusion, edge wear and grime, a second UV set, a baked map a material may carry

Changes: revises 0001 item 7 (a map made here, not the port's)

## Context

Her fittings (the 23 models of `assets/models`, ADR 0001 item 7) carry no picture of their
own: each mesh `PART.FINISH` is drawn in its finish's material, a scanned set tiled in metres
under a tint, one material to a finish whatever the model (`game/client/src/kit.rs`). The
scan gives a surface its grain and nothing gives a model its shape: an engine bay is one even
dark iron from bedplate to cylinder head, a boat one even white, every edge as fresh as the
middle of its face. Screen-space occlusion (ADR 0036) darkens a crease a few pixels wide and
only where the screen shows both sides of it. The looks' shots of her engine room and her
boat deck read as untextured for it.

Resolution was not the fault: every set is 680 to 4100 texels a metre as laid (a 1024 set
tiles under a metre, a 2048 one over 1.4 to 3 m), a millimetre a texel or finer.

## Decision

1. **One atlas of baked wear for every model**, `assets/textures/fittings_wear/wear.png`:
   4096 pixels square, linear, three things a model's own shape does to each point of it.
   - **R, occlusion**: how open the point is to the air about it (1 open), over a metre.
   - **G, edge wear**: how near a sharp convex edge it lies (1 at the edge): where paint chips
     and bare metal polishes. None in a hollow, none on a face shut in under another.
   - **B, grime**: how deep in a hollow it lies (1 at the bottom of a crevice), a few
     centimetres out: where dirt gathers and no rag reaches.
2. **A second UV set on every model mesh** (`TEXCOORD_1`), the whole model unwrapped once
   with no face over another, addressing the atlas whole: no transform, glTF's own way of
   saying a baked map (its `occlusionTexture` on `texCoord` 1), the paint's metres left on
   `TEXCOORD_0`. A vertex with none reads (0, 0), and the atlas's top-left 512 pixels are kept
   neutral (255, 0, 0): everything the game builds in code under a finish's material, and
   every model not baked, draws as before.
3. **A cell to each model**, fixed in a table (`tools/gltf_art.py`, `WEAR_CELLS`): machinery
   2048 square, the eight large models 1024, the thirteen small 512; the icebergs none (ice is
   lit its own way, ADR 0049). A model is baked and exported alone and its tile set into the
   atlas, the rest of it kept, so one model changed is one cell changed. Within a cell a
   part's texels fall off with its area (to the power 0.7), so a lamp is not starved by a
   turbine: 30 to 740 texels a metre as it came out.
4. **Baked by Blender's Cycles on the CPU, in the exporter** (`tools/export_gltf.py --wear`,
   run by `tools/export_assets.py`): Smart UV Project at 66 degrees, islands 3 texels apart;
   each part stood alone and flat-faced, as it is drawn alone, and one emission bake a model
   of an ambient-occlusion node at a metre (R), the Bevel node's turn of the normal scaled to
   1 at a right angle's edge (G), and occlusion at 2.5 edge-widths (B); an edge's width is
   1.8 texels of its part, held between 6 mm and 5 cm. 64 samples. About four minutes for
   all of them, six at a time. What is seen through (glass, a broken pane's shards) shuts
   nothing in: a lamp's brass is in the open under its globe. No picture was painted and no model changed: the atlas is
   arithmetic on the meshes the Unity repo's `.blend` files hold (`assets/SOURCES.md`).
5. **The vertex carries it** (`shoal_mesh::Vertex::uv1`, two unorm 16-bit numbers at shader
   location 6: a sixteenth of a texel of a 4096 atlas, 4 bytes a vertex where two floats would
   be 8). The cache's layout hash (ADR 0064) rebakes every model for it.
6. **A material may carry a baked map** (`shoal_render::MaterialDesc::wear`, a `Wear`): the
   texture, how strongly it occludes, what its worn edges show (colour, metallic, roughness,
   how readily it wears) and what its hollows are stained by. The lit pass and the prepass's
   roughness sample it at the second UVs (`wear.wgsl`), through a sampler of its own held to
   the picture's edges: occlusion multiplies the material's own; the soft edge mask is broken
   against a fine noise in the paint's metres, so a centimetre-a-texel mask gives a chipped
   edge and not a blurred stripe, and mixes colour, metallic and roughness towards the
   edge's; grime multiplies the colour towards its stain and roughens. A material with none
   binds a neutral texel and skips it on a uniform flag: it draws as before and costs a branch.
7. **Each finish says how it wears** (`game/client/src/kit.rs`, the table by `Finish`): dark
   painted iron chips to bare steel, white paint to its dark primer, brass polishes bright at
   its edges and dulls in its hollows, wood rubs pale; cloth takes occlusion and a little
   grime; glass, panes, lamps' glow, fire, mirror and letters take nothing.

## Alternatives not taken

- **Occlusion and wear at the vertices.** No second UV set and no atlas, but her models are
  low in corners (a locker's side is two triangles): a crease's shadow would spread across
  the whole face or miss it.
- **An atlas to each model**, the glTF's own picture. A finish's material is shared by every
  model, drawn instanced and gathered into chunks by finish (ADR 0047); a texture to each
  model would be a material to each finish of each model, or a texture array and a layer
  carried by every vertex or instance. One atlas is one more texture bound for all of them.
- **`occlusionTexture` on `texCoord` 1 in the GLBs**, as glTF would say it. A scanned set's
  own occlusion (a plank's seams) already takes that slot, merged into the ORM at bake (ADR
  0003); the atlas is loaded as a loose picture beside the models instead, and the GLBs say
  only where each corner lies in it.
- **Painting the wear** by hand or by a generator. Nothing here is painted: it is worked out
  from the shapes, and comes out again whenever a model changes.

## Consequences

- `assets/` is no longer only the Unity port's art re-exported (ADR 0001 item 7 foresaw
  Blender "for gaps and upgrades"): `SOURCES.md` records the atlas as made here.
- A vertex is 52 bytes for 48, a skinned one 84 for 80 (the mesh pool's largest page 104 MiB
  for ADR 0047's 96); every model in the cache is baked again once. The atlas is 8.6 MB as a
  PNG in LFS, 22 MB on the GPU (BC7 with its mips).
- `tools/check_gltf.py` holds every model with a cell to a second UV set inside it, and the
  atlas to its size; a model with no cell to none.
- The looks' baseline moved wherever a fitting shows (`looks/baseline`, accepted with this).
- Not done: the people's and the ship's own body (hull, decks, rooms: built in code, no
  unwrap); occlusion between a fitting and what it stands on or beside (each part is baked
  alone, since it is drawn in many places); a part's wear following its stretch (a rail drawn
  longer than its model stretches its wear with it).
