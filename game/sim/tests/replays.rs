//! C#'s ReplayNamesTests and ReplayClockTests: a saved replay is named for when it was
//! recorded, its ship and its seed, and pruned by that name (R3, #211); the replay clock steps
//! the timeline as the speed and the frames add up to (R4, #212).

use sim::byte_cursor::{ByteCursor, Variant};
use sim::input_log::InputLog;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::replay_clock::ReplayClock;
use sim::replay_file::ReplayFile;
use sim::replay_listing::ReplayListing;
use sim::replay_names::{ReplayNames, Stamp};
use sim::ticks::Ticks;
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

const LADDER: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
const FRAME: f64 = 1.0 / 60.0;

fn clock() -> ReplayClock {
    ReplayClock::new(&LADDER)
}

fn ticks_over(clock: &mut ReplayClock, frames: i32, delta: f64) -> i32 {
    let mut ticks = 0;
    for _ in 0..frames {
        ticks += clock.advance(delta, false);
    }

    ticks
}

#[test]
fn a_second_of_frames_steps_a_second_of_match_at_one_times() {
    assert_eq!(ticks_over(&mut clock(), 60, FRAME), Ticks::RATE);
}

#[test]
fn the_speed_scales_the_ticks_stepped() {
    let mut slow = clock();
    slow.speed_down();
    slow.speed_down();
    assert_eq!(slow.speed(), 0.25);
    assert_eq!(
        ticks_over(&mut slow, 60, FRAME),
        7,
        "a quarter of a second of match, rounded down"
    );
    let mut fast = clock();
    for _ in 0..3 {
        fast.speed_up();
    }

    assert_eq!(fast.speed(), 8.0);
    assert_eq!(
        fast.advance(FRAME, false),
        4,
        "eight times 1/60 s is four ticks"
    );
}

#[test]
fn a_stall_is_capped_and_never_fast_forwards() {
    let mut clock = clock();
    assert_eq!(
        clock.advance(1.0, false),
        ReplayClock::MAX_STEPS_PER_FRAME,
        "a second's stall"
    );
    assert_eq!(
        clock.advance(FRAME, false),
        1,
        "the next frame steps one, not the rest"
    );
}

#[test]
fn paused_or_at_the_end_nothing_steps() {
    let mut clock = clock();
    clock.paused = true;
    assert_eq!(ticks_over(&mut clock, 60, FRAME), 0, "paused");
    assert_eq!(clock.alpha(), 0.0, "and nothing is carried");
    clock.paused = false;
    assert_eq!(clock.advance(1.0, true), 0, "at the end");
}

#[test]
fn alpha_is_how_far_into_the_next_tick() {
    let mut clock = clock();
    assert_eq!(clock.advance(FRAME, false), 0);
    assert!((clock.alpha() - 0.5).abs() <= 0.001, "half a tick in");
    clock.reset();
    assert_eq!(clock.alpha(), 0.0, "dropped by a reset");
}

#[test]
fn the_ladder_clamps_at_both_ends() {
    let mut clock = clock();
    for _ in 0..10 {
        clock.speed_up();
    }

    assert_eq!(clock.speed(), 8.0);
    for _ in 0..10 {
        clock.speed_down();
    }

    assert_eq!(clock.speed(), 0.25);
    assert_eq!(ReplayClock::new(&[]).speed(), 1.0, "no ladder: one times");
}

/// A log of no match's config, its header set by hand: the cases below need no MatchConfig
/// (P2); those that play or check a match are ported with it.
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
fn who_won_is_worded_for_the_local_seat_the_sea_and_a_match_left_early() {
    assert_eq!(ReplayListing::winner_text(0, true, false), "You won");
    assert_eq!(ReplayListing::winner_text(-1, true, false), "The sea won");
    assert_eq!(
        ReplayListing::winner_text(-1, false, false),
        "Left unfinished"
    );
}

#[test]
fn a_watched_match_names_its_bots_as_the_match_did() {
    assert_eq!(ReplayListing::winner_text(0, true, true), "Bot 1 won");
    assert_eq!(ReplayListing::winner_text(6, true, true), "Bot 7 won");
    assert_eq!(ReplayListing::winner_text(-1, true, true), "The sea won");
}

#[test]
fn the_row_reads_off_the_summary() {
    let mut file = ReplayFile {
        choices: Some(choices()),
        log: Some(bare_log()),
        ship: "steamer".into(),
        match_seed: 1701,
        seats: 8,
        ticks: 134 * Ticks::RATE,
        winner: 3,
        ended: true,
        ..ReplayFile::default()
    };
    let row = ReplayListing::row(&file, "");
    let words: Vec<(&str, &str)> = row.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(
        words,
        vec![
            ("ship", "Steamer"),
            ("seed", "Seed 1701"),
            ("seats", "8 seats"),
            ("length", "02:14.0"),
            ("winner", "Bot 3 won"),
            ("reason", ""),
        ]
    );
    file.seats = 1;
    assert_eq!(ReplayListing::row(&file, "")["seats"], "1 seat");
    file.choices.as_mut().unwrap().watch = true;
    file.winner = 6;
    assert_eq!(ReplayListing::row(&file, "")["winner"], "Bot 7 won");
    assert_eq!(
        ReplayListing::row(&file, ReplayListing::MIDWAY)["reason"],
        ReplayListing::MIDWAY
    );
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

/// A file from before the battle royale went names the goal its match was played for (ADR
/// 0056): it reads, its goal let be, and its other choices come back — whether it plays is its
/// data hash's to say.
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
    let mut appended = bytes.clone();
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
