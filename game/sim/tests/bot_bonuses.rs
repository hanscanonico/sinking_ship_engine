//! Bots and bonuses, each behind its delayed view (ADR 0113).

use crate::common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, matches, sims, sinking, snapshots};
use sim::ai::bot_brain::Intent;
use sim::ai::{BotBonuses, BotInputSource, BotProfile};
use sim::bonus_rules::BonusRules;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::ship_bonus_spot::{FromStart, ShipBonusSpot};
use sim::sim_math::SimMath;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::surfaces::Surfaces;
use sim::{InputFrame, MatchSim, ShipLayout, ShipProp, Ticks, Vec2, Vec3};

/// 13 m from her cabin corridor's spot, every step 0.8 m or more above the sea as built.
fn main_deck() -> Vec3 {
    Vec3::new(-12.0, 0.0, 3.5)
}

fn aside() -> Vec3 {
    Vec3::new(4.0, 0.0, 4.2)
}

/// A metre in from the flat deck's starboard edge.
fn edge_by() -> Vec3 {
    Vec3::new(0.0, 0.0, 3.0)
}

/// The Titanic's spot in a G deck third-class room aft, 11 m under her steering gear room.
fn g_deck_cabin() -> Vec3 {
    Vec3::new(-120.5531, -11.0, -0.7937)
}

fn steering_gear() -> Vec3 {
    Vec3::new(-124.9063, 0.0, -0.0625)
}

/// Reached through the passage holding two stairs' heads and feet (#491).
fn g_deck_two_berth() -> Vec3 {
    Vec3::new(-116.8438, -11.0, 0.0)
}

fn dining_saloon() -> Vec3 {
    Vec3::new(-70.54295, -3.1875, -8.19375)
}

/// The manhole in this passage's floor runs x 71.76 to 73.76, railed along its sides.
fn firemens_passage() -> Vec3 {
    Vec3::new(85.6727, -18.1875, 0.2188)
}

fn aft_of_the_manhole() -> Vec3 {
    Vec3::new(71.2, -18.1875, -0.05)
}

fn tier(name: &str) -> BotProfile {
    let mut profile = bots::tier(name);
    profile.mistake_rate = 0.0;
    profile
}

fn tiers() -> Vec<String> {
    BotProfile::tiers(&deck::root()).unwrap()
}

/// Double life alone, none of the plan's coming (TestData.BonusRulesOf(600)).
fn double_life_rules() -> BonusRules {
    matches::bonus_rules_of(600.0, 45.0, 0.0, None)
}

fn steamer(sinking: Option<SinkScenario>) -> MatchSim {
    let calm = sinking.unwrap_or_else(sims::calm);
    let mut sim = sims::bonus_sim(
        Some(double_life_rules()),
        3,
        Some(deck::layout("steamer")),
        Some(calm),
    );
    sims::place(&mut sim, 1, aside(), 0.0);
    sims::place(&mut sim, 2, aside() + Vec3::new(2.0, 0.0, 0.0), 0.0);
    sim
}

/// BelowDecks' hold drawn out to 75 m, its spot at the fore end: room for any tier's range.
fn long_hold() -> ShipLayout {
    let mut layout = sims::below_decks(1);
    layout.rooms[0].area = Rect2::new(Vec2::new(-60.0, -3.0), Vec2::new(75.0, 6.0));
    let last = layout.platforms.len() - 1;
    layout.platforms[last].area = layout.rooms[0].area;
    layout.bonus_spots[0].point = Vec3::new(14.0, sims::HOLD_FLOOR, 0.0);
    layout
}

/// The other seats out of sight and earshot on the deck over the hold.
fn in_the_hold(sink: f64, rules: Option<BonusRules>, layout: Option<ShipLayout>) -> MatchSim {
    let playing = rules.unwrap_or_else(double_life_rules);
    let sea = sinking::scenario_of(&[[0.0, sink, 0.0, 0.0]], 0.0);
    let mut sim = sims::bonus_sim(
        Some(playing),
        3,
        Some(layout.unwrap_or_else(long_hold)),
        Some(sea),
    );
    sims::bring_aboard(&mut sim, 0, 0);
    sims::place(&mut sim, 1, Vec3::new(-12.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-12.0, 0.0, 2.0), 0.0);
    sim
}

/// Double life, kind 0, and Plain, kind 1, which no tier values (TestData.PlainKind).
fn two_kinds() -> BonusRules {
    let kinds = vec![matches::double_life(), Arc::new(matches::plain_kind())];
    matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds))
}

/// No hit, so no water in her; a match of one would end at once (an_unstruck_match_plays_on).
fn unstruck(scenario: &str) -> SinkScenario {
    let mut sinking = sinking::scenario(scenario);
    sinking.hit = None;
    sinking.explicit_hit = None;
    sinking
}

fn going(source: &BotInputSource) -> bool {
    source.brain.does == Intent::TakeBonus
}

fn shown(sim: &mut MatchSim, profile: BotProfile) -> BotInputSource {
    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    source
}

/// At its first think.
fn goes(sim: &mut MatchSim, profile: BotProfile, at: Vec3) -> bool {
    sims::place(sim, 0, at, 0.0);
    let mut source = shown(sim, profile);
    source.next_frame(sim.state.tick);
    going(&source)
}

fn spot_in(sim: &MatchSim, room: &str) -> i32 {
    let layout = &sim.config.ship;
    layout
        .bonus_spots
        .iter()
        .position(|spot| layout.rooms[spot.room as usize].name == room)
        .map_or(-1, |index| index as i32)
}

fn spot_at(sim: &MatchSim, point: Vec3) -> i32 {
    sim.config
        .ship
        .bonus_spots
        .iter()
        .position(|spot| {
            SimMath::is_equal_approx(spot.point.x, point.x)
                && SimMath::is_equal_approx(spot.point.y, point.y)
                && SimMath::is_equal_approx(spot.point.z, point.z)
        })
        .map_or(-1, |index| index as i32)
}

fn spot_point(sim: &MatchSim, spot: i32) -> Vec3 {
    sim.config.ship.bonus_spots[spot as usize].point
}

