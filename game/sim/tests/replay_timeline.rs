//! The C# `ReplayTimelineTests` (ported from the Godot tests/unit/core/test_replay_timeline.gd):
//! a replay timeline sought to a tick stands exactly where stepping straight to it stands (D5),
//! steps on from there with the match's own events, and clamps to the replay (R2, #210). The
//! keyframe interval is the replay data's, not a constant. The matches are the bots'.

mod common;

use std::sync::{Arc, OnceLock};

use common::{matches, snapshots};
use sim::input_frame::InputFrame;
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::replay_file::ReplayFile;
use sim::replay_rules::ReplayRules;
use sim::replay_timeline::ReplayTimeline;
use sim::sim_event::SimEvent;
use sim::snapshot_digest::SnapshotDigest;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;

const PLAYED_SECONDS: i32 = 25;

/// A tick in the countdown, one in play, and the end.
const SOUGHT: [i32; 3] = [45, 400, PLAYED_SECONDS * Ticks::RATE];

/// The bots' match on seed 1701 played PLAYED_SECONDS, recorded once for every test.
fn recorded() -> (ReplayFile, Arc<MatchRules>) {
    static RECORDED: OnceLock<(ReplayFile, Arc<MatchRules>)> = OnceLock::new();
    RECORDED
        .get_or_init(|| {
            let rules = matches::match_rules("default");
            let mut chosen = MatchChoices::new();
            chosen.seed_text = "1701".into();
            let config = chosen.config(&rules, None).expect("a match");
            let mut played = RunMatch::bots_only(&config);
            played.run(PLAYED_SECONDS * Ticks::RATE);
            (
                ReplayFile::record(&chosen, &played.input_log, 1_760_000_000, &rules),
                rules,
            )
        })
        .clone()
}

fn replay_rules() -> Arc<ReplayRules> {
    Arc::new(ReplayRules::load_default(&matches::root()).expect("the replay rules"))
}

fn timeline() -> ReplayTimeline {
    let (mut file, rules) = recorded();
    let config = file.config(&rules).expect("its match");
    ReplayTimeline::new(&file, replay_rules(), config)
}

fn stepped_to(timeline: &mut ReplayTimeline, to: i32) -> Vec<SimEvent> {
    let mut events = Vec::new();
    while timeline.tick() < to {
        events.extend(timeline.step());
    }

    events
}

fn dicts(events: &[SimEvent]) -> Vec<Snapshot> {
    events.iter().map(SimEvent::to_dict).collect()
}

#[test]
fn the_keyframe_interval_is_the_replay_data() {
    assert!(replay_rules().keyframe_every > 0);
}

#[test]
fn sought_back_from_the_end_it_stands_where_stepping_straight_stands() {
    let mut straight = timeline();
    let mut sought = timeline();
    sought.seek(sought.last_tick());
    assert!(sought.at_end(), "at the end");
    for to in SOUGHT {
        stepped_to(&mut straight, to);
        sought.seek(to);
        assert_eq!(sought.tick(), to, "at {to}");
        assert_eq!(
            SnapshotDigest::quantized(&sought.snapshot()),
            SnapshotDigest::quantized(&straight.snapshot()),
            "digest at {to}"
        );
        assert_eq!(
            snapshots::differs(&sought.snapshot(), &straight.snapshot()),
            "",
            "snapshot at {to}"
        );
    }
}

#[test]
fn sought_back_it_steps_on_with_the_matchs_own_events() {
    let mut timeline = timeline();
    let from = SOUGHT[1];
    stepped_to(&mut timeline, from);
    let first_time = dicts(&stepped_to(&mut timeline, from + (2 * Ticks::RATE)));
    timeline.seek(from);
    let again = dicts(&stepped_to(&mut timeline, from + (2 * Ticks::RATE)));
    assert_eq!(again.len(), first_time.len(), "the same events again");
    for (one, other) in again.iter().zip(&first_time) {
        assert_eq!(snapshots::differs(one, other), "", "the same events again");
    }

    timeline.seek(0);
    assert!(
        !stepped_to(&mut timeline, from).is_empty(),
        "events from the start"
    );
}

#[test]
fn a_log_running_past_the_matchs_end_stops_where_the_match_did() {
    // A two-seat fast match to its end, its log padded with frames after it ended — a file no
    // recorder writes, but one a seek must not hang on.
    let rules = matches::match_rules("default");
    let mut chosen = MatchChoices::new();
    chosen.seed_text = "7".into();
    chosen.seats = 2;
    chosen.fast = true;
    let config = chosen.config(&rules, None).expect("a match");
    let mut played = RunMatch::bots_only(&config);
    played.run(20 * 60 * Ticks::RATE);
    assert!(played.is_over(), "the match ended");
    let ended_at = played.tick();
    for tick in ended_at..ended_at + (2 * Ticks::RATE) {
        let none: [Option<InputFrame>; 2] = [None, None];
        played.input_log.record(tick, &none);
    }

    let mut file = ReplayFile::record(&chosen, &played.input_log, 1_760_000_000, &rules);
    let config = file.config(&rules).expect("its match");
    let mut timeline = ReplayTimeline::new(&file, replay_rules(), config);
    timeline.seek(timeline.last_tick());
    assert!(timeline.at_end(), "at its end");
    assert_eq!(
        timeline.tick(),
        ended_at,
        "where the match ended, not where the log does"
    );
    assert!(timeline.step().is_empty(), "nothing more to step");
}

#[test]
fn seeking_past_either_end_clamps() {
    let mut timeline = timeline();
    timeline.seek(timeline.last_tick() + 500);
    assert_eq!(
        timeline.tick(),
        timeline.last_tick(),
        "no further than the end"
    );
    assert!(timeline.step().is_empty(), "nothing to step at the end");
    timeline.seek(-50);
    assert_eq!(
        timeline.tick(),
        timeline.first_tick(),
        "no earlier than the start"
    );
}
