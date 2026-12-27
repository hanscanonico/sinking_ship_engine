use crate::common;
use drawing::part_kit::EveryPart;
use drawing::sorting;

use drawing::fittings::Fittings;
use drawing::grand_stair::Grand;
use drawing::mesh_builder::MeshBuilder;
use drawing::paint::Finish;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::stair_fittings::{self, SideRail, OAK_RAIL, STRINGER_DEEP};
use drawing::stair_steps::{is_deck, plan_between, StairSteps};
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::vec2::Vec2;

#[test]
fn a_stringer_is_a_plate_not_a_wall() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let kit = EveryPart;
        let mut fittings = Fittings::new(&kit, &layout, sorting::indoors(&layout));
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

impl drawing::part_kit::Kit for Without {
    fn has(&self, part: &str) -> bool {
        part != self.0
    }
}

/// What the families' fold says of a kit short of one part: what the hand list said (ADR 0141).
#[test]
fn her_body_leaves_to_each_family_what_its_models_draw() {
    use drawing::kit_says::KitSays;
    use drawing::part_kit::NoParts;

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
        let mut fittings = Fittings::new(&kit, &layout, sorting::indoors(&layout));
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

/// The trawler's stores stair, by a wall: its well is open for a step at the head (ADR 0507).
#[test]
fn a_stairs_rail_ends_where_its_wells_railing_does() {
    let layout = common::ship("trawler");
    let stores = &layout.ramps[12];
    let mut whole = 0;
    for far in [false, true] {
        assert!((stair_fittings::unrailed_head(&layout, stores, far) - 0.4).abs() < 0.01);
        whole += layout
            .ramps
            .iter()
            .filter(|ramp| stair_fittings::unrailed_head(&layout, ramp, far) == 0.0)
            .count();
    }
    assert!(whole > 0, "the others are railed to their heads");
}

/// Cut off by the deck over it, a stair's short rail was a slab of panelling in the air (ADR 0412).
#[test]
fn a_side_rail_a_deck_cuts_off_is_a_rail_and_a_wall_over_a_stair_is_a_wall() {
    let layout = common::ship("titanic");
    let at = |x: f64, z: f64| {
        let corner = |b: &&sim::ship_blocker::ShipBlocker| {
            (b.area.position.x - x).abs() < 1e-3 && (b.area.position.y - z).abs() < 1e-3
        };
        layout.blockers.iter().find(corner).expect("her box")
    };
    // By her second-class stair from D deck, and the wall along a ladder down to E deck.
    let hung = at(-93.45, 0.7125);
    assert!(hung.bottom > -1.3 && hung.top == 0.0, "{hung:?}");
    let (ramp, over) = stair_fittings::rail_ramp(&layout, hung).expect("a rail");
    assert_eq!(ramp.start_height, -2.9375);
    assert!((1.0..1.6).contains(&over), "drawn {over} m over the slope");
    assert!(!stair_fittings::is_side_rail(&layout, at(78.22, -5.53)));

    let mut cut_off = 0;
    for name in common::FLEET {
        let layout = common::ship(name);
        for blocker in &layout.blockers {
            let Some((ramp, _)) = stair_fittings::rail_ramp(&layout, blocker) else {
                continue;
            };
            let middle = blocker.area.get_center();
            let over = blocker.top - ramp.height_at(middle.x, middle.y);
            assert!(over < 2.3, "{name}: {blocker:?} is a wall");
            cut_off += usize::from(over > 1.6);
        }
    }
    assert!(cut_off > 40, "{cut_off} rails cut off by a deck");
}

/// Drawn as thirteen metre-wide steps, her forecastle's slope was a flight of stairs (ADR 0412).
#[test]
fn a_ramp_far_broader_than_long_is_a_deck_climbing_and_has_no_steps() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let climbing: Vec<_> = layout.ramps.iter().filter(|r| is_deck(r)).collect();
        assert_eq!(climbing.len(), usize::from(name == "titanic"), "{name}");
        let mut fittings = Fittings::new(&EveryPart, &layout, sorting::indoors(&layout));
        stair_fittings::dress(&mut fittings);
        for ramp in climbing {
            assert!(StairSteps::of(ramp).is_none());
            let on_it = |at: Vec3| ramp.area.has_point(Vec2::new(at.x as f64, at.z as f64));
            let near = |at: Vec3| (ramp.base() - 0.2..ramp.base() + 1.5).contains(&(at.y as f64));
            let steps = fittings.placements.iter().filter(|p| {
                let at = p.place.w_axis.truncate();
                p.family == "StairFittings" && on_it(at) && near(at)
            });
            assert_eq!(steps.count(), 0, "{name}");
        }
    }
}

