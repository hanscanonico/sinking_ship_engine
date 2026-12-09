//! The berg's and a growler's ice drawn on their own over the open sea (ADR 0031, 0049): the
//! models of `assets/models/icebergs.glb` carved as a match carves them (`ice_carving`) at a
//! Titanic's scale, painted as the game paints them (`sinking::ice_look`), from a few fixed
//! eyes: a growler near and from a deck's height, the berg with the sun behind it, the growler
//! at night (ADR 0042), and `terms`, one growler in five paints to tell its terms apart.
//! `fast` takes each from one frame under FXAA instead of TAA's sixteen, without the screen's
//! reflections and bounce; `only=NAME,NAME` takes those alone; `ev=N` sets the day's fixed
//! EV100 (14.5). Meant for the GPU: on the software adapter (WARP) its pipelines take minutes
//! to make and a shot now and then never finishes.
//!
//! `cargo run --release -p last_one_dry --example ice_shots -- [out_dir [width height]] [fast] [only=terms,berg] [ev=14.5]`

use glam::{Mat4, Vec3};
use last_one_dry::sinking::ice_look;
use shoal_render::*;

/// A part of the file's corners and normals, three a face, in its own frame.
fn part(model: &shoal_asset::Model, name: &str) -> (Vec<sim::Vec3>, Vec<sim::Vec3>) {
    let mut corners = Vec::new();
    let mut normals = Vec::new();
    for part in model.parts.iter().filter(|p| p.root_name == name) {
        let turn = part.transform.inverse().transpose();
        for &index in &part.mesh.indices {
            let v = part.mesh.vertices[index as usize];
            let p = part.transform.transform_point3(Vec3::from(v.pos));
            let n = turn
                .transform_vector3(Vec3::from(v.normal))
                .normalize_or(Vec3::Y);
            corners.push(sim::Vec3::new(p.x as f64, p.y as f64, p.z as f64));
            normals.push(sim::Vec3::new(n.x as f64, n.y as f64, n.z as f64));
        }
    }
    (corners, normals)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "captures/ice".into());
    let width: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(480);
    let height: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(270);
    let fast = args.iter().any(|a| a == "fast");
    let only: Vec<String> = args
        .iter()
        .find_map(|a| a.strip_prefix("only="))
        .map(|names| names.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| o == name);
    std::fs::create_dir_all(&out).expect("out dir");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let model = shoal_asset::load_gltf_meshes(root.join("assets/models/icebergs.glb"))
        .expect("assets/models/icebergs.glb");

    // A Titanic's berg is some 30 m over the sea: the models' measure times 3.
    let scale = 3.0;
    let carve = |name: &str, size: f64, growler: bool| {
        use drawing::ice_carving::{carve, Carving};
        let (corners, normals) = part(&model, name);
        let (least, most) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
            (lo.min(c.y), hi.max(c.y))
        });
        let corners: Vec<sim::Vec3> = corners.iter().map(|&c| c * size).collect();
        let tall = (most - least) * size;
        // A growler floats a fifth out of the sea (`GROWLER_FREEBOARD`); the berg as modelled.
        let over = if growler {
            0.2 * tall - most * size
        } else {
            0.0
        };
        let carving = Carving {
            sea: -over,
            height: if growler { tall } else { most * size },
            above: most * size + over,
            blade: None,
            growler,
        };
        let mut rng = sim::seed_streams::SeedStreams::derive(1701, name);
        let (vertices, indices) = carve(&corners, &normals, &carving, &mut rng);
        (vertices, indices, over as f32)
    };

    // Carved first, on the CPU, as a match does on its own thread.
    let start = std::time::Instant::now();
    let carved = [
        carve("growler_b", scale, true),
        carve("growler_a", scale * 0.7, true),
        carve("berg_tabular", scale, false),
    ];
    println!("ice carved in {:.0?}", start.elapsed());

    let ctx = GpuContext::new(None).expect("a GPU");
    let mut r = Renderer::new(ctx, width, height, shoal_render::pool_per_core());
    println!(
        "{} ({}): renderer made at {:.0?}",
        r.ctx.info.name,
        r.ctx.info.backend,
        start.elapsed()
    );
    r.ocean = Some(OceanSettings::default());
    r.time = 10.0;
    // By day a fixed exposure, a bright day's (`ev=` sets another), so the ice is seen as it
    // stands against the sea and the sky rather than as a meter makes of a frame mostly sea.
    let ev = args
        .iter()
        .find_map(|a| a.strip_prefix("ev=")?.parse().ok())
        .unwrap_or(14.5);
    r.exposure = Exposure::Fixed { ev100: ev };
    if fast {
        r.antialias = Antialias::Fxaa;
        r.indirect.reflections = false;
        r.indirect.bounce = false;
    }
    let berg_ice = r.add_material(&ice_look::ice_look(false));
    let growler_ice = r.add_material(&ice_look::ice_look(true));
    let [growler, growler2, berg] = carved.map(|(vertices, indices, over)| {
        let vertices: &[Vertex] = bytemuck::cast_slice(&vertices);
        (r.add_mesh_parts(vertices, &[&indices])[0], over)
    });
    let ((growler, g_over), (growler2, g2_over), (berg, _)) = (growler, growler2, berg);

    let mut items = vec![
        DrawItem::new(
            growler,
            growler_ice,
            Mat4::from_translation(Vec3::new(0.0, g_over, 0.0)) * Mat4::from_rotation_y(0.6),
        ),
        DrawItem::new(
            growler2,
            growler_ice,
            Mat4::from_translation(Vec3::new(-9.0, g2_over, -7.0)) * Mat4::from_rotation_y(2.0),
        ),
        DrawItem::new(
            berg,
            berg_ice,
            Mat4::from_translation(Vec3::new(40.0, 0.0, -170.0)) * Mat4::from_rotation_y(0.4),
        ),
    ];
    for item in &mut items {
        item.layers = LAYER_OPEN_AIR;
    }

    let day = Lighting::from_sun_elevation(24.0, 200.0);
    let against = Lighting::from_sun_elevation(14.0, 280.0);
    let shots = [
        (
            "growler_near",
            Camera::look_at(Vec3::new(8.0, 3.0, 9.0), Vec3::new(0.0, -0.2, 0.0)),
            &day,
        ),
        (
            "growler_deck",
            Camera::look_at(Vec3::new(30.0, 16.0, 38.0), Vec3::new(-3.0, -1.0, -3.0)),
            &day,
        ),
        (
            "berg",
            Camera::look_at(Vec3::new(0.0, 6.0, 20.0), Vec3::new(40.0, 14.0, -170.0)),
            &day,
        ),
        (
            "berg_against_sun",
            Camera::look_at(Vec3::new(0.0, 6.0, 20.0), Vec3::new(40.0, 14.0, -170.0)),
            &against,
        ),
    ];
    // `terms`: one growler in five paints side by side, to tell the ice's terms apart: as drawn,
    // without its light through (`through` 0), without its sparkle, without either, and its
    // material's plain white without the ice.
    if wanted("terms") {
        let base = ice_look::ice_look(true);
        let with = |f: &dyn Fn(&mut shoal_render::Ice)| {
            let mut m = base.clone();
            if let Some(ice) = m.ice.as_mut() {
                f(ice);
            }
            m
        };
        let looks = [
            base.clone(),
            with(&|i| i.through = 0.0),
            with(&|i| i.sparkle = 0.0),
            with(&|i| {
                i.through = 0.0;
                i.sparkle = 0.0
            }),
            MaterialDesc {
                ice: None,
                normal_scale: 1.0,
                ..base.clone()
            },
        ];
        let line: Vec<DrawItem> = looks
            .iter()
            .enumerate()
            .map(|(k, look)| {
                let m = r.add_material(look);
                let mut item = DrawItem::new(
                    growler2,
                    m,
                    Mat4::from_translation(Vec3::new(-16.0 + 8.0 * k as f32, g2_over, -22.0)),
                );
                item.layers = LAYER_OPEN_AIR;
                item
            })
            .collect();
        let cam = Camera::look_at(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 0.0, -22.0));
        let (w, h, px, _) = r.capture(&line, &cam, &day);
        let path = format!("{out}/terms.png");
        image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
        println!("wrote {path} at {:.0?}", start.elapsed());
    }
    for (name, cam, light) in shots {
        if !wanted(name) {
            continue;
        }
        let (w, h, px, _) = r.capture(&items, &cam, light);
        let path = format!("{out}/{name}.png");
        image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
        println!("wrote {path} at {:.0?}", start.elapsed());
    }

    if !wanted("growler_night") {
        return;
    }
    r.exposure = Exposure::Auto {
        min_ev: -5.0,
        max_ev: 8.0,
        compensation: 1.0,
        speed_up: 3.0,
        speed_down: 1.2,
    };
    let mut night = Lighting::from_sun_elevation(-28.0, 134.0);
    night.cloud_cover = 0.12;
    night.cloud_thickness = 5.0;
    night.purkinje = 0.5;
    let cam = Camera::look_at(Vec3::new(30.0, 16.0, 38.0), Vec3::new(-3.0, -1.0, -3.0));
    let (w, h, px, _) = r.capture(&items, &cam, &night);
    let path = format!("{out}/growler_night.png");
    image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
    println!("wrote {path}");
}
