//! Daylight in her rooms through their openings and its bounce (ADR 0045), as HDRP's probe
//! volumes but every frame: openings by Lambert's polygon formula, the bounce as an integrating
//! sphere (`ρ Φ / (S (1 − ρ))`), both as CPU weights over the GPU's nine sky SH coefficients.

use crate::lighting::{sh_basis, Lighting};
use crate::lights::{LightKind, LocalLight};
use crate::LAYER_INSIDE;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// How many rooms and openings a frame lights (the first given; the game hands the rooms
/// nearest the eye first).
pub const MAX_ROOMS: usize = 32;
pub const MAX_APERTURES: usize = 128;

/// The share of the sun falling on an opening that comes into the room (the rest lands on its
/// reveal, or the opening is in the shade of what stands outside it, which the CPU cannot see).
pub const SUN_IN: f32 = 0.6;
/// How much of the sun the clouds take from what comes in, at full cover.
pub const SUN_CLOUD_DIM: f32 = 0.6;
/// The most a lining's albedo is taken as (the sphere's `1 / (1 − ρ)` runs away near 1).
pub const ALBEDO_MOST: f32 = 0.85;
/// How far past its box a lamp still lights a room, metres (a lamp under the deckhead).
pub const LAMP_MARGIN: f32 = 0.3;

/// A room of hers to be lit through its openings: a box in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLight {
    /// The box's frame in the world: its middle and its axes (a rigid motion).
    pub place: Mat4,
    /// Half its size along its own axes, metres.
    pub half: Vec3,
    /// The mean albedo of its lining: walls, floor and deckhead by their areas.
    pub albedo: f32,
}

/// What an opening looks out on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beyond {
    /// The open air: the sky, the sea under the horizon, the sun.
    Open,
    /// Another of the rooms given (its index): its lining's light.
    Room(usize),
}

/// An opening of a room: a rectangle from `corner` along `along` and `up` (world, metres),
/// in or near one of its box's faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aperture {
    /// The room it lets light into (an index of the rooms given).
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub beyond: Beyond,
    /// The share of the light it lets through: 1 open, a pane's glass less, 0 shut.
    pub through: f32,
}

impl Aperture {
    fn area(&self) -> f32 {
        self.along.cross(self.up).length()
    }

    fn middle(&self) -> Vec3 {
        self.corner + 0.5 * (self.along + self.up)
    }
}

/// Light as the lit pass works it out: nine weights over the sky's SH coefficients (`air_sh`)
/// and a colour of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lin {
    pub sky: [f32; 9],
    pub own: Vec3,
}

impl Lin {
    fn add_scaled(&mut self, other: &Lin, k: f32) {
        for (a, b) in self.sky.iter_mut().zip(other.sky) {
            *a += b * k;
        }
        self.own += other.own * k;
    }

    fn scaled(&self, k: f32) -> Lin {
        let mut out = Lin::default();
        out.add_scaled(self, k);
        out
    }

    /// Its value under the sky's coefficients `sh` (rgb each): what the lit pass works out.
    #[cfg(test)]
    pub fn under(&self, sh: &[Vec3; 9]) -> Vec3 {
        let mut c = self.own;
        for (w, s) in self.sky.iter().zip(sh) {
            c += *s * *w;
        }
        c
    }

