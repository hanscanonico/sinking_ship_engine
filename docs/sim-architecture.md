# The sim's ownership model

Decided once, for every file of `game/sim`; the skeleton follows it. `docs/porting.md` says
how to translate a line of C#; this says what owns what, so a reference the C# keeps
becomes the same Rust type in every file. Change it here first, in a commit of its own.

The sim runs on one thread and starts none (porting.md). Bots think in parallel on the
engine's job pool, each on its own worker, with results the same as on one thread. So
everything a bot's thread can reach is `Send + Sync`, and **a cache a bot's thread may read
is one immutable object, swapped whole** — never one it changes in place.

## Three kinds of object

**1. Immutable data and caches: `Arc<T>`.** Loaded or built once, never changed after,
shared freely across threads. The list (the generator's `immutable.txt`):

> BrawlRules, MatchRules, MatchConfig (once set up), BonusRules, BonusKind, IndexRules,
> ReplayRules, SeatRules, BotProfile, PropKinds, PropKind, ShipLayout, ShipStructure,
> SinkScenario, SinkPacing, SeaPhysics, IcebergHit, HitBands, WoundCause, HitDamage, GirderStrength,
> SinkSchedule, SinkTimeline, MustSink.Choice, ShipPose, CellMap, WaterFronts, LevelHull,
> ShapeStock, snapshots (`Arc<Snapshot>`).

- A parameter is `&Arc<T>` when the callee may keep it, `&T` when it only reads; a field or
  a constructor argument is `Arc<T>`; a getter returns `Arc<T>` (a clone of the pointer).
- C#'s `ReferenceEquals` on these is `Arc::ptr_eq` (MatchConfig.Holds, ShareSinking).
- A loader returns the value (`Result<T, DataError>`); the caller wraps it in `Arc` where it
  is shared. Two loads are two objects, as in C#.
- Data lists hold values: `ShipLayout.platforms: Vec<ShipPlatform>`, `ShipStructure.cells:
  Vec<FloodCell>`, `SinkScenario.events: Vec<SinkEvent>`. A data object that another names
  and shares is an `Arc` field (`ShipLayout.structure: Option<Arc<ShipStructure>>`,
  `BonusRules.kinds: Vec<Arc<BonusKind>>`, `ShipProp.kinds: Option<Arc<PropKinds>>`).

**2. Mutable objects C# aliases: `Shared<T>`** (`shared.rs`, an `Arc<RwLock<T>>` that
borrows like a `RefCell`: a conflict panics, never waits). Used only where the C# hands one
mutable object to several holders that each keep it:

> Surfaces, Faces, Pieces, Hazards, Movement, Currents, Falls, DoorLeaves, FunnelStays,
> ShipMotion, ShipPower, SinkAir, SinkFailures, SinkStepper (a piece's, held by its
> BakePiece and the bake), FloodWatch, MustSink.Choosing, MatchStats, and in a bot's world
> BotFloors, BotFooting, WalkGraph (its own copy), WalkPieces.

- A constructor that keeps one takes `Shared<T>`; a method that only uses it takes `&T` or
  `&mut T` (the caller borrows). Borrow for one call, never across a call that may borrow
  the same object again.
- A package may replace a `Shared<T>` by plain ownership where no other package sees it
  (e.g. `MatchSim` owning its `Movement`), and should where it can.
- `Shared` is `Send + Sync` so a world can move to a worker; it is **never touched by two
  threads at once**. A bot's world (its `BotInputSource`: brain, view, floors, footing, its
  own `Surfaces` and walk graphs) belongs to that bot. C# shares one `BotFloors` among the
  bots of a match (`BotInputSource.FloorsOf`); here each bot has its own, since C# says the
  sharing "shares what each tick costs, never a decision".
- What bots do share is immutable and comes through `Arc<MatchConfig>` → `ShapeStock`
  (below), such as the walk graph a frame's bots each copy (`BotFloors::like_in`, ADR 0010).

**3. Everything else is owned.** Values (`FloodState`, `PlayerState`, `PropState`,
`SimEvent`, `InputFrame`, the data parts) are plain structs, `Clone` where C# copies them.
A reference from one object into another's list is an **index** (`i32`, as the C# list
index): `MatchSim.grabbing`, `Hazards.loose/unhung/stepped/stirring` are `Vec<i32>`.

## What owns what

- `MatchConfig` is owned and mutable while a match is set up (its pub fields, `share_sinking`,
  `receive_sinking`), then `Arc<MatchConfig>` for the sim, the runner, the bots and the
  replay. Its sea, grid (`IndexRules`) and pacing are read as it is made (`Loaded`): what did
  not read is among its problems, and they are in its data hash.
- What the config works out on first asking — `kinds`, `schedule`, `shapes`, `choosing` —
  sits in `OnceLock`s, as do a sea and a grid a test gives it first (`give_sea`,
  `give_grid`); the kept data hash is in a `Mutex`. So every getter is `&self` and the config
  is `Sync`.
