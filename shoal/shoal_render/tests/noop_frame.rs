//! Frames recorded on wgpu's noop backend: a binding the layouts disagree on fails on the CPU.

use glam::{Mat4, Vec3, Vec4};
use shoal_render::*;

fn noop_context() -> GpuContext {
    noop_context_with(false)
}

/// `timestamps`: the GPU timing's features too (ADR 0050).
fn noop_context_with(timestamps: bool) -> GpuContext {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::NOOP;
    desc.backend_options.noop = wgpu::NoopBackendOptions::enabled();
    let flags = desc.flags;
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        ..Default::default()
    }))
    .expect("the noop adapter");
    let mut features = shoal_render::wanted_features(adapter.features());
    if timestamps {
        features |= timing_features(adapter.features());
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("noop"),
        required_features: features,
        required_limits: shoal_render::required_limits(&adapter.limits()),
        ..Default::default()
    }))
    .expect("the noop device");
    GpuContext {
        instance,
        flags,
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

fn frame_pool() -> std::sync::Arc<JobPool> {
    shoal_render::pool_per_core()
}

#[test]
fn a_frame_is_recorded_against_every_layout() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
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
    // A block given with no extension is dropped.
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
        extension: Some(vec![[1.0; 4]]),
        ..Default::default()
    };
    let hull = r.add_material(&hull_desc);
    hull_desc.roughness = 0.3;
    r.update_material(hull, &hull_desc);
    assert_eq!(r.material_desc(hull).roughness, 0.3);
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
        bounces: true,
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

/// ADR 0063: with TAA, FXAA and none, across a resize, and back at scale 1.
#[test]
fn a_scene_drawn_smaller_is_shown_at_the_windows_size() {
    let config = RendererConfig {
        render_scale: 0.5,
        ..Default::default()
    };
    let mut r = Renderer::with_config(noop_context(), 320, 180, frame_pool(), &config);
    assert_eq!((r.size(), r.scene_size()), ((320, 180), (160, 90)));
    r.barred = 0.2;
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc::default());
    let items = [DrawItem::new(
        ball,
        paint,
        Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0)),
    )];
    let cam = Camera::default();
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    for (k, aa) in [Antialias::Taa, Antialias::Fxaa, Antialias::Off]
        .into_iter()
        .enumerate()
    {
        r.antialias = aa;
        r.bench_frame(&items, &cam, &light);
        let (w, h, _, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), r.size(), "{aa:?}");
        if k == 1 {
            r.resize(250, 140);
            assert_eq!(r.scene_size(), (125, 70));
            r.set_render_scale(0.3);
            assert_eq!(r.scene_size(), (75, 42));
        }
    }
    assert_eq!(r.size(), (250, 140));
    r.set_render_scale(1.0);
    assert_eq!(r.scene_size(), r.size());
    r.capture(&items, &cam, &light);
}

/// Whatever the rounding of an odd size.
#[test]
fn a_scaled_scene_is_not_made_again_every_frame() {
    let mut r = Renderer::new(noop_context(), 1601, 899, frame_pool());
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc::default());
    let items = [DrawItem::new(
        ball,
        paint,
        Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0)),
    )];
    let cam = Camera::default();
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    for (size, scale) in [((1601, 899), 0.75), ((1601, 899), 0.6), ((1366, 767), 0.9)] {
        r.resize(size.0, size.1);
        r.set_render_scale(scale);
        r.bench_frame(&items, &cam, &light);
        let made = r.remade();
        for _ in 0..8 {
            r.set_render_scale(scale);
            r.resize(size.0, size.1);
            r.bench_frame(&items, &cam, &light);
        }
        assert_eq!(r.remade(), made, "{size:?} at {scale}");
    }
}

/// The Low preset's switches (ADR 0063): fog volume, water's screen reflections, bloom.
#[test]
fn the_dear_parts_switch_off_and_on() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
    r.ocean = Some(OceanSettings::default());
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let water = r.add_material(&MaterialDesc {
        surface: Surface::Water(Water::default()),
        ..Default::default()
    });
    let items = [DrawItem::new(
        ball,
        water,
        Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0)),
    )];
    let cam = Camera::default();
    let mut light = Lighting::from_sun_elevation(10.0, 200.0);
    for on in [false, true, false] {
        r.volumetrics = on;
        r.indirect.transparent_reflections = on;
        light.bloom_strength = if on { 0.06 } else { 0.0 };
        r.bench_frame(&items, &cam, &light);
        let (w, h, _, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), (320, 180));
    }
}

