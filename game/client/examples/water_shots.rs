//! Her water flowing (ADR 0055) in a room, each shot twice `GAP` apart to see it move.
//! ```sh
//! cargo run --profile play -p last_one_dry --example water_shots -- [out_dir [width height]] [old] [fast]
//! ```

use drawing::pour_spray::{Foot, PourSpray};
use drawing::{inner_pours, pour_body};
use glam::{Mat4, Vec2, Vec3, Vec4};
use last_one_dry::sinking::water_look::*;
use shoal_render::*;

/// The room runs x from -LONG to LONG, z from -WIDE to WIDE.
const LEVEL: f32 = 0.6;
const LONG: f32 = 4.0;
const WIDE: f32 = 2.5;
const TALL: f32 = 2.6;
/// The door is in the end wall at x = -LONG; the sea comes through it at JET m/s.
const DOOR_Z: f32 = 0.8;
const DOOR: f32 = 1.0;
const JET: f32 = 2.5;
/// A second fall, across what stands in its way: a ledge, a post, a sloping pipe.
const BLOCKED: Vec3 = Vec3::new(-1.2, (TALL + LEVEL) * 0.5, -1.4);
/// POURED in m³ a second.
const HATCH: Vec2 = Vec2::new(1.5, -0.8);
const POURED: f64 = 1.5;
/// Seconds of the match.
const GAP: f32 = 0.25;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "captures/water".into());
    let width: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(960);
    let height: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(540);
    let old = args.iter().any(|a| a == "old");
    let fast = args.iter().any(|a| a == "fast");
    std::fs::create_dir_all(&out).expect("out dir");

    last_one_dry::keep_shaders();
    let ctx = GpuContext::new(None).expect("a GPU");
    let mut r = Renderer::new(ctx, width, height, shoal_render::pool_per_core());
    r.exposure = Exposure::Fixed { ev100: 13.5 };
    if fast {
        r.antialias = Antialias::Fxaa;
        r.indirect.reflections = false;
        r.indirect.bounce = false;
    }

    let plank = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.30, 0.20, 0.13, 1.0),
        roughness: 0.7,
        ..Default::default()
    });
    let paint = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.62, 0.58, 0.50, 1.0),
        roughness: 0.6,
        ..Default::default()
    });
    let (water, fall, froth) = if old {
        let opaque = |r: &mut Renderer, colour: [f32; 3], roughness: f32| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(colour[0], colour[1], colour[2], 1.0),
                roughness,
                casts_shadow: false,
                ..Default::default()
            })
        };
        (
            r.add_material(&MaterialDesc {
                surface: Surface::Water(Water::MURKY),
                ..sheet_look()
            }),
            opaque(&mut r, [0.20, 0.31, 0.32], 0.3),
            opaque(&mut r, [0.69, 0.74, 0.74], 0.7),
        )
    } else {
        (
            r.add_material(&sheet_look()),
            r.add_material(&fall_look()),
            r.add_material(&froth_look(true)),
        )
    };

    // No wall where the eyes look in from; deckhead over the far half, the hatch's side open.
    let mut room = MeshData::default();
    let floor_y = 0.0;
    slab(
        &mut room,
        Vec3::new(-LONG, floor_y - 0.1, -WIDE),
        Vec3::new(LONG, floor_y, WIDE),
    );
    slab(
        &mut room,
        Vec3::new(-LONG, 0.0, -WIDE - 0.1),
        Vec3::new(LONG, TALL, -WIDE),
    );
    slab(
        &mut room,
        Vec3::new(-LONG - 0.1, 0.0, -WIDE),
        Vec3::new(-LONG, TALL, DOOR_Z - DOOR * 0.5),
    );
    slab(
        &mut room,
        Vec3::new(-LONG - 0.1, 0.0, DOOR_Z + DOOR * 0.5),
        Vec3::new(-LONG, TALL, WIDE),
    );
    slab(
        &mut room,
        Vec3::new(-LONG - 0.1, LEVEL + 1.0, DOOR_Z - DOOR * 0.5),
        Vec3::new(-LONG, TALL, DOOR_Z + DOOR * 0.5),
    );
    slab(
        &mut room,
        Vec3::new(LONG, 0.0, -WIDE),
        Vec3::new(LONG + 0.1, TALL, WIDE),
    );
    let by = |x: f32, y: f32, z: f32| Vec3::new(BLOCKED.x + x, y, BLOCKED.z + z);
    slab(&mut room, by(-1.1, 1.3, -0.5), by(-0.35, 1.4, 0.5));
    slab(&mut room, by(-0.05, 0.0, -0.07), by(0.09, TALL, 0.07));
    for k in 0..24 {
        let (x, y) = (0.3 + 0.03 * k as f32, 1.0 + 0.02 * k as f32);
        slab(&mut room, by(x, y, -0.05), by(x + 0.035, y + 0.1, 0.05));
    }
    let room_mesh = r.add_mesh(&room);

    // The water, cut a quarter metre small, each corner carrying the flow there.
    let water_mesh = r.add_mesh(&sheet(old));
    let (falls, froths) = pours(old);
    let falls = r.add_mesh(&falls);
    let froths = r.add_mesh(&froths);

    let items = vec![
        DrawItem::new(room_mesh, plank, Mat4::IDENTITY),
        DrawItem::new(water_mesh, water, Mat4::IDENTITY),
        DrawItem::new(falls, fall, Mat4::IDENTITY),
        DrawItem::new(froths, froth, Mat4::IDENTITY),
    ];
    let _ = paint;
    let items: Vec<DrawItem> = items
        .into_iter()
        .map(|mut item| {
            item.layers = LAYER_OPEN_AIR;
            item
        })
        .collect();

    let day = Lighting::from_sun_elevation(40.0, 200.0);
    let shots = [
        (
            "room",
            Camera::look_at(Vec3::new(3.6, 2.4, 3.6), Vec3::new(-1.0, 0.4, -0.4)),
        ),
        (
            "fall",
            Camera::look_at(Vec3::new(3.4, 1.5, 1.6), Vec3::new(1.5, 0.9, -0.8)),
        ),
        (
            "jet",
            Camera::look_at(Vec3::new(-0.6, 1.6, 2.6), Vec3::new(-3.2, 0.5, 0.6)),
        ),
        (
            "blocked",
            Camera::look_at(Vec3::new(-0.9, 1.9, 1.5), BLOCKED.with_y(1.2)),
        ),
    ];
    let cards = last_one_dry::spray::Spray::new(&mut r).expect("the spray's pictures");
    for (name, cam) in shots {
        let mut spray = PourSpray::new(3);
        let mut throw = |seconds: f32| {
            for _ in 0..(seconds * 60.0) as usize {
                spray.step(&feet(), cam.position, 1.0 / 60.0);
            }
            let mut grains = Vec::new();
            spray.sprites(&mut grains);
            // This room stands in the open, as its water is lit.
            grains.iter_mut().for_each(|grain| grain.inside = false);
            grains
        };
        for (frame, at) in [("a", 10.0), ("b", 10.0 + GAP)] {
            r.clock = at;
            let thrown = throw(if frame == "a" { 2.0 } else { GAP });
            cards.show(&mut r, &thrown, 1.0);
            let (w, h, px, _) = r.capture(&items, &cam, &day);
            let path = format!("{out}/{name}_{frame}.png");
            image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8)
                .expect("save png");
            println!("wrote {path}");
        }
    }
}

