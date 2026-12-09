//! TitanicCollisionBulkheadTests, from the Godot tests/unit/core/test_titanic_collision_bulkhead.gd,
//! test for test. Bulkhead A, her collision bulkhead, stands whole on the plates (#565). Under F
//! deck her floors stop at it: forward of it the chain locker, the stores in her eyes and the peak
//! tank wait for a floor of hers to stand on. On G deck it was cut at their faces and then left
//! open where they stood, 3.07 m into the greasers' quarters and 1.57 m into the leading firemen's,
//! and on the orlop and the lower orlop into No. 1 hold: doorways onto nothing. A body in any of
//! those rooms pressing forward stays aft of A, held by its wall.
//!
//! The C# fixture built the match once for the class; here each test builds its own.

mod common;

use std::sync::Arc;

use common::{deck, sims, sinking};
use sim::ship_room::ShipRoom;
use sim::sim_math::SimMath;
use sim::{MatchSim, ShipLayout, Ticks, Vec2, Vec3};

/// Bulkhead A's after face (gen_titanic.py's BX["A"] on a 1/128 m grid).
const BULKHEAD_A: f64 = 115.8125;

const ROOMS_ON_A: [&str; 4] = [
    "greasers' quarters, G deck, aft of A",
    "leading firemen's quarters",
    "No. 1 hold, orlop",
    "No. 1 hold, lower orlop",
];

/// How far aft of A a body sets out, and the ways it presses forward.
const AFT: f64 = 0.8;
const PRESSES: [Vec2; 3] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(1.0, 0.3),
    Vec2::new(1.0, -0.3),
];
const SECONDS: f64 = 2.0;

fn titanic() -> (ShipLayout, MatchSim) {
    let layout = deck::layout("titanic");
    let mut given = sinking::scenario("titanic_open_sea");
    given.hit = None;
    given.explicit_hit = None;
    // Unstruck she has no keyframes and a lone seat outlasts her at tick 1 (ADR 0056), where
    // C#'s battle royale played on: held level, as the calm fixture is.
    given.keyframes = sims::calm().keyframes;
    let mut config = sims::config(1, Some(given), 1, Some(layout.clone()));
    config.countdown_ticks = 0;
    let sim = MatchSim::create(&Arc::new(config));
    (layout, sim)
}

/// The room of a name whose forward side stands on A.
fn room_on_a<'a>(layout: &'a ShipLayout, room_name: &str) -> Option<&'a ShipRoom> {
    layout.rooms.iter().find(|room| {
        room.name == room_name && SimMath::is_equal_approx(room.area.end().x, BULKHEAD_A)
    })
}

#[test]
fn her_rooms_on_a_have_no_doorway_through_it() {
    let rules = deck::rules();
    let (layout, sim) = titanic();
    for room_name in ROOMS_ON_A {
        let room = room_on_a(&layout, room_name).unwrap_or_else(|| panic!("{room_name} ends on A"));
        let doors = room.doors(
            &mut sim.surfaces.borrow_mut(),
            rules.crawl_height,
            rules.step_height,
        );
        for door in doors {
            assert!(
                !SimMath::is_equal_approx(door.middle().x, BULKHEAD_A),
                "{room_name}: a doorway on A at {:?}",
                door.middle()
            );
        }
    }
}

#[test]
fn a_body_in_her_rooms_on_a_stays_aft_of_it() {
    let rules = deck::rules();
    let (layout, mut sim) = titanic();
    for room_name in ROOMS_ON_A {
        let room = room_on_a(&layout, room_name).unwrap_or_else(|| panic!("{room_name} ends on A"));
        let start = Vec3::new(
            BULKHEAD_A - AFT,
            room.floor_height,
            room.area.get_center().y,
        )
        .held();
        assert!(
            sim.surfaces.borrow().blocked(
                start,
                (start + Vec3::new(AFT * 2.0, 0.0, 0.0)).held(),
                rules.body_height,
                rules.step_height
            ),
            "{room_name}: A's wall stands across the way forward"
        );
        for press in PRESSES {
            sims::place(&mut sim, 0, start, 0.0);
            let stick = press.held().normalized().held();
            let frame = sims::frame(
                0,
                stick,
                0,
                SimMath::rad_to_deg(SimMath::round_to_single(stick.angle())),
            );
            let mut furthest = f64::NEG_INFINITY;
            for _ in 0..Ticks::from_seconds(SECONDS) {
                sims::step_frame(&mut sim, frame, 1);
                furthest = SimMath::max(furthest, sim.state.seats[0].pos.x);
            }

            assert!(
                furthest < BULKHEAD_A - rules.body_radius + 0.01,
                "{room_name}, pressing {}, {}: held aft of A",
                stick.x,
                stick.y
            );
            assert!(
                (sim.state.seats[0].pos.y - room.floor_height).abs() <= 0.01,
                "{room_name}: on its floor"
            );
        }
    }
}
