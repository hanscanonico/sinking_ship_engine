//! Builds her shapes into the match's ShapeStock ahead of any reader, so the tick she breaks or
//! turns does not build tens of thousands of plates in one frame. Nothing depends on it having
//! run. `Ahead` runs before she is shown; `Rest` into a stock aside, on any thread, during play.

use crate::ai::bot_floors::{BotFloors, FrameKit, WalkKit};
use crate::ai::bot_input_source::BotInputSource;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::faces::{Faces, Up};
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::match_sim::MatchSim;
use crate::pieces::Pieces;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sea_physics::SeaPhysics;
use crate::surfaces::Surfaces;
use indexmap::{IndexMap, IndexSet};
use std::sync::Arc;

/// Asked between shapes, whether to end a warm early (C#'s `Func<bool>? stop`).
pub type Stop<'a> = Option<&'a dyn Fn() -> bool>;

fn stopped(stop: Stop<'_>) -> bool {
    stop.is_some_and(|stop| stop())
}

/// The shapes of a match `ahead` left to warm, built into a stock set aside, on any one thread
/// during play, reading only what never changes once she is made. `take_in` then keeps them in
/// her stock before her step of tick `by`.
pub struct Rest {
    made: Made,
    bots: bool,
    from: i32,
    into: Arc<ShapeStock>,
    aside: Arc<ShapeStock>,
    by: i32,
}

impl Rest {
    pub fn new(
        config: Arc<MatchConfig>,
        schedule: Arc<SinkSchedule>,
        bots: bool,
        from: i32,
    ) -> Self {
        let into = config.shapes();
        let aside = into.aside();
        let by = if from >= i32::MAX - ShapeWarmer::STRIDE {
            i32::MAX
        } else {
            SimMath::max_i32(0, from - (2 * ShapeWarmer::STRIDE))
        };
        Rest {
            made: Made {
                ship: Arc::clone(&config.ship),
                schedule,
                rules: Arc::clone(&config.rules),
                sea: config.sea(),
                grid: config.grid(),
            },
            bots,
            from,
            into,
            aside,
            by,
        }
    }

    /// The tick her stock must take the rest in before she steps: nothing of it is asked for sooner. Ahead built what the timeline has her ask for before its last tick; a shape first asked for between two of the poses read is met at the second, Stride ticks on at most; and her bots decide a beat ahead.
    pub fn by(&self) -> i32 {
        self.by
    }

    /// Warms the rest into its own stock, once; stop, asked between shapes, ends it early. Returns how many shapes it built.
    /// C# defaults: stop = null.
    pub fn warm(&self, stop: Stop<'_>) -> i32 {
        let made = &self.made;
        let like = ShapeStock::deck_of(&self.aside, &made.ship, &made.grid);
        let deck = Surfaces::new(
            Arc::clone(&made.ship),
            Some(Arc::clone(&made.grid)),
            Some(&like),
        );
        let whole = Faces::new(
            Arc::clone(&made.ship),
            Shared::new(deck),
            made.rules.brace_holds_to,
            made.sea.capsized_movement,
            Some(Arc::clone(&self.aside)),
            0,
        );
        let mut kit = Kit::new(
            made.clone(),
            Shared::new(whole),
            Arc::clone(&self.aside),
            self.bots,
        );
        if kit.walk(self.from, i32::MAX, stop) {
            kit.unmet(stop);
        }

        kit.built
    }

    /// Keeps what Warm built in her stock (ShapeStock.TakeIn), once it is done: on the thread asking her stock, with nothing else reading it. Returns how many shapes it kept.
    pub fn take_in(&self) -> i32 {
        self.into.take_in(&self.aside)
    }
}

/// What of a match a warmer builds from, none of it changed once she is made: her layout and
/// timeline, the brawl rules, the sea and the grid.
#[derive(Clone)]
struct Made {
    ship: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    rules: Arc<BrawlRules>,
    sea: Arc<SeaPhysics>,
    grid: Arc<IndexRules>,
}

/// What a warmer builds with: her pieces over a stock, and the bots' own when it builds theirs.
struct Kit {
    schedule: Arc<SinkSchedule>,
    rules: Arc<BrawlRules>,
    stock: Arc<ShapeStock>,
    grid: Arc<IndexRules>,
    pieces: Pieces,
    bots: Option<Pieces>,
    /// The pieces of her it has met standing.
    stood: IndexSet<i32>,
    /// How many shapes it built: a piece's, or a frame's.
    pub built: i32,
}

