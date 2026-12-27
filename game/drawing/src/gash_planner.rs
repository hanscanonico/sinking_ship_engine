//! The iceberg's strike as cues: white water outside, the sea jetting in (`breach`), the rents.

use crate::fx_cue::{FxCue, What};
use crate::fx_pieces;
use crate::maths::clamp01;
use crate::sinking_fx::whole;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::hit_damage::HitDamage;
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Burst every GASH_TICKS for GASH_SECONDS after the strike.
pub const GASH_SECONDS: f64 = 7.0;
pub const GASH_TICKS: i32 = 15;
/// m², on a log scale (`size`).
pub const LEAST_AREA: f64 = 0.005;
pub const MOST_AREA: f64 = 3.0;
/// From the least gash to the most; thrown up `GASH_OFF` outboard of her shell.
pub(crate) const LEAST_STRENGTH: f64 = 0.45;
pub(crate) const MOST_STRENGTH: f64 = 1.0;
pub const LEAST_RISE: f64 = 2.4;
pub const MOST_RISE: f64 = 6.0;
pub(crate) const LEAST_SHEET: f64 = 4.0;
pub(crate) const MOST_SHEET: f64 = 1.4;
pub(crate) const GASH_OFF: f64 = 0.25;
/// A stretch this deep under the sea throws `DEEP_SHARE` as hard and high as one at the sea.
pub(crate) const GASH_DEEP: f64 = 1.2;
pub const DEEP_SHARE: f64 = 0.75;
/// MIST_LEAN: metres out from her per metre climbed.
pub(crate) const LEAST_MIST: f64 = 6.0;
pub(crate) const MOST_MIST: f64 = 7.5;
pub(crate) const MIST_LEAN: f64 = 0.55;
pub(crate) const FROTH_STRETCH: f64 = 4.0;
pub(crate) const LEAST_FROTH: f64 = 0.6;
pub(crate) const MOST_FROTH: f64 = 1.0;
/// FOLLOW_UP: a burst's share of the strike's height; deeper than GASH_DEEP the boil spits.
pub(crate) const FOLLOW_UP: f64 = 0.6;
pub(crate) const LEAST_SPIT: f64 = 0.5;
pub(crate) const MOST_SPIT: f64 = 1.4;
pub(crate) const GASH_BOILS: f64 = 0.3;
pub(crate) const BOILS_ALONG: i32 = 3;
/// The sea jets in while its head stays over `JET_SHARE` of its first, and then boils up.
pub const BREACH_TICKS: i32 = 6;
pub(crate) const LEAST_HEAD: f64 = 0.05;
pub(crate) const JET_SHARE: f64 = 0.5;
/// A jet is as hard as the root of its head over this.
pub(crate) const FULL_HEAD: f64 = 1.5;
pub const LEAST_JET: f64 = 0.06;
pub const MOST_JET: f64 = 0.7;
pub const JET_LEAST: f64 = 1.5;
pub(crate) const BOIL_IN: f64 = 0.3;
pub const OFF_SHELL: f64 = 0.4;
/// RENT_IN from her shell where no lining wall (no thicker than WALL_MOST) stands.
pub(crate) const RENT_IN: f64 = 0.3;
pub(crate) const RENT_PROUD: f64 = 0.02;
pub(crate) const RENT_OUT: f64 = 0.03;
pub const RENT_LEAST: f64 = 0.4;
pub(crate) const WALL_MOST: f64 = 0.3;

/// Unity's `GashFx.Strikes`, `Mists`, `Froths`: its particle systems.
pub const STRIKES: i32 = 8;
pub const MISTS: i32 = 6;
pub const FROTHS: i32 = 3;

pub struct GashPlanner {
    schedule: Arc<SinkSchedule>,
    structure: Option<Arc<ShipStructure>>,
    /// Per stretch: across her to the room's lining before it, NaN for none.
    linings: Vec<f64>,
    torn: bool,
    /// Per stretch: the heights it opens a place people can be over; x >= y for none.
    places: Vec<Vec2>,
    /// Per stretch: the sea's head through it as she was struck.
    started: Vec<f64>,
    /// Metres of sea: what a pocket's air squeezes past.
    atmosphere: f64,
    size: f64,
    /// -1 before the Holed event.
    struck: i32,
}

