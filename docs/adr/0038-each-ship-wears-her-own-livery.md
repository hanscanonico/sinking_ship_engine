# 0038 — Each ship wears her own livery

Status: accepted (2026-12-06); amended 2026-12-06; revised by 0065, 0066, 0385 (the Titanic's), 0434 (her houses white, not edged in teak), 0563 (bands and names by height)

Summary: Each ship wears her own livery

Changes: revises 0009 (a livery per ship); its amendment revises 0026's weathering far off

## Context

From outside the Titanic read as a flat dark toy: black from her boot line to her sheer, the
same black on every ship, no ports in her side where the kit's models are culled, no name, no
draft marks, no rust, and every ship as new as every other. Her B and A decks' sides were black
where a White Star liner was white, and her boat deck's casings were blank white boxes with no
trim, no roof, no windows. The Godot game painted her shell over `white_above` white
(SectionHull); the Rust drawing had dropped it. Every look had to come from her data, with no
new art: no textures, no models.

## Decision

1. **Her houses' white on her shell** (`hull_drawing`): where her side stands a deck
   (SUPERSTRUCTURE, 2.5 m) over her `white_above`, the loft is cut there too, a row of every
   loft as her boot line is, and the plates over it are her houses' paint (`House`), laid out up
   from her waterline's datum as a house's wall is. Her flat stern is laid out TRANSOM_U
   (1000 m) along `u` from her sides, so lettering on one never falls on the other.
2. **A livery over her shell's paint** (`shoal_render::Livery`, `livery.wgsl`): Shoal lays it
   per fragment over a plated material (ADR 0026), in the material's own metres, from 22 more
   vec4s of its uniform (`Material.livery`; `livery[1].w` 0 is none, and costs one branch):
   - up to three **bands** of paint by height (`v` up her girth over her boot line), crisp at any
     distance (filtered by the pixel's footprint): a sheer line, a boot-topping, an upper strake;
   - up to six **rows of ports**, a brass rim round dark glass, glowing as her lit rooms do
     (`glow` × `lit`, written each frame by the client); a row of her data's ports is drawn only
     far off (the kit's models stand in near, PORT_FAR_FROM..TO metres a pixel), a row worked out
     from her rooms at every distance;
   - her **name** on her bow and stern and her port of registry, in a 5×7 block font
     (`GLYPHS`, `LIVERY_GLYPHS`) of up to 16 capitals and digits a line, each cell's coverage
     smoothed and faded by the footprint; **draft marks** fore and aft, Roman numerals a foot high
     a foot apart up from her keel;
   - **weathering** by `age` (0 new paint, 1 a working ship's, 2 rust-streaked): rust run down
     from her hawse (HAWSE_RUST), scuppers (SCUPPER_RUST) and ports (PORT_RUST), salt dried on
     her (SALT), grime toward her waterline (WATERLINE_GRIME), each plate's own tone
     (PLATE_TONE). All deterministic: hashes of the plate and the opening.
   `Renderer::update_material` writes a material's uniform again (its textures kept).
3. **Each type's scheme** (`drawing::livery`), from her data's name, and where it lays them,
   from her layout: her sheer line under her black's top (`white_above`, else her commonest
   section top), her ports' rows from her data's portholes in her side (the middle gap between
   neighbours their pitch), else from her lived-in rooms that come to her side, her hawse
   (`HullGear::hawse`), her scuppers, her name's place and size (by her length, under her sheer;
   across her flat stern only where it is broad enough), her draft marks where her waterline is
   DRAFT_BREADTH broad.

   | ship | wears | age |
   | --- | --- | --- |
   | titanic, small_titanic | black, white B and A decks, a gold line, red bottom, buff funnels with black tops; TITANIC / LIVERPOOL in gold | 0.25 |
   | steamer | black, a white sheer line, red funnel with a black top; GLENCOE / GLASGOW | 0.7 |
   | ferry | dark blue, white from 2.4 m over her waterline; PRINCESS MAY / STRANRAER | 0.6 |
   | barque | black, a broad white strake, copper bottom; LOCH LINNHE / GLASGOW in gold | 0.9 |
   | freighter | black, white sheer line, red boot-topping, brown funnel; ARDMORE / CARDIFF | 1.1 |
   | tug | black, white sheer line, red funnel with a black top; VIGILANT / LIVERPOOL | 1.3 |
   | trawler | black, black funnel, GY 207 on her bow; NORTHERN GEM / GRIMSBY | 1.7 |

   The client (`paints::ship_materials`) makes each ship her own paints' materials as she is
   dressed (their textures uploaded once, `paints::upload`), freed with her: her type's tints
   over Unity's, her plate's weathering × (WEATHER_NEW + WEATHER_PER_AGE × age), and the livery
   on her topsides' and bottom's materials. Each frame `paints::ports_lit` (her lit panes' glow
   by the sun, on the share of her cells her lamps light) is written to them when it has moved
   by PORTS_SETTLED.
4. **Hull gear**: a bilge keel either side along the middle BILGE_SHARE (0.4) of her, standing
   BILGE_DEPTH (0.13 m at the steamer's scale; a Titanic's 0.64 m) square out of the turn of her
   bilge, tapered at its ends, in her bottom's paint. Her anchors' hawse is looked for at the aft
   end of each of her HAWSE_SECTIONS foremost sections until her bow is broad enough there, and
   never nearer her waterline than its own breadth: the Titanic's stem was cut in thin slices,
   too fine for one, and she had no anchors till now.
5. **Her houses' outsides** (`house_trim`): a casing on an open deck (a box thicker than a wall,
   as high as a room, standing on a deck) has a house's trim on each face the open air sees; the
   coaming at a house's foot is a teak skirting (Tread, COAMING_HIGH 0.22 m; dark steel before);
   a casing's roof the open air sees, with no deck on it, is covered in the deck's planks
   ROOF_THICK thick, ROOF_OVER past its walls; and a house's face with a room behind it and no
   light of her data's in it has a row of windows, WINDOW_PITCH apart, the kit's frame at its own
   size WINDOW_UP over the deck, dressed as her data's are (`port_fittings`: dark glass that
   mirrors the day outside, the day inside, ADR 0034), with the straps between them.