/// ADR 0401: drawn once more, in depth, whatever the runs; other water is not.
#[test]
fn simulated_water_is_laid_in_depth_before_it_is_shaded() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let picture = r.add_texture_rgba8(1, 1, &[255; 4], false);
    let mut water = |flow| {
        r.add_material(&MaterialDesc {
            surface: Surface::Water(Water {
                flow,
                ..Default::default()
            }),
            ..Default::default()
        })
    };
    let simulated = Flow::Torrent {
        grows: 1.0,
        stirs: 0.0,
        parts: 0.0,
    };
    let (still, torrent) = (water(Flow::Still), water(simulated));
    let (cam, light) = (Camera::default(), Lighting::from_sun_elevation(30.0, 200.0));
    let mut draws = |material: MaterialHandle, jobs: usize, spray: bool| {
        r.record_jobs = jobs;
        let cards = r.sprites_mut();
        cards.clear();
        cards.extend(spray.then_some(Sprite {
            at: Vec3::new(0.0, 1.0, -5.0),
            size: 1.0,
            rotation: 0.0,
            colour: Vec4::ONE,
            glow: Vec3::ZERO,
            shape: SpriteShape::Facing,
            texture: picture,
            tile: Sprite::WHOLE,
            layers: LAYER_OPEN_AIR,
            wet: false,
            froth: false,
        }));
        let at = |x| Mat4::from_translation(Vec3::new(x, 1.0, -6.0));
        let items = [-1.0, 1.0].map(|x| DrawItem::new(ball, material, at(x)));
        r.bench_frame(&items, &cam, &light);
        r.timings().recorded_draws
    };
    for jobs in [1, 8] {
        for spray in [false, true] {
            let once = draws(still, jobs, spray);
            let twice = draws(torrent, jobs, spray);
            assert!(twice > once, "{twice} after {once}, {jobs} runs");
        }
    }
}

/// ADR 0050; the runs cut finely so passes split (the noop stamps read 0).
#[test]
fn the_gpu_is_timed_round_every_pass_or_not_at_all() {
    for timestamps in [true, false] {
        let mut r = Renderer::new(noop_context_with(timestamps), 320, 180, frame_pool());
        assert!(!r.gpu_timing(), "off unless asked");
        assert_eq!(r.set_gpu_timing(true), timestamps);
        r.record_jobs = 5;
        r.ocean = Some(OceanSettings::default());
        let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
        let paint = r.add_material(&MaterialDesc::default());
        let water = r.add_material(&MaterialDesc {
            surface: Surface::Water(Water::default()),
            ..Default::default()
        });
        let items: Vec<DrawItem> = (0..40)
            .map(|k| {
                let at = Vec3::new((k % 8) as f32 * 1.5 - 6.0, 1.0, -6.0 - (k / 8) as f32);
                let m = if k % 9 == 0 { water } else { paint };
                DrawItem::new(ball, m, Mat4::from_translation(at))
            })
            .collect();
        r.set_lights(&[LocalLight {
            id: 1,
            kind: LightKind::Point,
            position: Vec3::new(0.0, 3.0, -7.0),
            direction: Vec3::NEG_Y,
            color: kelvin(2900.0),
            intensity: lumens_to_candela(900.0),
            range: 8.0,
            radius: 0.05,
            shadow: Some(LightShadow {
                frame: glam::Quat::IDENTITY,
                version: 0,
                people: true,
            }),
            layers: LAYER_OPEN_AIR,
            bounces: true,
        }]);
        r.set_room_probe(Some(RoomProbe {
            capture: Vec3::new(0.0, 1.6, -6.0),
            box_min: Vec3::new(-4.0, 0.0, -10.0),
            box_max: Vec3::new(4.0, 3.0, -2.0),
            blend: 0.5,
        }));
        let cam = Camera {
            position: Vec3::new(0.0, 2.0, 0.0),
            ..Default::default()
        };
        let light = Lighting::from_sun_elevation(30.0, 200.0);
        for k in 0..12 {
            r.antialias = if k % 4 == 3 {
                Antialias::Fxaa
            } else {
                Antialias::Taa
            };
            if k % 5 == 0 {
                r.refresh_room_probe(&items, &light);
            }
            r.time += 1.0 / 60.0;
            let (stats, _, _) = r.bench_frame(&items, &cam, &light);
            assert!(stats.draw_calls > 0);
            // Every pass two, every step two, every part one, and the starts of the parts.
            let stamps = r.gpu_queries_last_frame();
            assert!(
                if timestamps { stamps > 60 } else { stamps == 0 },
                "frame {k}: {stamps} timestamps"
            );
        }
        // A still between frames: drawn as ever, its stamps (if a frame is open) its own.
        let (w, h, _, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), (320, 180));
        r.bench_frame(&items, &cam, &light);
        assert_eq!(r.gpu_timing(), timestamps);
        assert_eq!(r.gpu_summary(), None, "the noop backend's stamps are all 0");
        assert!(!r.set_gpu_timing(false));
        r.bench_frame(&items, &cam, &light);
    }
}

