//! C#'s BonusSeaTests, test for test (from the Godot tests/unit/core/test_bonus_sea.gd). The sea
//! decides (#307, #311). A bonus aboard is lost when water stands at its spot, when she turns
//! past the floor it lies on, or when the piece of her it lies in is gone: gone from the
//! snapshot, the sim saying so and the transcript telling it. A planned bonus comes only to an
//! open spot — none lying there, and no water standing anywhere on its room's floor as the water
//! stands now, never as the timeline has it next (D10) — so nothing brings a lost one back.
//! BelowDecks' holds flood as sims::flooding sinks her.

mod common;

use common::{deck, matches, sims, sinking};
use sim::bonus_rules::BonusRules;
use sim::faces::Up;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_jump::MatchJump;
use sim::match_sim::MatchSim;
use sim::match_transcript::MatchTranscript;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_scenario::SinkScenario;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::sinking::sink_timeline::EventKind as TimelineKind;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeSet;
use std::sync::Arc;

/// When BelowDecks' hold floods (sims::flooding): its floor level with the sea on this tick,
/// under it from the next.
const FLOODS: f64 = 2.0;

/// Trimmed this far by the stern, BelowDecks' first hold has the sea over its after end and
/// short of its spot (trimmed).
const BY_THE_STERN: f64 = -5.0;

/// The weak hull's room (test_breaking) whose bonus spot `broken` keeps: just fore of the cut
/// she parts at on her pinned seed, in a room astride it.
const ASTRIDE: &str = "middle port cabin";

/// Her sinking with every piece of her gone — wholly under the sea and going down — on a tick,
/// as a physical sinking's timeline tells it: an authored one never has her go
/// (SinkSchedule.PieceGoneTick).
struct GoneAt(i32);

impl SinkScheduleHooks for GoneAt {
    fn piece_gone_tick(&self, _schedule: &SinkSchedule, _piece: i32) -> Option<i32> {
        Some(self.0)
    }
}

/// The ticks events of a kind came on among some.
fn ticks_of(events: &[SimEvent], kind: EventKind) -> Vec<i32> {
    sims::of(events, kind)
        .iter()
        .map(|event| event.tick)
        .collect()
}

fn aboard(sim: &mut MatchSim) -> usize {
    sim.snapshot()["bonuses"].as_records().len()
}

fn bonus_rules(first: f64, interval: f64) -> BonusRules {
    matches::bonus_rules_of(first, interval, 0.0, 2, None)
}

/// `make match` tells events of a sim's match with a line for the Double life lost at
/// BelowDecks' first hold's spot on a tick.
fn assert_told_lost(sim: &MatchSim, events: &[SimEvent], tick: i32) {
    let mut told = MatchTranscript::new();
    told.bonuses(&sim.config);
    told.add(events);
    let line = format!("{} Double life lost · spot 0", MatchTranscript::clock(tick));
    let text = told.text();
    assert!(
        text.split('\n').any(|said| said == line),
        "the transcript tells it: {line:?} in {text}"
    );
}

/// BelowDecks' hold flooding as sims::flooding has it, FLOODS seconds in, and dry again by
/// 6.5 s: the sea falling back off its floor from 6 s.
fn ebbing() -> SinkScenario {
    let floors = deck::layout("flat_deck").freeboard + sims::HOLD_FLOOR;
    sims::scenario_of(
        &[
            [0.0, 0.0, 0.0, 0.0],
            [FLOODS, floors, 0.0, 0.0],
            [FLOODS + 1.0, floors + 1.0, 0.0, 0.0],
            [6.0, floors + 1.0, 0.0, 0.0],
            [6.5, floors - 0.5, 0.0, 0.0],
            [600.0, floors - 0.5, 0.0, 0.0],
        ],
        0.0,
    )
}

/// Calm, trimmed BY_THE_STERN: BelowDecks' first hold has the sea over its after end and short
/// of its spot, the second hold none.
fn trimmed() -> SinkScenario {
    sims::scenario_of(
        &[
            [0.0, 0.0, BY_THE_STERN, 0.0],
            [600.0, 0.0, BY_THE_STERN, 0.0],
        ],
        0.0,
    )
}

