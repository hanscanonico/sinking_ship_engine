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
use sim::replay_file::{ReplayCheck, ReplayFile, Verdict};
use sim::replay_listing::ReplayListing;
use sim::ticks::Ticks;

const SEED: i64 = 1701;
const RECORDED_AT: i64 = 1_760_000_000;
const PLAYED_SECONDS: i32 = 20;

/// The build the tests record and play by: the version alone.
const BUILD: &str = env!("CARGO_PKG_VERSION");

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
    written.put_s32(1);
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

/// A recorded match kept with its runner's checkpoints (ADR 0057), its bytes read back.
fn recorded_with_checkpoints(rules: &Arc<MatchRules>, seconds: i32) -> (MatchRunner, ReplayFile) {
    let made = choices().config(rules, None).expect("a match");
    let mut played = RunMatch::bots_only(&made);
    played.run(seconds * Ticks::RATE);
    let file = ReplayFile::record(&choices(), &played.input_log, RECORDED_AT, rules)
        .with_checkpoints(&played, BUILD);
    (played, file)
}

/// The match a file makes, played again to its end, each step held to its checkpoints: the
/// ticks a divergence was told at.
fn played_again(file: &mut ReplayFile, rules: &Arc<MatchRules>) -> (ReplayCheck, Vec<i32>) {
    let config = file.config(rules).expect("its match");
    let mut replay = MatchRunner::new(MatchSim::create(&config), file.replay_sources());
    let mut check = ReplayCheck::of(file, BUILD);
    let mut told = Vec::new();
    while !replay.is_over() && replay.tick() < file.ticks {
        replay.step();
        told.extend(check.check_runner(&replay));
    }

    (check, told)
}

#[test]
fn a_file_keeps_its_build_and_checkpoints_through_bytes_and_holds_to_them() {
    let rules = rules();
    let (played, file) = recorded_with_checkpoints(&rules, 25);
    let ticks: Vec<i32> = file.checkpoints.iter().map(|kept| kept.tick).collect();
    assert_eq!(
        ticks,
        [300, 600, 750],
        "every ten seconds, and where it ended"
    );
    assert_eq!(
        file.checkpoints[2].digest,
        played.digest.hex(),
        "the last is the digest"
    );
    let mut back = ReplayFile::from_bytes(&file.to_bytes(), "").expect("the bytes read back");
    assert_eq!(back.format, ReplayFile::FORMAT);
    assert_eq!(back.build, BUILD, "the build handed in");
    assert_eq!(back.checkpoints, file.checkpoints);
    assert!(back.playable(&rules), "playable as recorded");
    let (check, told) = played_again(&mut back, &rules);
    assert!(told.is_empty(), "no divergence: {told:?}");
    assert_eq!(check.verdict(), Verdict::Verified);
    assert_eq!(check.notice(), None);
}

#[test]
fn a_tampered_checkpoint_is_told_at_its_tick() {
    let rules = rules();
    let (_, mut file) = recorded_with_checkpoints(&rules, 25);
    file.checkpoints[1].digest = "0".repeat(64);
    file.build = "0.0.9+abc".into();
    let mut back = ReplayFile::from_bytes(&file.to_bytes(), "").expect("the bytes read back");
    let (check, told) = played_again(&mut back, &rules);
    assert_eq!(told, [600], "told once, at the checkpoint that differs");
    assert_eq!(check.verdict(), Verdict::Diverged(600));
    let notice = check.notice().expect("a notice");
    assert!(notice.contains("diverged at 00:20.0"), "{notice}");
    assert!(
        notice.ends_with(&format!("(recorded by 0.0.9+abc, played by {BUILD})")),
        "both builds named: {notice}"
    );
}

