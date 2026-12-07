//! The renderer made and a frame recorded on wgpu's noop backend: no GPU is opened and nothing
//! is drawn, but wgpu checks every bind group, pipeline and pass against its layouts as it would
//! on a GPU, so a binding the shaders and the layouts disagree on fails here, on the CPU.

use glam::{Mat4, Vec3, Vec4};
use shoal_render::*;

/// A context on the noop backend, with the limits the real device asks for.
fn noop_context() -> GpuContext {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::NOOP;
    desc.backend_options.noop = wgpu::NoopBackendOptions::enabled();
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        ..Default::default()
    }))
    .expect("the noop adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("noop"),
        required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
        required_limits: shoal_render::gpu::required_limits(&adapter.limits()),
        ..Default::default()
    }))
    .expect("the noop device");
    GpuContext {
        instance,
        adapter,
        device,
        queue,
        surface: None,
        info: GpuInfo {
            name: "noop".into(),
            backend: "noop".into(),
        },
    }
}

#[test]
fn a_frame_is_recorded_against_every_layout() {
    let mut r = Renderer::new(noop_context(), 320, 180);
    r.ocean = Some(OceanSettings::default());
    let cube = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.6, 0.5, 0.4, 1.0),
        ..Default::default()
    });
    let water = r.add_material(&MaterialDesc {
        surface: Surface::Water(Water::default()),
        ..Default::default()
    });
    let pane = r.add_material(&MaterialDesc {
        surface: Surface::Window(Window::default()),
        ..Default::default()
    });
    // Plate with a livery over it, its ports lit again after it was made (ADR 0038).
    let mut livery = Livery {
        age: 1.0,
        port_radius: 0.2,
        ..Default::default()
    };
    livery.bands[0] = Band {
        from: 0.5,
        to: 0.7,
        colour: Vec3::new(0.6, 0.45, 0.1),
    };
    livery.ports[0] = PortRow {
        v: 1.0,
        from: -3.0,
        to: 3.0,
        pitch: 1.5,
        near: true,
        hand: 0.0,
    };
    livery.bow = Letters::new("SHOAL", 0.0, 1.5, 0.4);
    let mut hull_desc = MaterialDesc {
        plating: Some(Plating {
            strake: 1.8,
            seam: 0.3,
            rows: 0.03,
            rivet: 0.02,
            length: 7.5,
            frame: 0.9,
            relief: 1.0,
            weather: 0.7,
            grime: Vec3::splat(0.1),
            tide: 0.6,
        }),
        livery: Some(livery),
        ..Default::default()
    };
    let hull = r.add_material(&hull_desc);
    hull_desc.livery.as_mut().unwrap().lit = 1.0;
    r.update_material(hull, &hull_desc);
    assert_eq!(r.material_desc(hull).livery.unwrap().lit, 1.0);
    let items = vec![
        DrawItem::new(
            cube,
            hull,
            Mat4::from_translation(Vec3::new(0.0, 0.5, -9.0)),
        ),
        DrawItem::new(
            cube,
            pane,
            Mat4::from_translation(Vec3::new(-2.0, 2.0, -7.0)),
        ),
        DrawItem::new(
            cube,
            paint,
            Mat4::from_translation(Vec3::new(0.0, 2.0, -6.0)),
        ),
        DrawItem::new(
            cube,
            water,
            Mat4::from_translation(Vec3::new(2.0, 1.0, -8.0)),
        ),
    ];
    r.set_lights(&[LocalLight {
        id: 1,
        kind: LightKind::Point,
        position: Vec3::new(0.0, 4.0, -5.0),
        direction: Vec3::NEG_Y,
        color: kelvin(2900.0),
        intensity: lumens_to_candela(900.0),
        range: 6.0,
        radius: 0.05,
        shadow: None,
        layers: LAYER_OPEN_AIR,
    }]);
    let cam = Camera {
        position: Vec3::new(0.0, 3.0, 0.0),
        ..Default::default()
    };
    for elevation in [38.0, 4.0, -1.5, -14.0, -28.0] {
        let mut light = Lighting::from_sun_elevation(elevation, 215.0);
        if elevation < -20.0 {
            // The night (ADR 0042): a lit ship's glow over the sea, the rods' shift.
            light.glow_from = Vec3::new(-20.0, 4.0, -30.0);
            light.glow_to = Vec3::new(20.0, 4.0, -30.0);
            light.glow = kelvin(2700.0) * 20_000.0;
            light.purkinje = 0.5;
        }
        r.time += 1.0 / 60.0;
        r.clock = r.time;
        let (w, h, _, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), (320, 180));
    }
}

