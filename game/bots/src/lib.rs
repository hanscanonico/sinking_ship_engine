//! The bots, ported from the Godot game's ai/ into the sim (`sim::ai`), thinking in parallel
//! each tick: [`JobSpread`] asks a match's seats for their frames, and shows them each
//! snapshot, side by side on a `shoal_jobs::JobPool`. Every bot owns its whole world
//! (docs/sim-architecture.md), and the runner gathers frames by seat, so a match plays to the
//! same digest on 1 thread or 20 (`tests/parallel.rs`).

use shoal_jobs::JobPool;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::spread::{SeatSlot, Spread};
use std::sync::Arc;

/// A match's seats spread over a job pool, a seat to a job.
pub struct JobSpread(pub Arc<JobPool>);

impl Spread for JobSpread {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        self.0
            .par_chunks_mut(seats, 1, |_, seat| work(&mut seat[0]));
    }
}

/// The data folder, beside the workspace.
pub fn data_root() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned()
}

/// A match as `make match` makes one: a ship, a seed and a number of seats, the rest the
/// data's default match. Panics with every problem where the choices make none.
pub fn config(ship: &str, seed: u64, seats: usize) -> Arc<MatchConfig> {
    let args = MatchArgs::parse(&[
        format!("--ship={ship}"),
        format!("--seed={seed}"),
        format!("--seats={seats}"),
        format!("--data={}", data_root()),
    ]);
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

/// A runner of a config's match, every seat a bot, its seats spread over `pool` when given.
pub fn bots_only(config: &Arc<MatchConfig>, pool: Option<&Arc<JobPool>>) -> MatchRunner {
    let mut runner = RunMatch::bots_only(config);
    if let Some(pool) = pool {
        runner.set_spread(Arc::new(JobSpread(Arc::clone(pool))));
    }
    runner
}
