//! Her sinking as a frame shows it, on the CPU (Unity's `SinkingFx.Step`'s playing half,
//! `GashFx`, `DeckDebris`, `Flotsam`, `GashRents`, `FurnaceFires`, `StructureView`'s decks and
//! the iceberg): the steps the match thread published played on the piece of her each is on, as
//! that piece is drawn this frame, and everything going flown on to the frame's time of the
//! match. What comes out (`Frame`) is data — matrices, sprites, lights' places — that `gpu`
//! turns into draw items; nothing here touches a renderer, so the tests read it as it is.
//!
//! Time is the match's, never the wall's (Unity's `SinkingFx.To`): a step's grains start at the
//! tick before it, and a frame flies everything on to the time it draws, between its two ticks.
//! The one thing on another clock is the wreckage afloat: it rides the sea as drawn, at the
//! time the ocean is drawn at (`set_sea`), which runs on while the match stands still.
//! A time back from the last by more than `SEEK` is a seek, and clears what is going; less, it
//! is held. Unity took half a tick, but there the loop stepped between frames: here a step's
//! cues can be taken while the frame still draws the tick before it (ADR 0007), a tick back.

use super::plan::SinkingPlan;
use super::water::SinkingWater;
use super::{Played, Step};
use crate::match_loop::Seen;
use crate::view;
use drawing::deck_debris::DeckDebris;
use drawing::deck_wreck::{self, DeckWreck};
use drawing::flotsam::Flotsam;
use drawing::furnace_fires::{self, FurnaceFires};
use drawing::fx_cue::{Piece, What};
use drawing::gash_fx::{GashFx, Holder};
use drawing::gash_rents::GashRents;
use drawing::sinking_fx::{self, RAIN_HOLD, RAIN_SEEN};
use drawing::sprites::{FoamPatch, Sprite};
use drawing::swell::Swell;
use glam::{Affine3A, DMat3, DVec3, Mat4, Quat, Vec3};
use sim::basis::Basis;
use sim::funnel_fall::FunnelFall;
use sim::funnel_rest::FunnelRest;
use sim::match_config::MatchConfig;
use sim::sinking::cell_map::CellMap;
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use std::sync::Arc;

/// A collapsing deck blinks this many ticks on and off while warned, and takes FALL_SECONDS to
/// fall (StructureView's).
pub const BLINK_TICKS: i32 = 6;
pub const FALL_SECONDS: f64 = 0.5;

/// How far a funnel leans as it creaks, in degrees, how hard and how often it shudders, and the
/// seconds the lean takes to come on (StructureView's).
pub const LEAN_DEG: f64 = 3.0;
pub const SHUDDER_DEG: f64 = 0.5;
pub const SHUDDER_HZ: f64 = 5.0;
pub const LEANING: f64 = 1.0;

/// A frame's time of the match back from the last by more than this, in seconds, is a seek.
pub const SEEK: f64 = 1.0;

/// Where the eye is this frame: its world point, the way it looks, and the seat whose eyes they
/// are (none for a free camera or a station off her).
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub looking: Vec3,
    pub seat: Option<usize>,
}

/// A collapsing deck as drawn this frame (StructureView's `ShowDecks` and `Break`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckShown {
    /// Its number in the plan's decks.
    pub deck: usize,
    /// Its node: her piece's world matrix times where the fall has it in her ship space.
    pub node: Mat4,
    /// Her piece's world matrix, which its torn ends hang under.
    pub piece: Mat4,
    /// Whether its rim stands on the walls (before it falls; a deck that does not break up is
    /// all rim), its torn ends show, and its loose planks lie on it.
    pub rim: bool,
    pub torn: bool,
    pub loose: bool,
    /// Each shard's place under the node, coming apart as it lands.
    pub shards: Vec<Mat4>,
    /// Blinking while warned.
    pub lit: bool,
}

/// A falling funnel as drawn this frame (StructureView's `ShowFunnels`): its casing under her
/// piece's world matrix, the funnel over it under the piece's times its turn about its rim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunnelShown {
    /// Its number in the plan's funnels.
    pub funnel: usize,
    pub piece: Mat4,
    pub standing: Mat4,
}

/// A fire's lights this frame (FurnaceFires' client glue): world points and ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireShown {
    pub fire: usize,
    pub level: f32,
    /// The fire's spot, out of its mouth along `out`.
    pub mouth: Vec3,
    pub out: Vec3,
    /// The wash thrown back onto its front from before it, along `-out`.
    pub wash: Vec3,
}

