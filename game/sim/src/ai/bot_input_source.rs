//! A bot seat; its own floors let it think on a thread of its own (docs/sim-architecture.md).

use crate::ai::bot_brain::BotBrain;
use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_temper::BotTemper;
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

/// Its view and brain ask Surfaces of the bots' own, never the sim's (BotFloors).
pub struct BotInputSource {
    pub brain: BotBrain,
    pub view: BotView,
}

impl BotInputSource {
    /// Holds a `Shared<WalkGraph>`, built ahead by a ShapeWarmer.
    pub fn decks_walk() -> String {
        ShapeStock::key_up("walk", 0, Up::Deck as i32, &[])
    }

    /// Shared floors answer only for the pose handed in: sharing shares work, never a decision.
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
        let profile = BotTemper::of(config.match_seed, seat).lean(&profile.for_ship(zones));
        let view = BotView::new(seat, Arc::clone(&profile), floors.clone());
        let brain = BotBrain::new(
            seat,
            profile,
            Arc::clone(&config.rules),
            Arc::clone(&config.ship),
            floors,
            SeedStreams::derive_seat(config.match_seed, seat),
            config.bonus_rules.clone(),
        );
        BotInputSource { brain, view }
    }

    /// The warmed decks' graph claimed by the first floors made, else a copy: the same graph.
    pub fn floors_of(config: &Arc<MatchConfig>) -> Shared<BotFloors> {
        let claimed = config
            .shapes()
            .claim(&Self::decks_walk())
            .and_then(|kept| kept.downcast::<Shared<WalkGraph>>().ok())
            .map(|graph| (*graph).clone());
        let deck = claimed.unwrap_or_else(|| Self::decks_graph(config));
        Shared::new(BotFloors::new(deck, Arc::clone(config)))
    }

    /// Holds a `WalkGraph`: the prototype no bot walks, each bot's copied from (`decks_like`).
    pub fn decks_walk_like() -> String {
        ShapeStock::key("walk-like", 0)
    }

    /// A copy costs a small part of building it again (ADR 0010).
    pub fn decks_graph(config: &Arc<MatchConfig>) -> Shared<WalkGraph> {
        let like = Self::decks_like(config);
        Shared::new(WalkGraph::built_like(&like, Self::decks_surfaces(config)))
    }

    /// Never walked, so read by every copy at once (ADR 0005); asked side by side, first kept wins.
    pub fn decks_like(config: &Arc<MatchConfig>) -> Arc<WalkGraph> {
        config.shapes().take(&Self::decks_walk_like(), || {
            WalkGraph::new(
                Arc::clone(&config.ship),
                Self::decks_surfaces(config),
                Arc::clone(&config.rules),
            )
        })
    }

    /// The bots' own, sharing her decks' shapes in the stock (ShapeStock.DeckOf).
    fn decks_surfaces(config: &Arc<MatchConfig>) -> Shared<Surfaces> {
        let deck = ShapeStock::deck_of(&config.shapes(), &config.ship, &config.grid());
        Shared::new(Surfaces::new(Arc::clone(&config.ship), None, Some(&deck)))
    }

    /// Each with floors of its own (the module's note); C#'s firstSeat defaults to 0.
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

    pub fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        Some(self.brain.decide(&mut self.view, tick))
    }

    pub fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.view.push(snapshot, pose);
    }
}

impl InputSource for BotInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        BotInputSource::next_frame(self, tick)
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        BotInputSource::observe(self, snapshot, pose);
    }

    fn weight(&self) -> u32 {
        self.brain.weight()
    }
}
