//! What her passes draw of her items, counted on wgpu's noop backend (no GPU opened): the
//! Titanic dressed as the game dresses her (her body, her fittings culled far off as `far.rs`
//! culls them, those on hinges), seen from a few eyes, each pass's instances, triangles and
//! corners, with levels of detail and without (ADR 0051). A measure, not a check:
//!
//! `cargo test --release -p last_one_dry lod_counts -- --ignored --nocapture`
//!
//! `SHOAL_LOD_PIXELS`, `SHOAL_LOD_TEXELS` and `SHOAL_LOD_CULL_TEXELS` set the levels' settings
//! as in the game.

use crate::dressing::{fittings, outside_camera, plan_lamps, room_camera, ship_items, waterline};
use crate::{far, paints};
use glam::{Mat4, Vec3};
use shoal_jobs::JobPool;
use shoal_render::{Camera, DrawItem, Lighting, Renderer};
use shoal_render::{FrameStats, GpuContext, LodSettings, PassGeometry, RendererConfig};
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;

/// A renderer on the noop backend, `width` by `height`, with the device the game asks for and
/// her livery its material extension.
pub(crate) fn noop_renderer(width: u32, height: u32) -> Renderer {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::NOOP;
    desc.backend_options.noop = wgpu::NoopBackendOptions::enabled();
    let flags = desc.flags;
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("the noop adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("noop"),
        required_features: shoal_render::wanted_features(adapter.features()),
        required_limits: shoal_render::required_limits(&adapter.limits()),
        ..Default::default()
    }))
    .expect("the noop device");
    let ctx = GpuContext {
        instance,
        flags,
        adapter,
        device,
        queue,
        surface: None,
        info: shoal_render::GpuInfo {
            name: "noop".into(),
            backend: "noop".into(),
        },
    };
    let config = RendererConfig {
        material_extension: Some(crate::livery::extension()),
        ..Default::default()
    };
    Renderer::with_config(ctx, width, height, shoal_render::pool_per_core(), &config)
}

/// Her items as the game draws them at rest, dressed into `r`: her body's, and her fittings (far
/// off culled per eye) with those on hinges.
struct Dressed {
    body: Vec<DrawItem>,
    fittings: far::FarFittings,
    hinged: Vec<DrawItem>,
    ship: Mat4,
}

fn dress(r: &mut Renderer, config: &MatchConfig) -> Dressed {
    let textures = paints::PaintTextures::load().expect("her paints' textures");
    let uploaded = paints::upload(r, &textures);
    let livery = drawing::livery::ShipLivery::of(&config.ship);
    let paints = paints::ship_materials(r, &uploaded, Some(&livery));
    let body = ship_items(r, &config.ship, &paints);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let pool = JobPool::new(threads);
    let lamps = plan_lamps(&config.ship);
    let dressed = fittings(r, config, &pool, &lamps);
    let (fittings, hinged) = (dressed.still, dressed.hinged);
    Dressed {
        body,
        fittings: far::FarFittings::of(r, fittings),
        hinged: hinged.into_iter().map(|(_, item)| item).collect(),
        ship: Mat4::from_translation(Vec3::new(0.0, -waterline(&config.ship), 0.0)),
    }
}

impl Dressed {
    /// What is drawn from `eye`, as `Play::scene` lays it out at rest.
    fn items(&mut self, eye: Vec3) -> Vec<DrawItem> {
        let ship = self.ship;
        let mut items: Vec<DrawItem> = self
            .body
            .iter()
            .map(|item| DrawItem {
                transform: ship,
                ..*item
            })
            .collect();
        self.fittings.drawn(ship, |_| ship, eye, &mut items, None);
        items.extend(self.hinged.iter().map(|item| DrawItem {
            transform: ship * item.transform,
            ..*item
        }));
        items
    }
}

/// On the platform named like `named`, a fifth of the way from her stern, at eye height, looking
/// to her bow and a little down: as a seat on deck sees her.
fn deck_camera(layout: &ShipLayout, named: &str, ship: Mat4) -> Camera {
    let deck = layout
        .platforms
        .iter()
        .find(|p| p.name.to_lowercase().contains(named))
        .unwrap_or_else(|| panic!("no platform named like {named}"));
    let x = deck.area.position.x + deck.area.size.x * 0.2;
    let z = deck.area.position.y + deck.area.size.y * 0.3;
    let eye = Vec3::new(x as f32, deck.height as f32 + 1.6, z as f32);
    let ahead = eye + Vec3::new(10.0, -1.0, 0.5);
    let mut camera = Camera::look_at(ship.transform_point3(eye), ship.transform_point3(ahead));
    camera.near = 0.05;
    camera.fov_y = 90f32.to_radians();
    camera
}

