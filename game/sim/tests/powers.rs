//! The passive powers of ADR 0109 and 0341; every copy adds the whole of what one gives.

use crate::common;

use std::sync::Arc;

use common::{deck, matches, sims};
use sim::bonus_kind::BonusKind;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::seat_rules::SeatRules;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::ShipLayout;

const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;
const GRAB: i32 = InputFrame::GRAB;

fn sprint() -> Arc<BonusKind> {
    matches::bonus_kind_named("sprint")
}

fn slide_tackle() -> Arc<BonusKind> {
    matches::bonus_kind_named("slide_tackle")
}

fn brace_kick() -> Arc<BonusKind> {
    matches::bonus_kind_named("brace_kick")
}

fn undertow() -> Arc<BonusKind> {
    matches::bonus_kind_named("undertow")
}

fn heavy_hands() -> Arc<BonusKind> {
    matches::bonus_kind_named("heavy_hands")
}

fn finder() -> Arc<BonusKind> {
    matches::bonus_kind_named("finder")
}

fn tireless() -> Arc<BonusKind> {
    matches::bonus_kind_named("tireless")
}

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    frame(seat, Vec2::ZERO, 0)
}

/// Seat 0 holds the listed kinds by index (a kind twice for two); calm unless a sinking given.
fn powered(
    kinds: Vec<Arc<BonusKind>>,
    held: Vec<i32>,
    seats: i32,
    layout: Option<ShipLayout>,
    sinking: Option<sim::SinkScenario>,
) -> MatchSim {
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds));
    let mut made = sims::bonus_sim(
        Some(rules),
        seats,
        Some(layout.unwrap_or_else(|| deck::layout("flat_deck"))),
        sinking,
    );
    made.state.seats[0].bonuses = held;
    made
}

/// Or of the one it holds while frozen.
fn speed(sim: &MatchSim, seat: usize) -> f64 {
    sims::sent(&sim.state.seats[seat]).length()
}

fn near(actual: f64, expected: f64, within: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual}, not {expected} within {within}"
    );
}

fn step2(sim: &mut MatchSim, first: InputFrame, second: InputFrame, ticks: i32) -> Vec<SimEvent> {
    sims::step(sim, Some(&sims::frames(&[first, second])), ticks)
}

/// A unit vector in the deck plane.
fn uphill(sim: &MatchSim) -> Vec2 {
    let gravity = sim.pose().ship_gravity(sim.config.rules.gravity);
    -Vec2::new(gravity.x, gravity.z).normalized()
}

mod the_data {
    use super::*;

    #[test]
    fn the_powers_load_play_and_come_as_often_as_the_rest() {
        let rules = Arc::new(matches::rules());
        for kind in [
            sprint(),
            slide_tackle(),
            brace_kick(),
            undertow(),
            heavy_hands(),
            finder(),
            tireless(),
        ] {
            assert!(kind.sets_a_rule(), "{}: sets a rule", kind.title);
            assert!(
                kind.problems(Some(&rules)).is_empty(),
                "{}: {:?}",
                kind.title,
                kind.problems(Some(&rules))
            );
        }

        let shipped = sim::data::rules_loaders::RulesLoaders::read_bonus_rules(
            &common::flooding::file("rules/bonuses.json"),
            "rules/bonuses.json",
            Some(&sim::data::data_files::DataFiles::new(matches::root())),
        )
        .unwrap();
        assert_eq!(shipped.kinds.len(), 12, "five kinds and seven powers");
        assert!(shipped.odds.iter().all(|&odd| odd == 1.0), "all as likely");
        assert!(shipped.problems(Some(&rules)).is_empty());
    }

    #[test]
    fn a_power_moving_the_wrong_way_is_refused() {
        let rules = Arc::new(matches::rules());
        let slower = BonusKind {
            pace_mult: 0.8,
            ..(*sprint()).clone()
        };
        assert!(!slower.problems(Some(&rules)).is_empty(), "a slower pace");
        let tackle_from_rest = BonusKind {
            tackle_from: 0.0,
            ..(*slide_tackle()).clone()
        };
        assert!(!tackle_from_rest.problems(Some(&rules)).is_empty());
        let softer = BonusKind {
            shove_mult: 0.5,
            ..(*heavy_hands()).clone()
        };
        assert!(!softer.problems(Some(&rules)).is_empty(), "a softer shove");
        let weaker = BonusKind {
            kick_mult: 0.9,
            ..(*brace_kick()).clone()
        };
        assert!(!weaker.problems(Some(&rules)).is_empty(), "a weaker kick");
        let sooner_spent = BonusKind {
            stamina_mult: 0.5,
            ..(*tireless()).clone()
        };
        assert!(!sooner_spent.problems(Some(&rules)).is_empty());
    }

