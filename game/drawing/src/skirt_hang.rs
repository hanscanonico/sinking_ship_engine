//! A skirt hung from her hips as cloth hangs, its bones from tools/figures/dress.py.

use glam::{Quat, Vec3};

/// skirt_00 at her front, round her to skirt_07.
pub const PREFIX: &str = "skirt_";

/// The bone at each one's hem, where its rest is read from.
pub const HEM: &str = "_hem";

/// Metres past a leg: its half-width and the cloth's ease.
pub const CLEAR: f32 = 0.07;

/// Metres the hem's middle goes from under her hips after her legs.
pub(crate) const MOVE: f32 = 0.35;

/// Metres further out than at rest a leg can push its hem: a narrow skirt is no bell.
pub const SPREAD: f32 = 0.25;

/// In the sea, the cloth lifted off her legs.
pub(crate) const WIDER: f32 = 1.3;

/// At rest under her posed legs, world space.
pub struct Posed<'a> {
    /// The first skirt bone: the middle of her hips the skirt turns about.
    pub origin: Vec3,
    pub hems: &'a [Vec3],
    /// The left's thigh, calf and foot, then the right's.
    pub legs: [Vec3; 6],
    /// The first bone's world scale up it.
    pub scale: f32,
}

/// World-space turns to put before each bone's world rotation: down her legs afloat.
pub fn hang(posed: &Posed, afloat: bool) -> Vec<Quat> {
    let legs = &posed.legs;
    let hips = (legs[0] + legs[3]) * 0.5;
    let mut down = Vec3::NEG_Y;
    if afloat {
        let feet = ((legs[2] + legs[5]) * 0.5) - hips;
        if feet.length_squared() > 1e-6 {
            down = feet.normalize();
        }
    }

    let origin = posed.origin;
    let from: Vec<Vec3> = posed.hems.iter().map(|&hem| hem - origin).collect();
    let mut axis: Vec3 = from.iter().copied().sum();
    axis = if axis.length_squared() > 1e-8 {
        axis.normalize()
    } else {
        down
    };
    let level = Quat::from_rotation_arc(axis, down);
    let count = from.len().max(1) as f32;
    let length: f32 = from.iter().map(|f| f.dot(axis)).sum();
    let scale = posed.scale;
    let length = (length / count).max(0.3 * scale);
    let left = at_hem(legs, 0, origin, down, length);
    let right = at_hem(legs, 3, origin, down, length);
    let middle = ((left + right) * 0.5).clamp_length_max(MOVE * scale);
    from.iter()
        .map(|&from| {
            let round = level * (from - (axis * from.dot(axis)));
            let outward = round.normalize_or_zero();
            let radius = round.length() * if afloat { WIDER } else { 1.0 };
            let mut reach = radius;
            for leg in [left, right] {
                let past = (leg - middle).dot(outward) + (CLEAR * scale);
                reach = reach.max(past.min(radius + (SPREAD * scale)));
            }
            // A foot over her hem, kicked up behind: the cloth opened as far as goes round it there.
            let calves = calf_points(legs[1], legs[2]).chain(calf_points(legs[4], legs[5]));
            for (point, round) in calves.filter(|_| !afloat) {
                let at = point - origin;
                let share = at.dot(down) / length;
                let off = at - down * at.dot(down) - middle * share;
                if (0.2..1.0).contains(&share) && off.dot(outward) > off.length() * BESIDE {
                    let past = off.length() / BETWEEN + (round - HIPS) * scale;
                    let hem = HIPS * scale + past / share;
                    reach = reach.max(hem.min(radius + (SPREAD * scale)));
                }
            }

            let flat = (down * length) + middle + (outward * reach);
            turn(from, flat)
        })
        .collect()
}

/// Metres about an ankle its boot takes up, and about a calf its shaft, under the cloth.
pub(crate) const BOOT: f32 = 0.16;
pub(crate) const SHAFT: f32 = 0.13;

/// Halfway between two of the eight bones the cloth cuts the corner by so much (cos 22.5 degrees).
pub(crate) const BETWEEN: f32 = 0.924;

/// The cosine from a bone within which a leg is its to go round: its neighbours' too.
const BESIDE: f32 = 0.7;

/// Down a calf, each with how far round about it the boot takes up.
fn calf_points(knee: Vec3, ankle: Vec3) -> impl Iterator<Item = (Vec3, f32)> {
    [(0.35, SHAFT), (0.7, SHAFT), (1.0, BOOT)]
        .into_iter()
        .map(move |(share, round)| (knee.lerp(ankle, share), round))
}

/// Half her hips' width, metres: how wide the cloth is at their height.
pub(crate) const HIPS: f32 = 0.16;

const TUCKS: i32 = 12;

