//! The lights on her open decks (C3's DeckLights, its client glue): a door's lamp in its well
//! glass, her sidelights and her stern light, where `deck_light_places` puts them, each a light
//! of the open air (`LAYER_OPEN_AIR`, so the fog takes its light too, ADR 0035) and a glowing
//! glass, burning as the pose has the cell behind it lit and as her mains give at the end of a
//! night (ADR 0042). A lantern is drawn as `deck_lights::lantern`'s boxes; a door's lamp as its
//! well glass alone, a globe of `GLASS_RADIUS`. Those within `deck_lights::REACH` of the eye are
//! lit; every glass glows however far.

use drawing::deck_light_places::{self, Kind, Light};
use drawing::deck_lights::{self, DeckLights};
use drawing::paint::Finish;
use glam::{Mat3, Mat4, Vec3};
use shoal_render::{
    kelvin, lumens_to_candela, Camera, DrawItem, LightKind, LocalLight, MaterialDesc,
    MaterialHandle, MeshData, MeshHandle, Renderer, LAYER_OPEN_AIR,
};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::f32::consts::PI;

/// A door lamp's well glass, a globe this wide (metres): what glows of it.
pub const GLASS_RADIUS: f32 = 0.07;

/// Lights' ids from here up are her deck lights' (her lamps' are under, the panes' over).
const FIRST_ID: u64 = 1 << 36;

/// The kinds in the order their materials are kept.
const KINDS: [Kind; 4] = [Kind::Door, Kind::Port, Kind::Starboard, Kind::Stern];

fn glam(v: sim::Vec3) -> Vec3 {
    drawing::axes::point(v)
}

/// A light's colour: a lantern's glass's, or a door lamp's filament.
fn colour(kind: Kind) -> Vec3 {
    deck_lights::colour_of(kind).unwrap_or_else(|| kelvin(drawing::ship_lamps::KELVIN))
}

/// A light's body to draw: its boxes (ship space, unit cube scaled) and whether each glows.
struct Body {
    light: usize,
    kind: Kind,
    place: Mat4,
    glows: bool,
    finish: Finish,
    tint: Option<Vec3>,
}

pub struct DeckLamps {
    lights: DeckLights,
    bodies: Vec<Body>,
    cube: MeshHandle,
    globe: MeshHandle,
    /// Per kind (KINDS' order): its glass unlit, on her emergency power, on her generator.
    glass: [[MaterialHandle; 3]; 4],
    /// Her lanterns' iron and their boards (white, tinted per kind).
    iron: MaterialHandle,
    boards: [MaterialHandle; 4],
}

/// The place of a box: its middle, the way its face looks (horizontal), its size.
fn boxed(middle: Vec3, facing: Vec3, size: Vec3) -> Mat4 {
    let z = Vec3::new(facing.x, 0.0, facing.z).normalize_or(Vec3::Z);
    let x = Vec3::Y.cross(z);
    Mat4::from_translation(middle)
        * Mat4::from_mat3(Mat3::from_cols(x, Vec3::Y, z))
        * Mat4::from_scale(size)
}

fn plain(r: &mut Renderer, colour: Vec3, roughness: f32, glow: Vec3) -> MaterialHandle {
    r.add_material(&MaterialDesc {
        base_color: colour.extend(1.0),
        roughness,
        emissive: glow,
        casts_shadow: false,
        ..Default::default()
    })
}

