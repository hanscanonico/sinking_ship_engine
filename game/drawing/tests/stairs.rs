//! Her stairs as a ship's stairs: slim stringers, open sides with a handrail on stanchions —
//! never the white slabs, taller than a man, that her flights' side rails stood as when her
//! body drew the stepped boxes the sim holds a body on a stair with.

use crate::common;

use drawing::fittings::{EveryPart, Fittings};
use drawing::mesh_builder::MeshBuilder;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::stair_fittings::{self, SideRail, STRINGER_DEEP};
use glam::Vec3;
use sim::ship_ramp::RampAxis;

/// Every stringer of every ship is a plate a quarter of a metre deep, plumb, however long and
/// steep its stair: never deeper than a stair's stringer is.
#[test]
fn a_stringer_is_a_plate_not_a_wall() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let kit = EveryPart;
        let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
        stair_fittings::dress(&mut fittings);
        let mut stringers = 0;
        for placed in &fittings.placements {
            if placed.part != "stair_stringer" {
                continue;
            }

            stringers += 1;
            let deep = placed.place.transform_vector3(Vec3::Y * STRINGER_DEEP);
            assert!(
                deep.length() <= 0.3 && deep.normalize().y > 0.99,
                "{name}: a stringer {deep:?} deep"
            );
        }

        if !layout.ramps.is_empty() {
            assert!(stringers > 0, "{name}'s stairs have stringers");
        }
    }
}

/// Her body drawn with her stairs (no kit): its triangles, each with its three corners.
fn body_triangles(layout: &std::sync::Arc<sim::ship_layout::ShipLayout>) -> Vec<[Vec3; 3]> {
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(layout, &mut open, BodyScope::NO_KIT, None, None, None, None);
    let mut all = Vec::new();
    for builder in std::iter::once(&open).chain(open.indoor.as_deref()) {
        let (vertices, paints) = builder.to_mesh();
        for corners in &paints {
            for t in corners.chunks(3) {
                let p = |i: usize| Vec3::from(vertices[t[i] as usize].pos);
                all.push([p(0), p(1), p(2)]);
            }
        }
    }
    all
}

/// Each of her flights' side rails is drawn as a rail where her body draws her stairs: a
/// handrail run along the stair's pitch a rail's height over it, on a stanchion from the
/// stringer — and no face of a box where the blocker stands, a slab down the stair's side.
#[test]
fn a_flights_side_rail_is_drawn_as_a_rail_not_a_slab() {
    for name in ["steamer", "titanic", "ferry"] {
        let layout = common::ship(name);
        let triangles = body_triangles(&layout);
        let mut rails = 0;
        for blocker in &layout.blockers {
            let Some((ramp, over)) = stair_fittings::rail_ramp(&layout, blocker) else {
                continue;
            };
            rails += 1;
            let rail = SideRail::of(&layout, blocker).expect("a side rail's rail");

            // Its handrail runs at the stair's pitch, as high over it as the blocker's top.
            let pitch = (ramp.end_height - ramp.start_height)
                / if ramp.axis == RampAxis::X {
                    ramp.area.size.x
                } else {
                    ramp.area.size.y
                };
            let [from, to] = rail.top;
            let along = if ramp.axis == RampAxis::X {
                to.x - from.x
            } else {
                to.z - from.z
            };
            assert!(
                ((to.y - from.y) / along - pitch as f32).abs() < 1e-3,
                "{name}: a handrail off the stair's pitch at {:?}",
                blocker.area
            );
            let high = rail.post[1].y - rail.post[0].y;
            assert!(
                (over as f32 + 0.05..=over as f32 + 0.15).contains(&high) && high < 1.8,
                "{name}: a stanchion {high} m high"
            );

            // No face of hers within the blocker's box runs along the stair deeper than a
            // stringer: the side of a slab (a wall's end abutting it is no longer than the
            // wall is thick).
            let along_x = ramp.axis == RampAxis::X;
            let area = blocker.area.grow(0.02);
            let within = |p: Vec3| {
                let (x, z) = (p.x as f64, p.z as f64);
                x >= area.position.x
                    && x <= area.end().x
                    && z >= area.position.y
                    && z <= area.end().y
                    && p.y as f64 >= blocker.bottom - 0.02
                    && p.y as f64 <= blocker.top + 0.02
            };
            for [a, b, c] in &triangles {
                if !(within(*a) && within(*b) && within(*c)) {
                    continue;
                }

                let way = |p: &Vec3| if along_x { p.x } else { p.z };
                let long = way(a).max(way(b)).max(way(c)) - way(a).min(way(b)).min(way(c));
                let size = (*b - *a).cross(*c - *a).length() * 0.5;
                if long > 0.2 {
                    let deep = 2.0 * size / long;
                    assert!(
                        deep < STRINGER_DEEP + 0.05,
                        "{name}: a face {deep} m deep where the side rail at {:?} stands",
                        blocker.area
                    );
                }
            }
        }

        if name == "steamer" {
            assert!(rails >= 24, "the steamer's flights have their side rails");
        }
    }
}

/// What her body leaves to a kit (KitSays, Unity's DrawingWork.Says): with none, it draws all
/// of her itself — her stairs, and their side rails as rails; with one that has every model,
/// her stairs, boats and vents and the boxes her models stand in are the kit's.
#[test]
fn her_body_leaves_to_a_kit_what_its_models_draw() {
    use drawing::kit_says::KitSays;

    let none = KitSays::of(None);
    assert!(none.stairs && !none.boats && !none.vents && !none.kit);
    let layout = common::ship("steamer");
    assert!(none.furnished(&layout).is_none());

    let every = KitSays::of(Some(&EveryPart));
    assert!(!every.stairs && every.boats && every.vents && every.kit);
    let furnished = every
        .furnished(&layout)
        .expect("the boxes her models stand in");
    assert!(!furnished.is_empty());
    #[expect(clippy::iter_over_hash_type, reason = "each is checked alone")]
    for &index in &furnished {
        assert!(
            !stair_fittings::is_side_rail(&layout, &layout.blockers[index]),
            "a side rail furnished"
        );
    }
}
