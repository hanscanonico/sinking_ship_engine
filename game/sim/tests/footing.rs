//! The C# feature tests of footing on a tilted deck, climbing onto one and jumping off it, one
//! module a class, each ported from its Godot tests/unit/core/test_*.gd: SureFootingTests
//! (#307, #317), WetGripTests (#620), StrongArmsTests and HighJumpTests (#307, #316).

mod common;

use common::{deck, matches, sims};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

fn near(actual: f64, expected: f64, within: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual}, not {expected} within {within}"
    );
}

/// Sure footing: a seat that took it holds idle on a tilted deck up to its kind's grip angle
/// and walks a deck up to its kind's stand limit; the brace's hold stays the brawl rules'.
mod sure_footing {
    use super::*;
    use sim::faces::Up;

    // Seat 0, with Sure footing, well aft; seat 1, without, as far forward; each 2 m starboard
    // of her middle line.
    const SURE_AT: Vec3 = Vec3::new(-8.0, 0.0, 2.0);
    const BASE_AT: Vec3 = Vec3::new(8.0, 0.0, 2.0);

    /// Up the slope of a deck listing to starboard: toward port.
    const UPHILL: Vec2 = Vec2::new(0.0, -1.0);

    /// A match of two on the flat deck held at so much list, starboard down, played with Sure
    /// footing: seat 0 with one standing at SURE_AT, seat 1 without at BASE_AT.
    fn listing(heel_deg: f64) -> MatchSim {
        let sinking = sims::tilted(0.0, heel_deg);
        let mut sim = sims::kind_sim(
            matches::sure_footing(),
            true,
            2,
            deck::layout("flat_deck"),
            Some(sinking),
        );
        sims::place(&mut sim, 0, SURE_AT, 0.0);
        sims::place(&mut sim, 1, BASE_AT, 0.0);
        sim
    }

    fn both(sim: &mut MatchSim, move_: Vec2, buttons: i32, ticks: i32) {
        sims::step(
            sim,
            Some(&sims::frames(&[
                frame(0, move_, buttons),
                frame(1, move_, buttons),
            ])),
            ticks,
        );
    }

    #[test]
    fn a_sure_footed_seat_holds_idle_where_a_seat_without_it_slides() {
        let heel = matches::sure_footing().grip_angle_deg - 2.0;
        assert!(
            heel > matches::rules().grip_angle_deg,
            "past the brawl rules' grip angle"
        );
        let mut sim = listing(heel);
        both(&mut sim, Vec2::ZERO, 0, 2 * Ticks::RATE);
        let sure = &sim.state.seats[0];
        let plain = &sim.state.seats[1];
        assert_eq!(sure.pos, SURE_AT, "Sure footing: held where it stood");
        assert_eq!(sure.vel, Vec3::ZERO, "Sure footing: held where it stood");
        assert!(
            plain.pos.z > BASE_AT.z + 1.0,
            "without it: slid down to starboard"
        );
        assert_eq!(plain.body, PlayerBody::Grounded, "sliding, not falling");
    }

    #[test]
    fn a_sure_footed_seat_walks_up_a_deck_too_steep_for_a_seat_without_it() {
        let heel = matches::sure_footing().stand_limit_deg - 5.0;
        assert!(
            heel > matches::rules().stand_limit_deg,
            "past the brawl rules' stand limit"
        );
        let mut sim = listing(heel);
        both(&mut sim, UPHILL, 0, Ticks::RATE);
        let sure = &sim.state.seats[0];
        let plain = &sim.state.seats[1];
        assert!(
            sure.pos.z < SURE_AT.z - 3.0,
            "Sure footing: up the slope, toward port"
        );
        assert!(
            plain.pos.z > BASE_AT.z + 1.0,
            "without it: down the slope, however it walks"
        );
        for player in [sure, plain] {
            assert_eq!(
                player.body,
                PlayerBody::Grounded,
                "seat {} on its feet",
                player.seat
            );
        }
    }

