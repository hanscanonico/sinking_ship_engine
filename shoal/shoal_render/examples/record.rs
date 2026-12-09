//! What recording a frame costs on the CPU, its passes on one thread against several (ADR
//! 0018): a ship-sized scene of many meshes and paints, and lamps whose cube shadows are
//! redrawn every frame. Each camera place is drawn both ways; their stats must agree, and a
//! few places are captured both ways and compared pixel for pixel.
//!
//! `cargo run --release -p shoal_render --example record -- [chunks] [fittings] [lamps] [places] [width] [height] [shots]`
//!
//! `SHOAL_FALLBACK_ADAPTER=1` runs it on the software adapter (WARP), without the GPU;
//! `SHOAL_PROFILE=1` prints each run's share every 60th frame. `SHOAL_RECORD_DUMP=dir` writes
//! each shot's bytes there (`place{k}_{n}.rgba`, n 0 and 1 serial, 2 parallel, 3 serial with the
//! batches drawn one by one rather than as multi-draws), to compare two builds byte for byte
//! (ADR 0040, 0047). `SHOAL_MULTI_DRAW=0` draws them one by one throughout, `SHOAL_MESH_POOL=0`
//! keeps every mesh in buffers of its own.

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize, or: usize| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
    let chunks = arg(1, 500);
    let fittings = arg(2, 400);
    let lamps = arg(3, 200);
    let places = arg(4, 40);
    let (width, height) = (arg(5, 960) as u32, arg(6, 540) as u32);
    let shots = arg(7, 3);
    // The `SHOAL_*` variables as the game's developer's build reads them (ADR 0063).
    let mut r = Renderer::with_config(
        GpuContext::with_options(None, GpuOptions::from_env()).expect("a GPU"),
        width,
        height,
        shoal_render::pool_per_core(),
        &RendererConfig::from_env(),
    );
    println!(
        "{} ({}), multi-draws {}",
        r.ctx.info.name,
        r.ctx.info.backend,
        if r.multi_draw() { "on" } else { "off" }
    );
    let multi = r.multi_draw();

    let mut seed = 12345u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1_000_000) as f32 / 1_000_000.0
    };
    let mats: Vec<_> = (0..48)
        .map(|k| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(
                    0.3 + (k % 5) as f32 * 0.1,
                    0.25 + (k % 7) as f32 * 0.05,
                    0.2 + (k % 3) as f32 * 0.1,
                    1.0,
                ),
                roughness: 0.4 + (k % 4) as f32 * 0.15,
                ..Default::default()
            })
        })
        .collect();
    let mut items = Vec::new();
    let place = |rnd: &mut dyn FnMut() -> f32| {
        let p = Vec3::new(
            rnd() * 270.0 - 135.0,
            (rnd() * 6.0).floor() * 3.0,
            rnd() * 28.0 - 14.0,
        );
        let s = Vec3::new(0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5);
        Mat4::from_scale_rotation_translation(
            s,
            Quat::from_rotation_y(rnd() * std::f32::consts::TAU),
            p,
        )
    };
    // Her body: stretches of hull and decks, a part per paint sharing the stretch's buffers.
    let cube = MeshData::cuboid(Vec3::ONE);
    let parts = 12;
    for c in 0..chunks {
        let lists: Vec<&[u32]> = (0..parts).map(|_| &cube.indices[..]).collect();
        let handles = r.add_mesh_parts(&cube.vertices, &lists);
        let at = place(&mut rnd);
        for (p, h) in handles.into_iter().enumerate() {
            let nudge = Mat4::from_translation(Vec3::new(0.0, p as f32 * 0.02, 0.0));
            items.push(
                DrawItem::new(h, mats[(c * 5 + p) % mats.len()], at * nudge)
                    .with_layers(LAYER_INSIDE),
            );
        }
    }
    // Her fittings: meshes of their own, each placed a few times.
    let ball = MeshData::sphere(0.5, 8, 10);
    for f in 0..fittings {
        let mesh = r.add_mesh(if f % 3 == 0 { &ball } else { &cube });
        for _ in 0..12 {
            let at = place(&mut rnd);
            items.push(DrawItem::new(mesh, mats[f % mats.len()], at).with_layers(LAYER_INSIDE));
        }
    }
    let mut lights: Vec<LocalLight> = (0..lamps)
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
    r.set_light_shadow_limits(32, 30.0, 72);
    let light = Lighting::from_sun_elevation(35.0, 60.0);
    println!("{} items, {lamps} lamps, {width}x{height}", items.len());

    let mut version = 0u64;
    let mut bump = |r: &mut Renderer, lights: &mut Vec<LocalLight>| {
        // Every lamp's shadow is stale every frame: the face budget is drawn each time.
        version += 1;
        for l in lights.iter_mut() {
            l.shadow.as_mut().expect("shadowed").version = version;
        }
        r.set_lights(lights);
    };
    let cam_at = |k: usize| {
        let x = -120.0 + k as f32 * (240.0 / places.max(1) as f32);
        Camera::look_at(Vec3::new(x, 4.6, 0.0), Vec3::new(x + 10.0, 3.0, 3.0))
    };
    // The parallel way: `SHOAL_RECORD_JOBS` runs, or the renderer's default.
    let par = r.record_jobs;
    // Warm up both ways (pipelines, buffers grown to size).
    for k in 0..3 {
        for jobs in [1, par] {
            r.record_jobs = jobs;
            bump(&mut r, &mut lights);
            r.bench_frame(&items, &cam_at(k), &light);
        }
    }
    let (mut serial, mut parallel) = (Vec::new(), Vec::new());
    let mut last = FrameStats::default();
    for k in 0..places {
        let mut seen = Vec::new();
        // Which goes first alternates, so neither always follows the other.
        let order = if k % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        };
        for parallel_now in order {
            r.record_jobs = if parallel_now { par } else { 1 };
            bump(&mut r, &mut lights);
            let (stats, cpu, _) = r.bench_frame(&items, &cam_at(k), &light);
            let ms = cpu.as_secs_f64() * 1e3;
            if !parallel_now {
                serial.push(ms);
            } else {
                parallel.push(ms);
            }
            seen.push(format!("{stats:?}"));
            last = stats;
        }
        assert_eq!(
            seen[0], seen[1],
            "place {k}: the stats differ serial and parallel"
        );
    }
    let q = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * p).round() as usize]
    };
    println!("last frame {last:?}");
    let (s50, p50) = (q(&mut serial, 0.5), q(&mut parallel, 0.5));
    println!(
        "recording (encoded on the CPU, prepare included): serial median {s50:.2} ms p90 {:.2} ms | parallel median {p50:.2} ms p90 {:.2} ms | x{:.2}",
        q(&mut serial, 0.9),
        q(&mut parallel, 0.9),
        s50 / p50
    );

    // The same pictures both ways (and serial twice, to see what differs between any two
    // captures), under a fixed exposure: the meter's adaptation depends on the wall clock.
    r.exposure = Exposure::Fixed { ev100: 9.0 };
    for k in [0, places / 2, places.saturating_sub(1)]
        .into_iter()
        .take(shots)
    {
        let mut shots = Vec::new();
        // The last serial again with the batches drawn one by one (when they are multi-draws).
        let ways = [(1, multi), (1, multi), (par, multi), (1, false)];
        for (n, (jobs, multi_now)) in ways.into_iter().enumerate() {
            if n > 0 {
                // The tonemap dithers by the frame number mod 1024: empty frames bring it
                // round again.
                for _ in 0..1023 {
                    r.bench_frame(&[], &cam_at(k), &light);
                }
            }
            r.record_jobs = jobs;
            r.set_multi_draw(multi_now);
            bump(&mut r, &mut lights);
            shots.push(r.capture(&items, &cam_at(k), &light));
            if let Some(dir) = std::env::var_os("SHOAL_RECORD_DUMP") {
                let path = std::path::Path::new(&dir).join(format!("place{k}_{n}.rgba"));
                std::fs::write(path, &shots[n].2).expect("the shot written");
            }
        }
        let differ = |a: &[u8], b: &[u8]| {
            let n = a.iter().zip(b).filter(|(x, y)| x != y).count();
            let worst = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max();
            format!(
                "{n} of {} bytes differ (worst by {})",
                a.len(),
                worst.unwrap_or(0)
            )
        };
        println!(
            "place {k}: {} draws; serial against serial: {}; serial against parallel: {}; multi-draws against one by one: {}",
            shots[0].3.draw_calls,
            differ(&shots[0].2, &shots[1].2),
            differ(&shots[1].2, &shots[2].2),
            differ(&shots[1].2, &shots[3].2),
        );
        r.set_multi_draw(multi);
    }
}
