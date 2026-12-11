//! The C# `MatchStatsTests` that play a match (the others are in `spectate.rs`): MatchStats
//! reads the events and nothing else (D5): the results screen's numbers must be the same
//! whether a sim is still around or not. The played match is the bots'.

use crate::common;

use std::sync::Arc;

use common::{deck, matches, sims, sinking, snapshots};
use sim::input_frame::InputFrame;
use sim::match_args::RunMatch;
use sim::match_config::MatchConfig;
use sim::match_stats::MatchStats;
use sim::player_state::Cause;
use sim::sim_event::{EventKind, SimEvent};
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec2::Vec2;
use sim::vec3::Vec3;

const COLD: Cause = Cause::Cold;

fn seat_out(tick: i32, seat: i32, place: i32, cause: Cause, by: i32) -> SimEvent {
    SimEvent::seat_out(tick, seat, place, cause, by, -1)
}

#[test]
fn knockout_credit_uses_the_event_field() {
    // Seat 1 landed the last shove on seat 2, but the exit credits seat 0: the credit is the
    // sim's call, carried on the event, never re-derived here.
    let mut stats = MatchStats::new(3, 0);
    stats.add(&[
        SimEvent::shove_landed(10, 0, 2),
        SimEvent::shove_landed(40, 1, 2),
        seat_out(60, 2, 3, COLD, 0),
    ]);
    assert_eq!(stats.seats[0].knockouts, 1, "credited where the event says");
    assert_eq!(stats.seats[1].knockouts, 0, "a later shove is not a credit");
    stats.add(&[seat_out(90, 1, 2, COLD, -1)]);
    assert_eq!(stats.seats[0].knockouts, 1, "no credit, no knock-out");
    assert_eq!(stats.seats[1].knockouts, 0);
    assert_eq!(stats.seats[2].knockouts, 0);

    // End to end: a shove through the railing's gap, credited by the sim.
    let mut sim = sims::sim(2, None, None);
    let gap = sims::rail_gap(deck::layout("flat_deck").platforms[0].area.end().y);
    sims::place(&mut sim, 0, Vec3::new(gap.x, 0.0, 0.2), 90.0);
    sims::place(&mut sim, 1, Vec3::new(gap.x, 0.0, 1.3), -90.0);
    let mut played = MatchStats::new(2, 0);
    let ticks = sims::to_the_cold();
    for tick in 0..ticks {
        let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
        played.add(&sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::ZERO, buttons, f64::NAN),
            1,
        ));
        if sim.is_over() {
            break;
        }
    }

    assert!(
        sim.state.seats[1].is_out(),
        "the shove put seat 1 in the sea"
    );
    assert_eq!(played.seats[0].knockouts, 1);
    assert_eq!(played.seats[0].shoves_landed, 1);
    assert_eq!(played.seats[1].place, 2);
    assert_eq!(
        (played.seats[0].place, played.winner),
        (1, 0),
        "the last one in has won (ADR 0107)"
    );
}

fn line(
    seat: i32,
    place: i32,
    dry: i32,
    landed: i32,
    knockouts: i32,
    out_by: i32,
    cause: Cause,
) -> Snapshot {
    let mut entry = Snapshot::new();
    entry.insert("seat".into(), SnapValue::Int(seat));
    entry.insert("place".into(), SnapValue::Int(place));
    entry.insert("dry_ticks".into(), SnapValue::Int(dry));
    entry.insert("shoves_landed".into(), SnapValue::Int(landed));
    entry.insert("knockouts".into(), SnapValue::Int(knockouts));
    entry.insert("out_by".into(), SnapValue::Int(out_by));
    entry.insert("out_cause".into(), SnapValue::Int(cause as i32));
    entry
}

/// The best-placed seat by the rule BestOf states, worked out longhand.
fn best_by_hand(stats: &MatchStats) -> i32 {
    let mut best = 0;
    for line in &stats.seats {
        let top = &stats.seats[best as usize];
        if line.knockouts > top.knockouts
            || (line.knockouts == top.knockouts && line.shoves_landed > top.shoves_landed)
        {
            best = line.seat;
        }
    }

    best
}

