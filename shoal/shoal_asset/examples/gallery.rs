//! Capture a gallery of one model file's parts in a row:
//! `cargo run --release -p shoal_asset --example gallery -- assets/models/furniture.glb out.png`

use glam::{Mat4, Vec3};
use shoal_asset::{load_gltf, GpuModel};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("model path");
    let out = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "captures/gallery.png".into());
    let t = std::time::Instant::now();
    let model = load_gltf(path).expect("load");
    let load = t.elapsed();
    let mut r = Renderer::new(GpuContext::new(None), 1600, 900);
    let gpu = GpuModel::upload(&model, &mut r);
    println!(
        "{path}: {} parts, {} materials, {} images, load {load:?}, upload {:?}",
        model.parts.len(),
        model.materials.len(),
        model.images.len(),
        t.elapsed() - load
    );
    let ground = r.add_mesh(&MeshData::plane(400.0, 1.0));
    let grey = r.add_material(&MaterialDesc {
        base_color: glam::Vec4::new(0.3, 0.3, 0.3, 1.0),
        roughness: 0.9,
        ..Default::default()
    });
    let mut items = vec![DrawItem {
        mesh: ground,
        material: grey,
        transform: Mat4::IDENTITY,
    }];
    // Lay the parts out on a grid, each set on the ground by its own bounds.
    let roots: Vec<String> = gpu.root_names().iter().map(|s| s.to_string()).collect();
    let cols = (roots.len() as f32).sqrt().ceil() as usize;
    let mut x = 0.0f32;
    let mut z = 0.0f32;
    let mut row_depth = 0.0f32;
    for (i, root) in roots.iter().enumerate() {
        let parts: Vec<_> = model
            .parts
            .iter()
            .filter(|p| &p.root_name == root)
            .collect();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in &parts {
            for v in &p.mesh.vertices {
                let q = p.transform.transform_point3(Vec3::from(v.pos));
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
    r.ssao.enabled = std::env::var("NO_SSAO").is_err();
    let (w, h, px, stats) = r.capture(&items, &cam, &light);
    image::save_buffer(&out, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
    println!("exposure {:?}", r.read_exposure());
    println!("wrote {out}: {} parts shown, {stats:?}", roots.len());
}