impl GashPlanner {
    pub fn new(
        schedule: Arc<SinkSchedule>,
        structure: Option<Arc<ShipStructure>>,
        layout: Option<&ShipLayout>,
        atmosphere: f64,
    ) -> GashPlanner {
        let mut planner = GashPlanner {
            schedule,
            structure,
            linings: Vec::new(),
            torn: false,
            places: Vec::new(),
            started: Vec::new(),
            atmosphere,
            size: 0.0,
            struck: -1,
        };
        let damage = planner.schedule.damage();
        if let (Some(damage), Some(_)) = (damage, planner.structure.as_ref()) {
            planner.size = size(damage.area());
            let walls = layout.map(thin_walls).unwrap_or_default();
            for opening in &damage.openings {
                planner.places.push(match layout {
                    Some(layout) => layout.opened_place(opening),
                    None => Vec2::new(f64::INFINITY, f64::NEG_INFINITY),
                });
                let lining = planner.lining(opening, &walls);
                planner.linings.push(lining);
            }
        }

        planner
    }

    /// Posed at the step's second tick; once she has parted, on the piece the stretch lies along.
    pub fn breach(
        &mut self,
        from_tick: i32,
        tick: i32,
        pose: &Arc<ShipPose>,
        cues: &mut Vec<FxCue>,
    ) {
        let Some(damage) = self.schedule.damage() else {
            return;
        };
        let struck = self.schedule.hit_tick();
        let Some(structure) = self.structure.clone() else {
            return;
        };
        if struck < 0 || tick <= struck {
            return;
        }

        if self.started.len() != damage.openings.len() {
            let at = self.schedule.pose_at(struck);
            self.heads_at(&at, &damage);
        }

        if !self.torn {
            self.torn = true;
            self.rents(&damage, struck, cues);
        }

        let beat = struck + (tick - 1 - struck) / BREACH_TICKS * BREACH_TICKS;
        let gone = self.schedule.gone_tick();
        if beat < from_tick || (gone >= 0 && tick >= gone) {
            return;
        }

        let is_whole = whole(pose);
        for (index, opening) in damage.openings.iter().enumerate() {
            let piece = if is_whole {
                -1
            } else {
                fx_pieces::along(&pose.standing, &self.schedule, opening.centre.x)
            };
            let view = if is_whole {
                Arc::clone(pose)
            } else {
                pose.of_piece(piece)
            };
            let cells = if is_whole || piece == 0 {
                Arc::clone(&structure)
            } else {
                self.schedule.structure_of(piece)
            };
            if view.levels.len() == cells.cells.len() {
                // Its room as that piece has it: the piece's own cells, by name.
                let before = cues.len();
                self.inrush(index, opening, &view, &cells, tick, cues);
                for cue in &mut cues[before..] {
                    cue.on = piece;
                }
            }
        }
    }

    fn inrush(
        &self,
        index: usize,
        opening: &ShipOpening,
        pose: &ShipPose,
        structure: &ShipStructure,
        tick: i32,
        cues: &mut Vec<FxCue>,
    ) {
        let place = self.places[index];
        let cell = opening
            .joins
            .first()
            .map_or(-1, |join| structure.cell_named(join));
        if place.x >= place.y || cell < 0 {
            return;
        }

        let cell = cell as usize;
        let Some(hit) = self.schedule.hit() else {
            return;
        };
        let side = hit.side as f64;
        let room = &structure.cells[cell];
        let inner = if side > 0.0 { room.low.z } else { room.high.z };
        let through = Inrush {
            opening,
            place,
            side,
            z: opening.centre.z - side * OFF_SHELL.min((opening.centre.z - inner).abs() * 0.5),
            outer: 0.0,
            started: self.started[index],
            atmosphere: self.atmosphere,
            source: index as i32,
        };
        cues.extend(through.cue(pose, room, cell, tick));
    }

    /// The sea over the foot of each stretch's open part.
    fn heads_at(&mut self, pose: &ShipPose, damage: &HitDamage) {
        self.started = damage
            .openings
            .iter()
            .enumerate()
            .map(|(index, opening)| {
                let foot = Vec3::new(opening.centre.x, self.places[index].x, opening.centre.z);
                if self.places[index].x < f64::INFINITY {
                    -pose.world_height(foot)
                } else {
                    0.0
                }
            })
            .collect();
    }