/// ADR 0085; levels made otherwise than the renderer makes them are made again.
#[test]
fn levels_made_beforehand_are_the_renderers_own() {
    let mut r = Renderer::new(noop_context(), 160, 90, frame_pool());
    let ball = MeshData::sphere(0.5, 32, 64);
    let parts: [&[u32]; 2] = [&ball.indices[..], &ball.indices[..96]];
    let own = r.add_mesh_parts(&ball.vertices, &parts);
    let made = shoal_render::MeshLevels::of(&ball.vertices, &parts, r.lod_making());
    let given = r.add_mesh_parts_made(&ball.vertices, &parts, &made);
    for depth in [false, true] {
        for (own, given) in own.iter().zip(&given) {
            assert_eq!(r.mesh_levels(*own, depth), r.mesh_levels(*given, depth));
            assert_eq!(r.mesh_sphere(*own), r.mesh_sphere(*given));
        }
    }
    assert!(r.mesh_levels(given[0], false).len() > 1, "coarser levels");

    let mut bare = r.lod_making();
    bare.levels = false;
    let bare = shoal_render::MeshLevels::of(&ball.vertices, &parts, bare);
    let again = r.add_mesh_parts_made(&ball.vertices, &parts, &bare);
    assert_eq!(r.mesh_levels(again[0], false), r.mesh_levels(own[0], false));
    // Levels of other corners: made again too.
    let other = MeshData::sphere(0.5, 8, 8);
    let wrong =
        shoal_render::MeshLevels::of(&other.vertices, &[&other.indices[..]], r.lod_making());
    let whole = r.add_mesh_parts_made(&ball.vertices, &parts[..1], &wrong);
    assert_eq!(r.mesh_levels(whole[0], false), r.mesh_levels(own[0], false));

    // A mesh of its own: free-border levels match; a part's (borders kept) are made again.
    let patch = &ball.indices[..96];
    let own = r.add_mesh_slices(&ball.vertices, patch);
    let free = shoal_render::MeshLevels::of_one(&ball.vertices, patch, r.lod_making());
    let kept = shoal_render::MeshLevels::of(&ball.vertices, &[patch], r.lod_making());
    for made in [&free, &kept] {
        let given = r.add_mesh_slices_made(&ball.vertices, patch, made);
        for depth in [false, true] {
            assert_eq!(r.mesh_levels(own, depth), r.mesh_levels(given, depth));
        }
        assert_eq!(r.mesh_sphere(own), r.mesh_sphere(given));
    }
}

/// ADR 0047; wgpu checks each draw's buffers, ranges and arguments against what is bound.
#[test]
fn pooled_meshes_are_drawn_rewritten_and_freed() {
    let mut r = Renderer::new(noop_context(), 160, 90, frame_pool());
    assert!(r.multi_draw_supported() && r.multi_draw() && r.pool_meshes());
    let paint = r.add_material(&MaterialDesc::default());
    let pane = r.add_material(&MaterialDesc {
        surface: Surface::Window(Window::default()),
        ..Default::default()
    });
    let ball = MeshData::sphere(0.5, 6, 8);
    let cube = MeshData::cuboid(Vec3::ONE);
    let lists: Vec<&[u32]> = (0..3).map(|_| &cube.indices[..]).collect();
    let parts = r.add_mesh_parts(&ball.vertices, &[&ball.indices[..], &ball.indices[..6]]);
    let stretch = r.add_mesh_parts(&cube.vertices, &lists);
    let a = r.add_mesh(&ball);
    let b = r.add_mesh(&cube);
    let empty = r.add_mesh(&MeshData::default());
    let item = |m: MeshHandle, material, x: f32| {
        DrawItem::new(m, material, Mat4::from_translation(Vec3::new(x, 1.0, -6.0)))
    };
    let cam = Camera {
        position: Vec3::new(0.0, 2.0, 0.0),
        ..Default::default()
    };
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let draw = |r: &mut Renderer, items: &[DrawItem]| {
        let mut drawn = Vec::new();
        for multi in [true, false] {
            r.set_multi_draw(multi);
            let (_, _, _, stats) = r.capture(items, &cam, &light);
            drawn.push((stats.draw_calls, stats.instances, stats.triangles));
        }
        assert_eq!(drawn[0], drawn[1], "the same draws either way");
        r.set_multi_draw(true);
    };
    let mut items = vec![
        item(a, paint, -2.0),
        item(b, paint, 0.0),
        item(b, paint, 0.5),
        item(parts[0], paint, 1.0),
        item(parts[1], pane, 1.5),
        item(stretch[0], paint, 2.0),
        item(stretch[2], pane, 3.0),
    ];
    draw(&mut r, &items);
    // Rewritten, freed, refilled, and a part freed while its fellows draw on.
    r.update_mesh(b, &ball);
    r.remove_mesh(a);
    let c = r.add_mesh(&cube);
    r.remove_mesh(stretch[1]);
    r.update_mesh(empty, &cube);
    items.retain(|it| it.mesh != a);
    items.extend([item(c, paint, -2.0), item(empty, pane, 4.0)]);
    draw(&mut r, &items);
    for m in [b, c, empty, parts[0], parts[1], stretch[0], stretch[2]] {
        r.remove_mesh(m);
    }
    // The pool's places all given back, taken again from the start.
    let d = r.add_mesh(&cube);
    draw(&mut r, &[item(d, paint, 0.0)]);
}

