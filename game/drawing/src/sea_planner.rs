//! The sea's cues round her as she sinks; once she parts, per piece (`fx_pieces`).

use crate::cover::covered;
use crate::fx_cue::{FxCue, Piece, What};
use crate::fx_pieces::{self, whole};
use crate::ship_drawing::LIFEBUOY;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// The sea climbing a deck this fast, in m/s, throws its whitest water.
pub(crate) const RUSH_SPEED: f64 = 0.2;
pub const WASH_LEAST: f64 = 0.3;
/// Bursts a second where a waterline meets a deck's edge, at full.
pub(crate) const SPRAY_RATE: f64 = 2.5;
/// Metres over the sea, by strength.
pub(crate) const LEAST_SPRAY_RISE: f64 = 0.6;
pub(crate) const MOST_SPRAY_RISE: f64 = 1.6;
pub const LEAST_SPLASH_RISE: f64 = 0.5;
pub const MOST_SPLASH_RISE: f64 = 1.2;
/// m/s of fall that splashes hardest.
pub(crate) const SPLASH_FALL: f64 = 6.0;
pub const SPLASH_LEAST: f64 = 0.35;
pub(crate) const BUBBLES_SECONDS: f64 = 5.0;
/// In the plunge the sea breaks over her sides within `SWALLOW` of a deck's edge.
pub(crate) const PLUNGE_BOOST: f64 = 1.6;
pub(crate) const SWALLOW: f64 = 0.8;
pub(crate) const SWALLOW_TICKS: i32 = 24;
pub(crate) const PLUNGE_RISE: f64 = 4.5;
pub(crate) const PLUNGE_LEAN: f64 = 0.3;
pub(crate) const LURCH_RISE: f64 = 2.4;
pub(crate) const LURCH_SPACING: f64 = 6.0;
pub(crate) const SHEET_CLEAR: f64 = 0.3;
/// Metres along her between the places a sheet's stretch is measured at.
const SHEET_STEP: f64 = 1.0;
/// Metres under the sea and over it: a sheet stands outside all of her between them.
const NEAR_SEA: Vec2 = Vec2::new(-SWALLOW, 1.5);
/// Air blown out of her boils up off her stern all through the plunge.
pub(crate) const ASTERN_TICKS: i32 = 50;
pub(crate) const CLEAR_ASTERN: f64 = 3.0;
pub(crate) const ASTERN: f64 = 14.0;
pub(crate) const QUARTER: f64 = 4.0;
pub(crate) const ASTERN_SPREAD: f64 = 10.0;
pub(crate) const ASTERN_BOIL: f64 = 2.0;
pub(crate) const ASTERN_SECONDS: f64 = 3.0;
pub(crate) const BOIL_SECONDS: f64 = 14.0;
pub(crate) const OVERBOARD: f64 = 1.2;
pub const RAIN_GATHER: f64 = 8.0;
/// In ticks of stagger, as a landing that hard costs.
pub(crate) const LANDING_SPLINTERS: f64 = 20.0;
pub const WRECKAGE: i32 = 6;
/// Not thrown: it stands till the water takes it.
pub(crate) const FURNITURE: [&str; 2] = ["dining_table", "dining_chair"];
/// Metres every corner must stand off the sea for a deck to be passed over.
pub(crate) const CLEAR_OF_SEA: f64 = 0.01;
/// Metres of water on a floor that leave a landing no dust to raise.
const DUSTY_UNDER: f64 = 0.02;

pub(crate) fn tick_of(snapshot: &Snapshot) -> i32 {
    sim::snapshot_field::field(snapshot, "tick").as_i32()
}

pub use sim::snapshot_field::records;

pub struct SeaPlanner {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    cells: Option<CellMap>,
    /// Per platform: its middle in none of her cells.
    open: Vec<bool>,
    /// Per piece, platform and waterline end: how near its next burst of spray is, 0..1.
    spray: Vec<f64>,
    hull: Rect2,
    centre: Vec3,
}

