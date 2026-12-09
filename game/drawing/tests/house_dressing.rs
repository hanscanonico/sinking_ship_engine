//! A house's outside (ADR 0038): a casing on an open deck trimmed as a house is, its roof
//! covered; a house's face with no light of her data's given a row of windows, dressed as
//! hers are; and dressed beyond its trim (ADR 0043): a casing's windows, doors, lamps, fire
//! buckets and benches, a roof's skylights and vents.

mod common;

use drawing::fittings::{EveryPart, Fittings, Indoors};
use drawing::house_dressing;
use drawing::house_trim::{self, PortLights};
use drawing::port_fittings;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use std::sync::Arc;

fn indoors(layout: &ShipLayout) -> Indoors<'static> {
    let cells = CellMap::new(layout.structure.clone().expect("a structure"));
    Arc::new(move |point: glam::Vec3| cells.cell_at(drawing::axes::to_sim(point)) != CellMap::NONE)
}

/// (casing faces, house faces, made windows, roofs) of a ship.
fn tally(layout: &ShipLayout) -> (usize, usize, usize, usize) {
    let inside = indoors(layout);
    let lights = PortLights::new(layout.structure.as_deref());
    let (mut casings, mut houses, mut windows, mut roofs) = (0, 0, 0, 0);
    for wall in &layout.blockers {
        if house_trim::is_roof(layout, wall, &*inside) {
            roofs += 1;
        }
        for face in house_trim::faces(wall, Some(&*inside)) {
            if !face.room {
                casings += 1;
                assert!(
                    house_trim::windows(&face, &[]).is_empty(),
                    "a casing has none"
                );
                continue;
            }
            houses += 1;
            let lit = house_trim::ports_in(&face, &lights);
            let made = house_trim::windows(&face, &lit);
            for &along in &made {
                assert!(along >= face.from + house_trim::WINDOW_END - 1e-9);
                assert!(along <= face.to - house_trim::WINDOW_END + 1e-9);
            }
            if !lit.is_empty() {
                assert!(made.is_empty(), "her data's lights stand alone");
            }
            windows += made.len();
        }
    }
    (casings, houses, windows, roofs)
}

#[test]
fn the_titanics_boat_deck_casings_are_trimmed_and_roofed() {
    let layout = common::load_ship("titanic");
    let (casings, houses, _, roofs) = tally(&layout);
    assert!(casings >= 8, "{casings}");
    assert!(houses > 50, "{houses}");
    assert!(roofs >= 4, "{roofs}");
}

#[test]
fn houses_with_no_lights_of_her_data_have_windows() {
    let mut any = 0;
    for name in common::FLEET {
        let layout = common::load_ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let (casings, houses, windows, roofs) = tally(&layout);
        println!("{name}: {casings} casing faces, {houses} house faces, {windows} windows, {roofs} roofs");
        any += windows;
    }
    assert!(any > 0);
}

/// The windows made are dressed as her data's are: a frame each, its pane on each face.
#[test]
fn made_windows_are_dressed_as_hers() {
    let layout = Arc::new(common::load_ship("steamer"));
    let (_, _, windows, _) = tally(&layout);
    let kit = EveryPart;
    let mut fittings = Fittings::new(&kit, &layout, Some(indoors(&layout)));
    port_fittings::dress(&mut fittings);
    let data = layout
        .structure
        .as_ref()
        .unwrap()
        .openings
        .iter()
        .filter(|o| o.kind == sim::sinking::ship_opening::OpeningKind::Window)
        .count();
    let frames = fittings
        .counts()
        .get(port_fittings::WINDOW)
        .copied()
        .unwrap_or(0);
    assert!(windows > 0, "the steamer's");
    assert!(
        frames >= data + windows,
        "{frames} frames, {data} + {windows} windows"
    );
}

/// What HouseDressing sets down on a ship (ADR 0043), with her doors' leaves laid out first as
/// ShipFittings lays them.
fn dressed(layout: &Arc<ShipLayout>) -> Fittings<'_> {
    let mut fittings = Fittings::new(&EveryPart, layout, Some(indoors(layout)));
    if let Some(laid) = drawing::door_fittings::lay(&fittings) {
        for (leaf, &at) in laid.leaves.iter().zip(&laid.leaves_at) {
            fittings.add_leaf(*leaf, at);
        }
    }
    fittings.family = "HouseDressing";
    house_dressing::dress(&mut fittings);
    fittings
}