/// ADR 0051; with the choice off every pass draws LOD0, the camera as without levels.
#[test]
fn far_items_are_drawn_at_coarser_levels() {
    let ball = MeshData::sphere(0.5, 32, 64);
    let cam = Camera {
        position: Vec3::new(0.0, 2.0, 0.0),
        ..Default::default()
    };
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let frame = |levels: bool, lod: LodSettings| {
        let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
        r.set_lod_levels(levels);
        r.lod = lod;
        let paint = r.add_material(&MaterialDesc::default());
        let one = r.add_mesh(&ball);
        let parts = r.add_mesh_parts(&ball.vertices, &[&ball.indices[..], &ball.indices[..96]]);
        let items: Vec<DrawItem> = [3.0, 12.0, 40.0, 90.0]
            .into_iter()
            .flat_map(|d| {
                [one, parts[0], parts[1]]
                    .into_iter()
                    .enumerate()
                    .map(move |(k, m)| {
                        let at = Vec3::new(k as f32 - 1.0, 1.0, -d);
                        DrawItem::new(m, paint, Mat4::from_translation(at))
                    })
            })
            .collect();
        let mut drawn = Vec::new();
        for multi in [true, false] {
            r.set_multi_draw(multi);
            let (_, _, _, stats) = r.capture(&items, &cam, &light);
            drawn.push(stats);
        }
        let (a, b) = (&drawn[0], &drawn[1]);
        assert_eq!(
            (a.draw_calls, a.instances, a.triangles),
            (b.draw_calls, b.instances, b.triangles),
            "the same draws either way"
        );
        assert_eq!((a.camera, a.cascades), (b.camera, b.cascades));
        drawn.swap_remove(0)
    };
    let before = frame(false, LodSettings::OFF);
    let held = frame(true, LodSettings::OFF);
    let chosen = frame(true, LodSettings::default());
    assert_eq!(held.camera, before.camera, "LOD0 as before");
    assert_eq!(held.triangles, before.triangles);
    assert!(held
        .cascades
        .iter()
        .all(|c| c.coarser == 0 && c.left_out == 0));
    for (h, b) in held.cascades.iter().zip(&before.cascades) {
        assert_eq!((h.instances, h.triangles), (b.instances, b.triangles));
        assert!(h.vertices < b.vertices, "the depth chain's LOD0 is welded");
    }
    assert!(chosen.camera.coarser > 0, "{:?}", chosen.camera);
    assert!(chosen.camera.triangles < held.camera.triangles);
    assert!(
        chosen.cascades.iter().any(|c| c.coarser > 0),
        "{:?}",
        chosen.cascades
    );
    let shadows = |s: &FrameStats| s.cascades.iter().map(|c| c.triangles).sum::<u64>();
    assert!(shadows(&chosen) < shadows(&held));
}

/// Run in release with `--ignored --nocapture`; `SHOAL_BENCH_WAYS=all` adds the other ways.
#[test]
#[ignore = "a benchmark"]
fn a_crowded_frame_is_timed() {
    crowded_frames("pooled, multi-draws", true, true, true);
    if std::env::var("SHOAL_BENCH_WAYS").is_ok_and(|w| w == "all") {
        crowded_frames("pooled, draws one by one", true, false, false);
        crowded_frames("no pool, draws one by one", false, false, false);
    }
}

/// With `serial`, timed on one thread too.
fn crowded_frames(way: &str, pool: bool, multi_draw: bool, serial: bool) {
    // `SHOAL_PROFILE` and the rest as a developer's build reads them (ADR 0063).
    let config = RendererConfig::from_env();
    let mut r = Renderer::with_config(noop_context(), 1920, 1080, frame_pool(), &config);
    r.set_pool_meshes(pool);
    r.set_multi_draw(multi_draw);
    assert_eq!(
        r.multi_draw(),
        multi_draw,
        "the noop device draws multi-draws"
    );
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
        for (p, h) in r
            .add_mesh_parts(&cube.vertices, &lists)
            .into_iter()
            .enumerate()
        {
            her.push(
                DrawItem::new(h, paints[(c * 5 + p) % paints.len()], at).with_layers(LAYER_INSIDE),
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
                people: false,
            }),
            layers: LAYER_INSIDE,
            bounces: true,
        })
        .collect();
    let light = Lighting::from_sun_elevation(35.0, 60.0);
    let frames = 240;
    let mut items = Vec::with_capacity(her.len());
    let mut frame = |r: &mut Renderer, k: usize| {
        // She rocks: every item moves a little every frame.
        let ship = Mat4::from_rotation_z(0.02 * (k as f32 * 0.05).sin());
        items.clear();
        // Every eighth frame a cell goes undrawn: a new list, its batches sorted afresh.
        let shown = if k.is_multiple_of(8) {
            her.len() - 120
        } else {
            her.len()
        };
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
        let (stats, cpu, wall) = r.bench_frame(&items, &cam, &light);
        // Staging apart: noop's is fresh zeroed memory, where D3D12 hands out placed memory.
        let staged = r.timings().staged_in.as_secs_f64() * 1e3;
        let mut phases = Vec::new();
        let mut from = 0.0;
        for &(name, at) in &r.timings().prepare_marks {
            let ms = at - from;
            phases.push((name, if name == "staged" { ms - staged } else { ms }));
            from = at;
        }
        // Submission is wgpu's checks of the command buffers; on noop nothing waits for a GPU.
        let prepared = r.timings().prepared_in.as_secs_f64() * 1e3;
        let cpu = cpu.as_secs_f64() * 1e3;
        let recorded = cpu - prepared;
        let submitted = (wall.as_secs_f64() * 1e3) - cpu;
        (
            stats,
            cpu - staged,
            prepared - staged,
            phases,
            (recorded, submitted, r.timings().recorded_draws),
        )
    };
    // `SHOAL_BENCH_TICK=ms`: a match's tick beside, busy that long every 33 ms (ADR 0044).
    let _tick = std::env::var("SHOAL_BENCH_TICK")
        .ok()
        .and_then(|ms| ms.parse::<f64>().ok())
        .map(|ms| {
            let background =
                std::env::var("SHOAL_BENCH_TICK_PRIORITY").is_ok_and(|p| p == "background");
            println!(
                "a tick of {ms} ms every 33 ms beside, its threads {}",
                if background {
                    "below the frame's"
                } else {
                    "as the frame's"
                }
            );
            TickLoad::start(ms, background)
        });
    let par = r.record_jobs;
    let ways: &[(&str, usize)] = if serial {
        &[("parallel", par), ("serial", 1)]
    } else {
        &[("parallel", par)]
    };
    for &(name, jobs) in ways {
        r.record_jobs = jobs;
        for k in 0..10 {
            frame(&mut r, k);
        }
        let (mut all, mut prep, mut sorted) = (Vec::new(), Vec::new(), Vec::new());
        let (mut recorded, mut submitted, mut commands) = (Vec::new(), Vec::new(), 0);
        let mut phases: Vec<(&str, Vec<f64>)> = Vec::new();
        let mut last = FrameStats::default();
        for k in 0..frames {
            let (stats, ms, prep_ms, marks, (rec, sub, cmds)) = frame(&mut r, k);
            all.push(ms);
            prep.push(prep_ms);
            recorded.push(rec);
            submitted.push(sub);
            commands = cmds;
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
            "{way}, {name}: {} items, {} draws in {commands} draw commands, {} instances lit, {} shadow instances: frame median {:.2} ms p90 {:.2} p99 {:.2}; prepare median {:.2} ms p90 {:.2}, of a new list {:.2} (staging apart); passes recorded median {:.2} ms p90 {:.2}; submitted median {:.2} ms",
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
            q(&mut recorded, 0.5),
            q(&mut recorded, 0.9),
            q(&mut submitted, 0.5),
        );
        let each: Vec<String> = phases
            .iter_mut()
            .map(|(name, v)| format!("{name} {:.3}", q(v, 0.5)))
            .collect();
        println!("  batching's phases, median ms: {}", each.join(", "));
    }
}

