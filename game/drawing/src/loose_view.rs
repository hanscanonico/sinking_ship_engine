//! Her lifebuoys, loose furniture, cargo and bonuses, placed from two snapshots; decides nothing.

use crate::room_style::{style_of, Style};
use crate::stands::{stand_scaled, way};
use crate::{her_measures, ship_drawing};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sim::bonus_kind::BonusKind;
use sim::brawl_rules::BrawlRules;
use sim::match_state::MatchState;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_layout::ShipLayout;
use sim::ship_prop::ShipProp;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec2::Vec2 as SimVec2;
use sim::vec3::Vec3 as SimVec3;
use std::sync::Arc;

/// A held ring's middle over its holder's feet, and ahead: its tube within a body's radius.
pub(crate) const HELD_HEIGHT: f64 = 1.12;
pub(crate) const HELD_AHEAD: f64 = 0.32;
/// Under a low deck its holder's eye ducks and the ring with it, but no nearer her floor.
const HELD_LOWEST: f64 = 0.38;
/// Metres from a held ring's tube within which it would fill an eye's view.
const FILLS_VIEW: f32 = 0.3;

/// At a run's m/s another's chest leans over its feet: its ring is as far ahead of it, and lower.
const RUN: f64 = 4.0;
const RUN_AHEAD: f64 = 0.22;
const RUN_LOWER: f64 = 0.1;
/// Before another who swims at this m/s it lies over by these degrees, up and ahead by metres.
const LYING_AT: f64 = 1.5;
const LYING: f64 = 62.0;
const LYING_UP: f64 = 0.3;
const LYING_AHEAD: f64 = 0.5;

/// A hung ring's top under the cap rail, and its face outboard of the rail's line.
pub(crate) const UNDER_CAP: f64 = 0.03;
pub(crate) const HUNG_OUT: f64 = 0.035;

pub(crate) const RING_BANDS: usize = 4;

/// Nits for a mark of full white (at 40 it blew out to a white featureless cylinder).
pub const BONUS_GLOW: f32 = 5.0;

/// Metres over a bonus's top to its badge's middle.
pub(crate) const BADGE_LIFT: f64 = 0.3;

pub(crate) const RING_SEGMENTS: usize = 48;
pub(crate) const TUBE_SEGMENTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hang {
    Piece(i32),
    /// Whichever piece of her its point lies along (MatchView.PieceAlong).
    Along,
}

/// Middle in the space of the piece it hangs under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingPlace {
    pub prop: usize,
    pub middle: SimVec3,
    pub facing: SimVec3,
    pub up: SimVec3,
    pub hang: Hang,
    /// The seat holding it.
    pub holder: Option<usize>,
}

impl RingPlace {
    /// Its z along its facing; LookRotation's up a flat ring's +z and an upright ring's own.
    pub fn turn(&self) -> Quat {
        let normal = crate::axes::point(self.facing).normalize();
        let across = if normal.y.abs() > 0.9 {
            Vec3::Z
        } else {
            crate::axes::point(self.up)
        };
        let x = across.cross(normal).normalize();
        let y = normal.cross(x);
        Quat::from_mat3(&Mat3::from_cols(x, y, normal))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BonusPlace {
    pub kind: usize,
    /// -1 for one staged.
    pub piece: i32,
    pub foot: SimVec3,
    pub middle: SimVec3,
    pub radius: f32,
    pub height: f32,
    pub mark: Vec4,
    pub badge: SimVec3,
}

/// Where a held ring's middle is from its holder's feet, and its facing.
fn before_a_chest(facing: SimVec3, speed: f64, swims: bool) -> (SimVec3, SimVec3) {
    if swims {
        let lies = (speed / LYING_AT).clamp(0.0, 1.0);
        let (up, ahead) = (LYING.to_radians() * lies).sin_cos();
        let middle = SimVec3::new(0.0, HELD_HEIGHT + (LYING_UP * lies), 0.0)
            + (facing * (HELD_AHEAD + (LYING_AHEAD * lies)));
        return (middle, (facing * ahead) + (SimVec3::UP * up));
    }
    let leant = (speed / RUN).clamp(0.0, 1.0);
    let middle = SimVec3::new(0.0, HELD_HEIGHT - (RUN_LOWER * leant), 0.0)
        + (facing * (HELD_AHEAD + (RUN_AHEAD * leant)));
    (middle, facing)
}

/// The seat looked out of, in its piece's space: the world's up there, and its look laid level.
#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub seat: usize,
    pub eye: SimVec3,
    pub ahead: SimVec3,
    pub up: SimVec3,
}

impl Own {
    /// `piece` its piece's place in the world; none for a look straight up or down.
    pub fn of(seat: usize, piece: Mat4, eye: Vec3, looking: Vec3) -> Option<Own> {
        let to_ship = piece.inverse();
        let ahead = looking.with_y(0.0).try_normalize()?;
        let way = |way: Vec3| crate::axes::to_sim(to_ship.transform_vector3(way));
        Some(Own {
            seat,
            eye: crate::axes::to_sim(to_ship.transform_point3(eye)),
            ahead: way(ahead),
            up: way(Vec3::Y),
        })
    }

