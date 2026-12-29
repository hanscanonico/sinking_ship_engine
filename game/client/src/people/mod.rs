//! The seats as people (C5's SeatFigures). Braces ADR 0032, shading ADR 0039, wakes ADR 0030.

mod arms;
mod climbs;
mod crowd;
mod figures;
mod holds;
mod kept;
mod outfit;
mod posing;
mod stands;
#[cfg(test)]
pub(crate) mod tests;

use crate::draw_layers::layers;
use crate::grasp;
use crate::seen::{Between, Seen};
pub use crowd::{charge_sprites, Crowd};
use drawing::inside::Indoors;
#[cfg(not(target_family = "wasm"))]
pub use figures::bake;
pub use figures::{are_figures_readied, readied_figures, ready_figures_ahead};
#[cfg(test)]
pub use figures::{figure_paths, readied_unbound};
pub use posing::Walls;
#[cfg(test)]
pub(crate) use stands::covered;
pub(crate) use stands::stands_covered;
pub use stands::swell;
#[cfg(any(test, feature = "dev"))]
pub use stands::Stand;

use crate::extras::{Acted, Extras, Fitted};
use crate::sashes::Trunk;
use crate::sinking::water_look::crown_look;
use crate::sinking::SinkingView;
use crate::{extras, view};
use arms::Arms;
use drawing::brawl_marks::{Braced, BrawlMarks};
use drawing::figure_detail::{Detail, Eye};
use drawing::figure_look::FigureLook;
use drawing::first_person_arms::HeldRing;
use drawing::grand_stair::Grand;
use drawing::people_fx::{Own, PeopleFx, State};
use drawing::sprites::{Sprite, SpriteLook};
use drawing::underfoot::Underfoot;
use drawing::wet_bodies::{Damp, Walker, WetBodies};
use drawing::{crown, figure_look};
use figures::{shed_figures, LIBRARY};
use glam::{Mat4, Quat, Vec2, Vec3};
use holds::{carried, climbed_over, climbs_by, walked_at};
use outfit::{dress, faces, Skins};
use shoal_asset::gpu::GpuFigure;
use shoal_render::{
    Camera, DrawItem, MaterialHandle, MeshData, MeshHandle, Renderer, RippleStir, SkinnedItem,
    SkinnedMeshHandle, WaterRing, Wet, LAYER_MIRRORED_ONLY, WATER_RINGS,
};
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::match_config::MatchConfig;
use sim::match_state::MatchState;
use sim::player_state::PlayerBody;
use sim::shape_stock::ShapeStock;
use sim::snapshot_field::field;
use sim::surfaces::Surfaces;
use stands::{eye_inside, inside_at, ride_steps, stands};
use std::collections::HashMap;
use std::sync::Arc;

/// Seconds: a stall is not a leap.
const LONGEST_STEP: f32 = 0.25;

/// The eye's own body's bit: none in the frame, whole in her mirrors.
fn mirrored_only(own: bool) -> u32 {
    if own {
        LAYER_MIRRORED_ONLY
    } else {
        0
    }
}

/// Metres: clear of the planks' own depth.
const SCUFF_LIFT: f32 = 0.01;

/// The share of a body under water from which its hair and face are wet too.
pub(crate) const SOAKED_THROUGH: f32 = 0.85;

/// As the renderer lays a lying card: x along normal × z, y along normal × x, its top at +y.
fn lying_turn(normal: Vec3, top: Vec3) -> f32 {
    let mut t = normal.cross(Vec3::Z);
    if t.length_squared() < 1e-6 {
        t = normal.cross(Vec3::X);
    }
    let t = t.normalize();
    let b = normal.cross(t);
    (-top.dot(t)).atan2(top.dot(b))
}

