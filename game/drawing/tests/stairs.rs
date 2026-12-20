use crate::common;

use drawing::fittings::{EveryPart, Fittings};
use drawing::mesh_builder::MeshBuilder;
use drawing::paint::Finish;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::stair_fittings::{self, SideRail, OAK_RAIL, STRINGER_DEEP};
use glam::Vec3;
use sim::ship_ramp::RampAxis;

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

/// Once drawn as the blocker's box: a white slab, taller than a man, down the stair's side.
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

            // A wall's end abutting the box is no longer than the wall is thick.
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

/// Unity's DrawingWork.Says.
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

struct Without(&'static str);

impl drawing::fittings::Kit for Without {
    fn has(&self, part: &str) -> bool {
        part != self.0
    }
}

/// What the families' fold says of a kit short of one part: what the hand list said (ADR 0141).
#[test]
fn her_body_leaves_to_each_family_what_its_models_draw() {
    use drawing::fittings::NoParts;
    use drawing::kit_says::KitSays;

    let every = KitSays::of(Some(&EveryPart));
    let all = KitSays {
        kit: true,
        stairs: false,
        boats: true,
        vents: true,
        furniture: true,
        gear: true,
        decks: true,
        machinery: true,
    };
    assert_eq!(every, all);
    let bare = KitSays {
        kit: true,
        stairs: true,
        boats: false,
        vents: false,
        furniture: false,
        gear: false,
        decks: false,
        machinery: false,
    };
    assert_eq!(KitSays::of(Some(&NoParts)), bare);
    assert_eq!(KitSays::of(None), KitSays { kit: false, ..bare });

    let short = |part| KitSays::of(Some(&Without(part)));
    let changed = |said: KitSays| {
        let fields = [
            ("kit", said.kit, all.kit),
            ("stairs", said.stairs, all.stairs),
            ("boats", said.boats, all.boats),
            ("vents", said.vents, all.vents),
            ("furniture", said.furniture, all.furniture),
            ("gear", said.gear, all.gear),
            ("decks", said.decks, all.decks),
            ("machinery", said.machinery, all.machinery),
        ];
        let changed = fields.into_iter().filter(|(_, said, all)| said != all);
        changed.map(|(name, ..)| name).collect::<Vec<_>>()
    };
    let known: [(&str, &[&str]); 11] = [
        ("stair_tread", &["stairs"]),
        ("stair_plate_tread", &[]),
        ("boat_davit", &["boats"]),
        ("mushroom_vent", &["vents"]),
        ("bench_end", &["furniture"]),
        ("crutch_head", &["gear"]),
        ("hatch_cleat", &["decks"]),
        ("lp_turbine", &["machinery"]),
        ("shaft_coupling", &["machinery"]),
        // Her cabins and baths add to what her furniture leaves out, but never hold it back.
        ("berth_chain", &[]),
        ("pool_rim", &[]),
    ];
    for (part, said) in known {
        assert_eq!(changed(short(part)), said, "short of {part}");
    }

    let layout = common::ship("titanic");
    let furnished = |says: KitSays| says.furnished(&layout).map_or(0, |found| found.len());
    let whole = furnished(every);
    assert_eq!(furnished(short("berth_chain")), whole);
    for part in ["bench_end", "crutch_head", "hatch_cleat", "lp_turbine"] {
        assert!(
            furnished(short(part)) < whole,
            "short of {part}, fewer left out"
        );
    }
}

#[test]
fn a_stair_in_an_oak_lined_hall_has_one_thick_oak_rail() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let kit = EveryPart;
        let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
        stair_fittings::dress(&mut fittings);
        let (mut oak, mut plain) = (0, 0);
        for placed in &fittings.placements {
            if placed.part != "stair_rail" {
                continue;
            }
            let thick = placed.place.transform_vector3(Vec3::Y).length();
            if placed.coats.painted == Some(Finish::Wood) {
                oak += 1;
                assert!(
                    (thick - OAK_RAIL).abs() < 1e-4,
                    "{name}: an oak rail {thick}"
                );
            } else {
                plain += 1;
                assert!(thick <= 1.0 + 1e-4, "{name}: a rail {thick} thick");
            }
        }
        if name == "titanic" {
            assert!(oak >= 10, "{oak} oak rails on her halls' stairs");
            assert!(plain > 100, "{plain} rails elsewhere");
        } else {
            assert_eq!(oak, 0, "{name} has no oak-lined hall");
        }
    }
}

/// The steamer's bridge stairs are railed in her data down to 0.8 m short of their feet.
#[test]
fn a_stairs_rail_begins_where_her_data_rails_its_side() {
    let layout = common::ship("steamer");
    let bridge = &layout.ramps[6];
    assert!((stair_fittings::unrailed(&layout, bridge, false) - 0.8).abs() < 0.01);
    let bare = layout
        .ramps
        .iter()
        .find(|ramp| {
            !layout.blockers.iter().any(|blocker| {
                stair_fittings::rail_ramp(&layout, blocker)
                    .is_some_and(|(of, _)| std::ptr::eq(of, *ramp))
            })
        })
        .expect("a stair with no side rail in her data");
    assert_eq!(stair_fittings::unrailed(&layout, bare, false), 0.0);
    assert_eq!(stair_fittings::unrailed(&layout, bare, true), 0.0);
}
