//! What bodies shade of a lamp, worked out from their limbs: no kept shadow holds them (ADR 0379).

use glam::Vec3;

pub const BODY_LIMBS: usize = 6;
/// Shading a frame, the nearest to the eye first.
pub const MAX_BODIES: usize = 16;
/// Metres from the eye past which a body shades no lamp.
const REACH: f32 = 25.0;

/// Round about a line, in the world, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limb {
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyShape {
    pub limbs: [Limb; BODY_LIMBS],
}

/// `lights.wgsl` reads each as a shadow slot: a body's ball and hull, then its limbs.
pub(crate) const BODY_SLOTS: usize = 1 + BODY_LIMBS;

/// A limb's: its two ends with its radius, and a row unused.
pub(crate) type Row = [[f32; 4]; 3];

impl BodyShape {
    /// The middle and radius of a ball holding every limb.
    fn ball(&self) -> (Vec3, f32) {
        let ends = || self.limbs.iter().flat_map(|limb| [limb.from, limb.to]);
        let low = ends().fold(Vec3::INFINITY, Vec3::min);
        let high = ends().fold(Vec3::NEG_INFINITY, Vec3::max);
        let middle = (low + high) * 0.5;
        let reach =
            |limb: &Limb| limb.radius + limb.from.distance(middle).max(limb.to.distance(middle));
        (middle, self.limbs.iter().map(reach).fold(0.0, f32::max))
    }

    /// The closer hold: every limb within a radius of one line, along its longest way.
    fn hull(&self) -> Limb {
        let ends = || self.limbs.iter().flat_map(|limb| [limb.from, limb.to]);
        let from = self.limbs[0].to;
        let far = ends().fold(from, |far, end| {
            match end.distance_squared(from) > far.distance_squared(from) {
                true => end,
                false => far,
            }
        });
        let way = (far - from).normalize_or(Vec3::Y);
        let along = |end: Vec3| (end - from).dot(way);
        let (low, high) = ends().map(along).fold((0.0f32, 0.0f32), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        let off = |end: Vec3| (end - from).reject_from_normalized(way).length();
        let out = |limb: &Limb| limb.radius + off(limb.from).max(off(limb.to));
        Limb {
            from: from + way * low,
            to: from + way * high,
            radius: self.limbs.iter().map(out).fold(0.0, f32::max),
        }
    }
}

/// The rows of those nearest `eye`, `BODY_SLOTS` a body.
pub(crate) fn rows(bodies: &[BodyShape], eye: Vec3) -> Vec<Row> {
    let mut near: Vec<(f32, usize, (Vec3, f32))> = bodies
        .iter()
        .enumerate()
        .map(|(at, body)| (at, body.ball()))
        .filter(|(_, (middle, radius))| middle.is_finite() && radius.is_finite())
        .map(|(at, ball)| (ball.0.distance(eye), at, ball))
        .filter(|(away, ..)| *away < REACH)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let row = |a: Vec3, b: Vec3, radius: f32| {
        [a.extend(radius).into(), b.extend(radius).into(), [0.0; 4]]
    };
    let mut rows = Vec::with_capacity(near.len().min(MAX_BODIES) * BODY_SLOTS);
    for &(_, at, (middle, radius)) in near.iter().take(MAX_BODIES) {
        let hull = bodies[at].hull();
        rows.push([
            middle.extend(radius).into(),
            hull.from.extend(hull.radius).into(),
            hull.to.extend(0.0).into(),
        ]);
        rows.extend((bodies[at].limbs.iter()).map(|limb| row(limb.from, limb.to, limb.radius)));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(at: Vec3) -> BodyShape {
        let limb = |low: f32, high: f32, radius: f32| Limb {
            from: at + Vec3::Y * low,
            to: at + Vec3::Y * high,
            radius,
        };
        let mut limbs = [limb(0.1, 0.9, 0.1); BODY_LIMBS];
        limbs[0] = limb(1.6, 1.7, 0.1);
        BodyShape { limbs }
    }

    #[test]
    fn a_bodys_ball_holds_its_limbs_and_its_rows_follow_it() {
        let body = standing(Vec3::X);
        let (middle, radius) = body.ball();
        for limb in body.limbs {
            for end in [limb.from, limb.to] {
                assert!(end.distance(middle) + limb.radius <= radius + 1e-5);
            }
        }
        let mut leaning = body;
        leaning.limbs[2].to += Vec3::new(0.5, 0.3, 0.1);
        let hull = leaning.hull();
        let line = hull.to - hull.from;
        for limb in leaning.limbs {
            for end in [limb.from, limb.to] {
                let share = (end - hull.from).dot(line) / line.length_squared();
                let nearest = hull.from + line * share.clamp(0.0, 1.0);
                assert!(end.distance(nearest) + limb.radius <= hull.radius + 1e-4);
            }
        }
        let straight = body.hull();
        assert!(straight.radius < 0.11, "close about one who stands");
        let rows = rows(&[body], Vec3::ZERO);
        assert_eq!(rows.len(), BODY_SLOTS);
        assert_eq!(rows[0][1][3], straight.radius);
        assert_eq!(rows[0][0], [middle.x, middle.y, middle.z, radius]);
        assert_eq!(rows[1][0][3], 0.1);
        assert!((rows[1][1][1] - 1.7).abs() < 1e-6, "its head's top");
    }

    #[test]
    fn the_nearest_bodies_shade_and_none_from_afar() {
        let bodies: Vec<BodyShape> = (0..40)
            .rev()
            .map(|at| standing(Vec3::X * at as f32))
            .collect();
        let near = rows(&bodies, Vec3::ZERO);
        assert_eq!(near.len(), MAX_BODIES * BODY_SLOTS);
        for (at, body) in near.chunks(BODY_SLOTS).enumerate() {
            assert_eq!(body[0][0][0], at as f32, "nearest first");
        }
        assert!(rows(&[standing(Vec3::X * 40.0)], Vec3::ZERO).is_empty());
        assert!(rows(&[standing(Vec3::NAN)], Vec3::ZERO).is_empty());
    }
}
