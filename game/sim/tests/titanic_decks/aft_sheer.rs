//! TitanicAftSheerTests (from the Godot tests/unit/core/test_titanic_aft_sheer.gd): her D deck
//! aft of N stands at the top of the bulkhead forward of each stretch, on the decks' 1/16 m grain
//! (#399, #503); a solid carries her third-class stairway down over her step forward of P.

use std::sync::OnceLock;

use crate::common::sinking;
use crate::text;
use sim::sim_math::SimMath;
use sim::sinking::ShipWall;
use sim::{ShipLayout, ShipPlatform, ShipRamp};

/// The decks' grain, in metres.
const GRAIN: f64 = 1.0 / 16.0;

/// Her load waterline under C deck, and a foot, in metres (BOT: 30 ft 6 in).
const LOAD_WL: f64 = -30.5 * 0.3048;
const FT: f64 = 0.3048;

/// Her sheer's step forward of P: the third-class W.C.s' forward face (d.py, px 1420.5).
const STEP_P: f64 = -113.3125;

/// Each bulkhead aft of M her plate reads D deck crossing, its top in feet over her load
/// waterline (R32: Plate III, less the 0.9 ft its lines stand over the inquiry's heights).
const TOPS: [(&str, f64); 3] = [("n", 20.9), ("o", 21.7), ("p", 23.5)];

const SLACK: f64 = 1e-3;

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}

fn bulkhead(letter: &str) -> Option<&'static ShipWall> {
    let name = format!("bulkhead_{letter}");
    layout()
        .structure
        .as_ref()
        .expect("her structure")
        .walls
        .iter()
        .find(|wall| wall.name == name)
}

/// A bulkhead's measured top on the decks' grain under it.
fn grain_top(letter: &str) -> f64 {
    ((bulkhead(letter).expect("the bulkhead").top / GRAIN) + 1e-6).floor() * GRAIN
}

/// D deck's heights where its platforms' middles stand between x aft and fore, each once:
/// those under a flight's run when under, else the rest.
fn d_deck(aft: f64, fore: f64, under: bool) -> Vec<f64> {
    let mut heights = Vec::new();
    for platform in &layout().platforms {
        let middle = platform.area.get_center().x;
        if platform.name == "D deck"
            && aft < middle
            && middle < fore
            && under_a_flight(platform) == under
            && !heights.contains(&platform.height)
        {
            heights.push(platform.height);
        }
    }

    heights
}

/// Whether a flight's run stands over the middle of a platform.
fn under_a_flight(platform: &ShipPlatform) -> bool {
    layout()
        .ramps
        .iter()
        .any(|ramp| ramp.area.has_point(platform.area.get_center()))
}

/// The floors of her rooms on D deck whose middles stand between x aft and fore, each once.
fn room_floors(aft: f64, fore: f64) -> Vec<f64> {
    let mut floors = Vec::new();
    for room in &layout().rooms {
        let middle = room.area.get_center().x;
        if room.floor_height < -1.0
            && room.floor_height > -4.0
            && aft < middle
            && middle < fore
            && !floors.contains(&room.floor_height)
        {
            floors.push(room.floor_height);
        }
    }

    floors
}

#[test]
fn her_bulkheads_aft_stand_at_the_plates_tops() {
    for (letter, top) in TOPS {
        let wall = bulkhead(letter);
        assert!(wall.is_some(), "bulkhead {letter} is hers");
        let wall = wall.unwrap();
        let expected = LOAD_WL + (top * FT);
        assert!(
            (wall.top - expected).abs() <= SLACK,
            "bulkhead {letter}'s top is the plate's: {}, not {expected}",
            wall.top
        );
    }
}

#[test]
fn d_deck_aft_of_each_bulkhead_stands_at_its_top() {
    let n = bulkhead("n").unwrap().at;
    let o = bulkhead("o").unwrap().at;
    let p = bulkhead("p").unwrap().at;
    let stern = -140.0;
    let only = |letter: &str| vec![grain_top(letter)];
    assert_eq!(
        d_deck(o, n, false),
        only("n"),
        "between N and O, at N's top"
    );
    assert_eq!(
        d_deck(STEP_P, o, false),
        only("o"),
        "from O to the step forward of P, at O's top"
    );
    assert_eq!(
        d_deck(p, STEP_P, false),
        only("p"),
        "from that step to P, at P's top"
    );
    assert_eq!(
        d_deck(STEP_P, o, true),
        only("o"),
        "and on under the third-class stairway's run over the step"
    );
    assert_eq!(d_deck(stern, p, false), only("p"), "aft of P, at P's top");
    assert_eq!(
        room_floors(o, n),
        only("n"),
        "her rooms between N and O stand on it"
    );
    assert_eq!(
        room_floors(STEP_P, o),
        only("o"),
        "and between O and the step"
    );
    assert_eq!(room_floors(stern, STEP_P), only("p"), "and aft of the step");
}

#[test]
fn each_bulkhead_stands_up_to_the_deck_aft_of_it() {
    // Within the grain: no deck over a bulkhead's top, and none a grain under it.
    for (letter, _) in TOPS {
        let top = bulkhead(letter).unwrap().top;
        let deck = grain_top(letter);
        assert!(
            deck <= top && top - deck < GRAIN,
            "bulkhead {letter} meets D deck"
        );
    }

    for (letter, expected, what) in [
        ("n", -2.9375, "aft of N, 0.25 m over her flat D deck"),
        ("o", -2.6875, "aft of O, 0.25 m over that"),
        ("p", -2.1875, "aft of P, 0.5 m over that"),
    ] {
        assert!((grain_top(letter) - expected).abs() <= SLACK, "{what}");
    }
}

#[test]
fn a_solid_carries_her_third_class_stairway_down_over_the_step() {
    // Its flights rise from the deck at P's top over the step: forward of the step's riser, over
    // the deck aft of O, a solid under each all along its run, up past a step over that deck.
    let rules = sinking::rules();
    let high = grain_top("p");
    let lanes: Vec<&ShipRamp> = layout()
        .ramps
        .iter()
        .filter(|ramp| {
            let area = ramp.area;
            area.position.x < STEP_P
                && STEP_P < area.end().x
                && SimMath::abs(ramp.base() - high) < SLACK
        })
        .collect();
    assert!(
        !lanes.is_empty(),
        "her third-class stairway rises over the step"
    );
    for ramp in lanes {
        let area = ramp.area;
        let mut held = false;
        for blocker in &layout().blockers {
            let bounds = blocker.area;
            let from = bounds.position.x;
            let over = from > STEP_P
                && from - STEP_P <= 0.1 + SLACK
                && bounds.end().x >= area.end().x - SLACK
                && bounds.position.y <= area.position.y + SLACK
                && bounds.end().y >= area.end().y - SLACK;
            if over && SimMath::abs(blocker.bottom - grain_top("o")) < SLACK {
                held = blocker.top > high + rules.step_height
                    && blocker.top <= ramp.height_at(from, area.get_center().y) + SLACK;
            }
        }

        assert!(held, "a solid under the flight at {}", text::rect(area));
    }
}
