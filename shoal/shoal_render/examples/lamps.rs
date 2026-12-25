//! A cabin at night lit by 1912 filament lamps with cube shadows, then seen from the dark deck.
//! ```text
//! cargo run --release -p shoal_render --example lamps
//! ```

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let mut r = Renderer::new(
        GpuContext::new(None).expect("a GPU"),
        1600,
        900,
        shoal_render::pool_per_core(),
    );
    let plane = r.add_mesh(&MeshData::plane(1.0, 1.0));
    let cube = r.add_mesh(&MeshData::cuboid(Vec3::ONE));
    let globe = r.add_mesh(&MeshData::sphere(0.06, 12, 16));
    let wall = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.72, 0.66, 0.55, 1.0),
        roughness: 0.85,
        ..Default::default()
    });
    let floor = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.35, 0.22, 0.14, 1.0),
        roughness: 0.45,
        ..Default::default()
    });
    let wood = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.4, 0.12, 0.08, 1.0),
        roughness: 0.5,
        ..Default::default()
    });
    let brass = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.9, 0.7, 0.35, 1.0),
        metallic: 1.0,
        roughness: 0.25,
        ..Default::default()
    });
    let lumens = 900.0;
    let warm = kelvin(2900.0);
    // A bulb's surface: lumens over its area and the hemisphere, in nits.
    let globe_nits = lumens / (4.0 * std::f32::consts::PI * 0.06f32.powi(2) * std::f32::consts::PI);
    let glow = r.add_material(&MaterialDesc {
        base_color: Vec4::ONE,
        emissive: warm * globe_nits,
        casts_shadow: false,
        ..Default::default()
    });

    // An 8 x 3 x 6 m cabin, open on the +Z side.
    let (w, h, d) = (8.0f32, 3.0f32, 6.0f32);
    let mut items = Vec::new();
    let panel = |mat, pos: Vec3, rot: Quat, sx: f32, sz: f32, items: &mut Vec<DrawItem>| {
        items.push(DrawItem::new(
            plane,
            mat,
            Mat4::from_scale_rotation_translation(Vec3::new(sx, 1.0, sz), rot, pos),
        ));
    };
    let half = std::f32::consts::FRAC_PI_2;
    panel(floor, Vec3::ZERO, Quat::IDENTITY, w, d, &mut items);
    panel(
        wall,
        Vec3::new(0.0, h, 0.0),
        Quat::from_rotation_x(std::f32::consts::PI),
        w,
        d,
        &mut items,
    );
    panel(
        wall,
        Vec3::new(0.0, h / 2.0, -d / 2.0),
        Quat::from_rotation_x(half),
        w,
        h,
        &mut items,
    );
    panel(
        wall,
        Vec3::new(-w / 2.0, h / 2.0, 0.0),
        Quat::from_rotation_z(-half),
        h,
        d,
        &mut items,
    );
    panel(
        wall,
        Vec3::new(w / 2.0, h / 2.0, 0.0),
        Quat::from_rotation_z(half),
        h,
        d,
        &mut items,
    );
    // Furniture: a table, chairs, a cabinet.
    let block = |mat, pos: Vec3, size: Vec3| {
        DrawItem::new(
            cube,
            mat,
            Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, pos),
        )
    };
    items.push(block(
        wood,
        Vec3::new(0.0, 0.75, -0.5),
        Vec3::new(2.0, 0.08, 1.0),
    ));
    for (x, z) in [(-0.9, -0.95), (0.9, -0.95), (-0.9, -0.05), (0.9, -0.05)] {
        items.push(block(
            wood,
            Vec3::new(x, 0.37, z),
            Vec3::new(0.07, 0.74, 0.07),
        ));
    }
    items.push(block(
        wood,
        Vec3::new(-3.2, 1.0, -2.6),
        Vec3::new(1.2, 2.0, 0.6),
    ));
    items.push(block(
        brass,
        Vec3::new(2.8, 0.5, -2.2),
        Vec3::new(0.6, 1.0, 0.6),
    ));
    // A mirror on the back wall, and a polished brass rail along it.
    let mirror = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 1.0,
        roughness: 0.03,
        ..Default::default()
    });
    items.push(block(
        mirror,
        Vec3::new(0.3, 1.5, -2.98),
        Vec3::new(1.6, 1.0, 0.02),
    ));
    items.push(block(
        brass,
        Vec3::new(0.0, 0.95, -2.9),
        Vec3::new(7.0, 0.05, 0.05),
    ));
    items.push(block(
        wood,
        Vec3::new(1.5, 0.45, 0.8),
        Vec3::new(0.5, 0.9, 0.5),
    ));

    let mut lamps = Vec::new();
    for (k, (x, z)) in [(-2.0, -1.5), (2.0, -1.5), (-2.0, 1.5), (2.0, 1.5)]
        .iter()
        .enumerate()
    {
        let pos = Vec3::new(*x, h - 0.35, *z);
        lamps.push(LocalLight {
            id: k as u64,
            kind: LightKind::Point,
            position: pos,
            direction: Vec3::NEG_Y,
            color: warm,
            intensity: lumens_to_candela(lumens),
            range: 6.0,
            radius: 0.06,
            shadow: Some(LightShadow {
                frame: Quat::IDENTITY,
                version: 0,
                people: false,
            }),
            layers: LAYER_INSIDE,
            bounces: true,
        });
        items.push(DrawItem::new(globe, glow, Mat4::from_translation(pos)));
    }
    r.set_lights(&lamps);
    // Everything of the cabin is inside: the sky barely reaches it, the lamps do.
    for it in &mut items {
        it.layers = LAYER_INSIDE;
    }
    let probe = !std::env::args().any(|a| a == "--no-probe");
    if probe {
        r.set_room_probe(Some(RoomProbe {
            capture: Vec3::new(0.0, 1.6, 0.0),
            box_min: Vec3::new(-w / 2.0, 0.0, -d / 2.0),
            box_max: Vec3::new(w / 2.0, h, d / 2.0),
            blend: 0.25,
        }));
    }

    let night = Lighting::from_sun_elevation(-12.0, 60.0);
    let day = Lighting::from_sun_elevation(35.0, 100.0);
    let inside = (Vec3::new(3.4, 1.6, 2.6), Vec3::new(-0.5, 0.8, -1.2));
    let outside = (Vec3::new(1.0, 2.2, 12.0), Vec3::new(0.0, 1.2, 0.0));
    let shots = [
        ("captures/lamps_inside.png", inside, &night),
        (
            "captures/lamps_mirror.png",
            (Vec3::new(-3.0, 1.6, -0.6), Vec3::new(0.7, 1.4, -3.0)),
            &night,
        ),
        ("captures/lamps_outside.png", outside, &night),
        ("captures/lamps_day_inside.png", inside, &day),
        ("captures/lamps_day_outside.png", outside, &day),
    ];
    for (out, (eye, at), light) in shots {
        if probe {
            let t = std::time::Instant::now();
            r.refresh_room_probe(&items, light);
            println!("probe captured in {:?}", t.elapsed());
        }
        let cam = Camera::look_at(eye, at);
        let t = std::time::Instant::now();
        let (cw, ch, px, stats) = r.capture(&items, &cam, light);
        image::save_buffer(out, &px, cw, ch, image::ExtendedColorType::Rgba8).unwrap();
        println!(
            "{out}: {:?} exposure {:?} in {:?}",
            stats,
            r.read_exposure(),
            t.elapsed()
        );
    }
}