    /// From the eye, which leans as she lists: the ring keeps its place in the view.
    fn held(&self, feet: SimVec3) -> SimVec3 {
        let over = (self.eye - feet).dot(self.up);
        let under = (sim::eye_clearance::EYE_HEIGHT - HELD_HEIGHT).min(over - HELD_LOWEST);
        self.eye - (self.up * under.max(0.0)) + (self.ahead * HELD_AHEAD)
    }
}

/// Whether a ring at `at`, `radius` to its tube's middle, is so near an eye it fills the view.
pub fn fills_view(eye: Vec3, at: Mat4, radius: f32) -> bool {
    let off = at.inverse().transform_point3(eye);
    (off.truncate().length() - radius).hypot(off.z) < FILLS_VIEW
}

/// A held ring follows `own`'s eye for the seat looked out of, the snapshots' facing for others.
pub fn rings(
    layout: &ShipLayout,
    rules: &BrawlRules,
    previous: &Snapshot,
    current: &Snapshot,
    alpha: f64,
    own: Option<Own>,
) -> Vec<Option<RingPlace>> {
    let props_then = field(previous, "props").as_records();
    let props_now = field(current, "props").as_records();
    let seats_then = field(previous, "seats").as_records();
    let seats_now = field(current, "seats").as_records();
    let mut placed = Vec::new();
    for (index, prop) in layout.props.iter().enumerate() {
        if prop.kind != ship_drawing::LIFEBUOY {
            continue;
        }

        let Some(now) = props_now.get(index) else {
            placed.push(None);
            continue;
        };

        let then = props_then.get(index).unwrap_or(now);
        let state = PropBody::from_i32(field(now, "state").as_i32());
        if state == Some(PropBody::Lost) {
            placed.push(None);
            continue;
        }

        let steady = field(then, "state").as_i32() == field(now, "state").as_i32()
            && field(then, "holder").as_i32() == field(now, "holder").as_i32();
        let pos = if steady {
            field(then, "pos")
                .as_vec3()
                .lerp(field(now, "pos").as_vec3(), alpha)
        } else {
            field(now, "pos").as_vec3()
        };
        let mut hang = Hang::Along;
        let mut held_by = None;
        let mut up = SimVec3::UP;
        let (middle, facing) = match state {
            Some(PropBody::Hung) => {
                let outward = layout.railing_outward(prop.railing);
                let facing = SimVec3::new(outward.x, 0.0, outward.y);
                let thickness = her_measures::RAIL_THICKNESS as f64;
                let drop = thickness + UNDER_CAP + prop.radius;
                let middle = pos
                    + SimVec3::new(0.0, rules.railing_height - drop, 0.0)
                    + (facing * (HUNG_OUT + (thickness * 0.5)));
                (middle, facing)
            }
            Some(PropBody::Held) => {
                let holder = field(now, "holder").as_i32();
                match MatchState::entry_of(seats_now, holder) {
                    None => (pos + SimVec3::new(0.0, HELD_HEIGHT, 0.0), SimVec3::UP),
                    Some(holder_now) => {
                        let on = field(&holder_now, "piece").as_i32();
                        let holder_then = MatchState::entry_of(seats_then, holder)
                            .filter(|then| field(then, "piece").as_i32() == on)
                            .unwrap_or_else(|| Arc::clone(&holder_now));
                        hang = Hang::Piece(on);
                        held_by = usize::try_from(holder).ok();
                        let feet = field(&holder_then, "pos")
                            .as_vec3()
                            .lerp(field(&holder_now, "pos").as_vec3(), alpha);
                        if let Some(own) = own.filter(|own| held_by == Some(own.seat)) {
                            up = own.up;
                            (own.held(feet), own.ahead)
                        } else {
                            let from = field(&holder_then, "facing").as_f64();
                            let to = field(&holder_now, "facing").as_f64();
                            let yaw = from + (SimMath::angle_difference(from, to) * alpha);
                            let facing = SimVec3::new(yaw.cos(), 0.0, yaw.sin());
                            let speed = field(&holder_then, "vel")
                                .as_vec3()
                                .lerp(field(&holder_now, "vel").as_vec3(), alpha)
                                .dot(facing);
                            let swims =
                                field(&holder_now, "state").as_i32() == PlayerBody::Swimming as i32;
                            let (middle, facing) = before_a_chest(facing, speed, swims);
                            (feet + middle, facing)
                        }
                    }
                }
            }
            _ => (pos + SimVec3::new(0.0, prop.height, 0.0), SimVec3::UP),
        };

        placed.push(Some(RingPlace {
            prop: index,
            middle,
            facing,
            up,
            hang,
            holder: held_by,
        }));
    }

    placed
}

pub const TABLE: &str = "dining_table";
pub const CHAIR: &str = "dining_chair";

/// How a loose prop of a kind is drawn: a part of the kit, and what is laid in that part's space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropLook {
    pub kind: &'static str,
    pub part: &'static str,
    pub laid: Option<&'static str>,
}

const fn look(kind: &'static str, part: &'static str, laid: Option<&'static str>) -> PropLook {
    PropLook { kind, part, laid }
}

/// A kind's first is its look all over her; the restaurant's tables have their own.
pub const LOOKS: [PropLook; 5] = [
    look("cargo", "cargo_crate", None),
    look(TABLE, "dining_table", Some("table_laid")),
    look(CHAIR, "dining_chair", None),
    look(TABLE, "dining_table", Some("covers_two")),
    look(TABLE, "dining_table", Some("covers_four")),
];
const COVERS_TWO: usize = 3;
const COVERS_FOUR: usize = 4;