impl SeaPlanner {
    pub fn new(layout: Arc<ShipLayout>, schedule: Arc<SinkSchedule>) -> SeaPlanner {
        let cells = layout
            .structure
            .as_ref()
            .map(|s| CellMap::new(Arc::clone(s)));
        let platforms = layout.platforms.len();
        let mut hull = layout
            .platforms
            .first()
            .map(|p| p.area)
            .unwrap_or(Rect2::from_xywh(0.0, 0.0, 0.0, 0.0));
        for platform in &layout.platforms {
            hull = hull.merge(platform.area);
        }

        let centre = hull.get_center();
        let mut planner = SeaPlanner {
            spray: vec![0.0; schedule.piece_count().max(1) as usize * platforms * 2],
            layout,
            schedule,
            cells,
            open: Vec::new(),
            hull,
            centre: Vec3::new(centre.x, 0.0, centre.y),
        };
        planner.open = planner
            .layout
            .platforms
            .iter()
            .map(|platform| {
                let middle = platform.area.get_center();
                planner.outdoors(Vec3::new(middle.x, platform.height + 0.5, middle.y))
            })
            .collect();
        planner
    }

    pub fn outdoors(&self, point: Vec3) -> bool {
        !covered(self.cells.as_ref(), point)
    }

    pub fn plan(
        &mut self,
        previous: &Snapshot,
        current: &Snapshot,
        events: &[SimEvent],
        cues: &mut Vec<FxCue>,
    ) {
        let tick = tick_of(current);
        for told in events {
            if told.kind == EventKind::EnteredWater || told.kind == EventKind::KnockedBackIn {
                splash(told, previous, current, cues);
            }
        }

        let then = self.schedule.pose_at(tick_of(previous));
        let now = self.schedule.pose_at(tick);
        let plunged = self.schedule.plunge_tick();
        let plunging = plunged >= 0 && plunged <= tick;
        for told in events {
            if told.kind == EventKind::ShipLurched {
                self.lurch(&now, told.heel_deg, told.tick, cues);
            } else if matches!(told.kind, EventKind::Landed | EventKind::Slammed) && told.seat >= 0
            {
                let seats = records(current, "seats");
                if (told.seat as usize) < seats.len() {
                    let seat = &seats[told.seat as usize];
                    let at = sim::snapshot_field::field(seat, "pos").as_vec3();
                    let piece = sim::snapshot_field::field(seat, "piece").as_i32();
                    if now.of_piece(piece).water_height(at) > at.y + DUSTY_UNDER {
                        continue;
                    }
                    let mut cue = FxCue::new(What::Dust { seat: told.seat }, told.tick, at);
                    cue.strength = told.stagger_ticks as f64;
                    cue.inside = !self.outdoors(at + Vec3::new(0.0, 0.5, 0.0));
                    cues.push(cue);
                }
            } else if told.kind == EventKind::RailingBroke
                && told.railing >= 0
                && (told.railing as usize) < self.layout.railings.len()
            {
                let middle = self.layout.railing_middle(told.railing, 0.5);
                let mut splinters = FxCue::new(What::Splinters, told.tick, middle);
                splinters.strength = LANDING_SPLINTERS;
                cues.push(splinters);
                // From a gallery in her nothing falls overboard.
                if !self.outdoors(middle) {
                    continue;
                }
                let span = &self.layout.railings[told.railing as usize];
                let outward =
                    edge_outward(self.layout.platforms[span.platform as usize].area, middle);
                let along = Vec3::new(span.to.x - span.from.x, 0.0, span.to.y - span.from.y) * 0.25;
                self.throw(Piece::Plank, middle - along, outward, told.tick, cues);
                self.throw(Piece::Plank, middle + along, outward, told.tick, cues);
            } else if told.kind == EventKind::PropLost
                && told.prop >= 0
                && (told.prop as usize) < self.layout.props.len()
                && !FURNITURE.contains(&self.layout.props[told.prop as usize].kind.as_str())
            {
                let props = records(current, "props");
                let Some(entry) = props.get(told.prop as usize) else {
                    continue;
                };
                let crate_at = sim::snapshot_field::field(entry, "pos").as_vec3();
                let piece = if self.layout.props[told.prop as usize].kind == LIFEBUOY {
                    Piece::Lifebelt
                } else {
                    Piece::Crate
                };
                let side = self.side_of(crate_at);
                self.throw(piece, crate_at, side, told.tick, cues);
            }
        }

        self.floods(&then, &now, tick, cues);
        self.waterlines(&then, &now, tick, plunging, cues);
        if plunging {
            self.swallowing(&now, tick, cues);
            self.gone(&then, &now, tick, cues);
            if !self.sunk(&now) {
                let since = (tick - plunged) as f64 / Ticks::RATE as f64;
                let mut rain = FxCue::new(What::Rain, tick, Vec3::ZERO);
                rain.strength = 0.25f64.max((since / RAIN_GATHER).min(1.0));
                cues.push(rain);
            }

            if (tick - plunged) % ASTERN_TICKS == 0 {
                self.astern_boils((tick - plunged) / ASTERN_TICKS, tick, cues);
            }
        }
    }

