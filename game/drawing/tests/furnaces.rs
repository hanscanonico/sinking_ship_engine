//! Her furnaces' fires, her engine room's steam and her funnel's soot as she sinks.

use crate::common;
use crate::sinking_common;

use drawing::door_fittings;
use drawing::fittings::{EveryPart, Fittings};
use drawing::furnace_fires::{self, FurnaceFires};
use drawing::furnaces;
use drawing::fx_cue::{FxCue, Kind, What};
use drawing::machinery;
use drawing::machinery_fittings;
use drawing::machinery_planner::{self as planner, MachineryPlanner};
use drawing::room_walls::RoomWalls;
use drawing::ship_drawing;
use drawing::sinking_fx::{whole, MachineryCues, SinkingFx};
use drawing::wall_dresser;
use sim::sim_event::{EventKind, SimEvent};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use std::sync::Arc;

/// ADR 0276: tried at one place of an after bulkhead with a room behind it, 3 of 24 had a board.
#[test]
fn every_engine_and_boiler_room_has_a_gauge_board_and_buckets_on_a_wall_clear_of_glass() {
    let mut dressed = 0;
    for ship in common::FLEET {
        let layout = common::ship(ship);
        let fittings = Fittings::new(&EveryPart, &layout, ship_drawing::indoors(&layout));
        let leaves = door_fittings::lay(&fittings).map_or_else(Vec::new, |laid| laid.leaves);
        let indoors = ship_drawing::indoors(&layout);
        let indoors = indoors.as_deref().map(|f| f as &dyn Fn(glam::Vec3) -> bool);
        let placed = machinery_fittings::placements(&layout, indoors, &leaves);
        let mut walls = RoomWalls::new(layout.clone());
        let panes = wall_dresser::glass(&layout, &mut walls, indoors);
        for space in machinery::of(&layout, indoors) {
            let room = space.room;
            let parts = [
                (machinery_fittings::GAUGE_BOARD, 0.4, 1.45),
                (machinery_fittings::BUCKETS, 0.45, 1.05),
            ];
            for (part, half, height) in parts {
                let mut hung =
                    (placed.iter()).filter(|one| one.part == part && std::ptr::eq(one.room, room));
                let (Some(one), None) = (hung.next(), hung.next()) else {
                    panic!("{ship}: {} has not one {part}", room.name);
                };
                let at = one.place.w_axis.truncate();
                let plan = Vec2::new(at.x as f64, at.z as f64);
                let up = room.floor_height + height;
                let side = (space.sides.iter())
                    .find(|side| {
                        let across = plan.x * side.outward.x.abs() + plan.y * side.outward.y.abs();
                        let along = plan.x * side.along.x.abs() + plan.y * side.along.y.abs();
                        (across - side.face).abs() < 0.02 && along > side.from && along < side.to
                    })
                    .unwrap_or_else(|| panic!("{ship}: {}'s {part} is on no side", room.name));
                // A side with walls has doorways: one of them stands behind what hangs there.
                let behind = plan + side.outward * 0.05;
                let walled = side.walls.is_empty()
                    || side.walls.iter().any(|wall| {
                        wall.area.grow(0.05).has_point(behind) && wall.bottom < up && wall.top > up
                    });
                assert!(walled, "{ship}: {}'s {part} hangs in a doorway", room.name);
                let glazed = panes.iter().any(|pane| {
                    let away = Vec2::new(pane.centre.x - plan.x, pane.centre.z - plan.y).length();
                    pane.room == space.room_index
                        && away < half + pane.wide * 0.5
                        && (pane.centre.y - up).abs() < 0.25 + pane.high * 0.5
                });
                assert!(!glazed, "{ship}: {}'s {part} hangs over glass", room.name);
            }
            dressed += 1;
        }
    }
    assert_eq!(dressed, 24, "her engine and boiler rooms");
}

#[test]
fn every_boiler_front_has_its_fire_before_it() {
    for ship in ["steamer", "titanic"] {
        let layout = common::load_ship(ship);
        let fronts = machinery_fittings::placements(&layout, None, &[])
            .iter()
            .filter(|placed| machinery_fittings::is_front(placed.part))
            .count();
        let fires = furnaces::of(&layout);
        let fired = |fire: &&furnaces::Fire| fire.part == machinery_fittings::FIRED_FRONT;
        let open = fires.iter().filter(fired).count();
        let expected = fronts / 10 * 2 + (fronts % 10).min(2);
        assert_eq!(open, expected, "{ship}: of {fronts}, stand open");
        assert_eq!(fires.len(), fronts, "{ship} has a fire to each front");
        assert!(!fires.is_empty(), "{ship} has fires");
        for fire in &fires {
            let named = &fire.room.name;
            let floor = fire.room.floor_height;
            assert!(
                fire.place.determinant() < 0.0,
                "{named}: stood mirrored, as its coals are drawn"
            );
            assert!(
                fire.grate.y > floor + 0.15 && fire.grate.y < floor + 1.2,
                "{named}: its grate low in the front, over its foot"
            );
            assert!(
                fire.mouth.y > fire.grate.y && fire.mouth.y < floor + 2.0,
                "{named}: its mouth over its grate"
            );
            assert!((fire.out.length() - 1.0).abs() < 1e-4, "{named}");
            assert!(
                fire.out.y.abs() < 1e-6,
                "{named}: thrown level out of the front"
            );
            let before = fire.mouth + fire.out;
            assert!(
                fire.room
                    .area
                    .grow(0.05)
                    .has_point(Vec2::new(before.x, before.z)),
                "{named}: the light is thrown into its stokehold"
            );

            // The light thrown back onto its front stands in its stokehold too (FurnaceFires).
            let stands = furnace_fires::washes(&fire.drawn());
            assert!(
                fire.room
                    .area
                    .grow(0.05)
                    .has_point(Vec2::new(stands.x, stands.z)),
                "{named}: its wash standing in its stokehold"
            );
        }

        assert_eq!(FurnaceFires::new(furnaces::fires(&layout)).count(), fronts);
    }
}