/// Nearer than this to a table's middle, a chair is drawn up to it.
const DRAWN_UP: f64 = 1.0;

/// How far its room's floor may be from a prop's foot.
const OFF_FLOOR: f64 = 0.35;

/// Share of a prop's radius to a side: a square within its circle.
const PROP_SIDE: f64 = 0.85;

/// Radians a metre moved, so slid chairs lie every which way (PropPlacing.DRIFT_TURN).
const DRIFT_TURN: f64 = 0.3;

/// How far a prop afloat leans, and the metres adrift it takes to: never at once.
const AFLOAT_LEAN: f64 = 0.45;
const LEANS_IN: f64 = 0.8;

/// Each loose prop's place in LOOKS, in her data's order; None for what is not drawn here.
pub fn looks_of(layout: &ShipLayout) -> Vec<Option<usize>> {
    let in_restaurant = |prop: &ShipProp| {
        let room = usize::try_from(layout.room_at(prop.pos, OFF_FLOOR)).ok();
        room.is_some_and(|room| style_of(&layout.rooms[room]) == Style::Restaurant)
    };
    let drawn_up = |table: &ShipProp| {
        let near = |prop: &&ShipProp| prop.pos.distance_to(table.pos) < DRAWN_UP;
        let chairs = layout.props.iter().filter(|prop| prop.kind == CHAIR);
        chairs.filter(near).count()
    };
    let look_of = |prop: &ShipProp| {
        let look = LOOKS.iter().position(|look| look.kind == prop.kind)?;
        Some(match prop.kind.as_str() {
            TABLE if in_restaurant(prop) && drawn_up(prop) > 2 => COVERS_FOUR,
            TABLE if in_restaurant(prop) => COVERS_TWO,
            _ => look,
        })
    };
    layout.props.iter().map(look_of).collect()
}

/// Ticks a struck prop is drawn going over in (ADR 0302).
pub const FALLS_IN: f64 = 10.0;

/// The frame's moment in ticks, between two snapshots.
pub fn time_of(then: &Snapshot, now: &Snapshot, alpha: f64) -> f64 {
    let (was, is) = (field(then, "tick").as_i32(), field(now, "tick").as_i32());
    f64::from(was) + f64::from(is - was) * alpha
}

/// How far over a fallen prop is at `time`, 0 upright to 1 lying, and the way it fell.
fn fallen(now: &Snapshot, time: f64) -> Option<(f32, i32)> {
    let fell = now.get("fell").map_or(0, SnapValue::as_i32);
    if fell == 0 {
        return None;
    }
    let since = time - f64::from(field(now, "fell_at").as_i32());
    let share = (since / FALLS_IN).clamp(0.0, 1.0);
    Some(((share * share) as f32, fell))
}

/// False while it is drawn going over: its place then changes though its entry does not.
pub fn settled(now: &Snapshot, time: f64) -> bool {
    fallen(now, time).is_none_or(|(share, _)| share >= 1.0)
}

/// What `prop` stands at `at` turned onto its side about its middle, its low edge on her floor.
fn laid(prop: &ShipProp, at: Vec3, share: f32, fell: i32) -> Mat4 {
    let toward = match fell {
        1 => SimVec2::new(1.0, 0.0),
        2 => SimVec2::new(-1.0, 0.0),
        3 => SimVec2::new(0.0, 1.0),
        _ => SimVec2::new(0.0, -1.0),
    };
    let (tall, lying) = (prop.height as f32, prop.laid(fell).1 as f32);
    let angle = share * std::f32::consts::FRAC_PI_2;
    let middle = (tall * angle.cos() + lying * angle.sin()) * 0.5;
    Mat4::from_translation(at + Vec3::Y * middle)
        * Mat4::from_axis_angle(Vec3::Y.cross(way(toward)).normalize(), angle)
        * Mat4::from_translation(-at - Vec3::Y * (tall * 0.5))
}

/// Its state, its point and how far along her floor from where her data stood it; None as below.
fn standing(
    prop: &ShipProp,
    then: &Snapshot,
    now: &Snapshot,
    alpha: f64,
) -> Option<(PropBody, SimVec3, f64)> {
    let state = PropBody::from_i32(field(now, "state").as_i32())?;
    if matches!(state, PropBody::Lost | PropBody::Hung | PropBody::Held) {
        return None;
    }
    let pos = field(then, "pos")
        .as_vec3()
        .lerp(field(now, "pos").as_vec3(), alpha);
    let moved = (pos.x - prop.pos.x).hypot(pos.z - prop.pos.z);
    Some((state, pos, moved))
}

