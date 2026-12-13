//! Her hull as the sea meets it, read off her track at the tick drawn alone (ADR 0048).

use crate::sinking::plan::Track;
use drawing::hull_shape::HullShape;
use glam::{DMat4, DQuat, DVec3, Mat4};
use shoal_render::{HullAfloat, HULL_PAST, HULL_STATIONS};
use sim::ship_layout::ShipLayout;
use sim::ticks::Ticks;

/// Seconds her motion through the water is taken over.
pub const MOTION_SPAN: f64 = 2.0;
/// Seconds, back as far as her plating takes to dry (`drawing::wetness::hull::DRY_SECONDS`).
pub const PAST_AGES: [f64; HULL_PAST] = [2.0, 5.0, 10.0, 20.0, 40.0, 70.0, 110.0, 150.0];
/// Shares of waterline to sheer her breadth is taken at (the widest), as she settles.
const UP_HER: [f64; 3] = [0.0, 0.25, 0.5];

/// Her waterline plan, in her ship space.
#[derive(Clone, Debug, Default)]
pub struct HullPlan {
    shape: Option<Shape>,
}

#[derive(Clone, Debug)]
struct Shape {
    aft: f32,
    fore: f32,
    half_breadth: [f32; HULL_STATIONS],
    sheer: [f32; HULL_STATIONS],
    keel: [f32; HULL_STATIONS],
}

impl HullPlan {
    pub fn of(layout: &ShipLayout) -> HullPlan {
        match &layout.structure {
            Some(structure) => HullPlan::of_shell(&HullShape::of(layout), structure.waterline_y),
            None => HullPlan::default(),
        }
    }

    pub fn of_shell(shell: &HullShape, waterline: f64) -> HullPlan {
        let (Some(&aft), Some(&fore)) = (shell.stations.first(), shell.stations.last()) else {
            return HullPlan::default();
        };
        if fore <= aft {
            return HullPlan::default();
        }
        let mut shape = Shape {
            aft: aft as f32,
            fore: fore as f32,
            half_breadth: [0.0; HULL_STATIONS],
            sheer: [0.0; HULL_STATIONS],
            keel: [0.0; HULL_STATIONS],
        };
        let spacing = (fore - aft) / (HULL_STATIONS - 1) as f64;
        for k in 0..HULL_STATIONS {
            let x = aft + spacing * k as f64;
            let (keel, sheer) = (shell.keel(x), shell.sheer(x));
            let (deepest, highest) = extremes_about(shell, x, spacing, (keel, sheer));
            let (keel, sheer) = match (keel.is_finite(), sheer.is_finite()) {
                (true, true) => (keel, sheer),
                _ => (waterline, waterline),
            };
            let mut wide = 0.0f64;
            for up in UP_HER {
                let y = waterline + (sheer - waterline).max(0.0) * up;
                for way in [1, -1] {
                    let b = shell.breadth(x, y, way).abs();
                    if b.is_finite() {
                        wide = wide.max(b);
                    }
                }
            }
            shape.half_breadth[k] = wide as f32;
            shape.sheer[k] = highest.unwrap_or(sheer) as f32;
            shape.keel[k] = deepest.unwrap_or(keel) as f32;
        }
        HullPlan { shape: Some(shape) }
    }

    /// Without a track she is still, with no past.
    pub fn afloat(&self, ship: Mat4, track: Option<(&Track, f64)>) -> Option<HullAfloat> {
        let shape = self.shape.as_ref()?;
        let mut afloat = HullAfloat {
            to_hull: ship.inverse(),
            aft: shape.aft,
            fore: shape.fore,
            half_breadth: shape.half_breadth,
            sheer: shape.sheer,
            keel: shape.keel,
            moved: Mat4::IDENTITY,
            span: MOTION_SPAN as f32,
            past: Vec::new(),
        };
        let Some((track, tick)) = track else {
            return Some(afloat);
        };
        let Some(now) = track.at(tick) else {
            return Some(afloat);
        };
        let back = matrix(now).inverse();
        // A point of hers now to where it stood `seconds` ago, the world's to the world's.
        let ago = |seconds: f64| -> Option<Mat4> {
            let then = track.at(tick - seconds * Ticks::RATE as f64)?;
            Some((matrix(then) * back).as_mat4())
        };
        afloat.moved = ago(MOTION_SPAN).unwrap_or(Mat4::IDENTITY);
        afloat.past = PAST_AGES
            .iter()
            .filter_map(|&age| Some((age as f32, ago(age)?)))
            .collect();
        Some(afloat)
    }
}

