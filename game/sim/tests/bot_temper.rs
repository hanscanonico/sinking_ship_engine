//! What each temper is after, by where it goes and whom it goes at.

use crate::common;

use std::collections::BTreeSet;
use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, matches, sims};
use sim::ai::bot_brain::Intent;
use sim::ai::{BotProfile, BotTemper, WalkGraph};
use sim::match_sim::MatchSim;
use sim::ticks::Ticks;
use sim::vec3::{flat, Vec3};
use sim::{SimMath, Vec2};

/// Leaned already, so that the seat's own temper leans it no more.
fn of(temper: BotTemper) -> Arc<BotProfile> {
    let mut tier = bots::tier("normal");
    tier.temper_spread = 1.0;
    let mut leaned = (*temper.lean(&Arc::new(tier))).clone();
    leaned.temper_spread = 0.0;
    leaned.mistake_rate = 0.0;
    Arc::new(leaned)
}

/// Seat 0 the bot, amidships; the others where they are put, facing away from it.
fn on_a_deck(others: &[Vec3]) -> MatchSim {
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, None);
    let seats = others.len() as i32 + 1;
    let mut sim = sims::bonus_sim(Some(rules), seats, Some(deck::layout("flat_deck")), None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    for (seat, &at) in (1..).zip(others) {
        let away = SimMath::rad_to_deg(Vec2::new(at.x, at.z).angle());
        sims::place(&mut sim, seat, at, away);
    }

    sim
}

/// Whom it goes at, a second on: -1 while it does not go at anyone.
fn goes_at(temper: BotTemper, sim: MatchSim) -> i32 {
    let mut duel = BotMatch::new(sim, of(temper));
    duel.run(Ticks::RATE);
    if duel.bot.brain.does == Intent::Hunt {
        duel.bot.brain.target
    } else {
        -1
    }
}

#[test]
fn no_temper_sits_twice_till_every_one_sits_in_the_match() {
    let every = BotTemper::ALL.len();
    let mut firsts = BTreeSet::new();
    for seed in 0..40 {
        let dealt: Vec<String> = (0..every as i32)
            .map(|seat| format!("{:?}", BotTemper::of(seed, seat)))
            .collect();
        let distinct: BTreeSet<&String> = dealt.iter().collect();
        assert_eq!(distinct.len(), every, "seed {seed}: {dealt:?}");
        firsts.insert(dealt[0].clone());
        assert_eq!(
            BotTemper::of(seed, every as i32),
            BotTemper::of(seed, 0),
            "then round again"
        );
    }

    assert!(firsts.len() > every / 2, "the seed deals them: {firsts:?}");
}

#[test]
fn every_temper_leans_every_tier_within_its_knobs_ranges() {
    for name in ["easy", "normal", "hard"] {
        let mut tier = bots::tier(name);
        tier.temper_spread = 1.0;
        let tier = Arc::new(tier);
        for temper in BotTemper::ALL {
            let problems = temper.lean(&tier).problems();
            assert!(problems.is_empty(), "{name}, {temper:?}: {problems:?}");
        }
    }

    let plain = Arc::new(bots::tier("hard"));
    assert!(Arc::ptr_eq(&BotTemper::Bruiser.lean(&plain), &plain));
}

/// The nearest is what a plain bot would have in mind; none is worth its perch to it so early.
#[test]
fn a_thief_goes_at_the_one_that_holds_bonuses() {
    let places = [Vec3::new(4.0, 0.0, 0.0), Vec3::new(-9.0, 0.0, 0.0)];
    let mut sim = on_a_deck(&places);
    assert_eq!(
        goes_at(BotTemper::Thief, on_a_deck(&places)),
        -1,
        "for nothing"
    );
    sim.state.seats[2].bonuses = vec![0, 0];
    assert_eq!(goes_at(BotTemper::Thief, sim), 2);
}

#[test]
fn a_vulture_goes_at_the_one_out_of_breath() {
    let places = [Vec3::new(5.0, 0.0, 0.0), Vec3::new(-7.0, 0.0, 0.0)];
    let mut sim = on_a_deck(&places);
    assert_eq!(goes_at(BotTemper::Vulture, on_a_deck(&places)), -1);
    sim.state.seats[2].stamina = 0.0;
    sim.state.seats[2].stamina_wait = Ticks::RATE * 5;
    sim.state.seats[2].exhausted = true;
    assert_eq!(goes_at(BotTemper::Vulture, sim), 2);
}

#[test]
fn a_stalker_goes_at_the_one_on_its_own() {
    let pair = [Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 2.0)];
    let far = Vec3::new(-9.0, 0.0, 0.0);
    assert_eq!(goes_at(BotTemper::Stalker, on_a_deck(&pair)), -1);
    let three = on_a_deck(&[pair[0], pair[1], far]);
    assert_eq!(goes_at(BotTemper::Stalker, three), 3);
}