/// Where it stands in her ship space, and a unit box's matrix there; None gone, hung or held.
pub fn prop_stood(
    prop: &ShipProp,
    hand: f64,
    then: &Snapshot,
    now: &Snapshot,
    alpha: f64,
    time: f64,
) -> Option<(SimVec3, Mat4)> {
    let (state, pos, moved) = standing(prop, then, now, alpha)?;
    // Her data's facings go round from +X to +Z, against the right hand.
    let hand = -hand;
    let over = fallen(now, time);
    // Going over it turns square to her, where its box lies.
    let drift = moved * DRIFT_TURN * hand;
    let yaw = match over {
        Some((share, _)) => {
            let square = (prop.facing_deg / 90.0).round() * 90.0;
            let from = prop.facing_deg.to_radians() + drift;
            from + (square.to_radians() - from) * f64::from(share)
        }
        None => prop.facing_deg.to_radians() + drift,
    };
    let front = way(SimVec2::new(yaw.cos(), yaw.sin()));
    let across = way(SimVec2::new(yaw.sin(), -yaw.cos()));
    let side = (prop.radius * PROP_SIDE * 2.0) as f32;
    let size = Vec3::new(side, side, prop.height as f32);
    let at = crate::axes::point(pos);
    let upright = over.map_or(1.0, |(share, _)| 1.0 - share);
    let slid = match state == PropBody::Grounded && over.is_none() {
        true => slide_lean(then, now, alpha),
        false => Mat4::IDENTITY,
    };
    let over = over.map_or(Mat4::IDENTITY, |(share, fell)| laid(prop, at, share, fell));
    if state != PropBody::Floating {
        let stood = stand_scaled(Vec3::ZERO, across, front, Vec3::Y, size);
        return Some((pos, over * Mat4::from_translation(at) * slid * stood));
    }
    // Lying afloat it leans no more: the lean goes as it goes over.
    let lean = (AFLOAT_LEAN * (moved / LEANS_IN).min(1.0) * hand) as f32 * upright;
    let stood = stand_scaled(Vec3::ZERO, across, front, Vec3::Y, size);
    let turned = Mat4::from_axis_angle((across + front * 0.6).normalize(), lean);
    Some((pos, over * Mat4::from_translation(at) * turned * stood))
}

/// Metres a corner of what is drawn may stand out of its box, which never turns (ADR 0376).
const POKES_OUT: f64 = 0.12;

/// Radians a prop may be drawn turned from its box: a barrel or a chair any way, a table a little.
fn most_turned(half: SimVec2) -> f64 {
    let reach = half.x.hypot(half.y);
    let within = |along: f64, across: f64| {
        let room = along + POKES_OUT;
        if room >= reach {
            f64::INFINITY
        } else {
            across.atan2(along) - (room / reach).acos()
        }
    };
    within(half.x, half.y).min(within(half.y, half.x))
}

/// Radians a metre a second it leans the way it slides, over `LEAN_FROM` m/s, and at most.
const SLIDE_LEAN: f64 = 0.03;
const LEAN_FROM: f64 = 0.2;
const SLIDE_LEANS: f64 = 0.07;

fn speed_of(entry: &Snapshot) -> SimVec3 {
    match entry.get("vel") {
        Some(SnapValue::Vec3(vel)) => *vel,
        _ => SimVec3::ZERO,
    }
}

/// About its foot: its box never tips, so a shove shows in what is drawn of it (ADR 0283).
fn slide_lean(then: &Snapshot, now: &Snapshot, alpha: f64) -> Mat4 {
    let vel = speed_of(then).lerp(speed_of(now), alpha);
    let speed = vel.x.hypot(vel.z);
    let by = ((speed - LEAN_FROM) * SLIDE_LEAN).clamp(0.0, SLIDE_LEANS);
    if by <= 0.0 {
        return Mat4::IDENTITY;
    }
    let way = Vec3::new((vel.x / speed) as f32, 0.0, (vel.z / speed) as f32);
    Mat4::from_axis_angle(Vec3::Y.cross(way), by as f32)
}

/// Where her loose furniture stands, and its move from where her data stood it; None gone.
pub fn furniture_moved(
    prop: &ShipProp,
    hand: f64,
    then: &Snapshot,
    now: &Snapshot,
    alpha: f64,
    time: f64,
) -> Option<(SimVec3, Mat4)> {
    let (state, pos, moved) = standing(prop, then, now, alpha)?;
    let over = fallen(now, time);
    // Going over it turns back square to her, where its box lies, and afloat leans no more.
    let upright = over.map_or(1.0, |(share, _)| f64::from(1.0 - share));
    let yaw = (moved * DRIFT_TURN).min(most_turned(prop.half)) * hand * upright;
    let mut turn = Mat4::from_rotation_y(yaw as f32);
    let mut slid = Mat4::IDENTITY;
    if state == PropBody::Floating {
        let lean = (AFLOAT_LEAN * (moved / LEANS_IN).min(1.0) * hand * upright) as f32;
        turn = Mat4::from_axis_angle(Vec3::new(0.6, 0.0, 0.8), lean) * turn;
    } else if state == PropBody::Grounded && over.is_none() {
        slid = slide_lean(then, now, alpha);
    }
    let middle = Vec3::Y * (prop.height * 0.5) as f32;
    let (home, at) = (crate::axes::point(prop.pos), crate::axes::point(pos));
    let stood = Mat4::from_translation(middle) * turn * Mat4::from_translation(-home - middle);
    let over = over.map_or(Mat4::IDENTITY, |(share, fell)| laid(prop, at, share, fell));
    let out = over * Mat4::from_translation(at) * slid * stood;
    Some((pos, out))
}

/// A part brought to the unit box `prop_stood` places, its pivot kept.
pub fn prop_fit(min: Vec3, max: Vec3) -> Mat4 {
    Mat4::from_scale((max - min).max(Vec3::splat(0.01)).recip())
}

