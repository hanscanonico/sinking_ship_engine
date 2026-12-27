//! Her shell's paint laid up her girth from her boot line, v = 0 on it (ADR 0026).

use crate::common;
use drawing::her_measures::BOOT_ABOVE;

use drawing::hull_shape::HullShape;
use drawing::ship_drawing::PAINTS;
use drawing::{hull_drawing, MeshBuilder, ShipPaint};
use std::collections::BTreeMap;

#[test]
fn her_boot_line_is_v_0_on_every_ship() {
    for name in [
        "barque",
        "ferry",
        "freighter",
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

/// A corner along a neighbour's edge leaves a crack a pixel wide: daylight in her rooms (ADR 0200).
#[test]
fn no_corner_of_her_shell_stands_along_another_plates_edge() {
    type Spot = [f32; 2];
    let far = |a: Spot, b: Spot| (a[0] - b[0]).hypot(a[1] - b[1]);
    for name in common::FLEET {
        let layout = common::load_ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let shape = HullShape::of(&layout);
        let mut mesh = MeshBuilder::new(PAINTS);
        hull_drawing::draw(&mut mesh, &layout, &shape);
        let (corners, triangles) = mesh.to_mesh();
        let mut planes: BTreeMap<u32, (Vec<Spot>, Vec<[Spot; 2]>)> = BTreeMap::new();
        for paint in [ShipPaint::Hull, ShipPaint::HullBottom, ShipPaint::House] {
            for triangle in triangles[paint.index()].as_chunks::<3>().0 {
                let at = [0, 1, 2].map(|corner| corners[triangle[corner] as usize].pos);
                for station in at.map(|pos| pos[0].to_bits()) {
                    let on: Vec<Spot> = at
                        .iter()
                        .filter(|pos| pos[0].to_bits() == station)
                        .map(|pos| [pos[2], pos[1]])
                        .collect();
                    // A plate wholly in a station's plane is her transom, not a strip's.
                    if on.len() == 3 {
                        continue;
                    }
                    let plane = planes.entry(station).or_default();
                    plane.0.extend(&on);
                    if let [a, b] = on[..] {
                        plane.1.push([a, b]);
                    }
                }
            }
        }
        let mut cracks = 0;
        for (spots, edges) in planes.values() {
            for &[a, b] in edges {
                let along = |&&spot: &&Spot| {
                    let (near, further) = (far(spot, a), far(spot, b));
                    near > 1e-4 && further > 1e-4 && near + further - far(a, b) < 1e-5
                };
                cracks += spots.iter().filter(along).count();
            }
        }
        assert_eq!(cracks, 0, "{name}: corners along another plate's edge");
        assert!(planes.len() > 20, "{name}: her stations read");
    }
}
