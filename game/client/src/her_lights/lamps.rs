//! Her lamps as Shoal lights (C3's ShipLamps), inside her only, at her mains' share (ADR 0042).

use super::{ids, photometry};
use drawing::ship_lamps::{self, Lamp, ShipLamps};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{lumens_to_candela, Camera, LightKind, LightShadow, LocalLight, LAYER_INSIDE};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::sync::Arc;

/// Metres a hanging lamp swings off its kept shadow's eye before that shadow is drawn again.
pub const SWAY_REDRAW: f32 = 0.02;
pub const SWAYED_A_FRAME: usize = 2;
/// Lamps a frame whose kept shadows are drawn again for what was moved in their light.
pub const STIRRED_A_FRAME: usize = 2;
/// Metres a lamp hangs at most over what stands on its own deck.
const STOREY: f32 = 3.0;

pub struct Lamps {
    lamps: ShipLamps,
    /// Per lamp, its light's place in its piece's space when its kept shadow was last drawn.
    drawn_from: Vec<Vec3>,
    drawn_version: Vec<u64>,
    /// Per lamp, frames its shadow has waited since something moved in its light; 0 for none.
    waits: Vec<u32>,
    /// Per lamp that waits, whether what moved is on its own deck: a floor keeps most others' light.
    overhead: Vec<bool>,
}

fn sim(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}

