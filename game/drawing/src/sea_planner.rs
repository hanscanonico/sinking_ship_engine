//! What the sea does round her as she sinks, step by step, as cues (Unity's `SeaPlanner`): a
//! splash where someone goes into it; bubbles over an open deck as the sea reaches its middle;
//! and where the sea crosses a deck out in the open air, white water along the line (Wash),
//! climbing as she settles, and spray bursting where that line meets the deck's edge, the
//! harder the faster the sea climbs; a lurch slapping sheets of it up her low side; in the
//! plunge, the sea breaking over her sides, boiling up astern, and boiling where she went down.
//! Once her hull has parted, each on the piece of her it lies on and read as that piece stands
//! (`fx_pieces`): a deck across a cut is two stretches, each crossed by the sea as its own piece
//! has it, and its torn end an edge the sea throws spray off. The Godot game's FxPlanner (its
//! splashes and floods) and FxWaterlines. Presentation state only.
//!
//! **Client glue.** None of its own: `SinkingFx::step` runs it and the client plays its cues.

use crate::cover::covered;
use crate::fx_cue::{FxCue, Piece, What};
use crate::fx_pieces;
use crate::ship_drawing::LIFEBUOY;
use crate::sinking_fx::whole;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// The sea climbing a deck this fast, in m/s, throws its whitest water; a waterline that
/// hardly moves still shows `WASH_LEAST` of it.
pub(crate) const RUSH_SPEED: f64 = 0.2;
pub const WASH_LEAST: f64 = 0.3;
/// Bursts of spray a second where a waterline meets a deck's edge, at full.
pub(crate) const SPRAY_RATE: f64 = 2.5;
/// How high spray climbs over the sea, in metres, at least and at most by its strength; a
/// splash, by how hard the body came down.
pub(crate) const LEAST_SPRAY_RISE: f64 = 0.6;
pub(crate) const MOST_SPRAY_RISE: f64 = 1.6;
pub const LEAST_SPLASH_RISE: f64 = 0.5;
pub const MOST_SPLASH_RISE: f64 = 1.2;
/// How fast a falling body comes down, in m/s, that splashes hardest, and the least a splash is.
pub(crate) const SPLASH_FALL: f64 = 6.0;
pub const SPLASH_LEAST: f64 = 0.35;
/// Seconds of bubbles over a deck that has just gone under.
pub(crate) const BUBBLES_SECONDS: f64 = 5.0;
/// The plunge: everything the sea does is `PLUNGE_BOOST` harder; it breaks over her sides from
/// `SWALLOW` under a deck's edge to `SWALLOW` over it, every `SWALLOW_TICKS`, `PLUNGE_RISE`
/// high, leaning `PLUNGE_LEAN` back over her; a lurch slaps it `LURCH_RISE` up her low side.
/// Sheets of it run her length `LURCH_SPACING` apart, `SHEET_CLEAR` outside her shell.
pub(crate) const PLUNGE_BOOST: f64 = 1.6;
pub(crate) const SWALLOW: f64 = 0.8;
pub(crate) const SWALLOW_TICKS: i32 = 24;
pub(crate) const PLUNGE_RISE: f64 = 4.5;
pub(crate) const PLUNGE_LEAN: f64 = 0.3;
pub(crate) const LURCH_RISE: f64 = 2.4;
pub(crate) const LURCH_SPACING: f64 = 6.0;
pub(crate) const SHEET_CLEAR: f64 = 0.3;
/// All through the plunge, every `ASTERN_TICKS`, air blown out of her boils up on the sea off
/// her stern; once every deck is under, the sea boils where she went for `BOIL_SECONDS`.
pub(crate) const ASTERN_TICKS: i32 = 50;
pub(crate) const CLEAR_ASTERN: f64 = 3.0;
pub(crate) const ASTERN: f64 = 14.0;
pub(crate) const QUARTER: f64 = 4.0;
pub(crate) const ASTERN_SPREAD: f64 = 10.0;
pub(crate) const ASTERN_BOIL: f64 = 2.0;
pub(crate) const ASTERN_SECONDS: f64 = 3.0;
pub(crate) const BOIL_SECONDS: f64 = 14.0;
/// Wreckage: a piece thrown overboard comes down `OVERBOARD` past the deck's edge; she leaves
/// `WRECKAGE` pieces where she went down. Furniture is not thrown: it stands till the water
/// takes it.
pub(crate) const OVERBOARD: f64 = 1.2;
/// The seconds of the plunge over which the spray blown over her gathers to its worst.
pub const RAIN_GATHER: f64 = 8.0;
/// How hard a breaking railing's splinters fly, as the ticks of stagger a landing that hard costs.
pub(crate) const LANDING_SPLINTERS: f64 = 20.0;
pub const WRECKAGE: i32 = 6;
pub(crate) const FURNITURE: [&str; 2] = ["dining_table", "dining_chair"];
/// How far past a deck's plane every corner must stand from the sea to be passed over, in metres.
pub(crate) const CLEAR_OF_SEA: f64 = 0.01;

