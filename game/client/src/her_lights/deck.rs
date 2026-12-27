//! The lights on her open decks (C3's DeckLights), in the open air's layer (ADR 0035, 0042).

use super::ids;
use crate::photometry;
use drawing::axes;
use drawing::deck_light_places::{self, Kind, Light};
use drawing::deck_lights::{self, DeckLights};
use drawing::paint::Finish;
use glam::{Mat3, Mat4, Vec3};
use shoal_render::{
    lumens_to_candela, Camera, DrawItem, LightKind, LocalLight, MaterialDesc, MaterialHandle,
    MeshData, MeshHandle, Renderer, LAYER_OPEN_AIR,
};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;

/// Half a door lamp's well glass in its cage (`bulkhead_light`), out of its wall last.
const WELL_GLASS: Vec3 = Vec3::new(0.054, 0.054, 0.08);
/// Its middle, off its wall.
const WELL_OUT: f64 = 0.127;

/// In the order their materials are kept.
const KINDS: [Kind; 4] = [Kind::Door, Kind::Port, Kind::Starboard, Kind::Stern];

/// A lantern's glass's, or a door lamp's filament.
fn colour(kind: Kind) -> Vec3 {
    deck_lights::colour_of(kind).unwrap_or_else(photometry::lamp_colour)
}

/// `place`: a unit cube scaled, in ship space.
struct Body {
    light: usize,
    kind: Kind,
    place: Mat4,
    glows: bool,
    finish: Finish,
    tint: Option<Vec3>,
}

/// What they are drawn with.
pub struct DeckLooks {
    cube: MeshHandle,
    globe: MeshHandle,
    /// Per kind (KINDS' order): unlit, on her emergency power, on her generator.
    glass: [[MaterialHandle; 3]; 4],
    iron: MaterialHandle,
    boards: [MaterialHandle; 4],
}

pub struct DeckLamps {
    lights: DeckLights,
    bodies: Vec<Body>,
    looks: DeckLooks,
}

/// `facing` taken horizontal.
fn boxed(middle: Vec3, facing: Vec3, size: Vec3) -> Mat4 {
    let z = Vec3::new(facing.x, 0.0, facing.z).normalize_or(Vec3::Z);
    let x = Vec3::Y.cross(z);
    Mat4::from_translation(middle)
        * Mat4::from_mat3(Mat3::from_cols(x, Vec3::Y, z))
        * Mat4::from_scale(size)
}

fn plain(colour: Vec3, roughness: f32, glow: Vec3) -> MaterialDesc {
    MaterialDesc {
        base_color: colour.extend(1.0),
        roughness,
        emissive: glow,
        casts_shadow: false,
        ..Default::default()
    }
}

/// Nits a glass of `kind` glows on her emergency power, then on her generator.
fn glass_glow(kind: Kind) -> [Vec3; 2] {
    let area = if kind == Kind::Door {
        photometry::disc((WELL_GLASS.y * WELL_GLASS.z).sqrt())
    } else {
        (deck_light_places::LANTERN_GLASS.x * deck_light_places::LANTERN_GLASS.y) as f32
    };
    let lit = |share: f32| {
        let lumens = if kind == Kind::Door {
            deck_lights::DOOR_LUMENS
        } else {
            deck_lights::LANTERN_LUMENS * deck_lights::THROUGH
        } * share;
        colour(kind) * photometry::nits(lumens, area)
    };
    [lit(photometry::emergency_share()), lit(1.0)]
}

impl DeckLooks {
    pub fn sew(r: &mut Renderer) -> DeckLooks {
        let cube = r.add_mesh(&MeshData::cuboid(Vec3::ONE));
        let globe = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
        let mut add = |colour: Vec3, roughness: f32, glow: Vec3| {
            r.add_material(&plain(colour, roughness, glow))
        };
        let glass = KINDS.map(|kind| {
            let unlit = deck_lights::glass_tint(kind).unwrap_or(Vec3::splat(0.6));
            let [emergency, generator] = glass_glow(kind);
            [
                add(unlit, 0.1, Vec3::ZERO),
                add(unlit, 0.1, emergency),
                add(unlit, 0.1, generator),
            ]
        });
        let iron = add(Vec3::new(0.04, 0.04, 0.045), 0.45, Vec3::ZERO);
        let boards = KINDS.map(|kind| {
            let tint = deck_lights::colour_of(kind).unwrap_or(Vec3::ONE)
                * (1.0 - deck_lights::BOARD_SHADE);
            add(Vec3::new(0.8, 0.79, 0.74) * tint, 0.45, Vec3::ZERO)
        });
        DeckLooks {
            cube,
            globe,
            glass,
            iron,
            boards,
        }
    }