    #[test]
    fn every_copy_adds_the_whole_of_what_one_gives() {
        let rules = Arc::new(matches::rules());
        let three = |kind: Arc<BonusKind>| SeatRules::of(&rules, None, Some(&vec![kind; 3][..]));
        near(
            three(sprint()).pace,
            1.0 + (3.0 * 0.35),
            1e-9,
            "three sprints",
        );
        near(
            three(sprint()).vault_speed,
            rules.vault_speed + (rules.walk_speed * 3.0 * 0.35),
            1e-9,
            "a sprinter's own run never vaults it",
        );
        near(three(slide_tackle()).tackle_share, 2.25, 1e-9, "tackles");
        near(
            three(slide_tackle()).tackle_from,
            6.0,
            1e-9,
            "from one speed",
        );
        near(three(brace_kick()).kick, 1.0 + (3.0 * 0.8), 1e-9, "kicks");
        near(three(undertow()).undertow, 4.5, 1e-9, "undertows");
        near(
            three(undertow()).swim_pace,
            1.0 + (3.0 * 0.35),
            1e-9,
            "swims",
        );
        near(three(undertow()).pace, 1.0, 1e-9, "walks as before");
        let heavy = three(heavy_hands());
        near(heavy.shove_mult, 1.75, 1e-9, "heavy shoves");
        near(heavy.shove_stagger, 0.75, 1e-9, "heavy staggers");
        assert_eq!(heavy.knocks_loose, 3);
        assert_eq!(three(finder()).finds, 3);
        near(three(tireless()).stamina, 2.5, 1e-9, "bars");
        let plain = SeatRules::of(&rules, None, None);
        assert_eq!(plain.pace, 1.0);
        assert_eq!(plain.stamina, 1.0);
        assert_eq!(plain.vault_speed, rules.vault_speed);
        assert!(!plain.tackles());
    }
}

mod sprint {
    use super::*;

