# Architecture decisions

One line per ADR. Read the ones that touch what you change, and the later ones that revised
them (the status column). Status lines read `Status: accepted (DATE)`, then what later ADRs
did to it: `superseded in part by N` (its main decision replaced), `revised by N` (a part of
it changed), `amended DATE` (an amendment section added in place). A new ADR takes the next
number, adds its line here, and updates the status line of every ADR it changes.

Two ADRs share the number 0055 (written in parallel on 2026-12-09).

| ADR | Decision | Date | Status | What it changes in earlier ADRs |
|---|---|---|---|---|
| [0001](0001-foundations.md) | Foundations | 2026-12-05 | revised by 0036, 0056, 0068, 0069 | — |
| [0002](0002-physical-light-and-exposure.md) | Physical light units, pre-exposure and automatic exposure | 2026-12-05 | revised by 0037 | — |
| [0003](0003-baked-asset-cache.md) | Baked asset cache | 2026-12-05 | revised by 0014, 0064 | — |
| [0004](0004-interiors-layers-and-room-probe.md) | Interiors: rendering layers and one room probe | 2026-12-05 | revised by 0017, 0036, 0045 | — |
| [0005](0005-bots-side-by-side.md) | Bots think side by side; the sim's shared caches never queue | 2026-12-06 | accepted | — |
| [0006](0006-crowd-mode.md) | Crowd mode: her layout crowded, her match unchanged | 2026-12-06 | revised by 0056 | — |
| [0007](0007-match-thread.md) | The match steps on a thread of its own | 2026-12-06 | revised by 0044 | — |
| [0008](0008-match-audio.md) | The match heard across its two threads | 2026-12-06 | revised by 0060 | — |
| [0009](0009-her-paints-from-unity-materials.md) | Her paints as Unity's materials, baked from their pictures | 2026-12-06 | revised by 0026, 0038 | — |
| [0010](0010-decks-walk-graph-built-once.md) | Her decks' walk graph is built once; each bot gets a copy | 2026-12-06 | accepted | — |
| [0011](0011-sprites.md) | Sprites: lit transparent cards after the sky and the sea | 2026-12-06 | revised by 0028 | — |
| [0012](0012-crowd-figures-by-size.md) | A crowd's figures drawn by how large they stand | 2026-12-06 | accepted | — |
| [0013](0013-settings-applied.md) | The settings do what they say | 2026-12-06 | revised by 0060, 0063 | — |
| [0014](0014-shipped-game-files.md) | A shipped game finds its files beside its executable | 2026-12-06 | accepted | revises 0003 (cache sources named by their path from the cache) |
| [0015](0015-a-crowds-tick.md) | A crowd's tick: the bots' work cut, never their thinking | 2026-12-06 | accepted | — |
| [0016](0016-dynamic-and-freed-meshes.md) | Meshes rewritten and freed, handles as slots; wetness per item | 2026-12-06 | revised by 0028, 0048, 0055, 0063 | — |
| [0017](0017-sea-held-off-in-her-hull.md) | The sea held off only inside her hull | 2026-12-06 | revised by 0066 | revises 0004 item 3 (the sea held off only inside her hull) |
| [0018](0018-a-frame-recorded-on-several-threads.md) | A frame's passes recorded on several threads | 2026-12-06 | revised by 0036, 0063 | — |
| [0019](0019-replays.md) | Replays recorded, listed and watched | 2026-12-06 | revised by 0062 | — |
| [0020](0020-the-soak.md) | The soak: bots-only matches played to their end and checked | 2026-12-06 | revised by 0059, 0060, 0080, 0084 | — |
| [0021](0021-the-sea-filtered-and-foaming-round-her.md) | The sea filtered as a rough surface, and foaming where it meets her | 2026-12-06 | superseded in part by 0033; revised by 0048 | — |
| [0022](0022-anti-aliasing.md) | Anti-aliasing after the tonemap, and specular anti-aliasing | 2026-12-06 | superseded in part by 0037 | — |
| [0023](0023-figures-carried-over-their-clips.md) | Figures carried over their clips | 2026-12-06 | accepted | — |
| [0024](0024-wreckage-afloat-on-the-drawn-sea.md) | Wreckage afloat on the drawn sea, on the sea's clock | 2026-12-06 | revised by 0033 | — |
| [0025](0025-her-lines-hang-and-stay-a-pixel-wide.md) | Her lines hang, and are drawn no thinner than a pixel | 2026-12-06 | accepted | — |
| [0026](0026-riveted-plate-drawn-over-her-paints.md) | Riveted plate drawn over her paints, in the fragment stage | 2026-12-06 | revised by 0038 | revises 0009 (the shell's plate tile) |
| [0027](0027-her-body-leaves-to-the-kit-what-it-draws.md) | Her body leaves to the kit what the kit draws | 2026-12-06 | accepted | — |
| [0028](0028-a-pass-for-what-is-seen-through.md) | A pass for what is seen through; her water as a refractive volume | 2026-12-06 | revised by 0055, 0077 | replaces 0016's opaque inner water; revises 0011 item 1 (sprites' place) |
| [0029](0029-what-hangs-aboard-swings-with-her.md) | What hangs aboard swings with her | 2026-12-06 | accepted | — |
| [0030](0030-swimmers-wakes-and-breath-in-the-cold.md) | Swimmers' wakes, their strokes' spray, and breath in the cold | 2026-12-06 | accepted | — |
| [0031](0031-the-berg-carved-and-its-ice-drawn.md) | The berg carved at load, and its ice drawn in the fragment stage | 2026-12-06 | superseded in part by 0049 | — |
| [0032](0032-braces-made-on-the-shirt-at-load.md) | A hand's braces made on his shirt as his figure is loaded | 2026-12-06 | accepted | — |
| [0033](0033-the-sea-summed-by-fft-in-three-cascades.md) | The sea summed by FFT in three cascades | 2026-12-06 | accepted | supersedes 0021's and 0024's Gerstner sea; drops 0021's gust noise |
| [0034](0034-her-panes-show-the-day-beyond-them.md) | Her panes show the day beyond them | 2026-12-06 | revised by 0045 | — |
| [0035](0035-the-air-and-its-fog.md) | The air and its fog | 2026-12-06 | revised by 0063, 0078 | — |
| [0036](0036-indirect-light-from-the-screen.md) | Indirect light from the screen | 2026-12-06 | revised by 0039, 0052, 0083 | replaces SSAO (0001 item 6, 0018) with GTAO; revises 0004 item 4 |
| [0037](0037-temporal-anti-aliasing-soft-shadows-and-the-post-stack.md) | Temporal anti-aliasing, soft shadows and the post stack | 2026-12-06 | accepted | supersedes 0022's FXAA as the default; revises 0002's exposure meter |
| [0038](0038-each-ship-wears-her-own-livery.md) | Each ship wears her own livery | 2026-12-06 | amended 2026-12-06; revised by 0065, 0066 | revises 0009 (a livery per ship); its amendment revises 0026's weathering far off |
| [0039](0039-people-lit-as-skin-hair-and-cloth.md) | People lit as skin, hair and cloth | 2026-12-06 | amended 2026-12-06 | its amendment revises 0036 item 7 (contact shadows' Bayer offset) |
| [0040](0040-a-crowds-frame-batched-with-less.md) | A crowd's frame batched with less | 2026-12-06 | revised by 0047, 0063 | — |
| [0041](0041-her-stern-rounded-and-her-rudder-a-blade.md) | Her stern rounded in plan, her rudder a blade | 2026-12-06 | accepted | — |
| [0042](0042-the-night-she-sank-on.md) | The night she sank on | 2026-12-06 | amended 2026-12-07 | — |
| [0043](0043-her-houses-dressed-on-her-open-decks.md) | Her houses dressed on her open decks | 2026-12-06 | revised by 0065 | — |
| [0044](0044-a-crowds-frame-made-ahead-of-the-match.md) | A crowd's frame made ahead of the match | 2026-12-07 | amended 2026-12-07; revised by 0086 | its amendment cuts 0007's bots' pool to half the threads |
| [0045](0045-the-day-in-her-rooms-through-their-openings.md) | The day in her rooms through their openings | 2026-12-07 | amended 2026-12-07; revised by 0072 | drops the pane spots 0034 kept; revises 0004 items 1 and 4 (room radiosity) |
| [0046](0046-her-working-spaces-stowed.md) | Her working spaces stowed | 2026-12-07 | accepted | — |
| [0047](0047-a-pass-drawn-in-few-commands.md) | A pass drawn in few commands: the mesh pool and multi-draws | 2026-12-07 | revised by 0063 | reverses 0040's "not done" on multi-draw indirect |
| [0048](0048-where-the-sea-meets-her.md) | Where the sea meets her | 2026-12-07 | accepted | replaces 0021's hull contact foam and 0016's sea-wet band |
| [0049](0049-ice-lit-through-glazed-and-seen-under-the-sea.md) | Ice lit through, glazed, sparkling, and seen under the sea | 2026-12-07 | amended 2026-12-07 | supersedes 0031's ice shading |
| [0050](0050-the-gpus-time-pass-by-pass.md) | The GPU's time, pass by pass | 2026-12-07 | revised by 0063 | — |
| [0051](0051-levels-of-detail-and-a-depth-chain.md) | Levels of detail, and a depth chain for the shadows | 2026-12-07 | revised by 0063, 0085 | — |
| [0052](0052-what-a-replay-showed-wrong-in-her-rooms.md) | What a replay showed wrong in her rooms | 2026-12-07 | accepted | revises 0036 (SSR fade, the contact lamp near the eye) |
| [0053](0053-shaders-compiled-by-dxc.md) | Her shaders compiled by DXC, shipped beside the game | 2026-12-07 | amended 2026-12-09 | — |
| [0054](0054-the-eye-held-out-of-her-solids.md) | The eye held out of her solids: one geometry, a ratchet and a check each tick | 2026-12-08 | revised by 0079 | — |
| [0055](0055-her-water-drawn-as-it-flows.md) | Her water drawn as it flows: a flow map, the sim's currents and pours that land | 2026-12-09 | revised by 0077 | replaces 0028's (and 0016's) opaque pours; revises 0028 item 2's order |
| [0055](0055-tab-frees-the-eye-only-from-no-seat-of-ones-own.md) | Tab frees the eye only when there is no dry seat of one's own | 2026-12-09 | accepted | — |
| [0056](0056-every-match-played-for-survival.md) | Every match played for survival | 2026-12-09 | revised by 0081 | drops the battle royale goal (from the port, no ADR) and 0006's goal field; revises 0001 item 4 in part |
| [0057](0057-a-replay-checks-itself-as-it-plays.md) | A replay checks itself as it plays | 2026-12-09 | accepted | revises 0019 (format 2) |
| [0058](0058-crash-reports-logs-and-the-dev-build.md) | Crash reports, logs and the dev build | 2026-12-09 | revised by 0074 | — |
| [0059](0059-the-bots-answers-are-ours.md) | The bots' answers are ours; the sim's rules stay the reference's | 2026-12-09 | accepted | revises 0020 (stuck bots no longer kept; the soak's digest baseline and replay check) |
| [0060](0060-the-client-in-parts-and-off-the-window.md) | The client in parts, and its slow work off the window: her drawing prepared on a task, her shapes warmed, the game heard from its start | 2026-12-09 | revised by 0063, 0067, 0084, 0090 | revises 0008 (the output and kit the process's), 0013 (view kick, exclusive fullscreen, the preset's bloom and clouds), 0020 (the game warms her shapes) |
| [0061](0061-shaders-put-together-by-their-imports.md) | Her shaders put together by their imports | 2026-12-09 | revised by 0066 | — |
| [0062](0062-a-crowds-replay-kept-its-log-in-runs.md) | A crowd's replay kept; its log in runs | 2026-12-09 | accepted | revises 0019 (a crowd's match saved; replay format 3) |
| [0063](0063-the-renderer-told-what-to-do.md) | The renderer told what to do: its config, its pool, its scale and its dear parts | 2026-12-09 | revised by 0066 | revises 0016 (handles with generations), 0018, 0047, 0050 and 0051 (their `SHOAL_*` switches read by the caller), 0035 (the fog without its volume), 0040 (more lists kept), 0013 and 0060 (the render scale, the fog's volume and water's reflections switched by the preset) |
| [0064](0064-the-asset-cache-apart-from-the-renderer.md) | The asset cache apart from the renderer: `shoal_mesh`, upload behind a feature, the layouts in the header | 2026-12-09 | accepted | revises 0003 (vertex types from `shoal_mesh`, threads from `shoal_jobs`) |
| [0065](0065-each-ships-own-looks-in-a-data-file.md) | Each ship's own looks in a data file (`game/drawing/data/ships.json`), every ship of `data/ships` with an entry | 2026-12-09 | accepted | revises 0038 (its schemes read from the file, not matched by name in code) and 0043 (BENCHED, the file's `benches`) |
| [0066](0066-the-games-looks-behind-a-material-extension.md) | The game's looks behind a material extension (her livery moved to the client); the sea's dry boxes and the hull afloat named as Shoal's | 2026-12-09 | accepted | revises 0038 (the livery the game's, its block apart from the material's uniform), 0061 (a file the caller's extension replaces), 0063 (`RendererConfig::material_extension`), 0017 (`DryHold` named `DryBox`) |
| [0067](0067-what-her-bots-wait-on-as-she-parts-warmed-and-shared.md) | What her bots wait on as she parts, warmed and shared: her pieces' walk-graph prototypes warmed, a cell map's finds shared by maps alike | 2026-12-09 | revised by 0084 | revises 0060 (the tick after she parts no longer stalls) |
| [0068](0068-her-fittings-wear-baked-from-their-shapes.md) | Her fittings' wear baked from their shapes: one atlas of occlusion, edge wear and grime, a second UV set, a baked map a material may carry | 2026-12-10 | accepted | revises 0001 item 7 (a map made here, not the port's) |
| [0069](0069-the-panellings-figure-kept-a-set-packed-here.md) | The panelling's figure kept: a set packed here from its scan (`tools/pack_textures.py`); no set fetched larger | 2026-12-10 | accepted | revises 0001 item 7 (a set packed here, not the port's packing) |
| [0070](0070-one-gpu-process-held-by-a-lock.md) | One GPU process at a time, held by a lock a dev build takes before its window (exit 3 if held) | 2026-12-10 | accepted | — |
| [0071](0071-each-crates-test-files-one-binary.md) | Each crate's test files one binary: `sim`'s and `drawing`'s `tests/all.rs`, the files where they were, a test that no file is left out | 2026-12-10 | accepted | revises 0059 (its rewrite command: `--test all -- whole_matches:: …`) |
| [0072](0072-a-rooms-light-kept-to-its-own-deck.md) | A room's light kept to its own deck: a point in the room whose floor it stands over, a box stopped at the deck over it | 2026-12-10 | accepted | revises 0045 (a face's room, its box's top) |
| [0073](0073-her-lamps-fade-in-as-the-eye-nears-them.md) | Her lamps fade in as the eye nears them (`ship_lamps::faded`), and light further: 96 lamps within 40 m, those behind the eye counted further in a line | 2026-12-10 | accepted | — |
| [0074](0074-the-match-plays-on-when-the-window-loses-its-focus.md) | The match plays on when the window loses its focus: the seat lets go of its keys, the pointer taken again as the focus comes back (`Game::focus`) | 2026-12-10 | accepted | revises 0058 (item 7: focus lost no longer pauses) |
| [0075](0075-what-is-not-rust-linted-and-silenced-lints-say-why.md) | What is not Rust linted by one script (`tools/lint.py`: ruff, typos, actionlint, shellcheck, PSScriptAnalyzer, lychee, the layers, cargo-machete); a silenced lint says why (`#[expect(…, reason)]`); the docs build with no warning | 2026-12-10 | accepted | — |
| [0076](0076-each-kind-of-bonus-drawn-as-a-model-of-its-own.md) | Each kind of bonus drawn as a model of its own (`bonus_ICON` in `assets/models/bonuses.glb`), its painted pieces in its kind's mark; models made here built by `tools/models/NAME.py` into `art/models` | 2026-12-10 | accepted | — |
| [0077](0077-her-waters-edges.md) | Her water's edges: thinned to nothing where it meets her (a scum line, not a plate), its sheet run to its waterline, a pour cut to its room, what stands in it kept out of its blur, ripples in groups | 2026-12-10 | accepted | revises 0028 item 4 (its edge, its ripples, its murk) and 0055 (a pour's room) |
| [0078](0078-the-clouds-stood-up-and-walked-through.md) | The clouds stood up and walked through: the layer's cover as cumulus in a 900 m slab (`cloud_volume`), walked in an 800×450 view of their own by the air step and read by the sky; the mirrors keep the flat layer | 2026-12-10 | accepted | revises 0035 (item 4: the sky's clouds no longer the 2.5D layer) |
| [0079](0079-the-eye-ducks-under-what-is-low-over-it.md) | The eye ducks under what is low over it: one rule in the sim (`EyeRoom::eye_height`), a crawler's eye at `CRAWL_EYE`, the view easing it in time and never over it | 2026-12-10 | accepted | revises 0054 (item 3: crawl spaces held too; the check and the ratchet test the ducked eye, its list empty) |
| [0080](0080-the-soaks-ticks-timed-by-what-their-thread-ran.md) | The soak's ticks timed by what their thread ran (`Ran` in `soak.rs`: the thread's cycles on Windows, the wall elsewhere); a swimmer's edge asked whether it is a way out before the wall across the swim to it (`Surfaces::first_way_out`) | 2026-12-10 | accepted | revises 0020 (tick times: what the thread ran, not the wall) |
| [0081](0081-a-sparring-bots-shove-checked-as-the-sim-throws-it.md) | A sparring bot's shove checked as the sim throws it: its look held through the windup, every way in the autoaim's cone probed, further down a deck that pulls, none past the stand limit | 2026-12-10 | accepted | revises 0056 (how a bot spars: the line to the seat it saw was not the shove the sim threw) |
| [0082](0082-her-decks-floors-read-once-for-the-bots-floor-ways.md) | Her decks' floors read once for the bots' floor ways: per deck a bitmap of the squares a body plainly stands on (`ai::FloorPlan`), read off her layout and never again, what moves asked at each square; the search's rounding by a cast, its open squares a heap of whole numbers | 2026-12-10 | accepted | — |
| [0083](0083-a-bounce-ray-brings-back-no-more-than-a-lit-wall.md) | A bounce ray brings back no more than a lit wall: `GI_BRIGHTEST` (four times white) caps what one ray of the screen's bounce (ADR 0036) reads, so a lamp's glass no longer blotches the wall, planks and boats round it at night | 2026-12-10 | accepted | revises 0036 (what one ray of the bounce may bring back) |
| [0084](0084-a-frames-first-readers-shared-whole-read-ahead-the-soak-warmed.md) | A frame's first readers: a copy shares its lists whole (`SpatialIndex`, the walk graph), one map of her cells per piece and frame, a chain that looks only where the point is, her cells read ahead and brief frames met by the warmer, the soak warmed as the game is (`--cold`), a stock let go of with its match | 2026-12-11 | revised by 0087 | revises 0020 (the soak builds her shapes ahead; its replay stays cold), 0060 (the warmer reads each tick of a stride she changes in; a stock let go of), 0067 (her cells primed in the warmer, faster column lookups: both done) |
| [0085](0085-a-meshs-levels-made-off-the-windows-thread.md) | A mesh's levels made off the window's thread: `MeshLevels::of` makes them anywhere and `add_mesh_parts_made` only uploads, so her pieces' bodies (made where they are cut) and the gash's rents (a task each) no longer stall the frames they go up in: the Titanic's first two seconds at 15–20 fps and the 160 ms frame at her strike are gone; since, the berg's levels, a piece's freeing and a rent's shaping too | 2026-12-11 | accepted | revises 0051 (item 1: levels made when a mesh is added, or before it) |
| [0086](0086-the-frames-pool-on-the-threads-the-bots-leave.md) | The frame's pool on the threads the bots' leaves: half the hardware threads each, so a crowd's culling no longer stalls a time slice behind a bot's thread (its worst frames 29–53 ms to 25–30 ms) | 2026-12-11 | accepted | revises 0044 (the frame's pool: no longer a thread a core) |
| [0087](0087-on-end-a-refuge-weighs-few-zones-a-landing-found-down-its-column.md) | On end, a bot reads less for the same answers: a refuge keeps the poses it looked at and marks down only a zone that could be it (`WalkGraph::lowest_under`), a landing is found down its column of levels (`LevelColumns`, `Surfaces::highest_scanned` the plain answer), wet platforms read by height alone, her deck areas summed once | 2026-12-11 | accepted | revises 0084 (a think on end and a swimmer's search, its "Not done": done) |
| [0088](0088-her-sinking-chosen-with-its-bakes-side-by-side.md) | Her sinking chosen with its bakes side by side: the game hosts the must-sink rule's bakes on up to four threads (`bots::bake`), the choice the same to the byte, so the Titanic's match is made 1.1 s sooner; and baked ahead of Play while the menu or the results show (`Effect::BakeAhead`), the match sharing it | 2026-12-11 | accepted | — |
| [0090](0090-the-first-ship-prepared-as-the-window-is-made.md) | The first ship prepared as the window is made: the flow made before the window, her drawing's CPU half begun there (`Her::prepare_ahead`, the Titanic shown a second sooner), and one fleet, the menu's ships the flow's kept ones, so a ship's file is read once | 2026-12-11 | accepted | revises 0060 (her drawing's task begun before there is a renderer; the flow made before the window) |