/// World-space turns of each thigh and calf, left then right, that keep her boots in the cloth.
pub fn tuck(posed: &Posed) -> [[Quat; 2]; 2] {
    let (origin, scale) = (posed.origin, posed.scale);
    let count = posed.hems.len().max(1) as f32;
    let hems = posed.hems.iter().map(|&hem| hem - origin);
    let middle = hems.clone().sum::<Vec3>() / count;
    let length = middle.length().max(0.3 * scale);
    let widest = hems.map(|hem| hem.distance(middle)).sum::<f32>() / count + SPREAD * scale;
    // Out of the cloth, spread as wide as it goes; never below her hem.
    let out = |(point, round): (Vec3, f32)| {
        let at = point - origin;
        let down = -at.y / length;
        let wide = HIPS * scale + (widest - HIPS * scale) * down.max(0.0);
        let across = Vec3::new(at.x, 0.0, at.z).length() / BETWEEN;
        down < 1.0 && across + round * scale > wide
    };
    [0, 3].map(|first| {
        let [hip, knee, ankle] = [0, 1, 2].map(|joint| posed.legs[first + joint]);
        let (thigh, calf) = (knee - hip, ankle - knee);
        let (level, hung) = (turn(thigh, Vec3::NEG_Y), turn(calf, Vec3::NEG_Y));
        let share = |step: i32| step as f32 / TUCKS as f32;
        // Her calf let down first, then her thigh with it.
        let tried = (0..=2 * TUCKS).map(|step| {
            let raised = Quat::IDENTITY.slerp(level, share((step - TUCKS).max(0)));
            (raised, Quat::IDENTITY.slerp(hung, share(step.min(TUCKS))))
        });
        let mut last = (Quat::IDENTITY, Quat::IDENTITY);
        for (raised, lowered) in tried {
            last = (raised, lowered);
            let knee = hip + raised * thigh;
            if !calf_points(knee, knee + lowered * calf).any(out) {
                break;
            }
        }
        // The calf goes with the thigh: its own turn is what is left.
        [last.0, last.1 * last.0.inverse()]
    })
}

/// Unity's Quaternion.FromToRotation, none for a zero.
fn turn(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

/// Where the leg crosses the hem's height, else its lowest point: an offset across from the hips.
fn at_hem(legs: &[Vec3; 6], first: usize, origin: Vec3, down: Vec3, length: f32) -> Vec3 {
    let mut found = None;
    let mut lowest = legs[first];
    let mut deepest = f32::MIN;
    for joint in first..first + 3 {
        let point = legs[joint];
        let along = (point - origin).dot(down);
        if along > deepest {
            deepest = along;
            lowest = point;
        }

        if joint == first {
            continue;
        }

        let before = legs[joint - 1];
        let was = (before - origin).dot(down);
        if (was - length) * (along - length) <= 0.0 && (along - was).abs() > 1e-6 {
            found = Some(before.lerp(point, (length - was) / (along - was)));
        }
    }

    let offset = found.unwrap_or(lowest) - origin;
    offset - (down * offset.dot(down))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(low: f32) -> Vec<Vec3> {
        (0..8)
            .map(|at| {
                let angle = at as f32 * std::f32::consts::TAU / 8.0;
                Vec3::new(angle.cos() * 0.3, low, angle.sin() * 0.3)
            })
            .collect()
    }

    #[test]
    fn a_foot_kicked_up_behind_is_held_in_by_the_cloth_and_one_stood_on_is_let_be() {
        let hems = ring(-0.85);
        let (hip, knee) = (Vec3::new(0.0, 0.0, -0.1), Vec3::new(-0.1, -0.44, -0.1));
        let kicked = knee + Vec3::new(-0.44, 0.05, 0.0);
        let stood = Vec3::new(0.0, 0.0, 0.2);
        let legs = [
            hip,
            knee,
            kicked,
            hip + stood,
            Vec3::new(0.02, -0.45, 0.1),
            Vec3::new(0.0, -0.9, 0.1),
        ];
        let posed = Posed {
            origin: Vec3::ZERO,
            hems: &hems,
            legs,
            scale: 1.0,
        };
        let [[thigh, calf], other] = tuck(&posed);
        assert_eq!(other, [Quat::IDENTITY; 2], "stood on, under her hem");
        let ankle = hip + thigh * (knee - hip) + calf * thigh * (kicked - knee);
        let was = Vec3::new(kicked.x, 0.0, kicked.z).length();
        let is = Vec3::new(ankle.x, 0.0, ankle.z).length();
        assert!(ankle.y < kicked.y - 0.05 && is < was, "let down: {ankle}");
        let still = Posed {
            legs: [legs[3], legs[4], legs[5], legs[3], legs[4], legs[5]],
            ..posed
        };
        assert_eq!(tuck(&still), [[Quat::IDENTITY; 2]; 2]);
    }

    #[test]
    fn a_skirt_at_rest_under_still_legs_is_not_turned() {
        let hems = ring(-0.5);
        let legs = [
            Vec3::new(0.0, 0.0, -0.1),
            Vec3::new(0.0, -0.45, -0.1),
            Vec3::new(0.0, -0.9, -0.1),
            Vec3::new(0.0, 0.0, 0.1),
            Vec3::new(0.0, -0.45, 0.1),
            Vec3::new(0.0, -0.9, 0.1),
        ];
        let turns = hang(
            &Posed {
                origin: Vec3::ZERO,
                hems: &hems,
                legs,
                scale: 1.0,
            },
            false,
        );
        assert_eq!(turns.len(), 8);
        for turn in turns {
            assert!(turn.angle_between(Quat::IDENTITY) < 1e-3, "{turn:?}");
        }
    }
}
