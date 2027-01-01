//! Her sinking drawn: [`SinkingTick`] on the match thread, [`SinkingView`] on the window's.

pub mod bodies;
pub mod broken_ice;
pub mod coals;
pub mod gpu;
pub mod ice_look;
pub mod lifts;
pub mod plan;
pub mod scene;
pub mod tick;
pub mod water;
pub mod water_look;

#[cfg(test)]
pub(crate) mod tests;

use crate::seen::{Between, Seen};
use bodies::Bodies;
use drawing::fx_cue::FxCue;
use drawing::iceberg::Stream;
use drawing::sprites::{FoamPatch, Sprite, SpriteLook};
use drawing::swell::{Swell, Wave};
use drawing::torn_end::Cut;
use glam::{Mat4, Vec3};
use lifts::{LiftLooks, Lifts};
use plan::{Bergs, SinkingPlan};
use scene::{Eye, SinkingScene};
use shoal_jobs::Task;
use shoal_render::{DrawItem, LocalLight, MaterialHandle, OceanSettings, Renderer};
use sim::match_config::MatchConfig;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
pub use tick::SinkingTick;

#[derive(Clone, Debug)]
pub struct Played {
    pub cue: FxCue,
    pub piece: i32,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub tick: i32,
    pub cues: Vec<Played>,
    /// The decks given way by the step (nothing lands on one).
    pub collapsed: Vec<String>,
    /// Per fire of the plan, how much of its light it gives (`furnaces::burning`).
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

/// The window thread's half, renderer apart.
pub struct SinkingShow {
    config: Arc<MatchConfig>,
    shared: Arc<Shared>,
    bergs: Option<Arc<Bergs>>,
    pub scene: SinkingScene,
    pub lifts: Lifts,
    steps: Vec<Step>,
}

impl SinkingShow {
    pub fn new(config: &Arc<MatchConfig>, bergs: Option<Arc<Bergs>>) -> Self {
        SinkingShow {
            config: Arc::clone(config),
            shared: Arc::default(),
            bergs,
            scene: SinkingScene::new(config.match_seed as u64),
            lifts: Lifts::new(&config.ship),
            steps: Vec::new(),
        }
    }

    /// The match thread's half (`MatchLoop::sinking`).
    pub fn ticker(&self) -> SinkingTick {
        SinkingTick {
            config: Arc::clone(&self.config),
            shared: Arc::clone(&self.shared),
            bergs: self.bergs.clone(),
            fx: None,
            // The same for each match of its config: made once, not at each cut or seek.
            plan: self.scene.plan().cloned(),
        }
    }

    /// For its match made again at another moment: nothing of it is shown until `follow`.
    pub fn ticker_aside(&self) -> SinkingTick {
        SinkingTick {
            shared: Arc::default(),
            ..self.ticker()
        }
    }

    /// The match `ticker` is told of, from where it stands now; what was thrown before is gone.
    pub fn follow(&mut self, ticker: &SinkingTick) {
        self.shared = Arc::clone(&ticker.shared);
        self.scene.seek();
    }

    /// The steps told and not shown yet, each tick's cues.
    #[cfg(test)]
    pub fn told(&self) -> Vec<(i32, Vec<FxCue>)> {
        let published = self.shared.published();
        let cues = |step: &Step| step.cues.iter().map(|played| played.cue.clone()).collect();
        let steps = published.steps.iter();
        steps.map(|step| (step.tick, cues(step))).collect()
    }

    /// Plays what the match thread published since the last frame; the plan, the first time.
    pub fn show(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        eye: Eye,
    ) -> Option<Arc<SinkingPlan>> {
        let fresh = self.take_plan();
        {
            let mut published = self.shared.published();
            self.steps.clear();
            self.steps.extend(published.steps.drain(..));
        }
        self.scene.show(&self.steps, then, now, alpha, eye);
        self.scene.place_rings(&self.config, then, now, alpha, &eye);
        self.scene.place_props(&self.config, then, now, alpha);
        self.scene.place_bonuses(&self.config, then, now, alpha);
        self.scene.place_leaves(&self.config, then, now, alpha);
        let plan = self.scene.plan().map(Arc::as_ref);
        self.lifts.place(plan, then, now, alpha, &eye);
        fresh
    }

