//! The README's CPU benchmarks (ADR 0001's definition of done): for each case, a match's load
//! (her config, her sinking schedule, the sim and every bot's floors) and its ticks (sim and
//! bots together, the warm-up left out), on a job pool sized as the game sizes it: every
//! hardware thread but two, which the game keeps for its window and its match threads
//! (ADR 0007). Prints the machine, then a markdown table.
//!
//! ```sh
//! cargo run --release -p bots --example benchmarks
//! cargo run --release -p bots --example benchmarks -- --seconds 60 --warmup 5 titanic:8 steamer:8
//! ```
//!
//! Cases are `ship:seats` (default `titanic:8 titanic:64 titanic:128 steamer:8`). Options:
//! `--seconds N` of match ticked per case (120), `--warmup S` seconds of it left out of the
//! ticks' figures (5), `--seed N` (1701), `--threads N` for the pool (hardware threads - 2).
//! Each case is the game's own: `bots::config` (Crowd mode from 64 seats, ADR 0006) and
//! `bots::bots_only` (floors copied from one walk graph, ADR 0010), every seat a bot.

use shoal_jobs::JobPool;
use sim::spread::{SeatSlot, Spread};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// A spread that times what it runs: the bots' share of a tick (their frames and what they make
/// of each snapshot); the rest of the tick is the sim's.
struct Timed {
    inner: bots::JobSpread,
    spent: Mutex<f64>,
}

impl Spread for Timed {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let t = Instant::now();
        self.inner.each(seats, work);
        *self.spent.lock().unwrap() += t.elapsed().as_secs_f64() * 1e3;
    }
}

/// Median, p99 and worst of some times.
fn quantiles(times: &[f64]) -> (f64, f64, f64) {
    if times.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.99), sorted[sorted.len() - 1])
}

/// One case's figures, in seconds for the load and milliseconds for the ticks.
struct Case {
    ship: String,
    seats: usize,
    config: f64,
    schedule: f64,
    bots: f64,
    first_tick: f64,
    ticks: usize,
    tick: (f64, f64, f64),
    bots_p99: f64,
    sim_p99: f64,
}

fn run(ship: &str, seats: usize, seed: u64, ticks: i32, warmup: i32, pool: &Arc<JobPool>) -> Case {
    let t = Instant::now();
    let config = bots::config(ship, seed, seats);
    let configured = t.elapsed().as_secs_f64();
    let _ = config.schedule();
    let scheduled = t.elapsed().as_secs_f64();
    let mut runner = bots::bots_only(&config, Some(pool));
    let made = t.elapsed().as_secs_f64();
    let timed = Arc::new(Timed {
        inner: bots::JobSpread(Arc::clone(pool)),
        spent: Mutex::new(0.0),
    });
    runner.set_spread(timed.clone());
    let (mut whole, mut bots, mut sim) = (Vec::new(), Vec::new(), Vec::new());
    let mut first_tick = 0.0;
    while !runner.is_over() && runner.tick() < ticks {
        *timed.spent.lock().unwrap() = 0.0;
        let t = Instant::now();
        runner.step();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if runner.tick() == 1 {
            first_tick = ms;
        }
        if runner.tick() > warmup {
            let b = *timed.spent.lock().unwrap();
            whole.push(ms);
            bots.push(b);
            sim.push(ms - b);
        }
    }
    let case = Case {
        ship: ship.to_owned(),
        seats,
        config: configured,
        schedule: scheduled - configured,
        bots: made - scheduled,
        first_tick,
        ticks: whole.len(),
        tick: quantiles(&whole),
        bots_p99: quantiles(&bots).1,
        sim_p99: quantiles(&sim).1,
    };
    eprintln!(
        "{ship} {seats}: load {:.2} s, {} ticks after the warm-up, p99 {:.2} ms, at tick {}{}",
        made,
        case.ticks,
        case.tick.1,
        runner.tick(),
        if runner.is_over() {
            " (match over)"
        } else {
            ""
        }
    );
    case
}

/// The CPU's brand string, as CPUID gives it.
fn cpu_name() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        // Leaves 0x8000_0002..=4 hold the brand string wherever leaf 0x8000_0000 says so.
        let most = __cpuid(0x8000_0000).eax;
        if most >= 0x8000_0004 {
            let mut bytes = Vec::with_capacity(48);
            for leaf in 0x8000_0002..=0x8000_0004u32 {
                let r = __cpuid(leaf);
                for word in [r.eax, r.ebx, r.ecx, r.edx] {
                    bytes.extend_from_slice(&word.to_le_bytes());
                }
            }
            let name = String::from_utf8_lossy(&bytes);
            return name.trim_matches(char::from(0)).trim().to_owned();
        }
    }
    std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "an unknown CPU".to_owned())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(|v| v.parse::<u64>().unwrap_or_else(|_| panic!("{name} N")))
    };
    let seconds = option("--seconds").unwrap_or(120) as i32;
    let warmup = option("--warmup").unwrap_or(5) as i32;
    let seed = option("--seed").unwrap_or(1701);
    let hardware = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = option("--threads").map_or(hardware.saturating_sub(2).max(1), |n| n as usize);
    let mut cases: Vec<(String, usize)> = Vec::new();
    let mut skip = false;
    for a in &args {
        if std::mem::take(&mut skip) {
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        let (ship, seats) = a.split_once(':').unwrap_or((a, "8"));
        cases.push((ship.to_owned(), seats.parse().expect("ship:seats")));
    }
    if cases.is_empty() {
        cases = [
            ("titanic", 8),
            ("titanic", 64),
            ("titanic", 128),
            ("steamer", 8),
        ]
        .map(|(s, n)| (s.to_owned(), n))
        .to_vec();
    }

    let pool = Arc::new(JobPool::new(threads));
    let results: Vec<Case> = cases
        .iter()
        .map(|(ship, seats)| run(ship, *seats, seed, seconds * 30, warmup * 30, &pool))
        .collect();

    println!(
        "Machine: {}, {hardware} hardware threads, {}; bots on a pool of {threads} threads \
         (hardware threads - 2, as the game sizes it).",
        cpu_name(),
        std::env::consts::OS
    );
    println!(
        "Each case: seed {seed}, every seat a bot, {seconds} s of match at 30 Hz, the first \
         {warmup} s left out of the ticks' figures.\n"
    );
    println!(
        "| Ship | Seats | Config | Schedule | Sim & bots made | Load | First tick | Ticks | Tick median | Tick p99 | Tick max | Bots p99 | Sim p99 |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for c in &results {
        let (median, p99, max) = c.tick;
        println!(
            "| {} | {} | {:.2} s | {:.2} s | {:.2} s | **{:.2} s** | {:.1} ms | {} | {:.2} ms | **{:.2} ms** | {:.1} ms | {:.2} ms | {:.2} ms |",
            c.ship,
            c.seats,
            c.config,
            c.schedule,
            c.bots,
            c.config + c.schedule + c.bots,
            c.first_tick,
            c.ticks,
            median,
            p99,
            max,
            c.bots_p99,
            c.sim_p99
        );
    }
}