/// Out over the deck they come up through, one's head was: they glowed in the whole sky (ADR 0564).
#[test]
fn a_short_stair_under_an_open_deck_is_lit_as_the_room_it_stands_in() {
    let layout = common::ship("trawler");
    let mut fittings = Fittings::new(&EveryPart, &layout, sorting::indoors(&layout));
    stair_fittings::dress(&mut fittings);
    let mut treads = 0;
    for tread in &fittings.placements {
        if !tread.part.ends_with("tread") || tread.at().y > -0.2 {
            continue;
        }
        treads += 1;
        assert!(tread.inside, "a tread in the open at {:?}", tread.at());
    }
    assert!(treads > 30, "{treads} treads");
}

/// Each kept its own stringer's width off their common side: a dark slot up the middle (ADR 0412).
#[test]
fn two_flights_side_by_side_meet_tread_to_tread() {
    let layout = common::ship("titanic");
    let (port, starboard) = (&layout.ramps[23], &layout.ramps[24]);
    let side = port.area.end().y;
    assert_eq!(side, starboard.area.position.y);
    let mut fittings = Fittings::new(&EveryPart, &layout, sorting::indoors(&layout));
    stair_fittings::dress(&mut fittings);
    for ramp in [port, starboard] {
        let mut treads = 0;
        for tread in fittings
            .placements
            .iter()
            .filter(|p| p.part == "stair_tread")
        {
            let ends = [0.0, 1.0].map(|x| tread.place.transform_point3(Vec3::X * x));
            let middle = (ends[0] + ends[1]) * 0.5;
            let at = Vec2::new(middle.x as f64, middle.z as f64);
            let over = middle.y as f64 - ramp.base();
            if !ramp.area.has_point(at) || !(0.0..2.4).contains(&over) {
                continue;
            }
            treads += 1;
            let near = ends.map(|end| (end.z as f64 - side).abs());
            assert!(near[0].min(near[1]) < 0.005, "{ends:?} off {side}");
        }
        assert!(treads >= 8, "{treads} treads");
    }
}

/// Walled in beneath: one's head in a nook off No. 2 hold, one by her engine room's pumps.
const SHUT_IN: [(&str, usize); 2] = [("titanic", 84), ("titanic", 113)];

/// Head room under its head for a body's whole width: under less, one is wedged by her walls.
fn room_beneath(ramp: &ShipRamp) -> bool {
    let whole = ShipRamp {
        open: true,
        ..ramp.clone()
    };
    let low = whole.too_low_for(ramp.base() + 1.7).size;
    let clear = ramp.area.size - low;
    clear.x.max(clear.y) >= 0.79
}

/// Drawn as treads on stringers, a stair is `open` in her data; a grand one, a climbing deck not.
#[test]
fn a_stair_is_open_beneath_where_it_is_drawn_so() {
    let mut wrong = Vec::new();
    for name in common::FLEET {
        let layout = common::ship(name);
        let grand = Grand::of(&layout);
        let drawn: Vec<usize> = (0..layout.ramps.len())
            .filter(|&index| StairSteps::of(&layout.ramps[index]).is_some() && !grand.ramp(index))
            .filter(|&index| {
                !SHUT_IN.contains(&(name, index)) && room_beneath(&layout.ramps[index])
            })
            .collect();
        let told: Vec<usize> = (0..layout.ramps.len())
            .filter(|&index| layout.ramps[index].open)
            .collect();
        if drawn != told {
            wrong.push(format!("{name}: open {drawn:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_of_a_stair_lies_between_two_heights_is_cut_from_its_plan() {
    let up = ShipRamp {
        area: Rect2::from_xywh(10.0, 0.0, 8.0, 1.0),
        axis: RampAxis::X,
        start_height: 0.0,
        end_height: 4.0,
        ..ShipRamp::default()
    };
    let part = plan_between(&up, 1.0, 2.0).expect("part of it");
    assert_eq!(part, Rect2::from_xywh(12.0, 0.0, 2.0, 1.0));
    assert_eq!(plan_between(&up, -3.0, 9.0), Some(up.area));
    assert_eq!(plan_between(&up, 4.5, 9.0), None);
    let down = ShipRamp {
        start_height: 4.0,
        end_height: 0.0,
        ..up
    };
    let part = plan_between(&down, 1.0, 2.0).expect("part of it");
    assert_eq!(part, Rect2::from_xywh(14.0, 0.0, 2.0, 1.0));
}