    /// Its speed each tick over a second's walk from rest.
    fn walked(held: Vec<i32>) -> Vec<f64> {
        let mut sim = powered(vec![sprint()], held, 1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, 0.0), 0.0);
        (0..Ticks::RATE)
            .map(|_| {
                sims::step_frame(&mut sim, frame(0, Vec2::RIGHT, 0), 1);
                speed(&sim, 0)
            })
            .collect()
    }

    #[test]
    fn a_sprinter_walks_faster_and_reaches_its_pace_as_soon() {
        let rules = matches::rules();
        let plain = walked(vec![]);
        let one = walked(vec![0]);
        let two = walked(vec![0, 0]);
        near(*plain.last().unwrap(), rules.walk_speed, 1e-9, "plain");
        near(*one.last().unwrap(), rules.walk_speed * 1.35, 1e-9, "one");
        near(*two.last().unwrap(), rules.walk_speed * 1.7, 1e-9, "two");
        let top = |speeds: &[f64]| {
            let last = *speeds.last().unwrap();
            speeds
                .iter()
                .position(|&s| (s - last).abs() < 1e-9)
                .unwrap()
        };
        assert_eq!(
            top(&one),
            top(&plain),
            "as soon at its pace: the same turning"
        );
        assert_eq!(top(&two), top(&plain));
    }

    #[test]
    fn a_sprinter_swims_faster() {
        let rules = matches::rules();
        let swum = |held: Vec<i32>| {
            let mut sim = powered(vec![sprint()], held, 1, Some(sims::low_deck(0.5)), None);
            sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 8.0), 90.0);
            sims::step_frame(&mut sim, frame(0, Vec2::new(0.0, 1.0), 0), Ticks::RATE);
            assert_eq!(sim.state.seats[0].body, PlayerBody::Swimming);
            speed(&sim, 0)
        };
        near(swum(vec![]), rules.swim_speed, 1e-6, "plain");
        near(swum(vec![0]), rules.swim_speed * 1.35, 1e-6, "sprinting");
    }

    /// A scramble (ADR 0106) is a climb on hands and feet, not a walk.
    #[test]
    fn a_sprinter_scrambles_at_the_scrambles_pace() {
        let climbed = |held: Vec<i32>| {
            let mut sim = powered(vec![sprint()], held, 1, None, Some(sims::tilted(0.0, 45.0)));
            sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
            let up = uphill(&sim);
            sims::step_frame(&mut sim, frame(0, up, GRAB), Ticks::RATE / 4);
            let from = sim.state.seats[0].pos;
            sims::step_frame(&mut sim, frame(0, up, GRAB), Ticks::RATE);
            assert!(sim.state.seats[0].scrambling, "scrambling");
            let moved = sim.state.seats[0].pos - from;
            Vec2::new(moved.x, moved.z).dot(up)
        };
        let plain = climbed(vec![]);
        assert!(plain > 0.2, "up the face: {plain}");
        near(climbed(vec![0; 20]), plain, 1e-9, "twenty sprints");
    }

    #[test]
    fn a_sprinter_runs_into_a_railing_and_stays_aboard() {
        // Ten sprints: 22.5 m/s at the rail, three times what tips a body over it.
        let mut sim = powered(vec![sprint()], vec![0; 10], 1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 90.0);
        let events = sims::step_frame(&mut sim, frame(0, Vec2::new(0.0, 1.0), 0), Ticks::RATE);
        let player = &sim.state.seats[0];
        assert!(sims::of(&events, EventKind::Vaulted).is_empty(), "no vault");
        assert_eq!(player.body, PlayerBody::Grounded);
        assert!(player.pos.z < 4.0, "inside the rail: {}", player.pos.z);
    }
}

mod slide_tackle {
    use super::*;

    /// `held` of [sprint, slide tackle]; steps till well past the meeting.
    fn run_at(held: Vec<i32>, target: InputFrame, facing_deg: f64) -> (MatchSim, Vec<SimEvent>) {
        let mut sim = powered(vec![sprint(), slide_tackle()], held, 2, None, None);
        sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-2.0, 0.0, 0.0), facing_deg);
        let events = step2(&mut sim, frame(0, Vec2::RIGHT, 0), target, Ticks::RATE);
        (sim, events)
    }

    #[test]
    fn a_tackle_at_a_sprint_knocks_a_seat_over_and_sends_it_on() {
        let rules = matches::rules();
        let (sim, events) = run_at(vec![0, 1], idle(1), 0.0);
        let tackled = sims::of(&events, EventKind::Tackled);
        assert_eq!(tackled.len(), 1, "one tackle");
        assert_eq!(tackled[0].seat, 1, "of seat 1");
        assert_eq!(tackled[0].target, 0, "by seat 0");
        let pin = &sim.state.seats[1];
        assert_eq!(pin.last_hit_by, 0, "the tackler's credit");
        assert!(pin.pos.x > 0.5, "sent on: {}", pin.pos.x);
        assert!(sims::of(&events, EventKind::Bowled).is_empty());
        let _ = rules;
    }

    #[test]
    fn a_walk_is_too_slow_to_tackle_and_a_sprint_alone_tackles_nobody() {
        for held in [vec![1], vec![0]] {
            let (sim, events) = run_at(held.clone(), idle(1), 0.0);
            assert!(
                sims::of(&events, EventKind::Tackled).is_empty(),
                "{held:?}: no tackle"
            );
            assert_eq!(sim.state.seats[1].last_hit_by, -1, "{held:?}: no credit");
        }
    }

    #[test]
    fn a_front_brace_holds_against_a_tackle() {
        let (sim, events) = run_at(vec![0, 1], frame(1, Vec2::ZERO, BRACE), 180.0);
        assert!(sims::of(&events, EventKind::Tackled).is_empty());
        assert!(!sim.state.seats[1].is_staggered());
    }

    #[test]
    fn a_slide_down_a_deck_tackles_the_seat_below() {
        // Heeled 25°, past the grip: a body sliding to starboard (+z) gathers speed.
        let slide = |held: Vec<i32>| {
            let mut sim = powered(
                vec![sprint(), slide_tackle()],
                held,
                2,
                None,
                Some(sims::tilted(0.0, 25.0)),
            );
            sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, -3.5), 90.0);
            sims::place(&mut sim, 1, Vec3::new(-6.0, 0.0, 3.0), 90.0);
            let events = step2(
                &mut sim,
                idle(0),
                frame(1, Vec2::ZERO, BRACE),
                Ticks::RATE * 2,
            );
            sims::of(&events, EventKind::Tackled).len()
        };
        assert_eq!(slide(vec![1]), 1, "a tackle down the deck");
        assert_eq!(slide(vec![]), 0, "none without the bonus");
    }
}