pub struct People {
    crowd: Crowd,
    gpu: Vec<GpuFigure>,
    dress: Vec<Vec<MaterialHandle>>,
    /// Only where its face moves the part.
    faces: Vec<Vec<Option<SkinnedMeshHandle>>>,
    rules: BrawlRules,
    arms: Arms,
    clock: Option<f32>,
    /// `PROFILE=1`.
    profile: bool,
    items: Vec<SkinnedItem>,
    palette: Vec<Mat4>,
    fx: PeopleFx,
    match_clock: Option<f64>,
    /// Seconds of the match since the last frame.
    match_step: f32,
    /// By figure and the parts worn; none where no sash goes round.
    trunks: HashMap<(usize, Vec<usize>), Option<Trunk>>,
    /// And by a band's height and depth, and whether over a thinned figure.
    sashes: HashMap<(usize, Vec<usize>, [u32; 2], bool), SkinnedMeshHandle>,
    band_coats: HashMap<i32, MaterialHandle>,
    marks: BrawlMarks,
    /// Our own copy of her surfaces (the sim's are its thread's), made off the frame (~30 ms).
    ground: Option<(Arc<MatchConfig>, shoal_jobs::Task<Ground>)>,
    surfaces: Option<Surfaces>,
    /// Her grand staircases, whose steps are not her ramps'.
    stairs: Grand,
    laid: Underfoot,
    /// Where her faces are sorted indoors; till made, a figure in any cell of hers is.
    indoors: Option<Indoors>,
    scuffs: Vec<Sprite>,
    wet: WetBodies,
    /// The sheets a fall throws up, out of doors and in.
    crowns: [MeshHandle; 2],
    crown_look: MaterialHandle,
    walkers: Vec<Walker>,
    /// Each seat's body over a step and after a throw, as the eye its own (ADR 0277, 0279).
    steps: Vec<(view::StepEase, view::ThrowEase)>,
    /// Her first piece's place in the world this frame.
    ship: Mat4,
    skins: Skins,
    /// None but in the film (ADR 0369).
    extras: Extras,
    /// Each seat's metres borne up by the swell, and its share of them: none before a first frame.
    borne: (Vec<f32>, Vec<Option<f32>>),
}

/// Seconds a body takes to ride the swell once it swims, and to leave it.
const BORNE_TIME: f32 = 0.2;

impl People {
    /// How high the open sea's swell bears each swimmer this frame: read before the eye is placed.
    pub fn bear(
        &mut self,
        between: Between,
        ocean: Option<&shoal_render::OceanSettings>,
        clock: f32,
        seconds: f32,
    ) {
        let Between { then, now, alpha } = between;
        let (borne, shares) = &mut self.borne;
        borne.clear();
        shares.resize(now.seats.len(), None);
        let mut waves = None;
        for (seat, shown) in now.seats.iter().enumerate() {
            if shown.body == PlayerBody::Out || seat >= then.seats.len() {
                shares[seat] = None;
                borne.push(0.0);
                continue;
            }
            let (feet, _) = view::seat_between(then, now, seat, alpha);
            let swims = shown.body == PlayerBody::Swimming && {
                let at = sim::Vec3::new(feet.x, feet.y, feet.z);
                !stands_covered(&now.pose.of_piece(shown.piece), self.indoors.as_ref(), at)
            };
            let wants = if swims { 1.0 } else { 0.0 };
            let share = shares[seat].map_or(wants, |was| {
                wants + ((was - wants) * (-seconds.max(0.0) / BORNE_TIME).exp())
            });
            shares[seat] = Some(share);
            let Some(ocean) = ocean.filter(|_| share > 1e-3) else {
                borne.push(0.0);
                continue;
            };
            let (at, turn) = view::place(then, now, shown.piece, alpha);
            let world = view::matrix(at, turn).transform_point3(feet.as_vec3());
            let waves = waves.get_or_insert_with(|| ocean.waves());
            borne.push(share * swell(waves, Vec2::new(world.x, world.z), clock));
        }
    }

    /// Metres each seat is borne up by the swell this frame (`bear`).
    pub fn borne(&self) -> &[f32] {
        &self.borne.0
    }

