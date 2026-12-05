//! Headless capture of a material test scene: `cargo run -p shoal_render --example showcase -- out.png [sun_elevation]`.

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "captures/showcase.png".into());
    let elevation: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30.0);
    let ctx = GpuContext::new(None);
    println!("GPU {} ({})", ctx.info.name, ctx.info.backend);
    let mut r = Renderer::new(ctx, 1600, 900);

    let sphere = r.add_mesh(&MeshData::sphere(0.45, 32, 64));
    let ground = r.add_mesh(&MeshData::plane(200.0, 1.0));
    let crate_mesh = r.add_mesh(&MeshData::cuboid(Vec3::splat(1.0)));
    let pillar = r.add_mesh(&MeshData::cuboid(Vec3::new(0.6, 6.0, 0.6)));

    // A procedural plank texture so normal/roughness mapping has something to show.
    let (tw, th) = (256u32, 256u32);
    let mut base = vec![0u8; (tw * th * 4) as usize];
    let mut nrm = vec![0u8; (tw * th * 4) as usize];
    let mut orm = vec![0u8; (tw * th * 4) as usize];
    for y in 0..th {
        for x in 0..tw {
            let i = ((y * tw + x) * 4) as usize;
            let plank = (y / 32) as f32;
            let seam = (y % 32) < 2;
            let grain = ((x as f32 * 0.15 + plank * 7.0).sin() * 0.5 + 0.5) * 0.25;
            let v = if seam {
                0.25
            } else {
                0.55 + grain + (plank * 13.7).sin() * 0.05
            };
            base[i..i + 4].copy_from_slice(&[
                (v * 150.0) as u8,
                (v * 110.0) as u8,
                (v * 75.0) as u8,
                255,
            ]);
            let ny: f32 = if (y % 32) == 2 {
                0.6
            } else if (y % 32) == 1 {
                -0.6
            } else {
                0.0
            };
            let n = Vec3::new(0.0, ny, 1.0).normalize();
            nrm[i..i + 4].copy_from_slice(&[
                ((n.x * 0.5 + 0.5) * 255.0) as u8,
                ((n.y * 0.5 + 0.5) * 255.0) as u8,
                ((n.z * 0.5 + 0.5) * 255.0) as u8,
                255,
            ]);
            orm[i..i + 4].copy_from_slice(&[
                if seam { 120 } else { 255 },
                (180.0 + grain * 200.0) as u8,
                0,
                255,
            ]);
        }
    }
    let t_base = r.add_texture_rgba8(tw, th, &base, true);
    let t_nrm = r.add_texture_rgba8(tw, th, &nrm, false);
    let t_orm = r.add_texture_rgba8(tw, th, &orm, false);
    let deck = r.add_material(&MaterialDesc {
        base_color_tex: Some(t_base),
        normal_tex: Some(t_nrm),
        orm_tex: Some(t_orm),
        roughness: 1.0,
        uv_scale: [0.5, 0.5],
        ..Default::default()
    });
    let painted = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.55, 0.08, 0.06, 1.0),
        roughness: 0.45,
        ..Default::default()
    });
    let white = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.85, 0.85, 0.82, 1.0),
        roughness: 0.6,
        ..Default::default()
    });

    let mut items = vec![DrawItem {
        mesh: ground,
        material: deck,
        transform: Mat4::IDENTITY,
    }];
    // A 7x5 grid: metallic down the rows, roughness along.
    let mut mats = Vec::new();
    for row in 0..5 {
        for col in 0..7 {
            let m = r.add_material(&MaterialDesc {
                base_color: if row % 2 == 0 {
                    Vec4::new(0.95, 0.64, 0.38, 1.0)
                } else {
                    Vec4::new(0.8, 0.8, 0.82, 1.0)
                },
                metallic: if row < 2 { 1.0 } else { 0.0 },
                roughness: 0.05 + col as f32 / 6.0 * 0.95,
                ..Default::default()
            });
            mats.push(m);
            items.push(DrawItem {
                mesh: sphere,
                material: m,
                transform: Mat4::from_translation(Vec3::new(
                    col as f32 - 3.0,
                    0.45 + row as f32 * 1.0,
                    -2.0 - row as f32 * 0.4,
                )),
            });
        }
    }
    for k in 0..12 {
        let a = k as f32 * 0.9;
        items.push(DrawItem {
            mesh: crate_mesh,
            material: if k % 3 == 0 { painted } else { white },
            transform: Mat4::from_rotation_translation(
                Quat::from_rotation_y(a),
                Vec3::new(
                    -8.0 + (k % 4) as f32 * 1.3,
                    0.5 + (k / 4) as f32,
                    2.0 + (k % 2) as f32,
                ),
            ),
        });
    }
    for k in 0..6 {
        items.push(DrawItem {
            mesh: pillar,
            material: white,
            transform: Mat4::from_translation(Vec3::new(6.0, 3.0, -6.0 + k as f32 * 4.0)),
        });
    }

    let cam = Camera::look_at(Vec3::new(2.5, 3.2, 8.0), Vec3::new(0.0, 1.5, -2.0));
    let light = Lighting::from_sun_elevation(elevation, 150.0);
    let t = std::time::Instant::now();
    let (w, h, px, stats) = r.capture(&items, &cam, &light);
    println!("captured {w}x{h} in {:?}: {stats:?}", t.elapsed());
    if let Some(dir) = std::path::Path::new(&out).parent() {
        std::fs::create_dir_all(dir).ok();
    }
    image::save_buffer(&out, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
    println!("wrote {out}");
}