    fn packed(&self) -> [[f32; 4]; 3] {
        let s = &self.sky;
        [
            [s[0], s[1], s[2], s[3]],
            [s[4], s[5], s[6], s[7]],
            [s[8], self.own.x, self.own.y, self.own.z],
        ]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct RoomU {
    /// The world to the box's own space (centred), by rows.
    rows: [[f32; 4]; 3],
    /// Half its size; w unused.
    half: [f32; 4],
    /// Its first opening and how many.
    span: [u32; 4],
    /// Its lining's radiosity (`Lin`).
    bounce: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ApertureU {
    corner: [f32; 4],
    along: [f32; 4],
    up: [f32; 4],
    /// Its radiance into the room (`Lin`).
    light: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct RoomsU {
    /// How many rooms, how many openings.
    head: [u32; 4],
    rooms: [RoomU; MAX_ROOMS],
    apertures: [ApertureU; MAX_APERTURES],
}

/// The luminous flux a light sends out, lumens (rgb): a point's every way, a spot's over its
/// cone (its soft edge counted half).
fn flux(light: &LocalLight) -> Vec3 {
    let solid = match light.kind {
        LightKind::Point => 4.0 * PI,
        LightKind::Spot {
            inner_cos,
            outer_cos,
        } => 2.0 * PI * (1.0 - 0.5 * (inner_cos + outer_cos)),
    };
    light.color * (light.intensity * solid)
}

/// How deep inside a box (world to its centred space `to_box`, half size `half`) a point
/// lies: the least distance to its faces, negative outside; and how high over its floor.
fn depth_in(to_box: &Mat4, half: Vec3, p: Vec3) -> (f32, f32) {
    let q = to_box.transform_point3(p);
    ((half - q.abs()).min_element(), q.y + half.y)
}

/// How much higher one room's floor under a point is than another's for the point to be in it
/// (a deck): a box may reach up through the deck over it (its cell's top), into the room above.
const FLOOR_OVER: f32 = 1.0;
/// How much deeper in a later room a point must lie to be in it, not in the room before (metres):
/// a lamp on the wall between two lies as deep in each, and float noise must not choose.
const DEPTH_TIE: f32 = 1e-3;

/// Whether a box a point lies `depth` deep in and `over` over its floor is its room before one
/// it lies `best.0` deep in and `best.1` over: a floor it stands on before one it is under, a
/// deck higher before a deck lower, else the deeper by DEPTH_TIE. As `rooms.wgsl`'s `room_before`.
fn before((depth, over): (f32, f32), best: (f32, f32)) -> bool {
    let on = over >= 0.0;
    if on != (best.1 >= 0.0) {
        return on;
    }
    if on && (over - best.1).abs() > FLOOR_OVER {
        return over < best.1;
    }
    depth > best.0 + DEPTH_TIE
}

/// The room of those given (`to_box` their world to centred space) a point is in, taking each
/// `margin` past its faces: as the lit pass looks a face's room up.
fn room_of(to_box: &[Mat4], rooms: &[RoomLight], p: Vec3, margin: f32) -> Option<usize> {
    let mut best: Option<(usize, (f32, f32))> = None;
    for (index, room) in rooms.iter().enumerate() {
        let (depth, over) = depth_in(&to_box[index], room.half, p);
        let held = (depth + margin, over);
        if held.0 > 0.0 && best.is_none_or(|(_, b)| before(held, b)) {
            best = Some((index, held));
        }
    }
    best.map(|(index, _)| index)
}

/// The rooms' light as the lit pass takes it, under `light` (the sun) with these local lights.
/// Rooms past MAX_ROOMS and openings past MAX_APERTURES, or naming rooms not given, are left
/// out; the openings are grouped by room, each room's in the order given.
pub(crate) fn pack(
    rooms: &[RoomLight],
    apertures: &[Aperture],
    lamps: &[LocalLight],
    light: &Lighting,
) -> RoomsU {
    let mut u = RoomsU::zeroed();
    let (lins, kept) = work_out(rooms, apertures, lamps, light);
    let n = lins.rooms.len();
    let mut next = 0usize;
    for (index, room) in rooms.iter().take(n).enumerate() {
        let to_box = room.place.inverse();
        let first = next;
        for (k, a) in kept.iter().enumerate() {
            if a.room != index || next >= MAX_APERTURES {
                continue;
            }
            u.apertures[next] = ApertureU {
                corner: a.corner.extend(0.0).into(),
                along: a.along.extend(0.0).into(),
                up: a.up.extend(0.0).into(),
                light: lins.apertures[k].packed(),
            };
            next += 1;
        }
        u.rooms[index] = RoomU {
            rows: [
                to_box.row(0).into(),
                to_box.row(1).into(),
                to_box.row(2).into(),
            ],
            half: room.half.extend(0.0).into(),
            span: [first as u32, (next - first) as u32, 0, 0],
            bounce: lins.rooms[index].packed(),
        };
    }
    u.head = [n as u32, next as u32, 0, 0];
    u
}

/// Whether an opening lets light through between the first `rooms` rooms (or out of them).
fn lit(a: &Aperture, rooms: usize) -> bool {
    a.room < rooms
        && a.through > 0.0
        && a.area() > 1e-6
        && match a.beyond {
            Beyond::Open => true,
            Beyond::Room(other) => other < rooms && other != a.room,
        }
}

/// How many rooms, and how many openings that would let light through, are left out for want
/// of room in the GPU's tables.
pub(crate) fn dropped(rooms: &[RoomLight], apertures: &[Aperture]) -> (u32, u32) {
    let n = rooms.len().min(MAX_ROOMS);
    let wanted = apertures.iter().filter(|a| lit(a, rooms.len())).count();
    let kept = apertures.iter().filter(|a| lit(a, n)).count();
    let left = wanted - kept.min(MAX_APERTURES);
    ((rooms.len() - n) as u32, left as u32)
}

/// Each room's radiosity and each kept opening's radiance, as `Lin`s.
pub(crate) struct Lins {
    pub rooms: Vec<Lin>,
    pub apertures: Vec<Lin>,
}

/// The rooms' and openings' light (`Lins`) and the openings kept (those naming rooms given,
/// open, of some size).
pub(crate) fn work_out(
    rooms: &[RoomLight],
    apertures: &[Aperture],
    lamps: &[LocalLight],
    light: &Lighting,
) -> (Lins, Vec<Aperture>) {
    let n = rooms.len().min(MAX_ROOMS);
    let rooms = &rooms[..n];
    let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
    let kept: Vec<Aperture> = apertures.iter().filter(|a| lit(a, n)).copied().collect();

    // Each room's own light coming in: the sky through its openings onto the open air, the
    // sun through those that face it, its lamps.
    let sun_to = light.sun_dir.normalize_or_zero();
    let sun = light.sun_color * SUN_IN * (1.0 - SUN_CLOUD_DIM * light.cloud_cover.clamp(0.0, 1.0));
    let mut own = vec![Lin::default(); n];
    // Each opening's way out of its room.
    let out_of: Vec<Vec3> = kept
        .iter()
        .map(|a| {
            let normal = a.along.cross(a.up).normalize_or_zero();
            let into = rooms[a.room].place.w_axis.truncate() - a.middle();
            if normal.dot(into) > 0.0 {
                -normal
            } else {
                normal
            }
        })
        .collect();
    for (a, out) in kept.iter().zip(&out_of) {
        if a.beyond != Beyond::Open {
            continue;
        }
        let area = a.area() * a.through;
        let basis = sh_basis(*out);
        let room = &mut own[a.room];
        for (w, b) in room.sky.iter_mut().zip(basis) {
            *w += area * b;
        }
        room.own += sun * (area * out.dot(sun_to).max(0.0));
    }
    for lamp in lamps.iter().filter(|l| l.layers & LAYER_INSIDE != 0) {
        if let Some(index) = room_of(&to_box, rooms, lamp.position, LAMP_MARGIN) {
            own[index].own += flux(lamp);
        }
    }

    // The sphere's gain: radiosity per lumen coming in.
    let gain: Vec<f32> = rooms
        .iter()
        .map(|r| {
            let s = 2.0 * r.half;
            let area = 2.0 * (s.x * s.y + s.y * s.z + s.x * s.z);
            let rho = r.albedo.clamp(0.0, ALBEDO_MOST);
            rho / (area.max(1e-3) * (1.0 - rho))
        })
        .collect();
    let first: Vec<Lin> = own.iter().zip(&gain).map(|(l, g)| l.scaled(*g)).collect();
    // One step of the light carried on through the doorways between rooms: a doorway onto a
    // room sends as much as that room's lining shines.
    let mut carried = own.clone();
    for a in &kept {
        if let Beyond::Room(other) = a.beyond {
            carried[a.room].add_scaled(&first[other], a.area() * a.through);
        }
    }
    let bounce: Vec<Lin> = carried
        .iter()
        .zip(&gain)
        .map(|(l, g)| l.scaled(*g))
        .collect();
    let lit: Vec<Lin> = kept
        .iter()
        .zip(&out_of)
        .map(|(a, out)| match a.beyond {
            Beyond::Open => Lin {
                sky: sh_basis(*out).map(|b| b * a.through / PI),
                own: Vec3::ZERO,
            },
            Beyond::Room(other) => bounce[other].scaled(a.through / PI),
        })
        .collect();
    (
        Lins {
            rooms: bounce,
            apertures: lit,
        },
        kept,
    )
}

/// The rooms of the next frames and their openings, kept until replaced.
pub(crate) struct RoomsGpu {
    pub buffer: wgpu::Buffer,
    pub rooms: Vec<RoomLight>,
    pub apertures: Vec<Aperture>,
    /// Whether the buffer holds nothing to light (so an empty frame writes it once).
    empty_written: bool,
}

impl RoomsGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rooms"),
                size: std::mem::size_of::<RoomsU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                // Zeroed: no rooms.
                mapped_at_creation: false,
            }),
            rooms: Vec::new(),
            apertures: Vec::new(),
            empty_written: true,
        }
    }

    /// Write this frame's rooms under `light` with the frame's local lights.
    pub fn write(&mut self, queue: &wgpu::Queue, light: &Lighting, lamps: &[LocalLight]) {
        if self.rooms.is_empty() {
            if !self.empty_written {
                queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&[0u32; 4]));
                self.empty_written = true;
            }
            return;
        }
        let u = pack(&self.rooms, &self.apertures, lamps, light);
        // Only as far as the openings used.
        let used = std::mem::offset_of!(RoomsU, apertures)
            + u.head[1] as usize * std::mem::size_of::<ApertureU>();
        queue.write_buffer(&self.buffer, 0, &bytemuck::bytes_of(&u)[..used]);
        self.empty_written = false;
    }
}

