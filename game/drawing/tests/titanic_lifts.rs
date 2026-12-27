//! Her lifts' shafts, dressed, lit and heard as none of the rooms they pass (ADR 0392).

use crate::{common, sinking_common};
use drawing::part_kit::EveryPart;
use drawing::sorting;

use drawing::cue_planner::CuePlanner;
use drawing::fittings::Fittings;
use drawing::lift_look::{self, Shaft};
use drawing::paint::ShipPaint;
use drawing::room_daylight::RoomDaylight;
use drawing::room_lining::{self, RoomLining};
use drawing::room_sound::{Carried, RoomSound};
use drawing::ship_lamps::{self, ShipLamps};
use drawing::sound_cue::{CueKind, Ground};
use drawing::{axes, ship_fittings};
use sim::match_state::MatchPhase;
use sim::ship_layout::ShipLayout;
use sim::ship_lift::ShipLift;
use sim::ship_pose::{LiftPose, ShipPose};
use sim::sinking::flood_cell::CellKind;
use sim::snapshot_field::SnapValue;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2 as Plan;
use sim::vec3::Vec3;
use std::sync::Arc;

fn her_shafts(layout: &ShipLayout) -> Vec<Shaft> {
    lift_look::shafts(layout).into_iter().flatten().collect()
}

/// The middle of a shaft's plan at a height.
fn within(shaft: &Shaft, height: f64) -> Vec3 {
    let middle = shaft.cell.get_center();
    Vec3::new(middle.x, height, middle.y)
}

#[test]
fn a_shaft_is_lined_as_none_of_the_rooms_it_passes() {
    let layout = common::ship("titanic");
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let shafts = her_shafts(&layout);
    assert_eq!(shafts.len(), 4);
    for shaft in &shafts {
        for landing in 0..shaft.landings.len() {
            let floor = shaft.landings[landing];
            let kind = CellKind::Accommodation;
            let lined = linings.at(within(shaft, floor + 1.0), kind);
            assert_eq!(lined, room_lining::SHAFT, "at {floor}");
            let front = shaft.front(landing).w_axis.truncate() + shaft.outward * 0.4;
            let before = axes::to_sim(front + glam::Vec3::Y);
            let wall = linings.at(before, kind).wall;
            assert_eq!(wall, ShipPaint::OakPanels, "before its gate at {floor}");
        }
    }
}

#[test]
fn a_car_and_its_shaft_are_lit_apart_and_through_their_gates() {
    let layout = common::ship("titanic");
    let found = RoomDaylight::new(&layout, Vec::new());
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let (stood, going) = (Some(2), None);
    pose.lifts = [
        (0.0, stood, 0.0),
        (1.2, going, 1.0),
        (-3.1875, Some(1), 1.0),
    ]
    .map(|(floor, landing, shut)| LiftPose {
        floor,
        landing,
        shut,
    })
    .to_vec();
    // Before the first class's three on C deck; the second class's is far aft.
    let eye = glam::Vec3::new(40.0, 1.6, 0.0);
    let (rooms, openings) = found.show(&pose, eye);
    assert!(rooms[..6].iter().all(|room| room.apart));
    assert!(rooms[6..].iter().all(|room| !room.apart));
    assert!(rooms.len() <= drawing::room_daylight::MOST);
    for (lift, pair) in rooms[..6].chunks(2).enumerate() {
        let floor = pose.lifts[lift].floor as f32;
        assert!((pair[0].min.y - floor).abs() < 1e-5, "its car's");
        assert!(pair[1].min.y < pair[0].min.y && pair[1].max.y > pair[0].max.y);
    }
    let into = |room: usize| openings.iter().filter(move |o| o.room == room);
    assert_eq!(into(0).count(), 1, "C deck's gate, open onto the car there");
    assert!(into(0).all(|o| o.through == 1.0 && o.beyond.is_some_and(|k| k >= 6)));
    assert_eq!(into(2).count(), 0, "one under way is shut in its shaft");
    for shaft in [3, 5] {
        let through = into(shaft).find(|o| o.corner.y == 0.0);
        let through = through.expect("C deck's light behind its bars").through;
        assert!((0.5..1.0).contains(&through), "{through}");
    }
}

