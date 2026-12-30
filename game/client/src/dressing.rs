//! Her drawing, built once a ship: CPU half on a thread, GPU half sewn on the window's.

use crate::her_frame::{Asked, HerFrame, Placed};
use crate::seen::Seen;
use crate::{
    afloat, aloft, bursting, crash, dry, far, fitted, her_lights, kit, paints, people, railings,
    rigging, sinking, spray, swinging, view,
};
use drawing::burst_look::Bursting;
use drawing::her_bulk::Bulk;
use drawing::torn_end::Cut;
use glam::{Mat4, Vec3};
use shoal_jobs::{JobPool, Task};
use shoal_render::{Camera, DrawItem, MaterialHandle, Renderer};
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::sync::Arc;

#[derive(Default)]
pub struct Dressing {
    ship: String,
    body: Vec<DrawItem>,
    fittings: Option<far::FarFittings>,
    rigging: Option<rigging::Rigging>,
    /// The lookouts', and whether a shot of the film rings one of its own instead.
    bell: Vec<DrawItem>,
    pub bell_left_out: bool,
    railings: Option<railings::Railings>,
    bursts: Option<bursting::Bursts>,
    aloft: Option<aloft::Aloft>,
    swinging: Option<swinging::Swinging>,
    loose: Option<crate::loose_furniture::LooseFurniture>,
    lights: Option<her_lights::HerLights>,
    mirrors: Option<crate::mirrors::Mirrors>,
    /// Her livery over them (ADR 0038).
    paints: Option<Vec<MaterialHandle>>,
    /// The bonuses aboard are drawn in the materials her fittings were made in.
    finishes: Option<kit::Finishes>,
    /// Her body and fittings, freed with her.
    ship_added: Option<shoal_render::Added>,
    dry: dry::DryHull,
    bulk: Option<Bulk>,
    /// ADR 0048.
    afloat: afloat::HullPlan,
}

impl Dressing {
    fn free(self, r: &mut Renderer) {
        if let Some(added) = &self.ship_added {
            r.free_added(added);
        }
        if let Some(railings) = self.railings {
            railings.free(r);
        }
        if let Some(bursts) = self.bursts {
            bursts.free(r);
        }
    }

