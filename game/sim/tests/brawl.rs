//! The C# feature tests of the brawl itself, one module a class, each ported from its Godot
//! tests/unit/core/test_*.gd, test for test: BraceTests, StaminaTests, ChargeTests, ShoveTests
//! and SteadyTests.

use crate::common;

use common::sims;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::sim_event::SimEvent;
use sim::vec2::Vec2;

/// A seat's frame: a move and buttons, its look kept.
fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

/// A seat's frame sending nothing.
fn idle(seat: i32) -> InputFrame {
    frame(seat, Vec2::ZERO, 0)
}

/// Steps a match so many ticks with one seat's frame.
fn step(sim: &mut MatchSim, sent: InputFrame, ticks: i32) -> Vec<SimEvent> {
    sims::step_frame(sim, sent, ticks)
}

/// Steps a match so many ticks with some seats' frames.
fn step_all(sim: &mut MatchSim, sent: &[InputFrame], ticks: i32) -> Vec<SimEvent> {
    sims::step(sim, Some(&sims::frames(sent)), ticks)
}

/// Within a tolerance.
fn near(actual: f64, expected: f64, within: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual}, not {expected} within {within}"
    );
}

mod brace {
    use super::*;
    use common::matches;
    use sim::ticks::Ticks;
    use sim::vec3::Vec3;

    fn brace(seat: i32, move_: Vec2) -> InputFrame {
        frame(seat, move_, InputFrame::BRACE)
    }

    /// Seat 0 at the origin facing the bow taps a quick shove at seat 1, 0.3 m beyond its
    /// reach's start, facing a way; seat 1 sends a frame every tick. Steps through the shove's
    /// active window.
    fn quick_shove_at(target_facing_deg: f64, target_frame: InputFrame) -> MatchSim {
        let rules = matches::rules();
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            target_facing_deg,
        );
        step_all(
            &mut sim,
            &[frame(0, Vec2::ZERO, InputFrame::SHOVE), target_frame],
            1,
        );
        step(&mut sim, idle(0), Ticks::from_seconds(rules.shove_windup));
        sim
    }

    #[test]
    fn front_brace_cuts_knockback() {
        let rules = matches::rules();
        let mut open = quick_shove_at(180.0, idle(1));
        let mut braced = quick_shove_at(180.0, brace(1, Vec2::ZERO));
        assert!(
            open.state.seats[1].is_staggered(),
            "unbraced, the quick shove staggers"
        );
        let target = &braced.state.seats[1];
        assert_eq!(open.state.seats[1].last_hit_by, 0);
        assert_eq!(target.last_hit_by, 0, "the shove landed");
        near(
            sims::sent(&open.state.seats[1]).length(),
            rules.knockback,
            0.0001,
            "open",
        );
        near(
            sims::sent(target).length(),
            rules.knockback * (1.0 - rules.brace_reduction),
            0.0001,
            "braced",
        );
        assert!(!target.is_staggered(), "a front brace is not staggered");
        assert!(target.bracing, "and stays planted");

        // Across the same second, the brace barely moves while the open body slides away.
        sims::step_ticks(&mut open, Ticks::RATE);
        sims::step_ticks(&mut braced, Ticks::RATE);
        let start_x = (rules.body_radius * 2.0) + 0.3;
        assert!(braced.state.seats[1].pos.x - start_x < 0.2, "barely moved");
        assert!(
            open.state.seats[1].pos.x - start_x > 2.0,
            "the open body slid"
        );
    }

    #[test]
    fn brace_from_behind_does_nothing() {
        let rules = matches::rules();

        // Facing away from the shover, and just outside the front arc's edge: both full.
        for facing in [0.0, 180.0 - rules.brace_arc_deg - 5.0] {
            let sim = quick_shove_at(facing, brace(1, Vec2::ZERO));
            let target = &sim.state.seats[1];
            assert!(target.is_staggered(), "facing {facing}: staggered");
            assert!(!target.bracing, "facing {facing}: the brace is broken");
            near(sims::sent(target).length(), rules.knockback, 0.0001, "full");
        }
    }

    #[test]
    fn brace_holds_on_a_steep_deck_and_drains() {
        let rules = matches::rules();
        let mut sim = sims::sim(1, Some(sims::tilted(0.0, rules.grip_angle_deg + 4.0)), None);
        let start = Vec3::new(-8.0, 0.0, 0.0);
        sims::place(&mut sim, 0, start, 0.0);
        let seconds = 2.0;
        step(&mut sim, brace(0, Vec2::ZERO), Ticks::from_seconds(seconds));
        let player = &sim.state.seats[0];
        assert!(player.bracing);
        assert_eq!(player.pos, start, "held past the grip angle");
        near(
            player.stamina,
            rules.stamina_max - (rules.brace_drain * seconds),
            0.001,
            "and draining",
        );

        // Held until the bar empties, the deck takes it.
        let to_empty = (rules.stamina_max / rules.brace_drain) - seconds;
        step(
            &mut sim,
            brace(0, Vec2::ZERO),
            Ticks::from_seconds(to_empty) + 1,
        );
        let player = &sim.state.seats[0];
        assert_eq!(player.stamina, 0.0, "the bar is empty");
        assert!(!player.bracing, "the brace gives");
        step(&mut sim, brace(0, Vec2::ZERO), Ticks::RATE);
        assert!(
            sim.state.seats[0].pos.distance_to(start) > 0.1,
            "and it slides"
        );
    }

    #[test]
    fn exhausted_seat_cannot_brace() {
        let rules = matches::rules();
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        step(
            &mut sim,
            brace(0, Vec2::ZERO),
            Ticks::from_seconds(rules.stamina_max / rules.brace_drain) + 1,
        );
        assert!(sim.state.seats[0].exhausted);
        step(&mut sim, brace(0, Vec2::ZERO), Ticks::RATE);
        assert!(!sim.state.seats[0].bracing, "still held, no brace");

        // Let go and press again once some stamina is back: still nothing.
        step(&mut sim, idle(0), Ticks::RATE);
        assert!(sim.state.seats[0].stamina > 0.0);
        step(&mut sim, brace(0, Vec2::ZERO), 1);
        assert!(
            !sim.state.seats[0].bracing,
            "exhausted until the bar is full"
        );

        // A full bar ends it.
        let refill = (rules.stamina_max - sim.state.seats[0].stamina) / rules.stamina_regen;
        step(&mut sim, idle(0), Ticks::from_seconds(refill) + 1);
        assert_eq!(sim.state.seats[0].stamina, rules.stamina_max);
        assert!(!sim.state.seats[0].exhausted);
        step(&mut sim, brace(0, Vec2::ZERO), 1);
        assert!(sim.state.seats[0].bracing, "rested, it braces again");
    }

    #[test]
    fn braced_seat_cannot_move() {
        let mut sim = sims::sim(1, None, None);
        let start = Vec3::new(-4.0, 0.0, 0.0);
        sims::place(&mut sim, 0, start, 0.0);
        step(&mut sim, brace(0, Vec2::new(0.0, 1.0)), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert!(player.bracing);
        assert_eq!(player.pos, start, "rooted, whatever the stick says");
        assert_eq!(player.vel, Vec3::ZERO);

        // Walking when it plants, it stops where it stands.
        step(&mut sim, frame(0, Vec2::new(1.0, 0.0), 0), Ticks::RATE);
        step(&mut sim, brace(0, Vec2::new(1.0, 0.0)), 2);
        assert!(sim.state.seats[0].bracing);
        let planted = sim.state.seats[0].pos;
        step(&mut sim, brace(0, Vec2::new(1.0, 0.0)), Ticks::RATE);
        assert_eq!(sim.state.seats[0].vel, Vec3::ZERO, "stopped");
        assert!(
            sim.state.seats[0].pos.distance_to(planted) < 0.5,
            "within a stride of where it planted"
        );
    }
}

