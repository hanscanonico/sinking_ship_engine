//! Capture figures playing different clips:
//! `cargo run --release -p shoal_asset --example figures -- assets/figures/person.glb out.png [t]`
//!
//! `--cache` loads the figure from the baked cache (`target/asset-cache`, baked first when
//! stale) and uploads its BC textures, instead of parsing the glTF.

use std::time::Instant;

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_asset::bake::default_cache_dir;
use shoal_asset::figure::{load_figure, load_figure_cached, GpuFigure};
use shoal_render::*;

fn main() {
    let cached = std::env::args().any(|a| a == "--cache");
    let args: Vec<String> = std::env::args().filter(|a| a != "--cache").collect();
    let path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("assets/figures/person.glb");
    let out = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "captures/figures.png".into());
    let t: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.4);
    let t0 = Instant::now();
    let (lib, owned) = if cached {
        let lib = load_figure_cached(path, &default_cache_dir()).expect("load baked figure");
        (Some(lib), None)
    } else {
        (None, Some(load_figure(path).expect("load figure")))
    };
    let fig = match (&lib, &owned) {
        (Some(lib), _) => &lib.figures[0].figure,
        (_, Some(f)) => f,
        _ => unreachable!(),
    };
    println!(
        "loaded {path} {} in {:.1} ms",
        if cached {
            "from the cache"
        } else {
            "from glTF"
        },
        t0.elapsed().as_secs_f64() * 1000.0
    );
    println!("morph targets: {:?}", fig.morph_names());
    println!(
        "tinted slots: {:?}",
        fig.materials
            .iter()
            .filter_map(|m| m.look.tint_slot.as_deref())
            .collect::<Vec<_>>()
    );
    println!(
        "{} parts: {:?}",
        fig.parts.len(),
        fig.parts
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
    );
    println!(
        "clips: {:?}",
        fig.clips
            .iter()
            .map(|c| (c.name.as_str(), c.duration))
            .collect::<Vec<_>>()
    );
    let mut r = Renderer::new(GpuContext::new(None).expect("a GPU"), 1600, 900);
    let keep = [
        "Body",
        "Suit",
        "SuitCollar",
        "SuitFront",
        "SuitTie",
        "Shoes",
        "HairSlick",
        "Moustache",
    ];
    let gpu = match &lib {
        Some(lib) => lib.upload(&mut r, |_, n| keep.contains(&n)).remove(0),
        None => GpuFigure::upload(fig, &mut r, |n| keep.contains(&n)),
    };
    let ground = r.add_mesh(&MeshData::plane(60.0, 1.0));
    let deck = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.35, 0.27, 0.2, 1.0),
        roughness: 0.8,
        ..Default::default()
    });
    let items = vec![DrawItem::new(ground, deck, Mat4::IDENTITY)];
    let clips = ["Idle", "Walk", "Run", "Windup", "Shove", "Brace", "Stagger"];
    let mut skinned = Vec::new();
    let mut palette = Vec::new();
    let mut pal = Vec::new();
    for (i, name) in clips.iter().enumerate() {
        let mut pose = fig.skeleton.rest_pose();
        if let Some(c) = fig.clip(name) {
            c.sample(t * c.duration, true, &mut pose);
        }
        fig.skeleton.palette(&pose, &mut pal);
        let offset = palette.len() as u32;
        palette.extend_from_slice(&pal);
        let x = (i as f32 - (clips.len() - 1) as f32 * 0.5) * 1.3;
        let place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(0.35), Vec3::new(x, 0.0, 0.0));
        gpu.draw(place, offset, &mut skinned);
    }
    r.set_skinned(&skinned, &palette);
    let close = std::env::var("CLOSE").is_ok();
    let cam = if close {
        Camera::look_at(Vec3::new(-3.4, 1.65, 1.4), Vec3::new(-3.9, 1.5, 0.0))
    } else {
        Camera::look_at(Vec3::new(0.5, 1.6, 6.5), Vec3::new(0.0, 1.0, 0.0))
    };
    let light = Lighting::from_sun_elevation(35.0, 60.0);
    let (w, h, px, stats) = r.capture(&items, &cam, &light);
    image::save_buffer(&out, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
    println!("wrote {out}: {stats:?}");
}
