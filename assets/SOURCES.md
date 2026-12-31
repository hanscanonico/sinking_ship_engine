# Art sources

Most of what is under `assets/` is the Unity port's art (`sinking_ship_unity`,
`Assets/Art`), re-exported for this engine (ADR 0001, decision 7): the textures, the people and
their moves. Made here are her models (under Models: ADR 0076, 0123, 0328), much of what the people
wear (under People: ADR 0333), the fittings' baked wear
(ADR 0068, below), the HUD's pictures (ADR 0174), and the carpet and the paintings under "Drawn
here" (ADR 0173). No other texture and no move was painted, keyed or generated for this repo, and no
model generated. The Unity repo's register, `Assets/Art/SOURCES.md` there, is the record of where
each piece came from; this file carries it over with what was done here.

| Here | From the Unity repo | Made by |
| --- | --- | --- |
| `textures/SET/` | `Assets/Art/Textures/SET/`, `Assets/Art/Figures/{person,woman}/Textures/` (as `figure_SET`), `Assets/Art/Figures/HandsGlow.png` (`figure_hands_glow`), `Assets/Art/Signs/letters.png` (`letters`) | `tools/convert_textures.py`: base colour and normal copied byte for byte (both already sRGB and OpenGL +Y, glTF's convention); HDRP's mask map (R metallic, G occlusion, B detail mask, A smoothness) repacked as glTF's ORM (R occlusion, G roughness = 1 − smoothness, B metallic) |
| `models/NAME.glb` | none now: `art/models/NAME/NAME.blend` here, whose scripts were first carried over from there | `tools/export_gltf.py` in Blender 4.5, headless: each `PART.FINISH` in its part's space, and a second UV set for its wear |
| `textures/fittings_wear/wear.png` | none: the models' own meshes, nothing else | `tools/export_gltf.py` (Cycles, on the CPU) and `tools/export_assets.py`: see "Baked here" |
| `figures/NAME.glb` | `Assets/Art/Figures/NAME/Source~/NAME.blend`, its clothes made again here by `tools/figures/rework.py` into `art/figures/NAME/NAME.blend` (ADR 0333), the person's takes and `Assets/Art/Figures/moves/UAL1_Standard.fbx` | `tools/export_gltf.py`: the rig, its meshes and blend shapes, and the game's 14 moves retargeted onto each figure |
| `manifest.json` | — | `tools/export_assets.py` |

Every source is CC0 1.0 or made for the game by its owner, with one exception: fonts. The glyphs
in `textures/letters/` are Playfair Display's, and `fonts/` holds the UI's fonts (Playfair
Display from the Unity repo; its italic and Inter from Google Fonts), all under the SIL Open Font
License 1.1 (below).

## Texture sets

Scanned, photo-sourced PBR materials from [Poly Haven](https://polyhaven.com), all CC0, fetched
2026-11-28 (unless said) as the 2K (or 1K) JPG maps `diff`, `nor_gl` and `arm` and packed by the
Unity repo's `tools/fetch_textures.py`, whose table is the record of what was done to each;
a set said to be packed here is packed the same way by `tools/pack_textures.py`, whose table
is its record.
Tile sizes are the Unity paints' (`SceneAuthoring.cs`), kept in each material here
(`extras.tile_metres`, `KHR_texture_transform`).

| Set | Source | Author | Licence | Packed | Used on |
| --- | --- | --- | --- | --- | --- |
| `deck_planks` | [wooden_planks](https://polyhaven.com/a/wooden_planks) | Dario Barresi, Charlotte Baglioni | CC0 | 2048 | Weather decks' planking, laid fore and aft, 1.4 m to a tile |
| `painted_plate` | [blue_metal_plate](https://polyhaven.com/a/blue_metal_plate) | Rob Tuytel | CC0 | 2048, turned a quarter, base colour as luminance | Her shell, deckhouse walls, deckheads, funnel, engine and boiler rooms' walls: riveted plate under a tinted paint, 2.5 m to a tile |
| `painted_iron` | [green_metal_rust](https://polyhaven.com/a/green_metal_rust) | Rob Tuytel | CC0 | 1024, base colour as luminance | Railings (white), ladders, masts, stair stringers and deck gear (dark); the models' `Iron` and `White` finishes |
| `matchboard` | [white_planks_clean](https://polyhaven.com/a/white_planks_clean) | Rob Tuytel | CC0 | 2048 | Walls and deckheads of cabins, saloons, corridors and public rooms painted white; under a pine tint, third class's berths |
| `cabin_floor` | [plank_flooring_04](https://polyhaven.com/a/plank_flooring_04) | Dimitrios Savva | CC0 | 2048, turned a quarter | Floors of the rooms people live in |
| `worn_steel` | [metal_plate_02](https://polyhaven.com/a/metal_plate_02) | Rob Tuytel | CC0 | 2048 | Tanks, lockers, stores and voids |
| `hold_planks` | [weathered_brown_planks](https://polyhaven.com/a/weathered_brown_planks) | Dimitrios Savva, Rico Cilliers | CC0 | 2048 | Holds' floors and lining, stair treads, crates; the models' `Tread` |
| `chequer_plate` | [metal_plate](https://polyhaven.com/a/metal_plate) | Rob Tuytel | CC0 | 1024 | Engine room and stokehold floors, 0.5 m to a tile; the models' `Plate` |
| `joinery` | [rosewood_veneer1](https://polyhaven.com/a/rosewood_veneer1) | Jenelle van Heerden | CC0 | 2048 | Cabin doors, casings, stairs' timber, 2.4 m to a tile; the models' `Wood` |
| `oak` | [oak_veneer_01](https://polyhaven.com/a/oak_veneer_01) | Jenelle van Heerden | CC0 | 1024, packed here (`tools/pack_textures.py`): base colour as luminance, its figure whole (fetched 2026-12-23) | The first class's carved oak and the second's, 1.2 m to a tile; the models' `Oak`; under a mahogany tint, a panelled wall's narrow faces; the wood's figure in `panels_oak`, `panels_inlaid` and `timbered`, below |
| `macro` | [rusty_metal_sheet](https://polyhaven.com/a/rusty_metal_sheet) (roughness only) | Amal Kumar | CC0 | 512, blurred to slow blotches, an HDRP detail map (`detail_hdrp.png`) | Laid 13.7 m to a tile over large surfaces against tiling, and 0.06 m to a tile as bare metal's tarnish |
| `waterline_rust` | [rusty_metal_04](https://polyhaven.com/a/rusty_metal_04) (diffuse only) | Amal Kumar | CC0 | 1024, with an alpha keeping its rust to patches in a band | The decal along her waterline |
| `canvas` | [rough_linen](https://polyhaven.com/a/rough_linen) | colormass, Rico Cilliers | CC0 | 1024, base colour as luminance | Boat covers, falls; under other tints linen, baize, leather, tarpaulin |
| `damask` | [quatrefoil_jacquard_fabric](https://polyhaven.com/a/quatrefoil_jacquard_fabric) | colormass, Rico Cilliers | CC0 | 1024, base colour as luminance (fetched 2026-12-01) | A laid table's white damask, 0.28 m to a tile |
| `ice` | [snow_02](https://polyhaven.com/a/snow_02) | Rob Tuytel | CC0 | 2048, its dirt taken out, colour damped (fetched 2026-11-29) | The iceberg and growlers, under a pale blue tint, 3 m to a tile |
| `wall_tile` | [long_white_tiles](https://polyhaven.com/a/long_white_tiles) | Jenelle van Heerden, Sergej Majboroda | CC0 | 2048, turned a quarter (fetched 2026-11-30) | Glazed tile, 1.27 m to a tile; the models' `Faience` and `Celadon` |
| `floor_tile` | [checkered_pavement_tiles](https://polyhaven.com/a/checkered_pavement_tiles) | Amal Kumar | CC0 | 2048 (fetched 2026-11-30) | A bath's chequered floor, 2 m to a tile |
| `quarry_tile` | [terracotta_floor_tiles](https://polyhaven.com/a/terracotta_floor_tiles) | Dimitrios Savva | CC0 | 2048 (fetched 2026-11-30) | Red quarry tile, 2.08 m to a tile |
| `carpet` | [dirty_carpet](https://polyhaven.com/a/dirty_carpet) | Rohit Seervi | CC0 | 1024, base colour as luminance (fetched 2026-11-30) | The first class's plain carpets, under a rose tint; the pile, normals and ORM of `axminster`, below |
| `tweed` | [poly_wool_herringbone](https://polyhaven.com/a/poly_wool_herringbone) | (not recorded in the Unity register; see the page) | CC0 | 1024, base colour as luminance | Caps, braces, skirts, hats, bowlers, waistcoats; the models' `Upholstery` and `Serge` |

### Not a scan

Arithmetic, worked out by the Unity repo's `tools/fetch_textures.py` or its editor code, and no
picture of anything — the project's own, released with it:

- `smoke/base_color.png`, `smoke/trail.png` — a puff of funnel smoke from sine waves (`PUFF`),
  and the same puff in sixteen frames as it ages (`TRAIL_SIDE`).
- `drop/base_color.png` — a drop of white water, a soft round disc.
- `ripples/normal.png`, `ripples/detail_hdrp.png` — the slopes of twelve tiling sine waves (`RIPPLES`).
- `froth/base_color.png` — the frayed lip of water running across a floor (`FROTH`).
- `figure_hands_glow/emissive.png` — where a person's hands lie on its skin's map, from its own
  weights (Unity's `FigureAuthoring.HandsGlow`).

### Drawn here

Made by this repo's own tools from this repo's own work, and the project's own, under its licence:

- `axminster/` — her first class's carpet, drawn tuft by tuft by `tools/weave_carpet.py` (ADR 0173).
  Its normals and ORM, and the pile over its colours, are the `carpet` scan's (CC0, above). 2048,
  1.6 m to a repeat.
- `broken_ice/` — the skin of the film's iceberg close to: scars, cups, cracks and frost, drawn from
  one height by `tools/break_ice.py`.
- `garment_folds/` — how the film's coats and trousers fold, found by draping cloth on a bending
  limb in Blender (`tools/figures/film_folds.py`, ADR 0473).
- `spray/clots.png` — water flung up in one, by its age: drops by the ten thousand, thrown and
  stopped by the air in `tools/make_spray.py` (ADR 0505).
- `spray/sheets.png` — a sheet of water flung up her side and torn into threads, by its age, from
  `tools/make_spray_sheets.py` (ADR 0620).
- `varnish/base_color.png` — the band's fiddles, spruce, maple and ebony, drawn by
  `tools/varnish_violin.py`.
- `panels_oak`, `panels_white`, `panels_inlaid`, `timbered` (walls), `lino_hall`, `lino_smoking`,
  `lino_second`, `lino_saloon`, `lino_gym`, `chequers`, `carpet_lounge`, `carpet_reception`
  (floors), `plaster_panels`, `plaster_straps`, `plaster_plain` (deckheads) — the linings of a
  liner's rooms, drawn by `tools/make_linings.py` (ADR 0402) after what photographs of the
  Olympic's rooms show; no photograph's picture is in them. The wood's figure is the `oak`
  scan's (CC0, above).
- `paintings/base_color.jpg` — eight seascapes, stills of the game's own ships painted over in
  strokes by `tools/paint_pictures.py` (ADR 0173). 2048 by 1024, a picture a cell.
- `brocade/` — the figured cloth of her first class's chairs, sprays of old rose on ivory drawn
  thread by thread by `tools/weave_brocade.py` (ADR 0428). Its normals and ORM are the `damask`
  scan's (CC0, above). 1024, 0.46 m to a repeat.
- `tapestry/base_color.jpg` — a hunt in a glade, drawn and woven in wools by
  `tools/weave_tapestry.py` (ADR 0428), of the kind her D deck reception room had; no real
  tapestry's picture is in it. 2048 by 1024, one picture.

### Baked here

`fittings_wear/wear.png` is no scan and no painting: what each model's own shape does to it,
worked out by Blender 4.5's Cycles from the meshes above and from nothing else (ADR 0068), the
project's own. One atlas, 4096 pixels square, a cell to each model (`tools/gltf_art.py`,
`WEAR_CELLS`; the icebergs have none), which the models' second UV set (`TEXCOORD_1`)
addresses: R how open each point is to the air about it (ambient occlusion over a metre), G how
near a sharp convex edge it lies, B how deep in a hollow. Each part is baked alone, as it is
drawn alone. `python tools/export_assets.py models` bakes it again (about four minutes); one
model named bakes its own cell and keeps the rest.

### Fonts

`letters/base_color.png` is no scan: the glyphs of
[Playfair Display](https://github.com/clauseggers/Playfair-Display) (The Playfair Display
Project Authors) a room's name may need in English, French or Spanish, rasterised and packed by
the Unity repo's `SignAuthoring.cs`. The font is under the **SIL Open Font License 1.1**, which
lets it be bundled with the game and covers this atlas as it covers the font; its licence text
is the Unity repo's `Assets/UI/Fonts/OFL.txt` and must ship beside it.

## The HUD's pictures

Made here (ADR 0174) and nothing else's: `ui/dial.png` and `ui/gauge.png` modelled and rendered in
Blender by `tools/models/hud.py`; every other `ui/*.png` (hulls, icons, keycap, soft plates) drawn
by `tools/hud_art.py`, which makes them all again. The project's own.
The menus' plates, buttons, rule and the ships' cards (`plaque`, `enamel`, `rim`, `well`, `rule`,
`card_*`) by `tools/menu_art.py` (ADR 0177), the cards over stills of the game's own ships.

## UI fonts

The UI's fonts (`fonts/`, drawn by `shoal_ui`), each under the **SIL Open Font License 1.1**,
which lets a font be bundled and shipped with the game but not sold by itself. Each licence's
text is beside the fonts and must ship with them.

| File | Font | Source | Licence | Used for |
| --- | --- | --- | --- | --- |
| `fonts/playfair_display.ttf` | Playfair Display, variable (`wght` 400–900), by The Playfair Display Project Authors, Reserved Font Name "Playfair Display" | The Unity repo's `Assets/UI/Fonts/playfair_display.ttf`, byte for byte the same as [google/fonts](https://github.com/google/fonts/tree/main/ofl/playfairdisplay) `ofl/playfairdisplay/PlayfairDisplay[wght].ttf` (sha256 `c40f2293…17d8d6`) | OFL 1.1, `fonts/OFL.txt` (the Unity repo's, the same as google/fonts') | The menus: `Menu.uss`'s `-unity-font`; bold at `wght` 700 |
| `fonts/playfair_display_italic.ttf` | Playfair Display Italic, variable, same authors | [google/fonts](https://github.com/google/fonts/tree/main/ofl/playfairdisplay) `ofl/playfairdisplay/PlayfairDisplay-Italic[wght].ttf`, fetched 2026-12-05 | OFL 1.1, `fonts/OFL.txt` | The menu's tagline (`-unity-font-style: italic`) |
| `fonts/inter.ttf` | Inter, variable (`opsz`, `wght` 100–900), by The Inter Project Authors | [google/fonts](https://github.com/google/fonts/tree/main/ofl/inter) `ofl/inter/Inter[opsz,wght].ttf`, fetched 2026-12-05 | OFL 1.1, `fonts/OFL-Inter.txt` | The match HUD, whose stylesheet names no font (Unity's default runtime theme draws it in a plain sans): a clean sans with clear figures |

## Models

Built in Blender 4.5 by this repo's `tools/models/` scripts, over `kit.py`, into
`art/models/NAME/NAME.blend`, then exported by `tools/export_assets.py`. The scripts and the kit
were first the Unity repo's (its `tools/models/`), the icebergs the Godot game's; each is carried
over and made again here (ADR 0328). No asset library, generator or store asset is behind them;
they are the project's own, under its licence. A model carries no texture of its own: each mesh
`PART.FINISH` is drawn in the finish its name ends on (`tools/gltf_art.py`, `MODEL_FINISHES`), the
sets above among them. Over its finish each carries the wear baked from its shape ("Baked here",
above).

| Model | Parts | Made | Built by | Drawn by |
| --- | --- | --- | --- | --- |
| `furniture` | `table_cloth`, `table_board`, `table_leg`, `card_table`, `writing_desk`, `mess_table`, `bench_seat`, `bench_end`, `settee`, `armchair`, `counter_bay`, `range_bay`, `stores_crate`, `apparatus`, `berth` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/furniture.py` | `furniture_fittings` |
| `cabins` | `washstand`, `locker`, `curtains`, `coat`, `luggage_rack`, `picture`, `folded_berth`, `berth_chain`, `berth_post`; `door_curtain`: drawn aside in a doorway with no leaf (ADR 0412) | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/cabins.py` | `cabin_fittings`, `door_fittings` |
| `props` | `cargo_crate`, `dining_table`, `dining_chair` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/props.py` | `loose_view` |
| `doors` | `steel_leaf`, `steel_hinge`, `steel_frame_corner`, `steel_frame_bar`, `steel_sill`, `wt_leaf`, `wood_leaf`, `wood_frame_bar`, `wood_frame_block`, `wood_lining`, `wood_sill`, `wood_transom` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/doors.py` | `door_fittings` |
| `stairs` | `stair_tread`, `stair_plate_tread`, `stair_riser`, `stair_stringer`, `stair_stanchion`, `stair_rail` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/stairs.py` | `stair_fittings` |
| `corridors` | `handrail`, `handrail_bracket`, `sign_plate`, `lifebelt` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/corridors.py` | `corridor_fittings` |
| `ports` | `porthole_outer`, `porthole_inner`, `window_frame`, `porthole_outer_broken`, `porthole_inner_broken`, `window_broken` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/ports.py` | `port_fittings` |
| `lamps` | `bulkhead_light`, `deckhead_light` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/lamps.py` | `lamp_fittings` |
| `holds` | `hold_frame`, `hold_stringer`, `cargo_rack`, `shaft_run`, `plummer_block`, `shaft_coupling`, `steering_engine`, `chain_bin`, `tank_body`, `lane_line`, `lashing_point`, `stiffener`, `hose_box`, `notice_plate`; `shaft_end`: the face of a propeller shaft cut short of a wall (ADR 0412) | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/holds.py` | `hold_fittings`, `lower_fittings` |
| `machinery` | `engine_bay`, `engine_controls`, `aux_machine`, `condenser`, `boiler_shell`, `boiler_front`, `boiler_uptake`, `side_pipe`, `pipe_flange`, `pipe_bracket`, `gauge_board`, `fire_buckets`, `coal_face`, `stoking_tools`, `lp_turbine`, `steam_pipe`, `steam_flange`, `steam_bend`, `steam_valve`, `steam_clip`, `hanger_rod`, `floor_grating` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/machinery.py` | `machinery_fittings`, `steam_lines`, `engine_gratings` |
| `gear` | `capstan_bed`, `capstan_barrel`, `gear_bedplate`, `steam_cylinder`, `windlass_case`, `winch_frame`, `wildcat`, `electric_winch`, `crane_pedestal`, `crane_house`, `crane_jib`, `crutch_post`, `crutch_head`, `docking_wheel` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/gear.py` | `gear_fittings` |
| `deck` | `skylight_bay`, `skylight_end`, `locker_bay`, `deck_bench`, `hatch_cover`, `hatch_cleat`, `towing_post`, `skylight_casing` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/deck.py` | `deck_fittings` |
| `vents` | `cowl_vent`, `mushroom_vent` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/vents.py` | `vent_fittings` |
| `masts` | `mast_crosstree`, `masthead_light`, `mast_cleat` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/masts.py` | `mast_fittings` |
| `titanic` | `screen_window`, `bridge_window`: her A deck screen's and her bridge's, in clear glass; `wing_cab`, `engine_telegraph`, `ships_bell`, `crows_nest`, `bower_anchor`: an anchor hove up in its hawse; `letter_a` to `letter_v`: the cut letters of her name and port, drawn in the script (ADR 0385) | 2026-12-23 | `tools/models/titanic.py` | `titanic_fittings`, `hull_gear`, `cut_letters` |
| `boatdeck` | `welin_davit`, `fall_block`; `house_window`, `house_sash`, `house_arch`, `house_tall`; `storm_rail`, `storm_rail_end`; `bridge_board`, `binnacle`; `compass_platform`, `fan_hood`, `collapsible_boat`: what stands on the Titanic's boat deck, its houses' walls and roofs and on her bridge, drawn in the script after her builders' profile and photographs of her and of the Olympic (ADR 0434) | 2026-12-24 | `tools/models/boatdeck.py` | `quadrant_davits`, `port_fittings`, `house_dressing`, `titanic_fittings` |
| `lifts` | `lift_bay`, `lift_bay_middle`: a bay of the three first-class lifts' oak front; `lift_leaf`: half a wrought-iron gate; `lift_car`; `second_lift_front`, `second_lift_leaf`, `second_lift_car`; `lift_pointer`, `lift_cables`, `lift_guide`, `lift_gear`: drawn in the script from photographs of the Olympic's (ADR 0392) | 2026-12-23 | `tools/models/lifts.py` | `lift_fittings`, `lift_look` |
| `staircase` | `grand_stair_main`, `grand_stair_top`, `grand_stair_dining`, `grand_stair_narrow`, `grand_stair_aft`: a storey each; `grand_skirt_*`, `grand_well_*`, `grand_bay_*`, `grand_column`: what stands under and round them; `grand_cherub`, `grand_flame`, `grand_candelabrum`, `grand_candles`, `grand_urn`, `grand_clock`; `grand_dome*`: the two domes from within and from her roof: drawn in the script from her 1912 plans and photographs of the Olympic's (ADR 0404) | 2026-12-23 | `tools/models/staircase.py` | `grand_stair` |
| `boats` | `stowed_boat`, `boat_davit` | 2026-11-28 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/boats.py` | `boat_fittings`, `hung_boats` |
| `propeller` | `propeller`; `wing_propeller`, `middle_propeller`: the Titanic's three-bladed ones (ADR 0385) | 2026-11-29 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/propeller.py` | `stern_gear`, `stern_frame` |
| `anchors` | `stowed_anchor`; `anchor_crane`, `spare_anchor`: the Titanic's on her forecastle, after her builders' profile (ADR 0434) | 2026-11-29 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/anchors.py` | `hull_gear`, `titanic_fittings` |
| `mooring` | `mooring_bitts`, `rope_coil`, `deck_pipe`, `chain_cable` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/mooring.py` | `mooring_fittings` |
| `rigging` | `rig_rope`, `rig_wire`, `derrick_boom`, `hook_block`, `gooseneck_band`, `aerial_spreader` | 2026-11-30 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/rigging.py` | `rig_fittings` |
| `sails` | `yard`, `furled_sail`, `mast_top`, `deadeyes`, `channel` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/sails.py` | `sail_rig` |
| `service` | `pool_side`, `pool_rim`, `pool_water`, `pool_ladder`, `tile_skirting`, `tile_course`, `moorish_dado`, `niche`, `frieze`, `bath_lantern`, `court_line`, `gallery_fascia`, `pan_rack`, `dresser`, `wall_bars`, `plaque`, `pigeonholes`, `mail_sack`, `wheel_stand`, `chart_case`, `voice_pipe` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/service.py` | `service_fittings` |
| `public` | `pilaster_base`, `pilaster_shaft`, `capital`, `sconce`, `wall_mirror`, `bookcase`, `wall_clock`, `clock_panel`, `sideboard`, `serving_hatch`, `notice_board`, `hanging_basket`, `chandelier`, `dome` | 2026-12-01 in the Unity repo, again here 2026-12-22 (ADR 0328) | `tools/models/public.py` | `public_fittings` |
| `icebergs` | `berg_tabular`, `berg_drydock`, `berg_wedge`, `growler_a`, `growler_b`, `growler_c`: made anew after the Godot game's own forms | 2026-11-29 for the Godot game, again here 2026-12-22 (ADR 0328) | `tools/models/icebergs.py` | `iceberg`, `hold_dressing` |
| `bonuses` | `bonus_heart`, `bonus_jump`, `bonus_anchor`, `bonus_arm`, `bonus_foot`: a life jacket, a spring, an anchor, a dumbbell and a boot, one to each kind's icon; `bonus_flask`: a water flask (ADR 0341) | 2026-12-10 | `tools/models/bonuses.py` | `sinking::gpu::bonus_looks` (ADR 0076) |
| `furnishings` | `water_closet`, `bathtub`, `wash_basin`, `linen_shelves`, `bake_oven`, `wall_shelf`: the Titanic's washrooms, linen rooms, bakery and stores; `greatcoat`: the coat hung in her cabins, in place of the `cabins` kit's `coat` (ADR 0239); `barber_chair`: her barber's shops' chairs (ADR 0241); `switchboard`: a panel of her main switchboard (ADR 0262); `trellis`: her cafés' wall panel, ivy on its laths (ADR 0263); `wicker_chair`: her cafés' armchairs (ADR 0265); `brine_coil`: her cold rooms' pipes (ADR 0266); `hung_carcass`, `meat_rail`: her meat stores' hung meat (ADR 0267) | 2026-12-19 | `tools/models/furnishings.py` | `FurnitureFittings`, `RoomDressing` (ADR 0123), `CabinFittings`, `PublicFittings` |
| `workrooms` | `crew_bunk`; `store_rack` and what lies on it, `rack_tins`, `rack_loaves`, `rack_bottles`, `rack_lamps`, `rack_paint`; `bar_counter`, `bar_pumps`; `coat_rack`, `wardrobe`, `work_bench`, `scullery_sink`, `printing_press`, `type_cabinet`, `dynamo_set`, `drying_horse`, `laundry_hamper`, `ash_hoist`, `knife_cleaner`, `iron_safe`, `butcher_block`, `photo_bench`; `towel_rail`, `tool_board`; `goods_sack`, `coal_heap`: what her crew's rooms and workrooms hold, each drawn in the script (ADR 0412) | 2026-12-23 | `tools/models/workrooms.py` | `furniture_fittings`, `hold_dressing`, `service_fittings` |
| `salons` | `tub_chair`, `lounge_settee`, `lounge_table`; `wing_chair`, `club_chair`, `pedestal_table`; `salon_chair`; `cane_chair`, `cane_settee`, `round_table`; `palm_stand`; `fireplace`, `smoking_fireplace`; `upright_piano`, `grand_piano`; `tapestry`; `covers_four`, `covers_two`: a restaurant table's covers about its lamp; `bowl_light`, `tulip_cluster`, `holder_light`; `casement`, `casement_curtains`, `arched_casement`, `leaded_casement`, `stained_casement`, `stained_landfall`: what her halls are furnished, lit and glazed with, drawn in the script after photographs of the Olympic's rooms (ADR 0428) | 2026-12-24 | `tools/models/salons.py` | `hall_suites`, `casements`, `furniture_fittings`, `public_fittings`, `loose_view` |
| `saloon` | `table_laid`: what stands on a dining table; `picture_0` to `picture_7`: a seascape in a gilt frame | 2026-12-17 | `tools/models/saloon.py` | `loose_view`, `pictures` (ADR 0173) |
| `deck_life` | `barrel`, `fish_boxes`, `luggage`, `folded_chairs`, `steamer_chair`, `mop_bucket`, `trawl_net`, `coal_sacks`, `creels`, `rope_hank`, `rope_fender`, `ensign_staff`, `signal_mast`, `search_light`: what lies about and stands on her decks; `gull_body`, `gull_wing`, `gull_wing_tip`, `gull_perched`: a gull in flight, its parts, and one at rest | 2026-12-16 | `tools/models/deck_life.py` | `DeckLife`, `aloft` (ADR 0162) |
| `film` | `nest_bell`, `bell_rope`, `bell_arm`, `coal_shovel`, `violin`, `violin_bow`, `cello`, `lifeboat`, `lowered_boat`, `boat_lantern`, `clock_1140`, `suitcase`, `claret`, `hero_berg`, `torn_seam`, `torn_fore`, `torn_aft`, `torn_leaf`, `broken_board`, `broken_board_short`, `ice_shard_a` to `ice_shard_d`, `stokehold`, `open_furnace`, `furnace_embers`, `coal_heap`, `white_flower`, `oar`, `rowed_boat`, `bowler`, `page_a` to `page_c`: what the intro's shots need and no ship carries | 2026-12-23 | `tools/models/film.py`, with `film_berg.py` and `film_tear.py` | `intro/props` (ADR 0369) |

`manifest.json` lists every part of every file (`meshes`), its triangles, box and materials.

## People

The seven figures (`person`, `woman`, `stout`, `slight`, `broad`, `fuller`, `slender`) are
MakeHuman's, put together in Blender by the Unity repo's `tools/figures/`, and moved by a CC0
library's clips and the game's own keyed takes. Each source was read for its licence on
2026-11-28 before it was used. Nothing is Mixamo's, a store's or a generator's.

| What | Source | Licence, as read | Used for |
| --- | --- | --- | --- |
| MPFB 2.0.18 (MakeHuman Plugin For Blender), the tool | [extensions.blender.org/add-ons/mpfb](https://extensions.blender.org/add-ons/mpfb/), `add-on-mpfb-v2.0.18.zip`, sha256 `c075b3e9…28a2dad` | Code GPL-3.0-or-later; a tool run in Blender, no part of the game. Of what it makes, [static.makehumancommunity.org/about/license.html](http://static.makehumancommunity.org/about/license.html): "All core assets are shared under Creative Commons, CC0 … You do not need to pay anything, include any copyright notices nor give attribution." | The base mesh shaped by MakeHuman's targets, the `game_engine` rig and its weights, its T-pose, the nine face blend shapes |
| MakeHuman system assets | [makehuman_system_assets](http://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html), `makehuman_system_assets_cc0.zip`, sha256 `b542127a…28a0107` | CC0: "This asset was explicitly released as CC0 in september 2020." (Data Collection AB, Joel Palmius, Jonas Hauquier) | Skins `young_`, `middleage_`, `old_caucasian_male` and `_female` (`figure_skin_*`); eyes `low-poly` `brown`; `eyebrow001`; `eyelashes01`; hair `short01`, `short02`, `short04`, `ponytail01`; clothes `male_casualsuit01`, `male_casualsuit05`, `male_elegantsuit01`, `female_elegantsuit01`; `shoes03`, `shoes04` (`figure_*` sets); for the intro's people, `teeth_base` and `tongue01` |
| Universal Animation Library, Standard, v3.0 (2026-06-16), by Quaternius | [quaternius.itch.io/universal-animation-library](https://quaternius.itch.io/universal-animation-library), `UAL1_Standard.fbx`, sha256 `21b32d91…f1dcc2` | CC0 1.0 Universal (its `License.txt`) | `Walk_Loop`, `Jog_Fwd_Loop`, `Jump_Start`, `Jump_Loop`, `Jump_Land`, `Swim_Idle_Loop`, `Swim_Fwd_Loop`: the figures' `Walk`, `Run`, `Jump`, `Fall`, `Land`, `Tread`, `Swim`, retargeted onto each rig by `tools/export_gltf.py` (Unity's humanoid rig did it at run time). For the intro's people, `Idle_Talking_Loop`, `Walk_Formal_Loop`, `Sitting_Idle_Loop`, `Sitting_Talking_Loop`, `Sprint_Loop`, `Crouch_Idle_Loop` |
| The game's own takes | the Unity repo's `tools/figures/moves.py`, keyed on the person's rig | the project's own | `Idle`, `Stagger`, `Windup`, `Shove`, `Brace`, `Crawl`, `Climb`: the person's as keyed, retargeted onto the six other figures |

Made in the Unity repo, by `tools/figures/` and nothing new: the body cut to what shows; clothes
sorted into parts with textures written again about a grey so the seat's tint is its colour
(`extras.tint` on those materials); a flat cap, braces, a 1912 walking skirt, a hat and a
moustache modelled or cut from the pack's own; the men's clothes cut to 1912 by `tailor.py`;
every mesh again at a third of its faces (`_LOD1`).

Made again here, by `tools/figures/rework.py` (ADR 0333), from nothing but those meshes: the flat cap,
the bowler and the ladies' hat; the ties; the working shirt's front, neckband and yoke; the
waistcoat's straps; the starched fronts behind their collars; and an inside to every garment where
one is seen.

Made here for the intro's people, by `tools/figures/film.py` (ADR 0369, 0400), over the same meshes: a
bridge coat, an officer's cap and a seaman's knitted one, a muffler, the cork lifebelt, hair in locks
as 1912 wore it; the ways their faces move, from the expression targets MPFB carries, and their teeth
and tongues, from its system assets (MakeHuman's, CC0; the shade painted on the teeth taken out,
and both darkened by how deep they lie, by `film_teeth.py`); and their moves, keyed on the person (`film_moves.py`).

`assets/film/water/*.pour`, the intro's great waters, are simulated here by `tools/film_water`
(ADR 0398): nobody else's work is in them.

Not verified beyond what is quoted: that MakeHuman's own textures were themselves made from
sources its authors had the right to release; the project's statement is taken as it stands.