impl Kit {
    pub fn new(made: Made, whole: Shared<Faces>, stock: Arc<ShapeStock>, bots: bool) -> Self {
        let Made {
            ship,
            schedule,
            rules,
            sea,
            grid,
        } = made;
        let pieces_of = || {
            Pieces::new(
                Arc::clone(&ship),
                Arc::clone(&schedule),
                whole.clone(),
                rules.brace_holds_to,
                true,
                Arc::clone(&sea),
                Some(Arc::clone(&stock)),
            )
        };
        let pieces = pieces_of();

        // The bots' own (BotFloors): each piece's faces and walk graphs, theirs to claim.
        let bots = bots.then(pieces_of);
        Kit {
            schedule,
            rules,
            stock,
            grid,
            pieces,
            bots,
            stood: IndexSet::new(),
            built: 0,
        }
    }

    /// What making the match asks for next: with bots, the bots' walk graph of her decks, which they stand on from the first tick; and her data's hash. Into the match's own stock, which it reads (BotInputSource.DecksGraph). False when stop ended it.
    pub fn for_making(&self, config: &Arc<MatchConfig>, stop: Stop<'_>) -> bool {
        if self.bots.is_some() {
            if stopped(stop) {
                return false;
            }

            let graph = BotInputSource::decks_graph(config);
            self.stock
                .offer(&BotInputSource::decks_walk(), Arc::new(graph));
        }

        if stopped(stop) {
            return false;
        }

        config.keep_data_hash();
        true
    }

    /// Reads her timeline from its start, a pose every Stride ticks, until tick to, and builds what it first meets from tick from on: each piece of her as it first stands, and each frame a piece of hers turns onto, again for each way her doors stand at rest while it is turned. False when stop ended it.
    pub fn walk(&mut self, from: i32, to: i32, stop: Stop<'_>) -> bool {
        let keep = self.rules.brace_holds_to;
        let mut ups: IndexMap<i32, i32> = IndexMap::new();
        ups.insert(0, Up::Deck as i32);
        let mut seen: IndexSet<String> = IndexSet::new();
        let end = SimMath::min_i32(to, self.schedule.end_tick() + ShapeWarmer::STRIDE);
        let mut tick = 0;
        while tick < end {
            if stopped(stop) {
                return false;
            }

            let Some(pose) = self.schedule.placed_at(tick) else {
                break;
            };
            for &piece in &pose.standing {
                if piece != 0 && self.stood.insert(piece) && tick >= from {
                    self.warm_piece(piece);
                }

                let mut parent = piece;
                while !ups.contains_key(&parent) {
                    parent = self.schedule.parent_of(parent);
                }

                let own = pose.of_piece(piece);
                let up = Faces::up_after(&own, ups[&parent], keep);
                ups.insert(piece, up);
                if up == Up::Deck as i32 {
                    continue;
                }

                // Each way her doors stand at rest while the piece is turned is a frame of its
                // own: a door that fails or jams there has its frame built again (Faces).
                let shut = self.pieces.faces(piece).borrow().shut_of(Some(&own));
                if !Faces::at_rest(&shut)
                    || !seen.insert(ShapeStock::key_up("seen", piece, up, &shut))
                {
                    continue;
                }

                if tick >= from {
                    self.warm_frame(piece, up, &shut);
                }
            }

            tick += ShapeWarmer::STRIDE;
        }

        true
    }

    /// Builds each piece of hers the timeline was never read standing at — one that stands for less than Stride ticks —, as a whole warm builds every piece of her.
    pub fn unmet(&mut self, stop: Stop<'_>) {
        for piece in 1..self.schedule.piece_count() {
            if stopped(stop) {
                return;
            }

            if self.stood.insert(piece) {
                self.warm_piece(piece);
            }
        }
    }

