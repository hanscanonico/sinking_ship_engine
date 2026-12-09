# Porting the presentation: seven packages

Status: carried out (2026-12-06 to 2026-12-09): the game plays on the ported presentation.
Some classes were folded into others or left out, so search `game/` for one before porting it;
what the game still lacks is in the README's "Not yet". Kept for its conventions below.

The Unity version's `Assets/Game` (218 files, 70 700 lines) turns the sim into a picture and a
game: her meshes generated from her `ShipLayout` (D6), her fittings, lamps, water, the
people on her, the eye, and the shell round a match. Most of it is pure C#: 150 of the files
touch no Unity API at all. It ports like the sim, body for body, into two crates:

- **`game/drawing`** — engine-free (depends on `sim` and `glam`, never on `shoal/*`): every
  pure file. What it makes is data: `MeshBuilder`'s painted meshes, plans (lamps, pours,
  gashes, cues), poses. Unit tests here, from `Assets/Tests/EditMode` (113 files).
- **`game/client`** — the glue to Shoal: what in Unity was a `MonoBehaviour`, a `Material`,
  a `Light`, an `AudioSource` or a menu. Ported for what it does, not line for line.

## Conventions (read before porting a file)

- **Axes: none.** The sim is right-handed, x to her bow, y up, z to starboard; so is Shoal.
  Unity's `Axes` mirrored x and z; here a sim `Vec3` is a `glam::Vec3` as it is
  (`axes.rs` keeps the names `point`, `to_sim`, `rotation`, `ahead` as identities and
  conversions to f32, so ported calls read the same).
- **Winding:** Unity's front faces are clockwise in a left-handed frame; after the mirror
  that is the same face as counter-clockwise here. `MeshBuilder` works out every winding
  from the face's facing vector, so callers never change; its emitters wind CCW.
- **UVs:** Unity's v runs up, wgpu's down. Paint UVs are metres on a tiling texture and
  stay as they are; anything that draws text or a picture (`Lettering`, `SignFont`,
  `BadgeRaster`, `RoomScreen`) flips v.
- **Paints:** `ShipDrawing.Paints` slots stay numbers; the client maps each to a Shoal
  `MaterialHandle` (from the baked art, ADR 0003).
- **Layers:** Unity's rendering layers map to `LAYER_OPEN_AIR`, `LAYER_INSIDE`; the sea's
  excluder copies become `LAYER_NO_SEA` on the indoor builder's items (ADR 0004), so no
  excluder meshes are made and `MeshBuilder` has no excluder at all.
- **Meshes:** `MeshBuilder::to_chunks` cuts her into stretches; each stretch is uploaded with
  `Renderer::add_mesh_parts`, one vertex and index buffer with a handle per paint.
- **Lights:** a Unity `Light` becomes a `LocalLight` in candela (ADR 0002) with a
  `LightShadow` frame from her pose; the HDRP volume becomes `Lighting`; `EyeReflection`
  becomes `RoomProbe`.
- **Threads:** `DrawingWork`/`DrawingAhead`/`FittingsAhead` run their parts as
  `shoal_jobs::Task`s (detached work read when done, across frames) in `game/client`; the
  pure work they run lives in `game/drawing`, which takes any inner fan-out as a generic
  `Fn(usize)` spreader so it stays engine-free.
- **Tests:** a C# EditMode test of a pure file is ported with it; one of glue is rewritten
  as a headless `capture` check in `game/client` when it guarded a look.

## The packages

| Package | Files | C# lines | Needs from the sim |
|---|---:|---:|---|
| C0 Foundation | 16 | 3 640 | `ShipLayout` (ported) |
| C1 Hull and rooms | 28 | 8 359 | P1 `ShipStructure`, `CellMap`, `HullSection`; P2 `PieceStructure` |
| C2 Fittings | 35 | 13 133 | layout; C0, C1's `ShipDrawing.BodyFrame` |
| C3 Light and weather | 20 | 4 745 | layout; P2 `SinkSchedule` (lamps going out) |
| C4 Water and sinking FX | 27 | 11 037 | P1, P2 (flooding, bake, timeline) |
| C5 People and the eye | 25 | 5 944 | P3 `ShipPose`, P4 `PlayerState`, `MatchSim` |
| C6 Shell, HUD and sound | 53 | 19 837 | everything; `shoal_ui`, `shoal_audio` |