fn move_of(frame: Option<InputFrame>) -> Vec2 {
    let move_ = frame.expect("a frame").move_;
    Vec2::new(move_.x as f64, move_.y as f64)
}

fn has_bonus(sim: &MatchSim) -> bool {
    !sim.state.seats[0].bonuses.is_empty()
}

/// A room it cannot see into: the feed has told every player.
#[test]
fn a_bot_goes_below_decks_for_a_bonus_and_takes_it() {
    let mut sim = steamer(None);
    let spot = spot_in(&sim, "cabin corridor");
    sims::bring_aboard(&mut sim, spot, 0);
    sims::place(&mut sim, 0, main_deck(), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    let took = duel.until(20.0, has_bonus);
    assert!(took, "it went down and took it: at {:?}", duel.seat().pos);
    assert_eq!(duel.seat().bonuses, vec![0], "its bonus is Double life");
    assert!(duel.sim.state.bonuses.is_empty(), "gone from aboard");
}

/// A third body jams a cabin: with two nearer to a bonus and by it, a bot lets it be (ADR 0306).
#[test]
fn a_bot_lets_a_bonus_be_that_two_others_stand_nearer_to() {
    let from = Vec3::new(-6.0, 0.0, 0.0);
    let beside = [Vec3::new(-0.8, 0.0, 0.6), Vec3::new(-0.8, 0.0, -0.6)];
    let mut sim = in_the_hold(0.0, None, None);
    let spot = spot_point(&sim, 0);
    sims::place(&mut sim, 1, spot + beside[0], 0.0);
    assert!(
        goes(&mut sim, tier("normal"), spot + from),
        "one other by it is a duel"
    );

    sims::place(&mut sim, 2, spot + beside[1], 0.0);
    assert!(
        !goes(&mut sim, tier("normal"), spot + from),
        "two nearer and by it are a crowd"
    );

    sims::place(&mut sim, 0, spot + Vec3::new(-0.5, 0.0, 0.0), 0.0);
    let mut source = shown(&mut sim, tier("normal"));
    source.next_frame(sim.state.tick);
    assert!(going(&source), "the nearest of three still goes");
}

#[test]
fn a_bot_gives_a_bonus_up_once_the_water_comes_within_its_margin() {
    let profile = tier("normal");
    let probe = steamer(None);
    let spot = spot_in(&probe, "cabin corridor");
    let floor = probe.pose().above_water(spot_point(&probe, spot));

    // From 1 s to 1.5 s the sea rises to put the corridor's floor just within the margin.
    let rise = floor - (profile.bonus_margin_m - 0.05);
    let rows = [
        [0.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [1.5, rise, 0.0, 0.0],
        [600.0, rise, 0.0, 0.0],
    ];
    let mut sim = steamer(Some(sinking::scenario_of(&rows, 0.0)));
    sims::bring_aboard(&mut sim, spot, 0);
    sims::place(&mut sim, 0, main_deck(), 0.0);
    let source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    let mut duel = BotMatch::of(sim, source);
    let mut set_out = false;
    for _ in 0..Ticks::from_seconds(1.0) {
        duel.step();
        if going(&duel.bot) {
            set_out = true;
            break;
        }
    }

    assert!(set_out, "it set out, the water clear of its margin");
    let took = duel.until(15.0, has_bonus);
    assert!(
        !took,
        "it gave the bonus up once the water came within its margin"
    );
    assert!(!going(&duel.bot), "and goes for it no more");
    assert_eq!(
        duel.sim.state.bonuses.len(),
        1,
        "the bonus still aboard, its room dry"
    );
}

fn sets_out(duel: &mut BotMatch, seconds: f64) -> bool {
    for _ in 0..Ticks::from_seconds(seconds) {
        duel.step();
        if going(&duel.bot) {
            return true;
        }
    }

    false
}

#[test]
fn a_bot_heeds_the_lowest_point_of_its_way_to_a_bonus() {
    let mut profile = tier("normal");
    profile.bonus_range_m = 40.0;
    let lower_deck = Vec3::new(-2.0, -2.6, -3.2);
    let clear = steamer(None).pose().above_water(lower_deck);
    let cases = [(clear - profile.bonus_margin_m + 0.05, false), (0.0, true)];
    for (sea, goes_) in cases {
        let mut sim = steamer(Some(sinking::scenario_of(&[[0.0, sea, 0.0, 0.0]], 0.0)));
        let spot = spot_in(&sim, "port side passage");
        sims::bring_aboard(&mut sim, spot, 0);
        sims::place(&mut sim, 0, lower_deck, 0.0);
        let passage = sim.pose().above_water(spot_point(&sim, spot));
        assert!(
            passage > profile.bonus_margin_m + 1.0,
            "the passage's floor stands well clear"
        );
        let mut source = shown(&mut sim, profile.clone());
        source.next_frame(sim.state.tick);
        assert_eq!(going(&source), goes_, "the sea {sea} m up her");
    }
}

/// By its floor's lowest corner: listed 4° to port, the engine room's port side is within margin.
#[test]
fn a_bot_heeds_the_floor_of_every_room_on_its_way() {
    let mut profile = tier("normal");
    profile.bonus_margin_m = 0.75;
    let hall = Vec3::new(-2.5, 0.0, 2.2);
    for (heel, goes_) in [(-4.0, false), (0.0, true)] {
        let mut sim = steamer(Some(sinking::scenario_of(&[[0.0, -0.1, 0.0, heel]], 0.0)));
        let spot = spot_in(&sim, "cabin corridor");
        sims::bring_aboard(&mut sim, spot, 0);
        sims::place(&mut sim, 0, hall, 0.0);
        let corridor = sim.pose().above_water(spot_point(&sim, spot));
        assert!(
            corridor > profile.bonus_margin_m,
            "the corridor stands clear"
        );
        let mut source = shown(&mut sim, profile.clone());
        source.next_frame(sim.state.tick);
        assert_eq!(going(&source), goes_, "listed {heel}°");
    }
}

/// It counts by the water in her, not by the sea outside.
#[test]
fn a_bot_goes_for_a_bonus_in_a_dry_room_below_the_sea() {
    let engine_room = Vec3::new(-1.675, -2.6, 0.0);
    for name in tiers() {
        let mut dry = steamer(Some(unstruck("steamer_open_sea")));
        let spot = spot_in(&dry, "stokehold");
        sims::bring_aboard(&mut dry, spot, 0);
        let at = spot_point(&dry, spot);
        assert!(
            dry.pose().above_water(at) < 0.0,
            "the stokehold's floor is below the sea"
        );
        assert_eq!(
            dry.pose().above_water_held(at),
            f64::INFINITY,
            "and no water is in her"
        );
        assert!(goes(&mut dry, tier(&name), engine_room), "{name} sets out");
    }

    let mut sim = steamer(Some(unstruck("steamer_open_sea")));
    let spot = spot_in(&sim, "stokehold");
    sims::bring_aboard(&mut sim, spot, 0);
    sims::place(&mut sim, 0, engine_room, 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    let took = duel.until(20.0, has_bonus);
    assert!(took, "it went down and took it: at {:?}", duel.seat().pos);
}

/// The tests here need their bots to act in a match still running.
#[test]
fn an_unstruck_match_plays_on() {
    for mut sim in [steamer(Some(unstruck("steamer_open_sea"))), titanic_dry()] {
        for _ in 0..Ticks::from_seconds(60.0) {
            sim.step(&[None, None, None]);
        }

        assert!(!sim.is_over(), "still running a minute in");
    }
}

fn titanic_dry() -> MatchSim {
    sims::bonus_sim(
        Some(double_life_rules()),
        3,
        Some(deck::layout("titanic")),
        Some(unstruck("titanic_open_sea")),
    )
}

/// Range grows with her hull (BotProfile.BonusRange): a 55 m walk, past the steamer's 25 m.
#[test]
fn a_bot_on_the_titanic_goes_for_a_bonus_far_below_decks() {
    let mut sim = titanic_dry();
    let spot = spot_at(&sim, g_deck_cabin());
    assert_ne!(spot, -1, "a spot there");
    sims::bring_aboard(&mut sim, spot, 0);
    assert!(
        sim.pose().above_water(g_deck_cabin()) < 0.0,
        "her G deck is below the sea"
    );
    assert_eq!(
        sim.pose().above_water_held(g_deck_cabin()),
        f64::INFINITY,
        "and no water is in her"
    );
    sims::place(&mut sim, 0, steering_gear(), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    assert!(sets_out(&mut duel, 1.0), "it sets out");
    let took = duel.until(40.0, has_bonus);
    assert!(took, "it went down and took it: at {:?}", duel.seat().pos);
}

/// The head of the stair down to her after hold stands between it and the door.
#[test]
fn a_bot_on_the_titanic_goes_round_the_stairs_in_a_passage_for_a_bonus() {
    let mut sim = titanic_dry();
    let spot = spot_at(&sim, g_deck_two_berth());
    assert_ne!(spot, -1, "a spot there");
    sims::bring_aboard(&mut sim, spot, 0);
    assert_eq!(
        sim.pose().above_water_held(g_deck_two_berth()),
        f64::INFINITY,
        "no water is in her"
    );
    sims::place(&mut sim, 0, steering_gear(), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    assert!(sets_out(&mut duel, 1.0), "it sets out");
    let took = duel.until(40.0, has_bonus);
    assert!(
        took,
        "it went round the stairs and took it: at {:?}",
        duel.seat().pos
    );
}

#[test]
fn a_bot_walks_round_a_manhole_in_its_floor_to_a_bonus() {
    let mut sim = titanic_dry();
    let spot = spot_at(&sim, firemens_passage());
    assert_ne!(spot, -1, "a spot there");
    sims::bring_aboard(&mut sim, spot, 0);
    sims::place(&mut sim, 0, aft_of_the_manhole(), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    assert!(sets_out(&mut duel, 1.0), "it sets out");
    let mut lowest = f64::INFINITY;
    for _ in 0..Ticks::from_seconds(20.0) {
        duel.step();
        lowest = SimMath::min(lowest, duel.seat().pos.y);
        if has_bonus(&duel.sim) {
            break;
        }
    }

    assert!(has_bonus(&duel.sim), "it took it: at {:?}", duel.seat().pos);
    assert!(
        (lowest - firemens_passage().y).abs() <= 0.05,
        "never down the manhole"
    );
}

/// Seat 0 walked along `walk` until `past` along it, then handed to its bot (C#'s `Walked`).
struct Walked {
    sim: MatchSim,
    bot: BotInputSource,
    walk: Vec2,
    past: f64,
    handed: bool,
}

impl Walked {
    fn step(&mut self) {
        if self.sim.is_over() {
            return;
        }

        let tick = self.sim.state.tick;
        let body = &self.sim.state.seats[0];
        self.handed = self.handed || Vec2::new(body.pos.x, body.pos.z).dot(self.walk) >= self.past;
        let frame = if self.handed {
            self.bot.next_frame(tick)
        } else {
            let stick = InputFrame::quantize(self.walk);
            Some(InputFrame::new(
                0,
                tick,
                stick,
                0,
                InputFrame::quantize_yaw(self.walk.angle()),
            ))
        };
        let mut frames = vec![None; self.sim.config.seats as usize];
        frames[0] = frame;
        self.sim.step(&frames);
        let snapshot = self.sim.snapshot();
        self.bot.observe(&snapshot, &self.sim.pose());
    }

    fn until(&mut self, seconds: f64, done: impl Fn(&Walked) -> bool) -> bool {
        for _ in 0..Ticks::from_seconds(seconds) {
            self.step();
            if done(self) {
                return true;
            }
        }

        false
    }
}

/// Rather than circling it behind its lagging view.
#[test]
fn a_bot_walking_past_a_bonus_turns_in_and_takes_it() {
    let mut layout = long_hold();
    let spot_at_ = Vec3::new(-20.0, sims::HOLD_FLOOR, 0.0);
    layout.bonus_spots[0].point = spot_at_;
    for passing in [
        Vec2::new(1.2, -1.0),
        Vec2::new(1.2, 0.0),
        Vec2::new(1.5, -0.5),
    ] {
        let mut sim = in_the_hold(0.0, None, Some(layout.clone()));
        sims::place(
            &mut sim,
            0,
            spot_at_ + Vec3::new(-10.0, 0.0, passing.x),
            0.0,
        );
        let mut bot =
            BotInputSource::new(0, Arc::new(tier("normal")), Arc::clone(&sim.config), None);
        let snapshot = sim.snapshot();
        bot.observe(&snapshot, &sim.pose());
        let mut walked = Walked {
            sim,
            bot,
            walk: Vec2::new(1.0, 0.0),
            past: spot_at_.x + passing.y,
            handed: false,
        };
        assert!(walked.until(3.0, |walked| walked.handed), "walked there");
        let took = walked.until(1.0, |walked| has_bonus(&walked.sim));
        let at = walked.sim.state.seats[0].pos;
        assert!(
            took,
            "{} m off, from {} m: took it, at {at:?}",
            passing.x, passing.y
        );
    }
}

/// A room's area runs to the middle of its walls, past her cells at the shell.
#[test]
fn a_bot_reads_a_room_at_her_shell_by_where_a_body_stands() {
    let mut sim = titanic_dry();
    let spot = spot_in(&sim, "CO2 evaporator room");
    assert_ne!(spot, -1, "a spot there");
    let layout = Arc::clone(&sim.config.ship);
    let room = layout.bonus_spots[spot as usize].room;
    let area = layout.rooms[room as usize].area;
    let corner = Vec3::new(
        area.position.x,
        layout.rooms[room as usize].floor_height,
        area.position.y,
    );
    let shell = layout
        .structure
        .as_ref()
        .unwrap()
        .half_breadth(corner.x, corner.y, -1);
    assert!(
        corner.z.abs() > shell - sim.config.rules.body_radius,
        "a corner of its area at her shell"
    );
    sims::bring_aboard(&mut sim, spot, 0);
    let profile = tier("normal");
    let bonuses = BotBonuses::new(
        0,
        Arc::new(profile.clone()),
        Arc::clone(&sim.config.rules),
        Arc::clone(&layout),
        sim.config.bonus_rules.clone(),
    );
    let at = layout.bonus_spots[spot as usize].point;
    assert_eq!(
        bonuses.floor_held(room, at, &sim.pose()),
        f64::INFINITY,
        "where a body stands in it, dry"
    );
    assert!(
        goes(&mut sim, profile, dining_saloon()),
        "a bot in the dining saloon sets out"
    );
}

#[test]
fn a_bot_keeps_out_of_a_room_below_the_sea_with_water_in_it() {
    let engine_room = Vec3::new(-1.675, -2.6, 0.0);
    let mut sinking = sinking::scenario("steamer_open_sea");
    sinking.explicit_hit = Some(Arc::new(sinking::explicit_hit(
        1, -2.0, 19.0, 1.0, 0.05, 1.5,
    )));
    let sim = steamer(Some(sinking));
    let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
    duel.run(Ticks::from_seconds(8.0));
    let mut sim = duel.sim;
    let spot = spot_in(&sim, "stokehold");
    sims::bring_aboard(&mut sim, spot, 0);
    let held = sim.pose().above_water_held(spot_point(&sim, spot));
    assert!(held < 0.0, "the stokehold has water over its floor");
    for name in tiers() {
        assert!(
            !goes(&mut sim, tier(&name), engine_room),
            "{name} stays out"
        );
    }
}

#[test]
fn a_bot_sees_a_bonus_only_as_old_as_its_view() {
    let profile = tier("normal");
    let mut sim = in_the_hold(-1.0, None, None);
    sims::place(&mut sim, 0, Vec3::new(9.0, sims::HOLD_FLOOR, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(13.1, sims::HOLD_FLOOR, 0.0), 0.0);
    let mut source = shown(&mut sim, profile.clone());
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, InputFrame::GRAB, f64::NAN),
        1,
    );
    assert_eq!(sim.state.seats[1].bonuses, vec![0], "seat 1 took it");
    for _ in 0..profile.reaction_ticks - 1 {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        sims::step_ticks(&mut sim, 1);
    }

    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let move_ = move_of(source.next_frame(sim.state.tick));
    assert_eq!(source.brain.does, Intent::TakeBonus, "still aboard to it");
    assert!(move_.x > 0.0, "it walks on for the bonus it saw");
    for _ in 0..profile.think_period {
        sims::step_ticks(&mut sim, 1);
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        source.next_frame(sim.state.tick);
    }

    assert_ne!(
        source.brain.does,
        Intent::TakeBonus,
        "gone, once its view shows it"
    );
}

/// A Grab press that reaches no bonus lets go of what the hands hold.
#[test]
fn a_bot_holding_a_ring_presses_for_a_bonus_only_once_its_view_has_it_in_reach() {
    let ring: ShipProp = deck::lifebuoy(Vec3::new(0.0, sims::HOLD_FLOOR, 0.0), -1);
    for holding in [false, true] {
        let layout = deck::crated(vec![ring.clone()], Some(long_hold()));
        let mut sim = in_the_hold(-1.0, None, Some(layout));
        sims::place(&mut sim, 0, Vec3::new(12.65, sims::HOLD_FLOOR, 0.0), 0.0);
        sim.state.seats[0].vel = Vec3::new(2.0, 0.0, 0.0);
        if holding {
            sims::hand(&mut sim, 0, 0);
        }

        let mut source = shown(&mut sim, tier("normal"));
        let frame = source.next_frame(sim.state.tick).expect("a frame");
        assert_eq!(source.brain.does, Intent::TakeBonus);
        assert_eq!(
            frame.is_held(InputFrame::GRAB),
            !holding,
            "a ring in its hands: {holding}"
        );
    }
}

#[test]
fn a_bot_drops_a_bonus_gone_though_nothing_else_scores() {
    let mut profile = tier("normal");
    profile.wander_weight = 0.0;
    profile.hunt_weight = 0.0;
    profile.lineup_weight = 0.0;
    let ticks = profile.reaction_ticks + profile.think_period + 1;
    let mut sim = in_the_hold(-1.0, None, None);
    sims::place(&mut sim, 0, Vec3::new(9.0, sims::HOLD_FLOOR, 0.0), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(profile));
    duel.step();
    assert_eq!(
        duel.bot.brain.does,
        Intent::TakeBonus,
        "it goes for the bonus"
    );
    duel.sim.state.bonuses.clear();
    duel.run(ticks);
    assert_eq!(duel.bot.brain.does, Intent::SeekHigh, "gone, it is dropped");
}

/// A short drop on its way, off a stair's side or a deck's edge (#596).
#[test]
fn a_bot_keeps_its_bonus_through_a_think_that_sees_it_in_the_air() {
    let profile = tier("normal");
    let ticks = profile.reaction_ticks + (2 * profile.think_period);
    let mut sim = in_the_hold(-1.0, None, None);
    sims::place(&mut sim, 0, Vec3::new(9.0, sims::HOLD_FLOOR, 0.0), 0.0);
    let mut source = BotInputSource::new(0, Arc::new(profile), Arc::clone(&sim.config), None);
    for tick in 0..ticks {
        let mut seen: Snapshot = (*sim.snapshot()).clone();
        if tick > 0 {
            let mut seats = (*snapshots::seats(&seen)).clone();
            let mut me: Snapshot = (*seats[0]).clone();
            me.insert("state".into(), SnapValue::Int(PlayerBody::Airborne as i32));
            me.insert("surface".into(), SnapValue::Int(Surfaces::NONE));
            seats[0] = Arc::new(me);
            seen.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
        }

        source.observe(&Arc::new(seen), &sim.pose());
        let frame = source.next_frame(sim.state.tick).expect("a frame");
        assert_eq!(source.brain.does, Intent::TakeBonus, "at tick {tick}");
        assert!(
            frame.move_.x > 0,
            "it walks on for the bonus at tick {tick}"
        );
        sims::step_frame(&mut sim, frame, 1);
    }
}

#[test]
fn each_tier_goes_only_while_its_margin_holds() {
    let near = Vec3::new(11.0, sims::HOLD_FLOOR, 0.0);
    let freeboard = deck::layout("flat_deck").freeboard;
    for name in tiers() {
        let profile = tier(&name);
        for (over, goes_) in [(0.05, true), (-0.05, false)] {
            let floor = profile.bonus_margin_m + over;
            let mut sim = in_the_hold(freeboard + sims::HOLD_FLOOR - floor, None, None);
            let above = sim.pose().above_water(spot_point(&sim, 0));
            assert!(
                (above - floor).abs() <= 1e-3,
                "{name}: the hold's floor {floor} m up"
            );
            assert_eq!(
                goes(&mut sim, profile.clone(), near),
                goes_,
                "{name}, its floor {floor} m up"
            );
        }
    }
}

#[test]
fn each_tier_goes_only_within_its_range() {
    for name in tiers() {
        let profile = tier(&name);
        let range_m = profile.bonus_range_m;
        for (off, goes_) in [(range_m * 0.9, true), (range_m + 0.5, false)] {
            let at = Vec3::new(14.0 - off, sims::HOLD_FLOOR, 0.0);
            assert_eq!(
                goes(&mut in_the_hold(-1.0, None, None), profile.clone(), at),
                goes_,
                "{name}, {off} m off"
            );
        }
    }
}

/// ADR 0610.
#[test]
fn each_tier_goes_farther_for_one_below_from_the_start() {
    for name in tiers() {
        let profile = tier(&name);
        let wider = profile.bonus_range_m * (1.0 + profile.below_range_share);
        assert!(wider > profile.bonus_range_m, "{name}");
        for (off, goes_) in [(profile.bonus_range_m + 0.5, true), (wider + 0.5, false)] {
            let at = Vec3::new(14.0 - off, sims::HOLD_FLOOR, 0.0);
            let mut layout = long_hold();
            if !layout.rooms[0].area.has_point(Vec2::new(at.x, at.z)) {
                continue;
            }

            layout.bonus_spots[0].from_start = FromStart::Also;
            assert_eq!(
                goes(
                    &mut in_the_hold(-1.0, None, Some(layout)),
                    profile.clone(),
                    at
                ),
                goes_,
                "{name}, {off} m off"
            );
        }
    }
}

fn worth(
    rules: &BonusRules,
    first: f64,
    second: f64,
) -> Vec<(Arc<sim::bonus_kind::BonusKind>, f64)> {
    vec![
        (Arc::clone(&rules.kinds[0]), first),
        (Arc::clone(&rules.kinds[1]), second),
    ]
}

/// Bonuses add up, so one more of a kind it holds is still worth something.
#[test]
fn a_bot_goes_for_one_more_of_a_kind_it_has() {
    let rules = two_kinds();
    let mut profile = tier("normal");
    profile.bonus_worth = worth(&rules, 1.0, 0.5);
    let near = Vec3::new(11.0, sims::HOLD_FLOOR, 0.0);

    // Its own bonuses, the kind aboard (0 Double life, 1 Plain), whether it goes.
    let cases: [(&[i32], i32, bool); 7] = [
        (&[], 1, true),
        (&[1], 0, true),
        (&[0], 1, true),
        (&[0], 0, true),
        (&[0, 0], 0, true),
        (&[0, 0], 1, true),
        (&[0, 0, 0], 0, true),
    ];
    for (own, aboard, goes_) in cases {
        let mut sim = in_the_hold(-1.0, Some(rules.clone()), None);
        sim.state.bonuses[0].kind = aboard;
        sim.state.seats[0].bonuses = own.to_vec();
        assert_eq!(
            goes(&mut sim, profile.clone(), near),
            goes_,
            "its own {own:?}, aboard {aboard}"
        );
    }

    let mut plain = in_the_hold(-1.0, Some(rules), None);
    plain.state.bonuses[0].kind = 1;
    assert!(
        !goes(&mut plain, tier("normal"), near),
        "a kind its tier leaves out, never"
    );
}

#[test]
fn a_bot_weighs_a_bonus_against_the_walk_to_it() {
    let rules = two_kinds();
    let mut profile = tier("normal");
    profile.bonus_worth = worth(&rules, 1.0, 0.6);
    profile.bonus_range_m = 25.0;

    // The Double life's distance fore, and its way: fore, or aft for the Plain a metre aft.
    for (off, way) in [(5.0, 1), (24.0, -1)] {
        let mut layout = long_hold();
        let bot_at = Vec3::new(14.0 - off, sims::HOLD_FLOOR, 0.0);
        layout.bonus_spots.push(ShipBonusSpot {
            point: bot_at - Vec3::new(1.0, 0.0, 0.0),
            room: 0,
            ..ShipBonusSpot::default()
        });
        let mut sim = in_the_hold(-1.0, Some(rules.clone()), Some(layout));
        sims::bring_aboard(&mut sim, 1, 1);
        sims::place(&mut sim, 0, bot_at, 0.0);
        let mut source = shown(&mut sim, profile.clone());
        let move_ = move_of(source.next_frame(sim.state.tick));
        assert_eq!(source.brain.does, Intent::TakeBonus, "{off} m");
        let sign = if move_.x > 0.0 {
            1
        } else if move_.x < 0.0 {
            -1
        } else {
            0
        };
        assert_eq!(sign, way, "the Double life {off} m off");
    }
}

/// The trawler's engine room read as sea: its corners lay in a crack in her hull (ADR 0610).
#[test]
fn a_bot_reads_every_room_of_a_whole_ship_as_dry() {
    let mut wet = Vec::new();
    for ship in ["barque", "ferry", "freighter", "steamer", "trawler", "tug"] {
        let layout = Arc::new(deck::layout(ship));
        let sinking = unstruck(&format!("{ship}_open_sea"));
        let config = sims::config(1, Some(sinking), 1, Some((*layout).clone()));
        let bonuses = BotBonuses::new(
            0,
            Arc::new(tier("normal")),
            Arc::new(deck::rules()),
            Arc::clone(&layout),
            Some(Arc::new(double_life_rules())),
        );
        let pose = config.schedule().pose_at(0);
        for (index, room) in layout.rooms.iter().enumerate() {
            let held = bonuses.floor_held(index as i32, Vec3::ZERO, &pose);
            if held < 0.0 {
                wet.push(format!("{ship}'s {}: {held:.2}", room.name));
            }
        }
    }
    assert_eq!(wet, Vec::<String>::new());
}

#[test]
fn each_spare_meter_counts() {
    let rules = double_life_rules();
    let layout = sims::below_decks(1);
    let bonuses = BotBonuses::new(
        0,
        Arc::new(tier("normal")),
        Arc::new(deck::rules()),
        Arc::new(layout),
        Some(Arc::new(rules)),
    );
    let meter = deck::rules().cold_meter;
    let helds: [&[i32]; 3] = [&[], &[0], &[0, 0]];
    for held in helds {
        let mut me = Snapshot::new();
        me.insert("bonuses".into(), SnapValue::Ints(Arc::new(held.to_vec())));
        assert_eq!(bonuses.spare(&me), meter * held.len() as f64, "{held:?}");
    }
}

/// Its spare is a whole meter more of cold (MatchVerdict.ColdLeft).
#[test]
fn a_swimmer_with_a_spare_meter_swims_for_a_way_out_only_it_can_reach() {
    let rules = deck::rules();
    let off = 4.0 + (rules.cold_meter * rules.swim_speed * 1.6);
    let layout = sims::low_deck(rules.climb_reach * 0.5);
    for spare in [false, true] {
        let mut sim = sims::bonus_sim(Some(double_life_rules()), 2, Some(layout.clone()), None);
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, off), 0.0);
        if spare {
            sim.state.seats[0].bonuses = vec![0];
        }

        let mut source = shown(&mut sim, tier("normal"));
        let move_ = move_of(source.next_frame(sim.state.tick));
        if spare {
            assert!(
                move_.y < 0.0,
                "with a spare meter: for the deck, {off} m off"
            );
        } else {
            assert_eq!(move_, Vec2::ZERO, "without: nowhere it could reach");
        }
    }
}

/// Its swim reads the reach off its seat's rules, not the brawl rules (#316).
#[test]
fn a_swimmer_with_strong_arms_swims_for_a_way_out_only_it_can_reach() {
    let layout = sims::low_deck(matches::strong_arms().climb_reach - 0.05);
    assert!(
        layout.freeboard > deck::rules().climb_reach,
        "past the brawl rules' reach"
    );
    for strong in [false, true] {
        let mut sim = sims::kind_sim(matches::strong_arms(), strong, 2, layout.clone(), None);
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
        let mut source = shown(&mut sim, tier("normal"));
        let move_ = move_of(source.next_frame(sim.state.tick));
        if strong {
            assert!(move_.y < 0.0, "with Strong arms: for the deck");
        } else {
            assert_eq!(move_, Vec2::ZERO, "without: nowhere it could climb onto");
        }
    }
}

/// The flat deck without railings (TestData.OpenDeck), clear of the sea, listed starboard down.
fn listing_alone(heel_deg: f64, sure: bool) -> MatchSim {
    let mut open = deck::layout("flat_deck");
    open.railings = Vec::new();
    let sinking = sims::tilted(0.0, heel_deg);
    let mut sim = sims::kind_sim(matches::sure_footing(), sure, 1, open, Some(sinking));
    sims::place(&mut sim, 0, edge_by(), 0.0);
    sim
}

/// It reads its own grip angle, not the brawl rules' (BotFooting.Slides).
#[test]
fn a_sure_footed_bot_holds_its_ground_on_a_deck_it_can_stand_on() {
    let heel = matches::sure_footing().grip_angle_deg - 2.0;
    let edge = deck::layout("flat_deck").platforms[0].area.end().y;
    let margin = tier("normal").edge_margin_m;
    for sure in [false, true] {
        let sim = listing_alone(heel, sure);
        let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
        let mut recovered = false;

        let mut highest = f64::INFINITY;
        let mut slid_to = f64::NEG_INFINITY;
        for _ in 0..2 * Ticks::RATE {
            duel.step();
            recovered = recovered || duel.bot.brain.does == Intent::Recover;
            let z = duel.seat().pos.z;
            highest = SimMath::min(highest, z);
            if highest < edge - margin {
                slid_to = SimMath::max(slid_to, z);
            }
        }

        let bot = duel.seat();
        let what = format!("Sure footing {sure}");
        assert_eq!(bot.body, PlayerBody::Grounded, "{what}: on her deck");
        assert_eq!(recovered, !sure, "{what}: fled up the slope");
        if sure {
            assert_eq!(bot.vel, Vec3::ZERO, "{what}: standing");
            assert!(
                edge - bot.pos.z < margin + 0.5,
                "{what}: a stride out of its margin"
            );
        } else {
            assert!(highest < edge_by().z - 1.0, "{what}: well up the slope");
            assert!(
                slid_to < edge - margin,
                "{what}: never back in its margin once out"
            );
        }
    }
}

/// Standing idle there, the deck would slide it back over the edge.
#[test]
fn a_sure_footed_bot_stays_aboard_a_deck_it_can_walk_but_not_grip() {
    let sure_footing = matches::sure_footing();
    let edge = deck::layout("flat_deck").platforms[0].area.end().y;
    let mut heel = sure_footing.grip_angle_deg + 4.0;
    while heel < sure_footing.stand_limit_deg {
        let sim = listing_alone(heel, true);
        let mut duel = BotMatch::new(sim, Arc::new(tier("normal")));
        duel.run(4 * Ticks::RATE);
        let bot = duel.seat();
        let what = format!("at {heel}°");
        assert_eq!(bot.body, PlayerBody::Grounded, "{what}: on her deck");
        assert!(bot.pos.z < edge, "{what}: inside her low edge");
        heel += 2.0;
    }
}

/// ADR 0105.
#[test]
fn a_swimming_bot_swims_for_a_bonus_afloat_and_takes_it() {
    let profile = tier("normal");
    assert!(
        profile.bonus_swim_m > 3.0,
        "the normal tier swims some way for one"
    );
    let layout = sims::low_deck(deck::rules().climb_reach * 0.5);
    let afloat_at = |sim: &mut MatchSim, at: Vec3| {
        let sea = sim.pose().water_height(at);
        let id = sim.state.next_bonus_id();
        sim.state.bonuses.push(sim::bonus_state::BonusState::loose(
            0,
            id,
            0,
            at.with_y(sea),
            true,
        ));
    };
    for (off, goes_) in [(3.0, true), (profile.bonus_swim_m + 2.0, false)] {
        let mut sim = sims::bonus_sim(Some(double_life_rules()), 2, Some(layout.clone()), None);
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
        afloat_at(&mut sim, Vec3::new(0.0, 0.0, 6.0 + off));
        let mut source = shown(&mut sim, profile.clone());
        let move_ = move_of(source.next_frame(sim.state.tick));
        if goes_ {
            assert!(
                move_.y > 0.0,
                "{off} m off her side: for the bonus, {move_:?}"
            );
        } else {
            assert!(move_.y < 0.0, "{off} m off: for her deck, {move_:?}");
        }
    }

    let mut sim = sims::bonus_sim(Some(double_life_rules()), 2, Some(layout), None);
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    afloat_at(&mut sim, Vec3::new(0.9, 0.0, 6.0));
    let mut source = shown(&mut sim, profile);
    let frame = source.next_frame(sim.state.tick).expect("a frame");
    assert_ne!(frame.buttons & InputFrame::GRAB, 0, "in reach: a press");
}

fn with_finder() -> BonusRules {
    let kinds = vec![matches::double_life(), matches::bonus_kind_named("finder")];
    matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds))
}

/// A Finder widens the range by the tier's finder share (ADR 0111).
#[test]
fn a_bot_holding_a_finder_goes_farther_for_a_bonus() {
    for name in tiers() {
        let profile = tier(&name);
        let off = profile.bonus_range_m + 0.5;
        assert!(profile.finding(1) * profile.bonus_range_m > off + 1.0);
        for finders in [0, 1] {
            let mut sim = in_the_hold(-1.0, Some(with_finder()), None);
            sim.state.seats[0].bonuses = vec![1; finders];
            let at = Vec3::new(14.0 - off, sims::HOLD_FLOOR, 0.0);
            assert_eq!(
                goes(&mut sim, profile.clone(), at),
                finders == 1,
                "{name}, {off} m off, {finders} Finder"
            );
        }
    }
}

/// A Double life held besides, so its cold lasts the swim there.
#[test]
fn a_swimmer_holding_a_finder_swims_farther_for_a_bonus_afloat() {
    let profile = tier("normal");
    let off = profile.bonus_swim_m + 2.0;
    assert!(profile.finding(1) * profile.bonus_swim_m > off + 0.5);
    let layout = sims::low_deck(deck::rules().climb_reach * 0.5);
    for finders in [0, 1] {
        let mut sim = sims::bonus_sim(Some(with_finder()), 2, Some(layout.clone()), None);
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
        sim.state.seats[0].bonuses = [vec![0], vec![1; finders]].concat();
        let at = Vec3::new(0.0, 0.0, 6.0 + off);
        let sea = sim.pose().water_height(at);
        let id = sim.state.next_bonus_id();
        sim.state.bonuses.push(sim::bonus_state::BonusState::loose(
            0,
            id,
            0,
            at.with_y(sea),
            true,
        ));
        let mut source = shown(&mut sim, profile.clone());
        let move_ = move_of(source.next_frame(sim.state.tick));
        assert_eq!(
            move_.y > 0.0,
            finders == 1,
            "{finders} Finder, {off} m off: {move_:?}"
        );
    }
}

/// A bonus knocked loose settles 1 s; its loser and knocker wait 3 s (ADR 0113).
fn settling() -> BonusRules {
    BonusRules {
        loose_settle: 1.0,
        loser_waits: 3.0,
        knocker_waits: 3.0,
        ..double_life_rules()
    }
}

fn knocked_before_it(loser: i32, knocker: i32) -> BotMatch {
    let mut sim = in_the_hold(0.0, Some(settling()), None);
    sim.state.bonuses.clear();
    let at = Vec3::new(4.0, sims::HOLD_FLOOR, 0.0);
    let id = sim.state.next_bonus_id();
    let mut bonus = sim::bonus_state::BonusState::loose(0, id, 0, at, false);
    bonus.loosed = sim.state.tick;
    bonus.loser = loser;
    bonus.knocker = knocker;
    sim.state.bonuses.push(bonus);
    sims::place(&mut sim, 0, at - Vec3::new(2.0, 0.0, 0.0), 0.0);
    BotMatch::new(sim, Arc::new(tier("normal")))
}

/// The tick it took one, and whether it pressed Grab before `open`.
fn took_by(duel: &mut BotMatch, seconds: f64, open: i32) -> (Option<i32>, bool) {
    let mut early = false;
    let end = duel.sim.state.tick + Ticks::from_seconds(seconds);
    while duel.sim.state.tick < end {
        let tick = duel.sim.state.tick;
        let frame = duel.bot.next_frame(tick);
        let grabs = frame.is_some_and(|frame| frame.buttons & InputFrame::GRAB != 0);
        early |= grabs && tick < open;
        let mut frames = vec![None; duel.sim.config.seats as usize];
        frames[0] = frame;
        duel.sim.step(&frames);
        let snapshot = duel.sim.snapshot();
        duel.bot.observe(&snapshot, &duel.sim.pose());
        if has_bonus(&duel.sim) {
            return (Some(tick), early);
        }
    }

    (None, early)
}

#[test]
fn a_bot_closes_in_on_a_bonus_knocked_loose_and_takes_it_once_settled() {
    let mut duel = knocked_before_it(1, 2);
    let open = duel.sim.state.bonuses[0].loosed + Ticks::from_seconds(1.0);
    duel.bot.next_frame(duel.sim.state.tick);
    assert!(going(&duel.bot), "it goes for it at once");
    let (took, early) = took_by(&mut duel, 3.0, open);
    assert!(!early, "no Grab pressed while it settles");
    let took = took.expect("taken");
    assert!(
        took >= open && took < open + Ticks::from_seconds(0.5),
        "taken as it settles: tick {took}, open at {open}"
    );
}

#[test]
fn a_bot_lets_a_bonus_it_lost_or_knocked_loose_lie_out_its_wait() {
    for (loser, knocker) in [(0, 1), (1, 0)] {
        let mut duel = knocked_before_it(loser, knocker);
        let open = duel.sim.state.bonuses[0].loosed + Ticks::from_seconds(3.0);
        duel.bot.next_frame(duel.sim.state.tick);
        assert!(!going(&duel.bot), "{loser}, {knocker}: it lets it lie");
        let (took, early) = took_by(&mut duel, 6.0, open);
        assert!(!early, "{loser}, {knocker}: no Grab pressed while it waits");
        let took = took.expect("taken once its wait is over");
        assert!(
            took >= open,
            "{loser}, {knocker}: tick {took}, open at {open}"
        );
    }
}

/// Each time it left off (a brace at a windup) its count began again: it never gave the bonus up.
#[test]
fn a_bot_held_off_a_bonus_gives_it_up_though_it_leaves_off_now_and_then() {
    let profile = tier("normal");
    let mut duel = knocked_before_it(1, 2);
    let start = duel.seat().pos - Vec3::new(2.0, 0.0, 0.0);
    let behind = start - Vec3::new(1.1, 0.0, 0.0);
    let every = Ticks::from_seconds(profile.bonus_give_up_s * 0.5);
    let mut went = 0;
    let mut left_off = 0;
    for step in 0..Ticks::from_seconds(profile.bonus_give_up_s * 4.0) {
        sims::place(&mut duel.sim, 0, start, 0.0);
        sims::place(&mut duel.sim, 1, behind, 0.0);
        let tick = duel.sim.state.tick;
        let mut frames = vec![None; duel.sim.config.seats as usize];
        frames[0] = duel.bot.next_frame(tick);
        let shove = if step % every == every - 1 {
            InputFrame::SHOVE
        } else {
            0
        };
        frames[1] = Some(InputFrame::new(
            1,
            tick,
            sim::vec2i::Vec2i::new(0, 0),
            shove,
            0,
        ));
        duel.sim.step(&frames);
        let snapshot = duel.sim.snapshot();
        duel.bot.observe(&snapshot, &duel.sim.pose());
        if going(&duel.bot) {
            went += 1;
        } else if went > 0 && went < Ticks::from_seconds(profile.bonus_give_up_s) {
            left_off += 1;
        }
    }

    assert!(left_off > 0, "it left off going for it before giving it up");
    assert!(
        went < Ticks::from_seconds(profile.bonus_give_up_s * 2.0),
        "it went for it {went} ticks of four give-ups' worth and never let it be"
    );
}

/// No nearer for `bonus_give_up_s`, it lets it be for `bonus_forsake_s` (ADR 0113).
#[test]
fn a_bot_held_off_a_bonus_lets_it_be_a_while() {
    let profile = tier("normal");
    assert!(profile.bonus_give_up_s > 0.0 && profile.bonus_forsake_s > 0.0);
    let mut duel = knocked_before_it(1, 2);
    let start = duel.seat().pos - Vec3::new(2.0, 0.0, 0.0);
    let held = |duel: &mut BotMatch, seconds: f64| {
        for _ in 0..Ticks::from_seconds(seconds) {
            sims::place(&mut duel.sim, 0, start, 0.0);
            duel.step();
        }
    };
    held(&mut duel, 1.0);
    assert!(going(&duel.bot), "it goes for it");
    held(&mut duel, profile.bonus_give_up_s + 1.0);
    assert!(!going(&duel.bot), "held off it, it lets it be");
    let (took, _) = took_by(&mut duel, profile.bonus_forsake_s - 2.0, 0);
    assert!(took.is_none(), "for a while");
    let (took, _) = took_by(&mut duel, 5.0, 0);
    assert!(took.is_some(), "then it takes it");
}
