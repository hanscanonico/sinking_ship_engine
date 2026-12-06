//! Where a crowd's bots spend a tick (ADR 0015): each tick's two spreads (the seats' frames,
//! then what they make of the snapshot) timed seat by seat on the game's pool, so that the
//! wall time can be set beside the CPU the seats took and the slowest seat's share of it.
//!
//! ```sh
//! cargo run --release -p bots --example profile -- titanic 128 --seconds 60
//! ```
//!
//! Prints, over the ticks after the warm-up: the tick's wall time, the frames' and the looks'
//! wall times, the CPU the seats took in all, the slowest seat's time, and how far the wall
//! time stands above an even split of the CPU over the pool (the fork-join's wait). Then the
//! heaviest ticks one by one.

use shoal_jobs::JobPool;
use sim::spread::{SeatSlot, Spread};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// One spread's figures: its wall time, the seats' CPU in all and the slowest seat's.
#[derive(Clone, Copy, Default, Debug)]
struct Pass {
    wall: f64,
    cpu: f64,
    slowest: f64,
}

/// A tick after the warm-up: its number, its wall time, its frames' pass and its looks'.
type Row = (i32, f64, Pass, Pass);

struct Timed {
    pool: Arc<JobPool>,
    passes: Mutex<Vec<Pass>>,
}

impl Spread for Timed {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let times = Mutex::new(vec![0.0; seats.len()]);
        let t = Instant::now();
        // In the order `bots::JobSpread` hands them out: the heaviest first, else IN_ORDER=1.
        let mut order: Vec<&mut SeatSlot> = seats.iter_mut().collect();
        if std::env::var_os("IN_ORDER").is_none() {
            order.sort_by_key(|seat| std::cmp::Reverse(seat.weight()));
        }
        self.pool.par_chunks_mut(&mut order, 1, |i, seat| {
            let t = Instant::now();
            work(&mut *seat[0]);
            times.lock().unwrap()[i] = t.elapsed().as_secs_f64() * 1e3;
        });
        let wall = t.elapsed().as_secs_f64() * 1e3;
        let times = times.into_inner().unwrap();
        self.passes.lock().unwrap().push(Pass {
            wall,
            cpu: times.iter().sum(),
            slowest: times.iter().copied().fold(0.0, f64::max),
        });
    }
}

fn quantiles(times: &[f64]) -> String {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    format!(
        "median {:7.2}  p90 {:7.2}  p99 {:7.2}  max {:7.2}",
        at(0.5),
        at(0.9),
        at(0.99),
        sorted[sorted.len() - 1]
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(|v| v.parse::<u64>().unwrap_or_else(|_| panic!("{name} N")))
    };
    let ship = args.first().map_or("titanic", |s| s.as_str());
    let seats: usize = args.get(1).map_or(128, |s| s.parse().expect("seats"));
    let seconds = option("--seconds").unwrap_or(60) as i32;
    let warmup = option("--warmup").unwrap_or(5) as i32 * 30;
    let hardware = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = option("--threads").map_or(hardware.saturating_sub(2).max(1), |n| n as usize);
    let pool = Arc::new(JobPool::new(threads));

    let config = bots::config(ship, 1701, seats);
    let mut runner = bots::bots_only(&config, Some(&pool));
    let timed = Arc::new(Timed {
        pool: Arc::clone(&pool),
        passes: Mutex::new(Vec::new()),
    });
    runner.set_spread(timed.clone());
    let mut rows: Vec<Row> = Vec::new();
    while !runner.is_over() && runner.tick() < seconds * 30 {
        timed.passes.lock().unwrap().clear();
        let t = Instant::now();
        runner.step();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let passes = timed.passes.lock().unwrap().clone();
        if runner.tick() > warmup && passes.len() == 2 {
            rows.push((runner.tick(), ms, passes[0], passes[1]));
        }
    }
    println!(
        "{ship} {seats} seats, pool of {threads}, {} ticks; at tick {} the digest is {}",
        rows.len(),
        runner.tick(),
        runner.digest.hex()
    );
    let col = |f: &dyn Fn(&Row) -> f64| rows.iter().map(f).collect::<Vec<_>>();
    println!("tick wall         {}", quantiles(&col(&|r| r.1)));
    println!("frames wall       {}", quantiles(&col(&|r| r.2.wall)));
    println!("frames cpu        {}", quantiles(&col(&|r| r.2.cpu)));
    println!("frames slowest    {}", quantiles(&col(&|r| r.2.slowest)));
    println!("looks wall        {}", quantiles(&col(&|r| r.3.wall)));
    println!("looks cpu         {}", quantiles(&col(&|r| r.3.cpu)));
    println!("looks slowest     {}", quantiles(&col(&|r| r.3.slowest)));
    println!(
        "frames wait       {}",
        quantiles(&col(&|r| r.2.wall - r.2.cpu / threads as f64))
    );
    println!(
        "rest (sim)        {}",
        quantiles(&col(&|r| r.1 - r.2.wall - r.3.wall))
    );
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("heaviest ticks: tick, wall, frames wall/cpu/slowest, looks wall/cpu/slowest");
    for r in rows.iter().take(12) {
        println!(
            "  {:5} {:7.2} | {:6.2} {:7.2} {:6.2} | {:6.2} {:6.2} {:6.2}",
            r.0, r.1, r.2.wall, r.2.cpu, r.2.slowest, r.3.wall, r.3.cpu, r.3.slowest
        );
    }
}