mod stamina {
    use super::*;
    use common::matches;
    use sim::sim_math::SimMath;
    use sim::sim_rng::SimRng;
    use sim::ticks::Ticks;
    use sim::vec3::Vec3;

    const SEED: i64 = 1701;

    #[test]
    fn regen_waits_for_the_delay() {
        let rules = matches::rules();
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        step(
            &mut sim,
            frame(0, Vec2::ZERO, InputFrame::BRACE),
            Ticks::RATE,
        );
        let spent = sim.state.seats[0].stamina;
        assert!(spent < rules.stamina_max, "a second of bracing spent some");
        let delay = Ticks::from_seconds(rules.stamina_regen_delay);
        for tick in 0..delay {
            step(&mut sim, idle(0), 1);
            assert_eq!(
                sim.state.seats[0].stamina, spent,
                "tick {tick} of the delay: nothing back"
            );
        }

        step(&mut sim, idle(0), 1);
        near(
            sim.state.seats[0].stamina,
            spent + (rules.stamina_regen * Ticks::SECONDS_PER_TICK),
            0.0001,
            "then back",
        );
        let more = Ticks::RATE / 2;
        step(&mut sim, idle(0), more);
        near(
            sim.state.seats[0].stamina,
            spent + (rules.stamina_regen * Ticks::SECONDS_PER_TICK * (more + 1) as f64),
            0.001,
            "at stamina_regen per second",
        );
    }

    #[test]
    fn stamina_stays_in_range() {
        let rules = matches::rules();
        let mut rng = SimRng::new(SEED);
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(1.0, 0.0, 0.0), 180.0);
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        let buttons = [0, InputFrame::SHOVE, InputFrame::BRACE];

        // Seeded holds of one to eight seconds — braces, charges, rests — for two minutes.
        let mut held = [0, 0];
        let mut until = [0, 0];
        for tick in 0..120 * Ticks::RATE {
            let mut row = Vec::new();
            for seat in 0..2 {
                if tick >= until[seat] {
                    held[seat] = buttons[rng.randi_range(0, buttons.len() as i32 - 1) as usize];
                    until[seat] = tick + rng.randi_range(Ticks::RATE, 8 * Ticks::RATE);
                }

                row.push(frame(seat as i32, Vec2::ZERO, held[seat]));
            }

            step_all(&mut sim, &row, 1);
            for player in &sim.state.seats {
                if player.is_out() {
                    continue;
                }

                low = SimMath::min(low, player.stamina);
                high = SimMath::max(high, player.stamina);
            }
        }

        // Both ends were reached, and neither was passed.
        assert_eq!(low, 0.0, "it ran dry, and never below");
        assert_eq!(high, rules.stamina_max, "it filled up, and never above");
    }
}

mod charge {
    use super::*;
    use common::{deck, matches};
    use sim::player_state::{PlayerAction, PlayerBody};
    use sim::sim_math::SimMath;
    use sim::ticks::Ticks;
    use sim::vec3::Vec3;

    const SHOVE: i32 = InputFrame::SHOVE;

    fn planar(vector: Vec3) -> Vec2 {
        Vec2::new(vector.x, vector.z)
    }

    fn hold(seat: i32, move_: Vec2) -> InputFrame {
        frame(seat, move_, SHOVE)
    }