/// What a frame of a crowded match costs to prepare and record on the CPU, wgpu's own checks
/// and encoding included (the backend's are not): a ship of some 41,000 items rocking a little
/// every frame, 200 lamps whose 36 cube faces due are redrawn every frame, the eye walking
/// along her, and every eighth frame a different list. Run with `cargo test --release -p
/// shoal_render --test noop_frame -- --ignored --nocapture`; `SHOAL_PROFILE=1` adds the phases
/// every 60th frame (ADR 0040).
#[test]
#[ignore = "a benchmark"]
fn a_crowded_frame_is_timed() {
    let mut r = Renderer::new(noop_context(), 1920, 1080);
    r.ocean = Some(OceanSettings::default());
    let mut seed = 12345u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1_000_000) as f32 / 1_000_000.0
    };
    let paints: Vec<_> = (0..64)
        .map(|k| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(0.3 + (k % 5) as f32 * 0.1, 0.4, 0.3, 1.0),
                ..Default::default()
            })
        })
        .collect();
    let place = |rnd: &mut dyn FnMut() -> f32| {
        let p = Vec3::new(
            rnd() * 270.0 - 135.0,
            (rnd() * 6.0).floor() * 3.0,
            rnd() * 28.0 - 14.0,
        );
        let s = Vec3::new(0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5, 0.3 + rnd() * 1.5);
        Mat4::from_scale_rotation_translation(
            s,
            glam::Quat::from_rotation_y(rnd() * std::f32::consts::TAU),
            p,
        )
    };
    // Her body: stretches of hull and decks, a part per paint sharing the stretch's buffers.
    let cube = MeshData::cuboid(Vec3::ONE);
    let mut her = Vec::new();
    for c in 0..400 {
        let lists: Vec<&[u32]> = (0..12).map(|_| &cube.indices[..]).collect();
        let at = place(&mut rnd);
        for (p, h) in r.add_mesh_parts(&cube.vertices, &lists).into_iter().enumerate() {
            her.push(
                DrawItem::new(h, paints[(c * 5 + p) % paints.len()], at)
                    .with_layers(LAYER_INSIDE),
            );
        }
    }
    // Her fittings: meshes of their own, each placed many times.
    let ball = MeshData::sphere(0.5, 8, 10);
    for f in 0..450 {
        let mesh = r.add_mesh(if f % 3 == 0 { &ball } else { &cube });
        for _ in 0..80 {
            let at = place(&mut rnd);
            her.push(DrawItem::new(mesh, paints[f % paints.len()], at).with_layers(LAYER_INSIDE));
        }
    }
    let mut lamps: Vec<LocalLight> = (0..200)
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
                frame: glam::Quat::IDENTITY,
                version: 0,
            }),
            layers: LAYER_INSIDE,
        })
        .collect();
    let light = Lighting::from_sun_elevation(35.0, 60.0);
    let frames = 240;
    let mut items = Vec::with_capacity(her.len());
    let mut frame = |r: &mut Renderer, k: usize| {
        // She rocks: every item moves a little every frame, as on a ship at sea.
        let ship = Mat4::from_rotation_z(0.02 * (k as f32 * 0.05).sin());
        items.clear();
        // Every eighth frame a cell of her rooms goes undrawn, far off (as `far.rs` leaves
        // them): the list is not last frame's, and its batch order is sorted afresh.
        let shown = if k.is_multiple_of(8) { her.len() - 120 } else { her.len() };
        items.extend(her[..shown].iter().map(|it| DrawItem {
            transform: ship * it.transform,
            ..*it
        }));
        for l in &mut lamps {
            l.shadow.as_mut().expect("shadowed").version = k as u64;
        }
        r.set_lights(&lamps);
        let x = -100.0 + (k % 120) as f32 * 1.6;
        let cam = Camera::look_at(Vec3::new(x, 4.6, 0.0), Vec3::new(x + 10.0, 3.0, 3.0));
        let (stats, cpu, _) = r.bench_frame(&items, &cam, &light);
        // The noop backend's staging memory is a fresh zeroed allocation, where D3D12 hands
        // out placed memory: the frame and its batching are given without it.
        let staged = r.staged_in.as_secs_f64() * 1e3;
        // Each phase of the batching on its own, the staging apart from "staged".
        let mut phases = Vec::new();
        let mut from = 0.0;
        for &(name, at) in &r.prepare_marks {
            let ms = at - from;
            phases.push((name, if name == "staged" { ms - staged } else { ms }));
            from = at;
        }
        (
            stats,
            cpu.as_secs_f64() * 1e3 - staged,
            r.prepared_in.as_secs_f64() * 1e3 - staged,
            phases,
        )
    };
    // `SHOAL_BENCH_TICK=ms`: a match's tick beside the frames, as in the game, all its bots'
    // threads busy so many ms every 33 ms; `SHOAL_BENCH_TICK_PRIORITY=background` lowers them
    // as the game does (ADR 0044).
    let _tick = std::env::var("SHOAL_BENCH_TICK")
        .ok()
        .and_then(|ms| ms.parse::<f64>().ok())
        .map(|ms| {
            let background = std::env::var("SHOAL_BENCH_TICK_PRIORITY")
                .is_ok_and(|p| p == "background");
            println!(
                "a tick of {ms} ms every 33 ms beside, its threads {}",
                if background { "below the frame's" } else { "as the frame's" }
            );
            TickLoad::start(ms, background)
        });
    let par = r.record_jobs;
    for (name, jobs) in [("parallel", par), ("serial", 1)] {
        r.record_jobs = jobs;
        for k in 0..10 {
            frame(&mut r, k);
        }
        let (mut all, mut prep, mut sorted) = (Vec::new(), Vec::new(), Vec::new());
        let mut phases: Vec<(&str, Vec<f64>)> = Vec::new();
        let mut last = FrameStats::default();
        for k in 0..frames {
            let (stats, ms, prep_ms, marks) = frame(&mut r, k);
            all.push(ms);
            prep.push(prep_ms);
            // The frames whose list is not last frame's: the eighth and the one after.
            if k % 8 < 2 {
                sorted.push(prep_ms);
            }
            for (name, ms) in marks {
                match phases.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, v)) => v.push(ms),
                    None => phases.push((name, vec![ms])),
                }
            }
            last = stats;
        }
        let q = |v: &mut Vec<f64>, p: f64| {
            v.sort_by(|a, b| a.total_cmp(b));
            v[((v.len() - 1) as f64 * p).round() as usize]
        };
        println!(
            "{name}: {} items, {} draws, {} instances lit, {} shadow instances: frame median {:.2} ms p90 {:.2} p99 {:.2}; prepare median {:.2} ms p90 {:.2}, of a new list {:.2} (staging apart)",
            her.len(),
            last.draw_calls,
            last.instances,
            last.shadow_instances,
            q(&mut all, 0.5),
            q(&mut all, 0.9),
            q(&mut all, 0.99),
            q(&mut prep, 0.5),
            q(&mut prep, 0.9),
            q(&mut sorted, 0.5),
        );
        let each: Vec<String> = phases
            .iter_mut()
            .map(|(name, v)| format!("{name} {:.3}", q(v, 0.5)))
            .collect();
        println!("  batching's phases, median ms: {}", each.join(", "));
    }
}