/// The weak hull's match on her pinned breaks_in_two seed, which parts her in two
/// (test_breaking), played with rules and two bonus spots alone: ASTRIDE's, then one of the
/// test's own on her main deck on the cut she parts at, clear of the sea as she parts; and the
/// first tick it stands in two pieces of her. The C# bakes her once for the suite and changes
/// its rules; each config here bakes her anew.
fn broken(rules: BonusRules) -> (Arc<MatchConfig>, i32) {
    let mut config = sinking::breaking(2, Some(Arc::new(rules)));
    let schedule = config.schedule();
    let parted = parting(&schedule);
    let mut layout = (*config.ship).clone();
    let mut kept: Vec<ShipBonusSpot> = layout
        .bonus_spots
        .iter()
        .filter(|spot| layout.rooms[spot.room as usize].name == ASTRIDE)
        .cloned()
        .collect();
    let fore = schedule.pose_at(parted).standing[1];
    kept.push(ShipBonusSpot {
        point: Vec3::new(schedule.span_of(fore).x, 0.0, 0.0).held(),
        room: kept[0].room,
    });
    layout.bonus_spots = kept;
    config.ship = Arc::new(layout);
    (Arc::new(config), parted)
}

/// The first tick a schedule's match stands in more than one piece of her.
fn parting(schedule: &SinkSchedule) -> i32 {
    let timeline = schedule.timeline().expect("a physical sinking");
    for told in &timeline.events {
        if told.kind == TimelineKind::Parted {
            let mut tick = schedule.physics_tick(told.seconds) - Ticks::RATE;
            while schedule.pose_at(tick).standing.len() < 2 {
                tick += 1;
            }

            return tick;
        }
    }

    -1
}

/// The spots bonuses came to, in order, over the first 1.5 s of a match on BelowDecks' two
/// holds sunk as a sinking has her, seed by seed: the plan's first coming 1 s in.
fn landed(sinking: SinkScenario) -> Vec<i32> {
    let mut landed = BTreeSet::new();
    for seed in 1..13 {
        let mut config = sims::config(1, Some(sinking.clone()), seed, Some(sims::below_decks(2)));
        config.bonus_rules = Some(Arc::new(bonus_rules(1.0, 45.0)));
        let mut sim = MatchSim::create(&Arc::new(config));
        for event in sims::step_ticks(&mut sim, Ticks::from_seconds(1.5)) {
            if event.kind == EventKind::BonusCame {
                landed.insert(event.spot);
            }
        }
    }

    landed.into_iter().collect()
}

/// Water standing at its spot takes a bonus aboard on the tick it reaches it, not before: lost
/// — gone from the snapshot — and the sim says which, and where.
#[test]
fn a_bonus_is_lost_once_water_stands_at_its_spot() {
    let mut sim = sims::bonus_sim(
        Some(bonus_rules(600.0, 45.0)),
        1,
        None,
        Some(sims::flooding(FLOODS)),
    );
    sims::bring_aboard(&mut sim, 0, 0);
    let floods = Ticks::from_seconds(FLOODS);
    let events = sims::step_ticks(&mut sim, floods + 1);
    assert_eq!(
        sim.state.bonuses.len(),
        1,
        "aboard while the sea stands short of its spot"
    );
    assert!(sims::of(&events, EventKind::BonusLost).is_empty());
    let events = sims::step_ticks(&mut sim, 1);
    assert!(sim.state.bonuses.is_empty(), "lost once it stands there");
    assert_eq!(aboard(&mut sim), 0, "gone from the snapshot");
    let lost = sims::of(&events, EventKind::BonusLost);
    assert_eq!(lost.len(), 1, "and the sim says so");
    assert_eq!(lost[0].tick, floods + 1);
    assert_eq!(lost[0].bonus, 0);
    assert_eq!(lost[0].spot, 0);
    assert_told_lost(&sim, &events, floods + 1);
}

