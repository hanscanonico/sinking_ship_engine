//! The tick she parts, timed as the game steps it (ADR 0020, 0060): a bots-only match made as
//! `MatchLoop` makes one, her shapes warmed ahead and the rest beside her (`Warming`), against
//! the same match cold, its shapes built by their first readers. Each steps to some seconds
//! past her parting; the slowest ticks of each are printed, with where she parted.
//!
//! `cargo run --release -p last_one_dry --example parting -- [ship [seats [fast]]]`

use last_one_dry::match_loop::{MatchLoop, Warming};
use shoal_jobs::JobPool;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::sinking::sink_timeline::EventKind;
use std::sync::Arc;
use std::time::Instant;

/// The game's log lines on stderr: when her shapes are warmed and taken in.
struct Said;

impl log::Log for Said {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info && metadata.target().starts_with("last_one_dry")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("  {}", record.args());
        }
    }

    fn flush(&self) {}
}

fn config(ship: &str, seats: &str, fast: bool) -> Arc<MatchConfig> {
    let mut given = vec![
        format!("--ship={ship}"),
        "--seed=1701".into(),
        format!("--seats={seats}"),
        format!("--data={}", bots::data_root()),
    ];
    if fast {
        given.push("--fast".into());
    }
    let mut problems = Vec::new();
    RunMatch::chosen_config(&MatchArgs::parse(&given), &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

/// The tick her hull first parts, if it does.
fn parting(config: &MatchConfig) -> Option<i32> {
    let schedule = config.schedule();
    let timeline = schedule.timeline()?;
    let parted = timeline
        .events
        .iter()
        .find(|e| e.kind == EventKind::Parted)?;
    Some(schedule.physics_tick(parted.seconds))
}

/// The match made (warmed or cold) and stepped to `until`: how long making it took, and each
/// tick's time in milliseconds.
fn played(
    config: &Arc<MatchConfig>,
    pool: &Arc<JobPool>,
    warm: bool,
    until: i32,
) -> (f64, Vec<(i32, f64)>) {
    let made = Instant::now();
    let sim = MatchSim::create(config);
    let warming = if warm {
        Warming::ahead(&sim, false)
    } else {
        None
    };
    let runner = bots::with_seats_on(sim, pool, Vec::new());
    let mut game = MatchLoop::of(runner, -1, Arc::default(), None);
    game.warming = warming;
    let made = made.elapsed().as_secs_f64();
    let mut ticks = Vec::new();
    while game.now.tick < until && !game.done() {
        let tick = game.now.tick;
        let t = Instant::now();
        game.step();
        ticks.push((tick, t.elapsed().as_secs_f64() * 1e3));
    }
    (made, ticks)
}

fn main() {
    let _ = log::set_logger(&Said).map(|()| log::set_max_level(log::LevelFilter::Info));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ship = args.first().map_or("titanic", String::as_str);
    let seats = args.get(1).map_or("8", String::as_str);
    let fast = args.get(2).is_some_and(|a| a == "fast");
    let config_of = || config(ship, seats, fast);
    let Some(parted) = parting(&config_of()) else {
        println!("{ship} never parts");
        return;
    };
    let until = parted + 10 * sim::ticks::Ticks::RATE;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let pool = Arc::new(JobPool::new((threads / 2).max(1)));
    println!(
        "{ship}, {seats} seats{}: she parts at tick {parted}",
        if fast { ", fast" } else { "" }
    );
    for warm in [false, true] {
        // A config of its own each: the stock is the config's.
        let (made, mut ticks) = played(&config_of(), &pool, warm, until);
        let near: Vec<f64> = ticks
            .iter()
            .filter(|(tick, _)| (tick - parted).abs() <= 2 * sim::ticks::Ticks::RATE)
            .map(|(_, ms)| *ms)
            .collect();
        let near_most = near.iter().copied().fold(0.0, f64::max);
        ticks.sort_by(|a, b| b.1.total_cmp(&a.1));
        let slowest: Vec<String> = ticks
            .iter()
            .take(5)
            .map(|(tick, ms)| format!("{ms:.0} ms at {tick}"))
            .collect();
        println!(
            "{}: made in {made:.2} s; slowest tick within 2 s of her parting {near_most:.0} ms; slowest {}",
            if warm { "warmed" } else { "cold" },
            slowest.join(", ")
        );
    }
}