    /// Seat 0 at the origin facing the bow, seat 1 within reach in front of it, facing back.
    fn duel() -> MatchSim {
        let rules = matches::rules();
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            180.0,
        );
        sim
    }

    /// Seat 0 holds shove for so many ticks from the press, then lets go for some ticks
    /// more; returns seat 0's action on each tick, from the press.
    fn held_for(sim: &mut MatchSim, ticks: i32, after: i32) -> Vec<PlayerAction> {
        let mut phases = Vec::new();
        for tick in 0..ticks + after {
            let sent = if tick < ticks {
                hold(0, Vec2::ZERO)
            } else {
                idle(0)
            };
            step(sim, sent, 1);
            phases.push(sim.state.seats[0].action);
        }

        phases
    }

    fn index_of(phases: &[PlayerAction], action: PlayerAction) -> i32 {
        phases
            .iter()
            .position(|&phase| phase == action)
            .map_or(-1, |at| at as i32)
    }

    #[test]
    fn tap_is_a_quick_shove() {
        let rules = matches::rules();
        let windup = Ticks::from_seconds(rules.shove_windup);

        // A one-tick tap, and a tap held past the windup but short of the threshold: both are
        // quick shoves, thrown at the windup's end or on release, whichever is later.
        for held in [1, Ticks::from_seconds(rules.charge_threshold) - 1] {
            let mut sim = duel();
            let fired_at = SimMath::max_i32(held, windup);

            // Stepped to the tick it lands on.
            let phases = held_for(&mut sim, held, fired_at - held + 1);
            assert_eq!(
                index_of(&phases, PlayerAction::Active),
                fired_at,
                "held {held}: thrown"
            );
            assert!(
                !phases.contains(&PlayerAction::Charge),
                "held {held}: never a charge"
            );
            let target = &sim.state.seats[1];
            assert!(target.is_staggered(), "held {held}: it landed");
            near(
                sims::sent(target).length(),
                rules.knockback,
                0.0001,
                "a quick shove's",
            );
            assert_eq!(
                sim.state.seats[0].stamina, rules.stamina_max,
                "a quick shove is free"
            );
        }
    }

    #[test]
    fn hold_past_threshold_charges() {
        let rules = matches::rules();
        let threshold = Ticks::from_seconds(rules.charge_threshold);
        let full = Ticks::from_seconds(rules.charge_full);
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        step(&mut sim, hold(0, Vec2::ZERO), threshold);
        assert_eq!(sim.state.seats[0].action, PlayerAction::Windup, "not yet");
        step(&mut sim, hold(0, Vec2::ZERO), 1);
        let player = &sim.state.seats[0];
        assert_eq!(
            player.action,
            PlayerAction::Charge,
            "past the threshold, a charge"
        );
        assert_eq!(player.charge, threshold);

        // A charging body walks slowly, and the charge tops out at full.
        step(&mut sim, hold(0, Vec2::RIGHT), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert_eq!(
            player.action,
            PlayerAction::Charge,
            "held, it stays a charge"
        );
        near(
            planar(player.vel).length(),
            rules.charge_walk,
            0.0001,
            "slow walk",
        );
        assert_eq!(player.charge, full);
    }

    #[test]
    fn charged_shove_breaks_a_brace() {
        let rules = matches::rules();
        let mut sim = duel();
        let brace = frame(1, Vec2::ZERO, InputFrame::BRACE);
        step_all(
            &mut sim,
            &[hold(0, Vec2::ZERO), brace],
            Ticks::from_seconds(rules.charge_full),
        );
        assert!(sim.state.seats[1].bracing, "braced, facing the charge");
        assert_eq!(sim.state.seats[0].action, PlayerAction::Charge);
        step(&mut sim, idle(0), 1);
        let target = &sim.state.seats[1];
        assert!(target.is_staggered(), "the brace is broken");
        assert!(!target.bracing);
        near(
            sims::sent(target).length(),
            rules.charged_knockback,
            0.0001,
            "full force",
        );

        // The shortest charge, let go the tick after it starts, sends one ninth of the way
        // from a quick shove's knockback to a full charge's — and a brace reads it like a
        // quick shove: only the whole charge breaks one.
        let threshold = Ticks::from_seconds(rules.charge_threshold);
        let full = Ticks::from_seconds(rules.charge_full);
        let short_speed = SimMath::lerp(
            rules.knockback,
            rules.charged_knockback,
            1.0 / (full - threshold) as f64,
        );
        for braced in [false, true] {
            let mut shorter = duel();
            let answer = if braced { brace } else { idle(1) };
            step_all(&mut shorter, &[hold(0, Vec2::ZERO), answer], threshold + 1);
            assert_eq!(shorter.state.seats[0].action, PlayerAction::Charge);
            step(&mut shorter, idle(0), 1);
            let nudged = &shorter.state.seats[1];
            let reduction = if braced { rules.brace_reduction } else { 0.0 };
            assert_eq!(
                nudged.is_staggered(),
                !braced,
                "braced {braced}: staggered unless braced"
            );
            near(
                sims::sent(nudged).length(),
                short_speed * (1.0 - reduction),
                0.0001,
                &format!("braced {braced}: a short charge sends less than a full one"),
            );
        }
    }

    #[test]
    fn quick_shove_cancels_a_charge() {
        let rules = matches::rules();
        let mut sim = duel();
        step_all(
            &mut sim,
            &[idle(0), hold(1, Vec2::ZERO)],
            Ticks::from_seconds(rules.charge_threshold) + 1,
        );
        assert_eq!(sim.state.seats[1].action, PlayerAction::Charge);
        step(&mut sim, hold(0, Vec2::ZERO), 1);
        step(&mut sim, idle(0), Ticks::from_seconds(rules.shove_windup));
        let charger = &sim.state.seats[1];
        assert!(
            charger.is_staggered(),
            "the quick shove lands on the charging body"
        );
        assert_eq!(charger.action, PlayerAction::Idle, "its charge is gone");
        assert_eq!(charger.charge, 0);

        // Letting go now throws nothing, and costs nothing.
        step(&mut sim, idle(1), Ticks::RATE);
        assert!(
            !sim.state.seats[0].is_staggered(),
            "no charged shove comes back"
        );
        assert_eq!(sim.state.seats[1].stamina, rules.stamina_max);
    }

    #[test]
    fn charge_costs_stamina_on_release() {
        let rules = matches::rules();
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        step(
            &mut sim,
            hold(0, Vec2::ZERO),
            Ticks::from_seconds(rules.charge_full),
        );
        assert_eq!(sim.state.seats[0].action, PlayerAction::Charge);
        assert_eq!(
            sim.state.seats[0].stamina, rules.stamina_max,
            "charging is free"
        );
        step(&mut sim, idle(0), 1);
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Active,
            "released, it is thrown"
        );
        assert_eq!(
            sim.state.seats[0].stamina,
            rules.stamina_max - rules.charge_cost,
            "and paid for"
        );

        // Short of the cost, a hold never becomes a charge: the quick shove goes at the
        // threshold, for nothing. Just spent, so none comes back while it holds.
        let mut tired = sims::sim(1, None, None);
        sims::place(&mut tired, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        tired.state.seats[0].stamina = rules.charge_cost - 1.0;
        tired.state.seats[0].stamina_wait = Ticks::from_seconds(rules.stamina_regen_delay);
        let threshold = Ticks::from_seconds(rules.charge_threshold);
        let phases = held_for(&mut tired, threshold + 1, 0);
        assert!(!phases.contains(&PlayerAction::Charge), "no charge");
        assert_eq!(index_of(&phases, PlayerAction::Active), threshold);
        assert_eq!(tired.state.seats[0].stamina, rules.charge_cost - 1.0);

        // Exhausted, the same: the cost in hand is not enough until the bar is full.
        let mut exhausted = sims::sim(1, None, None);
        sims::place(&mut exhausted, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        exhausted.state.seats[0].stamina = rules.charge_cost;
        exhausted.state.seats[0].exhausted = true;
        exhausted.state.seats[0].stamina_wait = Ticks::from_seconds(rules.stamina_regen_delay);
        let phases = held_for(&mut exhausted, threshold + 1, 0);
        assert!(
            !phases.contains(&PlayerAction::Charge),
            "exhausted, no charge"
        );
        assert_eq!(
            exhausted.state.seats[0].stamina, rules.charge_cost,
            "and nothing spent"
        );
    }

    #[test]
    fn a_landing_stagger_cancels_a_charge() {
        let rules = matches::rules();

        // Charging, it walks off the poop deck onto the main deck below: the hard landing
        // staggers it and takes the charge, so letting go throws nothing and costs nothing.
        let mut sim = sims::sim(1, None, Some(deck::layout("steamer")));
        sims::place(&mut sim, 0, Vec3::new(-16.0, 1.2, 0.0), 0.0);
        let mut charging_in_the_air = false;
        for _ in 0..3 * Ticks::RATE {
            step(&mut sim, hold(0, Vec2::RIGHT), 1);
            let player = &sim.state.seats[0];
            if player.body == PlayerBody::Airborne {
                charging_in_the_air |= player.action == PlayerAction::Charge;
            } else if player.is_staggered() {
                break;
            }
        }

        assert!(charging_in_the_air, "it went over the edge charging");
        assert!(sim.state.seats[0].is_staggered(), "and landed hard");
        step(&mut sim, hold(0, Vec2::ZERO), 1);
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Idle,
            "the stagger took the charge"
        );
        assert_eq!(sim.state.seats[0].charge, 0);
        step(&mut sim, idle(0), Ticks::RATE);
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Idle,
            "letting go throws nothing"
        );
        assert_eq!(
            sim.state.seats[0].stamina, rules.stamina_max,
            "and costs nothing"
        );
    }

    #[test]
    fn a_charged_release_bends_once_from_the_look_at_release() {
        let rules = matches::rules();
        let threshold = Ticks::from_seconds(rules.charge_threshold);
        let active = Ticks::from_seconds(rules.shove_active);
        let starboard = Vec2::new(0.0, (rules.body_radius * 2.0) + 0.3).held();

        // Seat 1 stands to starboard, in reach. Seat 0 charges looking at the bow, then, still
        // holding, looks 20° short of seat 1 — inside the autoaim cone — or keeps looking at
        // the bow, and lets go.
        for look_deg in [70.0, 0.0] {
            let mut sim = sims::sim(2, None, None);
            sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
            sims::place(&mut sim, 1, Vec3::new(starboard.x, 0.0, starboard.y), -90.0);
            step(&mut sim, hold(0, Vec2::ZERO), threshold + 1);
            assert_eq!(sim.state.seats[0].action, PlayerAction::Charge);
            let look =
                InputFrame::yaw_angle(InputFrame::quantize_yaw(SimMath::deg_to_rad(look_deg)));
            step(&mut sim, sims::frame(0, Vec2::ZERO, SHOVE, look_deg), 1);
            assert_eq!(
                sim.state.seats[0].facing, look,
                "looking {look_deg}°: charging, the look turns freely"
            );
            step(&mut sim, sims::frame(0, Vec2::ZERO, 0, look_deg), 1);
            let player = &sim.state.seats[0];
            assert_eq!(
                player.action,
                PlayerAction::Active,
                "looking {look_deg}°: let go"
            );
            assert_eq!(
                player.facing, look,
                "looking {look_deg}°: the view is never bent"
            );
            let bent = player.shove_facing;
            if look_deg == 0.0 {
                assert_eq!(bent, look, "out of the cone: straight where it looks");
            } else {
                near(
                    bent,
                    starboard.angle(),
                    0.0001,
                    "bent from the look onto seat 1",
                );
            }

            // Through the active window the look swings away; the shove stays where it went.
            let away = sims::frame(0, Vec2::ZERO, 0, -90.0);
            for _ in 0..active {
                step(&mut sim, away, 1);
                assert_eq!(
                    sim.state.seats[0].shove_facing, bent,
                    "looking {look_deg}°: bent once"
                );
            }

            assert_eq!(
                sim.state.seats[1].is_staggered(),
                look_deg != 0.0,
                "looking {look_deg}°: lands"
            );
        }
    }
}

