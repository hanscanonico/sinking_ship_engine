//! What a seat has its hands or its side to: a ring, a ladder, an edge, a wall.

use super::stands::Stand;
use crate::grasp::{Reach, Toward};
use crate::match_loop::{Between, Seen};
use crate::view;
use drawing::first_person_arms::{HeldRing, Wall};
use glam::Vec3;
use sim::her_side::HerSide;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::{Contact, ObstacleBody, Surfaces};

/// What a climber goes up by and over.
#[derive(Clone, Debug)]
pub struct Climbs {
    /// In the world.
    pub(super) hands: [Reach; 2],
    /// The top of what it goes over, and its way over it, in its piece's space.
    pub(super) over: Vec3,
    pub(super) ahead: Vec3,
}

/// Metres over its feet a wall must rise to be met by hands, and past its body it is felt.
const CHEST: f64 = 1.3;
const FELT: f64 = 0.15;
/// The share of its stick, or of a swimmer's look, that must be into a wall for hands on it.
const PRESSED: f64 = 0.5;
/// Metres a second over which it is not stopped but going by, along a wall or round a doorpost.
const STOPPED: f64 = 0.8;

/// Metres a climb stands in from the foot of the ladder it is by: two radii and a railing's give.
const BY_LADDER: f64 = 0.9;
/// Metres her side may stand over the deck climbed to and still be what is climbed over.
const BULWARK: f64 = 1.2;

/// Climbing by no ladder, on her first piece: how high the edge stands over the floor climbed to.
pub(super) fn climbed_over(
    now: &Seen,
    surfaces: &Surfaces,
    seat: usize,
    is: &Snapshot,
) -> Option<f32> {
    let shown = &now.seats[seat];
    if field(is, "climb").as_i32() <= 0 || shown.piece != 0 || shown.up != 0 {
        return None;
    }
    let layout = surfaces.layout();
    let to = field(is, "climb_to").as_vec3();
    let stand = sim::Vec2::new(to.x, to.z);
    let by_ladder = layout.ladders.iter().any(|ladder| {
        let foot = sim::Geometry2D::get_closest_point_to_segment(stand, ladder.from, ladder.to);
        let deck = layout.platforms[ladder.platform as usize].height;
        foot.distance_to(stand) <= BY_LADDER && (deck - to.y).abs() < 0.1
    });
    if by_ladder {
        return None;
    }
    // Within her it is a ledge in a drowned room, no bulwark over it.
    let from_the_sea = !HerSide::holds(layout, shown.feet);
    let bulwark = HerSide::top(layout, shown.feet)
        .map(|top| top - to.y)
        .filter(|over| from_the_sea && (0.0..BULWARK).contains(over));
    Some(bulwark.unwrap_or(0.0) as f32)
}

/// Each seat's lifebuoy held, where `place_rings` draws it; `local`: whose eye, where, and ahead.
pub(super) fn carried(
    between: Between,
    surfaces: &Surfaces,
    local: Option<(usize, (Vec3, Vec3))>,
    borne: &[f32],
) -> Vec<(usize, HeldRing)> {
    let Between { then, now, alpha } = between;
    if then.snapshot.get("props").is_none() || now.snapshot.get("props").is_none() {
        return Vec::new();
    }
    let props = field(&now.snapshot, "props").as_records();
    let held = PropBody::Held as i32;
    if !(props.iter()).any(|prop| field(prop, "state").as_i32() == held) {
        return Vec::new();
    }
    let borne_up = |seat: usize| Vec3::Y * borne.get(seat).copied().unwrap_or(0.0);
    let own = local.and_then(|(seat, (eye, ahead))| {
        let (at, turn) = view::place(then, now, now.seats.get(seat)?.piece, alpha);
        drawing::loose_view::Own::of(seat, view::matrix(at, turn), eye - borne_up(seat), ahead)
    });
    let rings = drawing::loose_view::rings(
        surfaces.layout(),
        &now.rules,
        &then.snapshot,
        &now.snapshot,
        alpha,
        own,
    );
    let held = rings.into_iter().flatten().filter_map(|ring| {
        let seat = ring.holder.filter(|&seat| seat < now.seats.len())?;
        let (at, turn) = view::place(then, now, now.seats[seat].piece, alpha);
        let held = HeldRing {
            middle: (at + (turn * view::dvec(ring.middle))).as_vec3() + borne_up(seat),
            up: turn.as_quat() * (ring.turn() * Vec3::Y),
            facing: (turn * view::dvec(ring.facing)).as_vec3(),
        };
        Some((seat, held))
    });
    held.collect()
}