    pub fn strike(&mut self, tick: i32, cues: &mut Vec<FxCue>) {
        let Some(damage) = self.schedule.damage() else {
            return;
        };
        if damage.trace.len() < 2 || self.structure.is_none() {
            return;
        }

        self.struck = tick;
        let trace = &damage.trace;
        let length = length(trace);
        let sheet_length = SimMath::lerp(LEAST_SHEET, MOST_SHEET, self.size);
        let sheets = 1.max(((length / sheet_length).ceil() as i32).min(STRIKES));
        for index in 0..sheets {
            let a = along(trace, index as f64 / sheets as f64);
            let b = along(trace, (index + 1) as f64 / sheets as f64);
            let middle = (a + b) * 0.5;

            // Uneven, as the gash is: no two sheets alike.
            let wobble = 0.85 + 0.15 * ((index as f64 + a.x) * 2.3).sin();
            let strike = What::Strike {
                rise: self.rise(middle) * wobble,
            };
            let mut sheet = self.spray(strike, middle, self.hardness(middle) * wobble, tick);
            sheet.position = self.out(a, sheet.on_sea);
            sheet.end = self.out(b, sheet.on_sea);
            cues.push(sheet);
        }

        self.mist(trace, sheets.min(MISTS), tick, cues);
        let froths = 1.max(((length / FROTH_STRETCH).ceil() as i32).min(FROTHS));
        self.froth(trace, froths, tick, cues);
        self.boils(trace, length, tick, cues);
    }

    /// White water where the gash runs shallow, the boil spitting where it runs deep.
    pub fn bursts(&mut self, tick: i32, cues: &mut Vec<FxCue>) {
        let since = tick - self.struck;
        let Some(damage) = self.schedule.damage() else {
            return;
        };
        if self.struck < 0 || since <= 0 {
            return;
        }

        let span = Ticks::from_seconds(GASH_SECONDS);
        if since > span {
            self.struck = -1;
            return;
        }

        if since % GASH_TICKS != 0 {
            return;
        }

        let fading = 1.0 - since as f64 / span as f64;
        let turn = since / GASH_TICKS;
        let at = along(&damage.trace, pos_mod(turn as f64 * 0.618034 + 0.15, 1.0));
        let spits = self.shallow(at) <= 0.0;
        let rise = if spits {
            SimMath::lerp(LEAST_SPIT, MOST_SPIT, pos_mod(turn as f64 * 0.382, 1.0)) * fading
        } else {
            self.rise(at) * FOLLOW_UP * fading
        };
        let mut burst = self.spray(What::Spurt { rise }, at, self.hardness(at) * fading, tick);
        if spits {
            // Air bursting up through the boil: spits on the sea.
            burst.toward = Vec3::UP;
        }

        cues.push(burst);
    }

    /// For a replay sought back past the strike.
    pub fn reset(&mut self) {
        self.struck = -1;
        self.torn = false;
    }

    /// On a walked room's lining (over its floor, never under) and on her hull over the sea.
    fn rents(&self, damage: &HitDamage, struck: i32, cues: &mut Vec<FxCue>) {
        let Some(hit) = self.schedule.hit() else {
            return;
        };
        let pose = self.schedule.pose_at(struck);
        let side = hit.side as f64;
        for (index, opening) in damage.openings.iter().enumerate() {
            let half = opening.size * 0.5;
            let mut a = opening.centre - Vec3::new(half.x, 0.0, 0.0);
            let mut b = opening.centre + Vec3::new(half.x, 0.0, 0.0);
            let place = self.places[index];
            if place.x < place.y {
                let lining = self.linings[index];
                let inboard = if lining.is_nan() {
                    RENT_IN
                } else {
                    side * (opening.centre.z - lining) + RENT_PROUD
                };
                let tall = ((place.y - place.x) * 0.5).max(RENT_LEAST * 0.5);
                let mut middle = (place.x + place.y) * 0.5;
                if place.x > opening.centre.y - half.y + 0.001 {
                    middle = middle.max(place.x + tall);
                }

                let over = Vec3::new(0.0, middle - opening.centre.y, 0.0);
                let mut on_lining = rent(a + over, b + over, tall, -side * inboard, struck);
                on_lining.inside = true;
                cues.push(on_lining);
            }

            if opening.joins.len() < 2 || opening.joins[1] != ShipOpening::SEA {
                continue;
            }

            let top = opening.centre.y + half.y;
            let sea = pose.height_of(0.0, opening.centre);
            if sea >= top {
                continue;
            }

            let bottom = (opening.centre.y - half.y).max(sea);
            a = a.with_y((top + bottom) * 0.5);
            b = b.with_y(a.y);
            cues.push(rent(a, b, (top - bottom) * 0.5, side * RENT_OUT, struck));
        }
    }