#[test]
fn stats_come_from_events_only() {
    // No sim at all: a three-seat match told only as events, the brawl starting on tick 90.
    let mut told = MatchStats::new(3, 90);
    told.add(&[
        SimEvent::shove_landed(100, 1, 2),
        SimEvent::shove_landed(100, 1, 0),
        SimEvent::shove_landed(130, 1, 2),
        seat_out(150, 2, 3, COLD, 1),
    ]);
    assert!(!told.ended);
    assert_eq!(told.seats[1].dry_ticks, -1, "still dry, match running");
    assert_eq!(told.seats[1].place, 0);
    told.add(&[seat_out(200, 0, 2, COLD, -1), SimEvent::match_ended(200, 1)]);
    assert!(told.ended);
    assert_eq!(told.winner, 1);
    let dict = told.to_dict();
    let lines = field(&dict, "seats").as_records();
    let expected = [
        line(0, 2, 110, 0, 0, -1, COLD),
        line(1, 1, 110, 2, 1, -1, Cause::None),
        line(2, 3, 60, 0, 0, 1, COLD),
    ];
    assert_eq!(lines.len(), 3);
    for (got, want) in lines.iter().zip(&expected) {
        assert_eq!(
            snapshots::differs(got, want),
            "",
            "a shove hitting two bodies on one tick counts once"
        );
    }

    let order: Vec<i32> = told.standings().iter().map(|line| line.seat).collect();
    assert_eq!(order, vec![1, 0, 2], "standings run best place first");

    // A played match's stats fed live equal those rebuilt from its events alone and agree with
    // the final snapshot, untouched by the sim's live fields. The fast hit ends it in minutes.
    let mut config = MatchConfig::from_rules(&matches::match_rules("default"), 1701, 6, "", None);
    let mut struck = (*config.scenario.copy()).clone();
    struck.explicit_hit = Some(Arc::new(sinking::hit("fast")));
    config.scenario = Arc::new(struck);
    let mut runner = RunMatch::bots_only(&Arc::new(config));
    let countdown = runner.sim.config.countdown_ticks;
    let mut live = MatchStats::new(6, countdown);
    let mut events = Vec::new();
    while !runner.is_over() {
        let stepped = runner.step();
        live.add(&stepped);
        events.extend(stepped);
    }

    for entry in snapshots::seats(&runner.snapshot).iter() {
        let line = &live.seats[field(entry, "seat").as_i32() as usize];
        assert_eq!(
            line.place,
            field(entry, "place").as_i32(),
            "seat {}'s place",
            line.seat
        );
        if line.seat == live.winner {
            // Out or not after its win, it lasted to the win (ADR 0107).
            let dry = live.ended_tick - countdown;
            assert_eq!(line.dry_ticks, dry, "the winner's time dry");
        } else if field(entry, "out").as_bool() {
            let dry = field(entry, "out_tick").as_i32() - countdown;
            assert_eq!(line.dry_ticks, dry, "seat {}'s time dry", line.seat);
            assert_eq!(
                line.out_cause as i32,
                field(entry, "out_cause").as_i32(),
                "seat {}'s way out",
                line.seat
            );
        }
    }

    assert!(
        !sims::of(&events, EventKind::ShoveLanded).is_empty(),
        "the golden match has shoves in it"
    );
    for player in &mut runner.sim.state.seats {
        player.place = 99;
        player.last_hit_by = 3;
        player.out_tick = 0;
    }

    let mut rebuilt = MatchStats::new(6, countdown);
    rebuilt.add(&events);
    assert_eq!(snapshots::differs(&rebuilt.to_dict(), &live.to_dict()), "");
    assert!(rebuilt.ended);
    assert_eq!(live.best_of(&[0, 1, 2, 3, 4, 5]), best_by_hand(&live));
}
