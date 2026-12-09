//! Her lamps as Shoal lights (C3's ShipLamps, its client glue): a lamp under the deckhead of
//! every room, lit as her pose has the room's cell lit, made each frame into a `LocalLight` in
//! the world where her pose carries it, lighting what is inside her and nothing in the open
//! air. An electrolier also throws a spot down onto its floor. Its globe's shadow is kept for
//! the lamps nearest the eye (`casts_shadow`), redrawn as ShipLamps says.
//!
//! A lamp that hangs from her deckhead (`drawing::lamp_hang`: a globe on its cord, a
//! chandelier) is drawn, and swung with her (`swinging`); its light is lit where the swing has
//! its bulb and its downlight thrown the way it hangs, and its kept shadow is drawn again once
//! its light has swung SWAY_REDRAW off where it was drawn from, SWAYED_A_FRAME of them a frame.
//! The rest are lit where ShipLamps plans them, with no fitting drawn.
//!
//! At the end of a night's sinking her mains fail (`drawing::dusk::mains`, ADR 0042): every
//! lamp gives that share of its light, and its glass glows as on her emergency power while they
//! sag past MAINS_DIM, and goes dark once they are out (`mains_power`).

use crate::kit::{KitGpu, ModelKit, PieceKey};
use crate::swinging::LampItem;
use drawing::lamp_hang::{self, Pendant};
use drawing::lamp_places::GLOBE_RADIUS;
use drawing::paint::Finish;
use drawing::ship_lamps::{self, ShipLamps};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{
    kelvin, lumens_to_candela, Camera, DrawItem, LightKind, LightShadow, LocalLight, Renderer,
    LAYER_INSIDE,
};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use std::f32::consts::PI;
use std::sync::Arc;

/// How far, in metres, a hanging lamp's light swings off where its kept shadow was drawn from
/// before that shadow is drawn again, and how many are drawn again so a frame, the furthest
/// swung first.
pub const SWAY_REDRAW: f32 = 0.02;
pub const SWAYED_A_FRAME: usize = 2;

/// Under this share of her mains' light a lamp's glass glows as on her emergency power.
pub const MAINS_DIM: f32 = 0.4;

/// The power a lamp's glass is shown on under her mains at `mains` of their light: its own, no
/// more than her emergency's while they sag under MAINS_DIM, none once they are out.
pub fn mains_power(power: Power, mains: f32) -> Power {
    if mains <= 0.0 {
        Power::Dark
    } else if mains < MAINS_DIM {
        power.min(Power::Emergency)
    } else {
        power
    }
}

pub struct Lamps {
    lamps: ShipLamps,
    /// Per lamp, where its light was (in the space of the piece it hangs on) when its kept
    /// shadow was last drawn, and that shadow's version.
    drawn_from: Vec<Vec3>,
    drawn_version: Vec<u64>,
    /// The share of their light her mains give (1 but at the end of a night's sinking).
    mains: f32,
}

fn sim(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}