    /// A sheet's middle and length, each of those along her.
    fn stretches(&self) -> impl Iterator<Item = (f64, f64)> {
        let sheets = self.sheets();
        let length = self.hull.size.x / sheets as f64;
        let aft = self.hull.position.x;
        (0..sheets).map(move |index| (aft + length * (index as f64 + 0.5), length))
    }

    fn lurch(&self, pose: &Arc<ShipPose>, heel_deg: f64, tick: i32, cues: &mut Vec<FxCue>) {
        let side = ShipPose::low_side(heel_deg).y;
        if side == 0.0 {
            return;
        }

        for (x, length) in self.stretches() {
            cues.extend(self.side_sheet(pose, (x, length), side, (LURCH_RISE, 1.0), tick));
        }
    }

    fn swallowing(&self, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        if tick % SWALLOW_TICKS != 0 {
            return;
        }

        for (x, length) in self.stretches() {
            for way in 0..2 {
                let side = way as f64 * 2.0 - 1.0;
                let Some(edge) = self.edge_at(x, side) else {
                    continue;
                };

                let above = fx_pieces::at(&self.schedule, pose, edge).world_height(edge);
                if !(-SWALLOW..=SWALLOW).contains(&above) {
                    continue;
                }

                let thrown = (PLUNGE_RISE, -PLUNGE_LEAN);
                cues.extend(self.side_sheet(pose, (x, length), side, thrown, tick));
            }
        }
    }

    fn gone(&self, then: &Arc<ShipPose>, now: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        if !self.sunk(now) || self.sunk(then) {
            return;
        }

        let seconds = BOIL_SECONDS;
        let mut boil = FxCue::new(What::Bubbles { seconds }, tick, self.centre);
        boil.on_sea = true;
        boil.radius = self.hull.size.x.min(self.hull.size.y) * 1.2;
        boil.strength = 1.0;
        cues.push(boil);
        for index in 0..WRECKAGE {
            let turn = 2.0 * std::f64::consts::PI * index as f64 / WRECKAGE as f64 + 0.4;
            let reach = Vec3::new(
                SimMath::cos(turn) * self.hull.size.x * 0.35,
                0.0,
                SimMath::sin(turn) * self.hull.size.y * 0.5,
            );
            cues.push(risen(
                Piece::of(index),
                self.centre + reach * 1.6,
                reach,
                tick,
            ));
        }
    }

    pub fn throw(&self, piece: Piece, from: Vec3, outward: Vec3, tick: i32, cues: &mut Vec<FxCue>) {
        throw(&self.layout, piece, from, outward, tick, cues);
    }

    fn side_of(&self, point: Vec3) -> Vec3 {
        Vec3::new(0.0, 0.0, if point.z >= self.centre.z { 1.0 } else { -1.0 })
    }