/// A match's tick emulated beside the bench's frames: a pool of all threads but two (the
/// game's bots' pool), every one of them busy for so many ms every 33 ms, on a thread of its
/// own (the match's), until dropped.
struct TickLoad {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl TickLoad {
    fn start(ms: f64, background: bool) -> TickLoad {
        use std::sync::atomic::Ordering;
        use std::time::{Duration, Instant};
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = std::sync::Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
            let threads = threads.saturating_sub(2).max(1);
            let priority = if background {
                shoal_jobs::Priority::Background
            } else {
                shoal_jobs::Priority::Normal
            };
            let pool = shoal_jobs::JobPool::with_priority(threads, priority);
            let busy = Duration::from_secs_f64(ms / 1e3);
            let period = Duration::from_millis(33);
            let mut next = Instant::now();
            while !stopping.load(Ordering::Relaxed) {
                // Each thread's share of the tick as small jobs, as bots' thinking is.
                let jobs = threads * 20;
                let each = busy * threads as u32 / jobs as u32;
                pool.par_for(0..jobs, 1, |_| {
                    let t = Instant::now();
                    let mut x = 1u64;
                    while t.elapsed() < each {
                        x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005));
                    }
                });
                next += period;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    next = now;
                }
            }
        });
        TickLoad {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for TickLoad {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