The strengths are named constants for the lead to tune on the GPU: `livery.wgsl`'s (PORT_*,
HAWSE_RUST*, SCUPPER_*, SALT*, WATERLINE_*, PLATE_TONE, LETTER_EDGE, DRAFT_*), `livery.rs`'s
in `game/drawing` (each scheme, NAME_*, PORT_*, SCUPPER_*, DRAFT_*), `paints.rs`'s (WEATHER_*,
RUST, PORTS_SETTLED), `hull_gear.rs`'s (BILGE_*, HAWSE_SECTIONS) and `house_trim.rs`'s
(WINDOW_*, ROOF_*, COAMING_HIGH).

## Consequences

- Cost: the livery's fragments on her shell only (a branch on every other plated material).
  Per fragment: a handful of band tests, the port row nearest in height, at most three lines of
  lettering (each a cell lookup with bilinear smoothing, four glyph reads), two draft columns,
  three rust sources. 352 bytes more in every material's uniform. Her paints' materials are a
  ship's own now: 24 more materials made per ship dressed, freed with her; the textures are
  shared. Two uniform writes on a frame her lamps or the day change her ports' light.
- The geometry: her shell's lofts gain a row at her `white_above` where it is cut; two bilge
  keels (a few hundred triangles); a casing's trim and roof; the windows are kit fittings like
  any (the Titanic: 341 made, PortFittings 3062 → 4324 placements; HullGear 1 → 3, her anchors).
- Her shell's ports drawn far are as regular as their row's pitch: a run of her data's with a
  gap in it is drawn without the gap far off. (Amended below: drawn far as her data has them.)
- Lettering is a block font, not a liner's serif: crisp, legible from a boat's length, plain.
- The looks' baseline changes in every shot that sees her from outside or her houses:
  `titanic-menu`, `titanic-outside-sinking`, `titanic-crowd`, `titanic-dusk` (her lit ports),
  `steamer-late`, and the deck shots where her houses, funnels or shell are seen
  (`titanic-deck`, `small-titanic-deck`, `steamer-deck`, `tug-deck`, `barque-deck`).
- Deterministic: from her data and hashes of places; no clock but the sun's height and her
  pose's power for her ports' glow.
- Every shader is validated by naga (`tests/shaders.rs`: `livery` joins `pbr`, `pbr skinned`
  and `clear` after `plating`); `tests/noop_frame.rs` draws a material with a livery and updates
  it on the noop backend.

## Amended (2026-12-06): her ports where her models are, and weathering that never pixelates

Seen from mid distance the Titanic wore two sets of ports, and a pale, hard-edged scalloping
on her black under her gold line amidships, a plate wide and arched at her frames' spacing.

- **Her ports drawn far are her models' places.** A row of her data's was one pitch (the middle
  gap between its neighbours) from its first port to its last, so far off its rings drifted off
  the kit's porthole models (`house_trim::ports` splits each opening evenly) and both showed as
  the models faded in. Her data's ports are now **runs**: each side's, grouped greedily into
  evenly spaced runs (RUN_SNAP), the same run either side drawn once for both, a run on one
  side only (the small Titanic's sides differ) told by its **hand** (`PortRow::hand`, the
  tangent's handedness her shell's paint is laid with: starboard +, port −). Up to PORT_ROWS
  (40) runs, sorted by height; a ship with more draws her longest. A run is packed as
  `[v, first port's u, ±pitch (− far only), count + RUN_SIDE × side]` from `livery[16]`
  (`LIVERY_VEC4S` 56: 896 bytes a material); the shader walks them up to the fragment's height
  and draws the nearest port of each within reach, by index, never past its count. Rows worked
  out from her rooms stay rows (near too). Tests: every model's port has a ring of its run's
  within 1–2 mm on the Titanic, the small Titanic and the steamer.
- **The scallops were her sky's horizon in her paint's gloss.** Her black is glossy (Hull's
  roughness 0.28), and the specular environment was `sky_radiance(r)`, which steps hard at the
  horizon (the sky-view LUT's split); each plate's lean and each frame's dish in her shell's
  lit normal tip the reflected ray across it, plate by plate, so the step drew each plate's and
  each frame's outline in sky white over black, sharp at any distance. Now `sky_reflected` in
  `common.wgsl` blends the sky either side of the horizon over a lobe as wide as the gloss's
  (SKY_LOBE × roughness²) or the pixel's footprint of the ray (`fwidth(r.y)`), at least
  SKY_HORIZON_LEAST: the same sky off the horizon, a soft horizon on it.
- **Weathering by footprint.** Her salt blotches and her plating's worn paint (ADR 0026) were
  thresholds of a noise, crisp edges that shimmered into speckle far off; each now settles to
  its mean (SALT_MEAN; worn 0.2) as a pixel grows toward the noise's cell, soft edges near.
- The looks' baseline changes wherever glossy paint reflects the horizon (every outside shot)
  and where her far ports show (`titanic-menu`, `titanic-outside-sinking`, `titanic-dusk`).
