//! The day let in through her panes (C3's WindowDaylight, its client glue): each frame the pool
//! of panes nearest the eye that are over the sea and their room's water, each a light facing
//! into her room as bright as the day through its glass, lighting only what is inside her and
//! casting no shadow. Unity's were HDRP rectangle lights in nits; Shoal has points and spots,
//! so each is a wide soft spot at its glass of `nits × wide × high` candela, a Lambertian
//! panel's on its axis, its radius the glass's half diagonal.

use drawing::fittings::Pane;
use drawing::window_daylight::{self, WindowDaylight};
use glam::{Mat4, Vec3};
use shoal_render::{Camera, LightKind, LocalLight, LAYER_INSIDE};
use sim::ship_pose::ShipPose;

/// The day's colour through her glass: a pale overcast sky's.
const SKY: Vec3 = Vec3::new(0.8, 0.9, 1.0);

/// Lights' ids from here up are the panes' (her lamps' are under).
const FIRST_ID: u64 = 1 << 40;

pub struct Daylight {
    panes: WindowDaylight,
}

impl Daylight {
    pub fn new(panes: Vec<Pane>) -> Self {
        Self {
            panes: WindowDaylight::new(panes),
        }
    }

    pub fn count(&self) -> usize {
        self.panes.count()
    }

    /// This frame's pane lights, `ship` her matrix as drawn, under the sun so high.
    pub fn lights(
        &self,
        pose: &ShipPose,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
        sun_degrees: f32,
    ) -> Vec<LocalLight> {
        let nits = window_daylight::nits(sun_degrees);
        if nits <= 0.0 {
            return Vec::new();
        }
        let eye = ship.inverse().transform_point3(camera.position);
        self.panes
            .show(pose, eye, nits)
            .into_iter()
            .map(|lit| {
                let on = piece(lit.at.x);
                LocalLight {
                    id: FIRST_ID + lit.pane as u64,
                    kind: LightKind::Spot {
                        inner_cos: 30f32.to_radians().cos(),
                        outer_cos: 85f32.to_radians().cos(),
                    },
                    position: on.transform_point3(lit.at),
                    direction: on.transform_vector3(lit.inward).normalize_or_zero(),
                    color: SKY,
                    intensity: lit.nits * lit.wide * lit.high,
                    range: window_daylight::RANGE,
                    radius: 0.5 * (lit.wide * lit.wide + lit.high * lit.high).sqrt(),
                    shadow: None,
                    layers: LAYER_INSIDE,
                }
            })
            .collect()
    }
}
