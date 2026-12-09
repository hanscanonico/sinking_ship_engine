//! Her sinking as drawn (Unity's `SinkingFx`, `GashFx`, `StructureView`'s decks and funnels,
//! `DeckDebris`, `Flotsam`, `GashRents`, `FurnaceFires`, `InnerWater`, `InnerPours`, the iceberg,
//! and `MatchView`'s pieces): what happens
//! to her as she goes down, over the body the client draws whole.
//!
//! - Her body piece by piece once she parts: every piece of her the schedule has, the whole
//!   ship first, drawn from its own layout as her drawing cuts it (`Pieces.Drawn`), each under
//!   its own pose; only the pieces standing are drawn, each once. Her body is redrawn so for a
//!   ship that parts, whose decks collapse or whose funnels fall (those left out of it and drawn
//!   apart); until it is uploaded, and for any other ship, the body drawn at load stands.
//! - Her collapsing decks (`DeckWreck`): blinking while warned, falling, breaking up on the
//!   floor beneath, torn ends left on the walls.
//! - Her funnels that fall (`ShipPose::falls`): the casing below where each breaks off stays on
//!   her, the funnel over it leans, shudders and goes over about its rim (`scene::funnel_turned`).
//! - Her water inside, her pours and her pockets' air (`water`), made again every frame and
//!   rewritten into the renderer (`Renderer::update_mesh`, ADR 0016).
//! - The cues of her sinking (`SinkingFx`, her machinery's from `MachineryPlanner`), each on
//!   the piece of her it is on: particles (`GashFx`, out as `Sprite`s, and the sea's foam as
//!   `FoamPatch`es), planks raining and gear sliding on her decks and her decks' planks falling
//!   (`DeckDebris`), the rents in her side (`GashRents`), wreckage afloat (`Flotsam`).
//! - Her furnaces' fires (`FurnaceFires`): two spots each, wavering near the eye, going out as
//!   the water reaches their grates.
//! - The iceberg she strikes and its growlers.
//!
//! Two halves for the two threads (ADR 0007, as `audio`'s):
//!
//! - [`SinkingTick`], on the match thread: reads her plan off her schedule at the first step,
//!   and each step plans the cues and puts each on its piece. Published under a mutex held
//!   only to append and swap.
//! - [`SinkingView`], on the window thread: takes what was published, plays it on her as she
//!   is drawn this frame (`scene`, CPU only, by the match's clock), and makes draw items,
//!   lights and sprites of it (`gpu`). Her pieces' bodies are worked out on a thread of their
//!   own once her plan comes, and uploaded a piece a frame. What it uploads it frees
//!   (`SinkingView::free`), and a rent torn again frees its old meshes.

// Until main.rs hooks SinkingView in (the lead's), only the tests reach most of it.

pub mod bodies;
pub mod gpu;
pub mod ice_look;
pub mod plan;
pub mod scene;
pub mod tick;
pub mod water;
pub mod water_look;

#[cfg(test)]
mod tests;

use crate::match_loop::Seen;
use bodies::Bodies;
use drawing::fx_cue::FxCue;
use drawing::iceberg::Iceberg;
use drawing::sprites::{FoamPatch, Sprite};
use drawing::swell::{Swell, Wave};
use glam::{Mat4, Vec3};
use plan::{Bergs, SinkingPlan};
use scene::{Eye, SinkingScene};
use shoal_render::{DrawItem, LocalLight, MaterialHandle, OceanSettings, Renderer};
use sim::match_config::MatchConfig;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
pub use tick::SinkingTick;

/// A cue of a step, and the piece of her it plays on.
#[derive(Clone, Debug)]
pub struct Played {
    pub cue: FxCue,
    pub piece: i32,
}

/// One step of the match as her sinking shows it.
#[derive(Clone, Debug)]
pub struct Step {
    pub tick: i32,
    pub cues: Vec<Played>,
    /// The decks given way by the step (nothing lands on one).
    pub collapsed: Vec<String>,
    /// How much of its light each fire of the plan gives (`furnaces::burning`).
    pub burning: Arc<Vec<f64>>,
}

#[derive(Default)]
struct Published {
    plan: Option<Arc<SinkingPlan>>,
    steps: VecDeque<Step>,
}

#[derive(Default)]
pub(crate) struct Shared {
    published: Mutex<Published>,
}

impl Shared {
    fn published(&self) -> std::sync::MutexGuard<'_, Published> {
        self.published.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The window thread's half, renderer apart: the plan and the steps taken from the match
/// thread, played on her as she is drawn (`SinkingScene`).
pub struct SinkingShow {
    config: Arc<MatchConfig>,
    shared: Arc<Shared>,
    bergs: Option<Arc<Bergs>>,
    pub scene: SinkingScene,
    steps: Vec<Step>,
}

impl SinkingShow {
    /// Her sinking for a match's config; the iceberg drawn from `bergs` where given.
    pub fn new(config: &Arc<MatchConfig>, bergs: Option<Bergs>) -> Self {
        SinkingShow {
            config: Arc::clone(config),
            shared: Arc::default(),
            bergs: bergs.map(Arc::new),
            scene: SinkingScene::new(config.match_seed as u64),
            steps: Vec::new(),
        }
    }