/// A file of format 1, before the checkpoints: its log's hash leaves out the sea and the grid,
/// as it did then. It reads, plays, and is unverified.
#[test]
fn a_file_of_format_1_still_reads_and_plays_unverified() {
    let rules = rules();
    let (played, file) = recorded_with_checkpoints(&rules, 5);
    let config = choices().config(&rules, None).expect("a match");
    let mut log = ByteCursor::from_bytes(&played.input_log.to_bytes());
    let magic = log.bytes_next();
    assert_eq!(log.s32(), InputLog::FORMAT);
    let mut old_log = ByteCursor::new();
    old_log.put_bytes(&magic);
    old_log.put_s32(1);
    old_log.put_s64(log.s64());
    old_log.put_s32(log.s32());
    let _ = log.string();
    old_log.put_string(&config.data_hash_before_sea());
    old_log.put_s32(log.s32());
    old_log.put_s32(log.s32());
    old_log.put_bytes(&rows_of(&played.input_log));
    let mut written = ByteCursor::new();
    written.put_bytes(ReplayFile::MAGIC.as_bytes());
    written.put_s32(1);
    written.put_s64(file.recorded_at);
    written.put_string(&file.ship);
    written.put_s64(file.match_seed);
    written.put_s32(file.seats);
    written.put_s32(file.ticks);
    written.put_s32(file.winner);
    written.put_s32(0);
    let fields = file.choices.as_ref().unwrap().fields();
    written.put_s32(fields.len() as i32);
    for (field, value) in &fields {
        written.put_string(field);
        written.put_var(value);
    }

    written.put_bytes(&old_log.bytes());
    let mut back = ReplayFile::from_bytes(&written.bytes(), "").expect("a file of format 1");
    assert_eq!((back.format, back.build.as_str()), (1, ""));
    assert!(back.checkpoints.is_empty());
    assert!(back.playable(&rules), "held to the hash of its day");
    let (check, told) = played_again(&mut back, &rules);
    assert!(told.is_empty());
    assert_eq!(check.verdict(), Verdict::Unverified);
    assert!(check.notice().is_some(), "said to be unverified");
}

/// A log's frames as formats 1 and 2 kept them: a row of seven integers a seat a tick.
fn rows_of(log: &InputLog) -> Vec<u8> {
    let mut rows = Vec::new();
    for tick in log.first_tick..=log.last_tick() {
        for seat in 0..log.seats {
            let row = match log.frame(tick, seat) {
                None => [0; 7],
                Some(frame) => [
                    1,
                    frame.seat,
                    frame.tick,
                    frame.move_.x,
                    frame.move_.y,
                    frame.buttons,
                    frame.look_yaw,
                ],
            };
            for field in row {
                rows.extend_from_slice(&field.to_le_bytes());
            }
        }
    }

    rows
}

/// A crowd's match (ADR 0006) is kept as a replay (ADR 0062): its choices say it is a crowd,
/// and make it again, digest for digest. Its log is far smaller as runs than as rows.
#[test]
fn a_crowds_replay_plays_its_match_again() {
    let rules = rules();
    let mut chosen = choices();
    chosen.ship = "barque".into();
    chosen.seats = 64;
    assert!(
        !chosen.problems(&rules).is_empty(),
        "64 seats are no barque's own"
    );
    chosen.crowd = true;
    assert_eq!(chosen.problems(&rules), Vec::<String>::new());
    let played = played(&rules, Some(chosen.clone()));
    assert_eq!(played.sim.config.seats, 64);
    let file = ReplayFile::record(&chosen, &played.input_log, RECORDED_AT, &rules)
        .with_checkpoints(&played, BUILD);
    let bytes = file.to_bytes();
    let rows = rows_of(&played.input_log).len();
    assert!(
        bytes.len() * 7 < rows,
        "{} bytes for a log of {rows} in rows",
        bytes.len()
    );
    let mut back = ReplayFile::from_bytes(&bytes, "").expect("the bytes read back");
    assert!(back.choices.as_ref().unwrap().crowd);
    assert!(back.playable(&rules), "a crowd's replay is playable");
    let (check, told) = played_again(&mut back, &rules);
    assert!(told.is_empty(), "no divergence: {told:?}");
    assert_eq!(check.verdict(), Verdict::Verified);

    let mut too_many = chosen.clone();
    too_many.seats = 129;
    assert!(
        !too_many.problems(&rules).is_empty(),
        "a crowd is up to 128"
    );
}