    #[test]
    fn past_its_stand_limit_a_sure_footed_seat_slides_as_any_does_unless_braced() {
        let heel = matches::sure_footing().stand_limit_deg + 5.0;
        assert!(
            heel < matches::rules().brace_holds_to,
            "under the brace's hold"
        );
        let cases = [
            ("idle", Vec2::ZERO, 0),
            ("walking up", UPHILL, 0),
            ("braced", Vec2::ZERO, InputFrame::BRACE),
        ];
        for (what, move_, buttons) in cases {
            let mut sim = listing(heel);
            both(&mut sim, move_, buttons, Ticks::RATE / 2);
            let sure = &sim.state.seats[0];
            let plain = &sim.state.seats[1];
            assert_eq!(
                sim.state.up[0],
                Up::Deck as i32,
                "{what}: her deck the floor for both"
            );
            if buttons == InputFrame::BRACE {
                assert_eq!(sure.pos, SURE_AT, "braced: both held");
                assert_eq!(plain.pos, BASE_AT, "braced: both held");
            } else {
                assert!(
                    plain.pos.z > BASE_AT.z + 0.5,
                    "{what}: without it, down the slope"
                );
                near(sure.pos.z, plain.pos.z, 1e-5, &format!("{what}: as far"));
                near(sure.vel.x, plain.vel.x, 1e-5, &format!("{what}: as fast"));
                near(sure.vel.y, plain.vel.y, 1e-5, &format!("{what}: as fast"));
                near(sure.vel.z, plain.vel.z, 1e-5, &format!("{what}: as fast"));
            }
        }
    }
}

/// Wet grip: a body standing in water holds a tilted deck less, at its grip angle and at its
/// stand limit alike.
mod wet_grip {
    use super::*;
    use indexmap::IndexMap;
    use sim::sim_math::SimMath;

    #[test]
    fn the_rules_hold_wet_grip_within_0_to_1() {
        assert!(
            matches::rules().problems().is_empty(),
            "the shipped numbers hold"
        );
        for grip in [-0.1, 1.1] {
            let mut rules = matches::rules();
            rules.wet_grip = grip;
            assert_eq!(
                rules.problems(),
                vec!["brawl rules: wet_grip must be within 0…1".to_string()],
                "wet_grip {grip}"
            );
        }
    }

    /// How far the flat deck stands out of the sea in these matches, in metres.
    const FREEBOARD: f64 = 0.4;
    const START_X: f64 = -8.0;

    /// A match of one seat on the flat deck standing FREEBOARD out of the sea, heeled so far
    /// and sunk by as much again as sunk, the seat with Sure footing when sure says so.
    fn sim_of(heel_deg: f64, sunk: f64, sure: bool) -> MatchSim {
        let sinking = sims::scenario_of(&[[0.0, FREEBOARD + sunk, 0.0, heel_deg]], 0.0);
        sims::kind_sim(
            matches::sure_footing(),
            sure,
            1,
            sims::low_deck(FREEBOARD),
            Some(sinking),
        )
    }

    /// Where on the deck at x START_X the sea stands so deep over it under a sim's pose, to a
    /// centimetre; fails the test when nowhere does.
    fn spot(sim: &MatchSim, depth: f64) -> Vec3 {
        let layout = sims::low_deck(FREEBOARD);
        let deck = &layout.platforms[0];
        let radius = matches::rules().body_radius;
        let pose = sim.pose();
        let mut best = Vec3::INF;
        let mut off = f64::INFINITY;
        let mut z = deck.area.position.y + radius;
        while z < deck.area.end().y - radius {
            let at = Vec3::new(START_X, deck.height, z).held();
            let over = pose.water_height(at) - deck.height;
            if SimMath::abs(over - depth) < off {
                off = SimMath::abs(over - depth);
                best = at;
            }

            z += 0.01;
        }

        assert!(
            off < 0.01,
            "the sea stands {depth} m deep somewhere on the deck"
        );
        best
    }