/// The sky's irradiance on a face of normal `n` under SH coefficients `sh`, as the shaders'
/// `sh_irradiance` works it out (without its clamp).
#[cfg(test)]
fn sh_irradiance(sh: &[Vec3; 9], n: Vec3) -> Vec3 {
    let b = sh_basis(n);
    sh.iter().zip(b).fold(Vec3::ZERO, |c, (s, b)| c + *s * b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn room(at: Vec3, half: Vec3) -> RoomLight {
        RoomLight {
            place: Mat4::from_translation(at),
            half,
            albedo: 0.5,
        }
    }

    /// A sky brighter overhead than at the horizon, in the shaders' basis.
    fn sky() -> [Vec3; 9] {
        let mut sh = [Vec3::ZERO; 9];
        sh[0] = Vec3::new(30_000.0, 32_000.0, 38_000.0);
        sh[1] = Vec3::new(12_000.0, 13_000.0, 16_000.0);
        sh
    }

    fn noon() -> Lighting {
        Lighting::from_sun_elevation(38.0, 0.0)
    }

    /// A doorway 1.1 by 2 in the box's x = +2 face, looking out along +x.
    fn door(room: usize, beyond: Beyond) -> Aperture {
        Aperture {
            room,
            corner: Vec3::new(2.0, -1.2, -0.55),
            along: Vec3::new(0.0, 0.0, 1.1),
            up: Vec3::new(0.0, 2.0, 0.0),
            beyond,
            through: 1.0,
        }
    }

    #[test]
    fn the_uniform_is_laid_out_as_the_shader_reads_it() {
        assert_eq!(std::mem::size_of::<RoomU>(), 128);
        assert_eq!(std::mem::size_of::<ApertureU>(), 96);
        assert_eq!(
            std::mem::size_of::<RoomsU>(),
            16 + 128 * MAX_ROOMS + 96 * MAX_APERTURES
        );
        assert!(std::mem::size_of::<RoomsU>() <= 65_536);
    }

    #[test]
    fn an_opening_onto_the_open_air_shines_as_the_sky_looking_out_through_it() {
        let rooms = [room(Vec3::ZERO, Vec3::new(2.0, 1.25, 1.5))];
        let (lins, kept) = work_out(&rooms, &[door(0, Beyond::Open)], &[], &noon());
        assert_eq!(kept.len(), 1);
        let sh = sky();
        let seen = lins.apertures[0].under(&sh);
        let looking_out = sh_irradiance(&sh, Vec3::X) / PI;
        assert!(
            (seen - looking_out).length() < 1e-3 * looking_out.length(),
            "{seen} {looking_out}"
        );
    }

    #[test]
    fn a_room_bounces_what_comes_in_as_an_integrating_sphere() {
        let half = Vec3::new(2.0, 1.25, 1.5);
        let rooms = [room(Vec3::ZERO, half)];
        // The sun straight down: none comes in through a doorway in a wall.
        let mut light = noon();
        light.sun_dir = Vec3::Y;
        let (lins, _) = work_out(&rooms, &[door(0, Beyond::Open)], &[], &light);
        let sh = sky();
        let s = 2.0 * half;
        let area = 2.0 * (s.x * s.y + s.y * s.z + s.x * s.z);
        let through = 1.1 * 2.0 * sh_irradiance(&sh, Vec3::X);
        let expected = through * 0.5 / (area * 0.5);
        let got = lins.rooms[0].under(&sh);
        assert!(
            (got - expected).length() < 1e-3 * expected.length(),
            "{got} {expected}"
        );
    }

    #[test]
    fn the_sun_comes_in_only_through_openings_facing_it() {
        let rooms = [room(Vec3::ZERO, Vec3::new(2.0, 1.25, 1.5))];
        let dark = [Vec3::ZERO; 9];
        let mut facing = noon();
        facing.sun_dir = Vec3::new(1.0, 1.0, 0.0).normalize();
        let (lins, _) = work_out(&rooms, &[door(0, Beyond::Open)], &[], &facing);
        assert!(lins.rooms[0].under(&dark).x > 0.0);
        let mut behind = facing.clone();
        behind.sun_dir = Vec3::new(-1.0, 1.0, 0.0).normalize();
        let (lins, _) = work_out(&rooms, &[door(0, Beyond::Open)], &[], &behind);
        assert_eq!(lins.rooms[0].under(&dark), Vec3::ZERO);
    }

    #[test]
    fn a_rooms_lamps_light_its_lining_and_none_other() {
        let rooms = [
            room(Vec3::ZERO, Vec3::new(2.0, 1.25, 1.5)),
            room(Vec3::new(10.0, 0.0, 0.0), Vec3::new(2.0, 1.25, 1.5)),
        ];
        let lamp = LocalLight {
            id: 1,
            kind: LightKind::Point,
            position: Vec3::new(0.5, 1.2, 0.0),
            direction: Vec3::NEG_Y,
            color: Vec3::ONE,
            intensity: 100.0,
            range: 8.0,
            radius: 0.05,
            shadow: None,
            layers: LAYER_INSIDE,
        };
        let dark = [Vec3::ZERO; 9];
        let (lins, _) = work_out(&rooms, &[], &[lamp], &noon());
        assert!(lins.rooms[0].under(&dark).x > 0.0);
        assert_eq!(lins.rooms[1].under(&dark), Vec3::ZERO);
        // A lamp in the open air lights no room.
        let open = LocalLight {
            layers: crate::LAYER_OPEN_AIR,
            ..lamp
        };
        let (lins, _) = work_out(&rooms, &[], &[open], &noon());
        assert_eq!(lins.rooms[0].under(&dark), Vec3::ZERO);
    }

    #[test]
    fn a_doorway_between_rooms_carries_the_lit_ones_light_on() {
        let half = Vec3::new(2.0, 1.25, 1.5);
        let rooms = [room(Vec3::ZERO, half), room(Vec3::new(4.0, 0.0, 0.0), half)];
        let mut light = noon();
        light.sun_dir = Vec3::Y;
        let open = Aperture {
            corner: Vec3::new(-2.0, -1.2, -0.55),
            ..door(0, Beyond::Open)
        };
        let between = [door(1, Beyond::Room(0)), door(0, Beyond::Room(1))];
        let mut all = vec![open];
        all.extend(between);
        let (lins, kept) = work_out(&rooms, &all, &[], &light);
        assert_eq!(kept.len(), 3);
        let sh = sky();
        let lit = lins.rooms[0].under(&sh);
        let next = lins.rooms[1].under(&sh);
        assert!(next.x > 0.0 && next.x < lit.x, "{lit} {next}");
        // The doorway seen from the dark room shines as the lit room's lining.
        let doorway = lins.apertures[1].under(&sh);
        assert!(
            (doorway - lit / PI).length() < 1e-3 * lit.length(),
            "{doorway} {lit}"
        );
    }

    #[test]
    fn openings_naming_no_room_given_or_shut_are_left_out() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE)];
        let shut = Aperture {
            through: 0.0,
            ..door(0, Beyond::Open)
        };
        let (_, kept) = work_out(
            &rooms,
            &[door(3, Beyond::Open), door(0, Beyond::Room(5)), shut],
            &[],
            &noon(),
        );
        assert!(kept.is_empty());
    }

    #[test]
    fn the_openings_are_grouped_by_room_and_capped() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE), room(Vec3::X * 5.0, Vec3::ONE)];
        let mut given = Vec::new();
        for k in 0..MAX_APERTURES + 10 {
            given.push(door(k % 2, Beyond::Open));
        }
        let u = pack(&rooms, &given, &[], &noon());
        assert_eq!(u.head, [2, MAX_APERTURES as u32, 0, 0]);
        assert_eq!(u.rooms[0].span[0], 0);
        assert_eq!(u.rooms[1].span[0], u.rooms[0].span[1]);
        assert_eq!(
            u.rooms[0].span[1] + u.rooms[1].span[1],
            MAX_APERTURES as u32
        );
    }

    #[test]
    fn what_is_capped_is_counted() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE), room(Vec3::X * 5.0, Vec3::ONE)];
        let given: Vec<Aperture> = (0..MAX_APERTURES + 10)
            .map(|k| door(k % 2, Beyond::Open))
            .collect();
        assert_eq!(dropped(&rooms, &given), (0, 10));
        assert_eq!(dropped(&rooms, &given[..4]), (0, 0));
        // Past MAX_ROOMS, a room and its openings are dropped; a shut opening never counts.
        let many = vec![room(Vec3::ZERO, Vec3::ONE); MAX_ROOMS + 2];
        let shut = Aperture {
            through: 0.0,
            ..door(MAX_ROOMS, Beyond::Open)
        };
        let doors = [
            door(0, Beyond::Open),
            door(MAX_ROOMS + 1, Beyond::Open),
            shut,
        ];
        assert_eq!(dropped(&many, &doors), (2, 1));
    }

    /// A room under a saloon whose box reaches up through the deck to its cell's top, and the
    /// saloon over it: a point on the saloon's floor or a lamp in it is the saloon's, one under
    /// the deck the room's; two rooms side by side on one deck share as before, the deeper.
    #[test]
    fn a_point_is_in_the_room_whose_floor_it_stands_over() {
        let below = room(Vec3::new(0.0, 2.5, 0.0), Vec3::new(3.0, 2.5, 0.6));
        let saloon = room(Vec3::new(0.0, 3.8, 0.0), Vec3::new(4.0, 1.2, 3.0));
        let rooms = [below, saloon];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        let at = |p: Vec3| room_of(&to_box, &rooms, p, 0.3);
        assert_eq!(
            at(Vec3::new(0.0, 2.7, 0.0)),
            Some(1),
            "on the saloon's floor"
        );
        assert_eq!(
            at(Vec3::new(0.0, 4.7, 0.0)),
            Some(1),
            "a lamp under its deckhead"
        );
        assert_eq!(
            at(Vec3::new(0.0, 2.4, 0.0)),
            Some(0),
            "under the deck between"
        );
        assert_eq!(at(Vec3::new(0.0, 0.1, 0.0)), Some(0), "on the room's floor");

        let left = room(Vec3::new(-1.0, 1.2, 0.0), Vec3::new(1.0, 1.2, 1.0));
        let right = room(Vec3::new(1.1, 1.2, 0.0), Vec3::new(1.1, 1.2, 1.0));
        let rooms = [left, right];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        let at = |p: Vec3| room_of(&to_box, &rooms, p, 0.3);
        assert_eq!(at(Vec3::new(-0.1, 0.1, 0.0)), Some(0));
        assert_eq!(at(Vec3::new(0.1, 0.1, 0.0)), Some(1));
    }

    /// A lamp on the wall between two rooms of one deck lies as deep in either: float noise in a
    /// frame's matrices must not hand its light to one room, then the other (a wall blinking).
    #[test]
    fn a_tie_between_rooms_of_one_deck_goes_the_same_way_every_frame() {
        let rooms = [
            room(Vec3::new(-1.0, 1.2, 0.0), Vec3::new(1.0, 1.2, 1.0)),
            room(Vec3::new(1.0, 1.2, 0.0), Vec3::new(1.0, 1.2, 1.0)),
        ];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        for noise in [-2e-5, -1e-6, 0.0, 1e-6, 2e-5] {
            let lamp = Vec3::new(noise, 2.2, 0.0);
            assert_eq!(
                room_of(&to_box, &rooms, lamp, LAMP_MARGIN),
                Some(0),
                "{noise}"
            );
        }
    }

    #[test]
    fn a_turned_room_is_found_in_its_own_frame() {
        let place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(0.7), Vec3::new(3.0, 1.0, -2.0));
        let to_box = place.inverse();
        let half = Vec3::new(2.0, 1.0, 0.5);
        let inside = place.transform_point3(Vec3::new(1.9, 0.0, 0.0));
        let outside = place.transform_point3(Vec3::new(0.0, 0.0, 0.6));
        assert!(depth_in(&to_box, half, inside).0 > 0.0);
        assert!(depth_in(&to_box, half, outside).0 < 0.0);
        assert!((depth_in(&to_box, half, inside).1 - 1.0).abs() < 1e-4);
        let rows = [to_box.row(0), to_box.row(1), to_box.row(2)];
        let p = inside.extend(1.0);
        let q = Vec3::new(rows[0].dot(p), rows[1].dot(p), rows[2].dot(p));
        assert!((q - Vec3::new(1.9, 0.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn it_is_deterministic() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE)];
        let a = pack(&rooms, &[door(0, Beyond::Open)], &[], &noon());
        let b = pack(&rooms, &[door(0, Beyond::Open)], &[], &noon());
        assert_eq!(bytemuck::bytes_of(&a), bytemuck::bytes_of(&b));
    }
}