/// A match's tick: all threads but two busy so many ms every 33 ms, until dropped.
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

/// A size of zero (a minimised window) is ignored.
#[test]
fn a_resized_renderer_records_at_its_new_size() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
    r.ocean = Some(OceanSettings::default());
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc::default());
    let items = [DrawItem::new(
        ball,
        paint,
        Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0)),
    )];
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let cam = Camera::default();
    for (size, kept) in [
        ((640, 360), (640, 360)),
        ((0, 200), (640, 360)),
        ((97, 61), (97, 61)),
    ] {
        r.resize(size.0, size.1);
        assert_eq!(r.size(), kept);
        let (w, h, px, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), kept);
        assert_eq!(px.len(), (w * h * 4) as usize);
    }
}

/// ADR 0318: a still is metered, then averaged; a film's draft is drawn as the window's frame is.
#[test]
fn a_live_capture_draws_its_frame_once() {
    let mut r = Renderer::new(noop_context(), 64, 48, frame_pool());
    r.antialias = Antialias::Taa;
    let (cam, light) = (Camera::default(), Lighting::from_sun_elevation(30.0, 200.0));
    let (w, h, px, _) = r.capture_live(&[], &cam, &light, |_| {});
    assert_eq!((w, h, px.len()), (64, 48, 64 * 48 * 4));
    assert_eq!(r.drawn(), 1);
    r.capture(&[], &cam, &light);
    assert!(r.drawn() > 16, "{}", r.drawn());
}

/// ADR 0648: in and out of the sea, by files of its own; what those change past it is named.
#[test]
fn a_moment_is_captured_by_another_set_of_shaders() {
    let mut r = Renderer::new(noop_context(), 64, 48, frame_pool());
    r.antialias = Antialias::Taa;
    r.ocean = Some(OceanSettings::default());
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc::default());
    let items = [DrawItem::new(ball, paint, Mat4::IDENTITY)];
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let mut same = r.shader_set(ShaderFiles::new());
    assert!(same.left_as_built.is_empty(), "{:?}", same.left_as_built);
    for height in [2.0, -2.0] {
        let cam = Camera::look_at(Vec3::new(6.0, height, 0.0), Vec3::ZERO);
        let (w, h, px) = r.capture_by(&mut same, &items, &cam, &light);
        assert_eq!((w, h, px.len()), (64, 48, 64 * 48 * 4));
        r.capture(&items, &cam, &light);
    }
    let shaders = concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/");
    let added = |name: &str| {
        let text = std::fs::read_to_string(format!("{shaders}{name}.wgsl")).expect("a shader");
        (name.to_string(), format!("{text}\nfn added() {{}}\n"))
    };
    let other = r.shader_set(ShaderFiles::from([added("ocean"), added("taa")]));
    assert_eq!(other.left_as_built, ["taa"]);
}

#[test]
fn a_lost_device_is_a_failure_not_a_panic() {
    let r = Renderer::new(noop_context(), 64, 64, frame_pool());
    assert_eq!(r.device_failure(), None);
    r.ctx.device.destroy();
    let _ = r.ctx.device.poll(wgpu::PollType::wait_indefinitely());
    let why = r.device_failure().expect("the loss kept");
    assert!(why.contains("lost"), "{why}");
}

