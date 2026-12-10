//! BotCargoTests.cs: BotCargoTests (bots and the ship's hazards, SH10), BotSurvivalTests (bots
//! under survival, #61) and BotDeckGearTests (bots round the Titanic's deck gear, #497), from the
//! Godot tests/unit/ai/test_bot_cargo.gd, test_bot_survival.gd and test_bot_deck_gear.gd.

use crate::common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, sims};
use sim::ai::bot_brain::Intent;
use sim::ai::{BotBrain, BotFloors, BotInputSource, BotProfile};
use sim::faces::Up;
use sim::prop_state::PropBody;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::surfaces::Surfaces;
use sim::{InputFrame, MatchConfig, MatchSim, Shared, ShipLayout, ShipPose, Ticks, Vec2, Vec3};

// ---- BotCargoTests: a bot of a tier that dodges cargo steps out of a sliding crate's path, as it
// sees the crate — through its delayed view (D10) — and the deck it feels under it now; never
// off an open edge, which a railing the match has broken is.

/// What a seat's brain, of a profile — normal when none is given — answers to one view of a sim
/// as it stands.
fn first_move(sim: &mut MatchSim, seat: i32, profile: Option<Arc<BotProfile>>) -> Vec2 {
    let profile = profile.unwrap_or_else(bots::bot);
    let mut source = BotInputSource::new(seat, profile, Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let move_ = source.next_frame(sim.state.tick).expect("a frame").move_;
    Vec2::new(move_.x as f64, move_.y as f64)
}

/// Seat 0 a little to port of a crate's line, seat 1 — its target — far aft on that line, so that
/// left alone the bot walks aft; the crate at a velocity, and a body — standing, or afloat.
fn facing_a_crate(crate_vel: Vec3, profile: Option<Arc<BotProfile>>, body: PropBody) -> Vec2 {
    let crates = vec![deck::crate_at(Vec3::new(3.0, 0.0, 0.0))];
    let mut sim = sims::sim(2, None, Some(deck::crated(crates, None)));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -0.3), 180.0);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sim.state.props[0].vel = crate_vel;
    sim.state.props[0].body = body;
    first_move(&mut sim, 0, profile)
}

#[test]
fn a_bot_steps_out_of_a_sliding_crates_path() {
    let still = facing_a_crate(Vec3::ZERO, None, PropBody::Grounded);
    assert!(
        still.x < 0.0,
        "a still crate is no matter: the bot walks to its target"
    );
    let coming = facing_a_crate(Vec3::new(-4.0, 0.0, 0.0), None, PropBody::Grounded);
    assert!(
        coming.y < 0.0,
        "a crate sliding at it: the bot steps aside, to port"
    );
    assert!(coming.x.abs() <= 1.0, "square to the crate's path");
    let going = facing_a_crate(Vec3::new(4.0, 0.0, 0.0), None, PropBody::Grounded);
    assert!(going.x < 0.0, "a crate sliding away: no matter");
}

#[test]
fn a_bot_steps_out_of_a_fast_drifting_floating_crates_path_only() {
    let afloat = PropBody::Floating;
    let still = facing_a_crate(Vec3::ZERO, None, afloat);
    assert!(
        still.x < 0.0,
        "a crate afloat and still is a blocker: the bot walks on"
    );

    // As slow as her water carries one down a gentle heel: three metres off, no matter.
    let drifting = facing_a_crate(Vec3::new(-0.1, 0.0, 0.0).held(), None, afloat);
    assert_eq!(
        drifting, still,
        "a slow drift from three metres off changes nothing"
    );
    let coming = facing_a_crate(Vec3::new(-4.0, 0.0, 0.0), None, afloat);
    assert!(
        coming.y < 0.0,
        "one shoved at it across the water: the bot steps aside"
    );
    assert!(coming.x.abs() <= 1.0, "square to the crate's path");
}

#[test]
fn an_easy_bot_does_not_dodge_cargo() {
    let easy = Arc::new(bots::tier("easy"));
    let still = facing_a_crate(Vec3::ZERO, Some(Arc::clone(&easy)), PropBody::Grounded);
    let coming = facing_a_crate(Vec3::new(-4.0, 0.0, 0.0), Some(easy), PropBody::Grounded);
    assert_eq!(coming, still, "a crate sliding at it changes nothing");
    assert!(
        coming.x < 0.0,
        "it walks on aft at its target, into the crate's path"
    );
}

