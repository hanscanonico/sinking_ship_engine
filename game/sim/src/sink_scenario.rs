//! One match's sinking, as a value the match carries (D7): the bands its iceberg hit is drawn
//! from, the sea under her, the clock and pacing that map physics seconds to match seconds and
//! the bake's limits — and the physics decides everything after the hit. Which end or side goes
//! under first, and when, is never a rule. The authored kind the MVP shipped — keyframes and
//! events — survives only as a test fixture (tests/fixtures/sinking/): a scenario with neither
//! a hit's bands nor an explicit hit plays its keyframes.
//!
//! Ported from the C# `SinkScenario.cs`.

use crate::sim_rng::SimRng;
use crate::sink_event::SinkEvent;
use crate::sink_keyframe::SinkKeyframe;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::sink_pacing::SinkPacing;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// One match's sinking, as a value the match carries (D7): the bands its iceberg hit is drawn from, the sea under her, the clock and pacing that map physics seconds to match seconds and the bake's limits — and the physics decides everything after the hit. Which end or side goes under first, and when, is never a rule. The authored kind the MVP shipped — keyframes and events — survives only as a test fixture (tests/fixtures/sinking/): a scenario with neither a hit's bands nor an explicit hit plays its keyframes.
#[derive(Clone, Debug)]
pub struct SinkScenario {
    /// The ship-local point an authored scenario's trim and heel turn about.
    pub pivot: Vec3,
    /// Seconds into the match before the ship starts to move; level until then.
    pub starts_at: f64,
    /// Authored only: in ascending SinkKeyframe.At; once the scenario starts the pose is linear between them, holding the first before it and the last after it.
    pub keyframes: Vec<SinkKeyframe>,
    /// Authored only: lurches, collapses, failing railings and the plunge.
    pub events: Vec<SinkEvent>,
    /// The bands the match's iceberg hit is drawn from (§5b.1); null for none — the flat deck and the authored fixtures.
    pub hit: Option<Arc<HitBands>>,
    /// A hit given rather than drawn — a test's, a tool's HIT= — which bypasses the must-sink rule (§5b.1); null for a match's own.
    pub explicit_hit: Option<Arc<IcebergHit>>,
    /// How deep the sea is under her, in metres: deeper than 0 for the physics, whose seabed stands there (Seabed).
    pub sea_depth: f64,
    /// The band the sea's wave height is drawn from, in metres, once a match (MustSink): what her open wells ship (ShippedWater). Zero for a still sea, which draws nothing.
    pub wave_height: Vec2,
    /// How many times quicker than its paced clock the sinking plays: 1, or a fast match's (MatchConfig.quickened) — the whole curve, its limits too (Q20).
    pub clock: f64,
    /// How the sinking is paced in match time (Q20): its own, or null for the shared rules/sink_pacing.json.
    pub pacing: Option<Arc<SinkPacing>>,
    /// The most simulated seconds a bake runs: past it, a hit still afloat is afloat.
    pub bake_cap: f64,
    /// The most physics seconds a match's drawn hit may take to sink her (Q20): the must-sink rule bakes a drawn hit, or a rung of its fallback, no further, and draws again one she is still afloat on by then, so the paced clock seldom has to run past its limits. An explicit hit and her sure hit bake to the cap. 0 for the cap itself.
    pub sinks_within: f64,
    /// The must-sink rule's bounds (§5b.1): hits the quick check may throw out, bakes before the fallback, and the fallback's rungs; the dry deck, in metres, the quick check needs to spare to throw a hit out; and from SH31 the share of each failure's head at which it lets water through what can give way — under 1, since its still, first-order picture of her misses the heads and lists the bake passes through.
    pub quick_redraws: i32,
    pub bakes: i32,
    pub rungs: i32,
    pub spare_deck: f64,
    pub quick_failing: f64,
}