mod shove {
    use super::*;
    use common::matches;
    use sim::player_state::PlayerAction;
    use sim::shove_resolver::{Attempt, Candidate, ShoveResolver};
    use sim::sim_math::SimMath;
    use sim::ticks::Ticks;
    use sim::vec3::Vec3;
    use std::collections::BTreeSet;
    use std::sync::Arc;

    fn shove(seat: i32, look_deg: f64) -> InputFrame {
        sims::frame(seat, Vec2::ZERO, InputFrame::SHOVE, look_deg)
    }

    /// Seat 0 at the origin facing the bow, seat 1 at a point; seat 0 shoves and the shove's
    /// active window runs out.
    fn shove_at(target_pos: Vec3) -> MatchSim {
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, target_pos, 180.0);
        step(&mut sim, shove(0, f64::NAN), 1);
        step(&mut sim, idle(0), 5);
        sim
    }

    /// Where a body stands at a gap beyond both bodies' edges, an angle off seat 0's facing
    /// (a Godot Vector3 there, held here as one holds it).
    fn at(gap: f64, angle_deg: f64) -> Vec3 {
        let rules = matches::rules();
        let along = (Vec2::from_angle(SimMath::deg_to_rad(angle_deg)).held()
            * ((rules.body_radius * 2.0) + gap))
            .held();
        Vec3::new(along.x, 0.0, along.y)
    }

    #[test]
    fn shove_goes_where_you_look() {
        // The body stands to starboard of the shover, which looks at it or away from it while
        // walking every which way: the look, not the walk, aims the shove.
        let moves = [
            Vec2::ZERO,
            Vec2::new(1.0, 0.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, -1.0),
            Vec2::new(0.0, 1.0),
        ];
        for move_ in moves {
            for look_deg in [90.0, -90.0] {
                let mut sim = sims::sim(2, None, None);
                sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
                sims::place(&mut sim, 1, at(0.2, 90.0), 0.0);
                step_all(
                    &mut sim,
                    &[
                        sims::frame(0, move_ * 0.3, InputFrame::SHOVE, look_deg),
                        idle(1),
                    ],
                    1,
                );
                step(&mut sim, sims::frame(0, move_ * 0.3, 0, look_deg), 5);
                let hit = sim.state.seats[1].is_staggered();
                assert_eq!(hit, look_deg > 0.0, "look {look_deg}, walking {move_:?}");
            }
        }
    }

    #[test]
    fn look_turns_any_amount_in_one_tick() {
        for look_deg in [179.0, -120.0, 90.0, 0.5, -179.9] {
            let mut turning = sims::sim(1, None, None);
            sims::place(&mut turning, 0, Vec3::ZERO, 0.0);
            let look = InputFrame::quantize_yaw(SimMath::deg_to_rad(look_deg));
            step(
                &mut turning,
                sims::frame(0, Vec2::new(1.0, 0.0), 0, look_deg),
                1,
            );
            assert_eq!(
                turning.state.seats[0].facing,
                InputFrame::yaw_angle(look),
                "{look_deg}° at once"
            );
        }

        // Mid-shove too: the view is free, the shove keeps the facing it started with.
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, at(0.2, 0.0), 0.0);
        step(&mut sim, shove(0, f64::NAN), 1);
        step(&mut sim, idle(0), 3);
        assert_eq!(sim.state.seats[0].action, PlayerAction::Active);
        step(&mut sim, sims::frame(0, Vec2::ZERO, 0, 180.0), 1);

        // Godot's angle_difference, written out.
        let apart = SimMath::PI - sim.state.seats[0].facing;
        let behind = apart - (SimMath::TAU * ((apart + SimMath::PI) / SimMath::TAU).floor());
        near(behind, 0.0, 0.0001, "looked behind in one tick");
        near(
            sim.state.seats[0].shove_facing,
            0.0,
            0.0001,
            "the shove stays aimed",
        );
        assert!(sim.state.seats[1].is_staggered());
    }

    #[test]
    fn would_hit_matches_the_resolved_shove() {
        let rules = Arc::new(matches::rules());
        let mut answers = BTreeSet::new();
        for look_deg in [0.0, 90.0, -150.0] {
            for off_deg in [0.0, 20.0, -29.0, 35.0, 39.0, -41.0, 60.0, 180.0] {
                for gap in [0.1, rules.shove_reach - 0.05, rules.shove_reach + 0.05] {
                    let mut sim = sims::sim(2, None, None);
                    sims::place(&mut sim, 0, Vec3::ZERO, look_deg);
                    sims::place(&mut sim, 1, at(gap, look_deg + off_deg), 0.0);
                    let snapshot = sim.snapshot();
                    let asked =
                        ShoveResolver::would_hit(&snapshot, 0, &rules, &sim.surfaces.borrow());
                    step_all(&mut sim, &[shove(0, look_deg), idle(1)], 1);
                    step(&mut sim, idle(0), 5);
                    let landed = sim.state.seats[1].is_staggered();
                    assert_eq!(asked, landed, "look {look_deg}°, {off_deg}° off, gap {gap}");
                    answers.insert(asked);
                }
            }
        }

        assert_eq!(answers.len(), 2, "both answers came up");

        // Nobody to hit: no.
        let mut alone = sims::sim(1, None, None);
        let snapshot = alone.snapshot();
        assert!(!ShoveResolver::would_hit(
            &snapshot,
            0,
            &rules,
            &alone.surfaces.borrow()
        ));
    }

    #[test]
    fn windup_active_recovery_tick_counts() {
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let mut phases = Vec::new();
        step(&mut sim, shove(0, f64::NAN), 1);
        phases.push(sim.state.seats[0].action as i32);
        for _ in 0..20 {
            step(&mut sim, idle(0), 1);
            phases.push(sim.state.seats[0].action as i32);
        }

        let count = |action: PlayerAction| phases.iter().filter(|&&p| p == action as i32).count();
        assert_eq!(count(PlayerAction::Windup), 3);
        assert_eq!(count(PlayerAction::Active), 3);
        assert_eq!(count(PlayerAction::Recovery), 8);
        assert_eq!(phases[..14], [1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3]);
        assert_eq!(phases[14], PlayerAction::Idle as i32);
    }

    #[test]
    fn hit_needs_reach_and_cone() {
        let reach = matches::rules().shove_reach;
        let hit = |pos: Vec3| shove_at(pos).state.seats[1].is_staggered();
        assert!(hit(at(reach - 0.1, 0.0)), "in reach");
        assert!(!hit(at(reach + 0.1, 0.0)), "too far");
        assert!(hit(at(0.3, 35.0)), "inside the cone");
        assert!(!hit(at(0.3, 50.0)), "outside the cone");
        assert!(!hit(at(0.3, 180.0)), "behind");
    }

    #[test]
    fn knockback_follows_shove_direction() {
        let rules = matches::rules();

        // 35° off the shover's facing: outside autoaim, inside the cone, so the facing the
        // shove started with — not the line between the bodies — is where it sends.
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, at(0.3, 35.0), 180.0);
        step(&mut sim, shove(0, f64::NAN), 3);
        assert!(
            !sim.state.seats[1].is_staggered(),
            "nothing lands during the windup"
        );
        step(&mut sim, idle(0), 1);
        let target = &sim.state.seats[1];
        assert!(target.is_staggered());
        assert_eq!(target.last_hit_by, 0);
        let sent = sims::sent(target);
        near(sent.length(), rules.knockback, 0.0001, "knockback");
        near(sent.angle(), 0.0, 0.0001, "along the shover's facing");
        near(
            sims::sent(&sim.state.seats[0]).x,
            -rules.recoil,
            0.0001,
            "the shover rocks back",
        );

        // A body that is still staggered when the shove lands takes more.
        let mut combo = sims::sim(2, None, None);
        sims::place(&mut combo, 0, Vec3::ZERO, 0.0);
        sims::place(&mut combo, 1, at(0.3, 0.0), 180.0);
        combo.state.seats[1].stagger_ticks = 20;
        step(&mut combo, shove(0, f64::NAN), 1);
        step(&mut combo, idle(0), 3);
        near(
            sims::sent(&combo.state.seats[1]).length(),
            rules.knockback * rules.restagger_mult,
            0.0001,
            "restaggered",
        );
    }

    #[test]
    fn simultaneous_shoves_both_land() {
        let rules = matches::rules();
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::new(-0.6, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(0.6, 0.0, 0.0), 180.0);
        step_all(&mut sim, &[shove(0, f64::NAN), shove(1, f64::NAN)], 1);
        step_all(&mut sim, &[idle(0), idle(1)], 3);
        let west = &sim.state.seats[0];
        let east = &sim.state.seats[1];
        assert!(west.is_staggered() && east.is_staggered(), "both land");
        assert_eq!(west.last_hit_by, 1);
        assert_eq!(east.last_hit_by, 0);
        assert_eq!(
            [west.shoves, east.shoves],
            [1, 1],
            "each counts the shove it landed"
        );
        near(
            sims::sent(west).x,
            -(rules.knockback + rules.recoil),
            0.0001,
            "west",
        );
        near(
            sims::sent(east).x,
            rules.knockback + rules.recoil,
            0.0001,
            "east",
        );
    }

    #[test]
    fn staggered_seat_cannot_shove() {
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, at(0.3, 0.0), 180.0);
        sim.state.seats[0].stagger_ticks = 6;
        step(&mut sim, shove(0, f64::NAN), 1);
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Idle,
            "the press is ignored"
        );
        step(&mut sim, shove(0, f64::NAN), 10);
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Idle,
            "and holding is no press"
        );
        assert!(!sim.state.seats[1].is_staggered());

        // Shoved mid-windup, the shove is lost.
        let mut duel = sims::sim(2, None, None);
        sims::place(&mut duel, 0, Vec3::ZERO, 0.0);
        sims::place(&mut duel, 1, at(0.3, 0.0), 180.0);
        step_all(&mut duel, &[shove(1, f64::NAN)], 1);
        step_all(&mut duel, &[shove(0, f64::NAN), idle(1)], 3);
        assert!(duel.state.seats[0].is_staggered());
        assert_eq!(duel.state.seats[0].action, PlayerAction::Idle);
        step(&mut duel, idle(0), 3);
        assert!(
            !duel.state.seats[1].is_staggered(),
            "the cancelled shove never lands"
        );
    }

    #[test]
    fn resolver_reads_candidates_not_live_seats() {
        let rules = matches::rules();
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 180.0);
        let attempts = vec![Attempt::new(
            0,
            Vec3::ZERO,
            rules.body_radius,
            Vec2::new(1.0, 0.0),
        )];

        // Seat 1 is 10 m away in the sim; the candidate says where it was — in reach.
        let rewound = Candidate::new(1, at(0.2, 0.0), rules.body_radius, rules.body_height);
        let hits = ShoveResolver::resolve(
            &attempts,
            &[rewound],
            rules.shove_reach,
            rules.shove_cone_deg,
            &sim.surfaces.borrow(),
            rules.step_height,
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].shover, 0);
        assert_eq!(hits[0].target, 1);
        assert_eq!(hits[0].direction, Vec2::new(1.0, 0.0));

        // And the other way round: a live seat in reach that is not a candidate is not hit.
        sims::place(&mut sim, 1, at(0.2, 0.0), 180.0);
        let elsewhere = Candidate::new(
            1,
            Vec3::new(10.0, 0.0, 0.0),
            rules.body_radius,
            rules.body_height,
        );
        let hits = ShoveResolver::resolve(
            &attempts,
            &[elsewhere],
            rules.shove_reach,
            rules.shove_cone_deg,
            &sim.surfaces.borrow(),
            rules.step_height,
        );
        assert!(hits.is_empty());
    }

    /// Seat 0 shoves seat 1, standing in its reach facing it and winding up a shove of its
    /// own, last staggered so many seconds ago and last hit so many seconds ago (by default
    /// then). Returns the sim once seat 0's shove landed.
    fn shoved_again(since: f64, hit: f64) -> MatchSim {
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, at(0.3, 0.0), 180.0);
        sims::step_ticks(&mut sim, 2 * Ticks::RATE);
        let tick = sim.state.tick;
        let cornered = &mut sim.state.seats[1];
        cornered.last_hit_by = 0;
        cornered.staggered_at = tick - Ticks::from_seconds(since);
        cornered.last_hit_at = tick - Ticks::from_seconds(if hit.is_nan() { since } else { hit });
        step(&mut sim, shove(0, f64::NAN), 1);
        step_all(&mut sim, &[idle(0), shove(1, f64::NAN)], 1);
        step_all(&mut sim, &[idle(0), idle(1)], 2);
        sim
    }

    /// A body shoved again soon after its stagger has run out is pushed, not staggered
    /// (#776); once stagger_guard has passed, a shove staggers again.
    #[test]
    fn a_shove_soon_after_a_stagger_pushes_but_does_not_stagger() {
        let rules = matches::rules();
        let mut guarded = shoved_again(rules.stagger + 0.1, f64::NAN);
        let cornered = &guarded.state.seats[1];
        assert!(
            sims::sent(cornered).length() > 0.0,
            "the shove still pushes it"
        );
        assert!(!cornered.is_staggered(), "but it keeps its feet");
        assert_ne!(
            cornered.action,
            PlayerAction::Idle,
            "and its own shove comes on"
        );
        step_all(&mut guarded, &[idle(0), idle(1)], 6);
        assert_eq!(
            guarded.state.seats[0].last_hit_by, 1,
            "to land on the one that cornered it"
        );
        let later = shoved_again(rules.stagger_guard + 0.1, f64::NAN);
        assert!(
            later.state.seats[1].is_staggered(),
            "past stagger_guard a shove staggers"
        );
        assert_eq!(later.state.seats[1].action, PlayerAction::Idle);

        // The guard runs from the stagger, not from the pushes since.
        let pushed = shoved_again(rules.stagger_guard + 0.1, 0.5);
        assert!(
            pushed.state.seats[1].is_staggered(),
            "pushes in the guard do not renew it"
        );
    }

    /// A body never staggered has no guard to keep its feet with: the next shove staggers it.
    #[test]
    fn a_hit_that_did_not_stagger_gives_no_guard() {
        let mut fresh = sims::sim(2, None, None);
        sims::place(&mut fresh, 0, Vec3::ZERO, 0.0);
        sims::place(&mut fresh, 1, at(0.3, 0.0), 180.0);
        sims::step_ticks(&mut fresh, 2 * Ticks::RATE);
        let tick = fresh.state.tick;
        fresh.state.seats[1].last_hit_at = tick - Ticks::from_seconds(0.3);
        step(&mut fresh, shove(0, f64::NAN), 1);
        step(&mut fresh, idle(0), 3);
        assert!(
            fresh.state.seats[1].is_staggered(),
            "hit 0.3 s ago, never staggered: this shove staggers"
        );
    }
}