    fn lining(&self, opening: &ShipOpening, walls: &[&ShipBlocker]) -> f64 {
        let structure = self.structure.as_ref().expect("a structure");
        let hit = self.schedule.hit();
        hit.map_or(f64::NAN, |hit| {
            lining(structure, opening, walls, hit.side as f64)
        })
    }
    fn mist(&self, trace: &[Vec3], stretches: i32, tick: i32, cues: &mut Vec<FxCue>) {
        for index in 0..stretches {
            let a = along(trace, index as f64 / stretches as f64);
            let b = along(trace, (index + 1) as f64 / stretches as f64);
            let rise = SimMath::lerp(LEAST_MIST, MOST_MIST, self.size);
            let mut mist = FxCue::new(What::Mist { rise }, tick, self.at_waterline(a, GASH_OFF));
            mist.end = self.at_waterline(b, GASH_OFF);
            mist.on_sea = true;
            mist.strength = SimMath::lerp(LEAST_STRENGTH, MOST_STRENGTH, self.size);
            mist.toward = Vec3::new(0.0, 1.0, SimMath::sign(a.z) * MIST_LEAN).normalized();
            cues.push(mist);
        }
    }

    fn froth(&self, trace: &[Vec3], stretches: i32, tick: i32, cues: &mut Vec<FxCue>) {
        for index in 0..stretches {
            let a = along(trace, index as f64 / stretches as f64);
            let b = along(trace, (index + 1) as f64 / stretches as f64);
            let seconds = GASH_SECONDS;
            let mut froth = FxCue::new(
                What::Froth { seconds },
                tick,
                self.at_waterline(a, GASH_OFF),
            );
            froth.end = self.at_waterline(b, GASH_OFF);
            froth.on_sea = true;
            froth.strength = SimMath::lerp(LEAST_FROTH, MOST_FROTH, self.size);
            froth.toward = Vec3::new(0.0, 0.0, SimMath::sign(a.z));
            cues.push(froth);
        }
    }

    fn boils(&self, trace: &[Vec3], length: f64, tick: i32, cues: &mut Vec<FxCue>) {
        let waterline = self.structure.as_ref().unwrap().waterline_y;
        for place in 0..BOILS_ALONG {
            let at = along(trace, (place as f64 + 0.5) / BOILS_ALONG as f64);
            let depth = waterline - at.y;
            if depth < GASH_BOILS || (length < LEAST_SHEET && place != BOILS_ALONG / 2) {
                continue;
            }

            let seconds = GASH_SECONDS * 0.5f64.max((depth / GASH_DEEP).min(1.0));
            let mut boil = FxCue::new(What::Bubbles { seconds }, tick, self.at_waterline(at, 0.6));
            boil.on_sea = true;
            boil.radius = 0.8f64.max((length / BOILS_ALONG as f64 * 0.5).min(2.5));
            boil.strength = 1.0;
            cues.push(boil);
        }
    }

    fn waterline(&self) -> f64 {
        self.structure.as_ref().unwrap().waterline_y
    }

    /// 1 at the sea or over it, 0 at `GASH_DEEP` under.
    fn shallow(&self, point: Vec3) -> f64 {
        clamp01(1.0 - (self.waterline() - point.y) / GASH_DEEP)
    }

    fn hardness(&self, point: Vec3) -> f64 {
        SimMath::lerp(LEAST_STRENGTH, MOST_STRENGTH, self.size)
            * SimMath::lerp(DEEP_SHARE, 1.0, self.shallow(point))
    }