/// At a spot, loose or afloat (ADR 0105), and any staged for a picture.
pub fn bonuses(
    current: &Snapshot,
    staged: &[(i32, i32)],
    kinds: &[Arc<BonusKind>],
    spots: &[ShipBonusSpot],
) -> Vec<Option<BonusPlace>> {
    let at_spot = |spot: i32| {
        usize::try_from(spot)
            .ok()
            .and_then(|spot| spots.get(spot))
            .map(|spot| spot.point)
    };
    let mut lying: Vec<(i32, Option<SimVec3>, i32)> = match current.get("bonuses") {
        Some(_) => field(current, "bonuses")
            .as_records()
            .iter()
            .map(|entry| {
                let spot = field(entry, "spot").as_i32();
                let at = if spot >= 0 {
                    at_spot(spot)
                } else {
                    Some(field(entry, "pos").as_vec3())
                };
                let piece = entry.get("piece").map_or(-1, |piece| piece.as_i32());
                (field(entry, "kind").as_i32(), at, piece)
            })
            .collect(),
        None => Vec::new(),
    };
    lying.extend(staged.iter().map(|&(kind, spot)| (kind, at_spot(spot), -1)));
    lying
        .into_iter()
        .map(|(kind_at, point, piece)| {
            let point = point?;
            if kind_at < 0 || kind_at as usize >= kinds.len() {
                return None;
            }

            let kind = &kinds[kind_at as usize];
            Some(BonusPlace {
                kind: kind_at as usize,
                piece,
                foot: point,
                middle: point + SimVec3::new(0.0, kind.height * 0.5, 0.0),
                radius: kind.radius as f32,
                height: kind.height as f32,
                mark: Vec4::new(
                    kind.mark.x as f32,
                    kind.mark.y as f32,
                    kind.mark.z as f32,
                    1.0,
                ),
                badge: point + SimVec3::new(0.0, kind.height + BADGE_LIFT, 0.0),
            })
        })
        .collect()
}

/// `tools/models/bonuses.py`; an icon no part has is drawn as a plain cylinder.
pub fn bonus_part(kind: &BonusKind) -> String {
    format!("bonus_{}", kind.icon)
}

/// The part's box as large as fits the kind's size unstretched, its bottom's middle on the foot.
pub fn bonus_fit(min: Vec3, max: Vec3, radius: f32, height: f32) -> Mat4 {
    let size = (max - min).max(Vec3::splat(1e-4));
    let across = 2.0 * radius;
    let scale = (across / size.x).min(across / size.z).min(height / size.y);
    let foot = Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5);
    Mat4::from_scale(Vec3::splat(scale)) * Mat4::from_translation(-foot)
}

/// A unit cylinder about its middle, stretched to the kind's size and stood on the foot.
pub fn cylinder_fit(radius: f32, height: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::new(radius, height, radius),
        Quat::IDENTITY,
        Vec3::new(0.0, height * 0.5, 0.0),
    )
}

