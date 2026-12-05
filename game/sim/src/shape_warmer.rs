//! Builds her shapes into the match's ShapeStock ahead of any reader (the Godot game's
//! ShapeWarmer, #563): each piece she breaks into — its cut layout, its decks' Surfaces, its
//! solids — and each frame a piece of her turns onto as the timeline has her turn
//! (SinkSchedule.PlacedAt, Faces.UpAfter), again for each way her watertight doors come to rest
//! while it is turned, in the order she reaches them; and for a match with bots, the bots' own
//! faces and walk graphs, theirs to claim (BotFloors). Without it the sim, the HUD and the bots
//! each build them the tick she breaks, rolls or a door of a turned piece fails: seconds of
//! tens of thousands of plates, in one frame. What it builds is what a reader would have built
//! (ShapeStock), so nothing the match does depends on it having run (D4). What making the match
//! asks for next it builds first (#312): the bots' walk graph of her decks, which their floors
//! are made with (BotInputSource.FloorsOf) — a liner's rooms read square by square, a second
//! and more — and her data's hash, which her runner's log is made with
//! (MatchConfig.KeepDataHash). Made with the match, they would be made while her drawing's
//! workers hold the cores. Whole (Warm), or in two parts (#312): what making the match and her
//! first minutes of play ask for (Ahead), before she is shown, and the rest — her break's
//! shapes and her later turns', most of it — once her load is done, while she is played (Rest).
//! Each part reads her timeline from its start, a pose every Stride ticks, and builds what it
//! first meets in a stretch of ticks of its own: between them, every shape a whole warm builds,
//! and nothing else. The sim starts no threads and the stock takes no locks. Warm and Ahead run
//! on whatever thread calls them, and must be done before anything else reads the match's
//! stock: the game runs them where it makes the match, before the match is shown. The rest
//! builds into a stock of its own (ShapeStock.Aside), reading only what nothing changes once
//! she is made, so it may be built on another thread while she is played; her stock takes it in
//! where nothing else reads it (Rest.TakeIn).
//!
//! Ported from the C# `ShapeWarmer.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::faces::Faces;
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::match_sim::MatchSim;
use crate::pieces::Pieces;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sea_physics::SeaPhysics;
use indexmap::IndexSet;
use std::sync::Arc;

/// The shapes of a match Ahead left to warm: her break's and her turns' after her first minutes, and each piece of her the timeline was never read standing at. Warm builds them into a stock of their own, set aside as Ahead finished (ShapeStock.Aside), on any one thread while the match is played — reading only what nothing changes once she is made: her layout, her rules, her baked schedule's pure reads (PlacedAt) and the shapes her stock held when set aside, never her sim's own. TakeIn then keeps them in her stock, on the thread asking it, before her step of tick By.
pub struct Rest {
    ship: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    rules: Arc<BrawlRules>,
    sea: Arc<SeaPhysics>,
    grid: Arc<IndexRules>,
    bots: bool,
    from: i32,
    into: Arc<ShapeStock>,
    aside: Arc<ShapeStock>,
}

impl Rest {
    pub fn new(
        config: Arc<MatchConfig>,
        schedule: Arc<SinkSchedule>,
        bots: bool,
        from: i32,
    ) -> Self {
        todo!()
    }

    /// The tick her stock must take the rest in before she steps: nothing of it is asked for sooner. Ahead built what the timeline has her ask for before its last tick; a shape first asked for between two of the poses read is met at the second, Stride ticks on at most; and her bots decide a beat ahead.
    pub fn by(&self) -> i32 {
        todo!()
    }

    /// Warms the rest into its own stock, once; stop, asked between shapes, ends it early. Returns how many shapes it built.
    /// C# defaults: stop = null.
    pub fn warm(&self, stop: Option<&dyn Fn() -> bool>) -> i32 {
        todo!()
    }

    /// Keeps what Warm built in her stock (ShapeStock.TakeIn), once it is done: on the thread asking her stock, with nothing else reading it. Returns how many shapes it kept.
    pub fn take_in(&self) -> i32 {
        todo!()
    }
}

/// What a warmer builds with: her pieces over a stock, and the bots' own when it builds theirs.
struct Kit {
    schedule: Arc<SinkSchedule>,
    rules: Arc<BrawlRules>,
    stock: Arc<ShapeStock>,
    pieces: Shared<Pieces>,
    bots: Option<Shared<Pieces>>,
    /// The pieces of her it has met standing.
    stood: IndexSet<i32>,
    /// How many shapes it built: a piece's, or a frame's.
    pub built: i32,
}