#[test]
fn what_the_tables_cannot_hold_is_counted() {
    let mut r = Renderer::new(noop_context(), 64, 64, frame_pool());
    r.ocean = Some(OceanSettings::default());
    let patch = FoamPatch {
        middle: glam::Vec2::ZERO,
        along: glam::Vec2::X,
        size: glam::Vec2::ONE,
        surface: 1.0,
        deep: 0.0,
    };
    let hold = DryBox {
        to_local: Mat4::IDENTITY,
        half: Vec3::ONE,
    };
    r.set_foam_patches(&vec![patch; MAX_FOAM_PATCHES + 3]);
    r.set_dry_boxes(&vec![hold; MAX_DRY_BOXES + 1]);
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let (_, _, _, stats) = r.capture(&[], &Camera::default(), &light);
    assert_eq!(
        stats.dropped,
        Dropped {
            foam_patches: 3,
            dry_boxes: 1,
            ..Default::default()
        }
    );
    r.set_foam_patches(&[patch]);
    r.set_dry_boxes(&[]);
    let (_, _, _, stats) = r.capture(&[], &Camera::default(), &light);
    assert_eq!(stats.dropped, Dropped::default());
}

/// A triangle that one joint bears.
fn borne_corners() -> [SkinnedVertex; 3] {
    [[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]].map(|[x, y]| SkinnedVertex {
        base: Vertex {
            pos: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            ..Vertex::default()
        },
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    })
}

#[test]
fn a_person_is_drawn_by_the_passes_that_see_them_alone() {
    let mut r = Renderer::new(noop_context(), 64, 64, frame_pool());
    let material = r.add_material(&MaterialDesc::default());
    let mesh = r.add_skinned_mesh(&borne_corners(), &[0, 1, 2]);
    // Behind the eye, then before it.
    let day = Lighting::from_sun_elevation(30.0, 90.0);
    let ahead = Lighting::from_sun_elevation(30.0, 270.0);
    let dark = Lighting {
        key: Some(Key {
            toward: Vec3::Y,
            color: Vec3::ZERO,
            angular_radius: 0.0,
        }),
        ..day
    };
    let mut drawn = |z: f32, light: &Lighting| {
        let one = SkinnedItem {
            mesh,
            material,
            transform: Mat4::from_translation(Vec3::new(0.0, 1.0, z)),
            palette_offset: 0,
            layers: LAYER_OPEN_AIR,
            wet: Wet::DRY,
        };
        r.set_skinned(&[one], &[Mat4::IDENTITY]);
        let eye = Camera {
            position: Vec3::Y,
            ..Camera::default()
        };
        let (_, _, _, stats) = r.capture(&[], &eye, light);
        (stats.triangles, stats.draw_calls)
    };
    let (seen, behind) = (drawn(-5.0, &day), drawn(5.0, &day));
    assert_eq!(seen.0 - behind.0, 1, "before the eye, then behind it");
    let (unlit, nowhere) = (drawn(-5.0, &dark), drawn(5.0, &dark));
    assert!(unlit.1 < seen.1, "{unlit:?} casts no shadow, as {seen:?}");
    assert!(nowhere.1 < behind.1, "{behind:?} casts one from behind");
    let away = drawn(5.0, &ahead);
    assert_eq!(away.1, nowhere.1, "its shadow falls where none is seen");
}

#[test]
fn a_skinned_mesh_removed_is_drawn_no_more_and_the_others_still_are() {
    let mut r = Renderer::new(noop_context(), 64, 64, frame_pool());
    let paint = r.add_material(&MaterialDesc::default());
    let corners = borne_corners();
    let [first, second] = [(); 2].map(|()| r.add_skinned_mesh(&corners, &[0, 1, 2]));
    let item = |mesh| SkinnedItem {
        mesh,
        material: paint,
        transform: Mat4::from_translation(Vec3::new(0.0, 1.0, -5.0)),
        palette_offset: 0,
        layers: LAYER_OPEN_AIR,
        wet: Wet::DRY,
    };
    let (cam, light) = (Camera::default(), Lighting::from_sun_elevation(30.0, 200.0));
    r.set_skinned(&[item(first), item(second)], &[Mat4::IDENTITY]);
    let (_, _, _, both) = r.capture(&[], &cam, &light);
    r.remove_skinned_mesh(first);
    assert_eq!(r.skinned_held(), 1);
    // Set or still set, the one removed is left out.
    let (_, _, _, kept) = r.capture(&[], &cam, &light);
    r.set_skinned(&[item(first), item(second)], &[Mat4::IDENTITY]);
    let (_, _, _, asked) = r.capture(&[], &cam, &light);
    let drawn = [both, kept, asked].map(|stats| stats.triangles);
    assert_eq!(drawn[0] - drawn[1], 1, "{drawn:?}");
    assert_eq!(drawn[1], drawn[2]);
    assert_ne!(r.add_skinned_mesh(&corners, &[0, 1, 2]), first);
}