    pub fn new(r: &mut Renderer, seats: usize, rules: BrawlRules) -> Self {
        let made = shoal_os::time::Instant::now();
        let figures = readied_figures();
        let mut library = LIBRARY.take();
        for (baked, readied) in library.figures.iter_mut().zip(figures.iter()) {
            baked.figure = readied.clone();
        }
        let gpu = library.upload(r, |_, _| true);
        drop(library);
        let crowd = Crowd::new(figures, seats, rules.clone());
        let skins = Skins::load(r, crowd.figures());
        let mut dressings = HashMap::new();
        let dress = (0..seats)
            .map(|seat| {
                let look = crowd.look(seat);
                dress(r, look, crowd.figures(), &gpu, &skins, &mut dressings)
            })
            .collect();
        let mut baked = HashMap::new();
        let faces = (0..seats)
            .map(|seat| faces(r, &crowd, seat, &mut baked))
            .collect();
        log::info!(
            "{} figures, {} parts, {} materials dressed, {} faces, in {:?}",
            crowd.figures().len(),
            gpu.iter().map(|g| g.parts.len()).sum::<usize>(),
            dressings.len(),
            baked.len(),
            made.elapsed()
        );
        let marks = BrawlMarks::new(seats, &rules);
        Self {
            arms: Arms::new(Some(rules.clone())),
            crowd,
            gpu,
            dress,
            faces,
            rules,
            clock: None,
            profile: std::env::var_os("PROFILE").is_some(),
            items: Vec::new(),
            palette: Vec::new(),
            fx: PeopleFx::new(seats as u64),
            match_clock: None,
            match_step: 0.0,
            trunks: HashMap::new(),
            sashes: HashMap::new(),
            band_coats: HashMap::new(),
            marks,
            ground: None,
            surfaces: None,
            stairs: Grand::default(),
            laid: Underfoot::default(),
            indoors: None,
            scuffs: Vec::new(),
            wet: WetBodies::new(seats as u64),
            crowns: [(); 2].map(|()| r.add_mesh(&MeshData::default())),
            crown_look: r.add_material(&crown_look()),
            walkers: Vec::new(),
            steps: Vec::new(),
            ship: Mat4::IDENTITY,
            skins,
            extras: Extras::default(),
            borne: (Vec::new(), Vec::new()),
        }
    }