mod brace_kick {
    use super::*;

    /// Taps a shove at seat 1 0.3 m beyond reach's start; seat 1's speed as it lands.
    fn kicked(held: Vec<i32>, braced: bool, sinking: Option<sim::SinkScenario>) -> (f64, usize) {
        let rules = matches::rules();
        let mut sim = powered(vec![brace_kick()], held, 2, None, sinking);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            0.0,
        );
        let held_down = if braced { BRACE } else { 0 };
        let mut events = step2(
            &mut sim,
            frame(0, Vec2::ZERO, SHOVE | held_down),
            idle(1),
            1,
        );
        events.extend(step2(
            &mut sim,
            frame(0, Vec2::ZERO, held_down),
            idle(1),
            Ticks::from_seconds(rules.shove_windup),
        ));
        (speed(&sim, 1), sims::of(&events, EventKind::Kicked).len())
    }

    #[test]
    fn a_shove_with_brace_held_is_a_kick() {
        let rules = matches::rules();
        let (kick, said) = kicked(vec![0], true, None);
        near(kick, rules.knockback * 1.8, 1e-6, "one kick");
        assert_eq!(said, 1, "told");
        let (two, _) = kicked(vec![0, 0], true, None);
        near(two, rules.knockback * 2.6, 1e-6, "two kicks");
    }

    #[test]
    fn a_shove_from_no_stance_is_a_shove() {
        let rules = matches::rules();
        let (open, said) = kicked(vec![0], false, None);
        near(open, rules.knockback, 1e-6, "unbraced");
        assert_eq!(said, 0);
        let (plain, _) = kicked(vec![], true, None);
        near(plain, rules.knockback, 1e-6, "braced, without the bonus");
    }

    /// Holding on by hands and feet is a stance braced too (ADR 0106).
    #[test]
    fn a_scramble_is_a_stance_to_kick_from() {
        let rules = matches::rules();
        for held in [vec![0], vec![]] {
            let mut sim = powered(
                vec![brace_kick()],
                held.clone(),
                2,
                None,
                Some(sims::tilted(0.0, 45.0)),
            );
            sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), 0.0);
            let up = uphill(&sim);
            let facing = SimMath::rad_to_deg(up.angle());
            let gap = (rules.body_radius * 2.0) + 0.3;
            let above = Vec3::new(-8.0 + (up.x * gap), 0.0, 1.0 + (up.y * gap));
            sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), facing);
            sims::place(&mut sim, 1, above, facing);
            let across = Vec2::new(-up.y, up.x);
            let climbs = |buttons| frame(0, up, GRAB | buttons);
            step2(&mut sim, climbs(0), frame(1, across, GRAB), 4);
            assert!(sim.state.seats[0].scrambling, "scrambling");
            let mut events = step2(&mut sim, climbs(SHOVE), frame(1, across, GRAB), 1);
            let mut scrambled = true;
            for _ in 0..Ticks::from_seconds(rules.shove_windup + rules.shove_active) {
                let landed = !sims::of(&events, EventKind::ShoveLanded).is_empty();
                scrambled &= landed || sim.state.seats[0].scrambling;
                events.extend(step2(&mut sim, climbs(0), frame(1, across, GRAB), 1));
            }

            assert!(scrambled, "{held:?}: scrambling till the shove lands");
            assert_eq!(sims::of(&events, EventKind::ShoveLanded).len(), 1, "lands");
            assert_eq!(
                sims::of(&events, EventKind::Kicked).len(),
                held.len(),
                "{held:?}: a kick with the bonus"
            );
        }
    }

    /// A seat hanging by a hold throws no shove (ADR 0106), so no kick either.
    #[test]
    fn a_hanging_seat_kicks_nobody() {
        let rules = matches::rules();
        let mut sim = powered(
            vec![brace_kick()],
            vec![0],
            2,
            None,
            Some(sims::tilted(0.0, 45.0)),
        );
        let up = uphill(&sim);
        let facing = SimMath::rad_to_deg(up.angle());
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 1.0), facing);
        sim.state.seats[0].hang = 1;
        let gap = (rules.body_radius * 2.0) + 0.3;
        sims::place(
            &mut sim,
            1,
            Vec3::new(-8.0 + (up.x * gap), 0.0, 1.0 + (up.y * gap)),
            facing,
        );
        let mut events = step2(&mut sim, frame(0, Vec2::ZERO, SHOVE | BRACE), idle(1), 1);
        events.extend(step2(&mut sim, frame(0, Vec2::ZERO, BRACE), idle(1), 10));
        assert!(sims::of(&events, EventKind::ShoveLanded).is_empty());
        assert!(sims::of(&events, EventKind::Kicked).is_empty());
    }

    #[test]
    fn on_a_deck_that_pulls_every_shove_is_a_kick() {
        // Trimmed 18°, past the grip: standing there is a stance braced against the slope.
        let rules = matches::rules();
        let (kick, said) = kicked(vec![0], false, Some(sims::tilted(18.0, 0.0)));
        assert!(kick > rules.knockback * 1.5, "kicked: {kick}");
        assert_eq!(said, 1);
    }
}

