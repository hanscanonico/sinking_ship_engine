//! The bots thinking in parallel; each owns its world, so any pool gives one digest.

use shoal_jobs::JobPool;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_setup::{MatchSetup, Warm};
use sim::spread::{InOrder, SeatSlot, Spread};
use std::sync::Arc;

pub mod bake;
pub mod checks;
pub mod dump;
pub mod sink_variety;
pub mod watch;

/// A seat to a job, the heaviest first: a seat about to think costs many walking (ADR 0015).
pub struct JobSpread(pub Arc<JobPool>);

impl Spread for JobSpread {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let mut order: Vec<&mut SeatSlot> = seats.iter_mut().collect();
        // Stable: of seats as heavy, the lower first.
        order.sort_by_key(|seat| std::cmp::Reverse(seat.weight()));
        self.0
            .par_chunks_mut(&mut order, 1, |_, seat| work(&mut *seat[0]));
    }

    fn each_of(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        self.0.par_for(0..count, 1, work);
    }
}

/// On the pool, else in turn.
pub fn spread(pool: Option<&Arc<JobPool>>) -> Arc<dyn Spread> {
    match pool {
        Some(pool) => Arc::new(JobSpread(Arc::clone(pool))),
        None => Arc::new(InOrder),
    }
}

/// Cold, the tools' and benchmarks' match.
pub fn bots_only(config: &Arc<MatchConfig>, pool: Option<&Arc<JobPool>>) -> MatchRunner {
    MatchSetup::bots()
        .warm(Warm::Cold)
        .spread(spread(pool))
        .make(config)
        .runner
}

/// `data/` beside a shipped game's executable, else this checkout's.
pub fn data_root() -> String {
    shoal_paths::find("data", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data"))
        .to_string_lossy()
        .into_owned()
}

/// As `make match` makes one, the rest the data's default match.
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
