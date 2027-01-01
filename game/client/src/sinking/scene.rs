//! Her sinking on the CPU, by the match's clock (the wreckage afloat by the sea's), for `gpu`.

use super::plan::{DeckPlan, FunnelPlan, SinkingPlan};
use super::water::{SinkingWater, SEEK};
use super::{Played, Step};
use crate::seen::Seen;
use crate::view;
use drawing::deck_debris::DeckDebris;
use drawing::deck_wreck::{self, DeckWreck};
use drawing::flotsam::{self, Flot, Flotsam};
use drawing::furnace_fires::{self, FurnaceFires};
use drawing::fx_cue::{FxCue, Piece, What};
use drawing::gash_fx::{GashFx, Holder};
use drawing::gash_rents::GashRents;
use drawing::her_bulk::Bulk;
use drawing::sea_stir::Stir;
use drawing::side_spray::{Sea, SideSpray};
use drawing::sinking_fx::{self, RAIN_HOLD, RAIN_SEEN};
use drawing::sprites::{FoamPatch, Sprite};
use drawing::swell::Swell;
use drawing::{axes, struck_hand};
use glam::{Affine3A, DMat3, DVec3, Mat4, Quat, Vec3};
use sim::basis::Basis;
use sim::funnel_fall::FunnelFall;
use sim::funnel_rest::FunnelRest;
use sim::match_config::MatchConfig;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use std::sync::Arc;

/// Ticks a warned deck blinks on and off (StructureView's).
pub const BLINK_TICKS: i32 = 6;
const FALL_SECONDS: f64 = 0.5;

/// A creaking funnel's lean and shudder, degrees, and the lean's seconds (StructureView's).
pub const LEAN_DEG: f64 = 3.0;
const SHUDDER_DEG: f64 = 0.5;
pub const SHUDDER_HZ: f64 = 5.0;
const LEANING: f64 = 1.0;

/// A floating piece's least reach over the sea (m), and the foam it wears a second.
const FLOT_RADIUS: f32 = 0.3;
const FLOT_FOAM: f32 = 0.05;

/// `seat`: none for a free camera or a station off her.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub looking: Vec3,
    pub seat: Option<usize>,
}

/// A collapsing deck as drawn this frame (StructureView's `ShowDecks` and `Break`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckShown {
    pub deck: usize,
    /// Her piece's world matrix times where the fall has it in her ship space.
    pub node: Mat4,
    /// Her piece's world matrix, which its torn ends hang under.
    pub piece: Mat4,
    /// Rim on the walls until it falls; a deck that does not break up is all rim.
    pub rim: bool,
    pub torn: bool,
    pub loose: bool,
    /// Under the node, coming apart as it lands.
    pub shards: Vec<Mat4>,
    pub lit: bool,
}

/// StructureView's `ShowFunnels`: casing under her piece, funnel under it turned about its rim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunnelShown {
    pub funnel: usize,
    pub piece: Mat4,
    pub standing: Mat4,
}

/// FurnaceFires' client glue, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireShown {
    pub fire: usize,
    pub level: f32,
    pub mouth: Vec3,
    pub out: Vec3,
    /// Thrown back onto its front from before it, along `-out`.
    pub wash: Vec3,
    /// Its front and which of the kit's that is; none where a film has coals of its own.
    pub front: Option<(Mat4, &'static str)>,
}

#[derive(Default)]
pub struct Frame {
    /// Her whole ship alone while she is whole.
    pub pieces: Vec<(i32, Mat4)>,
    pub decks: Vec<DeckShown>,
    pub funnels: Vec<FunnelShown>,
    /// The splinters on her decks and her decks' falling planks: place, turn and scale.
    pub splinters: Vec<Mat4>,
    pub chunks: Vec<Mat4>,
    /// Slot in `GashRents`, and the matrix of the piece it is in.
    pub rents: Vec<(usize, Mat4)>,
    pub flotsam: Vec<(Piece, Mat4)>,
    /// Inside one of her cells: drawn indoors, the sea kept off it.
    pub rings: Vec<(Mat4, bool)>,
    /// Loose furniture and cargo: a unit box's matrix, its `loose_view::LOOKS`, if in a cell.
    pub props: Vec<(Mat4, usize, bool)>,
    /// Matrix at its foot, its kind, and whether inside one of her cells.
    pub bonuses: Vec<(Mat4, usize, bool)>,
    /// A unit box's matrix per leaf, as far across as shut, and whether inside a cell.
    pub leaves: Vec<(Mat4, bool)>,
    pub fires: Vec<FireShown>,
    pub sprites: Vec<Sprite>,
    pub foam: Vec<FoamPatch>,
    pub iceberg: Option<(Mat4, Vec<Mat4>)>,
}