    /// Her whole frame from one placing, into `items` kept for their memory (ADR 0040).
    pub fn frame(&mut self, at: &Placed, asked: &Asked, mut items: Vec<DrawItem>) -> HerFrame {
        let eye = asked.camera.position;
        let aboard = at.aboard(eye);
        if at.whole {
            items.extend(self.body.iter().map(|item| DrawItem {
                transform: at.ship,
                wet: sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
        if let Some(fittings) = &mut self.fittings {
            fittings.drawn(aboard, |x| at.piece(x), eye, &mut items, asked.pool);
        }
        if let Some(railings) = &self.railings {
            let within = aboard.inverse().transform_point3(eye);
            railings.drawn(|x| at.piece(x), within, &mut items);
        }
        if let Some(rigging) = &self.rigging {
            let fallen = aloft::down(at);
            let felled = |name: &str| fallen.iter().any(|funnel| funnel.name == name);
            rigging.drawn(|x| at.piece(x), felled, &mut items);
        }
        if !self.bell_left_out {
            items.extend(self.bell.iter().map(|item| DrawItem {
                transform: at.piece(item.transform.w_axis.x) * item.transform,
                ..*item
            }));
        }
        let rolling = at.rolling(eye);
        let mirrors = self.mirrors.as_ref();
        let mirrored = mirrors.map(|m| m.hang_about(aboard, |x| at.piece(x), asked.camera));
        let mirrored = mirrored.unwrap_or_default();
        let now = her_lights::Now {
            mirrored,
            ship: aboard,
            piece: &|x| at.piece(x),
            rolling: &rolling,
            pose: at.game.map(|game| &*game.now.pose),
            camera: asked.camera,
            sun: asked.sun,
            mains: asked.mains,
            failing: asked.failing,
            night: asked.night,
            lit: asked.lit,
            fade: asked.moment.fade(),
            bursting: at.bursting(),
        };
        let lit = match &mut self.lights {
            Some(lights) => {
                if let Some(game) = at.game {
                    lights.stirred(game);
                }
                lights.frame(&now, &mut items)
            }
            None => her_lights::Lit::default(),
        };
        if let (Some(bursts), Some(paints)) = (&self.bursts, &self.paints) {
            bursts.drawn(&now.bursting, paints, |x| at.piece(x), &mut items);
        }
        if let Some(swinging) = &mut self.swinging {
            swinging.drawn(&rolling, &mut items);
        }
        if let Some(loose) = &mut self.loose {
            loose.drawn(at, eye, &mut items);
        }
        let mirrors = self.mirrors.as_mut();
        let mirrors = mirrors.map(|m| m.shown(aboard, |x| at.piece(x), asked.camera));
        HerFrame {
            items,
            lit,
            dry: self.dry_boxes(at),
            afloat: self.hull_afloat(at),
            mirrors: mirrors.unwrap_or_default(),
            moment: asked.moment,
        }
    }

    /// Which her power lights, at each tick shown.
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        if let Some(lights) = &mut self.lights {
            lights.tick(pose, seconds);
        }
    }

    /// What eases from frame to frame, as before the first.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        if let Some(lights) = &mut self.lights {
            lights.forget();
        }
        if let Some(swinging) = &mut self.swinging {
            swinging.forget();
        }
        if let Some(mirrors) = &mut self.mirrors {
            mirrors.forget();
        }
        if let Some(aloft) = &mut self.aloft {
            aloft.forget();
        }
    }

    /// Her walls under pressure, before her frame.
    pub fn bow_walls(&mut self, r: &mut Renderer, bursting: &Bursting) {
        if let Some(bursts) = &mut self.bursts {
            bursts.stand(r, bursting);
        }
    }

    /// Spans broken by hits, failed by her sinking, on decks collapsed or cut where she parted.
    pub fn break_railings(&mut self, r: &mut Renderer, now: Option<&Seen>, cuts: Vec<Cut>) {
        let (Some(railings), Some(paints)) = (&mut self.railings, &self.paints) else {
            return;
        };
        let seen = now.map(|now| {
            let hp = match now.snapshot.get("railing_hp") {
                Some(sim::snapshot_field::SnapValue::Amounts(hp)) => hp.as_slice(),
                _ => &[],
            };
            (&*now.pose, hp)
        });
        railings.show(r, seen, cuts, paints);
    }

    pub fn finishes(&self) -> Option<&kit::Finishes> {
        self.finishes.as_ref()
    }

    pub fn gulls_cried(&self) -> &[glam::Vec3] {
        self.aloft.as_ref().map_or(&[], |aloft| &aloft.cries)
    }

    /// What flies, smokes and waves about her, in the world: after her frame.
    pub fn fly(
        &mut self,
        r: &mut Renderer,
        at: &Placed,
        when: &aloft::When,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<drawing::sprites::Sprite>,
    ) {
        if let Some(aloft) = &mut self.aloft {
            let railings = self.railings.as_ref();
            let stands = |span: usize| railings.is_none_or(|railings| railings.stands(span));
            aloft.frame(r, at, when, &stands, items, grains);
        }
    }

    pub fn dry_boxes(&self, at: &Placed) -> Vec<shoal_render::DryBox> {
        self.dry.holds(|x| at.piece(x))
    }

    /// Within her plating or her houses: her dry boxes reach past it where she narrows.
    pub fn in_hull(&self, at: &Placed, point: Vec3) -> bool {
        let held = at.aboard(point).inverse().transform_point3(point);
        let held = drawing::axes::to_sim(held);
        (self.bulk.as_ref()).is_some_and(|bulk| bulk.holds(held, 0.0))
    }

    /// ADR 0048; none once she has parted, the sea's foam being her whole hull's.
    fn hull_afloat(&self, at: &Placed) -> Option<shoal_render::HullAfloat> {
        match (at.sinking, at.game) {
            (Some(show), Some(game)) => {
                if !drawing::fx_pieces::whole(&game.now.pose) {
                    return None;
                }
                let tick =
                    game.then.tick as f64 + (game.now.tick - game.then.tick) as f64 * game.alpha;
                self.afloat
                    .afloat(at.ship, show.track().map(|track| (track, tick)))
            }
            _ => self.afloat.afloat(at.ship, None),
        }
    }

    #[cfg(feature = "dev")]
    pub fn log_counts(&self) {
        if let Some(fittings) = &self.fittings {
            let (cells, off) = fittings.counts();
            log::info!("fittings: {off} of {cells} cells of her rooms undrawn, far off");
        }
        if let Some(swinging) = &self.swinging {
            let (hung, near) = swinging.counts();
            log::info!("swinging: {hung} things on hinges, {near} of them near enough to swing");
        }
        if let Some(lights) = &self.lights {
            let (hung, near) = lights.swung();
            log::info!("swinging: {hung} lamps hanging, {near} of them near enough to swing");
        }
    }

    /// Unsewn: no railings, nothing hinged.
    #[cfg(test)]
    pub(crate) fn unsewn(
        config: &MatchConfig,
        body: Vec<DrawItem>,
        fittings: far::FarFittings,
        lights: Option<her_lights::HerLights>,
    ) -> Dressing {
        Dressing {
            ship: config.ship.resource_name.clone(),
            body,
            fittings: Some(fittings),
            swinging: Some(swinging::Swinging::new(Vec::new())),
            lights,
            dry: dry::DryHull::of(&config.ship),
            bulk: Bulk::of(&config.ship),
            afloat: afloat::HullPlan::of(&config.ship),
            ..Dressing::default()
        }
    }

    /// Her paints' materials over `uploaded`.
    fn sewn(r: &mut Renderer, prepared: Prepared, uploaded: &paints::Uploaded) -> Dressing {
        let t = shoal_os::time::Instant::now();
        let Prepared {
            config,
            body,
            kit,
            gathered,
            levels,
            lights,
            dry,
            afloat,
            walls,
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
        her.body = crate::body::upload_chunked(r, &body, Mat4::IDENTITY, &paints);
        let dressed = sew_fittings(r, &kit, &gathered, levels, &lights);
        her.finishes = Some(dressed.gpu.finishes(Arc::clone(&kit)));
        her.fittings = Some(far::FarFittings::of(r, dressed.still));
        let stacks = drawing::spars::stacks(&config.ship);
        let rigging = rigging::Rigging::new(dressed.rigging, stacks);
        log::info!("her rigging in {} pieces", rigging.count());
        her.rigging = Some(rigging);
        her.bell = dressed.bell;
        let looks = her_lights::DeckLooks::sew(r);
        let shell = [drawing::ShipPaint::Hull, drawing::ShipPaint::HullBottom]
            .map(|paint| paints[paint.index()]);
        let ports = her_lights::Ports::new(shell, dressed.lit_with_her_ports);
        let lights = her_lights::HerLights::new(
            lights,
            dressed.hanging,
            dressed.panes,
            looks,
            ports,
            &config.ship,
        );
        let (_, _, deck, panes) = lights.counts();
        log::info!("{panes} cells' panes glow as they are lit, {deck} lights on her open decks");
        her.lights = Some(lights);
        her.swinging = Some(swinging::Swinging::new(dressed.hinged));
        let loose = crate::loose_furniture::LooseFurniture::new(&config.ship, dressed.loose);
        let (pieces, items) = loose.counts();
        log::info!("{pieces} pieces of her furniture stand loose, in {items} items");
        her.loose = Some(loose);
        let mirrors = crate::mirrors::Mirrors::new(&config.ship, &gathered.glass, &gathered.daylit);
        let (hung, panes) = mirrors.counts();
        log::info!("{hung} mirrors hang in her rooms, {panes} panes show what lies past them");
        her.mirrors = Some(mirrors);
        let finishes = her.finishes.as_ref();
        her.aloft = finishes.map(|finishes| aloft::Aloft::new(r, &config, finishes));
        her.dry = dry;
        her.bulk = Bulk::of(&config.ship);
        log::info!("her hull held dry in {} boxes", her.dry.count());
        her.afloat = afloat;
        her.ship_added = Some(r.take_added());
        // After `ship_added`: their bins are rebuilt as spans break, freed by `Railings::free`.
        let height = config.rules.railing_height;
        let railings = railings::Railings::new(r, &config.ship, height, &paints, kit, dressed.bays);
        log::info!("{} railing spans", railings.count());
        her.railings = Some(railings);
        her.bursts = Some(bursting::Bursts::new(r, walls));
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
    lights: her_lights::Planned,
    dry: dry::DryHull,
    afloat: afloat::HullPlan,
    walls: Vec<drawing::burst_skin::Skin>,
    took: shoal_os::time::Duration,
}

impl Prepared {
    /// With the renderer's `making`, the levels of detail too (ADR 0085).
    fn of(
        config: Arc<MatchConfig>,
        pool: &JobPool,
        making: Option<shoal_render::LodMaking>,
    ) -> Result<Prepared, String> {
        let t = shoal_os::time::Instant::now();
        let layout = &config.ship;
        shoal_os::thread::scope(|beside| {
            let body = beside.spawn(|| Body::of(layout, making));
            // Read for `SinkingView::new`, on the window's thread.
            beside.spawn(sinking::plan::bergs);
            let kit = kit::model_kit()?;
            if let Some(making) = making {
                kit.ready_levels(&parts_apart(&config), making, pool);
            }
            let gathered = gather(&config, &kit, pool);
            let panes = gathered.panes.clone();
            let height = config.rules.railing_height;
            let lights = beside.spawn(move || her_lights::Planned::of(layout, height, panes));
            let levels = making.map_or_else(kit::Levels::default, |making| {
                let t = shoal_os::time::Instant::now();
                let levels = fitted::levels(&gathered, &kit, making, pool);
                log::info!(
                    "fittings: {} meshes' levels made in {:?}",
                    levels.len(),
                    t.elapsed()
                );
                levels
            });
            let Body { chunked, walls } = joined(body);
            Ok(Prepared {
                body: chunked,
                kit,
                gathered,
                levels,
                lights: joined(lights),
                dry: dry::DryHull::of(layout),
                afloat: afloat::HullPlan::of(layout),
                walls,
                took: t.elapsed(),
                config: Arc::clone(&config),
            })
        })
    }
}

/// The kit's parts uploaded beside her fittings, on the window's thread.
fn parts_apart(config: &MatchConfig) -> Vec<String> {
    let kinds = (config.bonus_rules.as_ref()).map_or(&[][..], |rules| &rules.kinds[..]);
    let mut parts = sinking::gpu::kit_parts(kinds);
    parts.extend(aloft::PARTS.map(str::to_owned));
    parts
}

/// A panic there is this thread's own.
fn joined<T>(work: shoal_os::thread::ScopedJoinHandle<T>) -> T {
    work.join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

struct Body {
    chunked: crate::body::Chunked,
    walls: Vec<drawing::burst_skin::Skin>,
}

impl Body {
    fn of(layout: &Arc<ShipLayout>, making: Option<shoal_render::LodMaking>) -> Body {
        let t = shoal_os::time::Instant::now();
        let built = crate::body::build(layout);
        let (corners, triangles) = built.counts();
        let (inner_corners, inner_triangles) = built.indoor.as_ref().map_or((0, 0), |b| b.counts());
        let chunked = match making {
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
        Body {
            chunked,
            walls: bursting::skins(layout, &built),
        }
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
    /// Her ship's name.
    dressed: Option<String>,
    /// Whom `figures` and `people` are made for.
    seats: Option<i32>,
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
        if self.dressed.as_ref() == Some(ship) {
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

    /// The config she was dressed for, once worn; `unmoving`: no one would see the screen stop.
    pub fn sew(&mut self, r: &mut Renderer, unmoving: bool) -> Option<Arc<MatchConfig>> {
        let (config, preparing) = self.pending.as_ref()?;
        let Some(prepared) = preparing.take() else {
            if unmoving && self.people.is_none() && people::are_figures_readied() {
                let config = Arc::clone(config);
                self.seat(r, &config);
            }
            return None;
        };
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
        let made = shoal_os::time::Instant::now();
        let ship = &config.ship.resource_name;
        self.dressed = Some(ship.clone());
        self.fresh_sinking(r, config);
        let seated = self.seat(r, config);
        if how != "kept" || seated {
            log::info!(
                "dressed {ship} for {} seats (her {how}, the seats {}) in {:?}",
                config.seats,
                if seated { "anew" } else { "kept" },
                made.elapsed()
            );
        }
    }

    /// Whoever sits in its seats made, unless as many were: whether they were not.
    fn seat(&mut self, r: &mut Renderer, config: &MatchConfig) -> bool {
        if self.seats.replace(config.seats) == Some(config.seats) {
            return false;
        }
        let seats = config.seats as usize;
        // The film's own people, if any, go with those they stood among.
        if let Some(people) = &mut self.people {
            people.hire(r, &[]);
        }
        self.figures = Some(view::Figures::new(r, seats));
        self.people = Some(people::People::new(r, seats, (*config.rules).clone()));
        true
    }

    /// When a match is made: only the menu goes back and forth.
    pub fn free_spare(&mut self, r: &mut Renderer) {
        if let Some(spare) = self.spare.take() {
            spare.free(r);
        }
    }
}

/// In her own space: the frame places them.
#[cfg(test)]
pub(crate) fn ship_items(
    r: &mut Renderer,
    layout: &Arc<ShipLayout>,
    paints: &[MaterialHandle],
) -> Vec<DrawItem> {
    let t = shoal_os::time::Instant::now();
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
    pub loose: Vec<(u32, DrawItem)>,
    pub rigging: Vec<(drawing::fittings::MadeFast, DrawItem)>,
    bays: Vec<fitted::BayPiece>,
    bell: Vec<DrawItem>,
    hanging: her_lights::Hanging,
    lit_with_her_ports: Vec<(MaterialHandle, Vec3)>,
    panes: her_lights::Panes,
    /// Its finishes' materials draw the bonuses aboard.
    gpu: kit::KitGpu,
}

fn gather(config: &MatchConfig, kit: &kit::ModelKit, pool: &JobPool) -> fitted::Gathered {
    let t = shoal_os::time::Instant::now();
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
pub(crate) fn fittings(r: &mut Renderer, config: &MatchConfig, pool: &JobPool) -> Fittings {
    let kit = kit::model_kit().unwrap_or_else(|why| crash::fatal(&why));
    let gathered = gather(config, &kit, pool);
    let lights = her_lights::Planned::of(
        &config.ship,
        config.rules.railing_height,
        gathered.panes.clone(),
    );
    sew_fittings(r, &kit, &gathered, kit::Levels::default(), &lights)
}

fn sew_fittings(
    r: &mut Renderer,
    kit: &kit::ModelKit,
    gathered: &fitted::Gathered,
    levels: kit::Levels,
    lights: &her_lights::Planned,
) -> Fittings {
    let t = shoal_os::time::Instant::now();
    let mut gpu = kit::KitGpu::new(r, kit);
    gpu.made = levels;
    let mut fitted = fitted::upload(r, &mut gpu, kit, gathered);
    let bell = fitted
        .aparts
        .remove(drawing::titanic_fittings::LOOKOUTS_BELL);
    let hanging = lights.hanging(r, &mut gpu, kit, &gathered.hall_lamps, &gathered.flames);
    log::info!(
        "fittings: {} meshes, {} sets apart, {} items swinging, {} lamps hanging, uploaded in {:?}",
        gpu.meshes(),
        fitted.aparts.len(),
        fitted.hinged.len(),
        hanging.len(),
        t.elapsed()
    );
    let lamplit = gpu.material(drawing::paint::Finish::Lamplit, false);
    let panes = her_lights::Panes::sew(r, &fitted.aparts, gathered, lamplit);
    Fittings {
        still: fitted.items,
        hinged: fitted.hinged,
        loose: fitted.loose,
        rigging: fitted.rigging,
        bays: fitted.bays,
        bell: bell.unwrap_or_default(),
        hanging,
        lit_with_her_ports: gpu.lit_with_her_ports(),
        panes,
        gpu,
    }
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
    log::info!("in {}: {:?}", room.name, eye);
    camera_aboard(ship, eye, eye + Vec3::new(4.0, -0.3, 0.0))
}

/// From one place of hers to another, as her data has them.
#[cfg(any(test, feature = "dev"))]
pub fn camera_aboard(ship: Mat4, eye: Vec3, ahead: Vec3) -> Camera {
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
        assert!(prepared.lights.lamp_count() > 0, "her lamps");
        let again = kit::model_kit().expect("the kit");
        assert!(Arc::ptr_eq(&prepared.kit, &again), "read once");
    }

    #[test]
    #[ignore = "times what the film's card waits for, optimised, on a quiet machine: --ignored --nocapture"]
    fn her_drawing_is_timed() {
        let config = bots::config("titanic", 1912, 8);
        let half = shoal_os::thread::available_parallelism().map_or(4, |n| n.get()) / 2;
        let pool = JobPool::new(half.max(1));
        let making = crate::dev::renderer_config().lod_making();
        kit::model_kit().expect("the kit");
        for _ in 0..3 {
            let made = Prepared::of(Arc::clone(&config), &pool, Some(making));
            println!("prepared in {:?}", made.expect("prepared").took);
        }
    }
}