    /// Seat 0 of a sim placed at a point and left idle a second: how far it went.
    fn idle(sim: &mut MatchSim, at: Vec3) -> f64 {
        sims::place(sim, 0, at, 0.0);
        sims::step_frame(sim, frame(0, Vec2::ZERO, 0), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "on its feet");
        player.pos.distance_to(at)
    }

    #[test]
    fn a_body_holds_a_deck_dry_that_it_slides_on_in_water() {
        let heel = 12.0;
        assert!(
            heel < matches::rules().grip_angle_deg,
            "under the dry grip angle"
        );
        let mut dry = sim_of(heel, -1.0, false);
        assert_eq!(
            idle(&mut dry, Vec3::new(START_X, 0.0, 0.0)),
            0.0,
            "dry, it holds"
        );
        let mut wet = sim_of(heel, 0.0, false);
        let at = spot(&wet, 0.1);
        assert!(idle(&mut wet, at) > 0.01, "0.1 m deep, it slides");
    }

    /// Past the wet stand limit a walker uphill only slides into the corner: at 21° a body
    /// walks up out of a film of water but not out of water 0.25 m deep.
    #[test]
    fn deeper_water_lowers_the_slope_a_body_holds_at() {
        let rules = matches::rules();
        assert!(
            rules.wet_angle(rules.grip_angle_deg, 0.1)
                > rules.wet_angle(rules.grip_angle_deg, 0.25)
        );
        let heel = 21.0;
        assert!(
            heel < rules.wet_angle(rules.stand_limit_deg, 0.05),
            "a film holds it"
        );
        assert!(
            heel > rules.wet_angle(rules.stand_limit_deg, 0.25),
            "0.25 m deep does not"
        );
        let mut climbed = IndexMap::new();
        for depth in [0.05, 0.25] {
            let mut sim = sim_of(heel, 0.0, false);
            let at = spot(&sim, depth);
            sims::place(&mut sim, 0, at, 0.0);
            let gravity = sim.pose().ship_gravity(rules.gravity);
            let uphill = (-Vec2::new(gravity.x, gravity.z).held().normalized()).held();
            sims::step_frame(&mut sim, frame(0, uphill, 0), 5);
            let player = &sim.state.seats[0];
            assert_eq!(
                player.body,
                PlayerBody::Grounded,
                "{depth} m deep: on its feet"
            );
            let moved = (player.pos - at).held();
            climbed.insert(depth.to_bits(), Vec2::new(moved.x, moved.z).dot(uphill));
        }

        assert!(
            climbed[&0.05f64.to_bits()] > 0.0,
            "it walks up out of a film of water"
        );
        assert!(
            climbed[&0.25f64.to_bits()] < 0.0,
            "it slides down in water 0.25 m deep"
        );
    }

    #[test]
    fn sure_footing_still_holds_steeper_in_the_same_water() {
        let heel = 12.5;
        for sure in [false, true] {
            let mut sim = sim_of(heel, 0.0, sure);
            let at = spot(&sim, 0.1);
            let went = idle(&mut sim, at);
            if sure {
                assert_eq!(went, 0.0, "with Sure footing it holds 0.1 m deep");
            } else {
                assert!(went > 0.01, "without, it slides there");
            }
        }
    }
}

/// Strong arms (#307, #316): a seat that took it climbs out of the sea onto a ledge as high as
/// its kind's reach and up a ladder at its kind's times their pace. The climb's least time and
/// the cold a climber knocked back in loses stay the brawl rules'.
mod strong_arms {
    use super::*;
    use sim::ship_ladder::ShipLadder;
    use sim::sim_event::EventKind;

    const TOWARD_PORT: Vec2 = Vec2::new(0.0, -1.0);

    /// Just past the flat deck's starboard edge, outside its hull.
    const OUTSIDE_Z: f64 = 4.6;

    /// Where along the flat deck seat 0 swims, and the boarding ladder hangs when it has one.
    const ALONG: f64 = -8.0;

