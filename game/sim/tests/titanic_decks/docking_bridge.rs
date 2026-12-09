//! TitanicDockingBridgeTests (from the Godot tests/unit/core/test_titanic_docking_bridge.gd): her
//! docking bridge (#381) on stanchions over her poop, its wheel stand and its two ladders. Its two
//! bot walks (normal and easy bots climbing a ladder) are bot behaviour, left out.

use std::sync::OnceLock;

use indexmap::IndexMap;

use crate::common::{bots, sims, sinking};
use crate::text;
use sim::player_state::PlayerBody;
use sim::sim_math::SimMath;
use sim::{Rect2, ShipBlocker, ShipLayout, ShipRamp, Vec2, Vec3};

const POOP: f64 = 3.3125;

/// Its deck over the poop's (est., Plate III's elevation).
const BRIDGE: f64 = POOP + 2.625;
const BRIDGE_NAME: &str = "docking bridge";

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}

/// Her docking bridge's platforms, by index.
fn bridge_platforms() -> Vec<usize> {
    (0..layout().platforms.len())
        .filter(|&index| layout().platforms[index].name == BRIDGE_NAME)
        .collect()
}

/// Whether a point in the ship plane stands over a platform of a name.
fn over(point: Vec2, named: &str) -> bool {
    layout()
        .platforms
        .iter()
        .any(|platform| platform.name == named && platform.area.grow(0.001).has_point(point))
}

/// The ramps up from the poop to her docking bridge.
fn ladders() -> Vec<&'static ShipRamp> {
    layout()
        .ramps
        .iter()
        .filter(|ramp| {
            SimMath::is_equal_approx(ramp.start_height, POOP)
                && SimMath::is_equal_approx(ramp.end_height, BRIDGE)
        })
        .collect()
}

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    sims::within(actual, expected, by, what);
}

#[test]
fn her_docking_bridge_stands_over_the_poop_on_stanchions() {
    let bridge = bridge_platforms();
    assert_eq!(bridge.len(), 2, "across her, and widened forward");
    for &index in &bridge {
        let deck = &layout().platforms[index];
        within(deck.height, BRIDGE, 0.0001, "its deck's height");
        let area = deck.area;
        for corner in [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
        ] {
            assert!(
                over(corner, "poop deck"),
                "{} over the poop",
                text::vec2(corner)
            );
        }
    }

    let mut stanchions = 0;
    for blocker in &layout().blockers {
        if blocker.name != "stanchion" {
            continue;
        }

        stanchions += 1;
        within(blocker.bottom, POOP, 0.0001, "from the poop");
        within(blocker.top, BRIDGE, 0.0001, "up to its deck");
        let inside = bridge.iter().any(|&index| {
            layout().platforms[index]
                .area
                .grow(-blocker.radius + 0.001)
                .has_point(blocker.centre)
        });
        assert!(
            inside,
            "the stanchion at {} under its deck",
            text::vec2(blocker.centre)
        );
    }

    assert!(stanchions > 3, "at its corners at least");
}

#[test]
fn its_wheel_stand_stands_on_its_deck_on_her_centre_line() {
    let stands: Vec<&ShipBlocker> = layout()
        .blockers
        .iter()
        .filter(|blocker| blocker.name == "wheel stand")
        .collect();
    assert_eq!(stands.len(), 1);
    let stand = stands[0];
    within(stand.bottom, BRIDGE, 0.0001, "on the bridge's deck");
    within(stand.area.get_center().y, 0.0, 0.0001, "on her centre line");
    let rules = sinking::rules();
    for corner in [stand.area.position, stand.area.end()] {
        assert!(
            over(corner, BRIDGE_NAME),
            "{} on the bridge",
            text::vec2(corner)
        );
    }

    // A body passes it fore and aft.
    for index in bridge_platforms() {
        let area = layout().platforms[index].area;
        if area.intersects(stand.area, false) {
            let room = SimMath::max(
                stand.area.position.x - area.position.x,
                area.end().x - stand.area.end().x,
            );
            assert!(room > 2.0 * rules.body_radius, "a body's way past it");
        }
    }
}

#[test]
fn its_ladders_climb_from_the_poop_to_its_deck_no_steeper_than_a_body_walks() {
    let ladders = ladders();
    assert_eq!(
        ladders.len(),
        2,
        "its ladders up from the poop, to starboard and to port"
    );
    let rules = sinking::rules();
    for ladder in &ladders {
        let side = format!("the ladder at {}", text::vec2(ladder.area.get_center()));
        let run = ladder.area.size.x;
        let slope = (BRIDGE - POOP) / run;
        assert!(
            slope <= rules.step_height / rules.body_radius,
            "{side}: a body climbs it"
        );
        let foot = Vec2::new(ladder.area.position.x, ladder.area.get_center().y);
        let head = Vec2::new(ladder.area.end().x, ladder.area.get_center().y);
        assert!(
            over((foot - Vec2::new(0.01, 0.0).held()).held(), "poop deck"),
            "{side}: its foot on the poop"
        );
        assert!(
            over((head + Vec2::new(0.01, 0.0).held()).held(), BRIDGE_NAME),
            "{side}: its head at the bridge"
        );
    }

    let (starboard, port) = if ladders[0].area.get_center().y > 0.0 {
        (ladders[0], ladders[1])
    } else {
        (ladders[1], ladders[0])
    };
    assert!(
        starboard.area.get_center().y > 0.0,
        "the plate's to starboard of her centre line"
    );
    let mirrored = Rect2::new(
        Vec2::new(port.area.position.x, -port.area.end().y),
        port.area.size,
    );
    assert!(
        mirrored.position.is_equal_approx(starboard.area.position)
            && mirrored.size.is_equal_approx(starboard.area.size),
        "the port one its mirror across her"
    );
    let problems = layout().problems(layout().min_seats);
    assert!(problems.is_empty(), "she lints clean: {problems:?}");
}

#[test]
fn a_body_falling_past_the_bridge_edge_by_a_ladder_head_is_held_off_it() {
    let rules = sinking::rules();
    let ladders = ladders();
    let starboard = if ladders[0].area.get_center().y > 0.0 {
        ladders[0]
    } else {
        ladders[1]
    };
    let head = starboard.area.end().x;
    let mut sim = sims::sim(1, None, Some(layout().clone()));
    let dry = bots::flooded(layout(), -layout().freeboard, &IndexMap::new());
    bots::hold(&mut sim, &dry);
    let side = starboard.area.end().y + 0.25;
    let start = Vec3::new(head - 0.6, BRIDGE - (rules.step_height * 0.5), side).held();
    sims::fly(&mut sim, 0, start, Vec3::new(2.0, 0.0, 0.0));
    let mut x = start.x;
    for tick in 0..30 {
        sims::step_ticks(&mut sim, 1);
        let falling = &sim.state.seats[0];
        assert!(
            falling.pos.x >= x,
            "tick {tick}: on forward, never back out"
        );
        assert!(
            falling.pos.x <= head - rules.body_radius + 1e-4,
            "tick {tick}: off the edge"
        );
        x = falling.pos.x;
    }

    let body = &sim.state.seats[0];
    assert_eq!(body.body, PlayerBody::Grounded, "landed");
    within(
        body.pos.y,
        POOP,
        0.0001,
        "on the poop, not up on the bridge's deck",
    );
}
