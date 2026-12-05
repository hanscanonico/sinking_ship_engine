//! A bot seat behind the same door as every other seat (D10): it watches the snapshots through
//! a delayed BotView and answers its brain's frame. The view and the brain ask Surfaces of the
//! bots' own, never the sim's — her decks', and those of the faces she turns up (BotFloors).
//!
//! C# shares one BotFloors among the bots of a match (`Fill`); here each bot has floors of its
//! own, so that bots may think on threads of their own (docs/sim-architecture.md): the sharing
//! only ever shared what each tick costs to work out, never a decision. A caller may still hand
//! several sources one floors, as C# does, where they think on one thread.
//!
//! Ported from the C# `Ai/BotInputSource.cs`.

use crate::ai::bot_brain::BotBrain;
use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_view::BotView;
use crate::ai::walk_graph::WalkGraph;
use crate::faces::Up;
use crate::input_frame::InputFrame;
use crate::input_source::InputSource;
use crate::match_config::MatchConfig;
use crate::seed_streams::SeedStreams;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use std::sync::Arc;

/// A bot seat behind the same door as every other seat (D10): it watches the snapshots through a delayed BotView and answers its brain's frame. The view and the brain ask Surfaces of the bots' own, never the sim's — her decks', and those of the faces she turns up (BotFloors).
pub struct BotInputSource {
    pub brain: BotBrain,
    pub view: BotView,
}

impl BotInputSource {
    /// The key of her decks' walk graph in a match's ShapeStock, which a ShapeWarmer builds the bots ahead (DecksGraph) and the first floors made claim (FloorsOf). What is offered under it is a `Shared<WalkGraph>`.
    /// C#: `static readonly string DecksWalk`.
    pub fn decks_walk() -> String {
        ShapeStock::key_up("walk", 0, Up::Deck as i32, &[])
    }

    /// The floors — the walk graphs and the Surfaces they were built over — may be shared by the bots of one match: they only ever answer for the pose they are handed, so sharing them shares what each tick costs to work out, never a decision. Without them, the bot builds its own. On a big ship it thinks as its profile says for one (BotProfile.ForShip).
    /// C# defaults: floors = null.
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        config: Arc<MatchConfig>,
        floors: Option<Shared<BotFloors>>,
    ) -> Self {
        let floors = floors.unwrap_or_else(|| Self::floors_of(&config));
        let zones = floors
            .borrow_mut()
            .graph(Up::Deck as i32, None)
            .borrow()
            .zone_count();
        let profile = profile.for_ship(zones);
        let view = BotView::new(seat, Arc::clone(&profile), floors.clone());
        let brain = BotBrain::new(
            seat,
            profile,
            Arc::clone(&config.rules),
            Arc::clone(&config.ship),
            floors,
            SeedStreams::derive_seat(config.match_seed, seat),
            config.goal,
            config.bonus_rules.clone(),
        );
        BotInputSource { brain, view }
    }

    /// The floors a config's bots find their way on, her decks' walk graph first: the one a ShapeWarmer built ahead (ShapeStock), claimed by the first floors made, else built here. Built from the same data either way, it is the same graph (D4).
    pub fn floors_of(config: &Arc<MatchConfig>) -> Shared<BotFloors> {
        let claimed = config
            .shapes()
            .claim(&Self::decks_walk())
            .and_then(|kept| kept.downcast::<Shared<WalkGraph>>().ok())
            .map(|graph| (*graph).clone());
        let deck = claimed.unwrap_or_else(|| Self::decks_graph(config));
        Shared::new(BotFloors::new(deck, Arc::clone(config)))
    }

    /// Her decks' walk graph for a config's bots, over a Surfaces of their own that shares her decks' in the stock (ShapeStock.DeckOf): on a liner, every square of her rooms asked of it, a second and more.
    pub fn decks_graph(config: &Arc<MatchConfig>) -> Shared<WalkGraph> {
        let deck = ShapeStock::deck_of(&config.shapes(), &config.ship, &config.grid());
        let surfaces = Surfaces::new(Arc::clone(&config.ship), None, Some(&deck));
        Shared::new(WalkGraph::new(
            Arc::clone(&config.ship),
            Shared::new(surfaces),
            Arc::clone(&config.rules),
        ))
    }

    /// One bot source per seat from a first seat to the match's last; none, and no floors made, past it. Each with floors of its own (the module's note).
    /// C# defaults: firstSeat = 0.
    pub fn fill(
        config: &Arc<MatchConfig>,
        profile: &Arc<BotProfile>,
        first_seat: i32,
    ) -> Vec<Box<dyn InputSource>> {
        let mut sources: Vec<Box<dyn InputSource>> = Vec::new();
        for seat in first_seat..config.seats {
            sources.push(Box::new(BotInputSource::new(
                seat,
                Arc::clone(profile),
                Arc::clone(config),
                Some(Self::floors_of(config)),
            )));
        }

        sources
    }

    /// Its brain's frame for a tick (InputSource.NextFrame).
    pub fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        Some(self.brain.decide(&mut self.view, tick))
    }

    /// Watches the snapshot through its delayed view (InputSource.Observe).
    pub fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.view.push(snapshot, pose);
    }

    /// How many times its brain has searched the walk graph afresh (BotBrain.Replans).
    pub fn replans(&self) -> i32 {
        self.brain.replans()
    }
}

impl InputSource for BotInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        BotInputSource::next_frame(self, tick)
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        BotInputSource::observe(self, snapshot, pose)
    }
}
