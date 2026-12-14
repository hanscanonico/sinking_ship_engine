use crate::sim_rng::SimRng;
use crate::sink_event::SinkEvent;
use crate::sink_keyframe::SinkKeyframe;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::sink_pacing::SinkPacing;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Keyframes and events survive only as test fixtures (tests/fixtures/sinking/).
#[derive(Clone, Debug)]
pub struct SinkScenario {
    pub pivot: Vec3,
    pub starts_at: f64,
    /// Ascending; the pose is linear between them, held before the first and after the last.
    pub keyframes: Vec<SinkKeyframe>,
    pub events: Vec<SinkEvent>,
    /// None: the flat deck and the authored fixtures.
    pub hit: Option<Arc<HitBands>>,
    /// A test's or a tool's HIT=: bypasses the must-sink rule.
    pub explicit_hit: Option<Arc<IcebergHit>>,
    /// Metres; over 0 for the physics, whose seabed stands there.
    pub sea_depth: f64,
    /// Metres, drawn once a match (MustSink) for what her wells ship; zero: still, draws nothing.
    pub wave_height: Vec2,
    /// Of any waves at all, drawn first; 1 draws no chance (ADR 0146).
    pub swell_chance: f64,
    /// Times quicker than the paced clock (MatchConfig.quickened), its limits too.
    pub clock: f64,
    /// None: the shared rules/sink_pacing.json.
    pub pacing: Option<Arc<SinkPacing>>,
    /// Simulated seconds: past it, a hit still afloat is afloat.
    pub bake_cap: f64,
    /// Physics seconds past which must-sink draws again, keeping the paced clock in bounds; 0: cap.
    pub sinks_within: f64,
    /// Physics seconds: a drawn hit gone sooner is drawn again, as one too slow is; 0: none.
    pub sinks_after: f64,
    /// Physics seconds her sinkings take, played in the pacing's length (ADR 0146); 0: all alike.
    pub sinks_typically: f64,
    /// `quick_failing` is under 1: the quick check misses the heads the bake passes through.
    pub quick_redraws: i32,
    pub bakes: i32,
    pub rungs: i32,
    pub spare_deck: f64,
    pub quick_failing: f64,
}

impl Default for SinkScenario {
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
            swell_chance: 1.0,
            clock: 1.0,
            pacing: Default::default(),
            bake_cap: 0.0,
            sinks_within: 0.0,
            sinks_after: 0.0,
            sinks_typically: 0.0,
            quick_redraws: 0,
            bakes: 0,
            rungs: 0,
            spare_deck: 0.0,
            quick_failing: 1.0,
        }
    }
}

impl SinkScenario {
    /// As Godot duplicates one: hit, explicit hit and pacing shared.
    pub fn copy(&self) -> Arc<SinkScenario> {
        Arc::new(self.clone())
    }

    pub fn paced(&self, data_root: &str) -> Arc<SinkPacing> {
        match &self.pacing {
            Some(pacing) => pacing.clone(),
            None => Arc::new(
                SinkPacing::load_default(data_root).unwrap_or_else(|error| panic!("{error}")),
            ),
        }
    }

    pub fn has_waves(&self) -> bool {
        self.wave_height != Vec2::ZERO
    }

    /// A still sea draws nothing from the stream.
    pub fn draw_wave_height(&self, sink_stream: &mut SimRng) -> f64 {
        if !self.has_waves() {
            return 0.0;
        }

        if self.swell_chance < 1.0 && sink_stream.randf() >= self.swell_chance {
            return 0.0;
        }

        sink_stream.randf_range(self.wave_height.x, self.wave_height.y)
    }

    pub fn is_physical(&self) -> bool {
        self.hit.is_some() || self.explicit_hit.is_some()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.starts_at < 0.0 {
            found.push("sinking: starts_at must not be negative".to_string());
        }

        if !self.is_physical() && self.keyframes.is_empty() {
            found.push("sinking: no keyframes and no hit".to_string());
        }

        // A loaded list holds no null (sim-architecture.md): C#'s "an empty keyframe" can't arise.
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

        if self.swell_chance < 0.0 || self.swell_chance > 1.0 {
            found.push("sinking: the chance of a swell must be within 0…1".to_string());
        }

        if self.sinks_after < 0.0
            || (self.sinks_within > 0.0 && self.sinks_after >= self.sinks_within)
        {
            found.push(
                "sinking: she must sink after a time under the one she sinks within".to_string(),
            );
        }

        if self.sinks_typically < 0.0 {
            found.push("sinking: her typical sinking must not be negative".to_string());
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