/// Metres from a held ring's middle to a palm on its outer edge.
pub(super) const RING_EDGE: f32 = 0.34;

/// A figure's hands on the ring it holds, left then right, one either side of it.
pub(super) fn on_ring(ring: &HeldRing) -> [Vec<Reach>; 2] {
    let right = ring.facing.cross(ring.up);
    // Lying on the water before a swimmer it faces up: the fingers still go ahead.
    let lies = ring.facing.y.clamp(0.0, 1.0);
    let ahead = ring.facing.lerp(-ring.up, lies);
    [-1.0, 1.0].map(|side| {
        let out = (right * side * 0.95) + (ring.up * 0.31);
        vec![Reach {
            to: Toward::Point(ring.middle + (out * RING_EDGE)),
            share: 1.0,
            ways: Some([ahead - (out * 0.3), -out]),
            shape: Some("Hang".into()),
            elbow: None,
        }]
    })
}

/// Seconds in which a climber's hands go from its stroke to their first hold.
pub(super) const HOLD_TAKEN: f32 = 0.12;
/// Metres a climber's hands are apart, and from its edge in to where it will stand: two radii.
const HANDS_APART: f32 = 0.36;
const EDGE_TO_STAND: f32 = 0.8;
/// Metres over its eye a climber's hands take hold at most, and over its feet that they let go by.
const TAKES_HOLD: f32 = 0.2;
const LETS_GO: f32 = 0.2;

/// In the world: a climber's hands on its ladder's rungs by turns, else on the edge it goes over.
pub(super) fn climbs_by(now: &Seen, surfaces: &Surfaces, stand: &Stand) -> Option<Climbs> {
    use drawing::axes::{point, to_sim};
    let shown = &now.seats[stand.seat];
    if field(&stand.entry, "climb").as_i32() <= 0 || shown.piece != 0 || shown.up != 0 {
        return None;
    }
    let to = field(&stand.entry, "climb_to").as_vec3();
    let (deck, eye) = (to.y as f32, stand.feet.y + drawing::eye::EYE_HEIGHT);
    let ladder = surfaces.ladder_to(to, &now.rules);
    let ahead = ladder.map_or(stand.stands * Vec3::X, |ladder| {
        let outward = surfaces.layout().ladder_outward(ladder);
        point(sim::Vec3::new(-outward.x, 0.0, -outward.y))
    });
    let right = ahead.cross(Vec3::Y);
    let edge = point(to) - (ahead * EDGE_TO_STAND);
    let from = to_sim(edge - (ahead * 0.5));
    let top = deck + surfaces.stands_over(from, to, &now.rules) as f32;
    // Let go once the edge is behind it.
    let short = (((edge - stand.feet).dot(ahead) + 0.35) / 0.3).clamp(0.0, 1.0);
    let hands = [(-0.5, 0.0), (0.5, 1.0)].map(|(side, odd): (f32, f32)| {
        let abreast = stand.feet + (right * side * HANDS_APART);
        let over = abreast + (ahead * (edge - abreast).dot(ahead));
        let y = top.min(eye + TAKES_HOLD);
        let (mut at, mut flat) = (over.with_y(y), 1.0 - ((top - y) / 0.15).min(1.0));
        if let Some(ladder) = ladder {
            let y = eye + drawing::arm_poses::rung_held(deck - eye, odd).0;
            let hangs = surfaces.layout().ladder_at(ladder, f64::from(y));
            let near = sim::Vec2::new(f64::from(abreast.x), f64::from(abreast.z));
            let on = sim::Geometry2D::get_closest_point_to_segment(near, hangs[0], hangs[1]);
            let rung = point(sim::Vec3::new(on.x, f64::from(y), on.y))
                - (ahead * drawing::ship_drawing::LADDER_THICKNESS);
            // From the rungs to what stands at its head, one hand after the other.
            let up = ((eye - top - (0.2 * odd)) / 0.25).clamp(0.0, 1.0);
            (at, flat) = (rung.lerp(over.with_y(top), up), up);
        }
        // Up her side, then palm down over the edge.
        let fingers = Vec3::Y.lerp(ahead, flat);
        let palm = ahead.lerp(Vec3::NEG_Y, flat);
        let turn = |way: Vec3| stand.piece.transform_vector3(way);
        Reach {
            to: Toward::Point(stand.piece.transform_point3(at)),
            share: short * ((at.y - stand.feet.y - LETS_GO) / 0.2).clamp(0.0, 1.0),
            ways: Some([turn(fingers), turn(palm)]),
            shape: ladder.map(|_| "Hang".to_owned()),
            elbow: None,
        }
    });
    Some(Climbs {
        hands,
        over: edge.with_y(top),
        ahead,
    })
}