#[test]
fn a_fire_burns_till_the_water_is_at_its_grate() {
    let (config, schedule) = sinking_common::sim("", "1701");
    let fires = furnaces::of(&config.ship);
    assert!(!fires.is_empty(), "the steamer's boilers are fired");
    let first = schedule.pose_at(0);
    for fire in &fires {
        assert_eq!(
            furnaces::burning(&first, fire.grate),
            1.0,
            "every fire burns as she is struck"
        );
    }

    let mut outs = 0;
    let mut was = vec![1.0; fires.len()];
    let mut tick = 0;
    while tick <= schedule.end_tick() {
        let pose = schedule.pose_at(tick);
        if !whole(&pose) {
            break;
        }

        for (index, fire) in fires.iter().enumerate() {
            let grate = fire.grate;
            let burning = furnaces::burning(&pose, grate);
            assert!((0.0..=1.0).contains(&burning));
            if burning <= 0.0 {
                assert!(
                    pose.wet_at(grate, pose.world_height(grate), pose.cell_at(grate)),
                    "a fire is out only under its cell's water, tick {tick}"
                );
            }

            outs += usize::from(burning <= 0.0 && was[index] > 0.0);
            was[index] = burning;
        }

        tick += Ticks::RATE;
    }

    assert!(outs > 0, "the sea puts her fires out as she sinks");
}

#[test]
fn a_fire_wavers_within_its_share() {
    let mut least: f64 = 1.0;
    let mut most: f64 = 0.0;
    for step in 0..300 {
        let clock = step as f64 * 0.05;
        let flame = furnaces::flame(clock);
        assert_eq!(flame, furnaces::flame(clock), "the same at the same moment");
        least = least.min(flame);
        most = most.max(flame);
    }

    assert!(least >= 1.0 - furnaces::WAVER);
    assert!(most <= 1.0);
    assert!(most - least > 0.1, "it wavers");
}

#[test]
fn a_fire_going_out_puffs_steam_out_of_its_front() {
    let (config, schedule) = sinking_common::sim("", "1701");
    let mut planner = MachineryPlanner::new(&config.ship, Arc::clone(&schedule));
    assert!(planner.fires() > 0);
    let mouths: Vec<_> = furnaces::of(&config.ship)
        .iter()
        .map(|fire| fire.mouth)
        .collect();
    let mut puffs = 0;
    let mut cues = Vec::new();
    for tick in 1..=schedule.end_tick() {
        if !whole(&schedule.pose_at(tick)) {
            break;
        }

        cues.clear();
        planner.plan(tick - 1, tick, &[], &mut cues);
        for cue in &cues {
            if cue.what == Kind::Steam && cue.inside && mouths.contains(&cue.position) {
                puffs += 1;
                assert_eq!(
                    cue.what,
                    What::Steam {
                        seconds: planner::FIRE_OUT
                    }
                );
            }
        }
    }

    assert!(puffs > 0, "steam out of a front as its fire goes out");
}

#[test]
fn her_machinery_breathes_up_through_her_decks() {
    let (config, schedule) = sinking_common::sim("", "1701");
    let planner = MachineryPlanner::new(&config.ship, schedule);
    assert!(planner.rooms() > 0, "the steamer has machinery rooms");
    assert!(planner.funnel().is_some(), "and a funnel");
    let vents: usize = (0..planner.rooms())
        .map(|room| planner.vents_of(room).len())
        .sum();
    assert!(vents > 0, "with skylights over them");
}

#[test]
fn her_sinking_steams_and_belches() {
    let (config, schedule) = sinking_common::sim("", "1701");
    let mut planner = MachineryPlanner::new(&config.ship, Arc::clone(&schedule));
    let plunge = schedule.plunge_tick();
    let mut steams = 0;
    let mut belches = 0;
    let mut cues: Vec<FxCue> = Vec::new();
    for tick in 1..=schedule.end_tick() {
        if !whole(&schedule.pose_at(tick)) {
            break;
        }

        let mut events = Vec::new();
        if tick == plunge {
            events.push(SimEvent::new(EventKind::PlungeBegan, tick, -1));
        }

        cues.clear();
        planner.plan(tick - 1, tick, &events, &mut cues);
        for cue in &cues {
            assert!((0.0..=1.0).contains(&cue.strength), "{}", cue.describe());
            if let What::Steam { seconds } = cue.what {
                steams += 1;
                assert!(seconds > 0.0);
            }

            belches += usize::from(cue.what == Kind::Belch);
        }
    }

    assert!(steams > 0, "steam as the sea reaches her machinery");
    assert!(belches > 0, "soot from her funnel as she goes");
}

/// The planner stands in SinkingFx's machinery, its funnel the one FailurePlanner leaves be.
#[test]
fn her_sinking_fx_takes_her_machinery_planner() {
    let (config, schedule) = sinking_common::sim("", "1701");
    let planner = MachineryPlanner::new(&config.ship, Arc::clone(&schedule));
    let funnel = planner.funnel_fitting().map(|fitting| fitting.name.clone());
    assert!(funnel.is_some(), "the steamer's funnel");
    let boxed: Box<dyn MachineryCues + Send + Sync> = Box::new(planner);
    let fx = SinkingFx::new(schedule, Arc::clone(&config.ship), 10.0, Some(boxed));
    assert_eq!(
        fx.machinery
            .as_ref()
            .and_then(|machinery| machinery.funnel_fitting())
            .map(|fitting| fitting.name.clone()),
        funnel
    );
}