fn slab(mesh: &mut MeshData, low: Vec3, high: Vec3) {
    let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let faces = [
        (
            [
                c(low.x, high.y, low.z),
                c(low.x, high.y, high.z),
                c(high.x, high.y, high.z),
                c(high.x, high.y, low.z),
            ],
            Vec3::Y,
        ),
        (
            [
                c(low.x, low.y, low.z),
                c(high.x, low.y, low.z),
                c(high.x, low.y, high.z),
                c(low.x, low.y, high.z),
            ],
            -Vec3::Y,
        ),
        (
            [
                c(low.x, low.y, high.z),
                c(high.x, low.y, high.z),
                c(high.x, high.y, high.z),
                c(low.x, high.y, high.z),
            ],
            Vec3::Z,
        ),
        (
            [
                c(low.x, low.y, low.z),
                c(low.x, high.y, low.z),
                c(high.x, high.y, low.z),
                c(high.x, low.y, low.z),
            ],
            -Vec3::Z,
        ),
        (
            [
                c(high.x, low.y, low.z),
                c(high.x, high.y, low.z),
                c(high.x, high.y, high.z),
                c(high.x, low.y, high.z),
            ],
            Vec3::X,
        ),
        (
            [
                c(low.x, low.y, low.z),
                c(low.x, low.y, high.z),
                c(low.x, high.y, high.z),
                c(low.x, high.y, low.z),
            ],
            -Vec3::X,
        ),
    ];
    for (corners, normal) in faces {
        quad(mesh, corners, normal, Vec4::new(1.0, 0.0, 0.0, 1.0));
    }
}