    /// A match of two on the flat deck standing so far out of the sea — a boarding ladder down
    /// its starboard side at ALONG when ladder says so — played with Strong arms: seat 0 afloat
    /// just outside that side, with them when strong says so, and seat 1 standing well clear.
    fn beside(freeboard: f64, strong: bool, ladder: bool) -> MatchSim {
        let mut layout = sims::low_deck(freeboard);
        if ladder {
            let edge = layout.platforms[0].area.end().y;
            layout.ladders = vec![ShipLadder {
                platform: 0,
                from: Vec2::new(ALONG - 1.0, edge),
                to: Vec2::new(ALONG + 1.0, edge),
            }];
        }

        let mut sim = sims::kind_sim(matches::strong_arms(), strong, 2, layout, None);
        sims::place(&mut sim, 1, Vec3::new(-12.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(ALONG, 0.0, OUTSIDE_Z), 0.0);
        sim
    }

    /// The tick seat 0 of a sim climbs out on, pressing toward the deck for up to so many
    /// ticks; -1 if it never does.
    fn climbed_out(sim: &mut MatchSim, ticks: i32) -> i32 {
        for _ in 0..ticks {
            for event in sims::step_frame(sim, frame(0, TOWARD_PORT, 0), 1) {
                if event.kind == EventKind::ClimbedOut && event.seat == 0 {
                    return event.tick;
                }
            }
        }

        -1
    }

    /// A seat with Strong arms climbs onto a deck edge a hair under its kind's reach out of
    /// the sea, and not onto one a little higher; without them, an edge a hair under the brawl
    /// rules' reach is in reach, and one a hair under Strong arms' is not.
    #[test]
    fn a_strong_arms_seat_climbs_onto_a_ledge_as_high_as_its_reach() {
        let reach = matches::strong_arms().climb_reach;
        let theirs = matches::rules().climb_reach;
        assert!(
            reach > theirs,
            "Strong arms reach higher than the brawl rules"
        );

        // How high the edge stands, whether the swimmer has Strong arms, and whether it climbs.
        let cases = [
            (theirs - 0.05, false, true),
            (reach - 0.01, false, false),
            (reach - 0.01, true, true),
            (reach + 0.05, true, false),
        ];
        for (edge, strong, climbs) in cases {
            let mut sim = beside(edge, strong, false);
            let out = climbed_out(&mut sim, 3 * Ticks::RATE);
            let swimmer = &sim.state.seats[0];
            let what = format!("a {edge} m edge, Strong arms {strong}");
            if climbs {
                assert!(out > -1, "{what}: up onto the deck");
                assert_eq!(swimmer.body, PlayerBody::Grounded, "{what}");
                assert_eq!(swimmer.pos.y, 0.0, "{what}");
            } else {
                assert_eq!(out, -1, "{what}: out of reach");
                assert_eq!(
                    swimmer.body,
                    PlayerBody::Swimming,
                    "{what}: still in the sea"
                );
            }
        }
    }

    /// Up a ladder 3 m out of the sea a climb takes the rise over the climber's pace.
    #[test]
    fn a_strong_arms_seat_climbs_a_ladder_at_its_kinds_pace() {
        let rules = matches::rules();
        let pace = matches::strong_arms().ladder_speed_mult;
        let mut took = Vec::new();
        for strong in [false, true] {
            let mut sim = beside(3.0, strong, true);
            let speed = rules.ladder_speed * if strong { pace } else { 1.0 };
            took.push(climbed_out(&mut sim, 3 * Ticks::RATE));
            assert_eq!(
                *took.last().unwrap(),
                Ticks::from_seconds(3.0 / speed),
                "Strong arms {strong}"
            );
            assert_eq!(
                sim.state.seats[0].body,
                PlayerBody::Grounded,
                "Strong arms {strong}"
            );
        }

        assert!(took[1] < took[0], "faster with Strong arms");
    }

    /// Onto a ledge 0.4 m out of the sea, Strong arms climbs no quicker than anyone; and a
    /// shove landing on a climber with them knocks it back in colder by climb_penalty.
    #[test]
    fn the_climbs_least_time_and_the_cost_of_being_knocked_back_in_stay_the_same() {
        let rules = matches::rules();
        let least = Ticks::from_seconds(rules.climb_time);
        for strong in [false, true] {
            let mut sim = beside(0.4, strong, false);
            assert_eq!(
                climbed_out(&mut sim, 3 * Ticks::RATE),
                least,
                "Strong arms {strong}"
            );
            let mut shoved = beside(0.4, strong, false);
            sims::place(&mut shoved, 1, Vec3::new(ALONG, 0.0, OUTSIDE_Z - 1.2), 90.0);
            let climb = frame(0, TOWARD_PORT, 0);
            let press = sims::frames(&[climb, frame(1, Vec2::ZERO, 0)]);
            sims::step(&mut shoved, Some(&press), 4);
            assert!(
                shoved.state.seats[0].is_climbing(),
                "Strong arms {strong}: it started up"
            );
            let cold = shoved.state.seats[0].cold;
            let shove = frame(1, Vec2::ZERO, InputFrame::SHOVE);
            sims::step(&mut shoved, Some(&sims::frames(&[climb, shove])), 1);
            let mut knocked = false;
            for _ in 0..least {
                for event in sims::step(&mut shoved, Some(&press), 1) {
                    knocked = knocked || event.kind == EventKind::KnockedBackIn;
                }

                if knocked {
                    break;
                }
            }

            assert!(knocked, "Strong arms {strong}: knocked back in");
            let lost = cold - shoved.state.seats[0].cold;
            near(
                lost,
                rules.climb_penalty,
                0.0001,
                &format!("Strong arms {strong}: its cost"),
            );
        }
    }
}

/// High jump (#307, #316): a seat that took it jumps as high as its kind says, at the stamina
/// any jump costs. A railing holds back a body in the air only while its feet are under the
/// rail's top, so a high jumper running at one clears it, and a shove landing on one in
/// mid-air carries it over; a jumper without it is caught by the same rail.
mod high_jump {
    use super::*;
    use sim::sim_event::EventKind;
    use sim::sim_math::SimMath;