/// Steady (#307, #316): every shove a seat that took it takes sends it at its kind's share of
/// the knockback, before a brace takes its own share off. A crate, a falling funnel and a body
/// bowling it over send it as they send anyone.
mod steady {
    use super::*;
    use common::{bots, deck, matches};
    use sim::sim_event::EventKind;
    use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
    use sim::ticks::Ticks;
    use sim::vec3::Vec3;
    use sim::{FunnelFall, ShipLayout};
    use std::sync::Arc;

    /// A match of so many seats on a layout — the flat deck when none is given — played with
    /// Steady, seat 0 with one when steady says so.
    fn sim_of(steady: bool, seats: i32, layout: Option<ShipLayout>) -> MatchSim {
        sims::kind_sim(
            matches::steady(),
            steady,
            seats,
            layout.unwrap_or_else(|| deck::layout("flat_deck")),
            None,
        )
    }

    /// Seat 1 at the origin facing the bow, and seat 0 — Steady when steady says so — within
    /// its reach in front of it, facing a way.
    fn duel(steady: bool, facing_deg: f64) -> MatchSim {
        let rules = matches::rules();
        let mut sim = sim_of(steady, 2, None);
        sims::place(&mut sim, 1, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            0,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            facing_deg,
        );
        sim
    }

    /// How fast seat 1's shove sends seat 0 in a sim — a tap, or held to a full charge when
    /// charged says so — seat 0 sending an answer every tick.
    fn sent(sim: &mut MatchSim, charged: bool, answer: InputFrame) -> f64 {
        let rules = matches::rules();
        let held = if charged {
            Ticks::from_seconds(rules.charge_full)
        } else {
            1
        };
        let then = Ticks::from_seconds(rules.shove_windup);
        step_all(
            sim,
            &[frame(1, Vec2::ZERO, InputFrame::SHOVE), answer],
            held,
        );
        step_all(sim, &[idle(1), answer], then);
        assert_eq!(sim.state.seats[0].last_hit_by, 1, "the shove landed");
        sims::sent(&sim.state.seats[0]).length()
    }