/// Ticks past its own that a splash waits for feet drawn over a trough.
const SPLASH_WAITS: i32 = 6;

/// A prop at rest, kept while its entry is the same.
struct Rested {
    entry: Arc<Snapshot>,
    on: i32,
    at: Mat4,
    inside: bool,
}

pub struct SinkingScene {
    /// Filmed (ADR 0121): each frame waits for its own water, so a run films twice alike.
    pub framed: bool,
    /// What she throws as she breaks is not drawn till it is afloat.
    pub throws_unseen: bool,
    /// The sea throws nothing off her side.
    pub sides_dry: bool,
    /// Seconds since its match's last tick, the sea still moving: what was thrown comes down.
    pub ran_on: f64,
    plan: Option<Arc<SinkingPlan>>,
    sides: SideSpray,
    /// `at` when they were last stepped.
    sprayed_at: f64,
    fx: GashFx,
    pub rents: GashRents,
    /// Rent slots laid since `take_laid`, whose meshes are new.
    laid: Vec<usize>,
    flotsam: Flotsam,
    /// The ocean's own clock.
    sea_time: f32,
    /// Seats' splashes told, each with its tick, until the feet drawn are in the sea.
    splashes: Vec<(Played, i32)>,
    debris: Vec<DeckDebris>,
    /// Per piece, as `bulks`.
    cells: Vec<Option<CellMap>>,
    bulks: Vec<Option<Bulk>>,
    wrecks: Vec<DeckWreck>,
    fires: FurnaceFires,
    lit_fires: Vec<(bool, f32)>,
    /// `loose_view::looks_of` her layout; none before the first frame.
    looks: Vec<Option<usize>>,
    rested: Vec<Option<Rested>>,
    hands: struck_hand::Hands,
    runnels_on: Option<i32>,
    /// Seconds; below nothing before the first frame.
    at: f64,
    played: i32,
    pub frame: Frame,
    pub water: SinkingWater,
    /// `People::borne`: metres the swell bears each seat up, and the ring it holds.
    pub borne: Vec<f32>,
}

/// None for one straight up or down.
fn level_way(ahead: Vec3) -> Option<sim::vec2::Vec2> {
    let level = sim::vec2::Vec2::new(ahead.x as f64, ahead.z as f64);
    (level.length_squared() > 1e-4).then(|| level.normalized())
}

impl SinkingScene {
    pub fn new(seed: u64) -> Self {
        SinkingScene {
            framed: false,
            throws_unseen: false,
            sides_dry: false,
            ran_on: 0.0,
            plan: None,
            sides: SideSpray::new(seed),
            sprayed_at: 0.0,
            fx: GashFx::new(seed, None),
            rents: GashRents::new(),
            laid: Vec::new(),
            flotsam: Flotsam::new(),
            sea_time: 0.0,
            splashes: Vec::new(),
            debris: Vec::new(),
            cells: Vec::new(),
            bulks: Vec::new(),
            wrecks: Vec::new(),
            fires: FurnaceFires::new(Vec::new()),
            lit_fires: Vec::new(),
            looks: Vec::new(),
            rested: Vec::new(),
            hands: struck_hand::Hands::default(),
            runnels_on: None,
            at: -1.0,
            played: i32::MIN,
            frame: Frame::default(),
            water: SinkingWater::default(),
            borne: Vec::new(),
        }
    }

