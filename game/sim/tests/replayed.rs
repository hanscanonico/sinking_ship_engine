//! A replay opened, played to its end, sought in and held to its checkpoints (ADR 0137).

use crate::common;

use std::sync::{Arc, OnceLock};

use common::matches;
use sim::input_log::InputLog;
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_setup::Warm;
use sim::replay_file::{ReplayFile, Unplayable};
use sim::replay_listing::ReplayListing;
use sim::replayed::{Replay, ReplayedMatch, Verdict};
use sim::snapshot_digest::Checkpoint;
use sim::ticks::Ticks;

const BUILD: &str = env!("CARGO_PKG_VERSION");

const PLAYED_SECONDS: i32 = 25;

struct Recorded {
    rules: Arc<MatchRules>,
    file: ReplayFile,
    stood: Checkpoint,
}

/// The default match's first 25 s, with its checkpoints at 10 s, 20 s and its end.
fn recorded() -> &'static Recorded {
    static RECORDED: OnceLock<Recorded> = OnceLock::new();
    RECORDED.get_or_init(|| {
        let rules = matches::match_rules("default");
        let mut chosen = MatchChoices::new().with_seed("1701");
        let config = chosen.config(&rules, None).expect("a match");
        let mut played = RunMatch::bots_only(&config);
        played.run(PLAYED_SECONDS * Ticks::RATE);
        let file = ReplayFile::record(&chosen, &played.input_log, 1_760_000_000, &rules)
            .with_checkpoints(&played, BUILD);
        let stood = played.stood();
        Recorded { rules, file, stood }
    })
}

fn opened(file: &ReplayFile, build: &str) -> ReplayedMatch {
    let replay = Replay::read(&file.to_bytes(), &recorded().rules, build).expect("playable");
    replay.play(Warm::Cold).0
}

#[test]
fn a_replay_plays_to_its_recorded_end_and_holds() {
    let Recorded { file, stood, .. } = recorded();
    let mut replayed = opened(file, BUILD);
    assert_eq!(
        replayed.verdict(),
        Verdict::Holding,
        "its checkpoints ahead"
    );
    assert_eq!(replayed.play_out(), Verdict::Verified);
    assert_eq!(replayed.tick(), file.ticks, "to its log's end");
    assert_eq!(replayed.end(), file.ticks);
    assert_eq!(replayed.digest(), stood.digest);
    assert_eq!(replayed.notice(), None);
    assert!(replayed.step().events.is_empty(), "nothing past its end");
}

#[test]
fn a_tampered_replay_is_told_where_it_parts_and_by_whom() {
    let mut file = recorded().file.clone();
    file.checkpoints[1].digest = "0".repeat(64);
    file.build = "0.0.9+abc".into();
    let mut replayed = opened(&file, BUILD);
    let mut told = Vec::new();
    while !replayed.done() {
        told.extend(replayed.step().diverged);
    }
    assert_eq!(told, [600], "told once, at the checkpoint that differs");
    assert_eq!(replayed.verdict(), Verdict::Diverged(600));
    let notice = replayed.notice().expect("a notice");
    assert!(notice.contains("diverged at 00:20.0"), "{notice}");
    assert!(
        notice.ends_with(&format!("(recorded by 0.0.9+abc, played by {BUILD})")),
        "both builds named: {notice}"
    );
}

#[test]
fn another_build_that_plays_the_same_match_holds() {
    let mut file = recorded().file.clone();
    file.build = "0.0.9+abc".into();
    let mut replayed = opened(&file, BUILD);
    assert_eq!(replayed.play_out(), Verdict::Verified, "told, not enforced");
    assert_eq!(
        replayed.builds(),
        format!(" (recorded by 0.0.9+abc, played by {BUILD})")
    );
}