    /// Longer than any jump, or a fall from one into the sea, is in the air.
    const FLIGHT_LIMIT: i32 = 3 * Ticks::RATE;

    /// Where seat 0 jumps from, along the flat deck: well aft of the gap in its railings.
    const ALONG: f64 = -8.0;

    /// The ticks from a jump's press to a shove's press that lands on the jumper a windup
    /// later, at about a high jump's apex.
    const SHOVE_AFTER: i32 = 8;

    /// A match of so many seats on the flat deck played with High jump, seat 0 with one when
    /// high says so.
    fn sim_of(seats: i32, high: bool) -> MatchSim {
        sims::kind_sim(
            matches::high_jump(),
            high,
            seats,
            deck::layout("flat_deck"),
            None,
        )
    }

    /// Steps a sim, seat 0 sending a frame, until it is out of the air.
    fn land(sim: &mut MatchSim, sent: InputFrame) {
        let mut flown = 0;
        while sim.state.seats[0].body == PlayerBody::Airborne && flown < FLIGHT_LIMIT {
            sims::step_frame(sim, sent, 1);
            flown += 1;
        }
    }

    fn edge() -> f64 {
        deck::layout("flat_deck").platforms[0].area.end().y
    }

    #[test]
    fn a_high_jump_rises_to_its_kinds_height_at_the_stamina_any_jump_costs() {
        let rules = matches::rules();
        for high in [false, true] {
            let mut sim = sim_of(1, high);
            sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
            sims::step_frame(&mut sim, frame(0, Vec2::ZERO, InputFrame::JUMP), 1);
            let spent = rules.stamina_max - sim.state.seats[0].stamina;
            near(
                spent,
                rules.jump_cost,
                0.0001,
                &format!("high {high}: a jump's cost"),
            );
            let mut apex = sim.state.seats[0].pos.y;
            while sim.state.seats[0].body == PlayerBody::Airborne {
                sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 1);
                apex = SimMath::max(apex, sim.state.seats[0].pos.y);
            }

            let height = if high {
                matches::high_jump().jump_height
            } else {
                rules.jump_height
            };
            near(apex, height, 0.02, &format!("high {high}: its height"));
            assert_eq!(
                apex > rules.railing_height,
                high,
                "high {high}: over a railing's top"
            );
            let jumper = &sim.state.seats[0];
            assert_eq!(jumper.body, PlayerBody::Grounded, "high {high}: down again");
            assert_eq!(jumper.pos.y, 0.0, "high {high}: down again");
        }
    }

