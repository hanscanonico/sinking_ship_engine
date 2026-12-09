//! The bots, ported from the Godot game's ai/ into the sim (`sim::ai`), thinking in parallel
//! each tick: [`JobSpread`] asks a match's seats for their frames, and shows them each
//! snapshot, side by side on a `shoal_jobs::JobPool`. Every bot owns its whole world
//! (docs/sim-architecture.md), and the runner gathers frames by seat, so a match plays to the
//! same digest on 1 thread or 20 (`tests/parallel.rs`).

use shoal_jobs::JobPool;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_source::InputSource;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::spread::{SeatSlot, Spread};
use std::sync::Arc;

pub mod checks;

/// A match's seats spread over a job pool, a seat to a job, the heaviest handed out first
/// (ADR 0015): a seat about to think costs many times one stepping along its route, and one
/// started last holds the whole tick up. The order is the workers' alone; every seat's answer
/// is its own and gathered by seat, so the match plays the same.
pub struct JobSpread(pub Arc<JobPool>);

impl Spread for JobSpread {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let mut order: Vec<&mut SeatSlot> = seats.iter_mut().collect();
        // Stable: of seats as heavy, the lower first.
        order.sort_by_key(|seat| std::cmp::Reverse(seat.weight()));
        self.0
            .par_chunks_mut(&mut order, 1, |_, seat| work(&mut *seat[0]));
    }
}

/// The data folder: `data/` beside a shipped game's executable, else this checkout's.
pub fn data_root() -> String {
    shoal_paths::find("data", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data"))
        .to_string_lossy()
        .into_owned()
}

/// A match as `make match` makes one: a ship, a seed and a number of seats, the rest the
/// data's default match. Panics with every problem where the choices make none.
pub fn config(ship: &str, seed: u64, seats: usize) -> Arc<MatchConfig> {
    if seats as i32 >= sim::crowd::FEWEST {
        // Crowd mode (ADR 0006): her match at her own most seats, then crowded.
        let own = config(ship, seed, 0);
        let most = own.ship.max_seats as usize;
        let own = config(ship, seed, most);
        return Arc::new(
            sim::crowd::crowd_config(&own, seats as i32)
                .unwrap_or_else(|| panic!("no crowd of {seats} on {ship}")),
        );
    }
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

/// A runner of a config's match, every seat a bot, its seats spread over `pool` when given:
/// each bot's floors made side by side with the others' (their walk graph of her decks, built
/// once, a third of a second on a liner, and copied for each: ADR 0010), then its thinking
/// and its watching, tick after tick.
/// What it makes is what `RunMatch::bots_only` makes in turn: each bot's world is its own,
/// and its floors are what any one of them would have built (ShapeStock), so the match plays
/// the same whichever bot claims a floor warmed ahead.
pub fn bots_only(config: &Arc<MatchConfig>, pool: Option<&Arc<JobPool>>) -> MatchRunner {
    match pool {
        None => RunMatch::bots_only(config),
        Some(pool) => with_seats(config, pool, Vec::new()),
    }
}

/// A runner of a config's match whose seats given are played by their sources (a local
/// player's, say) and every other seat by a bot of its config's tier, as C#'s MatchLoop fills
/// them (BotInputSource.Fill): her decks' walk graph built once, the bots' floors copied
/// from it side by side on `pool` (ADR 0010), and its seats asked and shown side by side on
/// it from then on.
pub fn with_seats(
    config: &Arc<MatchConfig>,
    pool: &Arc<JobPool>,
    seated: Vec<(i32, Box<dyn InputSource>)>,
) -> MatchRunner {
    with_seats_on(MatchSim::create(config), pool, seated)
}

/// [`with_seats`] over a sim made already: one whose shapes were warmed before its bots were
/// made (`ShapeWarmer::ahead`), as the game makes its matches.
pub fn with_seats_on(
    sim: MatchSim,
    pool: &Arc<JobPool>,
    mut seated: Vec<(i32, Box<dyn InputSource>)>,
) -> MatchRunner {
    let config = &Arc::clone(&sim.config);
    let profile = Arc::new(
        BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("the bot profiles")
            .expect("the match's bot tier"),
    );
    let bots: Vec<i32> = (0..config.seats)
        .filter(|seat| !seated.iter().any(|(taken, _)| taken == seat))
        .collect();
    if !bots.is_empty() {
        // Her decks' walk graph built once, here, before the copies side by side (ADR 0010).
        BotInputSource::decks_like(config);
    }
    let floors = pool.par_map(&bots, 1, |_| BotInputSource::floors_of(config));
    let mut floors = bots.iter().copied().zip(floors).collect::<Vec<_>>();
    let sources: Vec<Box<dyn InputSource>> = (0..config.seats)
        .map(|seat| {
            if let Some(at) = seated.iter().position(|(taken, _)| *taken == seat) {
                return seated.remove(at).1;
            }
            let at = floors
                .iter()
                .position(|(bot, _)| *bot == seat)
                .expect("a bot's floors");
            let (_, floors) = floors.remove(at);
            Box::new(BotInputSource::new(
                seat,
                Arc::clone(&profile),
                Arc::clone(config),
                Some(floors),
            )) as Box<dyn InputSource>
        })
        .collect();
    let mut runner = MatchRunner::new(sim, sources);
    runner.set_spread(Arc::new(JobSpread(Arc::clone(pool))));
    runner
}
