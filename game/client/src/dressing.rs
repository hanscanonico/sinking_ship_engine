//! Her drawing, built once a ship: CPU half on a thread, GPU half sewn on the window's.

use crate::match_loop::Shown;
use crate::{afloat, crash, daylight, deck_lamps, dry, far, fitted, kit, lamps, lit_panes};
use crate::{night, paints, people, railings, sinking, spray, swinging, view};
use glam::{Mat4, Vec3};
use shoal_jobs::{JobPool, Task};
use shoal_render::{Camera, DrawItem, MaterialHandle, Renderer};
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use std::sync::{Arc, OnceLock};

/// Before a match, her whole on her waterline.
pub struct Placed<'a> {
    pub ship: Mat4,
    pub sinking: Option<&'a sinking::SinkingView>,
    pub game: Option<&'a Shown>,
    pub alpha: f64,
}

impl Placed<'_> {
    /// The piece `x` along her lies on.
    pub fn piece(&self, x: f32) -> Mat4 {
        match (self.sinking, self.game) {
            (Some(view), Some(game)) => view.matrix_along(&game.then, &game.now, self.alpha, x),
            _ => self.ship,
        }
    }
}

#[derive(Default)]
pub struct Dressing {
    pub ship: String,
    pub body: Vec<DrawItem>,
    pub fittings: Option<far::FarFittings>,
    pub railings: Option<railings::Railings>,
    pub swinging: Option<swinging::Swinging>,
    pub lamps: Option<lamps::Lamps>,
    pub daylight: Option<daylight::Daylight>,
    pub lit_panes: Option<lit_panes::LitPanesView>,
    pub deck_lamps: Option<deck_lamps::DeckLamps>,
    /// ADR 0042, in her ship space.
    pub glow_line: Option<night::GlowLine>,
    /// Her livery over them (ADR 0038).
    pub paints: Option<Vec<MaterialHandle>>,
    /// As last written (`paints::ports_lit`); below zero before any.
    pub ports_lit: f32,
    /// ADR 0043: written as her ports are.
    pub lit_with_her_ports: Vec<(MaterialHandle, Vec3)>,
    /// The bonuses aboard are drawn in the materials her fittings were made in.
    pub finishes: Option<kit::Finishes>,
    /// Her body and fittings, freed with her.
    pub ship_added: Option<shoal_render::Added>,
    pub dry: dry::DryHull,
    /// ADR 0048.
    pub afloat: afloat::HullPlan,
}

impl Dressing {
    pub fn free(self, r: &mut Renderer) {
        if let Some(added) = &self.ship_added {
            r.free_added(added);
        }
        if let Some(railings) = self.railings {
            railings.free(r);
        }
    }