    #[test]
    fn a_high_jumper_clears_a_railing_a_jumper_without_it_is_caught() {
        let edge = edge();
        for high in [false, true] {
            let mut sim = sim_of(1, high);
            sims::place(&mut sim, 0, Vec3::new(ALONG, 0.0, edge - 2.0), 90.0);
            let run = frame(0, Vec2::new(0.0, 1.0), 0);
            sims::step_frame(&mut sim, run, 4);
            sims::step_frame(&mut sim, frame(0, Vec2::new(0.0, 1.0), InputFrame::JUMP), 1);
            land(&mut sim, run);
            let jumper = &sim.state.seats[0];
            if high {
                assert_eq!(
                    jumper.body,
                    PlayerBody::Swimming,
                    "with High jump: over the rail, into the sea"
                );
                assert!(jumper.pos.z > edge, "outside the rail");
            } else {
                assert_eq!(jumper.body, PlayerBody::Grounded, "without: back on deck");
                assert!(jumper.pos.z < edge, "inside the rail");
            }
        }
    }

    #[test]
    fn a_mid_air_shove_carries_a_high_jumper_over_a_railing() {
        let rules = matches::rules();
        let edge = edge();
        let at = Vec3::new(ALONG, 0.0, edge - rules.body_radius - 0.05).held();
        for high in [false, true] {
            let mut sim = sim_of(2, high);
            sims::place(&mut sim, 0, at, 0.0);
            sims::place(
                &mut sim,
                1,
                (at - Vec3::new(0.85, 0.0, 0.85).held()).held(),
                45.0,
            );
            sims::step_frame(&mut sim, frame(0, Vec2::ZERO, InputFrame::JUMP), 1);
            sims::step_ticks(&mut sim, SHOVE_AFTER - 1);
            sims::step(
                &mut sim,
                Some(&sims::frames(&[frame(1, Vec2::ZERO, InputFrame::SHOVE)])),
                1,
            );
            let mut feet = f64::NAN;
            for _ in 0..Ticks::RATE {
                let rest = sims::frames(&[frame(1, Vec2::ZERO, 0)]);
                for event in sims::step(&mut sim, Some(&rest), 1) {
                    if event.kind == EventKind::ShoveLanded && event.target == 0 {
                        feet = sim.state.seats[0].pos.y;
                    }
                }

                if !feet.is_nan() {
                    break;
                }
            }

            assert!(!feet.is_nan(), "high {high}: the shove landed");
            let jumper = &sim.state.seats[0];
            assert_eq!(jumper.body, PlayerBody::Airborne, "high {high}: in mid-air");
            let into = sims::sent(jumper).dot(Vec2::new(0.0, 1.0));
            assert!(
                (0.0..=rules.vault_speed).contains(&into),
                "high {high}: slower than a vault ({into})"
            );
            assert_eq!(
                feet > rules.railing_height,
                high,
                "high {high}: over the rail's top"
            );
            land(&mut sim, frame(0, Vec2::ZERO, 0));
            let jumper = &sim.state.seats[0];
            if high {
                assert_eq!(
                    jumper.body,
                    PlayerBody::Swimming,
                    "with High jump: carried over, into the sea"
                );
                assert!(jumper.pos.z > edge, "outside the rail");
            } else {
                assert_eq!(
                    jumper.body,
                    PlayerBody::Grounded,
                    "without: caught, down on deck"
                );
                assert!(jumper.pos.z < edge, "inside the rail");
            }
        }
    }
}
