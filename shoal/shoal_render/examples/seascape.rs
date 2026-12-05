//! Headless capture of the open sea with a block-out ship:
//! `cargo run -p shoal_render --example seascape -- out.png [sun_elevation] [time]`.

use glam::{Mat4, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "captures/seascape.png".into());
    let elevation: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let time: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let ctx = GpuContext::new(None);
    let mut r = Renderer::new(ctx, 1600, 900);
    r.ocean = Some(OceanSettings::default());
    r.time = time;

    let hull_mat = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.04, 0.04, 0.045, 1.0),
        roughness: 0.5,
        ..Default::default()
    });
    let red = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.45, 0.06, 0.04, 1.0),
        roughness: 0.55,
        ..Default::default()
    });
    let white = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.82, 0.8, 0.75, 1.0),
        roughness: 0.6,
        ..Default::default()
    });
    let deck = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.45, 0.33, 0.22, 1.0),
        roughness: 0.8,
        ..Default::default()
    });
    let funnel = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.75, 0.45, 0.12, 1.0),
        roughness: 0.5,
        ..Default::default()
    });

    let block = |r: &mut Renderer, size: Vec3| r.add_mesh(&MeshData::cuboid(size));
    let hull = block(&mut r, Vec3::new(120.0, 9.0, 18.0));
    let boot = block(&mut r, Vec3::new(120.2, 3.0, 18.2));
    let deckm = block(&mut r, Vec3::new(119.0, 0.3, 17.0));
    let house = block(&mut r, Vec3::new(60.0, 6.0, 14.0));
    let fun = block(&mut r, Vec3::new(5.0, 12.0, 5.0));

    // The ship listing a little by the bow, as if the sea were already in her.
    let pose = Mat4::from_translation(Vec3::new(0.0, 0.0, -60.0))
        * Mat4::from_rotation_z(0.04)
        * Mat4::from_rotation_x(0.03);
    let mut items = vec![
        DrawItem {
            mesh: hull,
            material: hull_mat,
            transform: pose * Mat4::from_translation(Vec3::new(0.0, 2.5, 0.0)),
        },
        DrawItem {
            mesh: boot,
            material: red,
            transform: pose * Mat4::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        },
        DrawItem {
            mesh: deckm,
            material: deck,
            transform: pose * Mat4::from_translation(Vec3::new(0.0, 7.1, 0.0)),
        },
        DrawItem {
            mesh: house,
            material: white,
            transform: pose * Mat4::from_translation(Vec3::new(5.0, 10.2, 0.0)),
        },
    ];
    for k in 0..3 {
        items.push(DrawItem {
            mesh: fun,
            material: funnel,
            transform: pose * Mat4::from_translation(Vec3::new(-10.0 + k as f32 * 15.0, 19.0, 0.0)),
        });
    }

    for (name, cam) in [
        (
            "",
            Camera::look_at(Vec3::new(-70.0, 6.0, 40.0), Vec3::new(10.0, 4.0, -60.0)),
        ),
        (
            "_deck",
            Camera::look_at(Vec3::new(-40.0, 9.0, -55.0), Vec3::new(60.0, 6.0, -40.0)),
        ),
    ] {
        let light = Lighting::from_sun_elevation(elevation, 200.0);
        let (w, h, px, stats) = r.capture(&items, &cam, &light);
        let path = out.replace(".png", &format!("{name}.png"));
        if let Some(dir) = std::path::Path::new(&path).parent() {
            std::fs::create_dir_all(dir).ok();
        }
        image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
        println!("wrote {path}: {stats:?}");
    }
}
