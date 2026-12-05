//! How a sinking came out (§5b.4): labels read off a finished timeline — one sinking can carry
//! several — and nothing else. A label drives nothing: no rule, no bot and no scene asks one
//! (D7, D13); the tools print them and the census counts them (R24). Her leans are read as
//! SinkSchedule reads them (LeansOf), at the states the timeline kept.
//!
//! Ported from the C# `Sinking/OutcomeClassifier.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::sink_timeline::SinkTimeline;
use std::sync::Arc;

/// Afloat: the water stopped, or the cap came, with her afloat (survives) — or AfloatUpsideDown, past her beam ends and held up by the air she trapped, which is still leaking (§5b.1: she counts as gone only once it has leaked and she is under; a match draws such a hit again). Gone, she founders ByTheHead or ByTheStern as the trim she goes with is the larger lean, or OntoHerSide as the list is; Capsized: she rolled past her beam ends on the way. Stood further on end than OnEndDeg of trim she has no list to speak of — the lurch rule's reading (§5b.4) — so a roll then is neither a list nor a capsize, and she goes by an end. HeavyList: listed HeavyListDeg or more for HeavyListSeconds together while afloat. Fast: gone within FastSeconds of physics. PortBoatsUseless, StarboardBoatsUseless: that side's lifeboats past their list limit. LightsOut: her generator stopped for good — flooded, or tilted past its limits and never back — before she was gone, leaving her at most her emergency power; FunnelFell: a funnel came down before she was gone (SH31). Aground: at rest on the bottom with part of her dry (SH32) — a coast's wreck, which a match plays. BrokeInTwo, BrokeInThree: her hull parted at its weak spots into so many pieces (SH33); every other label is read off the piece she was before she broke and, after, her aftmost piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Outcome {
    #[default]
    Afloat = 0,
    ByTheHead = 1,
    ByTheStern = 2,
    OntoHerSide = 3,
    Capsized = 4,
    HeavyList = 5,
    Fast = 6,
    PortBoatsUseless = 7,
    StarboardBoatsUseless = 8,
    AfloatUpsideDown = 9,
    LightsOut = 10,
    FunnelFell = 11,
    Aground = 12,
    BrokeInTwo = 13,
    BrokeInThree = 14,
}

impl Outcome {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 15;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Outcome> {
        match value {
            0 => Some(Outcome::Afloat),
            1 => Some(Outcome::ByTheHead),
            2 => Some(Outcome::ByTheStern),
            3 => Some(Outcome::OntoHerSide),
            4 => Some(Outcome::Capsized),
            5 => Some(Outcome::HeavyList),
            6 => Some(Outcome::Fast),
            7 => Some(Outcome::PortBoatsUseless),
            8 => Some(Outcome::StarboardBoatsUseless),
            9 => Some(Outcome::AfloatUpsideDown),
            10 => Some(Outcome::LightsOut),
            11 => Some(Outcome::FunnelFell),
            12 => Some(Outcome::Aground),
            13 => Some(Outcome::BrokeInTwo),
            14 => Some(Outcome::BrokeInThree),
            _ => None,
        }
    }
}

/// How a sinking came out (§5b.4): labels read off a finished timeline — one sinking can carry several — and nothing else. A label drives nothing: no rule, no bot and no scene asks one (D7, D13); the tools print them and the census counts them (R24). Her leans are read as SinkSchedule reads them (LeansOf), at the states the timeline kept.
pub struct OutcomeClassifier;

impl OutcomeClassifier {
    /// How many labels there are.
    pub const OUTCOME_COUNT: i32 = 15;

    /// The census's own marks (§5b.4's table, est.): a heavy list, and a fast sinking.
    pub const HEAVY_LIST_DEG: f64 = 15.0;

    pub const HEAVY_LIST_SECONDS: f64 = 300.0;

    pub const FAST_SECONDS: f64 = 1200.0;

    pub const CAPSIZED_DEG: f64 = 90.0;

    pub const ON_END_DEG: f64 = 45.0;

    /// Every label a timeline earns, in Outcome's order.
    pub fn labels(timeline: &Arc<SinkTimeline>) -> Vec<Outcome> {
        todo!()
    }

    /// Labels as words, in their order: "founders by the head · heavy list".
    pub fn told(labels_of: &[Outcome]) -> String {
        todo!()
    }

    /// Her trim and heel at a kept state, in degrees (SinkSchedule.LeansOf): her aftmost piece's once she has broken (SinkTimeline.LeafOf).
    pub fn leans_at(timeline: &Arc<SinkTimeline>, frame: i32) -> Vec<f64> {
        todo!()
    }
}