/// ADR 0063: drawing with a stale handle is skipped and counted (a panic in a debug build).
#[test]
fn a_stale_handle_names_nothing_once_its_slot_is_taken_again() {
    let mut r = Renderer::new(noop_context(), 64, 64, frame_pool());
    let paint = r.add_material(&MaterialDesc::default());
    let old = r.add_mesh(&MeshData::sphere(1.0, 6, 8));
    r.remove_mesh(old);
    let new = r.add_mesh(&MeshData::cuboid(Vec3::ONE));
    assert_eq!(old.index(), new.index());
    assert_ne!(old, new);
    r.remove_mesh(old);
    assert_eq!(r.held().0, 1, "the stale handle freed nothing");
    assert_eq!(r.mesh_sphere(new).w, Vec3::splat(0.5).length());
    let old_picture = r.add_texture_rgba8(1, 1, &[255; 4], true);
    r.remove_texture(old_picture);
    let _new_picture = r.add_texture_rgba8(1, 1, &[0; 4], true);
    let at = Mat4::from_translation(Vec3::new(0.0, 1.0, -6.0));
    let cam = Camera::default();
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let (_, _, _, stats) = r.capture(&[DrawItem::new(new, paint, at)], &cam, &light);
    assert_eq!((stats.stale, stats.camera.instances), (0, 1));
    r.sprites_mut().push(Sprite {
        at: Vec3::new(0.0, 1.0, -5.0),
        size: 1.0,
        rotation: 0.0,
        colour: Vec4::ONE,
        glow: Vec3::ZERO,
        shape: SpriteShape::Facing,
        texture: old_picture,
        tile: Sprite::WHOLE,
        layers: LAYER_OPEN_AIR,
        wet: false,
        froth: false,
    });
    let stale = [
        DrawItem::new(new, paint, at),
        DrawItem::new(old, paint, at),
        DrawItem::new(MeshHandle::placeholder(0), paint, at),
    ];
    let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        r.capture(&stale, &cam, &light).3
    }));
    if cfg!(debug_assertions) {
        assert!(drawn.is_err(), "a stale handle panics in a debug build");
    } else {
        let stats = drawn.expect("a stale handle skipped");
        assert_eq!(
            (stats.stale, stats.camera.instances, stats.sprites),
            (3, 1, 0)
        );
    }
}

/// ADR 0066; one with no block binds the renderer's zeros, a block too long is cut.
#[test]
fn a_material_extension_is_drawn_with_its_blocks() {
    let config = RendererConfig {
        material_extension: Some(MaterialExtension {
            wgsl: "#import plated\n\
                   fn material_extension(p: vec2<f32>, fw: vec2<f32>, height: vec2<f32>, \
                   hand: f32, upright: f32, own: f32, o: ptr<function, Plated>) {\n\
                   (*o).paint = vec4<f32>(mat_ext[0].rgb, mat_ext[1].x);\n}\n"
                .into(),
            vec4s: 2,
        }),
        ..Default::default()
    };
    let mut r = Renderer::with_config(noop_context(), 320, 180, frame_pool(), &config);
    let plating = Plating {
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
    };
    let mut desc = MaterialDesc {
        plating: Some(plating),
        extension: Some(vec![[0.5, 0.2, 0.1, 0.0], [1.0; 4], [9.0; 4]]),
        ..Default::default()
    };
    let painted = r.add_material(&desc);
    let plain = r.add_material(&MaterialDesc {
        plating: Some(plating),
        ..Default::default()
    });
    let ball = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let items = [
        DrawItem::new(
            ball,
            painted,
            Mat4::from_translation(Vec3::new(-1.5, 1.0, -6.0)),
        ),
        DrawItem::new(
            ball,
            plain,
            Mat4::from_translation(Vec3::new(1.5, 1.0, -6.0)),
        ),
    ];
    let cam = Camera::default();
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    r.bench_frame(&items, &cam, &light);
    for block in [Some(vec![[0.1; 4]]), None, Some(vec![[0.3; 4]; 2])] {
        desc.extension = block.clone();
        r.update_material(painted, &desc);
        assert_eq!(r.material_desc(painted).extension, block);
        r.bench_frame(&items, &cam, &light);
    }
}

#[test]
fn a_worn_material_is_drawn_with_its_picture() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
    let held = r.held();
    assert_eq!(held.2, 3, "white, a flat normal, and no wear");
    // 4 by 4: none of each in its top-left corner, worn elsewhere.
    let mut texels = [[255u8, 0, 0, 255]; 16];
    texels[15] = [64, 200, 128, 255];
    let picture = r.add_texture_rgba8(4, 4, texels.as_flattened(), false);
    let other = r.add_texture_rgba8(1, 1, &[128, 255, 255, 255], false);
    let wear = Wear {
        map: picture,
        occlusion: 1.0,
        wears: 1.2,
        edge: Vec3::new(0.3, 0.29, 0.28),
        edge_metallic: 0.9,
        edge_roughness: 0.35,
        grime: Vec3::new(0.55, 0.48, 0.4),
        grime_roughness: 0.9,
    };
    let mut desc = MaterialDesc {
        base_color: Vec4::new(0.04, 0.04, 0.045, 1.0),
        wear: Some(wear),
        ..Default::default()
    };
    let worn = r.add_material(&desc);
    let plain = r.add_material(&MaterialDesc::default());
    assert_eq!(r.material_desc(worn).wear, Some(wear));
    assert_eq!(r.material_desc(plain).wear, None);
    // A ball laid out on the picture's lower right, and one with no second UVs.
    let mut laid = MeshData::sphere(1.0, 8, 12);
    for v in &mut laid.vertices {
        v.uv1 = Vertex::uv1_from([0.5 + v.uv[0] * 0.25, 0.5 + v.uv[1] * 0.5]);
    }
    let (laid, bare) = (r.add_mesh(&laid), r.add_mesh(&MeshData::sphere(1.0, 8, 12)));
    let at = |x: f32| Mat4::from_translation(Vec3::new(x, 1.0, -6.0));
    let items = [
        DrawItem::new(laid, worn, at(-2.5)),
        DrawItem::new(bare, worn, at(0.0)),
        DrawItem::new(laid, plain, at(2.5)),
    ];
    let cam = Camera::default();
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let (stats, ..) = r.bench_frame(&items, &cam, &light);
    assert!(stats.camera.instances >= 1 && stats.stale == 0, "{stats:?}");
    let softer = Wear { wears: 0.0, ..wear };
    let elsewhere = Wear { map: other, ..wear };
    for change in [Some(softer), None, Some(wear), Some(elsewhere)] {
        desc.wear = change;
        r.update_material(worn, &desc);
        assert_eq!(r.material_desc(worn).wear, change);
        let (stats, ..) = r.bench_frame(&items, &cam, &light);
        assert_eq!(stats.stale, 0);
    }
    // A picture removed is kept by the material made with it until that goes too.
    r.remove_texture(picture);
    r.remove_texture(other);
    r.bench_frame(&items, &cam, &light);
    assert_eq!(r.held().2, held.2, "the renderer's own three are left");
}

