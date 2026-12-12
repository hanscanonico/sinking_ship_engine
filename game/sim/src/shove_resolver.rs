//! Who a shove hits. It reads bodies as data, never the live seats, so a caller may hand it
//! positions from any moment (rewound for lag compensation) without the rule changing.

use crate::brawl_rules::BrawlRules;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A body a shove could land on, as of the moment being resolved.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub seat: i32,
    pub pos: Vec3,
    pub radius: f64,
    pub height: f64,
}

impl Candidate {
    pub fn new(body_seat: i32, body_pos: Vec3, body_radius: f64, body_height: f64) -> Self {
        Candidate {
            seat: body_seat,
            pos: body_pos,
            radius: body_radius,
            height: body_height,
        }
    }
}

/// A shove in its active window: who throws it, from where, and which way.
#[derive(Clone, Debug)]
pub struct Attempt {
    pub seat: i32,
    pub origin: Vec3,
    pub radius: f64,
    /// Unit vector in the ship plane (x, z).
    pub direction: Vec2,
    /// How much higher than a body's height over the shover's feet it reaches a target's feet:
    /// a swimmer's Undertow (ADR 0109); 0 for any other shove.
    pub reach_up: f64,
}

impl Attempt {
    pub fn new(
        shover_seat: i32,
        shover_pos: Vec3,
        shover_radius: f64,
        shove_direction: Vec2,
    ) -> Self {
        Attempt {
            seat: shover_seat,
            origin: shover_pos,
            radius: shover_radius,
            direction: shove_direction,
            reach_up: 0.0,
        }
    }

    /// The attempt reaching `up` metres higher over its feet (Undertow).
    pub fn reaching_up(mut self, up: f64) -> Self {
        self.reach_up = up;
        self
    }
}

/// C# `ShoveResolver.Hit`.
#[derive(Clone, Debug)]
pub struct Hit {
    pub shover: i32,
    pub target: i32,
    /// The shove's direction, which is where the target is sent.
    pub direction: Vec2,
}

impl Hit {
    pub fn new(shover_seat: i32, target_seat: i32, shove_direction: Vec2) -> Self {
        Hit {
            shover: shover_seat,
            target: target_seat,
            direction: shove_direction,
        }
    }
}

/// Who a shove hits. It reads bodies as data, never the live seats, so a caller may hand it
/// positions from any moment (rewound for lag compensation) without the rule changing.
pub struct ShoveResolver;

impl ShoveResolver {
    /// Every hit of every attempt, all against the same candidates: simultaneous shoves all land. Ordered by attempt, then by candidate. The surfaces are the ship's, and step the rules' step_height.
    pub fn resolve(
        attempts: &[Attempt],
        candidates: &[Candidate],
        reach: f64,
        cone_deg: f64,
        surfaces: &Surfaces,
        step: f64,
    ) -> Vec<Hit> {
        let mut hits = Vec::new();
        for attempt in attempts {
            for candidate in candidates {
                if candidate.seat == attempt.seat {
                    continue;
                }

                if Self::lands(attempt, candidate, reach, cone_deg, surfaces, step) {
                    hits.push(Hit::new(attempt.seat, candidate.seat, attempt.direction));
                }
            }
        }

        hits
    }

    /// True when a target is within reach beyond both bodies' edges, inside the half-angle coneDeg of the attempt's direction, level enough with the shover to touch, and no blocker stands between them.
    pub fn lands(
        attempt: &Attempt,
        target: &Candidate,
        reach: f64,
        cone_deg: f64,
        surfaces: &Surfaces,
        step: f64,
    ) -> bool {
        let Attempt {
            origin,
            radius,
            direction,
            reach_up,
            ..
        } = *attempt;
        let over = target.pos.y - origin.y;
        if over <= -target.height || over >= target.height + reach_up {
            return false;
        }

        let offset = Vec2::new(target.pos.x - origin.x, target.pos.z - origin.z);
        let gap = offset.length() - radius - target.radius;
        if gap > reach {
            return false;
        }

        if surfaces.blocked(origin, target.pos, target.height, step) {
            return false;
        }

        if offset.is_zero_approx() {
            return true;
        }

        SimMath::abs(direction.angle_to(offset)) <= SimMath::deg_to_rad(cone_deg)
    }