/// What a frame draws of her sinking.
#[derive(Default)]
pub struct Frame {
    /// The match's time drawn, in ticks (a fraction between two).
    pub tick: f64,
    /// The pieces of her standing, each drawn once under its world matrix: her whole ship
    /// alone while she is whole.
    pub pieces: Vec<(i32, Mat4)>,
    /// The decks that collapse, as far down as they have come.
    pub decks: Vec<DeckShown>,
    /// Her funnels that fall, as far over as they have come.
    pub funnels: Vec<FunnelShown>,
    /// The splinters on her decks and her decks' falling planks, in the world (each mesh's
    /// matrix: place, turn and scale).
    pub splinters: Vec<Mat4>,
    pub chunks: Vec<Mat4>,
    /// Each rent shown: its slot in `GashRents`, and the world matrix of the piece it is in.
    pub rents: Vec<(usize, Mat4)>,
    /// The wreckage afloat: what each is, and its world matrix.
    pub flotsam: Vec<(Piece, Mat4)>,
    /// Her lifebuoys (`loose_view::rings`): each one's world matrix, and whether it is inside
    /// one of her cells (drawn indoors, the sea kept off it).
    pub rings: Vec<(Mat4, bool)>,
    /// The bonuses aboard (`loose_view::bonuses`): each one's world matrix (its cylinder's
    /// middle, scaled to its kind's size), its kind, and whether it is inside one of her cells.
    pub bonuses: Vec<(Mat4, usize, bool)>,
    /// Her watertight doors' leaves as far across their doorways as they are shut: each a unit
    /// box's world matrix, and whether it is inside one of her cells.
    pub leaves: Vec<(Mat4, bool)>,
    /// Her furnaces' fires lit near the eye.
    pub fires: Vec<FireShown>,
    /// The particles (`GashFx::sprites`) and the foam lying on the sea (`GashFx::foam`).
    pub sprites: Vec<Sprite>,
    pub foam: Vec<FoamPatch>,
    /// The berg in the world, and each growler in the world.
    pub iceberg: Option<(Mat4, Vec<Mat4>)>,
}

/// Her sinking's moving parts, played and flown by the match's clock.
pub struct SinkingScene {
    plan: Option<Arc<SinkingPlan>>,
    fx: GashFx,
    pub rents: GashRents,
    /// Rent slots laid since `take_laid`, whose meshes are new.
    laid: Vec<usize>,
    flotsam: Flotsam,
    /// The time the ocean is drawn at this frame, by its own clock.
    sea_time: f32,
    /// Per piece of her, its debris, and its cells (whether a point is under cover).
    debris: Vec<DeckDebris>,
    cells: Vec<Option<CellMap>>,
    wrecks: Vec<DeckWreck>,
    fires: FurnaceFires,
    /// Each fire's light as last wavered: on, and how much.
    lit_fires: Vec<(bool, f32)>,
    /// The piece the runnels stream on.
    runnels_on: Option<i32>,
    /// The match's time flown to, in seconds; below nothing before the first frame.
    at: f64,
    /// The newest tick played.
    played: i32,
    pub frame: Frame,
    /// Her water inside, her pours and her pockets' air, per piece (`water`).
    pub water: SinkingWater,
}

impl SinkingScene {
    /// Nothing going yet; the particles' stream seeded from the match's.
    pub fn new(seed: u64) -> Self {
        SinkingScene {
            plan: None,
            fx: GashFx::new(seed, None),
            rents: GashRents::new(),
            laid: Vec::new(),
            flotsam: Flotsam::new(),
            sea_time: 0.0,
            debris: Vec::new(),
            cells: Vec::new(),
            wrecks: Vec::new(),
            fires: FurnaceFires::new(Vec::new()),
            lit_fires: Vec::new(),
            runnels_on: None,
            at: -1.0,
            played: i32::MIN,
            frame: Frame::default(),
            water: SinkingWater::default(),
        }
    }

    /// Her plan, once the match thread has read it: her debris per piece, her decks' wrecks and
    /// her fires made of it.
    pub fn set_plan(&mut self, plan: Arc<SinkingPlan>) {
        self.debris = plan
            .layouts
            .iter()
            .map(|layout| DeckDebris::new(Arc::clone(layout)))
            .collect();
        self.cells = plan
            .layouts
            .iter()
            .map(|layout| {
                layout
                    .structure
                    .as_ref()
                    .map(|s| CellMap::new(Arc::clone(s)))
            })
            .collect();
        self.wrecks = plan
            .decks
            .iter()
            .map(|deck| DeckWreck::new(&deck.platform))
            .collect();
        self.fires = FurnaceFires::new(plan.fires.clone());
        self.water = SinkingWater::of(&plan);
        self.lit_fires = vec![(false, 0.0); plan.fires.len()];
        self.plan = Some(plan);
    }