    fn rise(&self, point: Vec3) -> f64 {
        SimMath::lerp(LEAST_RISE, MOST_RISE, self.size)
            * SimMath::lerp(DEEP_SHARE, 1.0, self.shallow(point))
    }

    /// From her shell over the sea; from the sea outboard of her where the gash runs under.
    fn spray(&self, what: What, point: Vec3, strength: f64, tick: i32) -> FxCue {
        let under = point.y < self.waterline();
        let mut cue = FxCue::new(what, tick, self.out(point, under));
        cue.on_sea = under;
        cue.strength = clamp01(strength);
        cue.toward = Vec3::new(0.0, 2.0, SimMath::sign(point.z)).normalized();
        cue
    }

    fn out(&self, point: Vec3, under: bool) -> Vec3 {
        if under || point.y < self.waterline() {
            return self.at_waterline(point, GASH_OFF);
        }

        point + Vec3::new(0.0, 0.0, SimMath::sign(point.z) * GASH_OFF)
    }

    fn at_waterline(&self, point: Vec3, off: f64) -> Vec3 {
        let side = SimMath::sign(point.z);
        let structure = self.structure.as_ref().unwrap();
        let waterline = structure.waterline_y;
        let shell = structure
            .section_at(point.x)
            .map_or(f64::NAN, |section| section.shell_at(waterline, side as i32));
        let z = if shell.is_nan() { point.z } else { shell };
        Vec3::new(point.x, waterline, z + side * off)
    }
}

/// The sea, or a flooded space, coming through what an opening opens of a room.
pub(crate) struct Inrush<'a> {
    pub opening: &'a ShipOpening,
    /// The heights it opens of the room.
    pub place: Vec2,
    /// The side of her it lies on, 1 starboard.
    pub side: f64,
    /// Where it comes out, across her.
    pub z: f64,
    /// World height of the water behind it.
    pub outer: f64,
    pub started: f64,
    pub atmosphere: f64,
    pub source: i32,
}

impl Inrush<'_> {
    pub fn cue(&self, pose: &ShipPose, room: &FloodCell, cell: usize, tick: i32) -> Option<FxCue> {
        let (opening, place, side) = (self.opening, self.place, self.side);
        let low = pose.world_height(Vec3::new(opening.centre.x, place.x, opening.centre.z));
        let high = pose.world_height(Vec3::new(opening.centre.x, place.y, opening.centre.z));
        let inside = pose.levels[cell];
        let head = self.outer - pushing(pose, cell, self.atmosphere).max(low);
        if head < LEAST_HEAD {
            return None;
        }

        let mut a = Vec3::new(opening.centre.x - opening.size.x * 0.5, 0.0, self.z);
        let mut b = a + Vec3::new(opening.size.x, 0.0, 0.0);
        let strength = clamp01((head / FULL_HEAD).sqrt());
        let started = if self.started >= LEAST_HEAD {
            self.started
        } else {
            self.outer - low
        };
        let mut cue;
        if head > JET_SHARE * started {
            // Out of the part of it over the room's water, or off that water once it tops it.
            let from = if inside < high {
                (inside.max(low) + self.outer.min(high)) * 0.5
            } else {
                inside
            };
            // Within what the stretch opens of the room, however she lies.
            a = a.with_y(place.x.max(place.y.min(pose.height_of(from, a))));
            b = b.with_y(place.x.max(place.y.min(pose.height_of(from, b))));
            let middle = (a + b) * 0.5;
            let floor_at = pose.world_height(Vec3::new(middle.x, place.x, middle.z));
            let fall = (from - inside.max(floor_at)).max(0.0);
            let across = room.high.z - room.low.z - OFF_SHELL;
            let reach = 2.0 * (head * fall.max(0.05)).sqrt();
            let rise = JET_LEAST.max(reach.min(across.max(JET_LEAST)));
            let what = What::Jet {
                rise,
                drop: fall,
                source: self.source,
            };
            cue = FxCue::new(what, tick, a);
            cue.toward = Vec3::new(0.0, 0.0, -side);
            cue.radius = SimMath::lerp(LEAST_JET, MOST_JET, size(opening.area));
        } else {
            a = Vec3::new(
                a.x,
                place.x.max(place.y.min(pose.height_of(inside, a))),
                a.z - side * BOIL_IN,
            );
            b = Vec3::new(
                b.x,
                place.x.max(place.y.min(pose.height_of(inside, b))),
                a.z,
            );
            cue = FxCue::new(
                What::Boil {
                    source: self.source,
                },
                tick,
                a,
            );
        }

        cue.end = b;
        cue.inside = true;
        cue.strength = strength;
        Some(cue)
    }
}