    /// As just made, nothing on the GPU made anew: a shot after another starts from no pose.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        let seats = self.crowd.count();
        let figures = std::mem::take(&mut self.crowd.figures);
        self.crowd = Crowd::new(figures, seats, self.rules.clone());
        self.arms = Arms::new(Some(self.rules.clone()));
        self.clock = None;
        self.fx = PeopleFx::new(seats as u64);
        self.match_clock = None;
        self.match_step = 0.0;
        self.marks = BrawlMarks::new(seats, &self.rules);
        self.ground = None;
        self.surfaces = None;
        self.indoors = None;
        self.scuffs.clear();
        self.wet = WetBodies::new(seats as u64);
        self.walkers.clear();
        self.steps.clear();
        self.ship = Mat4::IDENTITY;
    }

    pub fn grains(&self, out: &mut Vec<Sprite>) {
        self.fx.sprites(out);
        self.crowd.charge_grains(out);
        self.arms.grains(out);
        out.extend_from_slice(&self.scuffs);
        self.wet.sprites(self.ship, lying_turn, out);
    }

    /// What bodies do to the water: the sheets they throw up, and the rings they send out.
    pub fn water(&mut self, r: &mut Renderer, eye: Vec3, out: &mut Vec<DrawItem>) {
        let rings = crown::seen(self.wet.rings(), eye, WATER_RINGS);
        let rings: Vec<WaterRing> = rings
            .iter()
            .map(|ring| WaterRing {
                at: ring.at,
                age: ring.age,
                strength: ring.strength,
            })
            .collect();
        r.set_water_rings(&rings);
        let others = self.walkers.iter().filter(|w| !w.own && w.depth > 0.0);
        let mut others: Vec<&Walker> = others.collect();
        others.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        let feet: Vec<Vec3> = others.iter().map(|walker| walker.feet).collect();
        r.set_water_bodies(&feet);
        let off = |at: Vec3| at.distance_squared(eye);
        let mut stirs = self.wet.stirs(&self.walkers);
        stirs.sort_by(|a, b| off(a.at).total_cmp(&off(b.at)));
        let stirs: Vec<RippleStir> = stirs
            .iter()
            .map(|stir| RippleStir {
                at: stir.at,
                radius: stir.radius,
                going: stir.going,
                plunge: stir.plunge,
                foam: stir.foam,
            })
            .collect();
        r.set_ripple_stirs(&stirs);
        for (mesh, inside) in self.crowns.into_iter().zip([false, true]) {
            let standing = self.wet.crowns().iter().filter(|c| c.inside == inside);
            let (vertices, indices) = crown::mesh(standing, eye);
            if indices.is_empty() {
                continue;
            }
            r.update_mesh(
                mesh,
                &MeshData {
                    vertices: bytemuck::cast_slice(&vertices).to_vec(),
                    indices,
                },
            );
            let crowns = DrawItem::new(mesh, self.crown_look, Mat4::IDENTITY);
            out.push(crowns.with_layers(layers(inside)));
        }
    }

    /// How much water struck the eye's own body in the last frame, 0 to 1.
    pub fn splashed(&self) -> f32 {
        self.wet.splashed()
    }

    pub fn stirs(&self, out: &mut Vec<drawing::sea_stir::Stir>) {
        self.fx.stirs(out);
    }

    /// Metres each seat's body is drawn from its feet this frame, in its piece's space.
    fn step_lifts(&mut self, between: Between, seconds: f32) -> Vec<Vec3> {
        let Between { then, now, alpha } = between;
        let count = now.seats.len().min(then.seats.len());
        self.steps.resize(count, Default::default());
        let room = (now.rules.step_height, now.rules.step_height);
        let dt = f64::from(seconds);
        let eases = self.steps.iter_mut().enumerate();
        eases
            .map(|(seat, (step, throw))| {
                let at = (seat, now.tick);
                let lift = step.step(at, view::step_rise(then, now, seat), alpha, dt, room);
                let thrown = throw.step(at, view::throw(then, now, seat), alpha, dt);
                let upright = sim::Faces::to_ship(now.seats[seat].up) * sim::Vec3::UP;
                (view::dvec(upright) * lift + thrown).as_vec3()
            })
            .collect()
    }

    /// With a camera, `hidden` draws only its arms and the crowd is thinned; without, all whole.
    pub fn draw_seen(
        &mut self,
        r: &mut Renderer,
        between: Between,
        hidden: Option<usize>,
        clock: f32,
        camera: Option<&Camera>,
        sinking: Option<&SinkingView>,
    ) {
        let Between { then, now, alpha } = between;
        let seconds = match self.clock {
            Some(last) => (clock - last).clamp(0.0, LONGEST_STEP),
            // The first frame goes on by the whole clock, as a shot of a match some ticks in wants.
            None => clock.max(0.0),
        };
        self.clock = Some(clock);
        let (mut stands, mut heads) = stands(
            Between { then, now, alpha },
            &self.rules,
            self.crowd.count(),
            hidden,
            &self.borne.0,
            camera.map(|camera| camera.position),
            self.indoors.as_ref(),
        );
        let lifts = self.step_lifts(between, seconds);
        ride_steps(&mut stands, &mut heads, &lifts);
        let eye = camera.map(|camera| {
            let (width, height) = r.size();
            Eye::new(
                camera.position,
                camera.forward(),
                camera.fov_y,
                width as f32 / height.max(1) as f32,
            )
        });
        let pool = Arc::clone(r.job_pool());
        self.ground(now);
        let local = hidden.zip(camera.map(|camera| (camera.position, camera.forward())));
        let rings = self.surfaces.as_ref().map_or_else(Vec::new, |surfaces| {
            carried(between, surfaces, local, &self.borne.0)
        });
        for (seat, ring) in &rings {
            for stand in stands.iter_mut().filter(|stand| stand.seat == *seat) {
                stand.ring = Some(*ring);
            }
        }
        if let Some(surfaces) = &self.surfaces {
            for stand in &mut stands {
                stand.climbs = climbs_by(now, surfaces, stand);
            }
        }
        let walls = self.surfaces.as_ref().map(|surfaces| Walls {
            surfaces,
            stairs: &self.stairs,
            laid: &self.laid,
            pose: &now.pose,
        });
        self.crowd.pose_on(
            &stands,
            &heads,
            eye.as_ref(),
            seconds,
            Some(&pool),
            walls.as_ref(),
        );
        self.stir(then, now, alpha, hidden, camera, seconds);
        self.scuff(then, now, alpha, hidden);
        self.soak(between, hidden, camera, sinking);
        if self.profile && self.crowd.frame.is_multiple_of(60) {
            log::info!(
                "people: {} drawn, {} posed, {:.2}M triangles",
                self.crowd.placed().len(),
                self.crowd.posed(),
                self.crowd.triangles() as f64 / 1e6
            );
        }

        self.dress_placed();
        self.extras.draw(&mut self.items, &mut self.palette);

        let own = hidden.zip(camera).and_then(|(seat, camera)| {
            let entry = |seen: &Seen| {
                MatchState::entry_of(field(&seen.snapshot, "seats").as_records(), seat as i32)
            };
            let out = now
                .seats
                .get(seat)
                .is_none_or(|s| s.body == PlayerBody::Out);
            match (entry(then), entry(now), out) {
                (Some(was), Some(is), false) => Some((seat, was, is, camera)),
                _ => None,
            }
        });
        match own {
            Some((seat, was, is, camera)) => {
                let eye = camera.position;
                let inside = eye_inside((then, now), self.indoors.as_ref(), seat, alpha, eye);
                let sea_level = r.ocean.as_ref().map_or(0.0, |ocean| ocean.sea_level);
                let open = sea_level + self.borne.0.get(seat).copied().unwrap_or(0.0);
                let water = self.wet.face().filter(|_| inside).unwrap_or(open);
                self.arms.show(
                    r,
                    &arms::Own {
                        seat,
                        then: &was,
                        now: &is,
                        alpha: alpha as f32,
                        inside,
                        seconds,
                        over_water: camera.position.y - water,
                        deck_up: view::deck_up(then, now, seat, alpha),
                        wall: self
                            .surfaces
                            .as_ref()
                            .and_then(|surfaces| walked_at(between, surfaces, seat, &is)),
                        edge: self
                            .surfaces
                            .as_ref()
                            .and_then(|surfaces| climbed_over(now, surfaces, seat, &is)),
                        ring: rings
                            .iter()
                            .find(|held| held.0 == seat)
                            .map(|held| HeldRing {
                                middle: held.1.middle - camera.position,
                                ..held.1
                            }),
                        camera,
                        dress: &self.dress[seat],
                        damp: self.wet.damp(seat),
                    },
                    &self.crowd,
                    &self.gpu,
                    &mut self.items,
                    &mut self.palette,
                );
            }
            None => self.arms.hide(),
        }
        self.wet.hands(self.arms.hands(), seconds);
        if let Some(rules) = now.bonuses.as_deref() {
            self.wear_bands(r, &rules.kinds);
        }
        r.set_skinned(&self.items, &self.palette);
        r.set_bodies(&self.crowd.shapes);
    }

    /// The figures the crowd placed, as items dressed and wet.
    fn dress_placed(&mut self) {
        self.items.clear();
        self.palette.clear();
        self.palette.extend_from_slice(self.crowd.palette());
        for placed in self.crowd.placed() {
            let seat = placed.seat;
            let which = self.crowd.figure_of(seat);
            let wet = worn_wet(
                self.wet.damp(seat),
                self.walkers.iter().find(|walker| walker.seat == seat),
                self.rules.body_height as f32,
            );
            for &part in self.crowd.parts(seat, placed.detail) {
                let (_, mesh, _) = &self.gpu[which].parts[part];
                self.items.push(SkinnedItem {
                    mesh: self.faces[seat][part].unwrap_or(*mesh),
                    material: self.dress[seat][part],
                    transform: placed.transform,
                    palette_offset: placed.palette_offset,
                    layers: layers(placed.inside) | mirrored_only(placed.own),
                    wet,
                });
            }
        }
    }

    /// Only these, whole, `seconds` on, with no match behind them (`portraits`).
    #[cfg(feature = "dev")]
    pub fn show_standing(
        &mut self,
        r: &mut Renderer,
        (stands, seconds): (&[Stand], f32),
        kinds: &[Arc<sim::bonus_kind::BonusKind>],
        wet: Wet,
    ) {
        self.crowd.pose_on(stands, &[], None, seconds, None, None);
        self.dress_placed();
        for item in &mut self.items {
            item.wet = wet;
        }
        self.wear_bands(r, kinds);
        r.set_skinned(&self.items, &self.palette);
    }

    /// Only these of those hired, with no match behind them (`portraits`).
    #[cfg(feature = "dev")]
    pub fn show_acted(&mut self, r: &mut Renderer, acted: &[Acted]) {
        let mut extras = std::mem::take(&mut self.extras);
        extras.stand(r, acted, &self.extras_set(), |_| false);
        self.items.clear();
        self.palette.clear();
        extras.draw(&mut self.items, &mut self.palette);
        self.extras = extras;
        r.set_skinned(&self.items, &self.palette);
    }

    /// No scuffs and no head held off a wall till the surfaces are made.
    fn ground(&mut self, now: &Seen) {
        let Some(config) = &now.config else {
            return;
        };
        if !self
            .ground
            .as_ref()
            .is_some_and(|(made, _)| Arc::ptr_eq(made, config))
        {
            // A new match: her surfaces made afresh, as MatchSim makes hers, its marks cleared.
            let made = Arc::clone(config);
            let task = shoal_jobs::Task::spawn("people's surfaces", move || {
                let stock = made.shapes();
                let grid = made.grid();
                let deck = ShapeStock::deck_of(&stock, &made.ship, &grid);
                let surfaces = Surfaces::new(Arc::clone(&made.ship), Some(grid), Some(&deck));
                let indoors = Indoors::of(&made.ship);
                let sorting = indoors.as_ref().map(Indoors::sorting);
                let laid = Underfoot::of(&made.ship, sorting);
                (surfaces, (Grand::of(&made.ship), laid), indoors)
            });
            self.ground = Some((Arc::clone(config), task));
            self.surfaces = None;
            self.indoors = None;
            self.marks.clear();
        }
        if let Some((_, task)) = &self.ground {
            if let Some(made) = task.take() {
                match made {
                    Ok((surfaces, (stairs, laid), indoors)) => {
                        self.surfaces = Some(surfaces);
                        (self.stairs, self.laid) = (stairs, laid);
                        self.indoors = indoors;
                    }
                    Err(why) => log::warn!("the people's surfaces: {why}"),
                }
            }
        }
        // Her doors as far shut as her pose has them: a head is held off a shut leaf too.
        if let Some(surfaces) = &self.surfaces {
            surfaces.doors.borrow_mut().honour(&now.pose);
        }
    }

    /// No wall or deck of hers from one point of `piece`'s space to another; so till they are made.
    pub fn in_the_clear(&self, now: &Seen, piece: i32, from: sim::Vec3, to: sim::Vec3) -> bool {
        self.surfaces
            .as_ref()
            .is_none_or(|surfaces| surfaces.line_of_sight(from, to, &now.pose.of_piece(piece)))
    }

    /// Every body's wetness, by the match's clock: a pause stops the drops too.
    fn soak(
        &mut self,
        between: Between,
        hidden: Option<usize>,
        camera: Option<&Camera>,
        sinking: Option<&SinkingView>,
    ) {
        let Between { then, now, alpha } = between;
        let entries = field(&now.snapshot, "seats").as_records();
        let (at, turn) = view::place(then, now, 0, alpha);
        self.ship = view::matrix(at, turn);
        self.walkers.clear();
        for seat in 0..now
            .seats
            .len()
            .min(then.seats.len())
            .min(self.crowd.count())
        {
            let shown = &now.seats[seat];
            let Some(entry) = MatchState::entry_of(entries, seat as i32) else {
                continue;
            };
            if shown.body == PlayerBody::Out {
                continue;
            }
            let (at, turn) = view::place(then, now, shown.piece, alpha);
            let piece = view::matrix(at, turn);
            let (feet, facing) = view::seat_between(then, now, seat, alpha);
            let pose = now.pose.of_piece(shown.piece);
            let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
            let decks = shown.up == Up::Deck as i32;
            // As drawn where it is, so a step splashes the water seen.
            let drawn = sinking.and_then(|view| view.water_over(shown.piece, feet.as_vec3()));
            let depth = match drawn {
                _ if !decks => 0.0,
                Some(over) => over.max(0.0),
                None => (pose.water_height(sim_feet) - feet.y) as f32,
            };
            let world = piece.transform_point3(feet.as_vec3());
            self.walkers.push(Walker {
                seat,
                distance: camera.map_or(0.0, |camera| camera.position.distance(world)),
                own: Some(seat) == hidden,
                inside: stands_covered(&pose, self.indoors.as_ref(), sim_feet),
                walks: shown.piece <= 0 && decks && shown.body == PlayerBody::Grounded,
                feet: world,
                up: piece.transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
                ship: feet.as_vec3(),
                ahead: Quat::from_rotation_y(-facing as f32) * Vec3::X,
                depth,
                soak: field(&entry, "soak").as_f64() as f32,
                velocity: piece
                    .transform_vector3(drawing::axes::point(field(&entry, "vel").as_vec3())),
            });
        }
        self.wet.step(&self.walkers, self.match_step);
    }

    /// Unity's `BrawlMarks`: a card lying on the deck, its top toward the seat's back.
    fn scuff(&mut self, then: &Seen, now: &Seen, alpha: f64, hidden: Option<usize>) {
        self.scuffs.clear();
        let Some(surfaces) = &self.surfaces else {
            return;
        };
        let entries = field(&now.snapshot, "seats").as_records();
        let (at, turn) = view::place(then, now, 0, alpha);
        let ship = view::matrix(at, turn);
        let up = ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let count = now
            .seats
            .len()
            .min(then.seats.len())
            .min(self.marks.count());
        for seat in 0..count {
            let shown = &now.seats[seat];
            let Some(entry) = MatchState::entry_of(entries, seat as i32) else {
                continue;
            };
            let (feet, facing) = view::seat_between(then, now, seat, alpha);
            let feet = sim::Vec3::new(feet.x, feet.y, feet.z);
            let standing = drawing::brawl_marks::Standing {
                piece: shown.piece,
                up: shown.up,
                feet,
                facing,
            };
            let shows = self.marks.show(
                seat as i32,
                &Braced::of(&entry),
                standing,
                Some(seat) == hidden,
                surfaces,
                &now.pose,
            );
            let Some(decal) = self.marks.decal(seat).filter(|_| shows) else {
                continue;
            };
            let back = -ship
                .transform_vector3(drawing::axes::point(decal.ahead))
                .normalize_or_zero();
            self.scuffs.push(Sprite {
                at: ship.transform_point3(drawing::axes::point(decal.at)) + up * SCUFF_LIFT,
                size: decal.size,
                rotation: lying_turn(up, back),
                colour: glam::Vec4::ONE,
                fade: 1.0,
                look: SpriteLook::Scuff,
                stretch: None,
                lying: Some(up),
                frame: None,
                inside: stands_covered(&now.pose, self.indoors.as_ref(), feet),
            });
        }
    }

    /// Unity's `SeatCharge.Wear`, as sashes on the figures' own joints (ADR 0510).
    fn wear_bands(&mut self, r: &mut Renderer, kinds: &[Arc<sim::bonus_kind::BonusKind>]) {
        // About 5 ms each: one a frame before any is needed, not all as bonuses are taken.
        let mut ahead = 1;
        for placed in self.crowd.placed().iter().filter(|placed| !placed.own) {
            let charge = &self.crowd.seats.seat(placed.seat).charge;
            let bare = charge.bands().is_empty();
            if bare && ahead == 0 {
                continue;
            }
            let which = self.crowd.figure_of(placed.seat);
            let worn = self.crowd.parts(placed.seat, Detail::Near);
            let trunk = self
                .trunks
                .entry((which, worn.to_vec()))
                .or_insert_with(|| {
                    ahead = 0;
                    Trunk::of(&self.crowd.figures[which], worn)
                });
            let Some(trunk) = trunk.as_ref().filter(|_| !bare) else {
                continue;
            };
            let rows = charge.band_rows(trunk.spine());
            for (band, (share, deep)) in charge.bands().iter().zip(rows) {
                let kind = band.kind;
                let Some(of) = usize::try_from(kind).ok().and_then(|at| kinds.get(at)) else {
                    continue;
                };
                let material = *self.band_coats.entry(kind).or_insert_with(|| {
                    let (colour, glow) = drawing::seat_charge::band_colours(of.mark);
                    r.add_material(&shoal_render::MaterialDesc {
                        base_color: drawing::maths::linear(colour),
                        roughness: 0.75,
                        emissive: glow.truncate(),
                        shading: crate::figure_shading::sash(),
                        casts_shadow: false,
                        ..Default::default()
                    })
                });
                let far = placed.detail != Detail::Near;
                let sash = (which, worn.to_vec(), [share, deep].map(f32::to_bits), far);
                let mesh = *self.sashes.entry(sash).or_insert_with(|| {
                    let (vertices, indices) = trunk.sash((share, deep), far);
                    r.add_skinned_mesh(&vertices, &indices)
                });
                self.items.push(SkinnedItem {
                    mesh,
                    material,
                    transform: placed.transform,
                    palette_offset: placed.palette_offset,
                    layers: layers(placed.inside),
                    wet: Wet::DRY,
                });
            }
        }
    }

    /// Goes on as far as the match came (none paused); a seek back starts it afresh.
    fn stir(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        hidden: Option<usize>,
        camera: Option<&Camera>,
        seconds: f32,
    ) {
        let tick = then.tick as f64 + (alpha * (now.tick - then.tick) as f64);
        let match_at = tick * sim::ticks::Ticks::SECONDS_PER_TICK;
        let match_seconds = match self.match_clock {
            Some(last) if match_at < last - 1.0 => {
                self.fx.clear();
                self.wet.clear();
                0.0
            }
            Some(last) => (match_at - last).max(0.0) as f32,
            None => 0.0,
        };
        self.match_clock = Some(match_at);
        self.match_step = match_seconds.min(LONGEST_STEP);
        let own = hidden.zip(camera).and_then(|(seat, camera)| {
            if now.seats.get(seat)?.body == PlayerBody::Out || then.seats.len() <= seat {
                return None;
            }
            let entries = field(&now.snapshot, "seats").as_records();
            let entry = MatchState::entry_of(entries, seat as i32)?;
            Some(Own {
                eye: camera.position,
                looking: camera.forward(),
                velocity: drawing::axes::point(field(&entry, "vel").as_vec3()),
                inside: inside_at(then, now, self.indoors.as_ref(), seat, alpha),
                state: State::of(&entry, &self.rules),
            })
        });
        self.fx
            .step(self.crowd.bodies(), own.as_ref(), seconds, match_seconds);
    }

    /// The film's own people, whom no seat stands behind; those of before let go.
    pub fn hire(&mut self, r: &mut Renderer, looks: &[FigureLook]) {
        let pool = Arc::clone(r.job_pool());
        self.hire_fitted(r, Fitted::of(&self.crowd.figures, looks, &pool));
    }

    /// `fitted` on `readied_figures`, which are this one's.
    pub fn hire_fitted(&mut self, r: &mut Renderer, fitted: Fitted) {
        let figures = Arc::clone(&self.crowd.figures);
        let (gpu, skins, mut made) = (&self.gpu, &self.skins, HashMap::new());
        let mut hired = Extras::hire(r, fitted, (&figures, gpu), |r, look| {
            dress(r, look, &figures, gpu, skins, &mut made)
        });
        hired.paints = made.into_values().collect();
        std::mem::replace(&mut self.extras, hired).free(r);
    }

    /// The film over: they go, and what no seat wears goes with them.
    pub fn dismiss(&mut self, r: &mut Renderer) {
        self.hire(r, &[]);
        for (figure, gpu) in self.crowd.figures().iter().zip(&self.gpu) {
            for (part, (_, mesh, _)) in figure.parts.iter().zip(&gpu.parts) {
                if figure_look::filmed_only(&part.name) {
                    r.remove_skinned_mesh(*mesh);
                }
            }
        }
        self.crowd.figures = Arc::default();
        self.crowd.figures = shed_figures();
    }

    /// Where each of those last acted holds a thing, in their order.
    pub fn grips(&self) -> &[grasp::Grip] {
        self.extras.grips()
    }

    /// How far the palms of those last acted are from where they are told.
    pub fn astray(&self, acted: &[Acted]) -> Vec<[Option<extras::Astray>; 2]> {
        self.extras.astray(acted, &self.extras_set())
    }

    /// Where each of these would have its eyes.
    pub fn eyes_of(&self, acted: &[Acted]) -> Vec<Vec3> {
        self.extras.eyes(acted, &self.extras_set())
    }

    fn extras_set(&self) -> extras::Set<'_> {
        extras::Set {
            figures: &self.crowd.figures,
            bones: &self.crowd.bones,
            floors: self.surfaces.as_ref().map(|on| (on, &self.stairs)),
            step: self.rules.step_height,
        }
    }

    /// Before `draw_seen`: who of them the frame shows.
    pub fn act(&mut self, r: &Renderer, acted: &[Acted], now: &Seen) {
        let mut extras = std::mem::take(&mut self.extras);
        let set = self.extras_set();
        let pose = now.pose.of_piece(0);
        let back = self.ship.inverse();
        let indoors = self.indoors.as_ref();
        extras.stand(r, acted, &set, |feet| {
            stands_covered(
                &pose,
                indoors,
                drawing::axes::to_sim(back.transform_point3(feet)),
            )
        });
        self.extras = extras;
    }
}

/// Up to where the water reached on it; all of it once it was nearly under.
fn worn_wet(damp: Damp, walker: Option<&Walker>, height: f32) -> Wet {
    let Some(walker) = walker.filter(|_| damp.amount > 0.0) else {
        return Wet::DRY;
    };
    if damp.reach > SOAKED_THROUGH {
        return Wet::all(damp.amount);
    }
    Wet {
        amount: damp.amount,
        below: walker.feet.y + (damp.reach * height * walker.up.y.max(0.0)),
        sea: false,
    }
}

/// Her surfaces, her grand stairs, what lies on her decks, her faces' sorting: made off the frame.
type Ground = (Surfaces, (Grand, Underfoot), Option<Indoors>);