/// Every ship's houses dressed: the Titanics' boat-deck casings with windows, doors, lamps,
/// fire buckets and benches, their roofs with skylights and vents; the working ships' houses
/// with lamps and benches where their decks leave room. Told per ship.
#[test]
fn her_houses_are_dressed_on_her_open_decks() {
    let mut fleet = Vec::new();
    for name in common::FLEET {
        let layout = Arc::new(common::load_ship(name));
        if layout.structure.is_none() {
            continue;
        }
        let fittings = dressed(&layout);
        let counts = fittings.counts().clone();
        println!(
            "{name}: {} placements, {} blinds: {counts:?}",
            fittings.placements.len(),
            fittings.quads.len()
        );
        fleet.push((name, counts, fittings.quads.len()));
    }
    let of = |ship: &str, part: &str| {
        fleet
            .iter()
            .find(|(name, _, _)| *name == ship)
            .and_then(|(_, counts, _)| counts.get(part).copied())
            .unwrap_or(0)
    };
    for ship in ["titanic", "small_titanic"] {
        assert!(of(ship, port_fittings::WINDOW) >= 15, "{ship}'s windows");
        assert!(of(ship, house_dressing::LEAF) >= 6, "{ship}'s doors");
        assert!(of(ship, house_dressing::LAMP) >= 20, "{ship}'s lamps");
        assert!(
            of(ship, drawing::deck_fittings::BENCH) >= 10,
            "{ship}'s benches"
        );
    }
    // The Titanic's casings standing up through her raised roofs have ports; her casings'
    // roofs (the small Titanic's houses are decked over) skylights and vents.
    assert!(
        of("titanic", port_fittings::OUTER) >= 30,
        "her casings' ports"
    );
    assert!(of("titanic", drawing::deck_fittings::SKYLIGHT_BAY) >= 8);
    assert!(of("titanic", drawing::vent_fittings::MUSHROOM) >= 16);
    assert!(of("titanic", drawing::vent_fittings::COWL) >= 6);
    let blinds = fleet.iter().find(|(n, _, _)| *n == "titanic").unwrap().2;
    assert_eq!(
        blinds,
        of("titanic", port_fittings::WINDOW),
        "a blind to each pane"
    );
    assert!(
        of("steamer", house_dressing::LAMP) > 0,
        "the steamer's lamps"
    );
}

/// Nothing is set where something of hers stands before it: each window, door and bench has her
/// deck before it and none of her boxes, a bench with CLEAR_WAY before it; a casing's windows
/// keep clear of its doors and fire buckets; a house's face with a room behind has her data's
/// windows and doors only.
#[test]
fn the_dressing_keeps_clear_of_what_stands_before_it() {
    for name in ["titanic", "steamer", "ferry", "freighter", "tug"] {
        let layout = common::load_ship(name);
        let inside = indoors(&layout);
        let lights = PortLights::new(layout.structure.as_deref());
        for wall in &layout.blockers {
            for face in house_trim::faces(wall, Some(&*inside)) {
                let mut lit = house_trim::ports_in(&face, &lights);
                lit.extend(house_trim::windows(&face, &lit));
                let d = house_dressing::dressing(&layout, &face, &lit, &*inside, &[]);
                if face.room {
                    assert!(d.windows.is_empty() && d.doors.is_empty(), "{name}");
                }
                let half_window = port_fittings::WIDE as f64 * 0.5;
                let half_door = house_dressing::DOOR_WIDE * 0.5;
                for &w in &d.windows {
                    for &door in &d.doors {
                        assert!((w - door).abs() >= half_window + half_door, "{name}");
                    }
                    for &b in &d.buckets {
                        assert!((w - b).abs() >= half_window + drawing::wall_dresser::BUCKETS_HALF);
                    }
                }
                for (pieces, reach) in [
                    (
                        &d.benches,
                        house_dressing::BENCH_DEEP + house_dressing::CLEAR_WAY,
                    ),
                    (&d.doors, house_dressing::DOOR_BEFORE),
                    (&d.windows, house_dressing::WINDOW_BEFORE),
                ] {
                    for &at in pieces.iter() {
                        assert!(at > face.from && at < face.to, "{name}: on its face");
                        let out = face.plane + face.side as f64 * reach * 0.9;
                        let before = if face.along_x {
                            sim::vec2::Vec2::new(at, out)
                        } else {
                            sim::vec2::Vec2::new(out, at)
                        };
                        let blocked = layout.blockers.iter().any(|b| {
                            b.shape == sim::ship_blocker::BlockerShape::Box
                                && b.bottom < d.floor + 1.0
                                && b.top > d.floor + 0.05
                                && b.area.has_point(before)
                        });
                        assert!(!blocked, "{name}: something stands before {at}");
                        let decked = layout.platforms.iter().any(|p| {
                            (p.height - d.floor).abs() < 0.05 && p.area.grow(0.01).has_point(before)
                        });
                        assert!(decked, "{name}: her deck before {at}");
                    }
                }
            }
        }
    }
}

/// Her roofs' pieces stand on her roofs, inside their edges and clear of one another.
#[test]
fn a_roofs_pieces_stand_on_it_clear_of_each_other() {
    let layout = common::load_ship("titanic");
    let inside = indoors(&layout);
    let mut roofs = 0;
    for wall in &layout.blockers {
        let Some(roof) = house_dressing::roof(&layout, wall, &*inside) else {
            continue;
        };
        roofs += 1;
        let inner = wall.area.grow(-house_dressing::ROOF_EDGE + 1e-6);
        let feet: Vec<sim::vec2::Vec2> = roof
            .skylights
            .iter()
            .chain(&roof.cowls)
            .chain(&roof.mushrooms)
            .copied()
            .collect();
        for (index, &a) in feet.iter().enumerate() {
            assert!(inner.has_point(a), "on its roof");
            for &b in &feet[index + 1..] {
                assert!(a.distance_to(b) > 0.6, "{a:?} and {b:?} apart");
            }
        }
        assert!((roof.top - wall.top - house_trim::ROOF_THICK as f64).abs() < 1e-6);
    }
    assert!(roofs >= 8, "{roofs}");
}

/// The dressing is her data's alone: set down twice, the same.
#[test]
fn the_dressing_is_the_same_each_time() {
    let layout = Arc::new(common::load_ship("titanic"));
    let (a, b) = (dressed(&layout), dressed(&layout));
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.quads, b.quads);
}