mod undertow {
    use super::*;

    /// Seat 0 swims off the rail gap, shoving up at seat 1 at the deck's edge; two seconds.
    fn pull(held: Vec<i32>, freeboard: f64) -> (MatchSim, Vec<SimEvent>) {
        pull_from_behind(held, sims::low_deck(freeboard))
    }

    /// What stands at the edge between the two is the layout's.
    fn pull_from_behind(held: Vec<i32>, layout: ShipLayout) -> (MatchSim, Vec<SimEvent>) {
        let rules = matches::rules();
        let mut sim = powered(vec![undertow()], held, 2, Some(layout), None);
        let gap = sims::rail_gap(4.0);
        sims::swim(
            &mut sim,
            0,
            Vec3::new(gap.x, 0.0, 4.0 + rules.body_radius + 0.05),
            -90.0,
        );
        sims::place(
            &mut sim,
            1,
            Vec3::new(gap.x, 0.0, 4.0 - rules.body_radius - 0.05),
            -90.0,
        );
        let mut events = step2(&mut sim, frame(0, Vec2::ZERO, SHOVE), idle(1), 1);
        events.extend(step2(&mut sim, idle(0), idle(1), Ticks::RATE * 2));
        (sim, events)
    }

    #[test]
    fn a_swimmer_pulls_a_seat_off_the_edge_into_the_sea() {
        let (sim, events) = pull(vec![0], 0.8);
        let pulled = sims::of(&events, EventKind::PulledIn);
        assert_eq!(pulled.len(), 1, "pulled");
        assert_eq!(pulled[0].seat, 1);
        assert_eq!(pulled[0].target, 0, "by seat 0");
        let pin = &sim.state.seats[1];
        assert_eq!(pin.last_hit_by, 0);
        assert!(pin.pos.z > 4.0, "off the edge: {}", pin.pos.z);
        assert!(
            pin.body == PlayerBody::Swimming || pin.body == PlayerBody::Airborne,
            "in the sea: {:?}",
            pin.body
        );
    }

    #[test]
    fn undertow_reaches_over_a_bulwark_and_through_no_wall() {
        for (top, lands) in [(1.0, 1), (2.5, 0)] {
            let gap = sims::rail_gap(4.0);
            let mut layout = sims::low_deck(0.8);
            layout.blockers.push(sim::ship_blocker::ShipBlocker {
                area: sim::rect2::Rect2::from_xywh(gap.x - 1.0, 3.96, 2.0, 0.04),
                bottom: 0.0,
                top,
                ..sim::ship_blocker::ShipBlocker::default()
            });
            let (_, events) = pull_from_behind(vec![0], layout);
            let pulled = sims::of(&events, EventKind::PulledIn).len();
            assert_eq!(pulled, lands, "{top} m high");
        }
    }

