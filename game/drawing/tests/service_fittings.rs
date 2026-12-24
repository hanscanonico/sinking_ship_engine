//! A liner's baths, courts and service rooms and a wheelhouse (ServiceFittings), held to her data.

use crate::common;

use drawing::service_fittings::{self as service, Placed};
use drawing::ship_drawing;
use drawing::survey::Survey;
use sim::ship_layout::ShipLayout;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    // As C3's LampPlaces.All hangs them, as `dress` gives them.
    let lamps = drawing::public_fittings::hung(layout);
    service::placements(&Survey::new(layout), sorting, Some(&lamps), None, None)
}

fn count(layout: &ShipLayout, placed: &[Placed], word: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for each in placed {
        if layout.rooms[each.room].name.to_lowercase().contains(word) {
            *counts.entry(each.part).or_insert(0) += 1;
        }
    }
    counts
}

fn of(counts: &BTreeMap<&'static str, usize>, part: &str) -> usize {
    counts.get(part).copied().unwrap_or(0)
}

/// ADR 0246.
#[test]
fn the_turkish_baths_tiles_stay_behind_its_couches() {
    let furnished = common::ship("titanic");
    let mut bare = (*furnished).clone();
    bare.blockers
        .retain(|blocker| !drawing::furnishing::is_furnished(blocker));
    assert!(bare.blockers.len() < furnished.blockers.len());
    let bare = Arc::new(bare);
    let with = count(&furnished, &placements(&furnished), "turkish bath, ");
    let without = count(&bare, &placements(&bare), "turkish bath, ");
    for part in [service::DADO, "frieze", service::NICHE] {
        assert!(of(&with, part) > 0, "{part}");
        assert_eq!(of(&with, part), of(&without, part), "{part}");
    }
}

/// A casing's corner 7 cm into the hot room left a metre of its wall without tiles.
#[test]
fn a_band_of_tile_runs_the_whole_of_its_wall() {
    let runs: usize = common::FLEET.into_iter().map(runs_tiled).sum();
    assert!(runs > 40, "{runs} walls tiled");
}

fn runs_tiled(ship: &str) -> usize {
    let layout = common::ship(ship);
    let placed = placements(&layout);
    let survey = Survey::new(&layout);
    let indoors = ship_drawing::indoors(&layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let panes = survey.panes(sorting);
    let mut walls = survey.walls();
    let mut runs = 0;
    for part in [service::DADO, "frieze", service::SKIRTING, service::COURSE] {
        let bands: Vec<&Placed> = placed.iter().filter(|each| each.part == part).collect();
        let tiled: BTreeSet<usize> = bands.iter().map(|band| band.room).collect();
        let mut on_walls = 0;
        let faces: Vec<_> = tiled
            .into_iter()
            .flat_map(|room| [walls.of(room), walls.cased(room)].concat())
            .collect();
        for wall in faces {
            let room = wall.room;
            let bay = |band: &&Placed| {
                let at = drawing::axes::to_sim(band.place.w_axis.truncate());
                let along = if wall.along_x() { at.x } else { at.z };
                let face = wall.at(along, 0.0, 0.0);
                let half = f64::from(band.place.x_axis.length()) * 0.5;
                let on = band.room == room
                    && (wall.from..wall.to).contains(&along)
                    && (at.x - face.x).abs() + (at.z - face.z).abs() < 1e-3;
                on.then_some((along - half, along + half))
            };
            let mut laid: Vec<(f64, f64)> = bands.iter().filter_map(bay).collect();
            on_walls += laid.len();
            laid.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut bare, mut reached) = (0.0, wall.from);
            for (from, to) in laid {
                assert!(
                    from > wall.from - 1e-3 && to < wall.to + 1e-3,
                    "{ship}: {part} past the ends of {wall:?}"
                );
                bare += (from - reached).max(0.0);
                reached = reached.max(to);
            }
            bare += wall.to - reached;
            let before = panes.iter().filter(|pane| {
                pane.room == room && pane.side == wall.side && wall.from < pane.along
            });
            let glass: f64 = before.map(|pane| pane.wide + 0.3).sum();
            let name = &layout.rooms[room].name;
            assert!(
                bare < glass + 0.01,
                "{ship}, {name}: {bare} m without {part} on {wall:?}"
            );
            runs += 1;
        }
        assert_eq!(on_walls, bands.len(), "{ship}: {part} laid off her walls");
    }
    runs
}