/// A snapshot's tick.
pub(crate) fn tick_of(snapshot: &Snapshot) -> i32 {
    sim::snapshot_field::field(snapshot, "tick").as_i32()
}

/// A snapshot's records under a key (its seats, its props), none where it has none.
pub fn records<'a>(snapshot: &'a Snapshot, key: &str) -> &'a [Arc<Snapshot>] {
    match snapshot.get(key) {
        Some(SnapValue::Records(records)) => records,
        _ => &[],
    }
}

/// C#'s `Math.Sign` of a double, as a double: 0 for 0.
pub fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

pub struct SeaPlanner {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    cells: Option<CellMap>,
    /// Per platform, whether it stands out in the open air (its middle in none of her cells).
    open: Vec<bool>,
    /// Per piece of her, per platform, per end of its waterline on that piece, how near its
    /// next burst of spray is, 0…1.
    spray: Vec<f64>,
    /// Every platform's area together, in the ship plane, and the middle of it on the sea.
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

    /// Whether a ship point stands out in the open air: in none of her cells.
    pub fn outdoors(&self, point: Vec3) -> bool {
        !covered(self.cells.as_ref(), point)
    }

    /// The cues of the step from one snapshot to the next, whose events that step raised.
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
                self.lurch(told.heel_deg, told.tick, cues);
            } else if told.kind == EventKind::Landed && told.seat >= 0 {
                // A puff of dust where a falling body comes down, the harder the more it cost.
                let seats = records(current, "seats");
                if (told.seat as usize) < seats.len() {
                    let at =
                        sim::snapshot_field::field(&seats[told.seat as usize], "pos").as_vec3();
                    let mut cue = FxCue::new(What::Dust { seat: told.seat }, told.tick, at);
                    cue.strength = told.stagger_ticks as f64;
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
                // Spray blown over her from where the sea breaks over her, gathering till she is under.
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

    /// A lurch slaps the sea up her low side in sheets all along it.
    fn lurch(&self, heel_deg: f64, tick: i32, cues: &mut Vec<FxCue>) {
        let side = ShipPose::low_side(heel_deg).y;
        if side == 0.0 {
            return;
        }

        let sheets = self.sheets();
        let length = self.hull.size.x / sheets as f64;
        for index in 0..sheets {
            let x = self.hull.position.x + length * (index as f64 + 0.5);
            let mut sheet = self.side_sheet(x, length, side, LURCH_RISE, tick);
            sheet.toward = Vec3::new(0.0, 2.0, side).normalized();
            cues.push(sheet);
        }
    }

    /// In the plunge, every `SWALLOW_TICKS`, the sea breaking over her sides where a deck's
    /// edge is going under.
    fn swallowing(&self, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        if tick % SWALLOW_TICKS != 0 {
            return;
        }

        let sheets = self.sheets();
        let length = self.hull.size.x / sheets as f64;
        for index in 0..sheets {
            let x = self.hull.position.x + length * (index as f64 + 0.5);
            for way in 0..2 {
                let side = way as f64 * 2.0 - 1.0;
                let Some(edge) = self.edge_at(x, side) else {
                    continue;
                };

                let above = fx_pieces::at(&self.schedule, pose, edge).world_height(edge);
                if !(-SWALLOW..=SWALLOW).contains(&above) {
                    continue;
                }

                let mut sheet = self.side_sheet(x, length, side, PLUNGE_RISE, tick);
                sheet.toward = Vec3::new(0.0, 2.0, -side * PLUNGE_LEAN).normalized();
                cues.push(sheet);
            }
        }
    }

    /// Once every deck still standing is under, the sea boils where she went down.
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
            let wreck = Piece::of(index);
            let mut piece = FxCue::new(What::Flotsam { wreck }, tick, self.centre + reach * 0.5);
            piece.end = self.centre + reach * 1.6;
            piece.toward = reach.normalized();
            piece.on_sea = true;
            cues.push(piece);
        }
    }

    /// A piece of wreckage leaving her at a point (ship space) along a way out (ship plane,
    /// unit): over the deck's edge onto the sea.
    pub fn throw(&self, piece: Piece, from: Vec3, outward: Vec3, tick: i32, cues: &mut Vec<FxCue>) {
        throw(&self.layout, piece, from, outward, tick, cues);
    }

    /// Out of her the way a point lies from her middle line: to port or to starboard.
    fn side_of(&self, point: Vec3) -> Vec3 {
        Vec3::new(0.0, 0.0, if point.z >= self.centre.z { 1.0 } else { -1.0 })
    }

    /// The turn'th boil of air off her stern in the plunge: astern, or off a quarter, side by
    /// side in turn, spread round.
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
        let mut piece = FxCue::new(
            What::Flotsam {
                wreck: Piece::of(turn),
            },
            tick,
            at,
        );
        piece.end = at;
        piece.toward = if away.length() > 0.0 {
            away.normalized()
        } else {
            Vec3::new(-1.0, 0.0, 0.0)
        };
        piece.on_sea = true;
        cues.push(piece);
    }

    /// Whether every deck still standing is under the sea under a pose: each one's highest corner.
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

    /// How many sheets of spray run her length.
    fn sheets(&self) -> i32 {
        2.max((self.hull.size.x / LURCH_SPACING) as i32)
    }

    /// A sheet of spray on the sea along one side of her (ship-local z, -1 or 1), so long round
    /// x, `SHEET_CLEAR` outside the widest her shell stands there, thrown `rise` metres up.
    fn side_sheet(&self, x: f64, length: f64, side: f64, rise: f64, tick: i32) -> FxCue {
        let mut z: f64 = 0.0;
        for at in [x - length * 0.5, x, x + length * 0.5] {
            let mut reach = self.shell_reach(at, side);
            if let Some(edge) = self.edge_at(at, side) {
                reach = if side > 0.0 {
                    reach.max(edge.z)
                } else {
                    reach.min(edge.z)
                };
            }

            z = if side > 0.0 {
                z.max(reach)
            } else {
                z.min(reach)
            };
        }

        z += side * SHEET_CLEAR;
        let mut sheet = FxCue::new(
            What::Spray { rise },
            tick,
            Vec3::new(x - length * 0.5, 0.0, z),
        );
        sheet.end = Vec3::new(x + length * 0.5, 0.0, z);
        sheet.on_sea = true;
        sheet.strength = 1.0;
        sheet
    }

    /// Where her shell stands out farthest on a side of her section at x, as a z; 0 where she
    /// has none.
    fn shell_reach(&self, x: f64, side: f64) -> f64 {
        let mut reach: f64 = 0.0;
        if let Some(section) = self.layout.structure.as_ref().and_then(|s| s.section_at(x)) {
            for point in &section.outline {
                reach = reach.max(point.x * side);
            }
        }

        reach * side
    }

    /// The outermost deck edge on a side of her at x, at its deck's height: `None` where no
    /// deck stands there.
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

    /// As the sea reaches the middle of a deck out in the open air: bubbles over it.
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

    /// Where the sea crosses each open deck still standing: wash along the line, spray at its
    /// ends on the deck's edge. Once she has parted, along each stretch of a deck on a piece
    /// standing, as that piece stands.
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

                // In the plunge the sea breaking over her sides (swallowing) is the spray.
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

    /// Whether a point on the edge of a stretch of a deck is on the edge of the decks: no deck
    /// of the same height carries on past it — or it is where her hull parted, past which
    /// nothing of its piece carries on.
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