    /// A flooded room's ceiling is the deck the seat stands on.
    #[test]
    fn undertow_reaches_up_through_no_deck() {
        let deck = Some(sims::low_deck(0.5));
        let mut sim = powered(vec![undertow()], vec![0], 2, deck, None);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(1.0, 0.0, 0.0), 180.0);
        let mut events = step2(&mut sim, frame(0, Vec2::ZERO, SHOVE), idle(1), 1);
        assert_eq!(sim.state.seats[0].body, PlayerBody::Swimming, "under it");
        events.extend(step2(&mut sim, idle(0), idle(1), Ticks::RATE));
        assert!(sims::of(&events, EventKind::PulledIn).is_empty());
    }

    #[test]
    fn without_undertow_a_swimmer_throws_no_shove() {
        let (sim, events) = pull(vec![], 0.8);
        assert!(sims::of(&events, EventKind::ShoveLanded).is_empty());
        assert_eq!(sim.state.seats[1].body, PlayerBody::Grounded);
    }

    #[test]
    fn undertow_reaches_no_higher_than_its_copies_reach() {
        let (one, _) = pull(vec![0], 2.0);
        assert_eq!(
            one.state.seats[1].body,
            PlayerBody::Grounded,
            "one: too high"
        );
        let (_, events) = pull(vec![0, 0], 2.0);
        assert_eq!(sims::of(&events, EventKind::PulledIn).len(), 1, "two reach");
    }

    /// Kind 0 Undertow, kind 1 Sprint: a second's swim from rest.
    fn swum(held: Vec<i32>) -> f64 {
        let mut sim = powered(
            vec![undertow(), sprint()],
            held,
            1,
            Some(sims::low_deck(0.5)),
            None,
        );
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 8.0), 90.0);
        sims::step_frame(&mut sim, frame(0, Vec2::new(0.0, 1.0), 0), Ticks::RATE);
        assert_eq!(sim.state.seats[0].body, PlayerBody::Swimming);
        speed(&sim, 0)
    }

    #[test]
    fn an_undertow_holder_swims_faster_on_top_of_a_sprint() {
        let rules = matches::rules();
        near(swum(vec![]), rules.swim_speed, 1e-6, "plain");
        near(swum(vec![0]), rules.swim_speed * 1.35, 1e-6, "one");
        near(swum(vec![0, 0]), rules.swim_speed * 1.7, 1e-6, "two");
        near(
            swum(vec![0, 1]),
            rules.swim_speed * 1.35 * 1.35,
            1e-6,
            "with a sprint",
        );
    }

    #[test]
    fn an_undertow_holder_walks_at_the_plain_pace() {
        let mut sim = powered(vec![undertow()], vec![0, 0], 1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, 0.0), 0.0);
        sims::step_frame(&mut sim, frame(0, Vec2::RIGHT, 0), Ticks::RATE);
        near(speed(&sim, 0), matches::rules().walk_speed, 1e-9, "walked");
    }
}

mod heavy_hands {
    use super::*;