#[test]
fn the_titanics_rooms_are_dressed_in_their_manners() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let swimming = count(&layout, &placed, "swimming bath");
    assert_eq!(
        of(&swimming, service::POOL_WATER),
        1,
        "the swimming bath's pool"
    );
    assert_eq!(of(&swimming, service::POOL_SIDE), 4, "its four sides");
    assert_eq!(of(&swimming, service::POOL_LADDER), 1, "its steps");
    assert!(of(&swimming, service::COURSE) > 0, "its course of tile");
    let turkish = count(&layout, &placed, "turkish bath");
    assert!(of(&turkish, service::DADO) > 0, "the Turkish bath's dado");
    assert!(of(&turkish, service::NICHE) > 0, "its niches");
    assert!(
        of(&turkish, service::LANTERN) > 0,
        "its lanterns round her lamps"
    );
    assert!(
        of(&count(&layout, &placed, "squash court"), service::LINE) > 6,
        "the squash court's lines"
    );
    assert!(
        of(&count(&layout, &placed, "galley"), service::PAN_RACK) > 0,
        "a galley's racks of pans"
    );
    assert!(
        of(&count(&layout, &placed, "gymnasium"), service::WALL_BARS) > 0,
        "the gymnasium's wall bars"
    );
    assert_eq!(
        service::drawn(&Survey::new(&layout)).len(),
        1,
        "her one pool is drawn as its models"
    );
}

/// ADR 0260: her court's upper walls stand 7 cm proud of its lower ones, and hid its lines.
#[test]
fn the_squash_courts_lines_lie_on_its_walls_as_they_stand_at_their_height() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let court = layout.rooms.iter().position(|r| r.name == "squash court");
    let court = court.expect("her squash court");
    let lines = placed
        .iter()
        .filter(|each| each.room == court && each.part == service::LINE);
    let mut faces = std::collections::BTreeSet::new();
    let mut count = 0;
    for line in lines {
        let middle = line.place.w_axis.truncate() + line.place.x_axis.truncate() * 0.5;
        let at = drawing::axes::to_sim(middle);
        let plan = sim::vec2::Vec2::new(at.x, at.z);
        let on_a_face = layout.blockers.iter().any(|solid| {
            solid.bottom <= at.y
                && solid.top >= at.y
                && solid.area.grow(0.012).has_point(plan)
                && !solid.area.grow(-0.012).has_point(plan)
        });
        assert!(on_a_face, "a line in the air or in a wall at {at:?}");
        let run = drawing::axes::to_sim(line.place.x_axis.truncate());
        let across = if run.x.abs() > run.z.abs() {
            at.z
        } else {
            at.x
        };
        faces.insert((run.x.abs() > run.z.abs(), (across * 10.0).round() as i64));
        count += 1;
    }
    assert!(count >= 40, "front, sides and back: {count}");
    assert!(faces.len() >= 4, "each of its four walls: {faces:?}");
}

/// Not the trawler's nor the tug's: their stair comes up where the wheel would stand.
#[test]
fn a_wheelhouse_has_its_wheel() {
    for ship in ["steamer", "ferry", "titanic"] {
        let layout = common::ship(ship);
        let placed = placements(&layout);
        assert!(
            of(&count(&layout, &placed, "wheelhouse"), service::WHEEL) > 0,
            "{ship}'s wheel"
        );
    }
    // ADR 0268: too wide to be a helm by its shape, the freighter's was an empty saloon.
    let freighter = common::ship("freighter");
    let placed = placements(&freighter);
    let held = count(&freighter, &placed, "pilothouse");
    assert_eq!(of(&held, service::WHEEL), 1, "the freighter's wheel");
    let kinds = drawing::room_kinds::of(&freighter, None);
    for (index, room) in freighter.rooms.iter().enumerate() {
        let helm = kinds[index] == drawing::room_kind::RoomKind::Helm;
        assert_eq!(helm, room.name == "pilothouse", "{}", room.name);
    }
}