    /// Lit as her inside is: in a cell of the piece `on`, where her faces are sorted indoors.
    fn inside(&self, on: i32, at: sim::Vec3) -> bool {
        let indoors = self.plan.as_ref().and_then(|plan| plan.indoors.as_ref());
        let cells = self.cells.get(on as usize).and_then(Option::as_ref);
        drawing::inside::inside(indoors, cells, at)
    }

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
        self.bulks = plan.layouts.iter().map(|part| Bulk::of(part)).collect();
        self.wrecks = plan
            .decks
            .iter()
            .map(|deck| DeckWreck::new(&deck.platform))
            .collect();
        self.fires = FurnaceFires::new(plan.fires.clone());
        self.water = SinkingWater::of(&plan);
        self.water.framed = self.framed;
        self.lit_fires = vec![(false, 0.0); plan.fires.len()];
        self.plan = Some(plan);
    }

    pub fn plan(&self) -> Option<&Arc<SinkingPlan>> {
        self.plan.as_ref()
    }

    #[cfg(test)]
    pub fn wrecks(&self) -> &[DeckWreck] {
        &self.wrecks
    }

    /// The sea as the ocean draws it this frame, for the wreckage afloat to ride.
    pub fn set_sea(&mut self, swell: Option<Swell>, time: f32) {
        if let Some(swell) = swell {
            self.fx.sea_going = swell.going;
            if self.flotsam.swell() != &swell {
                self.flotsam.set_swell(swell);
            }
        }
        self.sea_time = time;
    }

    /// What she throws in the sea and what floats there, stirring it.
    pub fn stirs(&self, out: &mut Vec<Stir>) {
        self.fx.stirs(out);
        let afloat = |flot: &&Flot| flot.state == flotsam::State::Afloat;
        out.extend(self.flotsam.pieces().iter().filter(afloat).map(|flot| {
            let hull = flotsam::hull(flot.piece);
            Stir {
                at: flot.at,
                radius: hull.half.max_element().max(FLOT_RADIUS),
                going: flot.velocity(),
                plunge: 0.0,
                foam: FLOT_FOAM,
            }
        }));
    }

    /// A film's own water, thrown as the match's is.
    pub fn throw(&mut self, cue: &FxCue, ship: Mat4, eye: Vec3) {
        (self.fx).play(cue, &Affine3A::from_mat4(ship), Some(eye));
    }

    /// Their meshes are to be uploaded again.
    pub fn take_laid(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.laid)
    }

    /// Grains up, splinters out, wreckage afloat.
    #[cfg(test)]
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.fx.grains(),
            self.debris.iter().map(DeckDebris::count).sum(),
            self.flotsam.count(),
        )
    }

    /// A replay made again at another moment, near or far, before or after.
    pub fn seek(&mut self) {
        self.clear();
        self.hands = struck_hand::Hands::default();
        self.at = -1.0;
        self.played = i32::MIN;
    }

    pub fn clear(&mut self) {
        self.fx.clear();
        self.sides.clear();
        self.flotsam.clear();
        for debris in &mut self.debris {
            debris.clear();
        }
        self.rents.clear();
        self.splashes.clear();
        self.runnels_on = None;
    }

    /// A splash's seat is still drawn with its feet over the drawn sea.
    fn over_sea(&self, splash: &Played, then: &Seen, now: &Seen, alpha: f64) -> bool {
        let seat = splash.cue.seat() as usize;
        let (Some(was), Some(is)) = (then.seats.get(seat), now.seats.get(seat)) else {
            return false;
        };
        let feet = |seen: &Seen, piece: i32, feet: sim::Vec3| {
            piece_matrix(seen, seen, piece, 0.0).transform_point3(axes::point(feet))
        };
        let at = feet(then, was.piece, was.feet).lerp(feet(now, is.piece, is.feet), alpha as f32);
        at.y > (self.flotsam.swell()).height(glam::Vec2::new(at.x, at.z), self.sea_time)
    }

    /// The steps since the last played, drawn `alpha` of the way from `then` to `now`.
    pub fn show(&mut self, steps: &[Step], then: &Seen, now: &Seen, alpha: f64, eye: Eye) {
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces());
        let matrices: Vec<Mat4> = (0..count as i32)
            .map(|piece| piece_matrix(then, now, piece, alpha))
            .collect();
        let standing = standing(now);
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        let seconds = tick * Ticks::SECONDS_PER_TICK;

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
                if matches!(played.cue.what, What::Splash { seat, .. } if seat >= 0) {
                    self.splashes.push((played.clone(), step.tick));
                } else {
                    self.play(played, &step.collapsed, &matrices, &eye, &seen);
                }
            }
        }
        self.to(seconds + self.ran_on);
        self.water.ran_on = self.ran_on;
        for (played, told) in std::mem::take(&mut self.splashes) {
            if tick < f64::from(told + SPLASH_WAITS) && self.over_sea(&played, then, now, alpha) {
                self.splashes.push((played, told));
            } else {
                self.play(&played, &now.pose.collapsed, &matrices, &eye, &seen);
            }
        }
        self.flotsam.see_from(eye.at);
        self.flotsam.ride(self.sea_time);
        let hers: Vec<(&Bulk, Mat4)> = standing
            .iter()
            .filter_map(|&piece| {
                let bulk = self.bulks.get(piece as usize)?.as_ref()?;
                Some((bulk, matrices.get(piece as usize)?.inverse()))
            })
            .collect();
        self.flotsam.keep_out(|at, margin| {
            hers.iter().any(|(bulk, to_ship)| {
                let at = axes::to_sim(to_ship.transform_point3(at));
                bulk.holds(at, f64::from(margin))
            })
        });
        for entry in self.flotsam.take_entries() {
            self.fx.splash(entry.at, entry.strength, entry.size);
        }
        if let (true, Some(piece)) = (self.fx.streams(), self.runnels_on) {
            let to_world = matrices.get(piece as usize).copied().unwrap_or(matrices[0]);
            self.fx.hold_runnels(Affine3A::from_mat4(to_world));
        }
        self.strike_sides(&standing, matrices[0], tick, eye.at);

        self.draw(&standing, &matrices, tick, now, &seen);
        self.water
            .show(then, now, alpha, &standing, &matrices, eye.at);
    }

    /// What the sea throws off her, while she is whole.
    fn strike_sides(&mut self, standing: &[i32], ship: Mat4, tick: f64, eye: Vec3) {
        let step = self.at - std::mem::replace(&mut self.sprayed_at, self.at);
        if !(0.0..=1.0).contains(&step) {
            self.sides.clear();
            return;
        }
        let Some(plan) = self.plan.as_ref() else {
            return;
        };
        let whole = standing == [0] && !self.sides_dry;
        let line = plan.waterline.as_ref().filter(|_| whole);
        let berg = plan.iceberg.as_ref();
        let sea = Sea {
            swell: self.flotsam.swell(),
            time: self.sea_time,
            gone: berg.map_or(glam::Vec2::ZERO, |berg| berg.stream(tick).gone),
        };
        self.sides
            .step(line.map(|line| (line, ship)), &sea, eye, step as f32);
    }

    /// A ring held by the seat whose eyes these are goes with the eye; another's at it is not drawn.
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
        let borne_up = |seat: usize| Vec3::Y * self.borne.get(seat).copied().unwrap_or(0.0);
        let own = eye.seat.and_then(|seat| {
            let piece = matrix(now.seats.get(seat)?.piece).1;
            drawing::loose_view::Own::of(seat, piece, eye.at - borne_up(seat), eye.looking)
        });
        let rules = &config.rules;
        let in_the_eye = |seat: usize| {
            let (feet, _) = view::seat_between(then, now, seat, alpha);
            let piece = matrix(now.seats[seat].piece).1;
            drawing::eye::inside_body(
                eye.at,
                piece.transform_point3(feet.as_vec3()) + borne_up(seat),
                piece.transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
                rules.body_radius as f32,
                rules.body_height as f32,
            )
        };
        let standing = standing(now);
        let rings = drawing::loose_view::rings(
            &config.ship,
            &config.rules,
            &then.snapshot,
            &now.snapshot,
            alpha,
            own,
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
            let inside = self.inside(on, ring.middle);
            let at = Mat4::from_translation(ring.holder.map_or(Vec3::ZERO, borne_up))
                * ship
                * Mat4::from_rotation_translation(ring.turn(), drawing::axes::point(ring.middle));
            let prop = &config.ship.props[ring.prop];
            let tube = (prop.radius - prop.height) as f32;
            let others = ring.holder.filter(|_| eye.seat != ring.holder);
            if eye.seat.is_some()
                && others.is_some_and(|seat| {
                    in_the_eye(seat) || drawing::loose_view::fills_view(eye.at, at, tube)
                })
            {
                continue;
            }
            self.frame.rings.push((at, inside));
        }
    }

    /// Her tables, chairs and crates, as the match has them.
    pub fn place_props(&mut self, config: &MatchConfig, then: &Seen, now: &Seen, alpha: f64) {
        self.frame.props.clear();
        // Her plan says what is indoors: without it her saloons' tables would take the sun.
        if self.plan.is_none() {
            return;
        }
        let entries = |seen: &Seen| match seen.snapshot.get("props") {
            Some(SnapValue::Records(entries)) => Some(Arc::clone(entries)),
            _ => None,
        };
        let (Some(were), Some(are)) = (entries(then), entries(now)) else {
            return;
        };
        let layout = &config.ship;
        let time = drawing::loose_view::time_of(&then.snapshot, &now.snapshot, alpha);
        self.rested.resize_with(layout.props.len(), || None);
        if self.looks.len() != layout.props.len() {
            self.looks = drawing::loose_view::looks_of(layout);
        }
        let standing = standing(now);
        let count = self.plan.as_ref().map_or(1, |plan| plan.pieces()).max(1);
        let pieces: Vec<Mat4> = (0..count)
            .map(|piece| piece_matrix(then, now, piece as i32, alpha))
            .collect();
        for (index, prop) in layout.props.iter().enumerate() {
            let (Some(kind), Some(is)) = (self.looks[index], are.get(index)) else {
                continue;
            };
            let was = were.get(index).unwrap_or(is);
            let still = Arc::ptr_eq(was, is) && drawing::loose_view::settled(is, time);
            let along = |x: f64| {
                let on = (self.plan.as_ref()).map_or(0, |plan| plan.along(&standing, x));
                if (0..count as i32).contains(&on) {
                    on
                } else {
                    0
                }
            };
            if let Some(rested) = self.rested[index].as_ref().filter(|rested| {
                still && Arc::ptr_eq(&rested.entry, is) && standing.contains(&rested.on)
            }) {
                let at = pieces[rested.on as usize] * rested.at;
                self.frame.props.push((at, kind, rested.inside));
                continue;
            }
            self.rested[index] = None;
            let seats = struck_hand::seats(&then.snapshot);
            let else_hand = -struck_hand::by_index(index);
            let hand = (self.hands).of(index, prop.pos, (was, is), seats, else_hand);
            let stood = drawing::loose_view::prop_stood(prop, hand, was, is, alpha, time);
            let Some((pos, at)) = stood else {
                continue;
            };
            let on = along(pos.x);
            let middle = pos + sim::Vec3::new(0.0, prop.height * 0.5, 0.0);
            let inside = self.inside(on, middle);
            self.frame
                .props
                .push((pieces[on as usize] * at, kind, inside));
            if still {
                self.rested[index] = Some(Rested {
                    entry: Arc::clone(is),
                    on,
                    at,
                    inside,
                });
            }
        }
    }

    /// Unity's `LooseView.ShowBonuses`.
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
            // Loose or afloat, a bonus says its piece (ADR 0105); at a spot, the piece along it.
            let along = if bonus.piece >= 0 && standing.contains(&bonus.piece) {
                bonus.piece
            } else {
                self.plan
                    .as_ref()
                    .map_or(0, |plan| plan.along(&standing, bonus.middle.x))
            };
            let on = if along >= 0 && (along as usize) < count {
                along
            } else {
                0
            };
            let ship = piece_matrix(then, now, on, alpha);
            let inside = self.inside(on, bonus.middle);
            let at = ship * Mat4::from_translation(drawing::axes::point(bonus.foot));
            self.frame.bonuses.push((at, bonus.kind, inside));
        }
    }

    /// A leaf not shut at all, or burst, is not drawn.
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
            let inside = self.inside(on, middle);
            let at = ship
                * Mat4::from_scale_rotation_translation(
                    drawing::axes::point(leaf.size).abs(),
                    Quat::IDENTITY,
                    drawing::axes::point(middle),
                );
            self.frame.leaves.push((at, inside));
        }
    }

    /// Out on deck as Unity's `EyeOutOnDeck`: a seat's eyes, under no cover, over a deck.
    fn eye_on(&self, eye: &Eye, now: &Seen, standing: &[i32], matrices: &[Mat4]) -> Seen_ {
        // A replay's first frames can show her parted before her plan: an unplaced piece is 0.
        let placed = |piece: &i32| *piece >= 0 && (*piece as usize) < matrices.len();
        let piece = eye
            .seat
            .and_then(|seat| now.seats.get(seat))
            .map(|seat| seat.piece)
            .filter(placed)
            .or_else(|| standing.first().copied().filter(placed))
            .unwrap_or(0);
        let to_ship = matrices[piece as usize].inverse();
        let in_ship = to_ship.transform_point3(eye.at);
        let ahead = to_ship.transform_vector3(eye.looking);
        let looking = level_way(ahead).unwrap_or(sim::vec2::Vec2::new(1.0, 0.0));
        let point = axes::to_sim(in_ship);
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
            from: eye.at,
            in_ship: point,
            looking,
            out_on_deck,
        }
    }

    /// Unity's `SinkingFx.Step`'s loop.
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
            What::Rent { .. } => {
                let slot = self.rents.lay(cue);
                if !self.laid.contains(&slot) {
                    self.laid.push(slot);
                }
            }
            What::Flotsam { wreck, risen } => {
                // A piece from under the sea starts from the sea.
                let mut from = ship.transform_point3(axes::point(cue.position));
                from.y = from.y.max(0.0);
                let to = ship.transform_point3(axes::point(cue.end));
                let away = ship.transform_vector3(axes::point(cue.toward));
                let away = glam::Vec2::new(away.x, away.z);
                if risen {
                    self.flotsam.rise(wreck, to, away);
                } else {
                    self.flotsam.throw(wreck, from, to, away);
                }
            }
            What::Planks | What::Slide | What::Chunks => {
                self.on_decks(played, piece, ship, collapsed, eye, seen);
            }
            What::Rain => {
                // The sea is the world's y = 0: the spray thins as the eye stands higher over it.
                let strength = cue.strength as f32 * sinking_fx::rain_reach(eye.at.y);
                if seen.out_on_deck && strength > 0.0 {
                    self.fx.rain(eye.at, eye.looking, strength, RAIN_HOLD);
                }
            }
            _ => {
                self.fx.play(cue, &Affine3A::from_mat4(ship), Some(eye.at));
            }
        }
    }

    /// Unity's `SinkingFx.OnDecks`.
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
        let to_ship = ship.inverse();
        let eye_in = axes::to_sim(to_ship.transform_point3(eye.at));
        let ahead = to_ship.transform_vector3(eye.looking);
        let looking = level_way(ahead).unwrap_or(seen.looking);
        match cue.what {
            What::Planks => {
                let from = ship.transform_point3(axes::point(cue.position));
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

    /// Back by more than SEEK is a seek; back by less is held where it is.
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

    fn draw(&mut self, standing: &[i32], matrices: &[Mat4], tick: f64, now: &Seen, seen: &Seen_) {
        let frame = &mut self.frame;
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
            let placed = |scale: f32, turn: Quat, at: Vec3| {
                ship * Mat4::from_scale_rotation_translation(Vec3::splat(scale), turn, at)
            };
            let splinters = debris.pieces().into_iter();
            frame
                .splinters
                .extend(splinters.map(|drawn| placed(drawn.scale, drawn.turn, drawn.at)));
            if !self.throws_unseen {
                let chunks = debris.chunks().into_iter();
                frame
                    .chunks
                    .extend(chunks.map(|drawn| placed(drawn.scale, drawn.turn, drawn.at)));
            }
        }

        frame.flotsam.clear();
        let unseen = |state: flotsam::State| match state {
            flotsam::State::Idle => true,
            flotsam::State::Flying => self.throws_unseen,
            flotsam::State::Afloat => false,
        };
        for flot in self.flotsam.pieces() {
            if !unseen(flot.state) {
                frame.flotsam.push((
                    flot.piece,
                    Mat4::from_rotation_translation(flot.turn, flot.at),
                ));
            }
        }

        frame.rents.clear();
        frame.decks.clear();
        frame.funnels.clear();
        frame.fires.clear();
        frame.iceberg = None;
        if let Some(plan) = &self.plan {
            let ship_at = |x: f64| {
                let piece = plan.along(standing, x) as usize;
                matrices.get(piece).copied().unwrap_or(matrices[0])
            };
            let torn = self.rents.torn().iter().enumerate();
            let torn = torn.filter(|(_, rent)| rent.shown);
            frame
                .rents
                .extend(torn.map(|(slot, rent)| (slot, ship_at(rent.x))));
            let decks = plan.decks.iter().zip(&self.wrecks).enumerate();
            frame.decks.extend(decks.map(|(index, (deck, wreck))| {
                deck_shown(index, deck, wreck, ship_at(deck.middle), tick, now)
            }));
            let funnels = plan.funnels.iter().enumerate();
            frame.funnels.extend(funnels.map(|(index, funnel)| {
                let blocker = &plan.layouts[0].blockers[funnel.blocker];
                funnel_shown(index, funnel, ship_at(blocker.centre.x), tick, now)
            }));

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
                let ship = ship_at(fire.mouth.x);
                frame.fires.push(FireShown {
                    fire: index,
                    level,
                    mouth: ship.transform_point3(axes::point(fire.mouth)),
                    out: ship
                        .transform_vector3(axes::point(fire.out))
                        .normalize_or_zero(),
                    wash: ship.transform_point3(axes::point(furnace_fires::washes(fire))),
                    front: Some((ship * fire.front, fire.part)),
                });
            }

            if let Some(berg) = &plan.iceberg {
                let shown = berg.show(tick);
                let at = mat4_of(&shown.berg);
                frame.iceberg =
                    Some((at, shown.growlers.iter().map(|g| at * mat4_of(g)).collect()));
            }
        }

        frame.foam.clear();
        self.fx.foam(&mut frame.foam);
        let mut sprites = std::mem::take(&mut frame.sprites);
        sprites.clear();
        self.fx.sprites(&mut sprites);
        self.keep_sea_out(&mut sprites, standing, matrices);
        let line = self.plan.as_ref().and_then(|plan| plan.waterline.as_ref());
        let her = line.map(|line| (line, matrices[0]));
        self.sides.sprites(her, seen.from, &mut sprites);
        self.water.sprites(&mut sprites);
        self.frame.sprites = sprites;
    }

    /// The open sea's grains go through her decks and sides: those in her rooms are not drawn.
    fn keep_sea_out(&self, grains: &mut Vec<Sprite>, standing: &[i32], matrices: &[Mat4]) {
        let Some(plan) = &self.plan else {
            return;
        };
        let Some(indoors) = &plan.indoors else {
            return;
        };
        let placed = |&piece: &i32| {
            let cells = self.cells.get(piece as usize)?.as_ref()?;
            Some((piece, cells, matrices.get(piece as usize)?.inverse()))
        };
        let hers: Vec<(i32, &CellMap, Mat4)> = standing.iter().filter_map(placed).collect();
        grains.retain(|grain| {
            let of_the_sea = !grain.inside && grain.look.is_water();
            !of_the_sea
                || !hers.iter().any(|&(piece, cells, to_ship)| {
                    let at = axes::to_sim(to_ship.transform_point3(grain.at));
                    plan.along(standing, at.x) == piece && indoors.holds_grain(Some(cells), at)
                })
        });
    }
}