    pub fn plan(&self) -> Option<&Arc<SinkingPlan>> {
        self.plan.as_ref()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// The decks' wrecks, in the plan's order.
    pub fn wrecks(&self) -> &[DeckWreck] {
        &self.wrecks
    }

    /// The sea as the ocean draws it this frame: its waves, and the time it is drawn at. The
    /// wreckage afloat rides it.
    pub fn set_sea(&mut self, swell: Option<Swell>, time: f32) {
        if let Some(swell) = swell {
            if self.flotsam.swell() != &swell {
                self.flotsam.set_swell(swell);
            }
        }
        self.sea_time = time;
    }

    /// Swimmers' wakes laid on the sea with the splashes' foam (`GashFx::wake`); they show
    /// from the next frame.
    pub fn lay_wakes(&mut self, wakes: &[drawing::people_fx::Wake]) {
        for wake in wakes {
            self.fx.wake(wake);
        }
    }

    /// The rent slots laid since last asked: their meshes are to be uploaded again.
    pub fn take_laid(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.laid)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// How many grains are up, splinters out, wreckage afloat.
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.fx.grains(),
            self.debris.iter().map(DeckDebris::count).sum(),
            self.flotsam.count(),
        )
    }

    /// Forgets what is going: a replay sought.
    pub fn clear(&mut self) {
        self.fx.clear();
        self.flotsam.clear();
        for debris in &mut self.debris {
            debris.clear();
        }
        self.rents.clear();
        self.runnels_on = None;
    }

    /// A frame: the steps published since the last played on her as drawn between two ticks
    /// (`alpha` of the way from `then` to `now`), seen from an eye; what to draw left in
    /// `frame`.
    pub fn show(&mut self, steps: &[Step], then: &Seen, now: &Seen, alpha: f64, eye: Eye) {
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces());
        let matrices: Vec<Mat4> = (0..count as i32)
            .map(|piece| piece_matrix(then, now, piece, alpha))
            .collect();
        let standing = standing(now);
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        let seconds = tick * Ticks::SECONDS_PER_TICK;

        // Each piece's debris where its piece is drawn, nothing landing on a deck gone.
        for (piece, debris) in self.debris.iter_mut().enumerate() {
            debris.place(transform_of(matrices[piece]));
            debris.fallen(now.pose.collapsed.iter());
        }

        let seen = self.eye_on(&eye, now, &standing, &matrices);
        for step in steps {
            if step.tick <= self.played && step.tick > self.played - Ticks::RATE {
                continue;
            }
            self.played = step.tick;
            self.to((step.tick - 1) as f64 * Ticks::SECONDS_PER_TICK);
            let burning = Arc::clone(&step.burning);
            let mut index = 0;
            self.fires.show(|_| {
                let level = burning.get(index).copied().unwrap_or(1.0);
                index += 1;
                level
            });
            for played in &step.cues {
                self.play(played, &step.collapsed, &matrices, &eye, &seen);
            }
        }
        self.to(seconds);
        // The wreckage afloat on to the sea's time, and a splash where each piece came down.
        self.flotsam.see_from(eye.at);
        self.flotsam.ride(self.sea_time);
        for entry in self.flotsam.take_entries() {
            self.fx.splash(entry.at, entry.strength, entry.size);
        }
        if let (true, Some(piece)) = (self.fx.streams(), self.runnels_on) {
            let to_world = matrices.get(piece as usize).copied().unwrap_or(matrices[0]);
            self.fx.hold_runnels(Affine3A::from_mat4(to_world));
        }

        self.draw(&standing, &matrices, tick, now, &seen);
        self.water
            .show(then, now, alpha, &standing, &matrices, eye.at);
    }

    /// Her lifebuoys as drawn between two ticks (Unity's `LooseView.ShowRings`): hung on their
    /// railings, held before their holders, lying loose; each under the piece of her it hangs
    /// on, indoors where one of that piece's cells covers it. A ring held by the seat whose
    /// eyes these are turns with the eye's own look, as the local seat's wish does.
    pub fn place_rings(
        &mut self,
        config: &MatchConfig,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        eye: &Eye,
    ) {
        self.frame.rings.clear();
        // Her sinking shown alone (the tests', a still's before any match) has no props.
        if then.snapshot.get("props").is_none() || now.snapshot.get("props").is_none() {
            return;
        }
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces()).max(1);
        let matrix = |piece: i32| {
            let piece = if piece >= 0 && (piece as usize) < count {
                piece
            } else {
                0
            };
            (piece, piece_matrix(then, now, piece, alpha))
        };
        let local = eye.seat.and_then(|seat| {
            let piece = now.seats.get(seat)?.piece;
            let to_ship = matrix(piece).1.inverse();
            let ahead = to_ship.transform_vector3(eye.looking);
            (ahead.x.abs() + ahead.z.abs() > 1e-4)
                .then(|| (seat as i32, (ahead.z as f64).atan2(ahead.x as f64)))
        });
        let standing = standing(now);
        let rings = drawing::loose_view::rings(
            &config.ship,
            &config.rules,
            &then.snapshot,
            &now.snapshot,
            alpha,
            local,
        );
        for ring in rings.into_iter().flatten() {
            let on = match ring.hang {
                drawing::loose_view::Hang::Piece(piece) => piece,
                drawing::loose_view::Hang::Along => self
                    .plan
                    .as_ref()
                    .map_or(0, |plan| plan.along(&standing, ring.middle.x)),
            };
            let (on, ship) = matrix(on);
            let inside = drawing::cover::covered(
                self.cells.get(on as usize).and_then(Option::as_ref),
                ring.middle,
            );
            let at = ship
                * Mat4::from_rotation_translation(ring.turn(), drawing::axes::point(ring.middle));
            self.frame.rings.push((at, inside));
        }
    }

    /// The bonuses aboard as the tick shows them (Unity's `LooseView.ShowBonuses`): each an
    /// upright cylinder of its kind's size on its spot, under the piece of her its spot lies
    /// along, indoors where one of that piece's cells covers it.
    pub fn place_bonuses(&mut self, config: &MatchConfig, then: &Seen, now: &Seen, alpha: f64) {
        self.frame.bonuses.clear();
        let Some(rules) = &config.bonus_rules else {
            return;
        };
        let placed = drawing::loose_view::bonuses(
            &now.snapshot,
            &[],
            &rules.kinds,
            &config.ship.bonus_spots,
        );
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces()).max(1);
        let standing = standing(now);
        for bonus in placed.into_iter().flatten() {
            let along = self
                .plan
                .as_ref()
                .map_or(0, |plan| plan.along(&standing, bonus.middle.x));
            let on = if along >= 0 && (along as usize) < count {
                along
            } else {
                0
            };
            let ship = piece_matrix(then, now, on, alpha);
            let inside = drawing::cover::covered(
                self.cells.get(on as usize).and_then(Option::as_ref),
                bonus.middle,
            );
            let at = ship
                * Mat4::from_scale_rotation_translation(
                    Vec3::new(bonus.radius, bonus.height, bonus.radius),
                    Quat::IDENTITY,
                    drawing::axes::point(bonus.middle),
                );
            self.frame.bonuses.push((at, bonus.kind, inside));
        }
    }

    /// Her watertight doors' leaves (Unity's `StructureView.ShowLeaves`): each as far across
    /// its doorway as the poses between the two ticks have it shut (`DoorLeaves::shut_in`), a
    /// steel slab `LEAF_THICKNESS` thick from the jamb it slides from, under the piece its
    /// doorway lies along, indoors where one of that piece's cells covers it. None shut at all,
    /// or burst, is not drawn.
    pub fn place_leaves(&mut self, config: &MatchConfig, then: &Seen, now: &Seen, alpha: f64) {
        use sim::door_leaves::DoorLeaves;
        self.frame.leaves.clear();
        let Some(structure) = &config.ship.structure else {
            return;
        };
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces()).max(1);
        let standing = standing(now);
        for door in structure.openings.iter().filter(|door| door.shuts_at_hit) {
            let was = DoorLeaves::shut_in(&then.pose, &door.name);
            let is = DoorLeaves::shut_in(&now.pose, &door.name);
            let burst = now
                .pose
                .opened
                .get(&door.name)
                .is_some_and(|&opened| opened >= 2);
            let shut = was + (is - was) * alpha;
            if shut <= 0.0 || burst {
                continue;
            }
            let leaf = DoorLeaves::leaf(door, shut.min(1.0), LEAF_THICKNESS);
            let middle = leaf.get_center();
            let along = self
                .plan
                .as_ref()
                .map_or(0, |plan| plan.along(&standing, middle.x));
            let on = if along >= 0 && (along as usize) < count {
                along
            } else {
                0
            };
            let ship = piece_matrix(then, now, on, alpha);
            let inside = drawing::cover::covered(
                self.cells.get(on as usize).and_then(Option::as_ref),
                middle,
            );
            let at = ship
                * Mat4::from_scale_rotation_translation(
                    drawing::axes::point(leaf.size).abs(),
                    Quat::IDENTITY,
                    drawing::axes::point(middle),
                );
            self.frame.leaves.push((at, inside));
        }
    }

    /// The eye in the space of the piece it looks from, and whether it is out on an open deck
    /// there (Unity's `EyeOutOnDeck`: a seat's eyes, under no cover, over a deck).
    fn eye_on(&self, eye: &Eye, now: &Seen, standing: &[i32], matrices: &[Mat4]) -> Seen_ {
        let piece = eye
            .seat
            .and_then(|seat| now.seats.get(seat))
            .map(|seat| seat.piece)
            .filter(|&piece| piece >= 0 && (piece as usize) < matrices.len())
            .unwrap_or_else(|| standing.first().copied().unwrap_or(0));
        let to_ship = matrices[piece as usize].inverse();
        let in_ship = to_ship.transform_point3(eye.at);
        let ahead = to_ship.transform_vector3(eye.looking);
        let level = sim::vec2::Vec2::new(ahead.x as f64, ahead.z as f64);
        let looking = if level.length_squared() > 1e-4 {
            level.normalized()
        } else {
            sim::vec2::Vec2::new(1.0, 0.0)
        };
        let point = to_sim(in_ship);
        let out_on_deck = eye.seat.is_some()
            && !drawing::cover::covered(
                self.cells.get(piece as usize).and_then(Option::as_ref),
                point,
            )
            && self.plan.as_ref().is_some_and(|plan| {
                on_deck(
                    &plan.layouts[(piece as usize).min(plan.layouts.len() - 1)],
                    point,
                )
            });
        Seen_ {
            piece,
            in_ship: point,
            looking,
            out_on_deck,
        }
    }

    /// A cue played on the piece of her it is on (Unity's `SinkingFx.Step`'s loop).
    fn play(
        &mut self,
        played: &Played,
        collapsed: &[String],
        matrices: &[Mat4],
        eye: &Eye,
        seen: &Seen_,
    ) {
        let cue = &played.cue;
        let piece = (played.piece.max(0) as usize).min(matrices.len() - 1);
        let ship = matrices[piece];

        // Nobody sees their own splash: the eyes are in it.
        if cue.seat() >= 0 && Some(cue.seat() as usize) == eye.seat {
            return;
        }

        match cue.what {
            What::Rent => {
                let slot = self.rents.lay(cue);
                if !self.laid.contains(&slot) {
                    self.laid.push(slot);
                }
            }
            What::Flotsam { wreck } => {
                // A piece from under the sea starts from the sea.
                let mut from = ship.transform_point3(glam_of(cue.position));
                from.y = from.y.max(0.0);
                let to = ship.transform_point3(glam_of(cue.end));
                let away = ship.transform_vector3(glam_of(cue.toward));
                self.flotsam
                    .throw(wreck, from, to, glam::Vec2::new(away.x, away.z));
            }
            What::Planks | What::Slide | What::Chunks => {
                self.on_decks(played, piece, ship, collapsed, eye, seen);
            }
            What::Rain => {
                if seen.out_on_deck {
                    self.fx
                        .rain(eye.at, eye.looking, cue.strength as f32, RAIN_HOLD);
                }
            }
            _ => {
                self.fx.play(cue, &Affine3A::from_mat4(ship), Some(eye.at));
            }
        }
    }

    /// A cue played on her decks (Unity's `SinkingFx.OnDecks`): a collapse's planks raining
    /// round it and before the eye when it is near; its wreckage falling; loose gear sliding
    /// down the deck the eye stands on, and water streaming down the run it leaves.
    fn on_decks(
        &mut self,
        played: &Played,
        piece: usize,
        ship: Mat4,
        collapsed: &[String],
        eye: &Eye,
        seen: &Seen_,
    ) {
        let cue = &played.cue;
        let Some(debris) = self.debris.get_mut(piece) else {
            return;
        };
        debris.fallen(collapsed.iter());
        // The eye in this piece's space, as its debris hangs.
        let to_ship = ship.inverse();
        let eye_in = to_sim(to_ship.transform_point3(eye.at));
        let ahead = to_ship.transform_vector3(eye.looking);
        let level = sim::vec2::Vec2::new(ahead.x as f64, ahead.z as f64);
        let looking = if level.length_squared() > 1e-4 {
            level.normalized()
        } else {
            seen.looking
        };
        match cue.what {
            What::Planks => {
                let from = ship.transform_point3(glam_of(cue.position));
                let near = from.distance(eye.at) < RAIN_SEEN;
                debris.rain(cue.position, cue.radius, near.then_some(eye_in), looking);
                // Its grit blows on past an eye out on deck near it (FxAroundEye.drift).
                if near && seen.out_on_deck {
                    self.fx.drift(from, eye.at);
                }
            }
            What::Chunks => debris.fall(cue.position, cue.end, cue.radius),
            What::Slide => {
                if eye.seat.is_none() {
                    return;
                }
                let half = sim::vec2::Vec2::new(cue.end.x, cue.end.z);
                let middle = sim::vec2::Vec2::new(cue.position.x, cue.position.z);
                let deck = sim::rect2::Rect2::new(middle - half, half * 2.0);
                let feet = eye_in.y - drawing::eye::EYE_HEIGHT as f64;
                if !deck.has_point(sim::vec2::Vec2::new(eye_in.x, eye_in.z))
                    || (feet - cue.position.y).abs() >= sinking_fx::ON_DECK
                {
                    return;
                }
                let downhill = sim::vec2::Vec2::new(cue.toward.x, cue.toward.z);
                let run = debris.slide(deck, cue.position.y, downhill, eye_in, looking);
                if run.z < sinking_fx::RUNNEL_LEAST {
                    return;
                }
                let lift = cue.position.y + sinking_fx::RUNNEL_LIFT;
                let start =
                    ship.transform_point3(Vec3::new(run.x as f32, lift as f32, run.y as f32));
                let way = ship
                    .transform_vector3(Vec3::new(downhill.x as f32, 0.0, downhill.y as f32))
                    .normalize_or_zero();
                let up = ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
                self.fx.runnels(
                    start,
                    way,
                    up,
                    run.z as f32,
                    sinking_fx::RUNNEL_HOLD,
                    Some(Holder {
                        id: played.piece.max(0) as u64,
                        to_world: Affine3A::from_mat4(ship),
                    }),
                );
                self.runnels_on = Some(piece as i32);
            }
            _ => {}
        }
    }

    /// Everything going flown on to a time of the match; a time back from theirs by more than
    /// SEEK is a seek, and one back by less is held where it is.
    fn to(&mut self, seconds: f64) {
        let by = seconds - self.at;
        if self.at < 0.0 || by < -SEEK {
            if self.at >= 0.0 {
                self.clear();
            }
            self.at = seconds;
            return;
        }
        if by > 0.0 {
            let by = by as f32;
            self.fx.advance(by);
            self.flotsam.advance(by);
            for debris in &mut self.debris {
                debris.advance(by);
            }
            self.at = seconds;
        }
    }

    /// What the frame draws, into `frame`.
    fn draw(&mut self, standing: &[i32], matrices: &[Mat4], tick: f64, now: &Seen, seen: &Seen_) {
        let frame = &mut self.frame;
        frame.tick = tick;
        frame.pieces.clear();
        for &piece in standing {
            if let Some(&matrix) = matrices.get(piece as usize) {
                frame.pieces.push((piece, matrix));
            }
        }

        frame.splinters.clear();
        frame.chunks.clear();
        for (piece, debris) in self.debris.iter().enumerate() {
            let ship = matrices[piece];
            for drawn in debris.pieces() {
                frame.splinters.push(
                    ship * Mat4::from_scale_rotation_translation(
                        Vec3::splat(drawn.scale),
                        drawn.turn,
                        drawn.at,
                    ),
                );
            }
            for drawn in debris.chunks() {
                frame.chunks.push(
                    ship * Mat4::from_scale_rotation_translation(
                        Vec3::splat(drawn.scale),
                        drawn.turn,
                        drawn.at,
                    ),
                );
            }
        }

        frame.rents.clear();
        if let Some(plan) = &self.plan {
            for (slot, rent) in self.rents.torn().iter().enumerate() {
                if rent.shown {
                    let piece = plan.along(standing, rent.x) as usize;
                    frame
                        .rents
                        .push((slot, matrices.get(piece).copied().unwrap_or(matrices[0])));
                }
            }
        }

        frame.flotsam.clear();
        for flot in self.flotsam.pieces() {
            if flot.state != drawing::flotsam::State::Idle {
                frame.flotsam.push((
                    flot.piece,
                    Mat4::from_rotation_translation(flot.turn, flot.at),
                ));
            }
        }

        frame.decks.clear();
        frame.funnels.clear();
        frame.fires.clear();
        frame.iceberg = None;
        if let Some(plan) = &self.plan {
            for (index, deck) in plan.decks.iter().enumerate() {
                let fallen = if tick < deck.at as f64 {
                    0.0
                } else {
                    ((tick - deck.at as f64) * Ticks::SECONDS_PER_TICK / FALL_SECONDS)
                        .clamp(0.0, 1.0)
                };
                let piece = plan.along(standing, deck.middle) as usize;
                let ship = matrices.get(piece).copied().unwrap_or(matrices[0]);
                let wrecked = deck_wreck::wrecked(&deck.platform, deck.floor, fallen);
                let wreck = &self.wrecks[index];
                let apart = DeckWreck::apart(fallen) as f32;
                let shards = wreck
                    .rests
                    .iter()
                    .map(|rest| {
                        let rest = mat4_of(rest);
                        let (_, turn, at) = rest.to_scale_rotation_translation();
                        Mat4::from_rotation_translation(
                            Quat::IDENTITY.slerp(turn, apart),
                            Vec3::ZERO.lerp(at, apart),
                        )
                    })
                    .collect();
                frame.decks.push(DeckShown {
                    deck: index,
                    node: ship * mat4_of(&wrecked),
                    piece: ship,
                    rim: !wreck.breaks || fallen <= 0.0,
                    torn: wreck.breaks && fallen > 0.0,
                    loose: wreck.breaks && fallen >= 1.0,
                    shards,
                    lit: now.pose.collapsing.contains(&deck.platform.name)
                        && (now.tick / BLINK_TICKS) % 2 == 0,
                });
            }

            for (index, funnel) in plan.funnels.iter().enumerate() {
                let blocker = &plan.layouts[0].blockers[funnel.blocker];
                let piece = plan.along(standing, blocker.centre.x) as usize;
                let ship = matrices.get(piece).copied().unwrap_or(matrices[0]);
                // Standing until the pose has its fall (warned), as Unity's did.
                let falling = now
                    .pose
                    .falls
                    .iter()
                    .any(|fall| fall.fitting.name == funnel.fall.fitting.name);
                let turned = if falling {
                    funnel_turned(&funnel.fall, tick, funnel.rest, funnel.foot)
                } else {
                    Mat4::IDENTITY
                };
                frame.funnels.push(FunnelShown {
                    funnel: index,
                    piece: ship,
                    standing: ship * turned,
                });
            }

            // Her fires waver near the eye, in the space of the piece the eye looks from.
            let changed = self.fires.waver(
                tick * Ticks::SECONDS_PER_TICK,
                seen.in_ship,
                drawing::furnaces::flame,
            );
            for drawn in changed {
                self.lit_fires[drawn.fire] = (drawn.on, drawn.level);
            }
            for (index, fire) in self.fires.fires().iter().enumerate() {
                let (on, level) = self.lit_fires[index];
                if !on || level <= 0.0 {
                    continue;
                }
                let piece = plan.along(standing, fire.mouth.x) as usize;
                let ship = matrices.get(piece).copied().unwrap_or(matrices[0]);
                frame.fires.push(FireShown {
                    fire: index,
                    level,
                    mouth: ship.transform_point3(glam_of(fire.mouth)),
                    out: ship
                        .transform_vector3(glam_of(fire.out))
                        .normalize_or_zero(),
                    wash: ship.transform_point3(glam_of(furnace_fires::washes(fire))),
                });
            }

            if let Some(berg) = &plan.iceberg {
                let shown = berg.show(tick);
                let at = mat4_of(&shown.berg);
                frame.iceberg =
                    Some((at, shown.growlers.iter().map(|g| at * mat4_of(g)).collect()));
            }
        }

        frame.sprites.clear();
        self.fx.sprites(&mut frame.sprites);
        frame.foam.clear();
        self.fx.foam(&mut frame.foam);
    }
}

