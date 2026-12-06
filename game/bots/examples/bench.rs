//! How long a match's ticks take, sim and bots together, its seats asked in turn and then
//! side by side on a job pool: `cargo run --release -p bots --example bench -- [ship] [seats]
//! [seconds] [seed]` (titanic, 8, 120, 1701). Prints each run's median, p99 and worst tick
//! and whether both runs reached the same digest.

use shoal_jobs::JobPool;
use sim::spread::{InOrder, SeatSlot, Spread};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// A spread that times what it runs: the bots' share of a tick (their frames and what they
/// make of each snapshot), the rest of the tick the sim's.
struct Timed {
    inner: Arc<dyn Spread>,
    spent: Mutex<f64>,
}

impl Spread for Timed {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let t = Instant::now();
        self.inner.each(seats, work);
        *self.spent.lock().unwrap() += t.elapsed().as_secs_f64() * 1e3;
    }
}

fn quantiles(times: &[f64]) -> (f64, f64, f64) {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.99), sorted[sorted.len() - 1])
}

fn run(ship: &str, seats: usize, ticks: i32, seed: u64, pool: Option<&Arc<JobPool>>) -> String {
    let made = Instant::now();
    let config = bots::config(ship, seed, seats);
    let configured = made.elapsed();
    let mut runner = bots::bots_only(&config, None);
    let load = made.elapsed();
    let inner: Arc<dyn Spread> = match pool {
        Some(pool) => Arc::new(bots::JobSpread(Arc::clone(pool))),
        None => Arc::new(InOrder),
    };
    let timed = Arc::new(Timed {
        inner,
        spent: Mutex::new(0.0),
    });
    runner.set_spread(timed.clone());
    let (mut whole, mut bots, mut sim) = (Vec::new(), Vec::new(), Vec::new());
    let mut worst = (0.0, 0);
    while !runner.is_over() && runner.tick() < ticks {
        *timed.spent.lock().unwrap() = 0.0;
        let t = Instant::now();
        runner.step();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let b = *timed.spent.lock().unwrap();
        if ms > worst.0 {
            worst = (ms, runner.tick());
        }
        whole.push(ms);
        bots.push(b);
        sim.push(ms - b);
    }
    let how = pool.map_or("in turn".to_owned(), |p| format!("{} threads", p.threads()));
    println!(
        "{ship} {seats} seats, {how}: config {:.2} s, bots made by {:.2} s; {} ticks; worst tick {:.1} ms at tick {}",
        configured.as_secs_f64(),
        load.as_secs_f64(),
        whole.len(),
        worst.0,
        worst.1
    );
    for (name, times) in [("tick", &whole), ("bots", &bots), ("sim", &sim)] {
        let (median, p99, max) = quantiles(times);
        println!("  {name:4}: median {median:.3} ms, p99 {p99:.3} ms, worst {max:.3} ms");
    }
    format!("{} {}", runner.tick(), runner.digest.hex())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ship = args.first().map_or("titanic", |s| s.as_str());
    let seats: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    let seconds: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(120);
    let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1701);
    let ticks = seconds * 30;
    let in_turn = run(ship, seats, ticks, seed, None);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let pool = Arc::new(JobPool::new(threads));
    let spread = run(ship, seats, ticks, seed, Some(&pool));
    println!(
        "digests {}: {in_turn} / {spread}",
        if in_turn == spread { "agree" } else { "DIFFER" }
    );
}