    /// The match thread's half, to be told of each step (`MatchLoop::sinking`).
    pub fn ticker(&self) -> SinkingTick {
        SinkingTick {
            config: Arc::clone(&self.config),
            shared: Arc::clone(&self.shared),
            bergs: self.bergs.clone(),
            fx: None,
            plan: None,
        }
    }

    /// A frame: what the match thread published since the last, played on her as drawn
    /// between two ticks. The plan, the first time it comes.
    pub fn show(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        eye: Eye,
    ) -> Option<Arc<SinkingPlan>> {
        let mut fresh = None;
        {
            let mut published = self.shared.published();
            if self.scene.plan().is_none() {
                if let Some(plan) = &published.plan {
                    fresh = Some(Arc::clone(plan));
                }
            }
            self.steps.clear();
            self.steps.extend(published.steps.drain(..));
        }
        if let Some(plan) = &fresh {
            self.scene.set_plan(Arc::clone(plan));
        }
        self.scene.show(&self.steps, then, now, alpha, eye);
        self.scene.place_rings(&self.config, then, now, alpha, &eye);
        self.scene.place_bonuses(&self.config, then, now, alpha);
        self.scene.place_leaves(&self.config, then, now, alpha);
        fresh
    }

    /// The world matrix of the piece of her standing that an x along her lies on, as drawn
    /// between two ticks: for what the client hangs on her in her ship space (her fittings,
    /// her lamps) to go with the piece it is on once she parts.
    pub fn matrix_along(&self, then: &Seen, now: &Seen, alpha: f64, x: f32) -> Mat4 {
        let piece = match self.scene.plan() {
            Some(plan) => plan.along(&scene::standing(now), x as f64),
            None => 0,
        };
        scene::piece_matrix(then, now, piece, alpha)
    }

    /// The piece of her standing that an x along her lies on (`matrix_along`'s), by its number.
    pub fn piece_along(&self, now: &Seen, x: f32) -> i32 {
        match self.scene.plan() {
            Some(plan) => plan.along(&scene::standing(now), x as f64),
            None => 0,
        }
    }

    /// How many pieces her plan has (her whole ship the first); one before it comes.
    pub fn piece_count(&self) -> usize {
        self.scene.plan().map_or(1, |plan| plan.pieces().max(1))
    }
}

/// Her sinking on the window thread: `SinkingShow` and its draw items.
pub struct SinkingView {
    pub show: SinkingShow,
    gpu: gpu::SinkingGpu,
    building: Option<JoinHandle<Bodies>>,
    /// The berg of her plan while it is being carved: uploaded once it is.
    berg: Option<Arc<Iceberg>>,
}

impl SinkingView {
    /// At load, on the render thread: `paints` her paints' materials in `ShipPaint`'s order
    /// (`paints::materials`, as her body was uploaded in). The iceberg's models are read here.
    pub fn new(r: &mut Renderer, config: &Arc<MatchConfig>, paints: Vec<MaterialHandle>) -> Self {
        let bergs = plan::read_bergs(&crate::kit::models_dir());
        if bergs.is_none() {
            log::warn!("sinking: no icebergs.glb, no iceberg drawn");
        }
        SinkingView {
            show: SinkingShow::new(config, bergs),
            gpu: gpu::SinkingGpu::new(
                r,
                paints,
                gpu::ring_size(&config.ship),
                config
                    .bonus_rules
                    .as_ref()
                    .map_or(&[], |rules| &rules.kinds[..]),
            ),
            building: None,
            berg: None,
        }
    }

    /// The match thread's half (`MatchLoop::sinking`), given once the match is made.
    pub fn ticker(&self) -> SinkingTick {
        self.show.ticker()
    }

    /// Whether her pieces' bodies, or the berg, are still being built or uploaded (a shot waits
    /// for them).
    #[cfg(feature = "dev")]
    pub fn settling(&self) -> bool {
        self.building.is_some()
            || self.berg.is_some()
            || self.gpu.uploading()
            || self.show.scene.water.waiting()
    }

    /// Where her whole ship stands tick by tick (ADR 0048), once her plan has come.
    pub fn track(&self) -> Option<&plan::Track> {
        self.show.scene.plan().map(|plan| &plan.track)
    }

    /// Whether her body is drawn here, piece by piece (`frame` adds it): the client stops
    /// drawing the body it drew at load once this holds.
    pub fn draws_body(&self) -> bool {
        self.gpu.bodies_ready()
    }