fn glam(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

impl Lamps {
    /// Planned without fittings: each a hanging globe HEIGHT over its floor.
    pub fn new(layout: &Arc<ShipLayout>) -> Self {
        let planned = ship_lamps::plan(layout, false);
        let lamps = ShipLamps::new(Arc::clone(layout), planned, false);
        let count = lamps.count();
        Self {
            lamps,
            drawn_from: vec![Vec3::ZERO; count],
            drawn_version: vec![0; count],
            waits: vec![0; count],
            overhead: vec![false; count],
        }
    }

    pub fn count(&self) -> usize {
        self.lamps.count()
    }

    pub fn planned(&self) -> &[Lamp] {
        self.lamps.lamps()
    }

    /// `Power`'s number, flickering as it fails; `mains` from `drawing::dusk::mains`, 0 to 1.
    pub fn glow(&self, index: usize, mains: f32) -> usize {
        photometry::shown_power(self.lamps.power(index), mains) as usize
    }

    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.lamps.forget();
        self.drawn_from.fill(Vec3::ZERO);
        self.drawn_version.fill(0);
        self.waits.fill(0);
    }

    /// Before `lights`: places in her ship space where a loose thing moved.
    pub fn stirred(&mut self, places: &[Vec3]) {
        if places.is_empty() {
            return;
        }
        for index in 0..self.lamps.count() {
            let (at, reach) = (self.place(index), self.lamps.lamp(index).range);
            let mut lit = places.iter().filter(|place| place.distance(at) < reach);
            let waited = self.waits[index] > 0;
            if !waited && lit.clone().next().is_some() {
                self.waits[index] = 1;
                self.overhead[index] = false;
            }
            self.overhead[index] |= lit.any(|place| (0.0..STOREY).contains(&(at.y - place.y)));
        }
    }

    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lamps.show(pose, Some(seconds));
    }

    /// Before `lights`: `Daylight::seen`, or empty for every room.
    pub fn see(&mut self, seen: Vec<f32>, seconds: f32) {
        self.lamps.see(seen, seconds);
    }

    /// Before `lights`: the rooms a mirror shows, whose lamps behind the eye rank as ahead.
    pub fn mirrored(&mut self, rooms: &[usize]) {
        self.lamps.mirrored(rooms);
    }

    /// Where it stands or hangs at rest, in her ship space.
    pub fn place(&self, index: usize) -> Vec3 {
        glam(self.lamps.lamp(index).place)
    }

    /// `mains`: what reaches a lamp at a place of hers; `hung`: a hanging one's light, swung.
    pub fn lights(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
        mains: impl Fn(Vec3) -> f32,
        hung: impl Fn(usize) -> Option<(Vec3, Quat)>,
    ) -> Vec<LocalLight> {
        let to_ship = ship.inverse();
        let eye = to_ship.transform_point3(camera.position);
        let facing = to_ship
            .transform_vector3(camera.forward())
            .normalize_or_zero();
        let (_, turn, _) = ship.to_scale_rotation_translation();
        self.lamps.shade(sim(eye), sim(facing), turn);
        let lit: Vec<(usize, Vec3, Quat, Mat4)> = (0..self.lamps.count())
            .filter(|&index| self.lamps.lamp_on(index) && mains(self.place(index)) > 0.0)
            .map(|index| {
                let rest = self.place(index);
                let (local, hang) = hung(index).unwrap_or((rest, Quat::IDENTITY));
                (index, local, hang, piece(rest.x))
            })
            .collect();
        self.sway(&lit);
        let warm = photometry::lamp_colour();
        let half = (ship_lamps::SPREAD * 0.5).to_radians();
        let mut lights = Vec::new();
        for (index, local, hang, on) in lit {
            let lamp = self.lamps.lamp(index);
            let position = on.transform_point3(local);
            let down = on.transform_vector3(hang * -Vec3::Y).normalize_or_zero();
            let shadow = self.lamps.casts_shadow(index).then(|| LightShadow {
                frame: self.lamps.drawn_at(index),
                version: self.lamps.shadow_version(index),
            });
            let color = warm * self.lamps.tint(index);
            // Faded in as the eye nears it (ADR 0073).
            let share = self.lamps.share(index) * mains(self.place(index));
            lights.push(LocalLight {
                id: ids::lamp(index, false),
                kind: LightKind::Point,
                position,
                direction: down,
                color,
                intensity: lumens_to_candela(self.lamps.lamp_lumens(index) * share),
                range: lamp.range,
                radius: lamp.radius,
                shadow,
                layers: LAYER_INSIDE,
                bounces: true,
            });
            if lamp.has_down && self.lamps.down_on(index) {
                lights.push(LocalLight {
                    id: ids::lamp(index, true),
                    kind: LightKind::Spot {
                        inner_cos: (half * 0.5).cos(),
                        outer_cos: half.cos(),
                    },
                    position,
                    direction: down,
                    color,
                    intensity: lumens_to_candela(self.lamps.down_lumens(index) * share),
                    range: lamp.range,
                    radius: lamp.radius,
                    shadow,
                    layers: LAYER_INSIDE,
                    bounces: true,
                });
            }
        }
        lights
    }

    fn redraw(&mut self, index: usize, local: Vec3) {
        self.lamps.redraw(index);
        self.drawn_version[index] = self.lamps.shadow_version(index);
        self.drawn_from[index] = local;
        self.waits[index] = 0;
    }

    /// Redraws the shadows swung furthest, and those stirred: overhead first, then longest ago.
    fn sway(&mut self, lit: &[(usize, Vec3, Quat, Mat4)]) {
        let mut swayed: Vec<(f32, usize, Vec3)> = Vec::new();
        let mut stirred: Vec<(u32, usize, Vec3)> = Vec::new();
        for &(index, local, _, _) in lit {
            if !self.lamps.casts_shadow(index) {
                continue;
            }
            let version = self.lamps.shadow_version(index);
            if self.drawn_version[index] != version {
                self.drawn_version[index] = version;
                self.drawn_from[index] = local;
                self.waits[index] = 0;
                continue;
            }
            if self.waits[index] > 0 {
                self.waits[index] += 1;
                stirred.push((self.waits[index], index, local));
                continue;
            }
            let off = local.distance(self.drawn_from[index]);
            if off >= SWAY_REDRAW {
                swayed.push((off, index, local));
            }
        }
        swayed.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, index, local) in swayed.iter().take(SWAYED_A_FRAME) {
            self.redraw(index, local);
        }
        let last = |&(waited, index, _): &(u32, usize, Vec3)| {
            (!self.overhead[index], std::cmp::Reverse(waited), index)
        };
        stirred.sort_by_key(last);
        for &(_, index, local) in stirred.iter().take(STIRRED_A_FRAME) {
            self.redraw(index, local);
        }
    }

    #[cfg(test)]
    pub fn show_resting(&mut self, pose: &ShipPose) {
        self.lamps.show(pose, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::lamp_hang;

    fn titanic() -> Arc<ShipLayout> {
        Arc::clone(&bots::config("titanic", 1, 4).ship)
    }

    #[test]
    fn her_hanging_lamps_are_her_globes_and_her_chandeliers() {
        let kit = crate::kit::tests::kit();
        for name in crate::her_lights::tests::FLEET {
            let layout = Arc::clone(&bots::config(name, 1, 4).ship);
            let lamps = Lamps::new(&layout);
            let gathered =
                crate::fitted::gather_ship(&layout, kit, None, drawing::ship_fittings::in_turn);
            let hung = lamp_hang::pendants(lamps.planned(), &gathered.chandeliers);
            let chandeliers = hung
                .iter()
                .filter(|p| matches!(p.fitting, lamp_hang::Fitting::Chandelier(_)))
                .count();
            let corded = hung.iter().filter(|p| p.cord > 0.0).count();
            println!(
                "{name}: {} lamps, {} hang: {} globes ({corded} on cords), {chandeliers} chandeliers",
                lamps.count(),
                hung.len(),
                hung.len() - chandeliers,
            );
            assert_eq!(chandeliers, gathered.chandeliers.len());
            assert!(
                hung.iter().all(|p| p.lamp.is_some()),
                "{name}: each the fitting of a lamp of hers"
            );
            assert!(!hung.is_empty(), "{name}'s lamps hang");
            assert!(hung.len() < lamps.count(), "{name}'s caged fittings do not");
        }
    }

    fn camera_at(eye: Vec3) -> Camera {
        Camera {
            position: eye,
            ..Camera::default()
        }
    }

    #[test]
    fn a_hanging_lamps_light_is_lit_where_it_swings_and_its_shadow_drawn_again() {
        let layout = titanic();
        let mut lamps = Lamps::new(&layout);
        let pendants = lamp_hang::pendants(lamps.planned(), &[]);
        let pendant = pendants[pendants.len() / 2];
        let index = pendant.lamp.expect("a lamp");
        // Lit, and the eye under it.
        let pose = ShipPose::new(
            0.0,
            0.0,
            0.0,
            sim::transform3d::Transform3D::new(sim::basis::Basis::IDENTITY, sim::Vec3::ZERO),
        );
        lamps.show_resting(&pose);
        let camera = camera_at(pendant.pivot - Vec3::Y * 1.0 + Vec3::X * 0.5);
        let plumb = |_: usize| None;
        let still = |_: f32| Mat4::IDENTITY;
        let full = |_: Vec3| 1.0;
        let mut lights = Vec::new();
        for _ in 0..8 {
            lights = lamps.lights(Mat4::IDENTITY, still, &camera, full, plumb);
        }
        let light = |lights: &[LocalLight]| {
            lights
                .iter()
                .find(|l| l.id == ids::lamp(index, false))
                .copied()
                .expect("its light lit")
        };
        let rest = light(&lights);
        assert!(rest.shadow.is_some(), "shadowed, so near the eye");
        let swung = lamp_hang::turn(Quat::from_rotation_x(0.3) * Vec3::NEG_Y);
        let at = pendant.light_at(swung);
        let hung = |lamp: usize| (lamp == index).then_some((at, swung));
        let lights = lamps.lights(Mat4::IDENTITY, still, &camera, full, hung);
        let moved = light(&lights);
        assert!((moved.position - at).length() < 1e-5, "lit at its bulb");
        assert!(
            moved.shadow.expect("shadowed").version > rest.shadow.expect("shadowed").version,
            "its shadow drawn again from there"
        );
        // Still there: not drawn again.
        let again = light(&lamps.lights(Mat4::IDENTITY, still, &camera, full, hung));
        assert_eq!(again.shadow, moved.shadow);
        // A chair pushed under it: drawn again, once; one pushed out of its light is no matter.
        let far = pendant.pivot + Vec3::X * 500.0;
        lamps.stirred(&[far]);
        let untouched = light(&lamps.lights(Mat4::IDENTITY, still, &camera, full, hung));
        assert_eq!(untouched.shadow, again.shadow);
        lamps.stirred(&[pendant.pivot - Vec3::Y * 2.0]);
        // Lamps on its own deck go first: those above and below it reach it too.
        for _ in 0..3 {
            lamps.lights(Mat4::IDENTITY, still, &camera, full, hung);
        }
        let again = light(&lamps.lights(Mat4::IDENTITY, still, &camera, full, hung));
        let (was, is) = (untouched.shadow, again.shadow);
        assert_eq!(
            is.expect("shadowed").version,
            was.expect("shadowed").version + 1
        );
        // A room bursting takes its light and leaves its shadow.
        let dimmed = light(&lamps.lights(Mat4::IDENTITY, still, &camera, |_| 0.25, hung));
        assert!((dimmed.intensity * 4.0 / again.intensity - 1.0).abs() < 1e-4);
        assert_eq!(dimmed.shadow, again.shadow);
    }
}