    /// Seat 1 holds three Steadys keeping nothing held; `loose` is what the rules knock loose a shove.
    fn shoved(held: Vec<i32>, loose: i32) -> (MatchSim, f64) {
        let rules = matches::rules();
        let only_its_share = Arc::new(BonusKind {
            loose_share: 1.0,
            ..(*matches::steady()).clone()
        });
        let mut bonus_rules =
            matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![heavy_hands(), only_its_share]));
        bonus_rules.knocked_loose = loose;
        let mut sim = sims::bonus_sim(Some(bonus_rules), 2, Some(deck::layout("flat_deck")), None);
        sim.state.seats[0].bonuses = held;
        sim.state.seats[1].bonuses = vec![1, 1, 1];
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            0.0,
        );
        step2(&mut sim, frame(0, Vec2::ZERO, SHOVE), idle(1), 1);
        step2(
            &mut sim,
            idle(0),
            idle(1),
            Ticks::from_seconds(rules.shove_windup),
        );
        let sent = speed(&sim, 1);
        (sim, sent)
    }

    #[test]
    fn heavy_hands_shove_harder_stagger_longer_and_knock_more_loose() {
        let rules = matches::rules();
        // Steady takes a quarter off what its holder is sent: three take three quarters.
        let share = 0.25;
        let (plain, plain_sent) = shoved(vec![], 0);
        let (one, one_sent) = shoved(vec![0], 0);
        let (two, two_sent) = shoved(vec![0, 0], 1);
        near(plain_sent, rules.knockback * share, 1e-6, "plain");
        near(one_sent, rules.knockback * 1.25 * share, 1e-6, "one");
        near(two_sent, rules.knockback * 1.5 * share, 1e-6, "two");
        let stagger = Ticks::from_seconds(rules.stagger);
        assert_eq!(plain.state.seats[1].stagger_ticks, stagger);
        assert_eq!(
            one.state.seats[1].stagger_ticks,
            Ticks::from_seconds(rules.stagger + 0.25)
        );
        assert_eq!(
            two.state.seats[1].stagger_ticks,
            Ticks::from_seconds(rules.stagger + 0.5)
        );
        assert_eq!(plain.state.seats[1].bonuses.len(), 3, "none loose");
        assert_eq!(one.state.seats[1].bonuses.len(), 2, "one loose");
        assert_eq!(
            two.state.seats[1].bonuses.len(),
            0,
            "the rules' one and two more"
        );
    }
}

mod tireless {
    use super::*;

    fn full(held: usize) -> f64 {
        matches::rules().stamina_max * (1.0 + (0.5 * held as f64))
    }

    /// Ticks seat 0 braces from full till it is exhausted, then rests till it is not.
    fn braced_then_rested(held: usize) -> (f64, f64) {
        let mut sim = powered(vec![tireless()], vec![0; held], 1, None, None);
        sim.state.seats[0].stamina = full(held);
        let mut until = |exhausted: bool, buttons: i32| {
            let mut ticks = 0;
            while sim.state.seats[0].exhausted != exhausted {
                sims::step_frame(&mut sim, frame(0, Vec2::ZERO, buttons), 1);
                ticks += 1;
                assert!(ticks < Ticks::RATE * 60, "a minute and no end to it");
            }
            f64::from(ticks)
        };
        (until(true, BRACE), until(false, 0))
    }

    #[test]
    fn a_tireless_seat_braces_longer_and_is_rested_as_soon() {
        let (plain, rest) = braced_then_rested(0);
        for held in [1, 2] {
            let (braced, rested) = braced_then_rested(held);
            let longer = plain * (1.0 + (0.5 * held as f64));
            near(braced, longer, 2.0, "half as long again a copy");
            near(rested, rest, 1.0, "its longer bar full as soon");
        }
    }

    /// Of its own full bar, as the HUD and the seat's breath read it.
    fn share(sim: &mut MatchSim, seat: usize) -> f64 {
        let snapshot = sim.snapshot();
        let entry = &common::snapshots::seats(&snapshot)[seat];
        let bonus_rules = sim.config.bonus_rules.as_ref();
        SeatRules::stamina_share(entry, &sim.config.rules, bonus_rules)
    }

