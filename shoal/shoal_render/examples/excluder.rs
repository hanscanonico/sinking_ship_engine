//! The sea kept out of an open hold: a 10 x 6 m box, open on top, sunk 2.5 m through the
//! sea's surface. Its inner faces are `LAYER_NO_SEA`, so the sea is drawn round it and not
//! across it. Writes `captures/excluder.png` and, with the mask off, `excluder_off.png`.
//! `cargo run --release -p shoal_render --example excluder`

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let mut r = Renderer::new(
        GpuContext::new(None).expect("a GPU"),
        1600,
        900,
        shoal_render::pool_per_core(),
    );
    r.ocean = Some(OceanSettings::default());
    let plane = r.add_mesh(&MeshData::plane(1.0, 1.0));
    let paint = |r: &mut Renderer, c: Vec4| {
        r.add_material(&MaterialDesc {
            base_color: c,
            roughness: 0.6,
            ..Default::default()
        })
    };
    let hull = paint(&mut r, Vec4::new(0.08, 0.08, 0.09, 1.0));
    let inner = paint(&mut r, Vec4::new(0.55, 0.45, 0.32, 1.0));
    let (l, b, top, floor) = (10.0f32, 6.0f32, 1.5f32, -2.5f32);
    let h = top - floor;
    let mid = (top + floor) / 2.0;
    let half = std::f32::consts::FRAC_PI_2;
    // (centre, rotation taking +Y to the face's normal, size along its local x and z)
    let walls_out = [
        (
            Vec3::new(0.0, mid, b / 2.0),
            Quat::from_rotation_x(half),
            l,
            h,
        ),
        (
            Vec3::new(0.0, mid, -b / 2.0),
            Quat::from_rotation_x(-half),
            l,
            h,
        ),
        (
            Vec3::new(l / 2.0, mid, 0.0),
            Quat::from_rotation_z(-half),
            h,
            b,
        ),
        (
            Vec3::new(-l / 2.0, mid, 0.0),
            Quat::from_rotation_z(half),
            h,
            b,
        ),
    ];
    let flip =
        Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(std::f32::consts::PI);
    let mut items = Vec::new();
    for (pos, rot, sx, sz) in walls_out {
        let s = Vec3::new(sx, 1.0, sz);
        items.push(DrawItem::new(
            plane,
            hull,
            Mat4::from_scale_rotation_translation(s, rot, pos),
        ));
        // The inner face: the same wall turned to look in.
        items.push(
            DrawItem::new(
                plane,
                inner,
                Mat4::from_scale_rotation_translation(s, rot * flip, pos),
            )
            .with_layers(LAYER_INSIDE | LAYER_NO_SEA),
        );
    }
    items.push(
        DrawItem::new(
            plane,
            inner,
            Mat4::from_scale_rotation_translation(
                Vec3::new(l, 1.0, b),
                Quat::IDENTITY,
                Vec3::new(0.0, floor, 0.0),
            ),
        )
        .with_layers(LAYER_INSIDE | LAYER_NO_SEA),
    );
    let mut light = Lighting::from_sun_elevation(35.0, 120.0);
    // The hold is open to the sky: let it in.
    light.inside_sky = 1.0;
    let cam = Camera::look_at(Vec3::new(-9.0, 7.0, 11.0), Vec3::new(0.0, -0.5, 0.0));
    for (out, mask) in [
        ("captures/excluder.png", true),
        ("captures/excluder_off.png", false),
    ] {
        let it: Vec<DrawItem> = items
            .iter()
            .map(|i| {
                if mask {
                    *i
                } else {
                    i.with_layers(i.layers & !LAYER_NO_SEA)
                }
            })
            .collect();
        let (w, h, px, _) = r.capture(&it, &cam, &light);
        image::save_buffer(out, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
        println!("wrote {out}");
    }
}