#[test]
fn an_avenger_lets_all_be_till_one_shoves_it() {
    let places = [Vec3::new(4.0, 0.0, 0.0), Vec3::new(-9.0, 0.0, 0.0)];
    assert_eq!(goes_at(BotTemper::Avenger, on_a_deck(&places)), -1);
    let mut sim = on_a_deck(&places);
    sim.state.seats[0].last_hit_by = 2;
    sim.state.seats[0].last_hit_at = sim.state.tick;
    let mut duel = BotMatch::new(sim, of(BotTemper::Avenger));
    duel.run(1);
    assert_eq!(duel.bot.brain.target, 2, "whoever stands nearer");
    assert_eq!(duel.bot.brain.does, Intent::Hunt);
}

#[test]
fn a_bruiser_goes_at_anyone_and_a_king_stays_on_its_ground() {
    let places = [Vec3::new(5.0, 0.0, 0.0)];
    assert_eq!(goes_at(BotTemper::Bruiser, on_a_deck(&places)), 1);
    assert_eq!(goes_at(BotTemper::King, on_a_deck(&places)), -1);
}

/// On the steamer, over a minute's last half: how near another ever is, and the metres it walks.
fn lives(temper: BotTemper) -> (f64, f64, BotMatch) {
    let mut sim = sims::sim(3, None, Some(deck::layout("steamer")));
    let main_deck = Vec3::new(-2.5, 0.0, 2.2);
    sims::place(&mut sim, 0, main_deck, 0.0);
    sims::place(&mut sim, 1, main_deck + Vec3::new(1.5, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 2, main_deck + Vec3::new(-1.5, 0.0, 0.0), 0.0);
    let mut life = BotMatch::new(sim, of(temper));
    life.run(Ticks::RATE * 30);
    let mut nearest = f64::INFINITY;
    let mut walked = 0.0;
    for _ in 0..Ticks::RATE * 30 {
        let was = life.seat().pos;
        life.step();
        let now = life.seat().pos;
        walked += flat(now, was);
        for other in &life.sim.state.seats[1..] {
            nearest = SimMath::min(nearest, flat(other.pos, now));
        }
    }

    (nearest, walked, life)
}

#[test]
fn a_survivor_hides_and_a_rover_walks_her_rooms() {
    let (near, stirred, _) = lives(BotTemper::Survivor);
    assert!(near > 5.0, "{near} m from the nearest");
    let (_, walked, _) = lives(BotTemper::Rover);
    assert!(
        walked > 40.0 && walked > stirred + 20.0,
        "a rover {walked} m, a survivor {stirred} m"
    );
}

#[test]
fn a_warden_stands_lower_than_a_king_and_clear_of_the_water() {
    let (_, _, warden) = lives(BotTemper::Warden);
    let (_, _, king) = lives(BotTemper::King);
    let stands = |of: &BotMatch| of.sim.pose().above_water(of.seat().pos);
    assert!(stands(&warden) > 1.0, "{}", stands(&warden));
    assert!(
        stands(&king) > stands(&warden) + 1.0,
        "{} against {}",
        stands(&king),
        stands(&warden)
    );
}

/// Seats on the highest ground send one with a share to give up to the next, and it stays there.
#[test]
fn ground_others_stand_on_counts_for_less() {
    let layout = Arc::new(deck::layout("steamer"));
    let graph = bots::graph_of(&layout);
    let pose = bots::dry(&layout);
    let from = Vec3::new(-2.5, 0.0, 2.2);
    let on = {
        let surfaces = graph.borrow().surfaces();
        let on = surfaces
            .borrow()
            .under(from, 0.4, sim::surfaces::Surfaces::NONE);
        on
    };
    let mut graph = graph.borrow_mut();
    let mut found = graph.search(from, on, &pose, false, false, None);
    let top = graph.highest_in(&mut found, &pose);
    let mut taken = indexmap::IndexMap::new();
    let none = (WalkGraph::NONE, top);
    assert_eq!(
        graph.highest_apart(&mut found, &pose, &taken, none, 1.0),
        top
    );
    taken.insert(top, 6.0);
    let next = graph.highest_apart(&mut found, &pose, &taken, none, 1.0);
    assert_ne!(next, top);
    assert!(graph.world_height(next, &pose) < graph.world_height(top, &pose));
    taken.insert(top, 0.5);
    let kept = graph.highest_apart(&mut found, &pose, &taken, (top, top), 1.0);
    assert_eq!(kept, top, "half a metre is not worth a walk");
}