    /// A frame: her sinking as drawn `alpha` of the way from `then` to `now`, seen from `eye`.
    /// Adds her pieces' bodies (once `draws_body`), her decks' wrecks, the debris, the rents,
    /// the wreckage afloat and the iceberg to `out`; her fires to `lights`; the particles to
    /// `sprites`.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        r: &mut Renderer,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        eye: Eye,
        out: &mut Vec<DrawItem>,
        lights: &mut Vec<LocalLight>,
        sprites: &mut Vec<Sprite>,
    ) {
        let t0 = std::time::Instant::now();
        // Her water's ripples run on the match's clock, so a moment of it always shows the same.
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        r.clock = (tick * sim::ticks::Ticks::SECONDS_PER_TICK) as f32;
        let swell = r.ocean.as_ref().map(swell_of);
        self.show.scene.set_sea(swell, r.time);
        let shown = self.show.show(then, now, alpha, eye);
        let t1 = t0.elapsed();
        if let Some(plan) = shown {
            self.berg = plan.iceberg.clone();
            if plan.redraws_body() {
                let plan = Arc::clone(&plan);
                self.building = std::thread::Builder::new()
                    .name("sinking bodies".into())
                    .spawn(move || Bodies::of(&plan, &bodies::half_threads))
                    .ok();
            }
        }
        // The berg is carved off the match's and the window's threads; drawn once it is.
        if let Some(berg) = self.berg.take_if(|berg| berg.carved()) {
            self.gpu.take_iceberg(r, &berg);
        }
        if self.building.as_ref().is_some_and(JoinHandle::is_finished) {
            if let Some(Ok(bodies)) = self.building.take().map(JoinHandle::join) {
                self.gpu.take_bodies(bodies);
            }
        }
        let t2 = t0.elapsed();
        self.gpu.upload_some(r);
        let t3 = t0.elapsed();
        let laid = self.show.scene.take_laid();
        self.gpu.lay_rents(r, &self.show.scene.rents, &laid);
        let t4 = t0.elapsed();
        let frame = &self.show.scene.frame;
        self.gpu.items(frame, out, lights);
        sprites.extend_from_slice(&frame.sprites);
        let water = &self.show.scene.water;
        self.gpu.water.draw(r, water, out);
        lights.extend(water.pocket_light());
        let t5 = t0.elapsed();
        if t5.as_secs_f64() > 0.02 && std::env::var_os("PROFILE").is_some() {
            log::info!(
                "sinking frame: show {t1:?}, plan {:?}, upload {:?}, rents {:?}, items+water {:?}",
                t2 - t1,
                t3 - t2,
                t4 - t3,
                t5 - t4
            );
        }
    }

    /// Frees everything it put on the GPU (ADR 0016): her pieces' bodies, her decks, the rents,
    /// the debris', the wreckage's, the berg's and her water's meshes and its own looks — not
    /// her paints, which were given it. Call it before dropping it for another ship's.
    pub fn free(mut self, r: &mut Renderer) {
        if let Some(building) = self.building.take() {
            let _ = building.join();
        }
        self.gpu.free(r);
    }

    /// The foam lying on the sea this frame, for the ocean to draw.
    pub fn foam(&self) -> &[FoamPatch] {
        &self.show.scene.frame.foam
    }

    /// Swimmers' wakes laid on the sea with the splashes' foam (`SinkingScene::lay_wakes`).
    pub fn lay_wakes(&mut self, wakes: &[drawing::people_fx::Wake]) {
        self.show.scene.lay_wakes(wakes);
    }

    /// See [`SinkingShow::matrix_along`].
    pub fn matrix_along(&self, then: &Seen, now: &Seen, alpha: f64, x: f32) -> Mat4 {
        self.show.matrix_along(then, now, alpha, x)
    }

    /// See [`SinkingShow::piece_along`].
    pub fn piece_along(&self, now: &Seen, x: f32) -> i32 {
        self.show.piece_along(now, x)
    }

    /// See [`SinkingShow::piece_count`].
    pub fn piece_count(&self) -> usize {
        self.show.piece_count()
    }
}

/// The ocean's waves as the wreckage afloat rides them (`drawing::swell`): the renderer's own,
/// copied.
pub fn swell_of(ocean: &OceanSettings) -> Swell {
    Swell {
        level: ocean.sea_level,
        wind: ocean.wind_dir.normalize_or(glam::Vec2::X),
        waves: ocean
            .waves()
            .iter()
            .map(|w| Wave {
                dir: w.dir,
                k: w.k,
                omega: w.omega,
                amplitude: w.amplitude,
                steepness: w.steepness,
                phase: w.phase,
            })
            .collect(),
        fade_start: ocean.fade_start,
        fade_end: ocean.fade_end,
    }
}

/// The eye of a frame: its world point, the way it looks, and the seat looked out of (none
/// for the free camera).
pub fn eye(at: Vec3, looking: Vec3, seat: Option<usize>) -> Eye {
    Eye { at, looking, seat }
}
