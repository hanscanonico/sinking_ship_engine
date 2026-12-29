//! Daylight in her rooms (ADR 0045): openings by Lambert's formula, bounce as integrating sphere.

use crate::lighting::{sh_basis, Lighting};
use crate::lights::{LightKind, LocalLight};
use crate::LAYER_INSIDE;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// The first given are lit; the game hands the rooms nearest the eye first.
pub const MAX_ROOMS: usize = 64;
pub const MAX_APERTURES: usize = 256;
const _: () = assert!(MAX_ROOMS <= crate::lights::ROOM_BITS);

/// The rest lands on its reveal, or is shaded by what stands outside, which the CPU cannot see.
const SUN_IN: f32 = 0.6;
const SUN_CLOUD_DIM: f32 = 0.6;
/// The sphere's `1 / (1 − ρ)` runs away near 1.
const ALBEDO_MOST: f32 = 0.85;
/// Metres past its box: a lamp under the deckhead.
const LAMP_MARGIN: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLight {
    /// A rigid motion: the box's middle and axes.
    pub place: Mat4,
    pub half: Vec3,
    /// Walls, floor and deckhead by their areas.
    pub albedo: f32,
    /// Shut off from the boxes it stands in: what it holds is in it, the first given winning.
    pub apart: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beyond {
    Open,
    Room(usize),
}

/// A rectangle from `corner` along `along` and `up` (world, metres), near one of its box's faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aperture {
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub beyond: Beyond,
    /// 1 open, a pane's glass less, 0 shut.
    pub through: f32,
    /// Metres either side over which the two rooms' light runs together; 0 with a wall round it.
    pub blend: f32,
}

impl Aperture {
    fn area(&self) -> f32 {
        self.along.cross(self.up).length()
    }

    fn middle(&self) -> Vec3 {
        self.corner + 0.5 * (self.along + self.up)
    }
}

/// Nine weights over the sky's SH coefficients (`air_sh`) and a colour of its own.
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
    /// The world to the box's centred space, by rows.
    rows: [[f32; 4]; 3],
    half: [f32; 4],
    /// Its first opening and how many.
    span: [u32; 4],
    bounce: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ApertureU {
    /// w: its blend, metres.
    corner: [f32; 4],
    /// w: the room beyond.
    along: [f32; 4],
    /// w: 1 onto the open air.
    up: [f32; 4],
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

/// Lumens (rgb); a spot's soft edge counted half.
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

/// The least distance to its faces (negative outside), and the height over its floor.
fn depth_in(to_box: &Mat4, half: Vec3, p: Vec3) -> (f32, f32) {
    let q = to_box.transform_point3(p);
    ((half - q.abs()).min_element(), q.y + half.y)
}

/// A deck: a box may reach up through the deck over it, into the room above.
const FLOOR_OVER: f32 = 1.0;
/// Metres: a lamp on the wall between two lies as deep in each, and float noise must not choose.
const DEPTH_TIE: f32 = 1e-3;

/// Metres past a box's face a point still counts as in it, not reached by its margin alone.
const IN_BY: f32 = 0.05;

/// In its box, a floor stood on, the higher deck, the deeper; as `rooms.wgsl`'s `room_before`.
fn before((depth, over): (f32, f32), best: (f32, f32), margin: f32) -> bool {
    let within = depth > margin - IN_BY;
    if within != (best.0 > margin - IN_BY) {
        return within;
    }
    let on = over >= 0.0;
    if on != (best.1 >= 0.0) {
        return on;
    }
    if on && (over - best.1).abs() > FLOOR_OVER {
        return over < best.1;
    }
    depth > best.0 + DEPTH_TIE
}

/// As the lit pass looks a face's room up.
fn room_of(to_box: &[Mat4], rooms: &[RoomLight], p: Vec3, margin: f32) -> Option<usize> {
    let mut best: Option<(usize, (f32, f32))> = None;
    for (index, room) in rooms.iter().enumerate() {
        let (depth, over) = depth_in(&to_box[index], room.half, p);
        if room.apart {
            if depth > -IN_BY {
                return Some(index);
            }
            continue;
        }
        let held = (depth + margin, over);
        if held.0 > 0.0 && best.is_none_or(|(_, b)| before(held, b, margin)) {
            best = Some((index, held));
        }
    }
    best.map(|(index, _)| index)
}

/// The openings grouped by room, each room's in the order given; what is past the caps left out.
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
            let (blend, other, open) = match a.beyond {
                Beyond::Open => (0.0, 0.0, 1.0),
                Beyond::Room(other) => (a.blend.max(0.0), other as f32, 0.0),
            };
            u.apertures[next] = ApertureU {
                corner: a.corner.extend(blend).into(),
                along: a.along.extend(other).into(),
                up: a.up.extend(open).into(),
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
            half: room.half.extend(f32::from(room.apart)).into(),
            span: [first as u32, (next - first) as u32, 0, 0],
            bounce: lins.rooms[index].packed(),
        };
    }
    u.head = [n as u32, next as u32, 0, 0];
    u
}

