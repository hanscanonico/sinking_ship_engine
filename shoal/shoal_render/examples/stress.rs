//! Frame cost at Titanic scale: N static items over a 270 m deck, L lamps (the nearest with
//! cube shadows), timed on the CPU (recording) and until the GPU is done.
//! ```text
//! cargo run --release -p shoal_render --example stress -- [items] [lamps] [frames] [sun elevation]
//! ```

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20_000);
    let lamps: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(300);
    let frames: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(120);
    let sun: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(-14.0);
    let mut r = Renderer::new(
        GpuContext::new(None).expect("a GPU"),
        1920,
        1080,
        shoal_render::pool_per_core(),
    );
    let meshes = [
        r.add_mesh(&MeshData::cuboid(Vec3::ONE)),
        r.add_mesh(&MeshData::sphere(0.5, 12, 16)),
    ];
    let mats: Vec<_> = (0..24)
        .map(|k| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(
                    0.3 + (k % 5) as f32 * 0.1,
                    0.25,
                    0.2 + (k % 3) as f32 * 0.1,
                    1.0,
                ),
                roughness: 0.4 + (k % 4) as f32 * 0.15,
                ..Default::default()
            })
        })
        .collect();
    let mut seed = 12345u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1_000_000) as f32 / 1_000_000.0
    };
    let mut items = Vec::with_capacity(n);
    for k in 0..n {
        let p = Vec3::new(
            rnd() * 270.0 - 135.0,
            (rnd() * 6.0).floor() * 3.0,
            rnd() * 28.0 - 14.0,
        );
        let s = Vec3::new(0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5);
        items.push(
            DrawItem::new(
                meshes[k % 2],
                mats[k % mats.len()],
                Mat4::from_scale_rotation_translation(
                    s,
                    Quat::from_rotation_y(rnd() * std::f32::consts::TAU),
                    p,
                ),
            )
            .with_layers(LAYER_INSIDE),
        );
    }
    let lights: Vec<LocalLight> = (0..lamps)
        .map(|k| LocalLight {
            id: k as u64,
            kind: LightKind::Point,
            position: Vec3::new(
                rnd() * 270.0 - 135.0,
                (rnd() * 6.0).floor() * 3.0 + 2.6,
                rnd() * 28.0 - 14.0,
            ),
            direction: Vec3::NEG_Y,
            color: kelvin(2900.0),
            intensity: lumens_to_candela(900.0),
            range: 6.0,
            radius: 0.06,
            shadow: Some(LightShadow {
                frame: Quat::IDENTITY,
                version: 0,
            }),
            layers: LAYER_INSIDE,
        })
        .collect();
    r.set_lights(&lights);
    let light = Lighting::from_sun_elevation(sun, 60.0);
    let mut cpu = Vec::new();
    let mut total = Vec::new();
    let mut last = FrameStats::default();
    for f in 0..frames {
        // Walk along her so culling, clusters and the shadow cache all work.
        let x = -100.0 + f as f32 * 1.5;
        let cam = Camera::look_at(Vec3::new(x, 4.6, 0.0), Vec3::new(x + 10.0, 3.0, 3.0));
        let (stats, c, t) = r.bench_frame(&items, &cam, &light);
        if f >= 5 {
            cpu.push(c.as_secs_f64() * 1000.0);
            total.push(t.as_secs_f64() * 1000.0);
        }
        last = stats;
    }
    let q = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * p).round() as usize]
    };
    println!("{n} items, {lamps} lamps, sun {sun} deg, 1920x1080: last frame {last:?}");
    println!(
        "record (CPU) median {:.2} ms p99 {:.2} ms | frame to GPU done median {:.2} ms p99 {:.2} ms",
        q(&mut cpu, 0.5),
        q(&mut cpu, 0.99),
        q(&mut total, 0.5),
        q(&mut total, 0.99)
    );
}
