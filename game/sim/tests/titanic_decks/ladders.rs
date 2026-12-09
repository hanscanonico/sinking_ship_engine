//! TitanicLaddersTests (from the Godot tests/unit/core/test_titanic_ladders.gd): her boarding
//! ladders (SH5), one down her side each side of both wells, and a swimmer climbs back aboard up
//! one. Its bot test (ASwimmingBotFindsTheLadderAlongHerSide) is bot behaviour, left out.

use std::sync::OnceLock;

use crate::common::{deck, sims, sinking};
use sim::player_state::PlayerBody;
use sim::sim_event::EventKind;
use sim::{ShipLadder, ShipLayout, Ticks, Vec2, Vec3};

const WELLS: [&str; 2] = ["after well deck", "forward well deck"];

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}

/// Her ladder up to a well on her port side (z < 0) when port, else on her starboard side.
fn ladder(well: &str, port: bool) -> Option<&'static ShipLadder> {
    let layout = layout();
    layout.ladders.iter().find(|ladder| {
        layout.platforms[ladder.platform as usize].name == well && (ladder.from.y < 0.0) == port
    })
}

#[test]
fn each_well_deck_has_a_ladder_down_either_side() {
    let layout = layout();
    for well in WELLS {
        for port in [true, false] {
            let found = ladder(well, port);
            let side_name = if port { "port" } else { "starboard" };
            assert!(found.is_some(), "{well}, {side_name}");
            let Some(found) = found else { continue };
            let deck = &layout.platforms[found.platform as usize];
            assert!(
                deck.edge_holds(found.from, found.to),
                "along its deck's edge"
            );
            let side = if port {
                deck.area.position.y
            } else {
                deck.area.end().y
            };
            assert_eq!(found.from.y, side, "down her side, not into a hole");
        }
    }

    let problems = layout.problems(layout.min_seats);
    assert!(problems.is_empty(), "she lints clean: {problems:?}");
}

#[test]
fn a_swimmer_climbs_back_aboard_up_a_ladder() {
    // Over the after well deck's port rail, where a body shoved over her side comes down, ten
    // metres under the deck: up the ladder, before the cold takes it.
    let rules = sinking::rules();
    let ladder = ladder("after well deck", true).expect("the ladder");
    let mut sim = sims::sim(2, Some(sinking::calm()), Some(layout().clone()));
    sims::place(&mut sim, 1, Vec3::new(82.0, 0.0, 0.0), 0.0);
    let middle = ((ladder.from + ladder.to) * 0.5).held();
    sims::swim(
        &mut sim,
        0,
        Vec3::new(middle.x, 0.0, middle.y - rules.body_radius - 0.2),
        0.0,
    );
    let starboard = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    let mut climbed = Vec::new();
    let ticks = Ticks::from_seconds(rules.cold_meter + 10.0);
    for _ in 0..ticks {
        for event in sims::step_frame(&mut sim, starboard, 1) {
            if event.kind == EventKind::ClimbedOut {
                climbed.push(event);
            }
        }

        if !climbed.is_empty() || sim.state.seats[0].is_out() {
            break;
        }
    }

    let swimmer = &sim.state.seats[0];
    assert!(!swimmer.is_out(), "the cold did not take it");
    assert_eq!(climbed.len(), 1, "it climbed out");
    assert_eq!(swimmer.body, PlayerBody::Grounded);
    assert_eq!(
        deck::name_of(layout(), swimmer.surface),
        "after well deck",
        "up the ladder"
    );
    assert_eq!(swimmer.pos.y, 0.0, "standing on the deck");
}