    /// Astern or off a quarter, side by side in turn, spread round.
    fn astern_boils(&self, turn: i32, tick: i32, cues: &mut Vec<FxCue>) {
        let side = if turn % 2 == 0 { 1.0 } else { -1.0 };
        let along = (turn as f64 * 0.618) % 1.0;
        let out = (turn as f64 * 0.382) % 1.0;
        let half = self.hull.size.y * 0.5;
        let stern = self.hull.position.x;
        let at = if along < 0.5 {
            Vec3::new(
                stern - (CLEAR_ASTERN + (ASTERN - CLEAR_ASTERN) * along * 2.0),
                0.0,
                side * half * out,
            )
        } else {
            Vec3::new(
                stern + ASTERN * (along * 2.0 - 1.0),
                0.0,
                side * (half + QUARTER + ASTERN_SPREAD * out),
            )
        };
        let at = Vec3::new(at.x, 0.0, at.z + self.centre.z);
        let seconds = ASTERN_SECONDS;
        let mut boil = FxCue::new(What::Bubbles { seconds }, tick, at);
        boil.on_sea = true;
        boil.radius = ASTERN_BOIL;
        boil.strength = 1.0;
        cues.push(boil);
        let away = Vec3::new(at.x - self.centre.x, 0.0, at.z - self.centre.z);
        cues.push(risen(Piece::of(turn), at, away, tick));
    }

    /// Every corner of every deck still standing under the sea.
    pub fn sunk(&self, pose: &Arc<ShipPose>) -> bool {
        for platform in &self.layout.platforms {
            if pose.collapsed.contains(&platform.name) {
                continue;
            }

            let area = platform.area;
            for corner in 0..4 {
                let point = Vec3::new(
                    area.position.x + (corner & 1) as f64 * area.size.x,
                    platform.height,
                    area.position.y + (corner >> 1) as f64 * area.size.y,
                );
                if fx_pieces::at(&self.schedule, pose, point).world_height(point) > 0.0 {
                    return false;
                }
            }
        }

        true
    }

    fn sheets(&self) -> i32 {
        2.max((self.hull.size.x / LURCH_SPACING) as i32)
    }

    /// On the sea along a stretch of her, `SHEET_CLEAR` outside all of her near it; none where none is.
    fn side_sheet(
        &self,
        pose: &Arc<ShipPose>,
        (x, length): (f64, f64),
        side: f64,
        (rise, lean): (f64, f64),
        tick: i32,
    ) -> Option<FxCue> {
        let pose = fx_pieces::at(&self.schedule, pose, Vec3::new(x, 0.0, 0.0));
        let sea = SeaLine::of(&pose, side);
        let edge = self.edge_at(x, side)?;
        // Under the deck's edge or over it: as she trims, another stretch's sea.
        let middle = edge - sea.sky * pose.world_height(edge);
        if (middle.x - x).abs() > length * 0.5 {
            return None;
        }

        let half = sea.along * (length * 0.5);
        let steps = (length / SHEET_STEP).ceil().max(1.0) as i32;
        let reach = (0..=steps)
            .map(|step| middle.x + half.x * (f64::from(2 * step) / f64::from(steps) - 1.0))
            .filter_map(|at| self.reach(&sea, &pose, at, side))
            .reduce(f64::max)?;
        let middle = middle + sea.out * (reach + SHEET_CLEAR - sea.out.dot(middle));
        let mut sheet = FxCue::new(What::Spray { rise }, tick, middle - half);
        sheet.end = middle + half;
        sheet.toward = (sea.sky * 2.0 + sea.out * lean).normalized();
        sheet.on_sea = true;
        sheet.strength = 1.0;
        Some(sheet)
    }