fn lit(a: &Aperture, rooms: usize) -> bool {
    a.room < rooms
        && a.through > 0.0
        && a.area() > 1e-6
        && match a.beyond {
            Beyond::Open => true,
            Beyond::Room(other) => other < rooms && other != a.room,
        }
}

/// Rooms and lit openings left out for want of room in the GPU's tables.
pub(crate) fn dropped(rooms: &[RoomLight], apertures: &[Aperture]) -> (u32, u32) {
    let n = rooms.len().min(MAX_ROOMS);
    let wanted = apertures.iter().filter(|a| lit(a, rooms.len())).count();
    let kept = apertures.iter().filter(|a| lit(a, n)).count();
    let left = wanted - kept.min(MAX_APERTURES);
    ((rooms.len() - n) as u32, left as u32)
}

/// Each room's radiosity and each kept opening's radiance.
pub(crate) struct Lins {
    pub rooms: Vec<Lin>,
    pub apertures: Vec<Lin>,
}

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

    let falling = light.falling();
    let sun_to = falling.toward.normalize_or_zero();
    let sun = falling.color * SUN_IN * (1.0 - SUN_CLOUD_DIM * light.cloud_cover.clamp(0.0, 1.0));
    let mut own = vec![Lin::default(); n];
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
    for lamp in lamps
        .iter()
        .filter(|l| l.bounces && l.layers & LAYER_INSIDE != 0)
    {
        if let Some(index) = room_of(&to_box, rooms, lamp.position, LAMP_MARGIN) {
            own[index].own += flux(lamp);
        }
    }

    // Radiosity per lumen coming in.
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
    // One bounce through doorways: a doorway sends as much as the room beyond's lining shines.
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

pub(crate) struct RoomsGpu {
    pub buffer: wgpu::Buffer,
    pub rooms: Vec<RoomLight>,
    pub apertures: Vec<Aperture>,
    /// So an empty frame writes it once.
    empty_written: bool,
}

impl RoomsGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rooms"),
                size: std::mem::size_of::<RoomsU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            rooms: Vec::new(),
            apertures: Vec::new(),
            empty_written: true,
        }
    }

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