#[test]
fn ears_in_a_car_hear_her_by_its_gate_and_never_as_out_on_deck() {
    let layout = common::ship("titanic");
    let sound = RoomSound::new(&layout);
    let shafts = her_shafts(&layout);
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let mut by_gate = |lift: usize, landing: usize, shut: f64| {
        let shaft = &shafts[lift];
        let floor = shaft.landings[landing];
        pose.lifts = (shafts.iter())
            .map(|_| LiftPose {
                floor,
                landing: Some(landing),
                shut,
            })
            .collect();
        let ears = shaft.centre(floor + 1.6);
        let hall = shaft.front(landing).w_axis.truncate() + shaft.outward + glam::Vec3::Y * 1.6;
        let listening = sound.listen(&pose, ears);
        let car = listening.room().expect("no open deck").size;
        assert!(car.y < 2.5 && car.x < 2.2 && car.z < 2.2, "{car}");
        assert_ne!(listening.outside(), Some(0.0));
        let Carried::Round(way) = listening.hear(hall) else {
            panic!("the hall is heard by the gate");
        };
        let gate = shaft.front(landing).w_axis.truncate();
        assert_eq!(way.openings, 1);
        assert!(way.toward.distance(gate) < 1.2, "{way:?} not by {gate}");

        // And from before the gate, a car at another landing: down or up its own shaft.
        let away = shaft.centre(shaft.landings[landing + 1] + 1.0);
        let from_hall = sound.listen(&pose, hall);
        let Carried::Round(back) = from_hall.hear(away) else {
            panic!("its shaft is heard by the same gate");
        };
        assert!(back.toward.distance(gate) < 1.2 && back.far > hall.distance(away) - 1e-3);
        way.open
    };
    assert_eq!(by_gate(0, 2, 0.0), 1.0, "open");
    let (bars, oak) = (by_gate(0, 2, 1.0), by_gate(3, 3, 1.0));
    assert!(bars > 0.5 && oak < 0.2, "through bars {bars}, oak {oak}");
}

#[test]
fn a_gate_is_heard_starting_each_way_and_a_motor_only_under_way() {
    let (config, schedule) = sinking_common::sim("titanic", "2");
    let platforms = config.ship.platforms.len() as i32;
    let mut planner = CuePlanner::new(&config, platforms, Arc::clone(&schedule), -1);
    let first = &her_shafts(&config.ship)[0];
    assert_eq!(config.ship.lifts[0].ahead, 0.0, "from its lowest landing");
    let round_it = first.cell.grow(0.2);
    let firsts = |at: Vec3| round_it.has_point(Plan::new(at.x, at.z));
    let live = |tick: i32| {
        let mut made = sinking_common::at_tick(tick);
        made.insert("phase".into(), SnapValue::Int(MatchPhase::Live as i32));
        made
    };

    let (mut gates, mut paces) = (Vec::new(), Vec::new());
    for tick in 1..=600 {
        let cues = planner.plan(&live(tick - 1), &live(tick), &[]);
        gates.extend(cues.into_iter().filter(|cue| cue.kind == CueKind::Gate));
        let (then, now) = (schedule.pose_at(tick - 1), schedule.pose_at(tick));
        let winding = planner.winding(&then, &now);
        let own = winding.iter().find(|car| firsts(car.at));
        paces.push(own.map_or(0.0, |car| car.pace));
    }

    let stood = 2 * ShipLift::SLIDE + ShipLift::OPEN;
    let own: Vec<_> = gates.iter().filter(|cue| firsts(cue.position)).collect();
    let told: Vec<_> = own.iter().map(|cue| (cue.tick, cue.position.y)).collect();
    let floor = first.landings[0] + 1.0;
    let shuts = ShipLift::SLIDE + ShipLift::OPEN + 1;
    assert_eq!(told[..2], [(1, floor), (shuts, floor)]);
    assert!(told[2].0 > stood && told[2].1 > floor, "then at the next");
    assert!(own.iter().all(|cue| cue.on == Ground::Metal));
    let aft = gates.iter().filter(|cue| cue.position.x < 0.0);
    assert!(aft.clone().count() >= 2 && aft.clone().all(|cue| cue.on == Ground::Wood));

    let (still, going) = paces.split_at(stood as usize);
    assert!(
        still.iter().all(|&pace| pace == 0.0),
        "stood at its landing"
    );
    let best = going.iter().copied().fold(0.0, f64::max);
    assert!(going[0] > 0.0 && going[0] < 0.1 && best > 0.98, "{best}");
}

#[test]
fn nothing_but_her_lifts_own_stands_in_their_shafts() {
    let layout = common::ship("titanic");
    let shafts = her_shafts(&layout);
    let held = |at: Vec3| shafts.iter().any(|shaft| shaft.holds(at));
    let mut dressed = Fittings::new(&EveryPart, &layout, sorting::indoors(&layout));
    ship_fittings::dress(&mut dressed);
    let mut strays: Vec<String> = Vec::new();
    for placed in &dressed.placements {
        let at = axes::to_sim(placed.place.w_axis.truncate());
        if held(at) && placed.family != "LiftFittings" {
            strays.push(format!("{}'s {} at {at:?}", placed.family, placed.part));
        }
    }
    let lamps = ShipLamps::new(layout.clone(), ship_lamps::plan(&layout, true), true);
    for lamp in lamps.lamps() {
        if held(lamp.place) {
            let room = &layout.rooms[lamp.room].name;
            strays.push(format!("a lamp of {room} at {:?}", lamp.place));
        }
    }
    assert!(strays.is_empty(), "{strays:#?}");
}