/// Within a station's spacing either side, so read between two stations she is never shallower.
fn extremes_about(
    shell: &HullShape,
    x: f64,
    reach: f64,
    at: (f64, f64),
) -> (Option<f64>, Option<f64>) {
    let near = shell
        .stations
        .iter()
        .filter(|&&s| (s - x).abs() <= reach)
        .map(|&s| (shell.keel(s), shell.sheer(s)));
    let (mut deepest, mut highest) = (None::<f64>, None::<f64>);
    for (keel, sheer) in std::iter::once(at).chain(near) {
        if keel.is_finite() {
            deepest = Some(deepest.map_or(keel, |d| d.min(keel)));
        }
        if sheer.is_finite() {
            highest = Some(highest.map_or(sheer, |h| h.max(sheer)));
        }
    }
    (deepest, highest)
}

fn matrix((at, turn): (DVec3, DQuat)) -> DMat4 {
    DMat4::from_rotation_translation(turn, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec3, Vec4};

    fn track(places: Vec<(DVec3, DQuat)>) -> Track {
        Track { every: 15, places }
    }

    #[test]
    fn a_ship_settling_moves_down_and_was_higher() {
        // She sinks a metre every half second (15 ticks) and never turns.
        let t = track(
            (0..1000)
                .map(|k| (DVec3::new(0.0, -(k as f64), 0.0), DQuat::IDENTITY))
                .collect(),
        );
        let plan = HullPlan {
            shape: Some(Shape {
                aft: -50.0,
                fore: 50.0,
                half_breadth: [8.0; HULL_STATIONS],
                sheer: [12.0; HULL_STATIONS],
                keel: [0.0; HULL_STATIONS],
            }),
        };
        let tick = 6000.0;
        let ship = Mat4::from_translation(Vec3::new(0.0, -200.0, 0.0));
        let a = plan.afloat(ship, Some((&t, tick))).expect("afloat");
        // Two seconds ago each point of hers stood four metres higher.
        let p = Vec3::new(3.0, 1.0, -2.0);
        let was = a.moved.transform_point3(p);
        assert!((was - (p + Vec3::Y * 4.0)).length() < 1e-3, "{was}");
        assert_eq!(a.past.len(), HULL_PAST);
        let (age, m) = a.past[HULL_PAST - 1];
        assert_eq!(age, 150.0);
        // Row y of where she stood 150 s ago: 300 m higher.
        let y = m.row(1).dot(Vec4::new(p.x, p.y, p.z, 1.0));
        assert!((y - (p.y + 300.0)).abs() < 1e-2, "{y}");
        assert!(a.to_hull.abs_diff_eq(ship.inverse(), 1e-6));
    }

    #[test]
    fn still_without_a_track_and_none_without_a_shell() {
        assert!(HullPlan::default().afloat(Mat4::IDENTITY, None).is_none());
        let plan = HullPlan {
            shape: Some(Shape {
                aft: 0.0,
                fore: 10.0,
                half_breadth: [1.0; HULL_STATIONS],
                sheer: [3.0; HULL_STATIONS],
                keel: [0.0; HULL_STATIONS],
            }),
        };
        let a = plan.afloat(Mat4::IDENTITY, None).expect("afloat");
        assert_eq!(a.moved, Mat4::IDENTITY);
        assert!(a.past.is_empty());
    }
}