    /// How far out along the sea her shell or a deck's edge stands at x, near the sea.
    fn reach(&self, sea: &SeaLine, pose: &ShipPose, x: f64, side: f64) -> Option<f64> {
        let mut most: Option<f64> = None;
        let mut stands = |a: Vec3, b: Vec3| {
            let (over_a, over_b) = (pose.world_height(a), pose.world_height(b));
            let share = |over: f64| ((over - over_a) / (over_b - over_a)).clamp(0.0, 1.0);
            if over_a.max(over_b) < NEAR_SEA.x || over_a.min(over_b) > NEAR_SEA.y {
                return;
            }
            let ends = if (over_b - over_a).abs() < 1e-9 {
                [0.0, 1.0]
            } else {
                [share(NEAR_SEA.x), share(NEAR_SEA.y)]
            };
            for end in ends {
                let out = sea.out.dot(a.lerp(b, end));
                most = Some(most.map_or(out, |most| most.max(out)));
            }
        };
        if let Some(section) = self.layout.structure.as_ref().and_then(|s| s.section_at(x)) {
            let points = &section.outline;
            for (index, a) in points.iter().enumerate() {
                let b = points[(index + 1) % points.len()];
                stands(Vec3::new(x, a.y, a.x), Vec3::new(x, b.y, b.x));
            }
        }
        if let Some(edge) = self.edge_at(x, side) {
            stands(edge, edge);
        }
        most
    }

    fn edge_at(&self, x: f64, side: f64) -> Option<Vec3> {
        let mut edge: Option<Vec3> = None;
        for platform in &self.layout.platforms {
            let area = platform.area;
            if x < area.position.x || x > area.position.x + area.size.x {
                continue;
            }

            let z = if side > 0.0 {
                area.position.y + area.size.y
            } else {
                area.position.y
            };
            let better = match edge {
                None => true,
                Some(edge) => {
                    side * z > side * edge.z
                        || (side * z == side * edge.z && platform.height > edge.y)
                }
            };
            if better {
                edge = Some(Vec3::new(x, platform.height, z));
            }
        }

        edge
    }

    fn floods(&self, then: &Arc<ShipPose>, now: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        for (index, platform) in self.layout.platforms.iter().enumerate() {
            if !self.open[index] {
                continue;
            }

            let middle = platform.area.get_center();
            let over = Vec3::new(middle.x, platform.height, middle.y);
            if fx_pieces::at(&self.schedule, now, over).world_height(over) >= 0.0
                || fx_pieces::at(&self.schedule, then, over).world_height(over) < 0.0
                || now.collapsed.contains(&platform.name)
            {
                continue;
            }

            let seconds = BUBBLES_SECONDS;
            let mut bubbles = FxCue::new(What::Bubbles { seconds }, tick, over);
            bubbles.on_sea = true;
            bubbles.radius = platform.area.size.x.min(platform.area.size.y) * 0.5;
            bubbles.strength = 1.0;
            cues.push(bubbles);
        }
    }

    /// Wash along each open deck's waterline, spray at its ends; once parted, per piece.
    fn waterlines(
        &mut self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        tick: i32,
        plunging: bool,
        cues: &mut Vec<FxCue>,
    ) {
        let platforms = self.layout.platforms.len();
        let is_whole = whole(now);
        let standing = now.standing.clone();
        for place in 0..standing.len() {
            let piece = standing[place];
            let view = now.of_piece(piece);
            let before = then.of_piece(piece);
            let stretch = if is_whole {
                fx_pieces::everywhere()
            } else {
                fx_pieces::stretch(&standing, &self.schedule, place)
            };
            let uphill = uphill(&view);
            for index in 0..platforms {
                let platform = &self.layout.platforms[index];
                let slot = (piece as usize * platforms + index) * 2;
                if slot + 1 >= self.spray.len() {
                    continue;
                }

                let crossing = if !self.open[index] || now.collapsed.contains(&platform.name) {
                    None
                } else {
                    fx_pieces::cut(platform.area, stretch).and_then(|area| {
                        crossing(area, platform.height, &view).map(|(a, b)| (area, a, b))
                    })
                };
                let Some((area, a, b)) = crossing else {
                    self.spray[slot] = 0.0;
                    self.spray[slot + 1] = 0.0;
                    continue;
                };

                let middle = (a + b) * 0.5;
                let climbing =
                    (before.world_height(middle) - view.world_height(middle)) * Ticks::RATE as f64;
                let boost = if plunging { PLUNGE_BOOST } else { 1.0 };
                let strength = WASH_LEAST.max((climbing.abs() / RUSH_SPEED * boost).min(1.0));
                let mut wash = FxCue::new(What::Wash, tick, a);
                wash.end = b;
                wash.toward = uphill;
                wash.strength = strength;
                wash.on_sea = true;
                wash.on = piece;
                cues.push(wash);

                // In the plunge `swallowing` is the spray.
                for end in 0..(if plunging { 0 } else { 2 }) {
                    let at = slot + end;
                    self.spray[at] += SPRAY_RATE * strength * Ticks::SECONDS_PER_TICK;
                    if self.spray[at] < 1.0 {
                        continue;
                    }

                    self.spray[at] %= 1.0;
                    let point = if end == 0 { a } else { b };
                    if !self.at_edge(index, area, stretch, point)
                        || !self.outdoors(point + Vec3::UP)
                    {
                        continue;
                    }

                    let outward = edge_outward(area, point);
                    let rise = LEAST_SPRAY_RISE + (MOST_SPRAY_RISE - LEAST_SPRAY_RISE) * strength;
                    let mut spray = FxCue::new(What::Spray { rise }, tick, point);
                    spray.on_sea = true;
                    spray.strength = strength;
                    spray.toward = (Vec3::UP * 2.0 + outward).normalized();
                    spray.on = piece;
                    cues.push(spray);
                }
            }
        }
    }