fn row(name: &str, g: &PassGeometry) -> String {
    format!(
        "  {name:<8} {:>7} inst {:>6} batches {:>10} tris {:>10} verts {:>7} coarser {:>6} out",
        g.instances, g.batches, g.triangles, g.vertices, g.coarser, g.left_out
    )
}

fn total(s: &FrameStats) -> (u64, u64) {
    // The camera's two passes (the prepass and the lit pass), the cascades, the cube faces.
    let mut t = 2 * s.camera.triangles + s.faces.triangles;
    let mut v = 2 * s.camera.vertices + s.faces.vertices;
    for c in &s.cascades {
        t += c.triangles;
        v += c.vertices;
    }
    (t, v)
}

/// A mesh's levels as `Renderer::mesh_levels` gives them: triangles, corners, error.
type Levels = Vec<(u32, u32, f32)>;

/// The meshes `items` draw, by the triangles all their instances take at LOD0: the heaviest with
/// their two chains (triangles, corners, error in mm), and what the whole comes to at each level
/// of each chain (as a share of LOD0's triangles and corners).
fn meshes_by_weight(r: &Renderer, items: &[DrawItem]) {
    let mut count: std::collections::BTreeMap<shoal_render::MeshHandle, u64> = Default::default();
    for it in items {
        *count.entry(it.mesh).or_default() += 1;
    }
    let rows: Vec<(u64, u32, Levels, Levels, f32)> = count
        .into_iter()
        .map(|(mesh, n)| {
            (
                n,
                mesh.index(),
                r.mesh_levels(mesh, false),
                r.mesh_levels(mesh, true),
                r.mesh_sphere(mesh).w,
            )
        })
        .collect();
    let weight = |row: &(u64, u32, Levels, Levels, f32)| row.0 * u64::from(row.2[0].0);
    let mut rows = rows;
    rows.sort_by_key(|row| std::cmp::Reverse(weight(row)));
    let (t0, v0): (u64, u64) = rows
        .iter()
        .map(|r| (r.0 * u64::from(r.2[0].0), r.0 * u64::from(r.2[0].1)))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let at = |depth: bool, k: usize| -> (f64, f64) {
        let (t, v) = rows.iter().fold((0u64, 0u64), |acc, r| {
            let levels = if depth { &r.3 } else { &r.2 };
            let l = levels[k.min(levels.len() - 1)];
            (acc.0 + r.0 * u64::from(l.0), acc.1 + r.0 * u64::from(l.1))
        });
        (100.0 * t as f64 / t0 as f64, 100.0 * v as f64 / v0 as f64)
    };
    println!(
        "{} meshes, {t0} triangles and {v0} corners at LOD0, each item once;",
        rows.len()
    );
    for (name, depth) in [("camera", false), ("depth", true)] {
        let each: Vec<String> = (0..4)
            .map(|k| {
                let (t, v) = at(depth, k);
                format!("LOD{k} {t:.0}% tris {v:.0}% corners")
            })
            .collect();
        println!("  the whole in the {name} chain: {}", each.join(", "));
    }
    // The indices these meshes keep, each once: LOD0, and every level of both chains (a depth
    // chain that is the camera's LOD0 again is not laid out twice).
    let (mut lod0, mut all) = (0u64, 0u64);
    for r in &rows {
        lod0 += u64::from(r.2[0].0);
        all += r.2.iter().map(|l| u64::from(l.0)).sum::<u64>();
        if r.3.len() > 1 || r.3[0] != r.2[0] {
            all += r.3.iter().map(|l| u64::from(l.0)).sum::<u64>();
        }
    }
    let mb = |t: u64| (t * 12) as f64 / (1024.0 * 1024.0);
    println!(
        "  their indices: LOD0 {:.1} MB, with every level {:.1} MB",
        mb(lod0),
        mb(all)
    );
    let show = |levels: &Levels| -> String {
        let each: Vec<String> = levels
            .iter()
            .map(|(t, v, e)| format!("{t}t/{v}v {:.1}mm", e * 1000.0))
            .collect();
        each.join(" | ")
    };
    for row in rows.iter().take(30) {
        println!(
            "  mesh {:>5} x{:>5} r {:>5.2} m: {:>8} tris; camera {}; depth {}",
            row.1,
            row.0,
            row.4,
            weight(row),
            show(&row.2),
            show(&row.3)
        );
    }
}

