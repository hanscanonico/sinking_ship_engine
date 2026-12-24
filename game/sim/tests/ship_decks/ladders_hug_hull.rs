//! C#'s LaddersHugHullTests, from the Godot tests/unit/core/test_ladders_hug_hull.gd (D6, SH5).

use crate::common::{deck, sims, sinking};
use sim::ship_ladder::ShipLadder;
use sim::sim_event::EventKind;
use sim::{ShipLayout, SimMath, SimText, Ticks, Vec2, Vec3};

/// Under her waterline, as ShipArt.LADDER_BELOW draws it; the ladder's line read every STEP.
const BELOW: f64 = 0.4;
const STEP: f64 = 0.1;

/// Her shell and a ladder on it, or a climber against it, are one this close.
const NEAR: f64 = 0.0001;

fn heights(layout: &ShipLayout, ladder: &ShipLadder) -> Vec<f64> {
    let mut heights = Vec::new();
    let mut height = layout.platforms[ladder.platform as usize].height;
    while height > -layout.freeboard - BELOW {
        heights.push(height);
        height -= STEP;
    }

    heights
}

fn tenths(value: f64) -> String {
    format!("{value:.1}")
}

fn fleet_layout(ship: &str) -> ShipLayout {
    sinking::fleet()
        .layout(ship)
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no {ship}"))
}

#[test]
fn every_ladder_down_her_side_lies_on_her_shell() {
    for ship in ["titanic", "ferry", "trawler", "steamer"] {
        let layout = fleet_layout(ship);
        assert!(!layout.ladders.is_empty(), "{ship} has ladders");
        let structure = layout.structure.as_ref().expect("a structure");
        for (index, ladder) in layout.ladders.iter().enumerate() {
            let way = if layout.ladder_outward(ladder).y > 0.0 {
                1
            } else {
                -1
            };
            for height in heights(&layout, ladder) {
                let hangs = layout.ladder_at(ladder, height);
                for (end, hang) in hangs.iter().enumerate().take(2) {
                    let shell = structure.half_breadth(hang.x, height, way);
                    if shell <= 0.0 {
                        continue;
                    }

                    sims::within(
                        hang.y * way as f64,
                        shell,
                        NEAR,
                        &format!(
                            "{ship} ladder {index}, end {end}, on her shell at {} m",
                            tenths(height)
                        ),
                    );
                }
            }
        }
    }
}

#[test]
fn the_titanic_ladders_hang_from_her_side_and_come_in_with_it() {
    // From the edge of a well deck that runs out to her side (ADR 0385), in to it at the foot.
    let layout = fleet_layout("titanic");
    assert_eq!(layout.ladders.len(), 4);
    for ladder in &layout.ladders {
        let deck = &layout.platforms[ladder.platform as usize];
        let edge = SimMath::abs(ladder.from.y);
        let top = layout.ladder_at(ladder, deck.height);
        let foot = layout.ladder_at(ladder, -layout.freeboard);
        for end in 0..2 {
            let out = SimMath::abs(top[end].y) - edge;
            assert!((-0.05..0.6).contains(&out), "{out} m off the deck's edge");
            assert!(
                SimMath::abs(foot[end].y) < edge - 1.5,
                "in to her side at the sea"
            );
            assert_eq!(
                top[end].x,
                [ladder.from, ladder.to][end].x,
                "along her at its own x"
            );
        }
    }
}

#[test]
fn a_wall_sided_ladder_hangs_from_its_deck_edge() {
    // Her side is plumb down to her bilge: her ladders hang straight down.
    let layout = fleet_layout("steamer");
    for ladder in &layout.ladders {
        let mut height = 0.0;
        while height > -2.5 {
            let hangs = layout.ladder_at(ladder, height);
            let at = format!("at {} m", tenths(height));
            sims::within(hangs[0].distance_to(ladder.from), 0.0, NEAR, &at);
            sims::within(hangs[1].distance_to(ladder.to), 0.0, NEAR, &at);
            height -= STEP;
        }
    }
}

#[test]
fn a_ladder_with_no_structure_hangs_from_its_edge() {
    let mut layout = fleet_layout("titanic");
    layout.structure = None;
    let ladder = &layout.ladders[0];
    let hangs = layout.ladder_at(ladder, -layout.freeboard);
    assert_eq!(hangs[0], ladder.from);
    assert_eq!(hangs[1], ladder.to);
}

#[test]
fn a_climber_inside_her_shell_is_left_where_it_is() {
    // Inside her, off_hull() never moves a body out through her side; outside, a radius off.
    let layout = fleet_layout("titanic");
    let structure = layout.structure.as_ref().expect("a structure");
    let before = Vec3::new(-100.0, -6.0, -2.0);
    let after = Vec3::new(-100.0, -5.9, -2.0).held();
    assert_eq!(structure.off_hull(before, after, 0.4), after);
    let outside = Vec3::new(-100.0, -11.0, -9.5);
    let rising = Vec3::new(-100.0, -2.0, -9.5);
    let shell = structure.half_breadth(-100.0, -2.0, -1);
    sims::within(
        structure.off_hull(outside, rising, 0.4).z,
        -(shell + 0.4),
        NEAR,
        "out",
    );
}

