//! Her lamps as Shoal lights (C3's ShipLamps, its client glue): a lamp under the deckhead of
//! every room, lit as her pose has the room's cell lit, made each frame into a `LocalLight` in
//! the world where her pose carries it, lighting what is inside her and nothing in the open
//! air. An electrolier also throws a spot down onto its floor. Its globe's shadow is kept for
//! the lamps nearest the eye (`casts_shadow`), redrawn as ShipLamps says.

use drawing::ship_lamps::{self, ShipLamps};
use glam::{Mat4, Vec3};
use shoal_render::{
    kelvin, lumens_to_candela, Camera, LightKind, LightShadow, LocalLight, LAYER_INSIDE,
};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::sync::Arc;

pub struct Lamps {
    lamps: ShipLamps,
}

fn sim(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}

fn glam(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

impl Lamps {
    /// Her lamps, planned from her layout (no fittings yet: each a bare globe).
    pub fn new(layout: &Arc<ShipLayout>) -> Self {
        let planned = ship_lamps::plan(layout, false);
        Self {
            lamps: ShipLamps::new(Arc::clone(layout), planned, false),
        }
    }

    pub fn count(&self) -> usize {
        self.lamps.count()
    }

    /// A tick of her match: which lamps her power still lights.
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lamps.show(pose, Some(seconds));
    }

    /// Her lamps this frame as lights in the world, `ship` her matrix as drawn, those near the
    /// eye shadowed.
    ///
    /// `ship` is her matrix as a whole (which lamps the eye is near); `piece` the matrix of the
    /// piece of her an x along her lies on, which each lamp is placed by once she parts.
    pub fn lights(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
    ) -> Vec<LocalLight> {
        let to_ship = ship.inverse();
        let eye = to_ship.transform_point3(camera.position);
        let facing = to_ship
            .transform_vector3(camera.forward())
            .normalize_or_zero();
        let (_, turn, _) = ship.to_scale_rotation_translation();
        self.lamps.shade(sim(eye), sim(facing), turn);
        let warm = kelvin(ship_lamps::KELVIN);
        let half = (ship_lamps::SPREAD * 0.5).to_radians();
        let mut lights = Vec::new();
        for index in 0..self.lamps.count() {
            if !self.lamps.lamp_on(index) {
                continue;
            }
            let lamp = self.lamps.lamp(index);
            let local = glam(lamp.place);
            let on = piece(local.x);
            let position = on.transform_point3(local);
            let down = on.transform_vector3(-Vec3::Y).normalize_or_zero();
            let shadow = self.lamps.casts_shadow(index).then(|| LightShadow {
                frame: self.lamps.drawn_at(index),
                version: self.lamps.shadow_version(index),
            });
            let color = warm * self.lamps.tint(index);
            lights.push(LocalLight {
                id: (index as u64) * 2,
                kind: LightKind::Point,
                position,
                direction: down,
                color,
                intensity: lumens_to_candela(self.lamps.lamp_lumens(index)),
                range: lamp.range,
                radius: lamp.radius,
                shadow,
                layers: LAYER_INSIDE,
            });
            if lamp.has_down && self.lamps.down_on(index) {
                lights.push(LocalLight {
                    id: (index as u64) * 2 + 1,
                    kind: LightKind::Spot {
                        inner_cos: (half * 0.5).cos(),
                        outer_cos: half.cos(),
                    },
                    position,
                    direction: down,
                    color,
                    intensity: lumens_to_candela(self.lamps.down_lumens(index)),
                    range: lamp.range,
                    radius: lamp.radius,
                    shadow,
                    layers: LAYER_INSIDE,
                });
            }
        }
        lights
    }
}
