# Porting the rest of the sim: five work packages

Every file of the C# sim but `Net/` now has a Rust module in `game/sim/src` with its types,
fields and signatures, and `todo!()` bodies (1134 of them, in 137 modules). The data
loaders (`data/*_loaders.rs`), the classes' file loads (`load_default`, `MatchRules::load`,
`BotProfile::for_tier`, `PropKinds`, `Fleet`), `ShapeStock` and the trivial constructors
are ported; `tests/data_loaders.rs` loads every file of `data/`.

The rest splits into five packages of about 10 000 C# lines each, cut along the sim's
domains so that each mostly calls into its own files. Read `docs/porting.md` and
`docs/sim-architecture.md` before starting; port bodies, not designs.

| Package | Domain | C# lines | `todo!()` | Modules |
|---|---|---:|---:|---:|
| P1 Flooding | the stepper and the physics of one hull | 11 021 | 232 | 31 |
| P2 Sinking over time | the bake, the timeline, the schedule, the config | 10 424 | 228 | 19 |
| P3 The deck | poses, surfaces, faces, pieces, bodies against the deck | 9 830 | 260 | 32 |
| P4 The match | the sim, its state, snapshots, replays | 10 742 | 230 | 30 |
| P5 The bots | walk graphs and the bot's brain | 10 446 | 184 | 25 |