    /// A piece's shapes (Pieces.Faces), and with bots their faces of it and its decks' walk
    /// graph, a copy of the one every bot's floors copy (BotFloors::like_in), built here too.
    fn warm_piece(&mut self, piece: i32) {
        self.pieces.faces(piece);
        self.built += 1;
        let key = ShapeStock::key_up("walk", piece, Up::Deck as i32, &[]);
        if let Some(bots) = &mut self.bots {
            if !self.stock.has(&key) {
                let faces = bots.faces(piece);
                let deck = Up::Deck as i32;
                let like = BotFloors::like_in(
                    &self.stock,
                    &self.grid,
                    &self.rules,
                    &faces,
                    piece,
                    deck,
                    &[],
                );
                let surfaces = faces.borrow_mut().surfaces(deck, None);
                let graph = WalkGraph::built_like(&like, surfaces);
                let kit = WalkKit {
                    faces,
                    graph: Shared::new(graph),
                };
                self.stock.offer(&key, Arc::new(kit));
            }
        }
    }

    /// A frame of a piece's with each door so far shut (Faces.StockFrame), and with bots their
    /// own of it and its walk graph, a copy of the one every bot's floors copy, as for a piece.
    fn warm_frame(&mut self, piece: i32, up: i32, shut: &[f64]) {
        self.pieces.faces(piece).borrow().stock_frame(up, shut);
        self.built += 1;
        let key = ShapeStock::key_up("walk", piece, up, shut);
        if let Some(bots) = &mut self.bots {
            if !self.stock.has(&key) {
                let faces = bots.faces(piece);
                let like = BotFloors::like_in(
                    &self.stock,
                    &self.grid,
                    &self.rules,
                    &faces,
                    piece,
                    up,
                    shut,
                );
                let made = faces.borrow().frame_of(up, shut);
                let graph = WalkGraph::built_like(&like, made.surfaces.clone());
                let kit = FrameKit {
                    layout: made.layout,
                    surfaces: made.surfaces,
                    graph: Shared::new(graph),
                };
                self.stock.offer(&key, Arc::new(kit));
            }
        }
    }
}

/// Builds her shapes into the match's ShapeStock ahead of any reader: what it builds is what a
/// reader would have built, so nothing the match does depends on it having run.
pub struct ShapeWarmer;

impl ShapeWarmer {
    /// How many ticks apart the timeline is read for the frames her pieces turn onto: a frame held for less may be missed, and is then built by its first reader.
    pub const STRIDE: i32 = 15;

    /// How many ticks of play, from where a match stands, Ahead warms her shapes for: her first two minutes, long enough for the rest to be warmed after her load before anything of it is asked for.
    pub const AHEAD_TICKS: i32 = 3600;

    /// The kit a warmer of a match builds with, on her stock and faces.
    fn kit_of(sim: &MatchSim, bots: bool) -> Kit {
        let config = &sim.config;
        let made = Made {
            ship: Arc::clone(&config.ship),
            schedule: Arc::clone(&sim.schedule),
            rules: Arc::clone(&config.rules),
            sea: config.sea(),
            grid: config.grid(),
        };
        Kit::new(made, sim.faces.clone(), config.shapes(), bots)
    }

    /// Warms a match's stock whole; stop, asked between shapes, ends it early. Returns how many shapes it built.
    /// C# defaults: stop = null.
    pub fn warm(sim: &MatchSim, stop: Stop<'_>) -> i32 {
        if sim.schedule.timeline().is_none() {
            return 0;
        }

        let config = &sim.config;
        let mut kit = Self::kit_of(sim, config.humans < config.seats);
        if kit.for_making(config, stop) && kit.walk(0, i32::MAX, stop) {
            kit.unmet(stop);
        }

        kit.built
    }

    /// Warms a match's stock for her making and her first `ticks` of play; a replay's match skips
    /// her bots' shapes and data hash. Returns the rest (Rest); `None` without a physical sinking.
    pub fn ahead(sim: &MatchSim, replayed: bool, ticks: i32) -> Option<Rest> {
        sim.schedule.timeline()?;
        let config = &sim.config;
        let bots = !replayed && config.humans < config.seats;
        let mut kit = Self::kit_of(sim, bots);
        if !replayed {
            kit.for_making(config, None);
        }

        let start = SimMath::max_i32(sim.state.tick, 0);
        let until = if ticks >= i32::MAX - start {
            i32::MAX
        } else {
            start + ticks
        };
        kit.walk(0, until, None);
        Some(Rest::new(
            Arc::clone(config),
            Arc::clone(&sim.schedule),
            bots,
            until,
        ))
    }
}