/// What a press takes is what the snapshot before it showed (D13): a bonus aboard as a tick
/// leaves it is there for the next tick's presses, the sea taking it only once they are done —
/// a press on the tick the water reaches its spot takes it.
#[test]
fn a_press_on_the_tick_the_sea_reaches_a_bonus_takes_it() {
    let mut sim = sims::bonus_sim(
        Some(bonus_rules(600.0, 45.0)),
        1,
        None,
        Some(sims::flooding(FLOODS)),
    );
    sims::bring_aboard(&mut sim, 0, 0);
    sims::place(&mut sim, 0, sims::by_hold_spot(0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, 0, f64::NAN),
        Ticks::from_seconds(FLOODS) + 1,
    );
    assert_eq!(aboard(&mut sim), 1, "aboard as the last dry tick leaves it");
    let events = sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::GRAB, f64::NAN),
        1,
    );
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "the press takes it");
    assert!(
        sims::of(&events, EventKind::BonusLost).is_empty(),
        "before the sea can"
    );
}

/// Her decks stop being floors once she turns past brace_holds_to (Faces): a bonus aboard is
/// lost on the tick the match turns onto her side, and none comes while it stands there — the
/// hold dry all the while, lifted clear of the sea.
#[test]
fn a_bonus_is_lost_as_she_turns_past_its_floor() {
    let rolling = sims::scenario_of(
        &[
            [0.0, -10.0, 0.0, 0.0],
            [3.0, -10.0, 0.0, 80.0],
            [600.0, -10.0, 0.0, 80.0],
        ],
        0.0,
    );
    let mut sim = sims::bonus_sim(Some(bonus_rules(1.0, 2.0)), 1, None, Some(rolling));
    let mut events = Vec::new();
    let mut turned = -1;
    let ticks = Ticks::from_seconds(5.0);
    for tick in 0..ticks {
        events.extend(sims::step_ticks(&mut sim, 1));
        if turned == -1 && sim.state.up[0] != Up::Deck as i32 {
            turned = tick;
        }
    }

    assert_ne!(turned, -1, "she turned onto her side");
    let spot = sims::hold_spot(0);
    for tick in [turned, Ticks::from_seconds(5.0)] {
        assert!(
            !sim.surfaces.borrow().wet(spot, &sim.schedule.pose_at(tick)),
            "dry at {tick}"
        );
    }

    assert_eq!(
        ticks_of(&events, EventKind::BonusCame),
        vec![Ticks::RATE],
        "one at 1 s, none at 3 s"
    );
    assert_eq!(
        ticks_of(&events, EventKind::BonusLost),
        vec![turned],
        "lost as she turned past it"
    );
    assert_told_lost(&sim, &events, turned);
}

/// A bonus aboard goes with the piece of her it lies in: lost on the tick that piece is gone,
/// its hold dry all the same, and none comes to it after.
#[test]
fn a_bonus_is_lost_with_the_piece_of_her_it_lies_in() {
    let mut config = sims::config(
        1,
        Some(sims::calm_until(600.0)),
        1,
        Some(sims::below_decks(1)),
    );
    config.bonus_rules = Some(Arc::new(bonus_rules(1.0, 2.0)));
    let gone = Ticks::from_seconds(2.0);
    let made = config.schedule_as(Arc::new(
        move |scenario, freeboard, stream, structure, sea, chosen, data_root| {
            SinkSchedule::new(
                Arc::clone(scenario),
                freeboard,
                stream.cloned(),
                structure.cloned(),
                sea.cloned(),
                chosen.cloned(),
                data_root.map(str::to_string),
            )
            .with_hooks(Arc::new(GoneAt(gone)))
        },
    ));
    assert!(made.is_some(), "the schedule made as asked");
    let config = Arc::new(config);
    let mut sim = MatchSim::create(&config);
    assert!(
        !sim.surfaces
            .borrow()
            .wet(sims::hold_spot(0), &sim.schedule.pose_at(gone)),
        "dry"
    );
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(4.0));
    assert_eq!(
        ticks_of(&events, EventKind::BonusCame),
        vec![Ticks::RATE],
        "one at 1 s, none at 3 s"
    );
    assert_eq!(
        ticks_of(&events, EventKind::BonusLost),
        vec![gone],
        "lost as she went"
    );
    assert_told_lost(&sim, &events, gone);
}

