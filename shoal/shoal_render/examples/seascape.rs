//! Headless capture of the open sea with a block-out ship:
//! `cargo run -p shoal_render --example seascape -- out.png [sun_elevation] [time]`. Two views
//! by the sun given, and a third, `_night`, of the night she sank on (ADR 0042): the sun far
//! under, the stars, her ports lit in a row, two deck lamps, her glow over the sea and the
//! night's exposure.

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
    let width: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1600);
    let height: u32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(900);
    let ctx = GpuContext::new(None).expect("a GPU");
    let mut r = Renderer::new(ctx, width, height, shoal_render::pool_per_core());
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
    // Afloat (ADR 0048): her plating wet against the sea; settling by her stern (-x), whose end
    // goes down a tenth of a metre a second; and over the last two minutes trimmed down by the
    // stern, so her bow has risen out of the sea and dries.
    let wet = Wet::sea(1.0, 0.6);
    let at = |up: f32, trim: f32| {
        Mat4::from_translation(Vec3::new(0.0, up, -60.0))
            * Mat4::from_rotation_z(trim)
            * Mat4::from_rotation_x(0.03)
    };
    let inverse = pose.inverse();
    r.set_hull_afloat(Some(HullAfloat {
        to_hull: inverse,
        aft: -60.0,
        fore: 60.0,
        half_breadth: [9.0; HULL_STATIONS],
        sheer: [7.25; HULL_STATIONS],
        keel: [-2.0; HULL_STATIONS],
        moved: at(0.05, 0.0375) * inverse,
        span: 2.0,
        past: [5.0f32, 15.0, 30.0, 60.0, 90.0, 120.0, 150.0]
            .iter()
            .map(|&age| (age, at(0.02 * age, 0.04 - 0.0005 * age) * inverse))
            .collect(),
    }));
    let mut items = vec![
        DrawItem::new(
            hull,
            hull_mat,
            pose * Mat4::from_translation(Vec3::new(0.0, 2.5, 0.0)),
        )
        .with_wet(wet),
        DrawItem::new(
            boot,
            red,
            pose * Mat4::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        )
        .with_wet(wet),
        DrawItem::new(
            deckm,
            deck,
            pose * Mat4::from_translation(Vec3::new(0.0, 7.1, 0.0)),
        ),
        DrawItem::new(
            house,
            white,
            pose * Mat4::from_translation(Vec3::new(5.0, 10.2, 0.0)),
        ),
    ];
    for k in 0..3 {
        items.push(DrawItem::new(
            fun,
            funnel,
            pose * Mat4::from_translation(Vec3::new(-10.0 + k as f32 * 15.0, 19.0, 0.0)),
        ));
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

    // The night: a row of lit ports along her side, two lamps on her deck, her glow over the
    // sea, the night's exposure and the rods' shift.
    let ports = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.02, 0.02, 0.02, 1.0),
        roughness: 0.1,
        emissive: kelvin(2700.0) * 35.0,
        casts_shadow: false,
        ..Default::default()
    });
    let row = block(&mut r, Vec3::new(110.0, 0.5, 18.1));
    items.push(DrawItem::new(
        row,
        ports,
        pose * Mat4::from_translation(Vec3::new(0.0, 4.5, 0.0)),
    ));
    let lamps: Vec<LocalLight> = [-30.0f32, 25.0]
        .iter()
        .enumerate()
        .map(|(k, &x)| LocalLight {
            id: k as u64,
            kind: LightKind::Point,
            position: pose.transform_point3(Vec3::new(x, 9.5, 8.0)),
            direction: Vec3::NEG_Y,
            color: kelvin(2700.0),
            intensity: lumens_to_candela(400.0),
            range: 8.0,
            radius: 0.05,
            shadow: None,
            layers: LAYER_OPEN_AIR,
        })
        .collect();
    r.set_lights(&lamps);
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
    night.glow_from = pose.transform_point3(Vec3::new(-60.0, 5.0, 0.0));
    night.glow_to = pose.transform_point3(Vec3::new(60.0, 5.0, 0.0));
    night.glow = kelvin(2700.0) * (600.0 * 120.0);
    night.glow_radius = 8.0;
    let cam = Camera::look_at(Vec3::new(-90.0, 5.0, 60.0), Vec3::new(10.0, 12.0, -60.0));
    let (w, h, px, stats) = r.capture(&items, &cam, &night);
    let path = out.replace(".png", "_night.png");
    image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).expect("save png");
    println!("wrote {path}: {stats:?}");
}