    /// Her plan, the first time the match thread has published it.
    pub fn take_plan(&mut self) -> Option<Arc<SinkingPlan>> {
        if self.scene.plan().is_some() {
            return None;
        }
        let plan = self.shared.published().plan.clone()?;
        self.scene.set_plan(Arc::clone(&plan));
        Some(plan)
    }

    /// The world matrix of the standing piece at x, so her fittings and lamps go with it.
    pub fn matrix_along(&self, then: &Seen, now: &Seen, alpha: f64, x: f32) -> Mat4 {
        let piece = match self.scene.plan() {
            Some(plan) => plan.along(&scene::standing(now), x as f64),
            None => 0,
        };
        scene::piece_matrix(then, now, piece, alpha)
    }

    /// The world matrix of the standing piece a world point is on, else nearest along her.
    pub fn matrix_about(&self, then: &Seen, now: &Seen, alpha: f64, point: Vec3) -> Mat4 {
        let Some(plan) = self.scene.plan() else {
            return scene::piece_matrix(then, now, 0, alpha);
        };
        let off = |piece: i32| {
            let matrix = scene::piece_matrix(then, now, piece, alpha);
            let local = matrix.inverse().transform_point3(point);
            let past = plan.spans.get(piece as usize).map_or(0.0, |span| {
                let along = local.x as f64;
                (span.x - along).max(along - span.y).max(0.0) as f32
            });
            (Vec3::new(past, local.y, local.z).length_squared(), matrix)
        };
        (scene::standing(now).into_iter().map(off))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or_else(
                || scene::piece_matrix(then, now, 0, alpha),
                |(_, matrix)| matrix,
            )
    }

    pub fn piece_along(&self, now: &Seen, x: f32) -> i32 {
        match self.scene.plan() {
            Some(plan) => plan.along(&scene::standing(now), x as f64),
            None => 0,
        }
    }

    /// One before the plan comes.
    pub fn piece_count(&self) -> usize {
        self.scene.plan().map_or(1, |plan| plan.pieces().max(1))
    }