    #[test]
    fn a_steady_seat_takes_its_share_of_a_quick_shove_and_a_charged_one() {
        let rules = matches::rules();
        let kind_share = matches::steady().knockback_share;
        assert!(kind_share < 1.0, "Steady takes less than a whole shove");
        for charged in [false, true] {
            let whole = if charged {
                rules.charged_knockback
            } else {
                rules.knockback
            };
            for facing in [180.0, 0.0] {
                for steady in [false, true] {
                    let mut sim = duel(steady, facing);
                    let what = format!("charged {charged}, facing {facing}, Steady {steady}");
                    let share = if steady { kind_share } else { 1.0 };
                    let went = sent(&mut sim, charged, idle(0));
                    near(went, whole * share, 0.0001, &what);
                    assert!(sim.state.seats[0].is_staggered(), "{what}: staggered");
                }
            }
        }
    }

    #[test]
    fn a_brace_takes_its_share_off_what_steady_leaves() {
        let rules = matches::rules();
        let braced = 1.0 - rules.brace_reduction;
        for steady in [false, true] {
            let mut sim = duel(steady, 180.0);
            let went = sent(&mut sim, false, frame(0, Vec2::ZERO, InputFrame::BRACE));
            let share = if steady {
                matches::steady().knockback_share
            } else {
                1.0
            };
            near(
                went,
                rules.knockback * share * braced,
                0.0001,
                &format!("Steady {steady}"),
            );
            let target = &sim.state.seats[0];
            assert!(
                !target.is_staggered(),
                "Steady {steady}: the brace keeps its feet"
            );
            assert!(target.bracing, "Steady {steady}: and stays planted");
        }
    }