/// The eye as a frame sees it from the piece it looks from.
struct Seen_ {
    #[allow(dead_code)]
    piece: i32,
    in_ship: sim::Vec3,
    looking: sim::vec2::Vec2,
    out_on_deck: bool,
}

/// The pieces of her standing at a tick, aft to fore: her whole ship while she is whole.
/// How thick a watertight door's leaf is drawn, in metres (Unity's `StructureView.LeafThickness`).
pub const LEAF_THICKNESS: f64 = 0.06;

pub fn standing(seen: &Seen) -> Vec<i32> {
    if seen.pose.pieces.is_empty() || seen.pose.standing.is_empty() {
        vec![0]
    } else {
        seen.pose.standing.clone()
    }
}

/// A piece of her placed between two ticks, as a world matrix (`view::place`): her whole
/// ship's for a piece neither tick has.
pub fn piece_matrix(then: &Seen, now: &Seen, piece: i32, alpha: f64) -> Mat4 {
    let has = |seen: &Seen| piece == 0 || (piece as usize) <= seen.pose.pieces.len();
    let piece = if has(then) && has(now) { piece } else { 0 };
    let (at, turn) = view::place(then, now, piece, alpha);
    view::matrix(at, turn)
}

/// Whether a point of a layout's space stands over one of its decks, within the headroom a
/// body has there (Unity's `MatchView.OnDeck`).
fn on_deck(layout: &sim::ship_layout::ShipLayout, point: sim::Vec3) -> bool {
    const HEADROOM: f64 = 4.0;
    layout.platforms.iter().any(|platform| {
        point.y >= platform.height - 0.5
            && point.y <= platform.height + HEADROOM
            && platform
                .area
                .has_point(sim::vec2::Vec2::new(point.x, point.z))
    })
}