    /// `whole`: her body as one, not her sinking's pieces; fittings placed on `pool` (ADR 0044).
    pub fn drawn(
        &mut self,
        at: &Placed,
        whole: bool,
        eye: Vec3,
        items: &mut Vec<DrawItem>,
        pool: Option<&JobPool>,
    ) {
        if whole {
            items.extend(self.body.iter().map(|item| DrawItem {
                transform: at.ship,
                wet: sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
        if let Some(fittings) = &mut self.fittings {
            fittings.drawn(at.ship, |x| at.piece(x), eye, items, pool);
        }
        if let Some(railings) = &self.railings {
            railings.drawn(|x| at.piece(x), items);
        }
    }

    /// Before a match, her panes lit as she rests.
    pub fn lit_and_lamps(
        &self,
        at: &Placed,
        layout: &ShipLayout,
        mains: f32,
        items: &mut Vec<DrawItem>,
    ) {
        let piece = |x: f32| at.piece(x);
        if let Some(lamps) = &self.deck_lamps {
            lamps.drawn(piece, mains, items);
        }
        if let Some(panes) = &self.lit_panes {
            match at.game {
                Some(game) => panes.drawn(&game.now.pose, piece, items),
                None => panes.drawn(&resting(layout), piece, items),
            }
        }
    }

    /// Swung on to the time drawn.
    pub fn swing(&mut self, at: &Placed, eye: Vec3, items: &mut Vec<DrawItem>) {
        let Some(swinging) = &mut self.swinging else {
            return;
        };
        let lamps = &self.lamps;
        let glow = |lamp: usize| lamps.as_ref().map_or(0, |lamps| lamps.glow(lamp));
        let ship = at.ship;
        match (at.sinking, at.game) {
            (Some(view), Some(game)) => {
                let (then, now) = (&game.then, &game.now);
                let count = view.piece_count();
                let at_tick: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(now, now, piece, 1.0))
                    .collect();
                let seconds = |tick: f64| tick * sim::ticks::Ticks::SECONDS_PER_TICK;
                swinging.tick(now.tick, seconds(now.tick as f64), &at_tick);
                let pieces: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(then, now, piece, at.alpha))
                    .collect();
                let tick = then.tick as f64 + at.alpha * (now.tick - then.tick) as f64;
                swinging.drawn(
                    &swinging::Her {
                        seconds: Some(seconds(tick)),
                        ship,
                        pieces: &pieces,
                        piece_of: &|x| view.piece_along(now, x).max(0) as usize,
                        eye,
                        glow: &glow,
                    },
                    items,
                );
            }
            _ => swinging.drawn(
                &swinging::Her {
                    seconds: None,
                    ship,
                    pieces: &[ship],
                    piece_of: &|_| 0,
                    eye,
                    glow: &glow,
                },
                items,
            ),
        }
    }

    /// `deck`: her mains' share of her deck lights' light; none, no deck lights.
    pub fn lights(
        &mut self,
        at: &Placed,
        camera: &Camera,
        deck: Option<f32>,
    ) -> Vec<shoal_render::LocalLight> {
        let piece = |x: f32| at.piece(x);
        let swinging = &self.swinging;
        let hung = |lamp: usize| swinging.as_ref().and_then(|s| s.lamp(lamp));
        let mut lights = match &mut self.lamps {
            Some(lamps) => lamps.lights(at.ship, piece, camera, hung),
            None => Vec::new(),
        };
        if let (Some(lamps), Some(mains)) = (&self.deck_lamps, deck) {
            lights.extend(lamps.lights(piece, camera, mains));
        }
        lights
    }

    /// ADR 0045; none with no match shown.
    pub fn light_rooms(&self, r: &mut Renderer, at: &Placed, camera: &Camera) {
        let (Some(daylight), Some(game)) = (&self.daylight, at.game) else {
            daylight::none(r);
            return;
        };
        let (rooms, apertures) = daylight.lights(&game.now.pose, at.ship, |x| at.piece(x), camera);
        r.set_rooms(&rooms, &apertures);
    }

    pub fn dry_boxes(&self, at: &Placed) -> Vec<shoal_render::DryBox> {
        self.dry.holds(|x| at.piece(x))
    }

    /// ADR 0048; none once she has parted, the sea's foam being her whole hull's.
    pub fn hull_afloat(&self, at: &Placed) -> Option<shoal_render::HullAfloat> {
        match (at.sinking, at.game) {
            (Some(view), Some(game)) => {
                if !drawing::wetness::whole(&game.now.pose) {
                    return None;
                }
                let tick =
                    game.then.tick as f64 + (game.now.tick - game.then.tick) as f64 * at.alpha;
                self.afloat
                    .afloat(at.ship, view.track().map(|track| (track, tick)))
            }
            _ => self.afloat.afloat(at.ship, None),
        }
    }

    /// ADR 0043; her shell's materials rewritten only past `paints::PORTS_SETTLED`.
    pub fn light_ports(&mut self, r: &mut Renderer, sun: f32, mains: f32, lit: f32) -> bool {
        let Some(paints) = &self.paints else {
            return false;
        };
        if let Some(panes) = &mut self.lit_panes {
            panes.light(r, sun, mains);
        }
        if (lit - self.ports_lit).abs() < paints::PORTS_SETTLED {
            return true;
        }
        self.ports_lit = lit;
        for paint in [drawing::ShipPaint::Hull, drawing::ShipPaint::HullBottom] {
            let material = paints[paint.index()];
            let mut desc = r.material_desc(material).clone();
            if let Some(block) = desc.extension.as_mut() {
                crate::livery::light(block, lit);
                r.update_material(material, &desc);
            }
        }
        for &(material, glow) in &self.lit_with_her_ports {
            let mut desc = r.material_desc(material).clone();
            desc.emissive = glow * lit;
            r.update_material(material, &desc);
        }
        true
    }

    pub fn light_lamps(&mut self, pose: &sim::ship_pose::ShipPose, seconds: f64) {
        if let Some(lamps) = &mut self.lamps {
            lamps.tick(pose, seconds);
        }
        if let Some(deck) = &mut self.deck_lamps {
            deck.tick(pose, seconds);
        }
    }

    /// Her paints' materials over `uploaded`.
    fn sewn(r: &mut Renderer, prepared: Prepared, uploaded: &paints::Uploaded) -> Dressing {
        let t = std::time::Instant::now();
        let Prepared {
            config,
            body,
            kit,
            gathered,
            levels,
            lamps,
            daylight,
            dry,
            afloat,
            glow_line,
            took,
        } = prepared;
        let mut her = Dressing {
            ship: config.ship.resource_name.clone(),
            ..Dressing::default()
        };
        // Added from here is freed with her; her paints' textures, uploaded before, are kept.
        r.record_added();
        let livery = drawing::livery::ShipLivery::of(&config.ship);
        let paints = paints::ship_materials(r, uploaded, Some(&livery));
        her.paints = Some(paints.clone());
        her.ports_lit = -1.0;
        her.body = crate::body::upload_chunked(r, &body, Mat4::IDENTITY, &paints);
        let dressed = sew_fittings(r, &kit, &gathered, levels, &lamps, daylight);
        her.lit_with_her_ports = dressed.lit_with_her_ports;
        her.finishes = Some(dressed.gpu.finishes(Arc::clone(&kit)));
        her.fittings = Some(far::FarFittings::of(r, dressed.still));
        log::info!(
            "{} cells' panes glow as they are lit",
            dressed.panes.count()
        );
        her.lit_panes = Some(dressed.panes);
        let mut deck = deck_lamps::DeckLamps::new(r, &config.ship, config.rules.railing_height);
        // Lit as she rests, before any match.
        deck.tick(&resting(&config.ship), 0.0);
        log::info!("{} lights on her open decks", deck.count());
        her.deck_lamps = Some(deck);
        her.glow_line = glow_line;
        let (pendants, hung) = dressed.hanging;
        her.swinging = Some(swinging::Swinging::new(dressed.hinged).with_lamps(pendants, hung));
        her.daylight = Some(dressed.daylight);
        her.lamps = Some(lamps);
        her.dry = dry;
        log::info!("her hull held dry in {} boxes", her.dry.count());
        her.afloat = afloat;
        her.ship_added = Some(r.take_added());
        // After `ship_added`: their bins are rebuilt as spans break, freed by `Railings::free`.
        let railings =
            railings::Railings::new(r, &config.ship, config.rules.railing_height, &paints);
        log::info!("{} railing spans", railings.count());
        her.railings = Some(railings);
        log::info!(
            "{}: prepared off the window in {took:?}, sewn on it in {:?}",
            her.ship,
            t.elapsed()
        );
        her
    }
}

/// Her drawing's CPU half, made off the window thread.
pub(crate) struct Prepared {
    config: Arc<MatchConfig>,
    body: crate::body::Chunked,
    kit: Arc<kit::ModelKit>,
    gathered: fitted::Gathered,
    /// Empty unless the renderer's making was given.
    levels: kit::Levels,
    lamps: lamps::Lamps,
    daylight: daylight::Daylight,
    dry: dry::DryHull,
    afloat: afloat::HullPlan,
    glow_line: Option<night::GlowLine>,
    took: std::time::Duration,
}

impl Prepared {
    /// With the renderer's `making`, the levels of detail too (ADR 0085).
    fn of(
        config: Arc<MatchConfig>,
        pool: &JobPool,
        making: Option<shoal_render::LodMaking>,
    ) -> Result<Prepared, String> {
        let t = std::time::Instant::now();
        let layout = &config.ship;
        let built = crate::body::build(layout);
        let (corners, triangles) = built.counts();
        let (inner_corners, inner_triangles) = built.indoor.as_ref().map_or((0, 0), |b| b.counts());
        let body = match making {
            Some(making) => {
                crate::body::chunked_with_levels(&built, making, &drawing::bodywork::threads)
            }
            None => crate::body::chunked(&built),
        };
        log::info!(
            "{}: {corners} + {inner_corners} indoor corners, {triangles} + {inner_triangles} indoor triangles, built in {:?}",
            layout.resource_name,
            t.elapsed()
        );
        let lamps = plan_lamps(layout);
        let kit = model_kit()?;
        let gathered = gather(&config, &kit, pool);
        let levels = making.map_or_else(kit::Levels::default, |making| {
            let t = std::time::Instant::now();
            let levels = fitted::levels(&gathered, &kit, making, pool);
            log::info!(
                "fittings: {} meshes' levels made in {:?}",
                levels.len(),
                t.elapsed()
            );
            levels
        });
        let daylight = daylight::Daylight::new(layout, gathered.panes.clone());
        let (rooms, openings) = daylight.count();
        log::info!("{rooms} rooms let the day in by {openings} openings");
        Ok(Prepared {
            body,
            kit,
            gathered,
            levels,
            lamps,
            daylight,
            dry: dry::DryHull::of(layout),
            afloat: afloat::HullPlan::of(layout),
            glow_line: night::GlowLine::of(layout),
            took: t.elapsed(),
            config,
        })
    }
}

type Preparing = Task<Result<Prepared, String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dressed {
    Kept,
    /// Taken back from aside.
    Changed,
    /// To be worn once `Her::sew` finds it ready.
    Pending,
}

/// What lives as long as a ship and a seat count are shown.
#[derive(Default)]
pub struct Her {
    /// Ship and seats.
    dressed: Option<(String, i32)>,
    pending: Option<(Arc<MatchConfig>, Preparing)>,
    /// Uploaded once.
    uploaded: Option<paints::Uploaded>,
    pub worn: Dressing,
    /// Kept on the GPU while the menu shows another, so picking her back is a swap.
    spare: Option<Dressing>,
    pub sinking: Option<sinking::SinkingView>,
    pub spray: Option<spray::Spray>,
    pub figures: Option<view::Figures>,
    pub people: Option<people::People>,
}

impl Her {
    /// A match's end must leave none of her sinking behind the menu or for the next.
    pub fn fresh_sinking(&mut self, r: &mut Renderer, config: &Arc<MatchConfig>) {
        let Some(paints) = self.worn.paints.clone() else {
            return;
        };
        if let Some(last) = self.sinking.take() {
            last.free(r);
        }
        let finishes = self.worn.finishes.as_ref();
        self.sinking = Some(sinking::SinkingView::new(r, config, paints, finishes));
    }

    /// Made anew only for another ship or seat count, worn once [`Her::sew`] finds it ready.
    pub fn dress(
        &mut self,
        r: &mut Renderer,
        config: &Arc<MatchConfig>,
        pool: &Arc<JobPool>,
    ) -> Dressed {
        let ship = &config.ship.resource_name;
        // First: one prepared ahead of the renderer (`Her::prepare_ahead`) is sewn with them.
        self.load_once(r);
        match &mut self.pending {
            Some((wanted, _)) if wanted.ship.resource_name == *ship => {
                *wanted = Arc::clone(config);
                return Dressed::Pending;
            }
            // Another ship asked for meanwhile: what was being prepared is let go.
            _ => self.pending = None,
        }
        if self.dressed.as_ref().is_some_and(|(worn, _)| worn == ship) {
            self.wear(r, config, "kept");
            return Dressed::Kept;
        }
        if self.spare.as_ref().is_some_and(|spare| spare.ship == *ship) {
            let back = self.spare.take().unwrap_or_default();
            self.put_on(r, back);
            self.wear(r, config, "taken back");
            return Dressed::Changed;
        }
        self.prepare_ahead(config, pool, r.lod_making());
        Dressed::Pending
    }

    /// Needs no renderer, only its `making`, so the first ship's begins as the window is made.
    pub fn prepare_ahead(
        &mut self,
        config: &Arc<MatchConfig>,
        pool: &Arc<JobPool>,
        making: shoal_render::LodMaking,
    ) {
        let (wanted, pool) = (Arc::clone(config), Arc::clone(pool));
        let made = Task::spawn("dressing", move || {
            Prepared::of(wanted, &pool, Some(making))
        });
        self.pending = Some((Arc::clone(config), made));
    }

    /// The config she was dressed for, once worn.
    pub fn sew(&mut self, r: &mut Renderer) -> Option<Arc<MatchConfig>> {
        let prepared = self.pending.as_ref()?.1.take()?;
        let (config, _) = self.pending.take()?;
        self.sew_in(r, &config, prepared);
        Some(config)
    }

    fn sew_in(
        &mut self,
        r: &mut Renderer,
        config: &Arc<MatchConfig>,
        prepared: Result<Result<Prepared, String>, String>,
    ) {
        let prepared = prepared
            .and_then(|made| made)
            .unwrap_or_else(|why| crash::fatal(&format!("her drawing: {why}")));
        if let Some(uploaded) = &self.uploaded {
            let worn = Dressing::sewn(r, prepared, uploaded);
            self.put_on(r, worn);
            self.wear(r, config, "anew");
        }
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Whatever it takes, for a shot.
    #[cfg(feature = "dev")]
    pub fn dress_now(&mut self, r: &mut Renderer, config: &Arc<MatchConfig>, pool: &Arc<JobPool>) {
        if self.dress(r, config, pool) == Dressed::Pending {
            if let Some((config, task)) = self.pending.take() {
                self.sew_in(r, &config, task.wait());
            }
        }
    }

    fn load_once(&mut self, r: &mut Renderer) {
        if self.uploaded.is_none() {
            let textures = paints::PaintTextures::load()
                .unwrap_or_else(|e| crash::fatal(&format!("her paints' textures: {e}")));
            self.uploaded = Some(paints::upload(r, &textures));
        }
        if self.spray.is_none() {
            let spray = spray::Spray::new(r)
                .unwrap_or_else(|why| crash::fatal(&format!("the spray's pictures: {why}")));
            self.spray = Some(spray);
        }
    }

    /// The one worn put aside, the one aside before it freed.
    fn put_on(&mut self, r: &mut Renderer, dressing: Dressing) {
        let aside = std::mem::replace(&mut self.worn, dressing);
        let kept = aside.ship_added.is_some().then_some(aside);
        if let Some(spare) = std::mem::replace(&mut self.spare, kept) {
            spare.free(r);
        }
    }

    /// Her sinking drawn anew from its own seed and schedule, never the last config's.
    fn wear(&mut self, r: &mut Renderer, config: &Arc<MatchConfig>, how: &str) {
        let made = std::time::Instant::now();
        let wanted = (config.ship.resource_name.clone(), config.seats);
        let was = self.dressed.replace(wanted.clone());
        let seats_too = was.is_none_or(|was| was.1 != wanted.1);
        self.fresh_sinking(r, config);
        if seats_too {
            let seats = config.seats as usize;
            self.figures = Some(view::Figures::new(r, seats));
            self.people = Some(people::People::new(r, seats, (*config.rules).clone()));
        }
        if how != "kept" || seats_too {
            log::info!(
                "dressed {} for {} seats (her {how}, the seats {}) in {:?}",
                wanted.0,
                wanted.1,
                if seats_too { "anew" } else { "kept" },
                made.elapsed()
            );
        }
    }

    /// When a match is made: only the menu goes back and forth.
    pub fn free_spare(&mut self, r: &mut Renderer) {
        if let Some(spare) = self.spare.take() {
            spare.free(r);
        }
    }
}

pub(crate) fn plan_lamps(layout: &Arc<ShipLayout>) -> lamps::Lamps {
    let t = std::time::Instant::now();
    let lamps = lamps::Lamps::new(layout);
    log::info!("{} lamps planned in {:?}", lamps.count(), t.elapsed());
    lamps
}

/// In her own space.
pub fn waterline(layout: &ShipLayout) -> f32 {
    layout
        .structure
        .as_ref()
        .map_or(layout.freeboard, |s| s.waterline_y) as f32
}

/// In her own space: the frame places them.
#[cfg(test)]
pub(crate) fn ship_items(
    r: &mut Renderer,
    layout: &Arc<ShipLayout>,
    paints: &[MaterialHandle],
) -> Vec<DrawItem> {
    let t = std::time::Instant::now();
    let built = crate::body::build(layout);
    let items = crate::body::upload_painted(r, &built, Mat4::IDENTITY, paints);
    let (corners, triangles) = built.counts();
    let (inner_corners, inner_triangles) = built.indoor.as_ref().map_or((0, 0), |b| b.counts());
    log::info!(
        "{}: {corners} + {inner_corners} indoor corners, {triangles} + {inner_triangles} indoor triangles, {} draw items in {:?}",
        layout.resource_name,
        items.len(),
        t.elapsed()
    );
    items
}

pub(crate) struct Fittings {
    pub still: Vec<DrawItem>,
    pub hinged: Vec<(drawing::hinge_swing::Hinge, DrawItem)>,
    /// `Lamps::hanging`.
    hanging: (
        Vec<drawing::lamp_hang::Pendant>,
        Vec<(usize, swinging::LampItem)>,
    ),
    /// ADR 0034.
    daylight: daylight::Daylight,
    lit_with_her_ports: Vec<(MaterialHandle, Vec3)>,
    panes: lit_panes::LitPanesView,
    /// Its finishes' materials draw the bonuses aboard.
    gpu: kit::KitGpu,
}

/// Read once a process, baked into the asset cache the first time.
fn model_kit() -> Result<Arc<kit::ModelKit>, String> {
    static KIT: OnceLock<Arc<kit::ModelKit>> = OnceLock::new();
    if let Some(kit) = KIT.get() {
        return Ok(Arc::clone(kit));
    }
    let t = std::time::Instant::now();
    let kit = kit::ModelKit::load(&kit::models_dir())
        .map_err(|e| format!("her fittings' models: {e:?}"))?;
    let wear = if kit.has_wear() { "with" } else { "without" };
    log::info!(
        "the model kit read in {:?}, {wear} its wear picture ({})",
        t.elapsed(),
        kit::WEAR_PICTURE
    );
    Ok(Arc::clone(KIT.get_or_init(|| Arc::new(kit))))
}

fn gather(config: &MatchConfig, kit: &kit::ModelKit, pool: &JobPool) -> fitted::Gathered {
    let t = std::time::Instant::now();
    let gathered = fitted::gather_ship(
        &config.ship,
        kit,
        Some(&config.rules),
        fitted::spread_on(pool),
    );
    log::info!(
        "fittings: {:?} gathered in {:?}",
        gathered.counts(kit),
        t.elapsed()
    );
    gathered
}

/// All at once, for the tests and the counts.
#[cfg(test)]
pub(crate) fn fittings(
    r: &mut Renderer,
    config: &MatchConfig,
    pool: &JobPool,
    lamps: &lamps::Lamps,
) -> Fittings {
    let kit = model_kit().unwrap_or_else(|why| crash::fatal(&why));
    let gathered = gather(config, &kit, pool);
    let daylight = daylight::Daylight::new(&config.ship, gathered.panes.clone());
    sew_fittings(r, &kit, &gathered, kit::Levels::default(), lamps, daylight)
}

fn sew_fittings(
    r: &mut Renderer,
    kit: &kit::ModelKit,
    gathered: &fitted::Gathered,
    levels: kit::Levels,
    lamps: &lamps::Lamps,
    daylight: daylight::Daylight,
) -> Fittings {
    let t = std::time::Instant::now();
    let mut gpu = kit::KitGpu::new(r, kit);
    gpu.made = levels;
    let fitted = fitted::upload(r, &mut gpu, kit, gathered);
    let hanging = lamps.hanging(r, &mut gpu, kit, &gathered.chandeliers);
    log::info!(
        "fittings: {} meshes, {} sets apart, {} items swinging, {} lamps hanging, uploaded in {:?}",
        gpu.meshes(),
        fitted.aparts.len(),
        fitted.hinged.len(),
        hanging.0.len(),
        t.elapsed()
    );
    let lamplit = gpu.material(drawing::paint::Finish::Lamplit, false);
    let panes = lit_panes::LitPanesView::new(r, &fitted.aparts, gathered, lamplit);
    Fittings {
        still: fitted.items,
        hinged: fitted.hinged,
        hanging,
        daylight,
        lit_with_her_ports: gpu.lit_with_her_ports(),
        panes,
        gpu,
    }
}

/// On her waterline before any match: lit throughout, dry.
pub fn resting(layout: &ShipLayout) -> sim::ship_pose::ShipPose {
    sim::ship_pose::ShipPose::new(
        0.0,
        0.0,
        0.0,
        sim::transform3d::Transform3D::new(
            sim::basis::Basis::IDENTITY,
            sim::Vec3::new(0.0, -waterline(layout) as f64, 0.0),
        ),
    )
}

/// Off her starboard quarter, her whole length in view.
pub fn outside_camera(layout: &ShipLayout) -> Camera {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &layout.platforms {
        lo = lo.min(p.area.position.x as f32);
        hi = hi.max(p.area.end().x as f32);
    }
    let length = (hi - lo).max(10.0);
    let mid = (lo + hi) * 0.5;
    Camera::look_at(
        Vec3::new(mid - length * 0.55, length * 0.18, length * 0.75),
        Vec3::new(mid, 2.0, 0.0),
    )
}

/// Mid the first room whose name holds `named`, at eye height, looking to her bow.
#[cfg(any(test, feature = "dev"))]
pub fn room_camera(layout: &ShipLayout, named: &str, ship: Mat4) -> Camera {
    let room = layout
        .rooms
        .iter()
        .find(|room| room.name.contains(named))
        .unwrap_or_else(|| crash::fatal(&format!("--room: no room named like {named}")));
    let middle = room.area.get_center();
    let floor = room.floor_height as f32;
    let eye = Vec3::new(middle.x as f32, floor + 1.6, middle.y as f32);
    let ahead = eye + Vec3::new(4.0, -0.3, 0.0);
    log::info!("in {}: {:?}", room.name, eye);
    let mut camera = Camera::look_at(ship.transform_point3(eye), ship.transform_point3(ahead));
    camera.near = 0.05;
    camera
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_drawing_is_prepared_off_the_window() {
        let config = bots::config("trawler", 1701, 8);
        let pool = Arc::new(JobPool::new(2));
        let made = {
            let (config, pool) = (Arc::clone(&config), Arc::clone(&pool));
            Task::spawn("dressing", move || Prepared::of(config, &pool, None))
        };
        let prepared = made.wait().expect("no panic").expect("prepared");
        assert_eq!(prepared.config.ship.resource_name, "trawler");
        assert!(!prepared.gathered.instances.is_empty(), "her fittings");
        assert!(prepared.lamps.count() > 0, "her lamps");
        let again = model_kit().expect("the kit");
        assert!(Arc::ptr_eq(&prepared.kit, &again), "read once");
    }
}