#[test]
fn a_climber_with_its_body_in_her_flare_comes_out_of_it_bit_by_bit() {
    let layout = fleet_layout("steamer");
    let ladder = layout.ladders[0].clone();
    let structure = std::sync::Arc::clone(layout.structure.as_ref().expect("a structure"));
    let mut sim = sims::sim(2, Some(sinking::calm()), Some(layout.clone()));
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    let reach = deck::rules().climb_reach;
    let hold = layout.ladder_at(&ladder, -layout.freeboard + reach);
    let middle = (hold[0].x + hold[1].x) * 0.5;
    sims::swim(&mut sim, 0, Vec3::new(middle, 0.0, hold[0].y - 0.05), 0.0);
    let in_to_her = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    while !sim.state.seats[0].is_climbing() {
        assert!(sim.state.tick < 60, "it takes hold of the ladder");
        sims::step_frame(&mut sim, in_to_her, 1);
    }
    let climber = &mut sim.state.seats[0];
    let shell = structure.half_breadth(climber.pos.x, climber.pos.y, -1);
    climber.pos = climber.pos.with_z(-shell - 0.05).held();
    let mut hung = 0;
    let mut most: f64 = 0.0;
    let mut off = 0.0;
    for _ in 0..60 {
        let before = sim.state.seats[0].pos;
        sims::step_frame(&mut sim, in_to_her, 1);
        let climber = &sim.state.seats[0];
        if climber.is_climbing() && climber.pos.y < climber.climb_to.y - 1.0 {
            hung += 1;
            most = SimMath::max(most, SimMath::abs(climber.pos.z - before.z));
            let shell = structure.half_breadth(climber.pos.x, climber.pos.y, -1);
            off = -climber.pos.z - shell;
        }
    }
    assert!(hung > 5, "it hung on her side for {hung} ticks");
    assert!(most < 0.11, "put {most} m out in a tick");
    let radius = deck::rules().body_radius;
    assert!(off > radius - 0.01, "clear of her at last: {off} m off");
}

#[test]
fn a_climber_up_the_titanic_hangs_outside_her_shell() {
    // A swimmer at the after well's port ladder, pressing in to her side.
    let layout = fleet_layout("titanic");
    let rules = deck::rules();
    let ladder = layout
        .ladders
        .iter()
        .rfind(|each| {
            layout.platforms[each.platform as usize].name == "after well deck" && each.from.y < 0.0
        })
        .cloned()
        .expect("the ladder");
    let structure = std::sync::Arc::clone(layout.structure.as_ref().expect("a structure"));

    let mut sim = sims::sim(2, Some(sinking::calm()), Some(layout.clone()));
    sims::place(&mut sim, 1, Vec3::new(82.0, 0.0, 0.0), 0.0);
    let middle = ((ladder.from + ladder.to) * 0.5).held();

    // Just off it where a swimmer takes hold, a reach up her flare over the water.
    let foot = layout.ladder_at(&ladder, -layout.freeboard + rules.climb_reach);
    let outboard = foot[0].y - rules.body_radius - 0.2;
    sims::swim(&mut sim, 0, Vec3::new(middle.x, 0.0, outboard), 0.0);
    let starboard = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    let mut hung = 0;
    let mut climbed = false;
    for _ in 0..Ticks::from_seconds(rules.cold_meter + 10.0) {
        let was_climbing = sim.state.seats[0].is_climbing();
        for sim_event in sims::step_frame(&mut sim, starboard, 1) {
            climbed = climbed || sim_event.kind == EventKind::ClimbedOut;
        }

        if climbed {
            break;
        }

        let climber = &sim.state.seats[0];
        if !(was_climbing && climber.is_climbing()) {
            continue;
        }

        let feet = climber.pos;
        if feet.y < climber.climb_to.y - 1.0 {
            hung += 1;
            let shell = structure.half_breadth(feet.x, feet.y, -1);
            assert!(
                -feet.z > shell + rules.body_radius - 0.01,
                "outside her shell at {} m: {} against {}",
                SimText::fixed(feet.y, 2),
                SimText::fixed(-feet.z, 2),
                SimText::fixed(shell, 2)
            );
        }
    }

    assert!(climbed, "it climbed out");
    assert!(hung > 30, "it hung on her side on the way up");
    assert_eq!(
        deck::name_of(&layout, sim.state.seats[0].surface),
        "after well deck",
        "up the ladder"
    );
}