/// Round its own z; each paint's triangles counter-clockwise seen from outside the tube.
pub fn ring_mesh(radius: f32, tube: f32) -> (Vec<Vec3>, Vec<Vec3>, [Vec<u32>; 2]) {
    let mut points = Vec::new();
    let mut normals = Vec::new();
    for around in 0..=RING_SEGMENTS {
        let turn = around as f32 * std::f32::consts::TAU / RING_SEGMENTS as f32;
        let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
        for about in 0..=TUBE_SEGMENTS {
            let roll = about as f32 * std::f32::consts::TAU / TUBE_SEGMENTS as f32;
            let normal = (out * roll.cos()) + (Vec3::Z * roll.sin());
            points.push((out * radius) + (normal * tube));
            normals.push(normal);
        }
    }

    let mut bands = [Vec::new(), Vec::new()];
    let row = (TUBE_SEGMENTS + 1) as u32;
    for around in 0..RING_SEGMENTS {
        let band = &mut bands[around * RING_BANDS / RING_SEGMENTS % 2];
        for about in 0..TUBE_SEGMENTS {
            let a = (around as u32 * row) + about as u32;
            let b = a + row;
            band.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }

    (points, normals, bands)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::snapshot_field::SnapValue;

    fn chair_at(pos: SimVec3, state: PropBody) -> (ShipProp, Snapshot) {
        let prop = ShipProp {
            kind: "dining_chair".to_owned(),
            pos: SimVec3::new(10.0, 4.0, -2.0),
            facing_deg: 90.0,
            radius: 0.5,
            height: 0.9,
            ..ShipProp::default()
        };
        let mut entry = Snapshot::new();
        entry.insert("state".into(), SnapValue::Int(state as i32));
        entry.insert("pos".into(), SnapValue::Vec3(pos));
        (prop, entry)
    }

    #[test]
    fn a_loose_chair_stands_its_box_where_it_is_and_faces_its_way() {
        let at = SimVec3::new(10.0, 4.0, -2.0);
        let (prop, entry) = chair_at(at, PropBody::Grounded);
        let (_, place) =
            prop_stood(&prop, -1.0, &entry, &entry, 0.5, f64::INFINITY).expect("stood");
        let fit = place * prop_fit(Vec3::new(-0.2, 0.0, -0.25), Vec3::new(0.2, 0.8, 0.25));
        let top = fit.transform_point3(Vec3::new(0.0, 0.8, 0.0));
        assert!((top - Vec3::new(10.0, 4.9, -2.0)).length() < 1e-4, "{top}");
        assert!(place.determinant() > 0.0, "unmirrored");
        let front = fit.transform_vector3(Vec3::Z).normalize();
        assert!(front.distance(Vec3::Z) < 1e-5, "facing 90 degrees: {front}");
    }

    #[test]
    fn a_fallen_chair_goes_over_the_way_it_fell_and_lies_on_her_floor() {
        let at = SimVec3::new(10.0, 4.0, -2.0);
        let (mut prop, mut entry) = chair_at(at, PropBody::Grounded);
        prop.radius = 0.25;
        entry.insert("tick".into(), SnapValue::Int(100));
        let upright = prop_stood(&prop, -1.0, &entry, &entry, 0.0, 100.0)
            .expect("stood")
            .1;
        // Fallen toward her x at tick 100, half a metre from where her data stood it.
        entry.insert("fell".into(), SnapValue::Int(1));
        entry.insert("fell_at".into(), SnapValue::Int(100));
        assert!(!settled(&entry, 100.0) && settled(&entry, 100.0 + FALLS_IN));
        let at_once = prop_stood(&prop, -1.0, &entry, &entry, 0.0, 100.0)
            .expect("stood")
            .1;
        assert!(
            at_once.abs_diff_eq(upright, 1e-5),
            "upright as it is struck"
        );
        let lies = prop_stood(&prop, -1.0, &entry, &entry, 0.0, f64::INFINITY)
            .expect("stood")
            .1;
        let (foot, top) = (
            lies.transform_point3(Vec3::ZERO),
            lies.transform_point3(Vec3::Y),
        );
        let way = crate::axes::point(SimVec3::new(1.0, 0.0, 0.0));
        assert!(
            ((top - foot) - way * 0.9).length() < 1e-4,
            "its top lies her x way: {top}"
        );
        let middle = (foot + top) * 0.5;
        let low = middle.y - 4.0;
        assert!(
            (low - prop.lying(0) as f32 * 0.5).abs() < 1e-4,
            "its middle half its lying height up"
        );
        assert!(
            (middle - Vec3::new(middle.x, 0.0, middle.z)).y > 0.0 && (middle.x - 10.0).abs() < 1e-4
        );
        let half = prop_stood(&prop, -1.0, &entry, &entry, 0.0, 100.0 + FALLS_IN * 0.7)
            .expect("stood")
            .1;
        let up = half.transform_vector3(Vec3::Y).normalize();
        assert!(up.y > 0.1 && up.y < 0.95, "part of the way over: {up}");
        let moved = furniture_moved(&prop, 1.0, &entry, &entry, 0.0, f64::INFINITY)
            .expect("stood")
            .1;
        let home = crate::axes::point(prop.pos);
        let head = moved.transform_point3(home + Vec3::Y * 0.9) - moved.transform_point3(home);
        assert!(
            (head - way * 0.9).length() < 1e-4,
            "her furniture lies the same way: {head}"
        );
    }

    #[test]
    fn a_slid_prop_turns_by_its_hand_and_one_lost_or_held_is_not_stood() {
        let at = SimVec3::new(12.0, 4.0, -2.0);
        let (prop, slid) = chair_at(at, PropBody::Grounded);
        let faces = |hand: f64| {
            let (_, place) =
                prop_stood(&prop, hand, &slid, &slid, 0.0, f64::INFINITY).expect("stood");
            let front = place.transform_vector3(Vec3::Z);
            front.z.atan2(front.x) - std::f32::consts::FRAC_PI_2
        };
        assert!((faces(-1.0) - 0.6).abs() < 1e-4 && (faces(1.0) + 0.6).abs() < 1e-4);
        let (_, moved) =
            furniture_moved(&prop, 1.0, &slid, &slid, 0.0, f64::INFINITY).expect("stood");
        let front = moved.transform_vector3(Vec3::Z);
        let round = front.z.atan2(front.x) - std::f32::consts::FRAC_PI_2;
        assert!(round < 0.0, "furniture goes round the same way: {round}");
        for state in [PropBody::Lost, PropBody::Held, PropBody::Hung] {
            let (prop, entry) = chair_at(at, state);
            assert!(prop_stood(&prop, -1.0, &entry, &entry, 0.0, f64::INFINITY).is_none());
        }
        let (prop, afloat) = chair_at(at, PropBody::Floating);
        let (_, place) =
            prop_stood(&prop, -1.0, &afloat, &afloat, 0.0, f64::INFINITY).expect("stood");
        let up = place.transform_vector3(Vec3::Y).normalize();
        assert!(up.y < 0.95 && up.y > 0.8, "afloat it leans: {up}");

        // Fallen, it lies afloat as its box does (ADR 0307), and furniture with it.
        let (mut prop, mut lying) = chair_at(at, PropBody::Floating);
        prop.radius = 0.25;
        lying.insert("fell".into(), SnapValue::Int(1));
        lying.insert("fell_at".into(), SnapValue::Int(100));
        for placed in [prop_stood, furniture_moved] {
            let (_, place) = placed(&prop, 1.0, &lying, &lying, 0.0, f64::INFINITY).expect("stood");
            let up = place.transform_vector3(Vec3::Y).normalize();
            assert!(up.y.abs() < 1e-4, "afloat it lies: {up}");
        }
    }

    #[test]
    fn loose_furniture_leans_the_way_it_slides_and_stands_upright_at_rest() {
        let at = SimVec3::new(12.0, 4.0, -2.0);
        let up_of = |state: PropBody, speed: f64| {
            let (prop, mut entry) = chair_at(at, state);
            entry.insert("vel".into(), SnapValue::Vec3(SimVec3::new(speed, 0.0, 0.0)));
            let (_, moved) =
                furniture_moved(&prop, 1.0, &entry, &entry, 0.5, f64::INFINITY).expect("stood");
            if state == PropBody::Grounded {
                let foot = moved.transform_point3(crate::axes::point(prop.pos));
                assert!(
                    foot.distance(crate::axes::point(at)) < 1e-4,
                    "its foot where it is"
                );
            }
            moved.transform_vector3(Vec3::Y)
        };
        assert!(
            up_of(PropBody::Grounded, 0.0).distance(Vec3::Y) < 1e-6,
            "at rest"
        );
        assert!(
            up_of(PropBody::Grounded, 0.15).distance(Vec3::Y) < 1e-6,
            "crept by her list"
        );
        let pushed = up_of(PropBody::Grounded, 2.0);
        assert!(
            (pushed.x - 0.054f32.sin()).abs() < 1e-4 && pushed.z.abs() < 1e-6,
            "{pushed}"
        );
        let thrown = up_of(PropBody::Grounded, 9.0);
        assert!(
            (thrown.x - 0.07f32.sin()).abs() < 1e-4,
            "no further: {thrown}"
        );
        let afloat = up_of(PropBody::Floating, 2.0);
        assert!(
            afloat.distance(up_of(PropBody::Floating, 0.0)) < 1e-6,
            "afloat as it was"
        );
    }

    #[test]
    fn furniture_turns_as_far_as_its_corners_keep_by_its_box() {
        let turned = |half: SimVec2, slid: f64| {
            let (mut prop, mut entry) = chair_at(SimVec3::ZERO, PropBody::Grounded);
            (prop.half, prop.radius) = (half, 0.05);
            let at = prop.pos + SimVec3::new(slid, 0.0, 0.0);
            entry.insert("pos".into(), SnapValue::Vec3(at));
            let (_, moved) =
                furniture_moved(&prop, 1.0, &entry, &entry, 0.0, f64::INFINITY).expect("stood");
            let front = moved.transform_vector3(Vec3::X);
            f64::from(front.z.atan2(front.x).abs())
        };
        let (chair, table) = (SimVec2::new(0.2, 0.2), SimVec2::new(0.8, 0.35));
        assert!(turned(chair, 0.0) < 1e-6, "where her data stood it");
        assert!((turned(chair, 3.0) - 0.9).abs() < 1e-4, "a chair any way");
        assert!((turned(table, 0.2) - 0.06).abs() < 1e-4);
        let most = turned(table, 3.0);
        assert!((0.1..0.2).contains(&most), "a table a little: {most}");
        let out = table.y * most.cos() + table.x * most.sin() - table.y;
        assert!((out - POKES_OUT).abs() < 1e-4, "{out}");
        assert_eq!(most_turned(SimVec2::ZERO), f64::INFINITY, "a barrel");
    }

    #[test]
    fn a_crate_leans_the_way_it_slides_as_furniture_does() {
        let up_of = |speed: f64| {
            let (prop, mut entry) = chair_at(SimVec3::new(12.0, 4.0, -2.0), PropBody::Grounded);
            entry.insert("vel".into(), SnapValue::Vec3(SimVec3::new(speed, 0.0, 0.0)));
            let (_, place) =
                prop_stood(&prop, -1.0, &entry, &entry, 0.5, f64::INFINITY).expect("stood");
            place.transform_vector3(Vec3::Y).normalize()
        };
        assert!(up_of(0.0).distance(Vec3::Y) < 1e-6, "at rest");
        assert!((up_of(2.0).x - 0.054f32.sin()).abs() < 1e-4);
    }

    #[test]
    fn a_rings_faces_look_out_of_its_tube_in_two_paints() {
        let (points, normals, bands) = ring_mesh(0.3, 0.06);
        assert_eq!(points.len(), (RING_SEGMENTS + 1) * (TUBE_SEGMENTS + 1));
        assert_eq!(bands[0].len(), bands[1].len(), "quartered evenly");
        for band in &bands {
            for triangle in band.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|corner| points[triangle[corner] as usize]);
                let normal = normals[triangle[0] as usize];
                assert!(
                    (b - a).cross(c - a).dot(normal) > 0.0,
                    "facing out of the tube"
                );
            }
        }
    }

    #[test]
    fn a_ring_faces_the_way_it_looks() {
        let hung = RingPlace {
            prop: 0,
            middle: SimVec3::ZERO,
            facing: SimVec3::new(0.0, 0.0, 1.0),
            up: SimVec3::UP,
            hang: Hang::Along,
            holder: None,
        };
        assert!((hung.turn() * Vec3::Z - Vec3::Z).length() < 1e-5);
        assert!((hung.turn() * Vec3::Y - Vec3::Y).length() < 1e-5, "upright");
        let lying = RingPlace {
            facing: SimVec3::UP,
            ..hung
        };
        assert!(
            (lying.turn() * Vec3::Z - Vec3::Y).length() < 1e-5,
            "flat on the deck"
        );
    }

    #[test]
    fn an_own_ring_keeps_its_place_in_the_view_as_she_lists_and_as_the_eye_ducks() {
        let from_the_eye = |list: f32, height: f32| {
            let piece = Mat4::from_rotation_x(list);
            let feet = SimVec3::new(3.0, 0.0, 1.0);
            let eye = piece.transform_point3(crate::axes::point(feet)) + Vec3::Y * height;
            let looking = Vec3::new(1.0, -0.4, 0.2);
            let own = Own::of(0, piece, eye, looking).expect("no look straight down");
            let middle = piece.transform_point3(crate::axes::point(own.held(feet)));
            let ring = RingPlace {
                prop: 0,
                middle: own.held(feet),
                facing: own.ahead,
                up: own.up,
                hang: Hang::Along,
                holder: Some(0),
            };
            let up = piece.to_scale_rotation_translation().1 * ring.turn() * Vec3::Y;
            assert!(up.distance(Vec3::Y) < 1e-4, "upright by the horizon: {up}");
            middle - eye
        };
        let level = from_the_eye(0.0, 1.6);
        assert!((level.y + 0.48).abs() < 1e-4 && level.length() < 0.6);
        for list in [-0.6, 0.3, 0.45] {
            assert!(from_the_eye(list, 1.6).distance(level) < 1e-4);
        }
        assert!(from_the_eye(0.0, 1.1).distance(level) < 1e-4, "ducked");
        assert!(from_the_eye(0.0, 0.6).y > -0.23, "over her floor");
    }

    #[test]
    fn a_ring_at_the_eye_fills_its_view_and_one_an_arm_away_does_not() {
        let at = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let from = |x: f32, z: f32| fills_view(Vec3::new(1.0 + x, 2.0, 3.0 + z), at, 0.255);
        assert!(from(0.0, 0.1), "through its middle");
        assert!(from(0.3, 0.2));
        assert!(!from(0.0, 0.5) && !from(0.7, 0.0));
    }

    #[test]
    fn a_ring_lies_on_the_water_before_a_swimmer_and_stands_before_a_runner() {
        let ahead = SimVec3::new(1.0, 0.0, 0.0);
        let (stood, upright) = before_a_chest(ahead, 0.0, true);
        assert_eq!((stood, upright), before_a_chest(ahead, 0.0, false));
        let (_, running) = before_a_chest(ahead, RUN, false);
        assert_eq!(running, ahead);
        let (swum, lying) = before_a_chest(ahead, 2.2, true);
        assert!(lying.y > 0.8 && lying.x > 0.0, "{lying:?}");
        assert!(lying.y < 0.9, "or `turn` takes another up: {lying:?}");
        assert!(swum.x > stood.x + 0.3 && swum.y > stood.y, "{swum:?}");
    }

    #[test]
    fn a_bonus_stands_on_its_spot_with_its_badge_over_it() {
        let kind = Arc::new(BonusKind {
            radius: 0.2,
            height: 0.6,
            ..BonusKind::default()
        });
        let spots = [ShipBonusSpot {
            point: SimVec3::new(1.0, 0.5, 0.0),
            ..ShipBonusSpot::default()
        }];
        let placed = bonuses(&Snapshot::new(), &[(0, 0), (3, 0)], &[kind], &spots);
        let first = placed[0].as_ref().expect("a bonus of a kind she has");
        assert_eq!(first.foot, SimVec3::new(1.0, 0.5, 0.0));
        assert!((first.middle.y - 0.8).abs() < 1e-9);
        assert!((first.badge.y - (0.5 + 0.6 + BADGE_LIFT)).abs() < 1e-9);
        assert!(placed[1].is_none(), "a kind she has not");
    }

    #[test]
    fn a_bonus_model_fits_its_kind_unstretched_on_its_foot() {
        let (min, max) = (Vec3::new(0.1, -0.05, -0.05), Vec3::new(0.5, 0.15, 0.15));
        let fit = bonus_fit(min, max, 0.15, 0.3);
        let (lo, hi) = (fit.transform_point3(min), fit.transform_point3(max));
        assert!(
            (hi.x - lo.x - 0.3).abs() < 1e-6,
            "as wide as the kind: {lo} {hi}"
        );
        assert!(
            (hi.y - lo.y - 0.15).abs() < 1e-6,
            "its height kept to its width"
        );
        assert!(lo.y.abs() < 1e-6, "on the deck");
        assert!(
            (lo.x + hi.x).abs() < 1e-6 && (lo.z + hi.z).abs() < 1e-6,
            "over its foot"
        );

        let tall = cylinder_fit(0.15, 0.3);
        assert!(tall
            .transform_point3(Vec3::new(1.0, -0.5, 0.0))
            .abs_diff_eq(Vec3::new(0.15, 0.0, 0.0), 1e-6));
        assert!(tall
            .transform_point3(Vec3::new(0.0, 0.5, 0.0))
            .abs_diff_eq(Vec3::new(0.0, 0.3, 0.0), 1e-6));
    }

    #[test]
    fn a_kind_is_drawn_as_the_part_of_its_icon() {
        let kind = BonusKind {
            icon: "anchor".into(),
            ..BonusKind::default()
        };
        assert_eq!(bonus_part(&kind), "bonus_anchor");
    }
}