fn deck_shown(
    index: usize,
    deck: &DeckPlan,
    wreck: &DeckWreck,
    ship: Mat4,
    tick: f64,
    now: &Seen,
) -> DeckShown {
    let fallen = ((tick - deck.at as f64) * Ticks::SECONDS_PER_TICK / FALL_SECONDS).clamp(0.0, 1.0);
    let wrecked = deck_wreck::wrecked(&deck.platform, deck.floor, fallen);
    let apart = DeckWreck::apart(fallen) as f32;
    let shard = |rest| {
        let (_, turn, at) = mat4_of(rest).to_scale_rotation_translation();
        Mat4::from_rotation_translation(
            Quat::IDENTITY.slerp(turn, apart),
            Vec3::ZERO.lerp(at, apart),
        )
    };
    DeckShown {
        deck: index,
        node: ship * mat4_of(&wrecked),
        piece: ship,
        rim: !wreck.breaks || fallen <= 0.0,
        torn: wreck.breaks && fallen > 0.0,
        loose: wreck.breaks && fallen >= 1.0,
        shards: wreck.rests.iter().map(shard).collect(),
        lit: now.pose.collapsing.contains(&deck.platform.name) && (now.tick / BLINK_TICKS) % 2 == 0,
    }
}

/// Standing until the pose has its fall (warned), as Unity's did.
fn funnel_shown(
    index: usize,
    funnel: &FunnelPlan,
    ship: Mat4,
    tick: f64,
    now: &Seen,
) -> FunnelShown {
    let name = &funnel.fall.fitting.name;
    let mut falls = now.pose.falls.iter();
    let turned = match falls.any(|fall| fall.fitting.name == *name) {
        true => funnel_turned(&funnel.fall, tick, funnel.rest, funnel.foot),
        false => Mat4::IDENTITY,
    };
    FunnelShown {
        funnel: index,
        piece: ship,
        standing: ship * turned,
    }
}

