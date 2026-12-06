//! The cases of the C# `InputLogTests`, `ReplayFileTests` and `ReplayListingTests` that play
//! or make a match (the others are in `replays.rs` and `input_log.rs`): a replay file carries a
//! match's choices and its input log through bytes and back and plays the same match again,
//! digest for digest (D4); a file whose data changed, or whose match did not start at tick 0,
//! is refused (R1, #209) and its row says why (R6, #214). The matches are the bots'.

mod common;

use std::sync::Arc;

use common::matches;
use sim::byte_cursor::ByteCursor;
use sim::input_log::InputLog;
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::replay_file::ReplayFile;
use sim::replay_listing::ReplayListing;
use sim::ticks::Ticks;

const SEED: i64 = 1701;
const RECORDED_AT: i64 = 1_760_000_000;
const PLAYED_SECONDS: i32 = 20;

fn rules() -> Arc<MatchRules> {
    matches::match_rules("default")
}

fn choices() -> MatchChoices {
    let mut chosen = MatchChoices::new();
    chosen.seed_text = "1701".into();
    chosen
}

fn config_of(rules: &Arc<MatchRules>) -> MatchConfig {
    MatchConfig::from_rules(rules, SEED, 0, "", None)
}

/// The match some choices make under rules, every seat a bot, played PLAYED_SECONDS.
fn played(rules: &Arc<MatchRules>, chosen: Option<MatchChoices>) -> MatchRunner {
    let made = chosen
        .unwrap_or_else(choices)
        .config(rules, None)
        .expect("a match");
    let mut played = RunMatch::bots_only(&made);
    played.run(PLAYED_SECONDS * Ticks::RATE);
    played
}

/// A file's bytes as a build from before bonuses were a match choice (#314) wrote them: every
/// choice but bonuses, which its choices did not have.
fn bytes_before_bonuses(file: &ReplayFile) -> Vec<u8> {
    let mut written = ByteCursor::new();
    written.put_bytes(ReplayFile::MAGIC.as_bytes());
    written.put_s32(ReplayFile::FORMAT);
    written.put_s64(file.recorded_at);
    written.put_string(&file.ship);
    written.put_s64(file.match_seed);
    written.put_s32(file.seats);
    written.put_s32(file.ticks);
    written.put_s32(file.winner);
    written.put_s32(i32::from(file.ended));
    let fields: Vec<_> = file
        .choices
        .as_ref()
        .unwrap()
        .fields()
        .into_iter()
        .filter(|(key, _)| key != "bonuses")
        .collect();
    written.put_s32(fields.len() as i32);
    for (key, value) in &fields {
        written.put_string(key);
        written.put_var(value);
    }

    written.put_bytes(&file.log.as_ref().unwrap().to_bytes());
    written.bytes()
}

/// InputLogTests.AMatchReplayedFromItsLogIsTheSameMatch.
#[test]
fn a_match_replayed_from_its_log_is_the_same_match() {
    let config = Arc::new(config_of(&rules()));
    let mut played = RunMatch::bots_only(&config);
    played.run(30 * Ticks::RATE);
    let log = Arc::new(played.input_log.clone());
    let mut replay = MatchRunner::new(MatchSim::create(&config), log.replay_sources());
    replay.run(30 * Ticks::RATE);
    assert_eq!(
        replay.digest.hex(),
        played.digest.hex(),
        "digest for digest"
    );
}

#[test]
fn a_replay_file_plays_the_same_match_again_from_bytes() {
    let rules = rules();
    let played = played(&rules, None);
    let file = ReplayFile::record(&choices(), &played.input_log, RECORDED_AT, &rules);
    let mut back = ReplayFile::from_bytes(&file.to_bytes(), "").expect("the bytes read back");
    assert!(back.playable(&rules), "playable as recorded");
    let config = back.config(&rules).expect("its match");
    let mut replay = MatchRunner::new(MatchSim::create(&config), back.replay_sources());
    replay.run(PLAYED_SECONDS * Ticks::RATE);
    assert_eq!(
        replay.digest.hex(),
        played.digest.hex(),
        "digest for digest"
    );
    assert_eq!(back.recorded_at, RECORDED_AT, "the listing summary");
    assert_eq!(
        back.ticks,
        PLAYED_SECONDS * Ticks::RATE,
        "the listing summary"
    );
    assert_eq!(back.seats, 8, "the listing summary");
    assert_eq!(back.ship, "steamer", "the listing summary");
    assert_eq!(back.match_seed, SEED, "the listing summary");
    assert_eq!(back.winner, -1, "the listing summary");
}

/// A match played without bonuses (#314) is replayed without them, digest for digest — never
/// one with bonuses, whose data the log was not played under.
#[test]
fn a_replay_without_bonuses_plays_back_without_them() {
    let rules = rules();
    let mut plain = choices();
    plain.bonuses = false;
    let played = played(&rules, Some(plain.clone()));
    let file = ReplayFile::record(&plain, &played.input_log, RECORDED_AT, &rules);
    let mut back = ReplayFile::from_bytes(&file.to_bytes(), "").expect("the bytes read back");
    assert!(
        !back.choices.as_ref().unwrap().bonuses,
        "the choice recorded"
    );
    assert!(back.playable(&rules), "playable as recorded");
    let config = back.config(&rules).expect("its match");
    assert!(
        config.bonus_rules.is_none(),
        "no bonus rules: none ever comes"
    );
    let mut replay = MatchRunner::new(MatchSim::create(&config), back.replay_sources());
    replay.run(PLAYED_SECONDS * Ticks::RATE);
    assert_eq!(
        replay.digest.hex(),
        played.digest.hex(),
        "digest for digest"
    );
    back.choices.as_mut().unwrap().bonuses = true;
    assert!(
        !back.playable(&rules),
        "the log refuses a match with bonuses"
    );
}