impl DeckLamps {
    /// Her deck lights where `deck_light_places` puts them for her layout, their bodies and
    /// their glass's materials made.
    pub fn new(r: &mut Renderer, layout: &ShipLayout, railing_height: f64) -> DeckLamps {
        let placed = deck_light_places::all(layout, railing_height);
        let mut bodies = Vec::new();
        for (index, light) in placed.iter().enumerate() {
            let boxes = deck_lights::lantern(light);
            if boxes.is_empty() {
                // A door's lamp: its well glass at its glass.
                bodies.push(Body {
                    light: index,
                    kind: light.kind,
                    place: Mat4::from_translation(glam(light.glass))
                        * Mat4::from_scale(Vec3::splat(GLASS_RADIUS)),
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
                    place: boxed(glam(b.middle), glam(b.facing), glam(b.size)),
                    glows: at == last,
                    finish: b.finish,
                    tint: b.tint,
                });
            }
        }
        let cube = r.add_mesh(&MeshData::cuboid(Vec3::ONE));
        let globe = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
        let lights = DeckLights::new(placed);
        let glass = KINDS.map(|kind| {
            let unlit = deck_lights::glass_tint(kind).unwrap_or(Vec3::splat(0.6));
            let lit = |share: f32| {
                let lumens = if kind == Kind::Door {
                    deck_lights::DOOR_LUMENS
                } else {
                    deck_lights::LANTERN_LUMENS * deck_lights::THROUGH
                } * share;
                colour(kind) * glass_nits(kind, lumens)
            };
            let emergency = drawing::ship_lamps::EMERGENCY_LUMENS / drawing::ship_lamps::LUMENS;
            [
                plain(r, unlit, 0.1, Vec3::ZERO),
                plain(r, unlit, 0.1, lit(emergency)),
                plain(r, unlit, 0.1, lit(1.0)),
            ]
        });
        let iron = plain(r, Vec3::new(0.04, 0.04, 0.045), 0.45, Vec3::ZERO);
        let boards = KINDS.map(|kind| {
            let tint = deck_lights::colour_of(kind).unwrap_or(Vec3::ONE)
                * (1.0 - deck_lights::BOARD_SHADE);
            plain(r, Vec3::new(0.8, 0.79, 0.74) * tint, 0.45, Vec3::ZERO)
        });
        DeckLamps {
            lights,
            bodies,
            cube,
            globe,
            glass,
            iron,
            boards,
        }
    }

    pub fn count(&self) -> usize {
        self.lights.placed().len()
    }

    /// A tick of her match: which of them her power still lights (flickering as it drops).
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lights.show(pose, Some(seconds));
    }

    /// Her deck lights drawn, each on the piece of her it stands on (`piece`, by x along her),
    /// its glass glowing as its power and her mains give (`lamps::mains_power`).
    pub fn drawn(&self, piece: impl Fn(f32) -> Mat4, mains: f32, items: &mut Vec<DrawItem>) {
        let kind_at = |kind: Kind| KINDS.iter().position(|&k| k == kind).unwrap_or(0);
        for body in &self.bodies {
            let k = kind_at(body.kind);
            let local = body.place;
            let material = if body.glows {
                let power = crate::lamps::mains_power(self.lights.power(body.light), mains);
                self.glass[k][power as usize]
            } else if body.tint.is_some() && body.finish == Finish::White {
                self.boards[k]
            } else {
                self.iron
            };
            let mesh = if body.kind == Kind::Door {
                self.globe
            } else {
                self.cube
            };
            let at = self.lights.placed()[body.light].mount.x as f32;
            items
                .push(DrawItem::new(mesh, material, piece(at) * local).with_layers(LAYER_OPEN_AIR));
        }
    }

    /// Her deck lights burning now within `deck_lights::REACH` of the eye, as lights in the
    /// world: a door's lamp a point, a lantern a spot across its arc; at her mains' share.
    pub fn lights(
        &self,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
        mains: f32,
    ) -> Vec<LocalLight> {
        let mut out = Vec::new();
        if mains <= 0.0 {
            return out;
        }
        for (index, light) in self.lights.placed().iter().enumerate() {
            if !self.lights.on(index) {
                continue;
            }
            let on = piece(light.mount.x as f32);
            let position = on.transform_point3(glam(light.glass));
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
                    inner_cos: (half * 0.9).cos(),
                    outer_cos: half.cos(),
                }
            }
            None => LightKind::Point,
        };
        LocalLight {
            id: FIRST_ID + index as u64,
            kind,
            position,
            direction: on
                .transform_vector3(glam(deck_lights::facing(light)))
                .normalize_or(Vec3::X),
            color: colour(light.kind),
            intensity: lumens_to_candela(self.lights.lumens(index) * mains),
            range: deck_lights::range(light.kind),
            radius: deck_lights::radius(light.kind),
            shadow: None,
            layers: LAYER_OPEN_AIR,
        }
    }
}

/// How bright a light's glass glows for so many lumens out of it, in nits: a door lamp's well
/// glass its candelas over its disc, a lantern's pane over its face.
fn glass_nits(kind: Kind, lumens: f32) -> f32 {
    let area = if kind == Kind::Door {
        PI * GLASS_RADIUS * GLASS_RADIUS
    } else {
        (deck_light_places::LANTERN_GLASS.x * deck_light_places::LANTERN_GLASS.y) as f32
    };
    lumens / (4.0 * PI) / area
}