#[test]
fn what_cannot_be_played_says_why() {
    let Recorded { rules, file, .. } = recorded();
    let open = |file: ReplayFile| Replay::open(file, rules, BUILD).err();
    let mut changed = file.clone();
    let mut log = (**changed.log.as_ref().unwrap()).clone();
    log.data_hash = "other numbers".into();
    changed.log = Some(Arc::new(log));
    assert_eq!(open(changed), Some(Unplayable::Changed));
    let mut jumped = file.clone();
    jumped.log = Some(Arc::new(InputLog::new(None, 40)));
    assert_eq!(open(jumped), Some(Unplayable::Midway));
    let mut garbled = file.to_bytes();
    garbled.truncate(garbled.len() / 2);
    let read = Replay::read(&garbled, rules, BUILD).err();
    assert_eq!(read, Some(Unplayable::Unreadable));
    assert_eq!(Unplayable::Changed.reason(), ReplayListing::CHANGED);
    assert_eq!(Unplayable::Midway.reason(), ReplayListing::MIDWAY);
    assert_eq!(Unplayable::Unreadable.reason(), ReplayListing::UNREADABLE);
}

#[test]
fn a_seek_forward_then_steps_to_the_digest_of_stepping_straight() {
    let Recorded { file, stood, .. } = recorded();
    let mut sought = opened(file, BUILD);
    sought.seek(400);
    assert_eq!(sought.tick(), 400);
    sought.seek(450);
    assert_eq!(sought.tick(), 450, "on from where it stood");
    assert_eq!(sought.play_out(), Verdict::Verified);
    assert_eq!(sought.digest(), stood.digest);
    sought.seek(file.ticks + 500);
    assert_eq!(sought.tick(), file.ticks, "no further than its end");
}

#[test]
fn a_replay_resumed_where_another_stood_plays_out_to_the_same_digest() {
    let Recorded { file, stood, .. } = recorded();
    let mut first = opened(file, BUILD);
    first.seek(400);
    let (state, digest) = {
        let runner = first.runner();
        (Arc::clone(&runner.snapshot), runner.digest.clone())
    };
    let mut second = opened(file, BUILD);
    second.resume(&state, digest);
    assert_eq!(second.tick(), 400);
    assert_eq!(second.digest(), first.digest());
    second.play_out();
    assert_eq!(second.digest(), stood.digest);
    assert!(!matches!(second.verdict(), Verdict::Diverged(_)));
}

#[test]
fn a_seek_back_changes_neither_the_digest_nor_the_verdict() {
    let Recorded { file, stood, .. } = recorded();
    for every in [0, 2 * Ticks::RATE] {
        let mut replayed = opened(file, BUILD);
        replayed.keyframes_every(every);
        assert_eq!(replayed.play_out(), Verdict::Verified);
        replayed.seek(400);
        assert_eq!(replayed.tick(), 400, "every {every}");
        assert_eq!(replayed.verdict(), Verdict::Verified, "every {every}");
        assert_eq!(replayed.play_out(), Verdict::Verified, "every {every}");
        assert_eq!(replayed.digest(), stood.digest, "every {every}");
    }

    let mut tampered = file.clone();
    tampered.checkpoints[1].digest = "0".repeat(64);
    let mut replayed = opened(&tampered, BUILD);
    replayed.play_out();
    replayed.seek(-50);
    assert_eq!(replayed.tick(), 0, "no earlier than its start");
    assert_eq!(replayed.play_out(), Verdict::Diverged(600), "still");
}

#[test]
fn a_log_alone_agrees_with_its_file() {
    let Recorded { rules, file, stood } = recorded();
    let replay = Replay::open(file.clone(), rules, BUILD).expect("playable");
    let log = file.log.as_ref().expect("its log");
    let mut alone = ReplayedMatch::of_log(log, replay.config(), stood.clone());
    let mut played = replay.play(Warm::Cold).0;
    while !played.done() {
        played.step();
        alone.step();
        assert_eq!(alone.digest(), played.digest(), "at {}", played.tick());
    }
    assert!(alone.done(), "both at the end");
    assert_eq!(alone.verdict(), Verdict::Verified);
    assert_eq!(played.verdict(), Verdict::Verified);

    let other = Checkpoint {
        tick: stood.tick,
        digest: "0".repeat(64),
    };
    let mut wrong = ReplayedMatch::of_log(log, replay.config(), other);
    assert_eq!(wrong.play_out(), Verdict::Diverged(stood.tick));
    let short = Checkpoint {
        tick: stood.tick + 1,
        digest: stood.digest.clone(),
    };
    let mut short = ReplayedMatch::of_log(log, replay.config(), short);
    assert_eq!(short.play_out(), Verdict::Holding, "its log ends first");
}