/// `corners` counter-clockwise seen from `normal`'s side.
fn quad(mesh: &mut MeshData, corners: [Vec3; 4], normal: Vec3, tangent: Vec4) {
    let first = mesh.vertices.len() as u32;
    for (k, p) in corners.iter().enumerate() {
        mesh.vertices.push(Vertex {
            pos: (*p).into(),
            normal: normal.into(),
            tangent: tangent.into(),
            uv: [(k == 1 || k == 2) as u8 as f32, (k >= 2) as u8 as f32],
            uv1: [0, 0],
        });
    }
    mesh.indices
        .extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// The door's jet as the sim throws it, and the pour's spread as `WaterFlow` has it.
fn flow_at(x: f32, z: f32) -> Vec2 {
    let mut sum = Vec2::ZERO;
    let mut fastest: f32 = 0.0;
    let d = x + LONG;
    if d > 0.0 {
        let half = DOOR * 0.5 + 0.1 * d;
        if (z - DOOR_Z).abs() <= half {
            let speed = JET * (5.0 * DOOR / d).sqrt().min(1.0);
            sum += Vec2::new(speed, 0.0);
            fastest = fastest.max(speed);
        }
    }
    let out = Vec2::new(x, z) - HATCH;
    let reach = drawing::water_flow::SPREAD_REACH as f32;
    let r = out.length();
    if r > 1e-6 && r < reach {
        let fade = ((reach - r) / (reach * 0.25)).min(1.0);
        let splash = drawing::water_flow::SPLASH as f32;
        let speed = (POURED as f32 / (std::f32::consts::TAU * r.max(splash) * LEVEL))
            .min(pour_body::falling_speed(2.0) as f32)
            * fade;
        sum += out / r * speed;
        fastest = fastest.max(speed);
    }
    sum.clamp_length_max(fastest)
}

/// 1 2 1 each way, `GRID` apart, as `WaterFlow::grid` smooths it.
fn smoothed(x: f32, z: f32) -> Vec2 {
    let d = drawing::water_flow::GRID as f32;
    let mut sum = Vec2::ZERO;
    for (dz, wz) in [(-d, 1.0), (0.0, 2.0), (d, 1.0)] {
        for (dx, wx) in [(-d, 1.0), (0.0, 2.0), (d, 1.0)] {
            sum += flow_at(x + dx, z + dz) * (wx * wz);
        }
    }
    sum / 16.0
}

/// Still where `old`.
fn sheet(old: bool) -> MeshData {
    let step = 0.25;
    let (columns, rows) = ((2.0 * LONG / step) as usize, (2.0 * WIDE / step) as usize);
    let mut mesh = MeshData::default();
    let corner = |column: usize, row: usize| {
        Vec3::new(
            -LONG + column as f32 * step,
            LEVEL,
            -WIDE + row as f32 * step,
        )
    };
    for row in 0..rows {
        for column in 0..columns {
            let corners = [
                corner(column, row),
                corner(column, row + 1),
                corner(column + 1, row + 1),
                corner(column + 1, row),
            ];
            let first = mesh.vertices.len() as u32;
            for p in corners {
                let moving = if old { Vec2::ZERO } else { smoothed(p.x, p.z) };
                let speed = moving.length();
                let tangent = if speed > 1e-3 {
                    Vec4::new(moving.x / speed, 0.0, moving.y / speed, speed)
                } else {
                    Vec4::new(1.0, 0.0, 0.0, 0.0)
                };
                mesh.vertices.push(Vertex {
                    pos: p.into(),
                    normal: [0.0, 1.0, 0.0],
                    tangent: tangent.into(),
                    uv: [p.x, p.z],
                    uv1: [0, 0],
                });
            }
            mesh.indices.extend_from_slice(&[
                first,
                first + 1,
                first + 2,
                first,
                first + 2,
                first + 3,
            ]);
        }
    }
    mesh
}

/// As `pours` lays them.
fn feet() -> [Foot; 3] {
    let foot = |x: f32, z: f32, across: Vec3, along: Vec3, tall: f32, strength: f32| Foot {
        at: Vec3::new(x, LEVEL + 0.015, z),
        up: Vec3::Y,
        across,
        along,
        tall,
        strength,
    };
    [
        foot(
            HATCH.x,
            HATCH.y,
            Vec3::Z * 0.6,
            Vec3::X * 0.4,
            TALL - LEVEL,
            1.0,
        ),
        foot(-LONG + 1.3, DOOR_Z, Vec3::Z * 0.5, Vec3::X * 0.5, 0.9, 0.7),
        foot(
            BLOCKED.x,
            BLOCKED.z,
            Vec3::X,
            Vec3::Z * 0.3,
            TALL - LEVEL,
            0.8,
        ),
    ]
}

/// As `pour_meshes` lays them, both faces of a fall.
fn pours(old: bool) -> (MeshData, MeshData) {
    let (fall_corners, fall_uv, fall_triangles) = inner_pours::fall();
    let (froth_corners, froth_uv, froth_triangles) = inner_pours::froth();
    let mut falls = MeshData::default();
    let mut froths = MeshData::default();
    let hatch = Vec3::new(HATCH.x, (TALL + LEVEL) * 0.5, HATCH.y);
    let sheets = [
        // Through the hatch, across it and edge-on.
        (
            hatch,
            Vec3::Z,
            Vec3::X,
            Vec3::new(1.2, TALL - LEVEL, 1.0),
            Vec3::ZERO,
        ),
        (
            hatch,
            -Vec3::X,
            Vec3::Z,
            Vec3::new(0.7, TALL - LEVEL, 1.0),
            Vec3::ZERO,
        ),
        (
            BLOCKED,
            Vec3::X,
            Vec3::Z,
            Vec3::new(2.0, TALL - LEVEL, 1.0),
            Vec3::ZERO,
        ),
        // Thrown in through the door: falling 0.9 m, thrown 1.2 m out.
        (
            Vec3::new(-LONG + 0.12, LEVEL + 0.45, DOOR_Z),
            -Vec3::Z,
            Vec3::X,
            Vec3::new(DOOR, 0.9, 1.0),
            Vec3::new(0.0, 0.0, 1.2),
        ),
    ];
    for (at, right, forward, size, thrown) in sheets {
        let up = Vec3::Y;
        for side in [1.0f32, -1.0] {
            let first = falls.vertices.len() as u32;
            for (corner, uv) in fall_corners.iter().zip(&fall_uv) {
                let local = Vec3::from(*corner) + thrown * uv[1].clamp(0.0, 1.0).sqrt();
                let point = at
                    + right * (local.x * size.x)
                    + up * (local.y * size.y)
                    + forward * (local.z * size.z);
                let flow = if old {
                    right.extend(side)
                } else {
                    fall_flow(uv[1], right, up, forward, size, thrown)
                };
                falls.vertices.push(Vertex {
                    pos: point.into(),
                    normal: (-forward * side).into(),
                    tangent: flow.into(),
                    uv: *uv,
                    uv1: [0, 0],
                });
            }
            for t in fall_triangles.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| first + i);
                if side > 0.0 {
                    falls.indices.extend_from_slice(&[a, b, c]);
                } else {
                    falls.indices.extend_from_slice(&[a, c, b]);
                }
            }
        }
    }
    let landings = [
        (
            Vec3::new(HATCH.x, LEVEL + 0.015, HATCH.y),
            Vec3::new(1.8, 1.0, 1.8),
            1.0,
        ),
        (
            Vec3::new(-LONG + 1.3, LEVEL + 0.015, DOOR_Z),
            Vec3::new(1.6, 1.0, 1.4),
            0.7,
        ),
        // As the game lays it under every pour.
        (BLOCKED.with_y(LEVEL + 0.015), Vec3::new(1.0, 1.0, 2.6), 0.8),
    ];
    for (at, size, strength) in landings {
        let (right, forward) = (Vec3::X, Vec3::Z);
        let first = froths.vertices.len() as u32;
        for (corner, uv) in froth_corners.iter().zip(&froth_uv) {
            let local = Vec3::from(*corner);
            let point = at + right * (local.x * size.x) + forward * (local.z * size.z);
            let flow = if old {
                right.extend(1.0)
            } else {
                froth_flow(local, right, forward, size, strength)
            };
            froths.vertices.push(Vertex {
                pos: point.into(),
                normal: [0.0, 1.0, 0.0],
                tangent: flow.into(),
                uv: *uv,
                uv1: [0, 0],
            });
        }
        froths
            .indices
            .extend(froth_triangles.iter().map(|i| first + i));
    }
    (falls, froths)
}
