//! A deckhouse on a sunlit deck, its door open (ADR 0045): seen from the deck and from inside,
//! without its room lit through its opening and with it. A lamp hangs inside.
//! Writes `captures/rooms_{outside,inside}_{off,on}.png`.
//!
//! `cargo run --release -p shoal_render --example rooms -- [width] [height]`
//! (`SHOAL_FALLBACK_ADAPTER=1` on WARP.)

use glam::{Mat4, Vec3, Vec4};
use shoal_render::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize, or: u32| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
    let (width, height) = (arg(1, 640), arg(2, 360));
    // The `SHOAL_*` variables as the game's developer's build reads them (ADR 0063).
    let mut r = Renderer::with_config(
        GpuContext::with_options(None, GpuOptions::from_env()).expect("a GPU"),
        width,
        height,
        shoal_render::pool_per_core(),
        &RendererConfig::from_env(),
    );
    println!("{} ({})", r.ctx.info.name, r.ctx.info.backend);
    let paint = |r: &mut Renderer, c: Vec4, rough: f32| {
        r.add_material(&MaterialDesc {
            base_color: c,
            roughness: rough,
            ..Default::default()
        })
    };
    let white = paint(&mut r, Vec4::new(0.75, 0.74, 0.7, 1.0), 0.5);
    let cream = paint(&mut r, Vec4::new(0.7, 0.62, 0.48, 1.0), 0.6);
    let boards = paint(&mut r, Vec4::new(0.3, 0.2, 0.12, 1.0), 0.45);
    let deck = paint(&mut r, Vec4::new(0.45, 0.38, 0.3, 1.0), 0.7);

    let mut items = Vec::new();
    let mut slab = |r: &mut Renderer, lo: Vec3, hi: Vec3, mat, layers| {
        let mesh = r.add_mesh(&MeshData::cuboid(hi - lo));
        items.push(
            DrawItem::new(mesh, mat, Mat4::from_translation((lo + hi) * 0.5)).with_layers(layers),
        );
    };
    let out = LAYER_OPEN_AIR;
    let inn = LAYER_INSIDE | LAYER_NO_SEA;
    // The deck round it, and the room's floor.
    slab(
        &mut r,
        Vec3::new(-15.0, -0.2, -15.0),
        Vec3::new(15.0, 0.0, 15.0),
        deck,
        out,
    );
    slab(
        &mut r,
        Vec3::new(0.0, 0.0, -2.0),
        Vec3::new(6.0, 0.02, 2.0),
        boards,
        inn,
    );
    // Its walls, each an outer slab in the open air and an inner one inside, 0.2 m in all; the
    // door in its aft wall (x = 0), 1.1 wide and 2 high.
    let (top, door_half, door_head) = (2.6, 0.55, 2.0);
    let walls: [(Vec3, Vec3, Vec3, Vec3); 7] = [
        // aft wall: either side of the door, and over it
        (
            Vec3::new(-0.1, 0.0, -2.1),
            Vec3::new(0.0, top, -door_half),
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::new(0.1, top, -door_half),
        ),
        (
            Vec3::new(-0.1, 0.0, door_half),
            Vec3::new(0.0, top, 2.1),
            Vec3::new(0.0, 0.0, door_half),
            Vec3::new(0.1, top, 2.0),
        ),
        (
            Vec3::new(-0.1, door_head, -door_half),
            Vec3::new(0.0, top, door_half),
            Vec3::new(0.0, door_head, -door_half),
            Vec3::new(0.1, top, door_half),
        ),
        // fore wall
        (
            Vec3::new(6.0, 0.0, -2.1),
            Vec3::new(6.1, top, 2.1),
            Vec3::new(5.9, 0.0, -2.0),
            Vec3::new(6.0, top, 2.0),
        ),
        // sides
        (
            Vec3::new(-0.1, 0.0, -2.1),
            Vec3::new(6.1, top, -2.0),
            Vec3::new(0.1, 0.0, -2.0),
            Vec3::new(5.9, top, -1.9),
        ),
        (
            Vec3::new(-0.1, 0.0, 2.0),
            Vec3::new(6.1, top, 2.1),
            Vec3::new(0.1, 0.0, 1.9),
            Vec3::new(5.9, top, 2.0),
        ),
        // roof: its top in the open air, its deckhead inside
        (
            Vec3::new(-0.1, top + 0.1, -2.1),
            Vec3::new(6.1, top + 0.2, 2.1),
            Vec3::new(0.0, top, -2.0),
            Vec3::new(6.0, top + 0.1, 2.0),
        ),
    ];
    for (k, (olo, ohi, ilo, ihi)) in walls.into_iter().enumerate() {
        slab(&mut r, olo, ohi, white, out);
        slab(&mut r, ilo, ihi, if k == 6 { white } else { cream }, inn);
    }
    let lamp = LocalLight {
        id: 1,
        kind: LightKind::Point,
        position: Vec3::new(4.5, 2.35, 0.0),
        direction: Vec3::NEG_Y,
        color: kelvin(2900.0),
        intensity: lumens_to_candela(600.0),
        range: 8.0,
        radius: 0.05,
        shadow: None,
        layers: LAYER_INSIDE,
    };
    r.set_lights(&[lamp]);
    let room = RoomLight {
        place: Mat4::from_translation(Vec3::new(3.0, top * 0.5, 0.0)),
        half: Vec3::new(3.0, top * 0.5, 2.0),
        albedo: 0.55,
    };
    let door = Aperture {
        room: 0,
        corner: Vec3::new(-0.1, 0.0, -door_half),
        along: Vec3::new(0.0, 0.0, 2.0 * door_half),
        up: Vec3::new(0.0, door_head, 0.0),
        beyond: Beyond::Open,
        through: 1.0,
    };
    // The sun high on her quarter, the door in the shade of its own wall.
    let light = Lighting::from_sun_elevation(38.0, 200.0);
    let views = [
        (
            "outside",
            Camera::look_at(Vec3::new(-5.0, 1.7, 0.6), Vec3::new(3.0, 1.1, 0.0)),
        ),
        (
            "inside",
            Camera::look_at(Vec3::new(5.6, 1.6, 1.5), Vec3::new(0.0, 0.9, -0.3)),
        ),
    ];
    std::fs::create_dir_all("captures").ok();
    for (name, cam) in views {
        for on in [false, true] {
            if on {
                r.set_rooms(&[room], &[door]);
            } else {
                r.set_rooms(&[], &[]);
            }
            let (w, h, px, _) = r.capture(&items, &cam, &light);
            let path = format!(
                "captures/rooms_{name}_{}.png",
                if on { "on" } else { "off" }
            );
            image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
            println!("wrote {path}");
        }
    }
}
