//! Her shell is laid out on its paint up her girth from her boot line (ADR 0026): her black
//! over it at v ≥ 0, her red oxide under it at v ≤ 0, and v = 0 wherever a corner of either
//! stands on it, her flat stern's too — on every ship, whatever her waterline.

use crate::common;

use drawing::hull_drawing::{self, BOOT_ABOVE};
use drawing::hull_shape::HullShape;
use drawing::ship_drawing::PAINTS;
use drawing::{MeshBuilder, ShipPaint};

#[test]
fn her_boot_line_is_v_0_on_every_ship() {
    for name in [
        "barque",
        "ferry",
        "freighter",
        "small_titanic",
        "steamer",
        "titanic",
        "trawler",
        "tug",
    ] {
        let layout = common::load_ship(name);
        let shape = HullShape::of(&layout);
        let boot = (layout.structure.as_ref().unwrap().waterline_y + BOOT_ABOVE) as f32;
        let mut mesh = MeshBuilder::new(PAINTS);
        hull_drawing::draw(&mut mesh, &layout, &shape);
        let (corners, triangles) = mesh.to_mesh();
        let mut on_it = 0;
        for (paint, way) in [(ShipPaint::Hull, 1.0), (ShipPaint::HullBottom, -1.0)] {
            for &at in &triangles[paint.index()] {
                let corner = corners[at as usize];
                let v = corner.uv[1];
                assert!(
                    v * way > -1e-3,
                    "{name}: {paint:?} at {:?}: {v}",
                    corner.pos
                );
                if (corner.pos[1] - boot).abs() < 1e-4 {
                    assert!(v.abs() < 1e-3, "{name}: {paint:?} at {:?}: {v}", corner.pos);
                    on_it += 1;
                }
            }
        }
        assert!(on_it > 0, "{name}: her boot line drawn");
    }
}