(C# lines are the whole C# file, docs included; `todo!()` counts bodies.)

## Rules for every package

- Keep the signatures. If one must change (a `&self` that has to be `&mut self`, an owned
  return), change every caller in the same commit and say so in its message; if it crosses
  packages, keep the change minimal and tell the lead.
- Port each file's C# tests with it (`porting.md`, "Layout"). A C# `*Goldens.cs` file is
  data: move it to `game/sim/tests/golden/<name>.txt` (or a Rust table under `tests/`)
  unchanged, by a script, never by hand.
- Test helpers: `TestData.cs` and its friends (`Sims`, `HeldPose`, `BoxBarge`, `Flooding`,
  `ShipWalks`, `GoldenText`, `SnapshotText`) go to `game/sim/tests/common/`, each package's
  in a file of its own (`common/sinking.rs`, `common/deck.rs`, …) with one `pub mod` line in
  `common/mod.rs`, so packages do not collide. The first package that needs a helper ports it.
- A class's `Problems()` (validation) belongs to the package that owns the class.
- Already ported with their files: DataNumbersTests, ExactMathTests, JsonTests,
  MathsTests, SimRngTests, TicksTests, and the loader cases of ShipDataTests,
  SinkDataTests, PropKindsTests, BotProfileTests and BonusRulesTests
  (`tests/data_loaders.rs`).
- Tests that touch `Net/` types (ContactWatchTests, SnapshotFieldsTests, QuickGamesTests in
  part) are ported without those cases. Net-only tests are skipped: HandshakeTests,
  HostTests, LoopbackTests, PredictionTests, RoomFixtures, RoomLogTests, RoomsTests,
  SecureDrawsTests, ServerLoopTests, ServerRulesTests, TimelineStreamTests,
  UntrustedPeersTests, WebSocketTransportTests, WireCodecTests.

## P1 Flooding — the physics of one hull

**Modules** (C# lines): `sinking/sink_stepper.rs` 1668, `sinking/ship_motion.rs` 1277,
`sinking/flood_watch.rs` 1158, `sinking/tilted_box.rs` 713, `sinking/ship_structure.rs` 654,
`sinking/sink_air.rs` 610, `sinking/hydrostatics.rs` 527, `sinking/sink_failures.rs` 491,
`sinking/cell_map.rs` 419, `sinking/ship_power.rs` 336, `sinking/shipped_water.rs` 298,
`sinking/level_hull.rs` 293, `sinking/sea_physics.rs` 271, `sinking/hull_girder.rs` 265,
`sinking/ship_opening.rs` 202, `sinking/seabed.rs` 195, `sinking/attitude.rs` 176,
`sinking/linear_system.rs` 147, `sinking/sink_openings.rs` 143, `sinking/ship_fitting.rs` 142,
`sinking/flood_state.rs` 140, `sinking/flood_cell.rs` 131, `sinking/funnel_stays.rs` 123,
`sinking/opening_flow.rs` 118, `sinking/iceberg_hit.rs` 111, `sinking/hull_section.rs` 90,
`sinking/ship_wall.rs` 84, `sinking/watched_stepper.rs` 71, `sinking/hit_damage.rs` 67,
`sinking/girder_strength.rs` 57, `sinking/mass_item.rs` 44.

**C# tests**: LinearSystemTests, LinearSystemGoldenTests (+LinearSystemGoldens),
TiltedBoxGoldenTests (+TiltedBoxGoldens), HydrostaticsTests, HalfBreadthTests,
SectionAtTests, CellMapTests, CellsUnderTests, ShipStructureTests, ShipStructureLintTests,
ShipDataTests' structure goldens (+ShipStructureGoldens), ShippedWaterTests, AirTests,
SqueezesTests (stepper cases), StabilityTests, FloodStepperTests, FloodStep*Tests (Bounds,
Shipped, Sill), FloodTiny*Tests, FloodOverCapacityTests, FloodFullWellTests,
FloodReleasedTests, FloodInvariantsTests, FalseHeadTests, WaterOverAFullCellTests,
SinkStepperGoldenTests (+SinkStepperGoldens), SinkingPhysicsGoldenTests
(+SinkingPhysicsGoldens), the per-ship flooding tests (Barque, Ferry, Freighter, Steamer,
Trawler, Tug), TitanicLeakageTests, TitanicWholeCellsTests, WrecksTests (+WreckHull),
ShipCheckTests, SinkDataTests' sea case. Helpers: BoxBarge, Flooding.
**Fixtures**: `fixtures/ships`, `fixtures/wrecks`, `fixtures/sinking/hits`.

**Needs**: nothing from the other packages — its tests run from the first day (the
structures load already). Failures/Girder/Breaking cases that go through a bake run once
P2's `SinkBake` lands.

**Order**: LinearSystem, TiltedBox, LevelHull, Hydrostatics, CellMap (goldens first) →
FloodState, OpeningFlow, SinkOpenings, ShippedWater, SinkAir → SinkStepper (+goldens) →
ShipMotion, Attitude, Seabed, HullGirder → SinkFailures, ShipPower, FunnelStays →
FloodWatch, WatchedStepper and the invariant tests → `Problems()` of the structure classes.

## P2 Sinking over time — bake, timeline, schedule, config

**Modules**: `sinking/sink_timeline.rs` 1721, `sink_schedule.rs` 1489, `sinking/must_sink.rs`
1203, `sinking/sink_bake.rs` 897, `sinking/bake_piece.rs` 846, `currents.rs` 672,
`match_config.rs` 620, `sinking/water_fronts.rs` 505, `sinking/piece_structure.rs` 415,
`sinking/hull_break.rs` 392, `sinking/hit_mapper.rs` 338, `sinking/outcome_classifier.rs` 254,
`sink_scenario.rs` 229, `funnel_rest.rs` 211, `sinking/sink_pacing.rs` 160, `funnel_fall.rs`
151, `air_vents.rs` 147, `sinking/hit_bands.rs` 94, `sink_event.rs` 80. Also the `Describe`
impls of the data classes (`match_config.rs`, "Reflection" in sim-architecture.md).

**C# tests**: SinkPacingTests, SinkEventsTests, SinkScheduleTests, SharedPosesTests,
FateLineTests, IcebergHitTests, MustSinkTests, FloodBakeTests, SinkTimelineTests,
SideBySideBakesTests, SinkBakeGoldenTests (+SinkBakeGoldens), SinkScheduleGoldenTests
(+SinkScheduleGoldens), WaterFrontsTests, OutcomeClassifierTests, BreakingTests,
PiecesCutTests, FailuresTests, GirderTests, BoatsUselessTests, LampCrossingsTests,
TitanicNightTests, TitanicBritannicTests, TitanicOlympicTests (+TitanicSisters),
CurrentsTests, MatchConfigTests, SinkDataTests' scenario cases, HeldPose (helper).
**Fixtures**: `fixtures/sinking/*`, `fixtures/ships/titanic_*`, `fixtures/pinned_seeds.json`.

**Needs**: P1 for every bake (SinkStepper, SinkFailures, ShipMotion); P3's `ShipPose` for
poses (P3 ports it first). Before those land: SinkPacing, SinkScenario, SinkEvent,
SinkTimeline's bytes, HitMapper, the authored-keyframe schedule, MatchConfig's plumbing.
SinkScheduleGoldenTests and CurrentsTests need P3's Surfaces.

**Order**: SinkPacing, SinkScenario, SinkEvent, MatchConfig (lazies, `Describe`, hash) →
SinkTimeline → authored SinkSchedule (keyframes, events) → HitMapper, MustSink, SinkBake,
BakePiece (+goldens, with P1) → PieceStructure, HullBreak, OutcomeClassifier, WaterFronts →
the physical SinkSchedule (+goldens) → FunnelFall, FunnelRest, AirVents, Currents.

## P3 The deck — poses, surfaces, faces, pieces, bodies

**Modules**: `surfaces.rs` 1785, `brawl_rules.rs` 849, `pieces.rs` 687, `faces.rs` 663,
`spatial_index.rs` 462, `ship_pose.rs` 459, `obstacle_contacts.rs` 420, `ship_layout.rs` 397,
`still_points.rs` 382, `prop_stands.rs` 346, `shape_warmer.rs` 341, `plane_shapes.rs` 282,
`fallen_funnels.rs` 279, `grab_reach.rs` 272, `door_leaves.rs` 263, `shape_stock.rs` 248
(`share`, `deck_of` only), `rail_contacts.rs` 226, `shove_resolver.rs` 225, `body_water.rs`
154, `prop_kind.rs` 146, `room_index.rs` 123, `ship_room.rs` 114, `floor_clearances.rs` 112,
`body_hold.rs` 99, `ship_prop.rs` 98, `ship_ramp.rs` 84, `ship_platform.rs` 79,
`swim_meters.rs` 76, `body_headroom.rs` 56, `ship_blocker.rs` 55, `ship_railing.rs` 25,
`ship_ladder.rs` 23.

**C# tests**: SpatialIndexTests, SurfacesTests, SurfacesGoldenTests (+SurfacesGoldens),
FacesTests, FacesGoldenTests (+FacesGoldens), ShoveResolverGoldenTests
(+ShoveResolverGoldens), ShapeStockTests, StillPointsTests, RoomIndexTests,
FloorClearancesTests, PropStandsTests, PropWallsTests, FallenFunnelsTests,
FunnelProppedTests, BlockersTests, RailingsTests, StairRailingsTests, DeckSeamsTests,
DeckSlabEdgesTests, SlopeTests, LaddersHugHullTests, OpenedPlaceTests, ShipPartsTests,
ShipLayoutLintTests, PropKindsTests' problem cases, ShipDataTests' remaining cases, the
Titanic deck tests (AftSheer, DockingBridge, Flights, ForecastleHead, Hatches, HoleRails,
Ladders, LowHull, OpenDecks, Saloons, ShellTop, Spaces, StairHeads, StairHoles, Static,
StowedBoats; +TitanicScale), TrawlerSpacesTests.

**Needs**: nothing to start: Surfaces, Faces and Shove goldens need only layouts, the
rules and poses, all in P3. Pieces' cut-hull cases need P2's PieceStructure. **Port
`ShipPose` first and merge it early**: P2, P4 and P5 all build on it, then Surfaces.

**Order**: ShipPose → SpatialIndex, PlaneShapes, FloorClearances, DoorLeaves, PropStands,
FallenFunnels → Surfaces (+goldens; merge) → RailContacts, ObstacleContacts, ShoveResolver
(+goldens), GrabReach, Body* and SwimMeters → RoomIndex, StillPoints, Faces (+goldens),
Pieces, ShapeStock's share/deck_of, ShapeWarmer → data `Problems()` (ShipLayout, ShipProp,
PropKind, BrawlRules).

## P4 The match — sim, state, snapshots, replays

**Modules**: `match_sim.rs` 1621, `movement.rs` 1596, `hazards.rs` 1536,
`match_transcript.rs` 560, `match_choices.rs` 529, `sim_event.rs` 473, `player_state.rs` 403,
`falls.rs` 348, `match_state.rs` 329, `seat_rules.rs` 273, `prop_state.rs` 266,
`snapshot_digest.rs` 258, `input_log.rs` 231, `bonus_kind.rs` 227, `snapshot_field.rs` 222,
`match_stats.rs` 208, `replay_timeline.rs` 202, `match_verdict.rs` 194, `replay_file.rs` 170,
`bonus_rules.rs` 149, `match_jump.rs` 144, `bonus_plan.rs` 122, `match_rules.rs` 119
(`Problems`), `replay_listing.rs` 117, `spectate_order.rs` 101, `replay_clock.rs` 95,
`match_runner.rs` 95, `replay_names.rs` 88, `bonus_state.rs` 46, `replay_input_source.rs` 20.

**C# tests**: SnapshotFieldsTests, InputFrameTests, InputLogTests, ReplayClockTests,
ReplayFileTests, ReplayListingTests, ReplayNamesTests, ReplayTimelineTests,
MatchStatsTests, SeatRulesTests, BonusPlanTests, BonusRulesTests, MatchChoicesTests,
MovementTests, MovementGoldenTests (+MovementGoldens), MatchSimGoldenTests
(+MatchSimGoldens), WetMatchGoldenTests (+WetMatchGoldens), MatchEndTests,
MatchJumpTests, SpectateTests, BodiesTests, ShoveTests, GrabTests, BraceTests, ChargeTests,
JumpTests, HighJumpTests, HitstopTests, StaminaTests, BreathTests, CrawlTests, WadingTests,
SwimmingTests, WetGripTests, SteadyTests, StrongArmsTests, SureFootingTests,
DoubleLifeTests, EliminationTests, SurvivalTests, PropsTests, FurnitureTests,
RestingPropsTests, FloatingCratesTests, CargoMomentumTests, LifebuoysTests, FallsTests,
FunnelStrikeTests, RailingDamageTests, WatertightDoorsTests, AwashDeckEdgeTests,
TitanicCollisionBulkheadTests, BonusSeaTests, BonusSpotsTests, BonusTakingTests,
ContactWatchTests, QuickGamesTests, IntentsTests, and **the whole-match goldens**:
DeterminismTests (`golden/golden_1701_8.txt`), BattleRoyaleDigestsTests
(`golden/battle_royale.txt`), SurvivalTranscriptTests (`golden/survival_1_8.txt`).
Helpers: Sims, Snapshots, SnapshotText, GoldenText, Goldens, Parallel. The CLI's
`MatchArgs`/`RunMatch` (`sim/Match/`, used by three tests) are ported here as test helpers
or a small module, as the lead decides.

**Needs**: P3 (Surfaces, Faces, Pieces, ShipPose) and P2 (MatchConfig, a calm or authored
SinkSchedule) for everything that steps a match. Before those: SnapshotField,
SnapshotDigest, the state records, SimEvent, InputLog, the replay files, names and clock,
SeatRules, BonusPlan, MatchStats, MatchVerdict.

**Whole-match goldens come last**: golden_1701_8, battle_royale and survival_1_8 are matches
of bots on sinking ships, so they need every package (P1–P5) merged. They are the
acceptance test of the port.

**Order**: snapshots and records (+SnapshotFieldsTests) → InputLog, replay files →
Movement (+goldens, with P3) → Hazards, Falls → MatchSim, MatchRunner, MatchTranscript
(+MatchSim and WetMatch goldens on calm and authored scenarios) → the feature tests →
MatchChoices, MatchJump, ReplayTimeline → the three whole-match goldens.

## P5 The bots — walk graphs and the brain

**Modules**: `ai/walk_graph.rs` 1720, `ai/bot_brain.rs` 1490, `ai/bot_floor_way.rs` 878,
`ai/bot_profile.rs` 655 (all but the loads), `ai/walk_pieces.rs` 638, `ai/bot_targeting.rs`
587, `ai/bot_footing.rs` 492, `ai/walk_doors.rs` 408, `ai/walk_search.rs` 406,
`ai/bot_floors.rs` 358, `ai/way_through.rs` 356, `ai/bot_bonuses.rs` 338, `ai/bot_view.rs`
321, `ai/bot_swim.rs` 264, `ai/bot_props.rs` 234, `ai/bot_reckoning.rs` 198,
`ai/bot_refuge.rs` 181, `ai/bot_stair.rs` 149, `ai/bot_pockets.rs` 141, `ai/bot_search.rs`
124, `ai/walk_door_leaves.rs` 111, `ai/cargo_dodge.rs` 109, `ai/bot_input_source.rs` 106,
`ai/bot_pacing.rs` 93, `ai/bot_headway.rs` 89.

**C# tests**: WalkGraphTests, WalkGraphGoldenTests (+WalkGraphGoldens),
WalkGraphDecksTests, WalkGraphSpacesTests, WalkGraphTitanicSpacesTests, TitanicWaysTests
(+ShipWalks), WayThroughTests, BotFloorWayTests, BotFloorWayGoldenTests
(+BotFloorWayGoldens), BotFloorsTests, BotFootingTests, BotReckoningTests, BotViewTests,
BotSwimTests, BotBonusesTests, BotBuoysTests, BotCargoTests, BotBrainTests,
BotProfileTests' remaining cases.

**Needs**: P3's Surfaces and ShipPose for the walk graphs and their goldens; P4's
MatchSim and snapshots for the brain, view and whole-bot tests. The bot's world must stay
`Send` (sim-architecture.md: one world per bot, shared data only through `Arc`).

**Order**: WalkSearch, WalkDoors, WalkDoorLeaves, WalkGraph (+goldens) → WalkPieces,
WayThrough, BotFloorWay (+goldens), BotFloors → BotFooting, BotStair, BotPockets,
BotReckoning, BotView → BotTargeting, BotSearch, BotRefuge, BotSwim, BotProps,
BotBonuses, CargoDodge, BotPacing, BotHeadway → BotBrain, BotInputSource, BotProfile's
helpers.

## Merging

Upstream first: P3's ShipPose and Surfaces, P1's stepper, then P2's bake and schedule;
P4 and P5 rebase onto them as they land. The lead merges; a package keeps
`cargo test -p sim` and clippy green at every commit, with goldens of code not yet ported
left out rather than ignored.