/// Her floor torn away between two pieces of her takes a bonus lying on it: on the weak hull, a
/// Double life at the spot on her main deck on the cut she parts at — clear of the sea under
/// either piece's pose — is lost on the first tick she stands in two pieces.
#[test]
fn a_bonus_is_lost_where_she_parts_under_it() {
    let (config, parted) = broken(bonus_rules(600.0, 45.0));
    let mut sim = MatchSim::from_snapshot(&MatchJump::snapshot(&config, parted - 1), &config);
    sims::bring_aboard(&mut sim, 1, 0);
    let spot = config.ship.bonus_spots[1].point;
    let pose = sim.schedule.pose_at(parted);
    assert_eq!(
        sim.pieces.borrow().piece_at(&pose.standing, spot.x),
        -1,
        "between her pieces as she parts"
    );
    for &piece in &pose.standing {
        assert!(
            !sim.surfaces.borrow().wet(spot, &pose.of_piece(piece)),
            "dry in piece {piece}"
        );
    }

    let events = sims::step_ticks(&mut sim, 2);
    assert_eq!(
        ticks_of(&events, EventKind::BonusLost),
        vec![parted],
        "lost as she parts"
    );
}

/// Once she has parted, a spot on a piece of her opens by the part of its room on that piece,
/// in that piece's water — the rest went with another piece of her. On the weak hull, her
/// middle port cabin, astride the cut, has its floor read wet whole under its fore piece's
/// pose, yet dry on that piece, with no water at its spot: a Double life planned then comes to
/// it — the spot on the cut, between her pieces, never open.
#[test]
fn a_room_astride_her_parting_opens_by_its_part_on_the_spot_s_piece() {
    let (config, parted) = broken(bonus_rules(600.0, 45.0));
    let sim = MatchSim::new(Arc::clone(&config));
    let at = config.ship.bonus_spots[0].clone();
    let room = config.ship.rooms[at.room as usize].clone();
    let mut astride = -1;
    for tick in parted..parted + (10 * Ticks::RATE) {
        let pose = sim.schedule.pose_at(tick);
        let piece = sim.pieces.borrow().piece_at(&pose.standing, at.point.x);
        let posed = pose.of_piece(piece);
        let part = sim.pieces.borrow().on_piece(room.area, piece);
        let surfaces = sim.surfaces.borrow();
        if surfaces.floor_wet(room.area, room.floor_height, &posed)
            && !surfaces.floor_wet(part, room.floor_height, &posed)
            && !surfaces.wet(at.point, &posed)
        {
            astride = tick;
            break;
        }
    }

    assert_ne!(
        astride, -1,
        "a tick its floor reads wet whole, dry on its piece"
    );
    let first = Ticks::to_seconds(astride) * config.scenario.clock;
    let (config, _) = broken(bonus_rules(first, 45.0));
    let mut sim = MatchSim::from_snapshot(&MatchJump::snapshot(&config, astride), &config);
    let came = sims::of(&sims::step_ticks(&mut sim, 1), EventKind::BonusCame);
    assert_eq!(came.len(), 1, "it came");
    assert_eq!(came[0].tick, astride, "to the cabin's spot");
    assert_eq!(came[0].spot, 0, "to the cabin's spot");
}