/// A match of two on the flat deck, tilted past a crate's grip and short of a body's, the crate at
/// its middle, the bot downhill of it and aside, its target uphill beyond. With the sim: downhill,
/// aside, the bot's spot and the target's.
fn tilted_with_a_crate() -> (MatchSim, Vec2, Vec2, Vec2, Vec2) {
    let crate_ = deck::crate_at(Vec3::ZERO);
    let tilt = (crate_.grip_angle_deg + deck::rules().grip_angle_deg) * 0.5;
    let mut sim = sims::sim(
        2,
        Some(sims::tilted(tilt, 0.0)),
        Some(deck::crated(vec![crate_], None)),
    );
    let gravity = sim.pose().ship_gravity(1.0);
    let downhill = Vec2::new(gravity.x, gravity.z).normalized();
    let aside = downhill.orthogonal();
    let bot = downhill + (aside * 0.3);
    let mark = -downhill * 10.0;
    sims::place(
        &mut sim,
        0,
        Vec3::new(bot.x, 0.0, bot.y),
        SimMath::rad_to_deg((mark - bot).angle()),
    );
    sims::place(&mut sim, 1, Vec3::new(mark.x, 0.0, mark.y), 0.0);
    (sim, downhill, aside, bot, mark)
}

#[test]
fn a_crate_seen_still_on_a_deck_tilted_past_its_grip_is_coming() {
    // Past the crate's grip, short of a body's: the deck pulls the crate, not the bot.
    let (mut sim, _, aside, _, _) = tilted_with_a_crate();
    let move_ = first_move(&mut sim, 0, None).normalized();
    assert!(
        move_.dot(aside) > 0.9,
        "out of the line the crate will slide down, its side"
    );
}

#[test]
fn a_floating_crate_seen_still_on_a_tilted_deck_is_no_matter() {
    // Tilted as the last test's, but the crate afloat: the water holds it, not its grip.
    let (mut sim, downhill, aside, bot, mark) = tilted_with_a_crate();
    sim.state.props[0].body = PropBody::Floating;
    let move_ = first_move(&mut sim, 0, None).normalized();
    assert!(
        move_.dot(aside) < 0.9,
        "no dodge out of a line it will not slide down"
    );
    assert!(
        move_.dot((mark - bot).normalized()) > 0.0,
        "the bot goes on toward its target"
    );
    sim.state.props[0].vel = Vec3::new(downhill.x, 0.0, downhill.y) * 4.0;
    let move_ = first_move(&mut sim, 0, None).normalized();
    assert!(
        move_.dot(aside).abs() > 0.9,
        "one coming at it afloat is dodged as any other"
    );
}

/// Seat 0 alone, half a metre aft of a point along the deck — at the flat deck's bow end,
/// unrailed, an open edge — and a crate sliding athwartships at it, its line just aft of the bot:
/// the side the bot would dodge to is toward the bow.
fn crate_athwart(bow_x: f64) -> Vec2 {
    let crates = vec![deck::crate_at(Vec3::new(bow_x - 0.8, 0.0, -2.5))];
    let mut sim = sims::sim(1, None, Some(deck::crated(crates, None)));
    sims::place(&mut sim, 0, Vec3::new(bow_x - 0.5, 0.0, 0.0), 90.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
    first_move(&mut sim, 0, None)
}

#[test]
fn a_dodge_toward_an_open_edge_does_not_step_off_it() {
    let bow = deck::layout("flat_deck").platforms[0].area.end().x;
    let inboard = crate_athwart(bow - 4.0);
    assert!(
        inboard.normalized().x > 0.9,
        "clear of the edge: it dodges toward the bow"
    );

    // At the bow end, the same dodge would walk it off: edge-keeping has the last word.
    let at_the_edge = crate_athwart(bow);
    assert!(
        at_the_edge.x < 0.0,
        "on the open edge: it does not step off, it backs off it"
    );
}

#[test]
fn a_bot_keeps_off_a_railing_span_the_match_has_broken() {
    let flat = deck::layout("flat_deck");
    let edge = flat.platforms[0].area.end().y;
    let near = edge - (bots::bot().edge_margin_m * 0.8);
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, near), 0.0);
    assert_eq!(
        first_move(&mut sim, 0, None),
        Vec2::ZERO,
        "its railing between it and the sea: safe"
    );

    // The span beside it broken by the match — a vault, a crate — not by the sinking: its view's
    // railings say so, its pose does not.
    let mut span = -1;
    for (index, railing) in flat.railings.iter().enumerate() {
        if SimMath::is_equal_approx(railing.from.y, edge)
            && railing.from.x < -8.0
            && railing.to.x > -8.0
        {
            span = index as i32;
        }
    }

    assert_ne!(span, -1, "a span of the starboard railing beside the bot");
    sim.state.railing_hp[span as usize] = 0.0;
    assert!(
        sim.pose().broken_railings.is_empty(),
        "the sinking has broken nothing"
    );
    assert!(
        first_move(&mut sim, 0, None).y < 0.0,
        "an open edge now: it backs off from it"
    );
}