#[test]
#[ignore = "a measure: run with --ignored --nocapture"]
fn lod_counts() {
    let config = bots::config("titanic", 1701, 128);
    let (width, height) = (1920, 1080);
    let light = Lighting::from_sun_elevation(35.0, 215.0);
    let mut sums: Vec<(String, (u64, u64))> = Vec::new();
    for levels in [false, true] {
        let mut r = noop_renderer(width, height);
        r.set_lod_levels(levels);
        r.lod = if levels {
            RendererConfig::from_env().lod
        } else {
            LodSettings::OFF
        };
        let t = std::time::Instant::now();
        let mut her = dress(&mut r, &config);
        println!(
            "\n=== levels {}: dressed in {:.2} s; {:?}",
            if levels { "ON" } else { "OFF" },
            t.elapsed().as_secs_f64(),
            r.lod
        );
        let ship = her.ship;
        if levels {
            meshes_by_weight(&r, &her.items(Vec3::new(0.0, 10.0, 0.0)));
        }
        let eyes = [
            ("outside (menu, crowd)", {
                let mut c = outside_camera(&config.ship);
                c.fov_y = 70f32.to_radians();
                c
            }),
            ("boat deck", deck_camera(&config.ship, "boat", ship)),
            (
                "forward well deck",
                deck_camera(&config.ship, "forward well", ship),
            ),
            (
                "engine room",
                room_camera(&config.ship, "engine room", ship),
            ),
            ("smoking room", room_camera(&config.ship, "smoking", ship)),
        ];
        for (name, cam) in eyes {
            let items = her.items(cam.position);
            r.bench_frame(&items, &cam, &light);
            // The median of some frames: the whole frame on the CPU, its batching, and the
            // passes' scan (where each item's level is chosen). With levels, frames choosing
            // them and frames not (every item at LOD0) alternate on the same renderer.
            let chosen = r.lod;
            let ways: &[LodSettings] = if levels {
                &[LodSettings::OFF, chosen]
            } else {
                &[chosen]
            };
            let mut times: Vec<Vec<[f64; 3]>> = vec![Vec::new(); ways.len()];
            let mut stats = None;
            for _ in 0..21 {
                for (w, &way) in ways.iter().enumerate() {
                    r.lod = way;
                    let t = std::time::Instant::now();
                    stats = Some(r.bench_frame(&items, &cam, &light).0);
                    let mark = |name: &str| {
                        r.timings()
                            .prepare_marks
                            .iter()
                            .find(|m| m.0 == name)
                            .map_or(0.0, |m| m.1)
                    };
                    times[w].push([
                        t.elapsed().as_secs_f64() * 1e3,
                        r.timings().prepared_in.as_secs_f64() * 1e3,
                        mark("passes") - mark("seen"),
                    ]);
                }
            }
            let stats = stats.expect("a frame");
            let median = |w: usize, k: usize| {
                let mut v: Vec<f64> = times[w].iter().map(|t| t[k]).collect();
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            for (w, way) in ways.iter().enumerate() {
                println!(
                    "{name}: {} items, levels {}chosen; frame {:.2} ms, batching {:.2} ms, the \
                     passes' scan {:.3} ms (medians of {})",
                    items.len(),
                    if way.select { "" } else { "not " },
                    median(w, 0),
                    median(w, 1),
                    median(w, 2),
                    times[w].len()
                );
            }
            println!("{}", row("camera", &stats.camera));
            for (c, g) in stats.cascades.iter().enumerate() {
                println!("{}", row(&format!("c{c}"), g));
            }
            println!("{}", row("faces", &stats.faces));
            let (t, v) = total(&stats);
            println!("  all passes: {t} triangles, {v} corners (the camera's counted twice)");
            sums.push((
                format!("{name} [{}]", if levels { "on" } else { "off" }),
                (t, v),
            ));
        }
    }
    println!("\n=== before -> after (all passes' triangles, corners)");
    let half = sums.len() / 2;
    for k in 0..half {
        let (name, (t0, v0)) = &sums[k];
        let (_, (t1, v1)) = &sums[k + half];
        println!(
            "  {name}: {t0} -> {t1} triangles ({:.0}%), {v0} -> {v1} corners ({:.0}%)",
            100.0 * *t1 as f64 / *t0 as f64,
            100.0 * *v1 as f64 / *v0 as f64
        );
    }
}