impl Default for SinkScenario {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        SinkScenario {
            pivot: Default::default(),
            starts_at: 0.0,
            keyframes: Default::default(),
            events: Default::default(),
            hit: Default::default(),
            explicit_hit: Default::default(),
            sea_depth: 0.0,
            wave_height: Default::default(),
            clock: 1.0,
            pacing: Default::default(),
            bake_cap: 0.0,
            sinks_within: 0.0,
            quick_redraws: 0,
            bakes: 0,
            rungs: 0,
            spare_deck: 0.0,
            quick_failing: 1.0,
        }
    }
}

impl SinkScenario {
    /// A copy of the scenario, as the Godot game duplicates one: its numbers its own, its keyframes and events lists of its own of the same ones, its hit's bands, its explicit hit and its pacing the same ones.
    pub fn copy(&self) -> Arc<SinkScenario> {
        Arc::new(self.clone())
    }

    /// How the sinking is paced (Q20): its own pacing, or the shared one, read from the Data folder at a path.
    pub fn paced(&self, data_root: &str) -> Arc<SinkPacing> {
        match &self.pacing {
            Some(pacing) => pacing.clone(),
            None => Arc::new(
                SinkPacing::load_default(data_root).unwrap_or_else(|error| panic!("{error}")),
            ),
        }
    }

    /// Whether a match's sea is drawn: a band of waves, not a still sea.
    pub fn has_waves(&self) -> bool {
        self.wave_height != Vec2::ZERO
    }

    /// The sea's wave height for a match, drawn from the sinking stream when it has waves — nothing drawn, and 0, for a still sea.
    pub fn draw_wave_height(&self, sink_stream: &mut SimRng) -> f64 {
        if !self.has_waves() {
            return 0.0;
        }

        sink_stream.randf_range(self.wave_height.x, self.wave_height.y)
    }

    /// Whether the physics plays this scenario, rather than its keyframes.
    pub fn is_physical(&self) -> bool {
        self.hit.is_some() || self.explicit_hit.is_some()
    }

    /// Every reason this scenario cannot run; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.starts_at < 0.0 {
            found.push("sinking: starts_at must not be negative".to_string());
        }

        if !self.is_physical() && self.keyframes.is_empty() {
            found.push("sinking: no keyframes and no hit".to_string());
        }

        // A loaded list never holds a null keyframe or event (sim-architecture.md), so the
        // C#'s "an empty keyframe" and "an empty event" cannot arise.
        let mut previous = f64::NEG_INFINITY;
        for keyframe in &self.keyframes {
            if keyframe.at < 0.0 || keyframe.at <= previous {
                found.push("sinking: keyframe times must start at 0 or later and rise".to_string());
            }

            previous = keyframe.at;
        }

        for sink_event in &self.events {
            found.extend(sink_event.problems());
        }

        if let Some(hit) = &self.hit {
            found.extend(hit.problems());
        }

        if self.sea_depth < 0.0 {
            found.push("sinking: the sea's depth must not be negative".to_string());
        } else if self.is_physical() && self.sea_depth == 0.0 {
            found.push("sinking: the physics needs a sea deeper than 0".to_string());
        }

        if self.wave_height.x < 0.0 || self.wave_height.y < self.wave_height.x {
            found.push("sinking: the waves' band must run up from 0 or more".to_string());
        }

        if self.is_physical() && (self.clock <= 0.0 || self.bake_cap <= 0.0) {
            found.push("sinking: the physics needs a clock and a bake's cap".to_string());
        }

        if let Some(pacing) = &self.pacing {
            found.extend(pacing.problems());
        }

        if self.sinks_within < 0.0 {
            found.push("sinking: the bound she sinks within must not be negative".to_string());
        }

        if self.quick_redraws < 0 || self.bakes < 0 || self.rungs < 0 || self.spare_deck < 0.0 {
            found.push("sinking: the must-sink rule's bounds must not be negative".to_string());
        }

        if self.quick_failing <= 0.0 || self.quick_failing > 1.0 {
            found.push(
                "sinking: the quick check's share of a failure's head must be within 0…1"
                    .to_string(),
            );
        }

        found
    }
}
