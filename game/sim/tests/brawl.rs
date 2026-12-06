//! The C# feature tests of the brawl itself, one module a class, each ported from its Godot
//! tests/unit/core/test_*.gd, test for test: BraceTests, StaminaTests, ChargeTests.

mod common;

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
        assert!(
            braced.state.seats[1].pos.x - start_x < 0.2,
            "barely moved"
        );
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
            near(
                sims::sent(target).length(),
                rules.knockback,
                0.0001,
                "full",
            );
        }
    }

    #[test]
    fn brace_holds_on_a_steep_deck_and_drains() {
        let rules = matches::rules();
        let mut sim = sims::sim(1, Some(sims::tilted(0.0, rules.grip_angle_deg + 4.0)), None);
        let start = Vec3::new(-8.0, 0.0, 0.0);
        sims::place(&mut sim, 0, start, 0.0);
        let seconds = 2.0;
        step(
            &mut sim,
            brace(0, Vec2::ZERO),
            Ticks::from_seconds(seconds),
        );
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
        step(&mut sim, frame(0, Vec2::ZERO, InputFrame::BRACE), Ticks::RATE);
        let spent = sim.state.seats[0].stamina;
        assert!(
            spent < rules.stamina_max,
            "a second of bracing spent some"
        );
        let delay = Ticks::from_seconds(rules.stamina_regen_delay);
        for tick in 0..delay {
            step(&mut sim, idle(0), 1);
            assert_eq!(
                sim.state.seats[0].stamina,
                spent,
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
        assert!(
            sim.state.seats[1].bracing,
            "braced, facing the charge"
        );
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
            sims::place(
                &mut sim,
                1,
                Vec3::new(starboard.x, 0.0, starboard.y),
                -90.0,
            );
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
