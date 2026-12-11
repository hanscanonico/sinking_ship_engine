//! Her lifebuoys and the bonuses aboard, placed from two snapshots in her ship space: a ring
//! hung, held, lying or hidden once lost; a bonus its kind's model with its badge. Once she
//! parts each hangs under its piece; inside a cell it is drawn indoors. It decides nothing.

use crate::ship_drawing;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use sim::bonus_kind::BonusKind;
use sim::brawl_rules::BrawlRules;
use sim::match_state::MatchState;
use sim::prop_state::PropBody;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, Snapshot};
use sim::vec3::Vec3 as SimVec3;
use std::sync::Arc;

/// How high over its holder's feet a held ring's middle is carried, and how far ahead.
pub(crate) const HELD_HEIGHT: f64 = 1.05;
pub(crate) const HELD_AHEAD: f64 = 0.45;

/// How far under the cap rail a hung ring's top is, and how far outboard of the rail's line its
/// face is.
pub(crate) const UNDER_CAP: f64 = 0.03;
pub(crate) const HUNG_OUT: f64 = 0.035;

/// How many quarters a ring is painted in, alternating its two paints.
pub(crate) const RING_BANDS: usize = 4;

/// How bright a bonus's own light is, in nits for a mark of full white: enough to show in a dark
/// room in its kind's colour (at 40 it blew out to a white featureless cylinder).
pub const BONUS_GLOW: f32 = 5.0;

/// How far over a bonus's top its badge's middle floats, how wide the badge is, in metres, and
/// how many pixels a side its picture is.
pub(crate) const BADGE_LIFT: f64 = 0.3;
pub const BADGE_SIZE: f32 = 0.32;
pub const BADGE_PIXELS: u32 = 128;

/// How bright a badge shows on the screen, whatever the exposure, as a share of its picture.
pub const BADGE_BRIGHT: f32 = 0.9;

pub(crate) const RING_SEGMENTS: usize = 48;
pub(crate) const TUBE_SEGMENTS: usize = 12;

/// The piece of her a thing hangs under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hang {
    /// This piece's.
    Piece(i32),
    /// Whichever piece of her its point lies along (MatchView.PieceAlong).
    Along,
}

/// A lifebuoy as drawn: its prop's index in her layout, its middle in her ship space (the space
/// of the piece it hangs under), the way its face looks, and where it hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingPlace {
    pub prop: usize,
    pub middle: SimVec3,
    pub facing: SimVec3,
    pub hang: Hang,
}

impl RingPlace {
    /// The ring's turn: its own z (the ring mesh's axis) along its facing, Unity's
    /// LookRotation's up a flat ring's +z and an upright ring's +y.
    pub fn turn(&self) -> Quat {
        let normal = crate::axes::point(self.facing).normalize();
        let across = if normal.y.abs() > 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let x = across.cross(normal).normalize();
        let y = normal.cross(x);
        Quat::from_mat3(&Mat3::from_cols(x, y, normal))
    }
}

/// A bonus as drawn: its kind's index, the piece of her it lies on (-1 for one staged), its foot
/// (where it lies), its middle and size (radius, height), its colour and light (`kind.mark`,
/// times BONUS_GLOW in linear), and its badge's middle.
#[derive(Clone, Debug, PartialEq)]
pub struct BonusPlace {
    pub kind: usize,
    pub piece: i32,
    pub foot: SimVec3,
    pub middle: SimVec3,
    pub radius: f32,
    pub height: f32,
    pub mark: Vec4,
    pub badge: SimVec3,
}

/// Every lifebuoy of hers, a share of the way from one snapshot to the next: none for one lost
/// or past the snapshot's props. A held ring follows its holder's look: `local`'s yaw for the
/// local seat, the snapshots' facing eased for any other.
pub fn rings(
    layout: &ShipLayout,
    rules: &BrawlRules,
    previous: &Snapshot,
    current: &Snapshot,
    alpha: f64,
    local: Option<(i32, f64)>,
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
        let (middle, facing) = match state {
            Some(PropBody::Hung) => {
                let outward = layout.railing_outward(prop.railing);
                let facing = SimVec3::new(outward.x, 0.0, outward.y);
                let thickness = ship_drawing::RAIL_THICKNESS as f64;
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
                        let feet = field(&holder_then, "pos")
                            .as_vec3()
                            .lerp(field(&holder_now, "pos").as_vec3(), alpha);
                        let from = field(&holder_then, "facing").as_f64();
                        let yaw = match local {
                            Some((seat, yaw)) if seat == holder => yaw,
                            _ => {
                                from + (SimMath::angle_difference(
                                    from,
                                    field(&holder_now, "facing").as_f64(),
                                ) * alpha)
                            }
                        };
                        let facing = SimVec3::new(yaw.cos(), 0.0, yaw.sin());
                        (
                            feet + SimVec3::new(0.0, HELD_HEIGHT, 0.0) + (facing * HELD_AHEAD),
                            facing,
                        )
                    }
                }
            }
            _ => (pos + SimVec3::new(0.0, prop.height, 0.0), SimVec3::UP),
        };

        placed.push(Some(RingPlace {
            prop: index,
            middle,
            facing,
            hang,
        }));
    }

    placed
}

/// Every bonus a snapshot has — at a spot, loose or afloat (ADR 0105) — and any staged (a
/// picture's: a kind at a spot of hers), where it lies, its badge over it: none for one of a kind
/// or at a spot she has not.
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

/// The part of the model kit a kind of bonus is drawn as: `bonus_` and its icon
/// (`tools/models/bonuses.py`). A kind whose icon no part has is drawn as a plain cylinder.
pub fn bonus_part(kind: &BonusKind) -> String {
    format!("bonus_{}", kind.icon)
}

/// Where a bonus's model stands from its foot, in her axes: the part's box (`min`, `max`, in
/// its own space, +Y up) as large as fits in the kind's size unstretched (its radius either
/// side, its height up), its bottom's middle on the foot.
pub fn bonus_fit(min: Vec3, max: Vec3, radius: f32, height: f32) -> Mat4 {
    let size = (max - min).max(Vec3::splat(1e-4));
    let across = 2.0 * radius;
    let scale = (across / size.x).min(across / size.z).min(height / size.y);
    let foot = Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5);
    Mat4::from_scale(Vec3::splat(scale)) * Mat4::from_translation(-foot)
}

/// Where a kind no model draws stands from its foot: a cylinder a unit round and high about
/// its middle, stretched to the kind's size and stood on the foot.
pub fn cylinder_fit(radius: f32, height: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::new(radius, height, radius),
        Quat::IDENTITY,
        Vec3::new(0.0, height * 0.5, 0.0),
    )
}

/// A ring round its own z, its middle at the origin: a tube of a radius about a circle of
/// another, in RING_BANDS quarters that alternate between two sets of triangles. Points,
/// normals, and each paint's triangles, counter-clockwise seen from outside the tube.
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
            hang: Hang::Along,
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
        // A model twice as wide as deep and off its pivot, in a kind 0.3 round and 0.3 high.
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