/// The eye in the space of the piece it looks from.
struct Seen_ {
    #[expect(dead_code, reason = "read when debugging the eye")]
    piece: i32,
    from: Vec3,
    in_ship: sim::Vec3,
    looking: sim::vec2::Vec2,
    out_on_deck: bool,
}

/// Metres (Unity's `StructureView.LeafThickness`).
pub const LEAF_THICKNESS: f64 = 0.06;

/// Aft to fore; her whole ship while she is whole.
pub fn standing(seen: &Seen) -> Vec<i32> {
    if seen.pose.pieces.is_empty() || seen.pose.standing.is_empty() {
        vec![0]
    } else {
        seen.pose.standing.clone()
    }
}

/// Her whole ship's for a piece either tick lacks.
pub fn piece_matrix(then: &Seen, now: &Seen, piece: i32, alpha: f64) -> Mat4 {
    let has = |seen: &Seen| piece == 0 || (piece as usize) <= seen.pose.pieces.len();
    let piece = if has(then) && has(now) { piece } else { 0 };
    let (at, turn) = view::place(then, now, piece, alpha);
    view::matrix(at, turn)
}

/// Over one of its decks within a body's headroom (Unity's `MatchView.OnDeck`).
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

/// Leaning and shuddering, then over, faster as it goes, to `rest` degrees about its rim.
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

fn mat4_of(t: &Transform3D) -> Mat4 {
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

/// For a rigid matrix only.
pub fn transform_of(m: Mat4) -> Transform3D {
    let (_, turn, at) = m.to_scale_rotation_translation();
    let turn = DMat3::from_quat(turn.as_dquat().normalize());
    let row = |i: usize| {
        let r = turn.row(i);
        sim::Vec3::new(r.x, r.y, r.z)
    };
    Transform3D::new(
        Basis::new(row(0), row(1), row(2)),
        drawing::axes::to_sim(at),
    )
}