    #[test]
    fn taken_it_leaves_the_bars_share_as_it_was() {
        let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![tireless()]));
        let mut sim = sims::bonus_sim(Some(rules), 1, None, None);
        sims::bring_aboard(&mut sim, 0, 0);
        sims::place(&mut sim, 0, Vec3::new(-10.4, -2.0, 0.0).held(), 0.0);
        sim.state.seats[0].stamina = full(0) * 0.5;
        sim.state.seats[0].stamina_wait = Ticks::RATE;
        near(share(&mut sim, 0), 0.5, 1e-9, "before");
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, GRAB), 1);
        assert_eq!(sim.state.seats[0].bonuses, vec![0], "taken");
        near(
            sim.state.seats[0].stamina,
            full(1) * 0.5,
            1e-9,
            "more of it",
        );
        near(share(&mut sim, 0), 0.5, 1e-9, "and the same share");
    }

    #[test]
    fn knocked_loose_it_takes_its_share_of_the_bar_with_it() {
        let rules = matches::rules();
        let mut bonus_rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![tireless()]));
        bonus_rules.knocked_loose = 1;
        let mut sim = sims::bonus_sim(Some(bonus_rules), 2, Some(deck::layout("flat_deck")), None);
        sim.state.seats[1].bonuses = vec![0, 0];
        sim.state.seats[1].stamina = full(2);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let beside = Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0);
        sims::place(&mut sim, 1, beside, 0.0);
        near(share(&mut sim, 1), 1.0, 1e-9, "full with two");
        step2(&mut sim, frame(0, Vec2::ZERO, SHOVE), idle(1), 1);
        let windup = Ticks::from_seconds(rules.shove_windup);
        step2(&mut sim, idle(0), idle(1), windup);
        assert_eq!(sim.state.seats[1].bonuses, vec![0], "one knocked loose");
        near(sim.state.seats[1].stamina, full(1), 1e-9, "full with one");
        near(share(&mut sim, 1), 1.0, 1e-9, "and the same share");
    }

    #[test]
    fn a_held_bar_goes_on_from_a_snapshot_as_it_was() {
        let mut sim = powered(vec![tireless()], vec![0], 1, None, None);
        sim.state.seats[0].stamina = full(1);
        sims::step_ticks(&mut sim, 2);
        let mut again = MatchSim::from_snapshot(&sim.snapshot(), &sim.config);
        sims::step_ticks(&mut again, 2);
        assert_eq!(
            again.state.seats[0].stamina,
            full(1),
            "neither cut nor grown"
        );
    }
}

mod steady_loose_chance {
    use super::*;

    /// Seat 0, with `heavy` Heavy hands, shoves seat 1 holding `steadys` Steadys and two Finders.
    fn left_after(heavy: usize, steadys: usize, seed: i64) -> usize {
        let rules = matches::rules();
        let mut bonus_rules = matches::bonus_rules_of(
            600.0,
            45.0,
            0.0,
            Some(vec![heavy_hands(), matches::steady(), finder()]),
        );
        bonus_rules.knocked_loose = 1;
        let mut made = sims::config(2, None, seed, Some(deck::layout("flat_deck")));
        made.bonus_rules = Some(Arc::new(bonus_rules));
        let mut sim = MatchSim::create(&Arc::new(made));
        sim.state.seats[0].bonuses = vec![0; heavy];
        sim.state.seats[1].bonuses = [vec![1; steadys], vec![2, 2]].concat();
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            0.0,
        );
        step2(&mut sim, frame(0, Vec2::ZERO, SHOVE), idle(1), 1);
        step2(
            &mut sim,
            idle(0),
            idle(1),
            Ticks::from_seconds(rules.shove_windup),
        );
        assert!(
            sim.state.seats[1].stagger_ticks > 0,
            "the shove landed unbraced"
        );
        sim.state.seats[1].bonuses.len()
    }

    const SEEDS: i64 = 400;

    /// The share of shoves over many seeds that knocked a bonus out of seat 1's hands.
    fn knocked_share(heavy: usize, steadys: usize) -> f64 {
        let held = steadys + 2;
        let lost: usize = (1..=SEEDS)
            .map(|seed| held - left_after(heavy, steadys, seed))
            .sum();
        lost as f64 / (SEEDS as f64 * (1 + heavy) as f64)
    }

    #[test]
    fn without_steady_a_shove_always_knocks_its_count_loose() {
        for seed in 1..=8 {
            assert_eq!(left_after(0, 0, seed), 1, "the rules knock one loose");
            assert_eq!(left_after(1, 0, seed), 0, "Heavy hands knocks one more");
        }
    }

    #[test]
    fn each_steady_halves_the_chance_of_each_bonus_knocked_loose() {
        near(knocked_share(0, 1), 0.5, 0.08, "one Steady");
        near(knocked_share(0, 2), 0.25, 0.07, "two Steadys");
        near(knocked_share(0, 3), 0.125, 0.06, "three Steadys");
        near(
            knocked_share(1, 1),
            0.5,
            0.08,
            "Heavy hands' two, each at one Steady's chance",
        );
    }

    #[test]
    fn copies_multiply() {
        let rules = Arc::new(matches::rules());
        let three = SeatRules::of(&rules, None, Some(&vec![matches::steady(); 3][..]));
        near(three.loose_chance, 0.125, 1e-12, "three halves");
        assert!(matches::steady().sets_a_rule());
    }
}
