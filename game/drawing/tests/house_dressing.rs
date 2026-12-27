//! A house's outside: its trim (ADR 0038) and its dressing (ADR 0043).

use crate::common;
use drawing::house_windows::{self, PortLights};
use drawing::part_kit::EveryPart;
use drawing::{panes, port_parts};

use drawing::fittings::{Fittings, Indoors};
use drawing::room_walls::RoomWalls;
use drawing::{house_dressing, port_fittings};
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
    let lights = PortLights::new(layout);
    let (mut casings, mut houses, mut windows, mut roofs) = (0, 0, 0, 0);
    for wall in &layout.blockers {
        if house_windows::is_roof(layout, wall, &*inside) {
            roofs += 1;
        }
        for face in house_windows::faces(wall, Some(&*inside)) {
            if !face.room {
                casings += 1;
                assert!(
                    house_windows::windows(&face, &[], &lights).is_empty(),
                    "a casing has none"
                );
                continue;
            }
            houses += 1;
            let lit = house_windows::ports_in(&face, &lights);
            let made = house_windows::windows(&face, &lit, &lights);
            for &along in &made {
                assert!(along >= face.from + house_windows::PIER - 1e-9);
                assert!(along <= face.to - house_windows::PIER + 1e-9);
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

/// Her ports stand one over another on D deck: the lower one's hooks to a side.
#[test]
fn a_ports_deadlight_hooks_clear_of_every_other_port() {
    let layout = Arc::new(common::load_ship("titanic"));
    let mut fittings = Fittings::new(&EveryPart, &layout, Some(indoors(&layout)));
    port_fittings::dress(&mut fittings);
    let inner = fittings.placements.iter();
    let ports: Vec<glam::Mat4> = inner
        .filter(|placed| placed.part == port_fittings::INNER)
        .map(|placed| placed.place)
        .collect();
    let (mut aside, frame) = (0, 0.236);
    for port in &ports {
        let up = port.y_axis.truncate();
        let lid = port.w_axis.truncate() + up * (port_fittings::DEADLIGHT - 0.18);
        aside += usize::from(up.normalize().y < 0.5);
        for other in &ports {
            let off = (other.w_axis.truncate() - lid).length();
            assert!(
                off > 0.18 + frame - 0.01,
                "a deadlight over a port at {lid}"
            );
        }
    }
    println!("{} ports, {aside} hooked to a side", ports.len());
    assert!(ports.len() > 300 && aside > 0);
}

/// Else a rack or a coat is hung across a window her data never set (ADR 0240).
#[test]
fn a_room_knows_the_windows_made_for_its_house() {
    let layout = Arc::new(common::load_ship("titanic"));
    let inside = indoors(&layout);
    let mut walls = RoomWalls::new(Arc::clone(&layout));
    let hers = panes::glass(&layout, &mut walls, None);
    let all = panes::glass(&layout, &mut walls, Some(&*inside));
    assert_eq!(&all[..hers.len()], &hers[..], "her data's lights first");
    let made = &all[hers.len()..];
    assert!(made.len() > 20, "{}", made.len());
    assert!(made.iter().all(|pane| !pane.porthole));
    // Those her builders drew are told first (ADR 0385), so what is made keeps clear of them.
    let office = layout
        .rooms
        .iter()
        .position(|room| room.name == "purser's office")
        .expect("her purser's office");
    assert!(hers.iter().any(|pane| pane.room == office));
}

/// Her doors' leaves laid out first, as ShipFittings lays them.
fn dressed(layout: &Arc<ShipLayout>) -> Fittings<'_> {
    let mut fittings = Fittings::new(&EveryPart, layout, Some(indoors(layout)));
    if let Some(laid) = drawing::door_fittings::lay(&fittings) {
        for &leaf in &laid.leaves {
            fittings.add_leaf(leaf);
        }
    }
    fittings.family = "HouseDressing";
    house_dressing::dress(&mut fittings);
    fittings
}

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
    let ship = "titanic";
    let windows = of(ship, port_fittings::CASEMENT);
    assert!(windows >= 15, "{ship}'s windows");
    assert_eq!(of(ship, port_fittings::WINDOW), 0, "all of teak");
    assert!(of(ship, house_dressing::LEAF) >= 6, "{ship}'s doors");
    assert!(of(ship, house_dressing::LAMP) >= 20, "{ship}'s lamps");
    assert!(
        of(ship, drawing::furniture_boxes::BENCH) >= 10,
        "{ship}'s benches"
    );
    // Her casings standing up through her raised roofs have ports.
    assert!(
        of("titanic", port_fittings::OUTER) >= 30,
        "her casings' ports"
    );
    assert!(of("titanic", drawing::deck_fittings::SKYLIGHT_BAY) >= 6);
    assert!(of("titanic", drawing::vent_fittings::MUSHROOM) >= 12);
    assert!(of("titanic", drawing::vent_fittings::COWL) >= 5);
    let blinds = fleet.iter().find(|(n, _, _)| *n == "titanic").unwrap().2;
    assert_eq!(blinds, windows, "a blind to each pane");
    assert!(
        of("steamer", house_dressing::LAMP) > 0,
        "the steamer's lamps"
    );
    let turned = of(ship, house_dressing::RAIL_TURN);
    assert!(of(ship, house_dressing::RAIL) >= 60 && turned >= 40);
    let elsewhere = fleet.iter().filter(|(name, _, _)| *name != ship);
    let railed = elsewhere.filter(|(_, counts, _)| counts.contains_key(house_dressing::RAIL));
    assert_eq!(railed.count(), 0, "a storm rail is a liner's");
}

#[test]
fn the_dressing_keeps_clear_of_what_stands_before_it() {
    for name in ["titanic", "steamer", "ferry", "freighter", "tug"] {
        let layout = common::load_ship(name);
        let inside = indoors(&layout);
        let lights = PortLights::new(&layout);
        for wall in &layout.blockers {
            for face in house_windows::faces(wall, Some(&*inside)) {
                let mut lit = house_windows::ports_in(&face, &lights);
                lit.extend(house_windows::windows(&face, &lit, &lights));
                let d = house_dressing::dressing(&layout, &face, &lit, &*inside, &[]);
                if face.room {
                    assert!(d.windows.is_empty() && d.doors.is_empty(), "{name}");
                }
                let half_window = port_parts::WIDE as f64 * 0.5;
                let half_door = house_dressing::DOOR_WIDE * 0.5;
                for &w in &d.windows {
                    for &door in &d.doors {
                        assert!((w - door).abs() >= half_window + half_door, "{name}");
                    }
                    for &b in &d.buckets {
                        assert!((w - b).abs() >= half_window + drawing::wall_dresser::BUCKETS_HALF);
                    }
                }
                for &(start, bays) in &d.rails {
                    let end = start + bays as f64 * house_dressing::RAIL_BAY;
                    assert!(bays > 0 && start > face.from && end < face.to, "{name}");
                    let across =
                        |door: &&f64| **door > start - half_door && **door < end + half_door;
                    assert_eq!(
                        d.doors.iter().find(across),
                        None,
                        "{name}: a rail over a door"
                    );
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
        assert!((roof.top - wall.top - house_windows::ROOF_THICK as f64).abs() < 1e-6);
    }
    assert!(roofs >= 7, "{roofs}");
}

#[test]
fn the_dressing_is_the_same_each_time() {
    let layout = Arc::new(common::load_ship("titanic"));
    let (a, b) = (dressed(&layout), dressed(&layout));
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.quads, b.quads);
}