fn glam(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

/// How bright a lamp's opal glass glows lit by so many lumens, in nits: its candelas over the
/// disc of its globe.
pub fn glow_nits(lumens: f32) -> f32 {
    let radius = GLOBE_RADIUS as f32;
    lumens / (4.0 * PI) / (PI * radius * radius)
}

impl Lamps {
    /// Her lamps, planned from her layout (no fittings: each lit HEIGHT over its floor, a
    /// hanging globe there on its cord).
    pub fn new(layout: &Arc<ShipLayout>) -> Self {
        let planned = ship_lamps::plan(layout, false);
        let lamps = ShipLamps::new(Arc::clone(layout), planned, false);
        let count = lamps.count();
        Self {
            lamps,
            drawn_from: vec![Vec3::ZERO; count],
            drawn_version: vec![0; count],
            mains: 1.0,
        }
    }

    pub fn count(&self) -> usize {
        self.lamps.count()
    }

    /// The power a lamp is shown on now, flickering as it fails, and as her mains give:
    /// `Power`'s number.
    pub fn glow(&self, index: usize) -> usize {
        mains_power(self.lamps.power(index), self.mains) as usize
    }

    /// The share of their light her mains give now (`drawing::dusk::mains`).
    pub fn set_mains(&mut self, mains: f32) {
        self.mains = mains.clamp(0.0, 1.0);
    }

    /// A tick of her match: which lamps her power still lights.
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lamps.show(pose, Some(seconds));
    }

    /// Her lamps that hang to swing (`lamp_hang::pendants`, her chandeliers' places given)
    /// and their items, drawn with the kit: a globe's gallery and opal, and its cord in brass; a
    /// chandelier's pieces. What glows of each is its opal, lit as its lamp is. None casts a
    /// shadow: each hangs about a light. On the render thread.
    pub fn hanging(
        &self,
        r: &mut Renderer,
        gpu: &mut KitGpu,
        kit: &ModelKit,
        chandeliers: &[Mat4],
    ) -> (Vec<Pendant>, Vec<(usize, LampItem)>) {
        let globe = kit.part(drawing::lamp_fittings::GLOBE);
        let chandelier = kit.part(drawing::public_fittings::CHANDELIER);
        let caged = kit.part(drawing::lamp_fittings::CAGED);
        let cord = kit.part(lamp_hang::CORD_PART);
        let mut pendants = lamp_hang::pendants(self.lamps.lamps(), chandeliers);
        // Her caged fittings drawn with them, still, their bulbs lit as their lamps are.
        let hung: std::collections::HashSet<usize> =
            pendants.iter().filter_map(|p| p.lamp).collect();
        pendants.extend(
            self.lamps
                .lamps()
                .iter()
                .enumerate()
                .filter(|(index, _)| !hung.contains(index))
                .filter_map(|(index, lamp)| lamp_hang::caged(index, lamp)),
        );
        pendants.retain(|p| match p.fitting {
            lamp_hang::Fitting::Globe => globe.is_some(),
            lamp_hang::Fitting::Chandelier(_) => chandelier.is_some(),
            lamp_hang::Fitting::Caged(_) => caged.is_some(),
        });
        let warm = kelvin(ship_lamps::KELVIN);
        let glows = [
            gpu.material(Finish::Opal, false),
            gpu.glowing(
                r,
                kit,
                Finish::Opal,
                warm * ship_lamps::EMERGENCY * glow_nits(ship_lamps::EMERGENCY_LUMENS),
            ),
            gpu.glowing(r, kit, Finish::Opal, warm * glow_nits(ship_lamps::LUMENS)),
        ];
        // A caged fitting's bulb glows behind its well glass as a globe does.
        let bulbs = [
            gpu.material(Finish::Glow, false),
            gpu.glowing(
                r,
                kit,
                Finish::Glow,
                warm * ship_lamps::EMERGENCY * glow_nits(ship_lamps::EMERGENCY_LUMENS),
            ),
            gpu.glowing(r, kit, Finish::Glow, warm * glow_nits(ship_lamps::LUMENS)),
        ];
        let layers = crate::fitted::layers(true);
        let mut items = Vec::new();
        for (at, pendant) in pendants.iter().enumerate() {
            let part = match pendant.fitting {
                lamp_hang::Fitting::Globe => globe,
                lamp_hang::Fitting::Chandelier(_) => chandelier,
                lamp_hang::Fitting::Caged(_) => caged,
            }
            .expect("a part the kit has");
            let place = pendant.fitting();
            let mirrored = place.determinant() < 0.0;
            for (index, piece) in kit.at(part).pieces.iter().enumerate() {
                let key = PieceKey {
                    part: part as u32,
                    piece: index as u32,
                    mirrored,
                };
                let mesh = gpu.mesh(r, kit, key);
                let item = DrawItem::new(mesh, gpu.material(piece.finish, false), place)
                    .with_layers(layers);
                let glows = match piece.finish {
                    Finish::Opal => Some(glows),
                    Finish::Glow => Some(bulbs),
                    _ => None,
                };
                items.push((at, LampItem { item, glows }));
            }
            if let (Some(cord), Some(place)) = (cord, pendant.cord()) {
                for index in 0..kit.at(cord).pieces.len() {
                    let key = PieceKey {
                        part: cord as u32,
                        piece: index as u32,
                        mirrored: false,
                    };
                    let mesh = gpu.mesh(r, kit, key);
                    let item = DrawItem::new(mesh, gpu.material(Finish::Brass, false), place)
                        .with_layers(layers)
                        .with_wire(true);
                    items.push((at, LampItem { item, glows: None }));
                }
            }
        }
        (pendants, items)
    }

    /// Her lamps this frame as lights in the world, `ship` her matrix as drawn, those near the
    /// eye shadowed.
    ///
    /// `ship` is her matrix as a whole (which lamps the eye is near); `piece` the matrix of the
    /// piece of her an x along her lies on, which each lamp is placed by once she parts; `hung`
    /// where a hanging lamp's light is as it swings, in that piece's space, and its turn off
    /// plumb to her deckhead (`Swinging::lamp`).
    pub fn lights(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
        hung: impl Fn(usize) -> Option<(Vec3, Quat)>,
    ) -> Vec<LocalLight> {
        let to_ship = ship.inverse();
        let eye = to_ship.transform_point3(camera.position);
        let facing = to_ship
            .transform_vector3(camera.forward())
            .normalize_or_zero();
        let (_, turn, _) = ship.to_scale_rotation_translation();
        self.lamps.shade(sim(eye), sim(facing), turn);
        let mains = self.mains;
        let lit: Vec<(usize, Vec3, Quat, Mat4)> = (0..self.lamps.count())
            .filter(|&index| self.lamps.lamp_on(index) && mains > 0.0)
            .map(|index| {
                let rest = glam(self.lamps.lamp(index).place);
                let (local, hang) = hung(index).unwrap_or((rest, Quat::IDENTITY));
                (index, local, hang, piece(rest.x))
            })
            .collect();
        self.sway(&lit);
        let warm = kelvin(ship_lamps::KELVIN);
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
            lights.push(LocalLight {
                id: (index as u64) * 2,
                kind: LightKind::Point,
                position,
                direction: down,
                color,
                intensity: lumens_to_candela(self.lamps.lamp_lumens(index) * mains),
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
                    intensity: lumens_to_candela(self.lamps.down_lumens(index) * mains),
                    range: lamp.range,
                    radius: lamp.radius,
                    shadow,
                    layers: LAYER_INSIDE,
                });
            }
        }
        lights
    }

    /// Draws again the kept shadows of the lit lamps swung furthest off where theirs were drawn
    /// from, SWAY_REDRAW at least, SWAYED_A_FRAME of them; notes where each newly drawn one was
    /// drawn from.
    fn sway(&mut self, lit: &[(usize, Vec3, Quat, Mat4)]) {
        let mut swayed: Vec<(f32, usize, Vec3)> = Vec::new();
        for &(index, local, _, _) in lit {
            if !self.lamps.casts_shadow(index) {
                continue;
            }
            let version = self.lamps.shadow_version(index);
            if self.drawn_version[index] != version {
                self.drawn_version[index] = version;
                self.drawn_from[index] = local;
                continue;
            }
            let off = local.distance(self.drawn_from[index]);
            if off >= SWAY_REDRAW {
                swayed.push((off, index, local));
            }
        }
        swayed.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, index, local) in swayed.iter().take(SWAYED_A_FRAME) {
            self.lamps.redraw(index);
            self.drawn_version[index] = self.lamps.shadow_version(index);
            self.drawn_from[index] = local;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titanic() -> Arc<ShipLayout> {
        Arc::clone(&bots::config("titanic", 1, 4).ship)
    }

    /// Her globes and her chandeliers hang, each chandelier the fitting of a lamp of hers.
    #[test]
    fn her_hanging_lamps_are_her_globes_and_her_chandeliers() {
        let kit = crate::kit::ModelKit::read(&crate::kit::models_dir()).expect("the models");
        for name in [
            "barque",
            "ferry",
            "freighter",
            "small_titanic",
            "steamer",
            "titanic",
            "trawler",
            "tug",
        ] {
            let layout = Arc::clone(&bots::config(name, 1, 4).ship);
            let lamps = Lamps::new(&layout);
            let gathered =
                crate::fitted::gather_ship(&layout, &kit, None, drawing::ship_fittings::in_turn);
            let hung = lamp_hang::pendants(lamps.lamps.lamps(), &gathered.chandeliers);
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

    /// The eye standing in a room of hers, looking along her.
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
        let pendants = lamp_hang::pendants(lamps.lamps.lamps(), &[]);
        let pendant = pendants[pendants.len() / 2];
        let index = pendant.lamp.expect("a lamp");
        // Lit, and the eye under it.
        let pose = ShipPose::new(
            0.0,
            0.0,
            0.0,
            sim::transform3d::Transform3D::new(sim::basis::Basis::IDENTITY, sim::Vec3::ZERO),
        );
        lamps.lamps.show(&pose, None);
        let camera = camera_at(pendant.pivot - Vec3::Y * 1.0 + Vec3::X * 0.5);
        let plumb = |_: usize| None;
        let mut lights = Vec::new();
        for _ in 0..8 {
            lights = lamps.lights(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera, plumb);
        }
        let light = |lights: &[LocalLight]| {
            lights
                .iter()
                .find(|l| l.id == index as u64 * 2)
                .copied()
                .expect("its light lit")
        };
        let rest = light(&lights);
        assert!(rest.shadow.is_some(), "shadowed, so near the eye");
        let swung = lamp_hang::turn(Quat::from_rotation_x(0.3) * Vec3::NEG_Y);
        let at = pendant.light_at(swung);
        let hung = |lamp: usize| (lamp == index).then_some((at, swung));
        let lights = lamps.lights(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera, hung);
        let moved = light(&lights);
        assert!((moved.position - at).length() < 1e-5, "lit at its bulb");
        assert!(
            moved.shadow.expect("shadowed").version > rest.shadow.expect("shadowed").version,
            "its shadow drawn again from there"
        );
        // Still there: not drawn again.
        let again = light(&lamps.lights(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera, hung));
        assert_eq!(again.shadow, moved.shadow);
    }
}