    /// The facing a shove starting now should take: toward the nearest candidate a shove could reach inside the half-angle coneDeg of a facing, or the facing unchanged when there is none. Ties go to the lower seat.
    pub fn autoaim(
        shover: &Candidate,
        facing: f64,
        candidates: &[Candidate],
        reach: f64,
        cone_deg: f64,
        surfaces: &Surfaces,
        step: f64,
    ) -> f64 {
        Self::autoaim_up(
            shover,
            0.0,
            facing,
            candidates,
            (reach, cone_deg),
            surfaces,
            step,
        )
    }

    /// Autoaim for a shove reaching `up` metres higher over its thrower's feet (Undertow); the
    /// reach and the cone as a pair.
    pub fn autoaim_up(
        shover: &Candidate,
        up: f64,
        facing: f64,
        candidates: &[Candidate],
        (reach, cone_deg): (f64, f64),
        surfaces: &Surfaces,
        step: f64,
    ) -> f64 {
        let direction = Vec2::from_angle(facing);
        let attempt =
            Attempt::new(shover.seat, shover.pos, shover.radius, direction).reaching_up(up);
        let mut best_gap = f64::INFINITY;
        let mut best_facing = facing;
        for candidate in candidates {
            if candidate.seat == shover.seat {
                continue;
            }

            if !Self::lands(&attempt, candidate, reach, cone_deg, surfaces, step) {
                continue;
            }

            let offset = Vec2::new(
                candidate.pos.x - shover.pos.x,
                candidate.pos.z - shover.pos.z,
            );
            if offset.is_zero_approx() {
                continue;
            }

            let gap = offset.length();
            if gap < best_gap {
                best_gap = gap;
                best_facing = offset.angle();
            }
        }

        best_facing
    }

    /// Whether a shove a seat threw now, in a snapshot, would land on anyone: bent and resolved as the sim does both, against the bodies the snapshot holds. The one answer the first-person crosshair asks.
    pub fn would_hit(
        snapshot: &Snapshot,
        seat: i32,
        rules: &Arc<BrawlRules>,
        surfaces: &Surfaces,
    ) -> bool {
        let mut candidates = Vec::new();
        let mut shover: Option<Candidate> = None;
        let mut facing = 0.0;
        let Some(SnapValue::Records(seats)) = snapshot.get("seats") else {
            panic!("a snapshot's seats are records");
        };
        for entry in seats.iter() {
            if matches!(entry.get("out"), Some(SnapValue::Bool(true))) {
                continue;
            }

            let Some(SnapValue::Vec3(pos)) = entry.get("pos") else {
                panic!("a seat's pos is a point");
            };
            let Some(SnapValue::Int(entry_seat)) = entry.get("seat") else {
                panic!("a seat's seat is an int");
            };
            let candidate = Candidate::new(
                *entry_seat,
                *pos,
                rules.body_radius,
                rules.height_at(surfaces, *pos),
            );
            candidates.push(candidate.clone());
            if *entry_seat == seat {
                shover = Some(candidate);
                let Some(SnapValue::Double(seat_facing)) = entry.get("facing") else {
                    panic!("a seat's facing is a number");
                };
                facing = *seat_facing;
            }
        }

        let Some(shover) = shover else {
            return false;
        };

        let bent = Self::autoaim(
            &shover,
            facing,
            &candidates,
            rules.shove_reach,
            rules.autoaim_cone_deg,
            surfaces,
            rules.step_height,
        );
        let attempts = [Attempt::new(
            seat,
            shover.pos,
            shover.radius,
            Vec2::from_angle(bent),
        )];
        let hits = Self::resolve(
            &attempts,
            &candidates,
            rules.shove_reach,
            rules.shove_cone_deg,
            surfaces,
            rules.step_height,
        );
        !hits.is_empty()
    }
}