/// A replay saved before bonuses were a match choice names none: it loads with bonuses on and
/// plays as it was recorded.
#[test]
fn a_replay_from_before_the_choice_plays_with_bonuses() {
    let rules = rules();
    let input_log = InputLog::new(Some(&config_of(&rules)), 0);
    let file = ReplayFile::record(&choices(), &input_log, RECORDED_AT, &rules);
    let mut back = ReplayFile::from_bytes(&bytes_before_bonuses(&file), "")
        .expect("an older file still reads");
    assert!(back.choices.as_ref().unwrap().bonuses, "with bonuses");
    assert!(back.playable(&rules), "and plays as recorded");
    let config = back.config(&rules).expect("its match");
    assert!(
        Arc::ptr_eq(
            config.bonus_rules.as_ref().unwrap(),
            rules.bonus_rules.as_ref().unwrap()
        ),
        "the rules' own bonus rules"
    );
}

#[test]
fn changed_data_or_a_jump_start_is_not_playable() {
    let rules = rules();
    let played = played(&rules, None);
    let mut changed = ReplayFile::record(&choices(), &played.input_log, RECORDED_AT, &rules);
    let mut log = (**changed.log.as_ref().unwrap()).clone();
    log.data_hash = "not what the match loaded".into();
    changed.log = Some(Arc::new(log));
    assert!(!changed.playable(&rules), "a changed data hash");
    let mut jumped = ReplayFile {
        choices: Some(choices()),
        log: Some(Arc::new(InputLog::new(Some(&config_of(&rules)), 40))),
        recorded_at: RECORDED_AT,
        ..ReplayFile::default()
    };
    assert!(!jumped.playable(&rules), "a match that started at tick 40");
}

/// A log keeps the data its hash was made from, so a match's own replay is told playable
/// without walking her ship again (#645) — and answers just as the hash does.
#[test]
fn a_log_tells_its_own_data_as_its_hash_does() {
    let rules = rules();
    let recorded = choices().config(&rules, None).expect("a match");
    let mut file = ReplayFile {
        choices: Some(choices()),
        log: Some(Arc::new(InputLog::new(Some(&recorded), 0))),
        ..ReplayFile::default()
    };
    assert!(
        file.playable(&rules),
        "its own match, rebuilt from its choices"
    );
    let from_bytes = InputLog::from_bytes(&file.log.as_ref().unwrap().to_bytes()).unwrap();
    assert!(
        from_bytes.matches(&file.config(&rules).unwrap()),
        "and by its hash, read from bytes"
    );
    let mut changed = rules.copy();
    let mut brawl = (**changed.rules.as_ref().unwrap()).clone();
    brawl.knockback += 1.0;
    let brawl = Arc::new(brawl);
    changed.rules = Some(Arc::clone(&brawl));
    let changed = Arc::new(changed);
    assert!(!file.playable(&changed), "another rule value");
    let mut recorded = Arc::try_unwrap(recorded).unwrap_or_else(|_| panic!("the config alone"));
    recorded.rules = brawl;
    assert!(
        !file.log.as_ref().unwrap().matches(&recorded),
        "a field reassigned since the log was made"
    );
    assert!(file.playable(&rules), "still its own match");
    let mut log = (**file.log.as_ref().unwrap()).clone();
    log.data_hash = "not what the match loaded".into();
    file.log = Some(Arc::new(log));
    assert!(!file.playable(&rules), "a changed data hash");
}

/// ReplayListingTests' file: the default match's, recorded at once, 134 seconds long.
fn listed() -> ReplayFile {
    let rules = rules();
    let mut file = ReplayFile::record(
        &choices(),
        &InputLog::new(Some(&config_of(&rules)), 0),
        0,
        &rules,
    );
    file.ticks = 134 * Ticks::RATE;
    file
}

#[test]
fn one_seat_is_a_seat() {
    let mut file = listed();
    file.seats = 1;
    assert_eq!(ReplayListing::row(&file, "")["seats"], "1 seat");
}

#[test]
fn a_file_that_cannot_be_played_says_why() {
    let rules = rules();
    assert_eq!(
        ReplayListing::reason(Some(&mut listed()), &rules),
        "",
        "as recorded"
    );
    let mut changed = listed();
    let mut log = (**changed.log.as_ref().unwrap()).clone();
    log.data_hash = "other numbers".into();
    changed.log = Some(Arc::new(log));
    assert_eq!(
        ReplayListing::reason(Some(&mut changed), &rules),
        ReplayListing::CHANGED
    );
    let mut jumped = listed();
    jumped.log = Some(Arc::new(InputLog::new(Some(&config_of(&rules)), 40)));
    assert_eq!(
        ReplayListing::reason(Some(&mut jumped), &rules),
        ReplayListing::MIDWAY
    );
    assert_eq!(
        ReplayListing::reason(None, &rules),
        ReplayListing::UNREADABLE
    );
    assert_eq!(
        ReplayListing::row(&jumped, ReplayListing::MIDWAY)["reason"],
        ReplayListing::MIDWAY
    );
}