    /// Glass numbered from 100 by kind and power, iron 200, boards from 300.
    #[cfg(test)]
    pub fn placeholder() -> DeckLooks {
        let at = MaterialHandle::placeholder;
        DeckLooks {
            cube: MeshHandle::placeholder(0),
            globe: MeshHandle::placeholder(1),
            glass: [0, 1, 2, 3].map(|k| [0, 1, 2].map(|p| at(100 + k * 3 + p))),
            iron: at(200),
            boards: [0, 1, 2, 3].map(|k| at(300 + k)),
        }
    }
}

impl DeckLamps {
    pub fn new(layout: &ShipLayout, railing_height: f64, looks: DeckLooks) -> DeckLamps {
        let placed = deck_light_places::all(layout, railing_height);
        let mut bodies = Vec::new();
        for (index, light) in placed.iter().enumerate() {
            let boxes = deck_lights::lantern(light);
            if boxes.is_empty() {
                // A door's lamp: its glass alone, its cage among her fittings.
                let middle = light.mount + light.out * WELL_OUT;
                bodies.push(Body {
                    light: index,
                    kind: light.kind,
                    place: boxed(axes::point(middle), axes::point(light.out), WELL_GLASS),
                    glows: true,
                    finish: Finish::Glow,
                    tint: None,
                });
                continue;
            }
            let last = boxes.len() - 1;
            for (at, b) in boxes.iter().enumerate() {
                bodies.push(Body {
                    light: index,
                    kind: light.kind,
                    place: boxed(
                        axes::point(b.middle),
                        axes::point(b.facing),
                        axes::point(b.size),
                    ),
                    glows: at == last,
                    finish: b.finish,
                    tint: b.tint,
                });
            }
        }
        DeckLamps {
            lights: DeckLights::new(placed),
            bodies,
            looks,
        }
    }

    pub fn count(&self) -> usize {
        self.lights.placed().len()
    }

    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.lights.forget();
    }

    /// Which her power still lights, flickering as it drops.
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lights.show(pose, Some(seconds));
    }

    /// Each on the piece of her it stands on, on the `mains` left there (both by x along her).
    pub fn drawn(
        &self,
        piece: impl Fn(f32) -> Mat4,
        mains: impl Fn(f32) -> f32,
        items: &mut Vec<DrawItem>,
    ) {
        let kind_at = |kind: Kind| KINDS.iter().position(|&k| k == kind).unwrap_or(0);
        let looks = &self.looks;
        for body in &self.bodies {
            let k = kind_at(body.kind);
            let local = body.place;
            let at = self.lights.placed()[body.light].mount.x as f32;
            let material = if body.glows {
                let power = photometry::shown_power(self.lights.power(body.light), mains(at));
                looks.glass[k][power as usize]
            } else if body.tint.is_some() && body.finish == Finish::White {
                looks.boards[k]
            } else {
                looks.iron
            };
            let mesh = if body.kind == Kind::Door {
                looks.globe
            } else {
                looks.cube
            };
            items
                .push(DrawItem::new(mesh, material, piece(at) * local).with_layers(LAYER_OPEN_AIR));
        }
    }

    /// Those burning within `deck_lights::REACH` of the eye.
    pub fn lights(
        &self,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
        mains: impl Fn(f32) -> f32,
    ) -> Vec<LocalLight> {
        let mut out = Vec::new();
        for (index, light) in self.lights.placed().iter().enumerate() {
            let mains = mains(light.mount.x as f32);
            if mains <= 0.0 || !self.lights.on(index) {
                continue;
            }
            let on = piece(light.mount.x as f32);
            let position = on.transform_point3(axes::point(light.glass));
            if position.distance(camera.position) > deck_lights::REACH {
                continue;
            }
            out.push(self.light(index, light, on, position, mains));
        }
        out
    }

    fn light(
        &self,
        index: usize,
        light: &Light,
        on: Mat4,
        position: Vec3,
        mains: f32,
    ) -> LocalLight {
        let kind = match deck_lights::arc(light.kind) {
            Some(arc) => {
                let half = (arc * 0.5).to_radians();
                LightKind::Spot {
                    // Soft over most of its arc: a rim shows on a bulwark a hand's breadth off.
                    inner_cos: (half * 0.2).cos(),
                    outer_cos: half.cos(),
                }
            }
            None => LightKind::Point,
        };
        LocalLight {
            id: ids::deck(index),
            kind,
            position,
            direction: on
                .transform_vector3(axes::point(deck_lights::facing(light)))
                .normalize_or(Vec3::X),
            color: colour(light.kind),
            intensity: lumens_to_candela(self.lights.lumens(index) * mains),
            range: deck_lights::range(light.kind),
            radius: deck_lights::radius(light.kind),
            shadow: None,
            layers: LAYER_OPEN_AIR,
            bounces: true,
        }
    }
}