impl Kit {
    pub fn new(
        ship: Arc<ShipLayout>,
        schedule: Arc<SinkSchedule>,
        whole: Shared<Faces>,
        rules: Arc<BrawlRules>,
        sea: Arc<SeaPhysics>,
        stock: Arc<ShapeStock>,
        bots: bool,
    ) -> Self {
        todo!()
    }

    /// What making the match asks for next (#312): with bots, the bots' walk graph of her decks, which they stand on from the first tick; and her data's hash. Into the match's own stock, which it reads (BotInputSource.DecksGraph). False when stop ended it.
    pub fn for_making(&self, config: &Arc<MatchConfig>, stop: Option<&dyn Fn() -> bool>) -> bool {
        todo!()
    }

    /// Reads her timeline from its start, a pose every Stride ticks, until tick to, and builds what it first meets from tick from on: each piece of her as it first stands, and each frame a piece of hers turns onto, again for each way her doors stand at rest while it is turned. False when stop ended it.
    pub fn walk(&mut self, from: i32, to: i32, stop: Option<&dyn Fn() -> bool>) -> bool {
        todo!()
    }

    /// Builds each piece of hers the timeline was never read standing at — one that stands for less than Stride ticks —, as a whole warm builds every piece of her.
    pub fn unmet(&mut self, stop: Option<&dyn Fn() -> bool>) {
        todo!()
    }
}

/// Builds her shapes into the match's ShapeStock ahead of any reader (the Godot game's ShapeWarmer, #563): each piece she breaks into — its cut layout, its decks' Surfaces, its solids — and each frame a piece of her turns onto as the timeline has her turn (SinkSchedule.PlacedAt, Faces.UpAfter), again for each way her watertight doors come to rest while it is turned, in the order she reaches them; and for a match with bots, the bots' own faces and walk graphs, theirs to claim (BotFloors). Without it the sim, the HUD and the bots each build them the tick she breaks, rolls or a door of a turned piece fails: seconds of tens of thousands of plates, in one frame. What it builds is what a reader would have built (ShapeStock), so nothing the match does depends on it having run (D4). What making the match asks for next it builds first (#312): the bots' walk graph of her decks, which their floors are made with (BotInputSource.FloorsOf) — a liner's rooms read square by square, a second and more — and her data's hash, which her runner's log is made with (MatchConfig.KeepDataHash). Made with the match, they would be made while her drawing's workers hold the cores. Whole (Warm), or in two parts (#312): what making the match and her first minutes of play ask for (Ahead), before she is shown, and the rest — her break's shapes and her later turns', most of it — once her load is done, while she is played (Rest). Each part reads her timeline from its start, a pose every Stride ticks, and builds what it first meets in a stretch of ticks of its own: between them, every shape a whole warm builds, and nothing else. The sim starts no threads and the stock takes no locks. Warm and Ahead run on whatever thread calls them, and must be done before anything else reads the match's stock: the game runs them where it makes the match, before the match is shown. The rest builds into a stock of its own (ShapeStock.Aside), reading only what nothing changes once she is made, so it may be built on another thread while she is played; her stock takes it in where nothing else reads it (Rest.TakeIn).
pub struct ShapeWarmer;

impl ShapeWarmer {
    /// How many ticks apart the timeline is read for the frames her pieces turn onto: a frame held for less may be missed, and is then built by its first reader.
    pub const STRIDE: i32 = 15;

    /// How many ticks of play, from where a match stands, Ahead warms her shapes for: her first two minutes, long enough for the rest to be warmed after her load before anything of it is asked for.
    pub const AHEAD_TICKS: i32 = 3600;

    /// Warms a match's stock whole; stop, asked between shapes, ends it early. Returns how many shapes it built.
    /// C# defaults: stop = null.
    pub fn warm(sim: &MatchSim, stop: Option<&dyn Fn() -> bool>) -> i32 {
        todo!()
    }

    /// Warms a match's stock for her making and her first minutes of play (#312): what making her bots and her runner asks for (Kit.ForMaking), then every shape the timeline has her ask for before ticks of play from where she stands — at once, a match jumped ahead. A replay's match (replayed), its seats its log's and its runner made, has neither her bots' shapes nor her data's hash. Returns the rest, its stock set aside now (Rest); null without a physical sinking, which has nothing to warm.
    /// C# defaults: replayed = false, ticks = AheadTicks.
    pub fn ahead(sim: &MatchSim, replayed: bool, ticks: i32) -> Option<Rest> {
        todo!()
    }
}