/// Metres either side of an edge that a climber's feet are lifted over it, and the most they are.
const LIFTS_BY: f32 = 0.45;
const LIFTS_MOST: f32 = 0.6;
const SOLE_OVER: f32 = 0.1;

impl Climbs {
    /// An ankle's place, its foot lifted over the edge as it goes by.
    pub(super) fn lifted(&self, ankle: Vec3) -> Vec3 {
        let off = (ankle - self.over).dot(self.ahead).abs();
        let need = self.over.y + SOLE_OVER - ankle.y;
        if off >= LIFTS_BY || need <= 0.0 {
            return ankle;
        }
        let near = ((LIFTS_BY - off) / (LIFTS_BY * 0.6)).min(1.0);
        // Hung far under it, on the rungs still, a foot is not yet on its way over.
        let far = ((LIFTS_MOST * 1.5 - need) / (LIFTS_MOST * 0.5)).clamp(0.0, 1.0);
        ankle + (Vec3::Y * need.min(LIFTS_MOST) * near * far)
    }
}

/// The wall, shut door or her side that a seat walks or swims at, on her first piece.
pub(super) fn walked_at(
    between: Between,
    surfaces: &Surfaces,
    seat: usize,
    is: &Snapshot,
) -> Option<Wall> {
    let Between { then, now, alpha } = between;
    let shown = &now.seats[seat];
    let swims = shown.body == PlayerBody::Swimming;
    let on_her = (swims || shown.body == PlayerBody::Grounded) && shown.piece == 0 && shown.up == 0;
    if !on_her || shown.vel.length() > STOPPED {
        return None;
    }
    let stick = field(is, "last_input").as_ints();
    let most = f64::from(sim::input_frame::InputFrame::AXIS_MAX);
    let stick = sim::Vec2::new(f64::from(stick[0]) / most, f64::from(stick[1]) / most);
    // Treading water, or held there by a current, it keeps itself off the wall it looks at.
    let way = if swims && stick == sim::Vec2::ZERO {
        sim::Vec2::new(shown.facing.cos(), shown.facing.sin())
    } else {
        stick
    };
    let (feet, _) = view::seat_between(then, now, seat, alpha);
    let radius = now.rules.body_radius + FELT;
    let body = ObstacleBody {
        ship_point: sim::Vec3::new(feet.x, feet.y, feet.z),
        radius,
        body_height: now.rules.body_height,
        step: CHEST,
        except_prop: Surfaces::NONE,
        crawl_height: now.rules.crawl_height,
        crawl_reach: -1.0,
        there: true,
    };
    let into = |contact: &Contact| -contact.normal.dot(way);
    let mut met = surfaces.obstacle_contacts(&body, None);
    if swims {
        met.extend(surfaces.her_side(body.ship_point, radius, CHEST, body.body_height));
    }
    let met = met.iter().max_by(|a, b| into(a).total_cmp(&into(b)))?;
    let (_, turn) = view::place(then, now, shown.piece, alpha);
    (into(met) > PRESSED).then(|| Wall {
        toward: (turn * glam::DVec3::new(met.normal.x, 0.0, met.normal.y)).as_vec3(),
        away: (radius - met.depth) as f32,
    })
}