/// As the shaders' `sh_irradiance`, without its clamp.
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
            apart: false,
        }
    }

    fn sky() -> [Vec3; 9] {
        let mut sh = [Vec3::ZERO; 9];
        sh[0] = Vec3::new(30_000.0, 32_000.0, 38_000.0);
        sh[1] = Vec3::new(12_000.0, 13_000.0, 16_000.0);
        sh
    }

    fn noon() -> Lighting {
        Lighting::from_sun_elevation(38.0, 0.0)
    }

    fn door(room: usize, beyond: Beyond) -> Aperture {
        Aperture {
            room,
            corner: Vec3::new(2.0, -1.2, -0.55),
            along: Vec3::new(0.0, 0.0, 1.1),
            up: Vec3::new(0.0, 2.0, 0.0),
            beyond,
            through: 1.0,
            blend: 0.0,
        }
    }

    #[test]
    fn the_lit_pass_with_her_rooms_in_it_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(&crate::wgsl::source("pbr"))
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&crate::wgsl::source("pbr"))));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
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
        let mut behind = facing;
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
            bounces: true,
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
        // Nor one carried with the eye, or each box it crossed into would light up.
        let carried = LocalLight {
            bounces: false,
            ..lamp
        };
        let (lins, _) = work_out(&rooms, &[], &[carried], &noon());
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
    fn a_seam_is_packed_with_its_blend_and_the_room_past_it() {
        let half = Vec3::new(2.0, 1.25, 1.5);
        let rooms = [room(Vec3::ZERO, half), room(Vec3::new(4.0, 0.0, 0.0), half)];
        let seam = Aperture {
            blend: 3.0,
            ..door(1, Beyond::Room(0))
        };
        // A blend on an opening onto the open air means nothing: there is no room past it.
        let open = Aperture {
            blend: 3.0,
            ..door(0, Beyond::Open)
        };
        let all = [open, door(0, Beyond::Room(1)), seam];
        let u = pack(&rooms, &all, &[], &noon());
        assert_eq!(u.head, [2, 3, 0, 0]);
        let w = |k: usize| {
            [
                u.apertures[k].corner[3],
                u.apertures[k].along[3],
                u.apertures[k].up[3],
            ]
        };
        assert_eq!(w(0), [0.0, 0.0, 1.0], "onto the open air");
        assert_eq!(w(1), [0.0, 1.0, 0.0], "a doorway into room 1");
        assert_eq!(w(2), [3.0, 0.0, 0.0], "a seam with room 0");
    }

    #[test]
    fn openings_naming_no_room_given_or_shut_are_left_out() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE)];
        let shut = Aperture {
            through: 0.0,
            blend: 0.0,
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

        // The last room loses its own, though the first's are given after them.
        given.sort_by_key(|a| std::cmp::Reverse(a.room));
        let (all, most) = (given.len() as u32 / 2, MAX_APERTURES as u32);
        let u = pack(&rooms, &given, &[], &noon());
        assert_eq!([0, 1].map(|k| u.rooms[k].span[1]), [all, most - all]);
    }

    #[test]
    fn what_is_capped_is_counted() {
        let rooms = [room(Vec3::ZERO, Vec3::ONE), room(Vec3::X * 5.0, Vec3::ONE)];
        let given: Vec<Aperture> = (0..MAX_APERTURES + 10)
            .map(|k| door(k % 2, Beyond::Open))
            .collect();
        assert_eq!(dropped(&rooms, &given), (0, 10));
        assert_eq!(dropped(&rooms, &given[..4]), (0, 0));
        // A shut opening never counts.
        let many = vec![room(Vec3::ZERO, Vec3::ONE); MAX_ROOMS + 2];
        let shut = Aperture {
            through: 0.0,
            blend: 0.0,
            ..door(MAX_ROOMS, Beyond::Open)
        };
        let doors = [
            door(0, Beyond::Open),
            door(MAX_ROOMS + 1, Beyond::Open),
            shut,
        ];
        assert_eq!(dropped(&many, &doors), (2, 1));
    }

    /// The room below's box reaches up through the deck into the saloon.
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

    /// ADR 0260: a court two decks high, a passage a deck up beyond its wall.
    #[test]
    fn a_tall_rooms_wall_is_in_it_beside_a_room_a_deck_higher() {
        let court = room(Vec3::new(0.0, 2.5, 0.0), Vec3::new(4.5, 2.5, 3.0));
        let passage = room(Vec3::new(0.0, 3.7, -3.6), Vec3::new(4.5, 1.2, 0.6));
        let rooms = [court, passage];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        let at = |p: Vec3| room_of(&to_box, &rooms, p, 0.3);
        for off in [0.1, 0.13, 0.2, 0.29] {
            let wall = Vec3::new(0.0, 3.5, -3.0 + off);
            assert_eq!(at(wall), Some(0), "{off} m off the passage's box");
        }
        assert_eq!(at(Vec3::new(0.0, 3.5, -3.1)), Some(1), "in the passage");
        assert_eq!(
            at(Vec3::new(0.0, 1.0, -2.9)),
            Some(0),
            "under the passage's deck"
        );
        // The saloon's floor over a box that reaches up through it is still the saloon's.
        let below = room(Vec3::new(0.0, 2.5, 0.0), Vec3::new(3.0, 2.5, 0.6));
        let saloon = room(Vec3::new(0.0, 3.8, 0.0), Vec3::new(4.0, 1.2, 3.0));
        let rooms = [below, saloon];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        let at = |p: Vec3| room_of(&to_box, &rooms, p, 0.3);
        assert_eq!(at(Vec3::new(2.9, 2.7, 0.0)), Some(1));
    }

    /// A lift's shaft up through a hall, its car in it (ADR 0392).
    #[test]
    fn what_stands_in_a_box_apart_is_in_no_other_and_nothing_outside_it_is() {
        let apart = |at, half| RoomLight {
            apart: true,
            ..room(at, half)
        };
        let car = apart(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.9, 1.1, 0.9));
        let shaft = apart(Vec3::new(0.0, 5.0, 0.0), Vec3::new(1.0, 5.0, 1.0));
        let hall = room(Vec3::new(0.0, 5.2, 0.0), Vec3::new(6.0, 1.2, 6.0));
        let rooms = [car, shaft, hall];
        let to_box: Vec<Mat4> = rooms.iter().map(|r| r.place.inverse()).collect();
        let at = |p: Vec3| room_of(&to_box, &rooms, p, 0.3);
        assert_eq!(at(Vec3::new(0.0, 5.0, 0.0)), Some(1), "over its car");
        assert_eq!(at(Vec3::new(0.0, 3.9, 0.0)), Some(0), "in its car");
        assert_eq!(at(Vec3::new(0.96, 3.0, 0.0)), Some(1), "beside its car");
        assert_eq!(at(Vec3::new(1.2, 5.0, 0.0)), Some(2), "its wall's far face");
        assert_eq!(at(Vec3::new(1.2, 2.0, 0.0)), None, "under the hall");
        assert_eq!(
            pack(&rooms, &[], &[], &noon()).rooms.map(|r| r.half[3])[..3],
            [1.0, 1.0, 0.0]
        );
    }

    /// Else float noise hands a wall lamp's light to one room, then the other: a wall blinking.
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