    /// No deck as high carries on past it, or her hull parted there.
    fn at_edge(&self, platform: usize, area: Rect2, stretch: Vec2, point: Vec3) -> bool {
        let past = point + edge_outward(area, point) * 0.3;
        if past.x < stretch.x || past.x > stretch.y {
            return true;
        }

        let height = self.layout.platforms[platform].height;
        !self
            .layout
            .platforms
            .iter()
            .enumerate()
            .any(|(index, other)| {
                index != platform
                    && (other.height - height).abs() < 0.05
                    && other.contains(past.x, past.z)
            })
    }
}

/// The sea along one side of her as she lies: ways in her space, each square to the others.
struct SeaLine {
    /// Straight up.
    sky: Vec3,
    /// Level, across her to that side.
    out: Vec3,
    /// Level, along that side to her fore end.
    along: Vec3,
}

impl SeaLine {
    /// `side` -1 or 1 in ship z.
    fn of(pose: &ShipPose, side: f64) -> SeaLine {
        let basis = pose.transform.basis;
        let sky = Vec3::new(basis.x().y, basis.y().y, basis.z().y);
        let across = Vec3::new(0.0, -sky.z, sky.y);
        // Stood on end, every way across her is level.
        let out = if across.length() > 1e-6 {
            across.normalized()
        } else {
            Vec3::new(0.0, 0.0, 1.0)
        };
        let out = if out.z * side < 0.0 { -out } else { out };
        let along = out.cross(sky).normalized();
        let along = if along.x < 0.0 { -along } else { along };
        SeaLine { sky, out, along }
    }
}

/// From a point in ship space along a unit way out in her plane, over the deck's edge.
pub fn throw(
    layout: &ShipLayout,
    piece: Piece,
    from: Vec3,
    outward: Vec3,
    tick: i32,
    cues: &mut Vec<FxCue>,
) {
    let what = What::Flotsam {
        wreck: piece,
        risen: false,
    };
    let mut cue = FxCue::new(what, tick, from);
    cue.end = overboard_from(layout, from, outward);
    cue.toward = outward;
    cue.on_sea = true;
    cues.push(cue);
}

/// Out of a boil on the sea at `at`: in her space that point may stand high over it as she plunges.
fn risen(wreck: Piece, at: Vec3, away: Vec3, tick: i32) -> FxCue {
    let mut cue = FxCue::new(What::Flotsam { wreck, risen: true }, tick, at);
    cue.toward = if away.length() > 0.0 {
        away.normalized()
    } else {
        Vec3::new(-1.0, 0.0, 0.0)
    };
    cue.on_sea = true;
    cue
}