fn glam_of(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

fn to_sim(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}

/// Where a falling funnel is turned at a fractional tick, in her ship space (StructureView's
/// `Turned`, the Godot game's FunnelArt.turned): leaning `LEAN_DEG` and shuddering from its
/// creak, then over from there, faster as it goes, to `rest` degrees (at least the lean) about
/// its rim at its foot on the side it falls (`FunnelRest::rim`).
pub fn funnel_turned(fall: &FunnelFall, tick: f64, rest: f64, foot: f64) -> Mat4 {
    let seconds = (tick - fall.warned_at as f64) * Ticks::SECONDS_PER_TICK;
    let mut degrees = 0.0;
    if tick >= fall.warned_at as f64 {
        let lean = (seconds / LEANING).min(1.0);
        degrees = LEAN_DEG * lean
            + SHUDDER_DEG * lean * (std::f64::consts::TAU * SHUDDER_HZ * seconds).sin();
    }
    let fallen = fall.fallen(tick);
    if fallen > 0.0 {
        degrees = LEAN_DEG + (rest.max(LEAN_DEG) - LEAN_DEG) * fallen * fallen;
    }
    let axis = DVec3::new(fall.along.y, 0.0, -fall.along.x).normalize_or(DVec3::Z);
    let turn = glam::DQuat::from_axis_angle(axis, degrees.to_radians());
    let rim = FunnelRest::rim(fall, foot);
    let rim = DVec3::new(rim.x, rim.y, rim.z);
    glam::DMat4::from_rotation_translation(turn, rim - turn * rim).as_mat4()
}

/// A transform of her ship space as a matrix.
pub fn mat4_of(t: &Transform3D) -> Mat4 {
    let cols = [t.basis.x(), t.basis.y(), t.basis.z()];
    let turn = DMat3::from_cols(
        DVec3::new(cols[0].x, cols[0].y, cols[0].z),
        DVec3::new(cols[1].x, cols[1].y, cols[1].z),
        DVec3::new(cols[2].x, cols[2].y, cols[2].z),
    );
    let at = DVec3::new(t.origin.x, t.origin.y, t.origin.z);
    glam::DMat4::from_cols(
        turn.x_axis.extend(0.0),
        turn.y_axis.extend(0.0),
        turn.z_axis.extend(0.0),
        at.extend(1.0),
    )
    .as_mat4()
}

/// A rigid world matrix as a transform of her ship space to the world's.
pub fn transform_of(m: Mat4) -> Transform3D {
    let (_, turn, at) = m.to_scale_rotation_translation();
    let turn = DMat3::from_quat(turn.as_dquat().normalize());
    let row = |i: usize| {
        let r = turn.row(i);
        sim::Vec3::new(r.x, r.y, r.z)
    };
    Transform3D::new(
        Basis::new(row(0), row(1), row(2)),
        sim::Vec3::new(at.x as f64, at.y as f64, at.z as f64),
    )
}