- `SinkSchedule` is built by `MatchConfig::schedule()` and shared as `Arc<SinkSchedule>`.
  Its pose cache (kept poses, shared flow rows, water fronts) is behind a `Mutex<PoseCache>`
  so `pose_at(&self)` works on the shared schedule; only the sim's thread asks it. Poses are
  `Arc<ShipPose>`, built once, never changed after (C#: "a value nobody changes").
- `ShipLayout`, `ShipStructure`, `SinkScenario`: `Arc`, owned by the config, read by all.
- `MatchSim` owns `MatchState` (its players, props, events) and its parts; `MatchRunner` owns
  the `MatchSim`, the `InputLog` and the `Vec<Box<dyn InputSource>>`. A `ReplayedMatch`
  (ADR 0137) owns its runner, its check and its keyframes; `ReplayTimeline` owns one.
- Bots: `BotInputSource` owns its `BotBrain` and `BotView`; the view keeps
  `Arc<Snapshot>`s and the `Arc<ShipPose>` it was handed (`InputSource::observe`).
- `ShapeStock` (shared through the config) is a `Mutex` over `Arc<dyn Any + Send + Sync>`
  shapes (C#'s `object`), each built whole by its first asker with the lock released, then
  handed to every asker as `Arc<T>` (`take`). This is how a bot's thread reads a cache: it
  takes an immutable `Arc` from the stock; nothing in the stock is changed in place.
  `ShapeWarmer` (`shape_warmer.rs`) fills it ahead of the readers, on any thread, so the
  tick she breaks or parts need not build them (ADR 0067).
- `InputLog` is owned by the runner; a replay's sources hold `Arc<InputLog>`.

## A bot's tick, where it lives

On its worker, a bot's `BotBrain::decide` (`ai/bot_brain.rs`) runs `stand`, then `think` on
its own beat, then `steer` and `buttons`. `think` runs its steps in order (`note_headway`,
`read_ground`, `take_choices`, `climb_or_not`, `press`, `arbitrate`, `set_goal`, `route`,
`round_when_stalled`), handing one `Ground` along. `WalkGraph::new` (`ai/walk_graph.rs`)
builds in steps too: `platform_rooms`, `link_decks`, `find_zones`, `find_portals`,
`keep_portals`, `keep_still_points`. A bot's tick changes nothing outside its own world.

## Caches and lazies

- Never `RefCell`/`Cell`/`OnceCell` in anything reachable from `Arc` (not `Sync`).
- First-asking caches on shared objects: `OnceLock` when set once; a `Mutex` when they
  change (pose cache, shape stock, kept hash). Lock for the shortest span, never call out
  with a lock held.
- `StillPoints` (`still_points.rs`) keep what a `CellMap` finds of them for every copy of a
  walk graph: a `Mutex` over a few maps, each find a `OnceLock`, maps alike sharing one
  (`CellMap::same`).
- Caches on owned objects stay plain fields behind `&mut self` (C#'s scratch buffers in
  `Surfaces`, `SinkStepper`, `WalkSearch` queries: `&mut self`).
- Loading everything eagerly is fine where it is cheap: `PropKinds` reads every kind when
  made, rather than C#'s read-on-first-ask.

## Nullable and dynamic values

- `T?` → `Option<T>`; nullable references to shared objects → `Option<Arc<T>>` /
  `Option<Shared<T>>`. Lists never hold `None`: a loader refuses a null item
  (`DataReader::read_list`), where C# kept it for `Problems()` to report.
- A snapshot (C# `Dictionary<string, object>`) is `Snapshot = IndexMap<String, SnapValue>`
  (`snapshot_field.rs`), the closed set of value types the C# puts in one; records nest as
  `Arc<Snapshot>`. `ToDict` returns `Snapshot`, readers take `&Snapshot`.
- `Variant` (`byte_cursor.rs`) is only for the Godot `var_to_bytes` encodings.

## Virtual methods and C# subclasses

- `InputSource` (an abstract class) is the trait `InputSource: Send`; `IdleSource` is the
  base class itself. `BotInputSource` and `ReplayInputSource` implement it.
- `SinkSchedule`'s virtuals (`Posed`, `PhysicsTick`, `PieceGoneTick`, `Passages`,
  `Timeline`), overridden by tools and tests (`HeldPose`, ...), are a
  `hooks: Option<Arc<dyn SinkScheduleHooks>>` field: each hook answers or returns `None`
  for the base's answer. `Maker` (the C# delegate) builds a schedule with hooks.
- `WatchedStepper` is not a subclass: `WatchedStepper::new` makes a `SinkStepper` with
  `watch: Some(Shared<FloodWatch>)`, and the base `advance/step/release/sweep` tell the
  watch where there is one. `FloodWatch` keys steppers by number (`enlist`), not identity.
- Test-only overrides (`SinkAir.Lift` in FalseHeadTests, `SinkStepper.GiveTo` in
  FloodInvariantsTests) become a narrow hook field (a `Box<dyn Fn + Send + Sync>`) added by
  the package that ports those tests.

## Reflection

`MatchConfig.Describe`/`DataHash` walk fields by reflection. Here each data class
implements the `Describe` trait by hand (`match_config.rs`: fields in ordinal order of their
C# names, `Unsaved` fields left out, doubles as bit hex; fields of our own added since, after
them in a `newer:` block, described only when off their default, so older data hashes as it
did: ADR 0146). No golden holds a data hash, so it
must be stable across machines, not equal to C#'s. `MatchConfig.DataFields` (C#'s
`object?[]`) is the `DataFields` struct.