/// World height: the cell's water level plus the squeeze of air trapped over it.
pub(crate) fn pushing(pose: &ShipPose, cell: usize, atmosphere: f64) -> f64 {
    let mut level = pose.levels[cell];
    if cell < pose.pockets.len() && pose.pockets[cell] > 0.0 {
        level += (pose.pockets[cell] - atmosphere).max(0.0);
    }

    level
}

pub(crate) fn thin_walls(layout: &ShipLayout) -> Vec<&ShipBlocker> {
    let thin = |b: &&ShipBlocker| {
        b.shape == BlockerShape::Box && b.area.size.x.min(b.area.size.y) <= WALL_MOST
    };
    layout.blockers.iter().filter(thin).collect()
}

/// The outermost wall between its cell's middle and her shell, inboard face; NaN for none.
pub(crate) fn lining(
    structure: &ShipStructure,
    opening: &ShipOpening,
    walls: &[&ShipBlocker],
    side: f64,
) -> f64 {
    let cell = opening
        .joins
        .first()
        .map_or(-1, |join| structure.cell_named(join));
    if cell < 0 {
        return f64::NAN;
    }

    let flood = &structure.cells[cell as usize];
    let middle = (flood.low.z + flood.high.z) * 0.5;
    let mut found = f64::NAN;
    for wall in walls {
        let area = wall.area;
        if wall.bottom > opening.centre.y || wall.top < opening.centre.y {
            continue;
        }

        if opening.centre.x < area.position.x || opening.centre.x > area.end().x {
            continue;
        }

        let inner = if side > 0.0 {
            area.position.y
        } else {
            area.end().y
        };
        let between = side * (inner - middle) > 0.0 && side * (inner - opening.centre.z) <= 0.0;
        if between && (found.is_nan() || side * inner > side * found) {
            found = inner;
        }
    }

    found
}

/// Where a side opening `toward` (±1 across her) comes out: its lining, else inside her shell.
pub(crate) fn face(
    structure: &ShipStructure,
    opening: &ShipOpening,
    walls: &[&ShipBlocker],
    toward: f64,
) -> f64 {
    let lining = lining(structure, opening, walls, -toward);
    if lining.is_nan() {
        opening.centre.z + toward * RENT_IN
    } else {
        lining
    }
}

/// 0…1 by m² let in, on a log scale from `LEAST_AREA` to `MOST_AREA`.
pub fn size(area: f64) -> f64 {
    if area <= LEAST_AREA {
        return 0.0;
    }

    clamp01((area / LEAST_AREA).ln() / (MOST_AREA / LEAST_AREA).ln())
}

/// `off` across her: in onto a room's lining, or out onto her hull, facing that way.
pub(crate) fn rent(a: Vec3, b: Vec3, half: f64, off: f64, tick: i32) -> FxCue {
    let across = Vec3::new(0.0, 0.0, off);
    let mut cue = FxCue::new(What::Rent { blown: false }, tick, a + across);
    cue.end = b + across;
    cue.radius = half.max(RENT_LEAST * 0.5);
    cue.toward = Vec3::new(0.0, 0.0, SimMath::sign(off));
    cue
}

pub fn length(points: &[Vec3]) -> f64 {
    points
        .windows(2)
        .map(|pair| pair[0].distance_to(pair[1]))
        .sum()
}

pub fn along(points: &[Vec3], share: f64) -> Vec3 {
    let mut left = length(points) * share;
    for index in 0..points.len() - 1 {
        let step = points[index].distance_to(points[index + 1]);
        if left <= step && step > 0.0 {
            return points[index].lerp(points[index + 1], left / step);
        }

        left -= step;
    }

    points[points.len() - 1]
}

fn pos_mod(value: f64, modulus: f64) -> f64 {
    let kept = value % modulus;
    if kept < 0.0 {
        kept + modulus
    } else {
        kept
    }
}
