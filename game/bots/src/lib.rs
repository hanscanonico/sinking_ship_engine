//! The bots (`sim::ai`) thinking in parallel each tick: [`JobSpread`] asks a match's seats for
//! their frames and shows them each snapshot on a `shoal_jobs::JobPool`. Every bot owns its world
//! (docs/sim-architecture.md), so a match plays to the same digest on 1 thread or 20.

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

pub mod bake;
pub mod checks;
pub mod dump;

/// A match's seats spread over a job pool, a seat to a job, the heaviest first (ADR 0015): a seat
/// about to think costs many times one stepping along its route. Answers are gathered by seat, so
/// the order the workers take them in changes nothing.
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

/// A runner of a config's match, every seat a bot, spread over `pool` when given; their walk
/// graph of her decks built once and copied for each (ADR 0010). Plays as `RunMatch::bots_only`
/// does: a floor warmed ahead is what any bot would have built (ShapeStock).
pub fn bots_only(config: &Arc<MatchConfig>, pool: Option<&Arc<JobPool>>) -> MatchRunner {
    match pool {
        None => RunMatch::bots_only(config),
        Some(pool) => with_seats(config, pool, Vec::new()),
    }
}

/// A runner of a config's match whose given seats are played by their sources (a local player's,
/// say) and every other seat by a bot of its config's tier; the bots' floors copied from one walk
/// graph (ADR 0010), the seats asked and shown side by side on `pool`.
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