    /// ADR 0048.
    pub fn track(&self) -> Option<&plan::Track> {
        self.scene.plan().map(|plan| &plan.track)
    }
}

pub struct SinkingView {
    pub show: SinkingShow,
    gpu: gpu::SinkingGpu,
    lifts: LiftLooks,
    building: Option<Task<Bodies>>,
    /// Carved and its levels made on a thread of its own, uploaded once done.
    berg: Option<Task<gpu::BergMade>>,
    pub left_out: LeftOut,
}

/// What a film leaves out of the match its shot is played in.
#[derive(Clone, Copy, Debug, Default)]
pub struct LeftOut {
    pub berg: bool,
    pub bonuses: bool,
    /// The lookouts', where the shot has one of its own.
    pub bell: bool,
    /// Her vents': puffs of a small ship's, from afar balls on the Titanic.
    pub steam: bool,
    /// What she throws as she breaks, a plank or a crate at a time: a toy's, of a ship so large.
    pub thrown: bool,
    /// What the sea throws off her side: a film's bow has its own.
    pub spray: bool,
    /// What hangs at her torn ends: a film has its own, made for one break (`film_tear.py`).
    pub torn: bool,
    /// What glows in her boiler fronts: a film's stokehold has its own.
    pub coals: bool,
}

impl LeftOut {
    fn keeps(&self, sprite: &Sprite) -> bool {
        !self.steam || sprite.inside || sprite.look != SpriteLook::Steam
    }
}

impl SinkingView {
    /// `paints` in `ShipPaint`'s order, as her body was uploaded; no `finishes`: plain cylinders.
    pub fn new(
        r: &mut Renderer,
        config: &Arc<MatchConfig>,
        paints: Vec<MaterialHandle>,
        finishes: Option<&crate::kit::Finishes>,
    ) -> Self {
        let bergs = plan::bergs();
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
                finishes,
            ),
            lifts: LiftLooks::new(r, finishes),
            building: None,
            berg: None,
            left_out: LeftOut::default(),
        }
    }

    pub fn ticker(&self) -> SinkingTick {
        self.show.ticker()
    }

    /// A shot, or the intro's card, waits while this holds.
    pub fn settling(&self) -> bool {
        self.held_by().is_some()
    }

    /// What is still to be made of her drawing.
    pub fn held_by(&self) -> Option<&'static str> {
        let held = [
            (self.building.is_some(), "her torn body"),
            (self.berg.is_some(), "her berg"),
            (self.gpu.uploading(), "an upload"),
            (self.show.scene.water.waiting(), "her water"),
        ];
        held.iter().find(|(holds, _)| *holds).map(|(_, what)| *what)
    }

    /// Her plan taken in ahead of her frame, so her placing sees it the first frame it comes.
    pub fn take_plan(&mut self, r: &Renderer) {
        if let Some(plan) = self.show.take_plan() {
            self.build_for(r, &plan);
        }
    }

    fn build_for(&mut self, r: &Renderer, plan: &Arc<SinkingPlan>) {
        let making = r.lod_making();
        self.berg = (plan.iceberg.clone())
            .filter(|_| !self.left_out.berg)
            .map(|berg| Task::spawn("berg levels", move || gpu::BergMade::of(berg, making)));
        if plan.redraws_body() {
            let (plan, making) = (Arc::clone(plan), Some(r.lod_making()));
            let torn = !self.left_out.torn;
            self.building = Some(Task::spawn("sinking bodies", move || {
                Bodies::of(&plan, torn, &drawing::bodywork::half_threads, making)
            }));
        }
    }

    /// What was made off this thread, some of it uploaded a frame; the berg is drawn once carved.
    pub fn take_made(&mut self, r: &mut Renderer) {
        if let Some(Some(made)) = self.berg.take_if(|berg| berg.is_done()).map(|b| b.take()) {
            match made {
                Ok(made) => self.gpu.take_iceberg(made),
                Err(why) => log::error!("sinking: no iceberg drawn, its carving failed: {why}"),
            }
        }
        let built = self.building.take_if(|building| building.is_done());
        match built.and_then(|built| built.take()) {
            Some(Ok(bodies)) => self.gpu.take_bodies(bodies),
            Some(Err(why)) => {
                log::error!("sinking: she is drawn whole, her torn body failed: {why}");
            }
            None => {}
        }
        self.gpu.upload_some(r);
    }

    /// Where the pieces standing are cut; none while she is whole.
    pub fn cuts(&self, now: &Seen) -> Vec<Cut> {
        let Some(plan) = self.show.scene.plan().filter(|_| !self.left_out.torn) else {
            return Vec::new();
        };
        let standing = scene::standing(now).into_iter();
        let cuts = standing.filter_map(|piece| plan.cuts.get(piece as usize));
        cuts.flatten().copied().collect()
    }

    /// Once this holds, the client stops drawing the body it drew at load.
    pub fn draws_body(&self) -> bool {
        self.gpu.bodies_ready()
    }

    pub fn frame(
        &mut self,
        r: &mut Renderer,
        between: Between,
        eye: Eye,
        out: &mut Vec<DrawItem>,
        lights: &mut Vec<LocalLight>,
        sprites: &mut Vec<Sprite>,
    ) {
        let Between { then, now, alpha } = between;
        let t0 = shoal_os::time::Instant::now();
        // Her water's ripples run on the match's clock, so a moment of it always shows the same.
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        r.clock = (tick * sim::ticks::Ticks::SECONDS_PER_TICK) as f32;
        let swell = r.ocean.as_ref().map(swell_of);
        self.show.scene.set_sea(swell, r.time);
        self.show.scene.throws_unseen = self.left_out.thrown;
        self.show.scene.sides_dry = self.left_out.spray;
        let seen_from = eye.at;
        let shown = self.show.show(then, now, alpha, eye);
        let t1 = t0.elapsed();
        if let Some(plan) = shown {
            self.build_for(r, &plan);
        }
        self.take_made(r);
        let t2 = t0.elapsed();
        let laid = self.show.scene.take_laid();
        self.gpu.lay_rents(r, &self.show.scene.rents, &laid);
        let t4 = t0.elapsed();
        let frame = &mut self.show.scene.frame;
        if self.left_out.berg {
            frame.iceberg = None;
        }
        if self.left_out.bonuses {
            frame.bonuses.clear();
        }
        if self.left_out.coals {
            frame.fires.iter_mut().for_each(|fire| fire.front = None);
        }
        self.gpu.items(frame, out, lights);
        self.lifts.items(&self.show.lifts, out);
        lights.extend(self.show.lifts.lights());
        let left_out = self.left_out;
        sprites.extend(frame.sprites.iter().filter(|sprite| left_out.keeps(sprite)));
        coals::flames(&frame.fires, seen_from, f64::from(r.clock), sprites);
        let water = &self.show.scene.water;
        self.gpu.water.draw(r, water, out);
        lights.extend(water.pocket_light());
        let t5 = t0.elapsed();
        if t5.as_secs_f64() > 0.02 && std::env::var_os("PROFILE").is_some() {
            log::info!(
                "sinking frame: show {t1:?}, plan and upload {:?}, rents {:?}, items+water {:?}",
                t2 - t1,
                t4 - t2,
                t5 - t4
            );
        }
    }

    /// Frees all it put on the GPU but her paints, which were given it (ADR 0016).
    pub fn free(mut self, r: &mut Renderer) {
        if let Some(building) = self.building.take() {
            let _ = building.wait();
        }
        self.lifts.free(r);
        self.gpu.free(r);
    }

    /// The sea as it goes by her; none where nothing strikes her, or before her plan comes.
    pub fn stream(&self, tick: f64) -> Option<Stream> {
        let plan = self.show.scene.plan()?;
        Some(plan.iceberg.as_ref()?.stream(tick))
    }

    pub fn foam(&self) -> &[FoamPatch] {
        &self.show.scene.frame.foam
    }

    /// Metres of water drawn over a point of a piece's ship space; `None` away from the eye's decks.
    pub fn water_over(&self, piece: i32, at: Vec3) -> Option<f32> {
        self.show.scene.water.over(piece, at)
    }

    pub fn stirs(&self, out: &mut Vec<drawing::sea_stir::Stir>) {
        self.show.scene.stirs(out);
    }
}

/// The renderer's waves, copied for the wreckage afloat to ride (`drawing::swell`).
pub fn swell_of(ocean: &OceanSettings) -> Swell {
    Swell {
        level: ocean.sea_level,
        wind: ocean.wind_dir.normalize_or(glam::Vec2::X),
        waves: ocean.waves().iter().map(wave).collect(),
        going: ocean.going,
        fade_start: ocean.fade_start,
        fade_end: ocean.fade_end,
    }
}

/// `Swell::height_with`'s.
pub fn fine_swell_of(ocean: &OceanSettings) -> Vec<Wave> {
    ocean.fine_waves().iter().map(wave).collect()
}

fn wave(w: &shoal_render::Wave) -> Wave {
    Wave {
        dir: w.dir,
        k: w.k,
        omega: w.omega,
        amplitude: w.amplitude,
        steepness: w.steepness,
        phase: w.phase,
    }
}

/// `seat`: none for the free camera.
pub fn eye(at: Vec3, looking: Vec3, seat: Option<usize>) -> Eye {
    Eye { at, looking, seat }
}