// ---- BotSurvivalTests: bots under survival, every match's goal (ADR 0056): they climb and fight
// only over the spot they stand on; elsewhere Hunt and LineUp score at survival_hunt_scale.

const SEED: i64 = 1701;

fn at_it(brain: &BotBrain) -> bool {
    brain.does == Intent::Hunt || brain.does == Intent::LineUp
}

fn survival_config(seats: i32, layout: Option<ShipLayout>) -> Arc<MatchConfig> {
    Arc::new(sims::config(seats, None, SEED, layout))
}

fn survival_sim(layout: Option<ShipLayout>) -> MatchSim {
    MatchSim::create(&survival_config(2, layout))
}

/// On a dry, level ship a bot on the main deck hears its target in the cabin under it: it leaves
/// it be and goes up.
#[test]
fn under_survival_a_bot_leaves_a_target_below_decks_alone() {
    let mut sim = survival_sim(Some(deck::layout("steamer")));
    sims::place(&mut sim, 0, Vec3::new(-7.0, 0.0, 3.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    let mut profile = bots::tier("normal");
    profile.survival_hunt_scale = 0.0;
    let mut duel = BotMatch::new(sim, Arc::new(profile));
    let mut nearest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    let mut went_at = false;
    for _ in 0..20 * Ticks::RATE {
        duel.step();
        let bot = &duel.sim.state.seats[0];
        nearest = SimMath::min(nearest, bot.pos.distance_to(duel.sim.state.seats[1].pos));
        highest = SimMath::max(highest, bot.pos.y);
        went_at = went_at || at_it(&duel.bot.brain);
    }

    assert!(!went_at, "it never set out after the seat below");
    assert!(nearest > 2.5, "nor came at it");
    assert!(highest > 2.0, "it climbed above the main deck");
}

/// The flat deck is one zone, its highest: a bot fights whoever stands on it with it — once it
/// sees her founder, refuge_from of her under water; before, it leaves them be.
#[test]
fn under_survival_a_bot_fights_for_the_spot_it_is_on_once_she_founders() {
    for refuge_from in [0.0, 0.5] {
        let foundering = refuge_from == 0.0;
        let mut sim = survival_sim(None);
        sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(1.0, 0.0, 0.0), 0.0);
        let mut profile = bots::tier("normal");
        profile.survival_hunt_scale = 0.0;
        profile.refuge_from = refuge_from;
        let mut duel = BotMatch::new(sim, Arc::new(profile));
        let mut nearest = f64::INFINITY;
        let mut went_at = false;
        for _ in 0..10 * Ticks::RATE {
            duel.step();
            let seats = &duel.sim.state.seats;
            nearest = SimMath::min(nearest, seats[0].pos.distance_to(seats[1].pos));
            went_at = went_at || at_it(&duel.bot.brain);
        }

        let label = if foundering { "foundering" } else { "dry" };
        assert_eq!(
            went_at, foundering,
            "{label}: whether it went at the seat on its perch"
        );
        if foundering {
            assert!(nearest < 1.5, "and came at it");
        }
    }
}

#[test]
fn every_tier_states_its_survival_hunt_scale() {
    for name in ["easy", "normal", "hard"] {
        let profile = bots::tier(name);
        assert!(profile.problems().is_empty(), "{name} is a valid profile");
        assert!(
            (0.0..=0.5).contains(&profile.survival_hunt_scale),
            "{name} mostly leaves others be"
        );
    }
}

/// A bot already hunting a target off its perch lets it go at the shipped scale: the hysteresis
/// that keeps a chosen intent does not keep a hunt survival has scaled down.
#[test]
fn under_survival_a_hunt_off_the_perch_is_let_go() {
    let mut sim = survival_sim(Some(deck::layout("steamer")));
    sims::place(&mut sim, 0, Vec3::new(-7.0, 0.0, 3.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    let mut source = BotInputSource::new(0, bots::bot(), Arc::clone(&sim.config), None);
    source.brain.does = Intent::Hunt;
    let mut duel = BotMatch::of(sim, source);
    duel.run(Ticks::RATE);
    assert!(
        !at_it(&duel.bot.brain),
        "it no longer goes at the seat below"
    );
}

/// On the boat deck, one seat beside it and one up on the bridge, her highest deck: the easy bot
/// goes at the one on its perch, not the nearest — foundering from the start, refuge_from nothing.
#[test]
fn under_survival_a_bot_picks_its_target_on_its_perch() {
    let config = survival_config(3, Some(deck::layout("steamer")));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(1.0, 2.5, 2.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(3.0, 2.5, 2.5), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut profile = bots::tier("easy");
    profile.refuge_from = 0.0;
    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    source.next_frame(sim.state.tick);
    assert_eq!(source.brain.target, 2, "the one on its perch");
}

/// Without a spar margin, the bot throws the shove that sends its target over the railing a
/// metre off: what the two below hold it from.
#[test]
fn without_a_spar_margin_a_bot_shoves_at_the_rail() {
    assert!(shoves_at_the_rail(2, 0.0, 0.0));
}

/// Two seats left on a dry, level ship long after it went live: only the sinking ends the
/// sparring, so it holds the shove.
#[test]
fn under_survival_only_the_sinking_ends_the_sparring() {
    assert!(!shoves_at_the_rail(2, 1800.0, 2.5));
}

/// Sparring as the match goes live, with a spar margin short of the railing a metre off: a
/// survival bot spars by a shove's whole carry more, which the railing is within, so it holds it.
#[test]
fn a_survival_bot_spars_by_a_shoves_carry() {
    assert!(!shoves_at_the_rail(3, 0.0, 0.5));
}

/// Sparring, a bot going at a seat under a metre from the railing presses at another before it,
/// the deck clear behind that one: its shove goes where it pressed, and nobody goes over the side.
#[test]
fn a_sparring_bots_shove_goes_where_it_pressed() {
    let gap = (deck::rules().body_radius * 2.0) + 0.3;
    let at = Vec3::new(-6.0, 0.0, 3.1 - gap);
    let mut profile = bots::goes_at_anyone(bots::tier("normal"));
    profile.brace_read = 0.0;
    profile.mistake_rate = 0.0;
    profile.spar_margin_m = 0.5;
    profile.refuge_from = 0.0;
    let mut sim = MatchSim::create(&survival_config(3, None));
    sims::place(&mut sim, 0, at, 0.0);
    sims::place(&mut sim, 1, at + Vec3::new(gap, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 2, at + Vec3::new(0.0, 0.0, gap), 0.0);
    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    source.brain.target = 2;
    source.brain.does = Intent::Hunt;
    let mut spar = BotMatch::of(sim, source);
    let mut landed = Vec::new();
    for _ in 0..Ticks::RATE {
        for event in spar.step_events() {
            assert_ne!(event.kind, EventKind::Vaulted, "over the railing");
            if event.kind == EventKind::ShoveLanded {
                landed.push(event.target);
            }
        }
    }

    assert_eq!(landed, [1], "on the one it pressed at, and no other");
}

/// The sim turns a shove on whoever is nearest within its autoaim's cone: sparring, a bot keeps a
/// seat from the railing that far either side of its look, not only straight on.
#[test]
fn a_sparring_bot_keeps_a_seat_from_the_railing_either_side_of_its_look() {
    let forward = 0.0;
    assert!(spars_at(0.0, Vec3::new(-6.0, 0.0, 1.4), forward));
    assert!(
        !spars_at(0.0, Vec3::new(-6.0, 0.0, 2.0), forward),
        "the railing 4 m off, 30 degrees to starboard of its look"
    );
}

/// Her deck heeled past the grip angle carries a shoved body further down it: sparring, a bot
/// keeps a seat from the railing below by that much more.
#[test]
fn a_sparring_bot_keeps_a_seat_further_from_the_railing_down_a_heeled_deck() {
    let to_starboard = 90.0;
    let railing_5m_on = Vec3::new(-6.0, 0.0, -2.3);
    assert!(spars_at(0.0, railing_5m_on, to_starboard), "level");
    assert!(!spars_at(20.0, railing_5m_on, to_starboard), "heeled");
}

/// Past the stand limit nobody shoved stops short of whatever lies below: sparring, a bot throws
/// no shove there, even along the deck.
#[test]
fn a_sparring_bot_throws_no_shove_past_the_stand_limit() {
    let forward = 0.0;
    let amidships = Vec3::new(-6.0, 0.0, 0.0);
    assert!(spars_at(30.0, amidships, forward), "under it");
    assert!(!spars_at(40.0, amidships, forward), "past it");
}

/// Whether the normal bot, sparring by its tier's margin on the flat deck held at a heel (starboard
/// down), shoves at once: it stands at a point and a seat a gap before it, the way it faces.
fn spars_at(heel_deg: f64, at: Vec3, facing_deg: f64) -> bool {
    let gap = (deck::rules().body_radius * 2.0) + 0.3;
    let way = Vec2::from_angle(SimMath::deg_to_rad(facing_deg)) * gap;
    let mut profile = bots::tier("normal");
    profile.brace_read = 0.0;
    profile.mistake_rate = 0.0;
    profile.refuge_from = 0.0;
    let heeled = Some(sims::tilted(0.0, heel_deg));
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, heeled, SEED, None)));
    sims::place(&mut sim, 0, at, facing_deg);
    sims::place(&mut sim, 1, at + Vec3::new(way.x, 0.0, way.y), 0.0);
    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let frame = source.next_frame(sim.state.tick).expect("a frame");
    frame.is_held(InputFrame::SHOVE)
}

/// Whether the normal bot, a gap inboard of its target a metre from the railing, shoves within a
/// second, with `seats` in the match, `live_s` after it went live and a `spar` margin; foundering
/// from the start, it fights over the flat deck, its perch.
fn shoves_at_the_rail(seats: i32, live_s: f64, spar: f64) -> bool {
    let gap = (deck::rules().body_radius * 2.0) + 0.3;
    let target_at = Vec3::new(-6.0, 0.0, 3.0);
    let mut profile = bots::tier("normal");
    profile.brace_read = 0.0;
    profile.mistake_rate = 0.0;
    profile.spar_margin_m = spar;
    profile.refuge_from = 0.0;
    let config = survival_config(seats, None);
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, target_at - Vec3::new(0.0, 0.0, gap), 90.0);
    sims::place(&mut sim, 1, target_at, 0.0);
    if seats > 2 {
        sims::place(&mut sim, 2, Vec3::new(10.0, 0.0, -3.0), 0.0);
    }

    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let mut pressed = source
        .next_frame(sim.state.tick)
        .expect("a frame")
        .is_held(InputFrame::SHOVE);
    sim.state.tick += Ticks::from_seconds(live_s);
    for tick in 0..Ticks::RATE {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        pressed = pressed
            || source
                .next_frame(sim.state.tick + tick)
                .expect("a frame")
                .is_held(InputFrame::SHOVE);
    }

    pressed
}

// ---- BotDeckGearTests: bots round the Titanic's deck gear, her dry world held still: a bot going
// for a seat in its own zone behind a windlass or winch goes round by the floor.

const POOP: f64 = 3.3125;
const FORECASTLE: f64 = 4.3125;
const HEAD: f64 = 4.9375;
const FORWARD_WELL: f64 = 1.5625;
const BOAT_DECK: f64 = 8.375;

/// On her forecastle's port side, abreast of the steam winch.
fn by_the_winch() -> Vec3 {
    Vec3::new(102.0, FORECASTLE, -7.0)
}

/// Her head's fore end, past the cable holders and capstans.
fn head_fore_end() -> Vec3 {
    Vec3::new(127.0, HEAD, 0.0)
}

/// Abaft this the bot is out of the pocket and past the step in the house's side.
const PAST_THE_HOUSE_STEP: f64 = 30.0;

/// How near the seat it goes for a bot comes: a shove's reach, about.
const THERE: f64 = 1.6;

/// How long a walk is given.
const SECONDS: f64 = 40.0;

/// The C#'s OneTimeSetUp: the Titanic, a match of two on her, and her bots' floors.
struct Gear {
    layout: ShipLayout,
    config: Arc<MatchConfig>,
    floors: Shared<BotFloors>,
}

impl Gear {
    fn new() -> Self {
        let layout = deck::layout("titanic");
        let config = Arc::new(sims::config(2, None, 1, Some(layout.clone())));
        let floors = BotInputSource::floors_of(&config);
        Gear {
            layout,
            config,
            floors,
        }
    }

    fn dry(&self) -> Arc<ShipPose> {
        bots::dry(&self.layout)
    }

    /// Where a normal bot, lapses off, standing at a point gets to going for a seat standing at
    /// another: the first point within THERE of it, else where it stands at the end of SECONDS.
    fn bot_walk(&self, from: Vec3, at: Vec3) -> Vec3 {
        let mut sim = MatchSim::create(&self.config);
        sims::place(&mut sim, 0, from, 0.0);
        sims::place(&mut sim, 1, at, 0.0);
        bots::hold(&mut sim, &self.dry());
        let mut profile = bots::goes_at_anyone(bots::tier("normal"));
        profile.mistake_rate = 0.0;
        let source = BotInputSource::new(
            0,
            Arc::new(profile),
            Arc::clone(&self.config),
            Some(self.floors.clone()),
        );
        let mut duel = BotMatch::of(sim, source);
        for _ in 0..Ticks::from_seconds(SECONDS) {
            duel.step();
            if duel.seat().pos.distance_to(at) < THERE {
                break;
            }
        }

        duel.seat().pos
    }

    /// Where a body steered by the walk graph alone from a point gets to on its way to another —
    /// the graph's point for the next portal, then straight at it once in its zone: the first point
    /// within a body's radius of it, else where it stands at the end of SECONDS.
    fn graph_walk(&self, from: Vec3, at: Vec3) -> Vec3 {
        let config = Arc::new(sims::config(1, None, 1, Some(self.layout.clone())));
        let mut sim = MatchSim::create(&config);
        sims::place(&mut sim, 0, from, 0.0);
        bots::hold(&mut sim, &self.dry());
        let graph = self.floors.borrow_mut().graph(Up::Deck as i32, None);
        let under = sim
            .surfaces
            .borrow()
            .under(at, config.rules.step_height, Surfaces::NONE);
        let goal = graph.borrow().zone_at(at, under);
        let pose = sim.pose();
        for _ in 0..Ticks::from_seconds(SECONDS) {
            let (pos, surface) = {
                let walker = &sim.state.seats[0];
                (walker.pos, walker.surface)
            };
            if pos.distance_to(at) < config.rules.body_radius {
                break;
            }

            let mut aim = at;
            let away = graph.borrow().zone_at(pos, surface) != goal
                || sim.surfaces.borrow().is_ramp(surface);
            if away {
                let toward = graph.borrow_mut().steer(pos, surface, goal, &pose);
                if let Some(point) = toward.first() {
                    aim = *point;
                }
            }

            let move_ = Vec2::new(aim.x - pos.x, aim.z - pos.z).normalized();
            sims::step_frame(&mut sim, sims::frame(0, move_, 0, f64::NAN), 1);
        }

        sim.state.seats[0].pos
    }
}

/// The step up onto her head is 16.5 m wide: abreast of the steam winch, the walk graph's point for
/// it lies ahead along the body's own line, not on her centreline, so a body walked by the graph
/// goes up onto her head without hitting the winch.
#[test]
fn the_walk_graph_takes_a_body_up_onto_her_head_along_its_own_line() {
    let gear = Gear::new();
    let graph = gear.floors.borrow_mut().graph(Up::Deck as i32, None);
    let surfaces = graph.borrow().surfaces();
    let step = deck::rules().step_height;
    let surface = surfaces
        .borrow()
        .under(by_the_winch(), step, Surfaces::NONE);
    let under_head = surfaces
        .borrow()
        .under(head_fore_end(), step, Surfaces::NONE);
    let head = graph.borrow().zone_at(head_fore_end(), under_head);
    let point = graph
        .borrow_mut()
        .steer(by_the_winch(), surface, head, &gear.dry());
    assert_eq!(point.len(), 1, "a way up onto her head");
    assert!(
        (point[0].z - by_the_winch().z).abs() <= 0.001,
        "along its own line"
    );
    assert!(point[0].x > by_the_winch().x, "ahead of it");
    let got_to = gear.graph_walk(by_the_winch(), head_fore_end());
    assert!(
        got_to.distance_to(head_fore_end()) < 0.4,
        "at her head's fore end: at {got_to:?}"
    );
}

/// A normal bot abreast of the steam winch goes for a seat at her head's fore end, and gets there.
/// On main it stalled against the winch frame at (103.6, 4.31, -1.40).
#[test]
fn a_bot_by_the_steam_winch_goes_up_onto_her_head_for_a_seat() {
    let got_to = Gear::new().bot_walk(by_the_winch(), head_fore_end());
    assert!(
        got_to.distance_to(head_fore_end()) < THERE,
        "at the seat: at {got_to:?}"
    );
}

/// A normal bot in her forward well goes for a seat by the head of her starboard ladder. Its route
/// goes up the port ladder, and from its head the seat stands behind the steam windlass: it goes
/// round. On main it stalled on the windlass's bedplate at (92.57, 4.63, -2.02).
#[test]
fn a_bot_up_from_her_forward_well_goes_round_the_windlass_for_a_seat() {
    let in_the_forward_well = Vec3::new(77.0, FORWARD_WELL, 0.0);
    let starboard_ladder_head = Vec3::new(95.0, FORECASTLE, 6.0);
    let got_to = Gear::new().bot_walk(in_the_forward_well, starboard_ladder_head);
    assert!(
        got_to.distance_to(starboard_ladder_head) < THERE,
        "at the seat: at {got_to:?}"
    );
}

/// A normal bot on her poop to starboard goes for a seat abaft its fore rail to port, round the
/// electric winch's after end. On main it stalled between the winch and the rail at
/// (-107.03, 3.31, 0.84).
#[test]
fn a_bot_on_her_poop_goes_round_the_electric_winch_for_a_seat() {
    let poop_starboard = Vec3::new(-108.25, POOP, 4.5);
    let poop_fore_end = Vec3::new(-107.25, POOP, -3.0);
    let got_to = Gear::new().bot_walk(poop_starboard, poop_fore_end);
    assert!(
        got_to.distance_to(poop_fore_end) < THERE,
        "at the seat: at {got_to:?}"
    );
}

/// A normal bot on her boat deck goes for a seat 80 m aft, too far for a way round by the floor
/// (BotFloorWay), and walks straight into the pocket by the electric winch; making no headway
/// there (BotHeadway), it goes round by the floor and on aft.
#[test]
fn a_bot_on_her_boat_deck_comes_out_of_the_pocket_by_the_electric_winch() {
    let by_the_officers_house = Vec3::new(40.0, BOAT_DECK, -7.0);
    let raised_roof_stair_head = Vec3::new(-45.625, 9.575, -5.0625).held();
    let got_to = Gear::new().bot_walk(by_the_officers_house, raised_roof_stair_head);
    assert!(
        got_to.x < PAST_THE_HOUSE_STEP,
        "aft of the house's step: at {got_to:?}"
    );
}