    #[test]
    fn a_crate_knocks_a_steady_seat_on_as_it_knocks_anyone() {
        let mut sent = Vec::new();
        for steady in [false, true] {
            let crates = vec![deck::crate_at(Vec3::new(0.0, 0.0, -1.0))];
            let mut sim = sim_of(steady, 1, Some(deck::crated(crates, None)));
            sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.5), 0.0);
            sim.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
            let mut hit = false;
            for _ in 0..Ticks::RATE {
                for event in sims::step_ticks(&mut sim, 1) {
                    hit = hit || event.kind == EventKind::PropHit;
                }

                if hit {
                    break;
                }
            }

            assert!(hit, "Steady {steady}: the crate runs into it");
            assert!(
                sim.state.seats[0].is_staggered(),
                "Steady {steady}: staggered"
            );
            sent.push(sims::sent(&sim.state.seats[0]));
        }

        assert!(sent[0].length() > 0.0, "knocked on");
        assert_eq!(sent[1], sent[0], "Steady or not, the same");
    }

    #[test]
    fn a_falling_funnel_knocks_a_steady_seat_down_as_it_knocks_anyone() {
        let rules = matches::rules();
        for steady in [false, true] {
            let mut sim = sim_of(steady, 1, None);
            sims::place(&mut sim, 0, Vec3::new(2.0, 0.0, 0.3), 0.0);
            let funnel = ShipFitting {
                kind: FittingKind::Funnel,
                name: "funnel".into(),
                height: 5.0,
                radius: 0.5,
                ..ShipFitting::default()
            };
            let lands = sim.state.tick + 1;
            let mut pose = (*sim.pose()).clone();
            pose.falls = vec![FunnelFall::new(
                &funnel,
                Vec2::new(1.0, 0.0),
                -60,
                -30,
                lands,
            )];
            bots::hold(&mut sim, &Arc::new(pose));
            let mut struck = false;
            for event in sims::step_ticks(&mut sim, 2) {
                struck = struck || (event.kind == EventKind::KnockedDown && event.seat == 0);
            }

            assert!(struck, "Steady {steady}: knocked down");
            let sent = sims::sent(&sim.state.seats[0]);
            let whole = Vec2::new(0.0, rules.struck_knockback);
            near(
                sent.distance_to(whole),
                0.0,
                0.0001,
                &format!("Steady {steady}: the whole"),
            );
        }
    }

    #[test]
    fn a_body_bowling_into_a_steady_seat_sends_it_on_as_it_sends_anyone() {
        let rules = matches::rules();
        let mut sent = Vec::new();
        for steady in [false, true] {
            let mut sim = sim_of(steady, 2, None);
            sims::place(
                &mut sim,
                0,
                Vec3::new(-5.0 + (rules.body_radius * 2.0) + 0.05, 0.0, 0.0),
                0.0,
            );
            sims::place(&mut sim, 1, Vec3::new(-5.0, 0.0, 0.0), 0.0);
            sim.state.seats[1].vel = Vec3::new(6.0, 0.0, 0.0);
            sim.state.seats[1].stagger_ticks = Ticks::from_seconds(rules.stagger);
            let mut bowled = false;
            for event in sims::step_ticks(&mut sim, 1) {
                bowled = bowled || (event.kind == EventKind::Bowled && event.seat == 0);
            }

            assert!(bowled, "Steady {steady}: bowled over");
            sent.push(sims::sent(&sim.state.seats[0]));
        }

        assert!(sent[0].x > 0.0, "sent on");
        assert_eq!(sent[1], sent[0], "Steady or not, the same");
    }
}