/// The sea and the grid are in the data hash (ADR 0057): another number in either is other data.
#[test]
fn the_data_hash_takes_in_the_sea_and_the_grid() {
    let rules = rules();
    let plain = config_of(&rules);
    let wetter = config_of(&rules);
    let mut sea = (*wetter.sea()).clone();
    sea.discharge *= 0.5;
    let wetter_sea = config_of(&rules);
    wetter_sea.give_sea(sea);
    let finer = config_of(&rules);
    let mut grid = (*finer.grid()).clone();
    grid.surface_cell *= 2.0;
    let finer_grid = config_of(&rules);
    finer_grid.give_grid(grid);
    assert_eq!(
        plain.data_hash(),
        wetter.data_hash(),
        "the same data, read twice"
    );
    assert_ne!(plain.data_hash(), wetter_sea.data_hash(), "another sea");
    assert_ne!(plain.data_hash(), finer_grid.data_hash(), "another grid");
    assert_eq!(
        plain.data_hash_before_sea(),
        wetter_sea.data_hash_before_sea(),
        "the hash of format 1 leaves them out"
    );
    assert!(
        plain.holds(&wetter.data_fields()),
        "a sea read again is the same"
    );
    assert!(
        !plain.holds(&wetter_sea.data_fields()),
        "another sea is not"
    );
}

/// Choices read from a corrupt or a hostile file — a path where a name goes, a file that is no
/// JSON, a ship that does not read — are problems, never a panic, and never a file read.
#[test]
fn hostile_or_corrupt_choices_are_problems() {
    let rules = rules();
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("hostile_choices");
    let ships = folder.join("ships");
    std::fs::create_dir_all(&ships).unwrap();
    let garbage = folder.join("garbage.json");
    std::fs::write(&garbage, "{ not json").unwrap();
    std::fs::write(ships.join("steamer_broken.json"), "{ not json").unwrap();
    let garbage = garbage.to_string_lossy().replace('\\', "/");
    let named = |what: &str, set: &dyn Fn(&mut MatchChoices)| {
        let mut chosen = choices();
        set(&mut chosen);
        let mut file = ReplayFile::record(
            &chosen,
            &InputLog::new(Some(&config_of(&rules)), 0),
            0,
            &rules,
        );
        let bytes = file.to_bytes();
        let mut back = ReplayFile::from_bytes(&bytes, "").expect("it reads");
        assert_eq!(
            ReplayListing::reason(Some(&mut back), &rules),
            ReplayListing::CHANGED,
            "{what}"
        );
        assert!(!file.playable(&rules), "{what}");
    };
    named("a scenario's path", &|c| c.scenario = garbage.clone());
    named("a scenario out of the folder", &|c| {
        c.scenario = "steamer_/../../rules/brawl".into()
    });
    named("a hit's path", &|c| c.hit = garbage.clone());
    named("a ship out of the folder", &|c| {
        c.ship = "../ships/steamer".into()
    });
    named("a tier out of the folder", &|c| {
        c.bot_tier = "../rules/brawl".into()
    });

    let mut fixtures = choices();
    fixtures.fixtures = folder.to_string_lossy().into_owned();
    fixtures.scenario = garbage.clone();
    let found = fixtures.problems(&rules);
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("does not read")),
        "a fixture that is no JSON: {found:?}"
    );
    let mut broken = choices();
    broken.fixtures = folder.to_string_lossy().into_owned();
    broken.ship = "steamer_broken".into();
    let found = broken.problems(&rules);
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("steamer_broken does not read")),
        "a ship that does not read: {found:?}"
    );
    assert!(broken.config(&rules, None).is_none());
}
