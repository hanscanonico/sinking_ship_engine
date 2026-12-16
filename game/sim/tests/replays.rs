//! C#'s ReplayNamesTests (R3, #211).

use sim::byte_cursor::{ByteCursor, Variant};
use sim::input_log::InputLog;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::replay_file::ReplayFile;
use sim::replay_listing::ReplayListing;
use sim::replay_names::{ReplayNames, Stamp};
use std::sync::Arc;

#[test]
fn a_replay_is_named_for_its_moment_ship_and_seed() {
    assert_eq!(
        ReplayNames::file_name(
            &Stamp {
                year: 2026,
                month: 10,
                day: 20,
                hour: 9,
                minute: 5,
                second: 7,
            },
            "steamer",
            1701
        ),
        "2026-10-20_09-05-07_steamer_1701"
    );
}

#[test]
fn a_prune_drops_the_oldest_past_the_kept_count() {
    let paths: Vec<String> = [
        "user://replays/2026-10-20_09-00-00_steamer_1.replay",
        "user://replays/2026-10-19_23-59-59_trawler_2.replay",
        "user://replays/2026-10-20_10-00-00_steamer_3.replay",
        "user://replays/2026-10-18_08-00-00_steamer_4.replay",
    ]
    .iter()
    .map(|path| path.to_string())
    .collect();
    assert_eq!(
        ReplayNames::to_prune(&paths, 2),
        vec![
            "user://replays/2026-10-19_23-59-59_trawler_2.replay",
            "user://replays/2026-10-18_08-00-00_steamer_4.replay",
        ],
        "the two oldest, oldest last"
    );
    assert!(
        ReplayNames::to_prune(&paths, 4).is_empty(),
        "nothing past four"
    );
    assert!(
        ReplayNames::to_prune(&paths, 9).is_empty(),
        "nothing past nine"
    );
}

#[test]
fn a_file_without_a_date_is_never_pruned() {
    let paths: Vec<String> = [
        "user://replays/keep_me.replay",
        "user://replays/2026-10-20_09-00-00_steamer_1.replay",
        "user://replays/2026-10-20_08-00-00_steamer_2.replay",
    ]
    .iter()
    .map(|path| path.to_string())
    .collect();
    assert_eq!(
        ReplayNames::to_prune(&paths, 1),
        vec!["user://replays/2026-10-20_08-00-00_steamer_2.replay"]
    );
}

/// Header set by hand: these cases need no MatchConfig (P2).
fn bare_log() -> Arc<InputLog> {
    let mut log = InputLog::new(None, 0);
    log.match_seed = 1701;
    log.seats = 8;
    log.data_hash = "hash".into();
    Arc::new(log)
}

fn choices() -> MatchChoices {
    let mut chosen = MatchChoices::new();
    chosen.seed_text = "1701".into();
    chosen
}

#[test]
fn a_file_with_no_log_or_a_jump_start_says_why() {
    let rules = Arc::new(MatchRules::default());
    assert_eq!(
        ReplayListing::reason(None, &rules),
        ReplayListing::UNREADABLE
    );
    let mut jumped = ReplayFile {
        choices: Some(choices()),
        log: Some(Arc::new(InputLog::new(None, 40))),
        ..ReplayFile::default()
    };
    assert_eq!(
        ReplayListing::reason(Some(&mut jumped), &rules),
        ReplayListing::MIDWAY
    );
    assert!(!jumped.playable(&rules), "a match that started at tick 40");
}

#[test]
fn every_choice_comes_back_including_the_hit() {
    let mut chosen = choices();
    chosen.ship = "trawler".into();
    chosen.seats = 3;
    chosen.bot_tier = "normal".into();
    chosen.fast = true;
    chosen.bonuses = false;
    chosen.scenario = "steamer_coast".into();
    chosen.hit = "bow".into();
    let file = ReplayFile {
        choices: Some(chosen.clone()),
        log: Some(bare_log()),
        recorded_at: 1_760_000_000,
        ..ReplayFile::default()
    };
    let back = ReplayFile::from_bytes(&file.to_bytes(), "").expect("the bytes read back");
    assert_eq!(back.choices.unwrap().fields(), chosen.fields());
    assert_eq!(back.recorded_at, 1_760_000_000);
}

/// From before the battle royale went (ADR 0056); whether it plays is its data hash's to say.
#[test]
fn a_file_naming_the_goal_still_reads() {
    let mut chosen = choices();
    chosen.ship = "trawler".into();
    chosen.seats = 3;
    let file = ReplayFile {
        choices: Some(chosen.clone()),
        log: Some(bare_log()),
        ..ReplayFile::default()
    };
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
    let mut fields = chosen.fields();
    fields.insert(5, ("goal".into(), Variant::from("survival")));
    written.put_s32(fields.len() as i32);
    for (field, value) in &fields {
        written.put_string(field);
        written.put_var(value);
    }
    written.put_bytes(&bare_log().to_bytes());
    let back = ReplayFile::from_bytes(&written.bytes(), "").expect("an old file reads");
    assert_eq!(back.choices.unwrap().fields(), chosen.fields());
}

#[test]
fn short_or_garbled_bytes_are_refused_without_a_crash() {
    let file = ReplayFile {
        choices: Some(choices()),
        log: Some(bare_log()),
        recorded_at: 1_760_000_000,
        ..ReplayFile::default()
    };
    let bytes = file.to_bytes();
    assert!(ReplayFile::from_bytes(&[], "").is_none(), "nothing");
    assert!(
        ReplayFile::from_bytes(&bytes[..bytes.len() / 2], "").is_none(),
        "cut short"
    );
    let mut garbled = bytes.clone();
    garbled[1] ^= 0xFF;
    assert!(
        ReplayFile::from_bytes(&garbled, "").is_none(),
        "a wrong magic"
    );
    let mut appended = bytes;
    appended.push(7);
    assert!(
        ReplayFile::from_bytes(&appended, "").is_none(),
        "bytes past the end"
    );
    assert!(
        InputLog::from_bytes(&[1, 2, 3]).is_none(),
        "a log of three bytes"
    );
}
