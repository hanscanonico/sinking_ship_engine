//! Capture a gallery of one model file's parts in a row:
//! `cargo run --release -p shoal_asset --example gallery -- assets/models/furniture.glb out.png`
//!
//! Add `--baked` to load through the asset cache (baking it first if needed) and upload BC7/BC5
//! textures; without it the glTF is parsed directly.

use glam::{Mat4, Vec3};
use shoal_asset::bake::{default_cache_dir, load_or_bake, BakeOptions};
use shoal_asset::{load_gltf, GpuModel};
use shoal_render::*;

fn main() {
    let baked = std::env::args().any(|a| a == "--baked");
    let args: Vec<String> = std::env::args().filter(|a| !a.starts_with("--")).collect();
    let path = args.get(1).expect("model path");
    let out = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "captures/gallery.png".into());
    let t = std::time::Instant::now();
    let (model, lib) = if baked {
        let glbs = [std::path::PathBuf::from(path)];
        let (lib, _) =
            load_or_bake(&glbs, &default_cache_dir(), BakeOptions::default()).expect("bake");
        (None, Some(lib))
    } else {
        (Some(load_gltf(path).expect("load")), None)
    };
    let load = t.elapsed();
    let mut r = Renderer::new(GpuContext::new(None).expect("a GPU"), 1600, 900);
    let t = std::time::Instant::now();
    let gpu = match (&model, &lib) {
        (Some(m), _) => GpuModel::upload(m, &mut r),
        (_, Some(l)) => l.upload(&mut r).remove(0),
        _ => unreachable!(),
    };
    let upload = t.elapsed();
    // (root, placement, vertices) of every part, from whichever source was loaded.
    let parts: Vec<(&str, Mat4, &[Vertex])> = match (&model, &lib) {
        (Some(m), _) => m
            .parts
            .iter()
            .map(|p| {
                (
                    p.root_name.as_str(),
                    p.transform,
                    p.mesh.vertices.as_slice(),
                )
            })
            .collect(),
        (_, Some(l)) => {
            let m = &l.models[0];
            m.parts
                .iter()
                .map(|p| (p.root_name.as_str(), p.transform, m.vertices(p)))
                .collect()
        }
        _ => unreachable!(),
    };
    println!(
        "{path}: {} parts, load {load:?}, upload {upload:?}, BC textures: {}",
        parts.len(),
        baked && r.supports_bc(),
    );
    let ground = r.add_mesh(&MeshData::plane(400.0, 1.0));
    let grey = r.add_material(&MaterialDesc {
        base_color: glam::Vec4::new(0.3, 0.3, 0.3, 1.0),
        roughness: 0.9,
        ..Default::default()
    });
    let mut items = vec![DrawItem::new(ground, grey, Mat4::IDENTITY)];
    // Lay the parts out on a grid, each set on the ground by its own bounds.
    let roots: Vec<String> = gpu.root_names().iter().map(|s| s.to_string()).collect();
    let cols = (roots.len() as f32).sqrt().ceil() as usize;
    let mut x = 0.0f32;
    let mut z = 0.0f32;
    let mut row_depth = 0.0f32;
    for (i, root) in roots.iter().enumerate() {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for (_, transform, vertices) in parts.iter().filter(|p| p.0 == root) {
            for v in *vertices {
                let q = transform.transform_point3(Vec3::from(v.pos));
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        let size = hi - lo;
        if i % cols == 0 && i > 0 {
            z -= row_depth + 0.6;
            x = 0.0;
            row_depth = 0.0;
        }
        let place = Mat4::from_translation(Vec3::new(x - lo.x, -lo.y, z - hi.z));
        gpu.draw_root(root, place, &mut items);
        x += size.x + 0.6;
        row_depth = row_depth.max(size.z);
    }
    let centre = Vec3::new(x.max(4.0) * 0.5, 0.0, z * 0.5);
    let span = (x.max(-z)).max(4.0);
    let cam = Camera::look_at(
        centre + Vec3::new(-span * 0.15, span * 0.45, span * 0.75),
        centre,
    );
    let light = Lighting::from_sun_elevation(40.0, 120.0);
    if std::env::var("NO_INDIRECT").is_ok() {
        r.indirect = shoal_render::IndirectSettings::off();
    }
    let (w, h, px, stats) = r.capture(&items, &cam, &light);
    image::save_buffer(&out, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
    println!("exposure {:?}", r.read_exposure());
    println!("wrote {out}: {} parts shown, {stats:?}", roots.len());
}
