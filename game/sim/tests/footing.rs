//! The C# feature tests of footing on a tilted deck, one module a class, each ported from its
//! Godot tests/unit/core/test_*.gd: SureFootingTests (#307, #317) and WetGripTests (#620).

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