/// ADR 0189: a mirror's passes against the layouts, its lamps' shadows kept, its layers apart.
#[test]
fn a_mirror_before_the_eye_is_drawn_a_picture_a_frame() {
    let mut r = Renderer::new(noop_context(), 320, 180, frame_pool());
    let ball = r.add_mesh(&MeshData::sphere(0.5, 8, 12));
    let paint = r.add_material(&MaterialDesc::default());
    let at = |x: f32, z: f32| Mat4::from_translation(Vec3::new(x, 1.0, z));
    let mut own = DrawItem::new(ball, paint, at(0.0, 0.5));
    own.layers |= LAYER_MIRRORED_ONLY;
    let mut arms = DrawItem::new(ball, paint, at(0.0, -1.0));
    arms.layers |= LAYER_NOT_MIRRORED;
    let items = [DrawItem::new(ball, paint, at(1.0, -2.0)), own, arms];
    r.set_lights(&[LocalLight {
        id: 1,
        kind: LightKind::Point,
        position: Vec3::new(0.0, 2.5, -2.0),
        direction: Vec3::NEG_Y,
        color: kelvin(2900.0),
        intensity: lumens_to_candela(900.0),
        range: 8.0,
        radius: 0.05,
        shadow: Some(LightShadow {
            frame: glam::Quat::IDENTITY,
            version: 0,
            people: false,
        }),
        layers: LAYER_OPEN_AIR,
        bounces: true,
    }]);
    let glass = |id: u64, point: Vec3, normal: Vec3| Mirror {
        id,
        point,
        normal,
        glass: vec![(point, 0.6)],
        reach: 8.0,
        through: None,
    };
    let wall = glass(1, Vec3::new(0.0, 1.5, -4.0), Vec3::Z);
    let side = glass(2, Vec3::new(-2.0, 1.5, -3.0), Vec3::X);
    let cam = Camera::look_at(Vec3::new(0.0, 1.6, 0.0), Vec3::new(-0.5, 1.5, -4.0));
    let light = Lighting::from_sun_elevation(30.0, 200.0);
    let frame = r.bench_frame(&items, &cam, &light).0;
    assert_eq!(r.mirror_pictures(), 0, "none set");
    assert_eq!(
        frame.camera.instances, 2,
        "the eye's own body is a mirror's"
    );
    r.set_mirrors(&[wall, side]);
    // Small in the sight: a glass not yet drawn at once, then one every other frame.
    let mut drawn = Vec::new();
    for _ in 0..8 {
        let before = r.mirror_pictures();
        let stats = r.bench_frame(&items, &cam, &light).0;
        drawn.push(r.mirror_pictures() - before);
        assert_eq!(stats.camera.instances, frame.camera.instances);
    }
    assert_eq!(drawn[..2], [1, 1], "each new glass");
    assert!(drawn.iter().all(|&n| n <= 1), "{drawn:?}");
    assert_eq!(drawn[2..].iter().sum::<u64>(), 3, "{drawn:?}");
    r.resize(200, 120);
    let before = r.mirror_pictures();
    r.bench_frame(&items, &cam, &light);
    assert_eq!(
        r.mirror_pictures(),
        before + 1,
        "made again at the new size"
    );
    // A still draws every glass in sight, each of its samples.
    let before = r.mirror_pictures();
    r.capture(&items, &cam, &light);
    assert!(r.mirror_pictures() >= before + 2);
    let behind = Camera::look_at(Vec3::new(0.0, 1.6, -6.0), Vec3::new(0.0, 1.6, -9.0));
    let before = r.mirror_pictures();
    r.bench_frame(&items, &behind, &light);
    assert_eq!(r.mirror_pictures(), before, "from behind the glass");
    // A window's pane shows an eye before it what lies past it, and an eye past it nothing.
    let mut pane = glass(3, Vec3::new(0.0, 1.5, -1.0), Vec3::Z);
    pane.through = Some(0.4);
    r.set_mirrors(&[pane]);
    r.bench_frame(&items, &cam, &light);
    assert_eq!(r.mirror_pictures(), before + 1);
    r.bench_frame(&items, &behind, &light);
    assert_eq!(r.mirror_pictures(), before + 1, "from past the pane");
    let before = r.mirror_pictures();
    r.indirect.reflections = false;
    r.bench_frame(&items, &cam, &light);
    assert_eq!(r.mirror_pictures(), before, "with the reflections' setting");
}