/// A spot is open only while no water stands anywhere on its room's floor: the sea over the
/// first hold's after end, every bonus planned comes to the second hold's spot, whatever its
/// pick — on an even keel the picks land on both. A bonus lying at the first hold's spot stays,
/// the water short of it.
#[test]
fn a_spot_opens_only_while_its_room_s_floor_is_dry() {
    let mut sim = sims::bonus_sim(Some(bonus_rules(600.0, 45.0)), 1, None, Some(trimmed()));
    let pose = sim.pose();
    let aft = Vec3::new(sims::HOLD_AFT, sims::HOLD_FLOOR, -3.0);
    {
        let surfaces = sim.surfaces.borrow();
        assert!(
            surfaces.wet(aft, &pose),
            "the sea over the first hold's after end"
        );
        assert!(
            !surfaces.wet(sims::hold_spot(0), &pose),
            "short of its spot"
        );
        let second_aft = aft + Vec3::new(sims::HOLD_LENGTH + 1.0, 0.0, 0.0);
        assert!(!surfaces.wet(second_aft, &pose), "and of the second hold");
    }
    assert_eq!(
        landed(sims::calm_until(600.0)),
        vec![0, 1],
        "on an even keel: both"
    );
    assert_eq!(landed(trimmed()), vec![1], "by the stern: the second alone");
    sims::bring_aboard(&mut sim, 0, 0);
    let events = sims::step_ticks(&mut sim, Ticks::RATE);
    assert_eq!(
        sim.state.bonuses.len(),
        1,
        "one lying at the first hold's spot stays"
    );
    assert!(sims::of(&events, EventKind::BonusLost).is_empty());
}

/// The open check reads the water as it stands now, never as the timeline has it next (D10):
/// the sea level with the hold's floor on the planned tick and over it on the next, its spot
/// opens all the same — and the bonus that came is lost a tick later.
#[test]
fn a_room_the_sea_floods_on_the_next_tick_still_opens() {
    let mut sim = sims::bonus_sim(
        Some(bonus_rules(FLOODS, 45.0)),
        1,
        None,
        Some(sims::flooding(FLOODS)),
    );
    let floods = Ticks::from_seconds(FLOODS);
    let spot = sims::hold_spot(0);
    assert!(
        !sim.surfaces
            .borrow()
            .wet(spot, &sim.schedule.pose_at(floods)),
        "dry on its tick"
    );
    assert!(
        sim.surfaces
            .borrow()
            .wet(spot, &sim.schedule.pose_at(floods + 1)),
        "flooded on the next"
    );
    let events = sims::step_ticks(&mut sim, floods + 2);
    assert_eq!(
        ticks_of(&events, EventKind::BonusCame),
        vec![floods],
        "it came on its tick"
    );
    assert_eq!(
        ticks_of(&events, EventKind::BonusLost),
        vec![floods + 1],
        "and was lost on the next"
    );
}

/// With no room's floor dry, no spot is open: every bonus planned while the sea stands in the
/// one hold never comes.
#[test]
fn no_bonus_comes_while_every_room_is_flooded() {
    let rules = bonus_rules(FLOODS + 1.0, 2.0);
    let mut sim = sims::bonus_sim(Some(rules), 1, None, Some(sims::flooding(FLOODS)));
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(10.0));
    assert!(
        sims::of(&events, EventKind::BonusCame).is_empty(),
        "none of the four planned"
    );
    assert!(sim.state.bonuses.is_empty());
}

/// A lost bonus is gone for good: its spot opens again only for a later planned bonus, and only
/// while its room is dry — none planned while the sea stands there comes, none comes as it falls
/// back, and the next planned after comes to it.
#[test]
fn a_lost_bonus_s_spot_opens_again_only_for_a_later_planned_one_while_dry() {
    let mut sim = sims::bonus_sim(Some(bonus_rules(1.0, 3.0)), 1, None, Some(ebbing()));
    let spot = sims::hold_spot(0);
    let dry_at = Ticks::from_seconds(6.4);
    assert!(
        !sim.surfaces
            .borrow()
            .wet(spot, &sim.schedule.pose_at(dry_at)),
        "dry again by 6.4 s"
    );
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(8.0));
    let came = vec![Ticks::from_seconds(1.0), Ticks::from_seconds(7.0)];
    assert_eq!(
        ticks_of(&events, EventKind::BonusCame),
        came,
        "at 1 s and 7 s, never at 4 s"
    );
    let floods = Ticks::from_seconds(FLOODS);
    assert_eq!(
        ticks_of(&events, EventKind::BonusLost),
        vec![floods + 1],
        "the first lost to it"
    );
    let all = sims::of(&events, EventKind::BonusCame);
    assert_eq!(
        all.last().expect("one came").spot,
        0,
        "the second at its spot"
    );
}