fn overboard_from(layout: &ShipLayout, from: Vec3, outward: Vec3) -> Vec3 {
    let mut at = from;
    let step = outward * 0.25;
    for _ in 0..200 {
        let on_deck = layout
            .platforms
            .iter()
            .any(|platform| platform.area.grow(0.05).has_point(Vec2::new(at.x, at.z)));
        if !on_deck {
            break;
        }

        at = at + step;
    }

    Vec3::new(at.x, 0.0, at.z) + outward * OVERBOARD
}

fn splash(told: &SimEvent, previous: &Snapshot, current: &Snapshot, cues: &mut Vec<FxCue>) {
    let seat = told.seat;
    let now = records(current, "seats");
    let before = records(previous, "seats");
    if seat < 0 || seat as usize >= now.len() || seat as usize >= before.len() {
        return;
    }

    let falling = -sim::snapshot_field::field(&before[seat as usize], "vel")
        .as_vec3()
        .y;
    let at = sim::snapshot_field::field(&now[seat as usize], "pos").as_vec3();
    let strength = if told.kind == EventKind::KnockedBackIn {
        1.0
    } else {
        SPLASH_LEAST.max((falling / SPLASH_FALL).min(1.0))
    };
    let rise = LEAST_SPLASH_RISE + (MOST_SPLASH_RISE - LEAST_SPLASH_RISE) * strength;
    let mut splash = FxCue::new(What::Splash { seat, rise }, told.tick, at);
    splash.on_sea = true;
    splash.strength = strength;
    cues.push(splash);
}

/// The waterline's two ends on the deck's edge, where its world height changes sign.
pub fn crossing(area: Rect2, height: f64, pose: &ShipPose) -> Option<(Vec3, Vec3)> {
    let corners = [
        Vec3::new(area.position.x, height, area.position.y),
        Vec3::new(area.position.x + area.size.x, height, area.position.y),
        Vec3::new(
            area.position.x + area.size.x,
            height,
            area.position.y + area.size.y,
        ),
        Vec3::new(area.position.x, height, area.position.y + area.size.y),
    ];
    let mut heights = [0.0; 4];
    let (mut over, mut under) = (false, false);
    for index in 0..4 {
        heights[index] = pose.world_height(corners[index]);
        over |= heights[index] > CLEAR_OF_SEA;
        under |= heights[index] < -CLEAR_OF_SEA;
    }

    if !over || !under {
        return None;
    }

    let mut found = Vec::with_capacity(2);
    for index in 0..4 {
        if found.len() == 2 {
            break;
        }

        let above_a = heights[index];
        let above_b = heights[(index + 1) % 4];
        if (above_a < 0.0) == (above_b < 0.0) {
            continue;
        }

        found.push(corners[index].lerp(corners[(index + 1) % 4], above_a / (above_a - above_b)));
    }

    (found.len() == 2).then(|| (found[0], found[1]))
}

/// In ship space, level with her decks: the way the sea climbs.
pub(crate) fn uphill(pose: &ShipPose) -> Vec3 {
    let basis = pose.transform.basis;
    let up = Vec3::new(basis.x().y, 0.0, basis.z().y);
    if up.length_squared() > 1e-12 {
        up.normalized()
    } else {
        Vec3::ZERO
    }
}

/// Across the area's nearest edge.
pub fn edge_outward(area: Rect2, point: Vec3) -> Vec3 {
    let to_low = point.x - area.position.x;
    let to_high = area.position.x + area.size.x - point.x;
    let to_near = point.z - area.position.y;
    let to_far = area.position.y + area.size.y - point.z;
    let least = to_low.min(to_high).min(to_near.min(to_far));
    if least == to_low {
        return Vec3::new(-1.0, 0.0, 0.0);
    }

    if least == to_high {
        return Vec3::new(1.0, 0.0, 0.0);
    }

    if least == to_near {
        Vec3::new(0.0, 0.0, -1.0)
    } else {
        Vec3::new(0.0, 0.0, 1.0)
    }
}