/// A piece of wreckage leaving her at a point (ship space) along a way out (ship plane, unit):
/// over the deck's edge onto the sea.
pub fn throw(
    layout: &ShipLayout,
    piece: Piece,
    from: Vec3,
    outward: Vec3,
    tick: i32,
    cues: &mut Vec<FxCue>,
) {
    let mut cue = FxCue::new(What::Flotsam { wreck: piece }, tick, from);
    cue.end = overboard_from(layout, from, outward);
    cue.toward = outward;
    cue.on_sea = true;
    cues.push(cue);
}

/// Where a piece going out a way from a point first clears every deck, and `OVERBOARD` past,
/// on the sea.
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

/// Whether the sea crosses a deck under a pose, and if it does the line it crosses along, its
/// two ends on the deck's edge: where the pose's world height over the deck's plane changes
/// sign along its edge.
pub fn crossing_platform(platform: &ShipPlatform, pose: &ShipPose) -> Option<(Vec3, Vec3)> {
    crossing(platform.area, platform.height, pose)
}

/// `crossing_platform` of an area of a deck at a height: a stretch of it on a piece of her.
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

/// Uphill on her decks under a pose, in ship space, level with them: the way the sea climbs.
pub(crate) fn uphill(pose: &ShipPose) -> Vec3 {
    let basis = pose.transform.basis;
    // A deck's world height rises along x by basis.x.y and along z by basis.z.y: uphill is that way.
    let up = Vec3::new(basis.x().y, 0.0, basis.z().y);
    if up.length_squared() > 1e-12 {
        up.normalized()
    } else {
        Vec3::ZERO
    }
}

/// The way out of an area across its nearest edge from a point on or in it, level.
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
