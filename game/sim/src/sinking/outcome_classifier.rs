//! How a sinking came out (§5b.4): labels read off a finished timeline — one sinking can carry
//! several — and nothing else. A label drives nothing: no rule, no bot and no scene asks one
//! (D7, D13); the tools print them and the census counts them (R24). Her leans are read as
//! SinkSchedule reads them (LeansOf), at the states the timeline kept.
//!
//! Ported from the C# `Sinking/OutcomeClassifier.cs`.

use crate::basis::Basis;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sink_timeline::{EventKind, SinkTimeline, TimelineEnd};
use crate::vec3::Vec3;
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
        let mut found = [false; Self::OUTCOME_COUNT as usize];
        let gone_at = if timeline.is_gone() {
            timeline.gone_at
        } else {
            f64::INFINITY
        };
        let mut heels = vec![0.0; timeline.count() as usize];
        for frame in 0..timeline.count() {
            let leans = Self::leans_at(timeline, frame);
            let heel = if SimMath::abs(leans[0]) < Self::ON_END_DEG {
                SimMath::abs(leans[1])
            } else {
                0.0
            };
            heels[frame as usize] = heel;
            if heel > Self::CAPSIZED_DEG && timeline.times[frame as usize] <= gone_at {
                found[Outcome::Capsized as usize] = true;
            }
        }

        if longest_list(timeline, &heels, gone_at) >= Self::HEAVY_LIST_SECONDS {
            found[Outcome::HeavyList as usize] = true;
        }

        if timeline.is_gone() {
            let leans = Self::leans_at(timeline, timeline.frame_at(timeline.gone_at));
            if SimMath::abs(leans[0]) < Self::ON_END_DEG
                && SimMath::abs(leans[1]) > SimMath::abs(leans[0])
            {
                found[Outcome::OntoHerSide as usize] = true;
            } else if leans[0] > 0.0 {
                found[Outcome::ByTheHead as usize] = true;
            } else {
                found[Outcome::ByTheStern as usize] = true;
            }

            if timeline.gone_at <= Self::FAST_SECONDS {
                found[Outcome::Fast as usize] = true;
            }
        } else if timeline.end == TimelineEnd::Aground {
            found[Outcome::Aground as usize] = true;
        } else if timeline.rotation_of(timeline.count() - 1, timeline.leaf_of(0))[4] < 0.0 {
            found[Outcome::AfloatUpsideDown as usize] = true;
        } else {
            found[Outcome::Afloat as usize] = true;
        }

        let mut dark = false;
        for happened in &timeline.events {
            if happened.seconds <= gone_at && happened.kind == EventKind::PowerLost {
                dark = true;
            } else if happened.seconds <= gone_at && happened.kind == EventKind::PowerBack {
                dark = false;
            }

            if happened.kind == EventKind::BoatsUseless {
                if happened.name == "port" {
                    found[Outcome::PortBoatsUseless as usize] = true;
                } else {
                    found[Outcome::StarboardBoatsUseless as usize] = true;
                }
            } else if happened.kind == EventKind::FunnelFalling && happened.seconds <= gone_at {
                found[Outcome::FunnelFell as usize] = true;
            }
        }

        if dark {
            found[Outcome::LightsOut as usize] = true;
        }

        if timeline.leaves.len() == 2 {
            found[Outcome::BrokeInTwo as usize] = true;
        } else if timeline.leaves.len() == 3 {
            found[Outcome::BrokeInThree as usize] = true;
        }

        (0..Self::OUTCOME_COUNT)
            .filter(|&label| found[label as usize])
            .filter_map(Outcome::from_i32)
            .collect()
    }

    /// Labels as words, in their order: "founders by the head · heavy list".
    pub fn told(labels_of: &[Outcome]) -> String {
        labels_of
            .iter()
            .map(|&label| NAMES[label as usize])
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Her trim and heel at a kept state, in degrees (SinkSchedule.LeansOf): her aftmost piece's once she has broken (SinkTimeline.LeafOf).
    pub fn leans_at(timeline: &Arc<SinkTimeline>, frame: i32) -> Vec<f64> {
        let r = timeline.rotation_of(frame, timeline.leaf_of(0));
        let turn = Basis::new(
            Vec3::new(r[0], r[1], r[2]),
            Vec3::new(r[3], r[4], r[5]),
            Vec3::new(r[6], r[7], r[8]),
        );
        SinkSchedule::leans_of(turn)
    }
}

/// Each label's words, as the tools print them.
const NAMES: [&str; OutcomeClassifier::OUTCOME_COUNT as usize] = [
    "survives",
    "founders by the head",
    "founders by the stern",
    "founders onto her side",
    "capsized",
    "heavy list",
    "fast",
    "port boats useless",
    "starboard boats useless",
    "afloat upside down",
    "lights out",
    "funnel fell",
    "aground",
    "broke in two",
    "broke in three",
];

/// The longest she lists past HeavyListDeg before she is gone, in seconds: each stretch
/// between kept states counted as far as her heel stays past the mark, read straight between
/// them.
fn longest_list(timeline: &SinkTimeline, heels: &[f64], gone_at: f64) -> f64 {
    let mut longest: f64 = 0.0;
    let mut run = 0.0;
    for frame in 1..timeline.count() as usize {
        let from = timeline.times[frame - 1];
        if from >= gone_at {
            break;
        }

        let span = SimMath::min(timeline.times[frame], gone_at) - from;
        let before = heels[frame - 1] - OutcomeClassifier::HEAVY_LIST_DEG;
        let after = heels[frame] - OutcomeClassifier::HEAVY_LIST_DEG;
        if before >= 0.0 && after >= 0.0 {
            run += span;
        } else if before >= 0.0 {
            run += span * before / (before - after);
        } else if after >= 0.0 {
            run = span * after / (after - before);
        } else {
            run = 0.0;
        }

        longest = SimMath::max(longest, run);
        if after < 0.0 {
            run = 0.0;
        }
    }

    longest
}