Skipped this week (no online play, ADR 0001): `OnlineSession`, `OnlineLink`, `OnlineMenu`,
`OnlineAutoplay`, `OnlineSettings`. `Editor/` is Unity authoring: not ported.

**C0 Foundation** — `Axes, MeshBuilder, MeshBatch, MeshShare, MeshNode, ShipPaint, Finish,
Lining, ModelKit, PropModels, FigureKit, DrawingWork, DrawingAhead, FittingsAhead,
LoadClock, Cover`. `MeshBuilder` first: everyone builds on it. `ModelKit`/`PropModels`/
`FigureKit` place baked glTF art (`shoal_asset`) and live in the client.

**C1 Hull and rooms** — `HullShape, HullDrawing, ShipDrawing, Eaves, Cornices, HouseTrim,
Bodywork, DeckheadBeams, ShellLining, RoomWalls, RoomSides, RoomLining, RoomSpace,
RoomKinds, RoomKind, CellShapes, EndDeck, FrontMask, SkirtHang, HeadKnee, Neighbourhood,
DeckLids, WaistLids, RailingRemains, Lettering, SignFont, RoomText, StairFittings`.
Order: HullShape → HullDrawing → ShipDrawing (Body, Platform, Inside) → rooms → trim.

**C2 Fittings** — `Fittings` and its 20 `*Fittings`, `RoomFurniture, DeckFurniture,
FurnitureKind, SailRig, SteamLines, SternGear, Machinery, MachineryPlanner, Furnaces,
FunnelDressing, EngineGratings, HullGear, HungBoats, BoatSwing`.

**C3 Light and weather** — `ShipLamps, LampPlaces, DeckLightPlaces, DeckLights, LampSwing,
LitPanes, WindowDaylight, LightSwitch, SkyClock, Dusk, TimeOfDay, GraphicsLook,
GraphicsQuality, EyeReflection, EyeFill, FurnaceFires, HullWetness, WetHull, WetDecks,
DeckWetness`.

**C4 Water and sinking FX** — `InnerWater, InnerPours, PourPlan, CellSlosh, SeaPlanner,
GashFx, GashPlanner, GashRents, IcebergPlanner, Iceberg, SinkingFx, CuePlanner, FxCue,
FxPieces, CollapsePlanner, FailurePlanner, DeckDebris, DeckWreck, Flotsam, BrokenGlass,
BrawlMarks, LensDrops, SwimVeil, EyeWater, DrawnApart, PocketPlan, BakeHold`.

**C5 People and the eye** — `SeatFigure, SeatFigures, FigureLook, FigureMoves, FigureMove,
ArmPoses, ArmPose, ArmMove, ArmsJob, FirstPersonArms, PoseParts, SeatCharge, ChargeLook,
SeatMarks, ViewCameras, FreeCamera, ObserverCamera, ViewKick, EyeHold, BodyRun, GhostWalk,
LooseView, CorrectionSmoother, FarCull, CellOverlay`. Figures are baked (ADR 0003: skins,
clips, morphs, tint slots); `FigureLook` drives the tints and face morphs.

**C6 Shell, HUD and sound** — `MatchLoop, MatchView, StructureView, PlayDriver,
LocalInputSource, KeyBindings, KeyInput, PadButton, PadFamily, InputPrompts`, the menus
(`MainMenu, SettingsMenu, PauseMenu, ReplaysMenu, CreditsMenu, CreditsText`), the HUD
(`MatchHud, HudText, DialText, FeedText, MenuText, KnockoutFeed, ResultsText,
MatchResults, BonusIcons, BonusSeeker, BadgeRaster, BadgePen, CodePicker, CodeSlots,
Language, PoCatalog, UiWords, RoomScreen`), sound (`MatchAudio, SoundBank, SoundKit,
AudioCue, AmbienceMix, MusicPlayer, UiSounds`), and the session (`GameSettings,
SessionTally, SessionPoints, NextMatch, ReplayStore, ReplayPlate, ReplayEyes,
MatchArguments, BotsAhead, BenchRun, CaptureRun, CaptureStations`). `game/sound` and the
`shoal_ui` demo already hold first versions of the sound and the HUD.

## Order

C0 starts at once. C1, C2 and C3 start when P1 and P2's structure and schedule land; C4
after P2's bake; C5 after P4; C6 assembles the game as they land, with `BenchRun` and
`CaptureRun` the source of the README's benchmark table and the release's screenshots.
