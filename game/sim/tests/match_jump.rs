//! The C# `MatchJumpTests` (ported from the Godot tests/unit/core/test_match_jump.gd): a match
//! jumped to a moment of its sinking (MatchJump): a snapshot at that tick, live, every seat on
//! footing the sea has not reached — and a match like any other from there, continued exactly
//! from its own snapshot (D5). The jumped match is played by bots.

mod common;

use std::sync::Arc;

use common::{matches, snapshots};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_jump::MatchJump;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::snapshot_field::field;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;

/// A seed whose match sinks her slowly by the head (seed 9, gone in 43 minutes of physics).
const SEED: i64 = 9;

/// Physics seconds after the hit: well into her slow sinking, her bow low.
const PHYS: f64 = 1800.0;

fn config() -> Arc<MatchConfig> {
    Arc::new(MatchConfig::from_rules(
        &matches::match_rules("default"),
        SEED,
        0,
        "",
        None,
    ))
}

#[test]
fn seats_stand_dry_at_the_moment_jumped_to() {
    let config = config();
    let schedule = config.schedule();
    let tick = schedule.physics_tick(PHYS);
    assert!(
        (schedule.physics_at(tick) - PHYS).abs() <= 1.0,
        "that moment, on her paced clock"
    );
    let snapshot = MatchJump::snapshot(&config, tick);
    assert_eq!(field(&snapshot, "tick").as_i32(), tick);
    assert_eq!(
        field(&snapshot, "phase").as_i32(),
        MatchPhase::Live as i32
    );
    let sim = MatchSim::from_snapshot(&snapshot, &config);
    let pose = sim.pose();
    assert!(pose.trim_deg.abs() > 2.0, "she leans by then");
    let mut dry = 0;
    for player in &sim.state.seats {
        assert_ne!(
            player.surface,
            Surfaces::NONE,
            "seat {} stands on something",
            player.seat
        );
        if !sim.surfaces.borrow().wet(player.pos, &pose) {
            dry += 1;
        }
    }

    assert_eq!(dry, config.seats, "every seat out of the water");
}

#[test]
fn a_jumped_match_continues_exactly() {
    let config = config();
    let tick = config.schedule().physics_tick(PHYS);
    let jumped = MatchSim::from_snapshot(&MatchJump::snapshot(&config, tick), &config);
    let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
        .expect("the bot profiles")
        .expect("the match's tier");
    let bots = BotInputSource::fill(&config, &Arc::new(profile), 0);
    let mut played = MatchRunner::new(jumped, bots);
    let start = played.sim.snapshot();
    played.run(Ticks::RATE * 3);
    let midway = played.sim.snapshot();
    played.run(Ticks::RATE * 3);
    let mut resumed = MatchSim::from_snapshot(&midway, &config);
    while resumed.state.tick < played.sim.state.tick {
        let row: Vec<Option<InputFrame>> = (0..config.seats)
            .map(|seat| played.input_log.frame(resumed.state.tick, seat))
            .collect();
        resumed.step(&row);
    }

    assert_eq!(
        snapshots::differs(&resumed.snapshot(), &played.sim.snapshot()),
        "",
        "from its own snapshot, the same"
    );
    assert_eq!(field(&start, "tick").as_i32(), tick);
}
