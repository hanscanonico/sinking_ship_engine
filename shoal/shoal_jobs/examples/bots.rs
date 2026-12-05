//! Tick benchmark: 128 bots each doing ~0.2 ms of A* pathfinding per tick.
//!
//! ```sh
//! cargo run -p shoal_jobs --release --example bots
//! ```
//!
//! Reports, per thread count, the median and p99 tick time and the speedup
//! over a plain sequential loop; then the cost of an empty scope and of a
//! fork-join round trip (one empty job per thread), with workers warm
//! (spinning) and cold (parked).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use shoal_jobs::JobPool;

const BOTS: usize = 128;
const GRID: usize = 64;
const WARMUP_TICKS: usize = 20;
const TICKS: usize = 200;

/// A fixed maze-ish grid: true = wall.
fn make_grid() -> Vec<bool> {
    let mut walls = vec![false; GRID * GRID];
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    for w in walls.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *w = s % 100 < 22;
    }
    walls
}

/// A* on the 4-connected grid; returns path length (or u32::MAX).
fn astar(walls: &[bool], start: usize, goal: usize) -> u32 {
    let h = |i: usize| ((i % GRID).abs_diff(goal % GRID) + (i / GRID).abs_diff(goal / GRID)) as u32;
    let mut g = vec![u32::MAX; GRID * GRID];
    let mut open = BinaryHeap::new();
    g[start] = 0;
    open.push(Reverse((h(start), start)));
    while let Some(Reverse((_, i))) = open.pop() {
        if i == goal {
            return g[i];
        }
        let (x, y) = (i % GRID, i / GRID);
        let mut neighbours = [usize::MAX; 4];
        if x > 0 {
            neighbours[0] = i - 1;
        }
        if x + 1 < GRID {
            neighbours[1] = i + 1;
        }
        if y > 0 {
            neighbours[2] = i - GRID;
        }
        if y + 1 < GRID {
            neighbours[3] = i + GRID;
        }
        for n in neighbours {
            if n == usize::MAX || walls[n] {
                continue;
            }
            let cost = g[i] + 1;
            if cost < g[n] {
                g[n] = cost;
                open.push(Reverse((cost + h(n), n)));
            }
        }
    }
    u32::MAX
}

/// One bot's thinking for one tick: `searches` A* queries between cells
/// derived from (bot, tick). Returns a digest of the answers.
fn think(walls: &[bool], bot: usize, tick: usize, searches: usize) -> u64 {
    let mut digest = 0u64;
    let mut s = ((bot as u64 + 1) * 0x2545_f491_4f6c_dd1d) ^ tick as u64;
    for _ in 0..searches {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let a = (s % (GRID * GRID) as u64) as usize;
        let b = ((s >> 32) % (GRID * GRID) as u64) as usize;
        let (a, b) = (
            if walls[a] { 0 } else { a },
            if walls[b] { GRID * GRID - 1 } else { b },
        );
        digest = digest
            .wrapping_mul(31)
            .wrapping_add(astar(walls, a, b) as u64);
    }
    digest
}

fn stats(mut samples: Vec<Duration>) -> (Duration, Duration) {
    samples.sort();
    let median = samples[samples.len() / 2];
    let p99 = samples[(samples.len() * 99 / 100).min(samples.len() - 1)];
    (median, p99)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn main() {
    let walls = make_grid();
    let bots: Vec<usize> = (0..BOTS).collect();

    // Calibrate searches per bot so one bot-tick is ~0.2 ms on this machine.
    let t = Instant::now();
    let mut n = 0;
    while t.elapsed() < Duration::from_millis(200) {
        black_box(think(&walls, n % BOTS, n, 1));
        n += 1;
    }
    let per_search = t.elapsed().as_secs_f64() / n as f64;
    let searches = ((200e-6 / per_search).round() as usize).max(1);
    println!(
        "calibration: {:.1} us per A* search -> {searches} searches per bot-tick",
        per_search * 1e6
    );

    // Sequential baseline (no pool at all).
    let mut serial = Vec::new();
    let mut reference = Vec::new();
    for tick in 0..WARMUP_TICKS + TICKS {
        let t = Instant::now();
        let out: Vec<u64> = bots
            .iter()
            .map(|&b| think(&walls, b, tick, searches))
            .collect();
        if tick >= WARMUP_TICKS {
            serial.push(t.elapsed());
        }
        reference.push(out);
    }
    let (serial_med, serial_p99) = stats(serial);
    println!(
        "\n{BOTS} bots, {TICKS} ticks; sequential loop: median {:.2} ms, p99 {:.2} ms",
        ms(serial_med),
        ms(serial_p99)
    );
    println!("\n| threads | median tick (ms) | p99 tick (ms) | speedup (median) |");
    println!("|--------:|-----------------:|--------------:|-----------------:|");

    let max = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut counts = vec![1, 2, 4, 6, 8, 12, 14, 16, 20];
    counts.retain(|&c| c <= max);
    if !counts.contains(&max) {
        counts.push(max);
    }
    for threads in counts {
        let pool = JobPool::new(threads);
        let mut samples = Vec::new();
        for (tick, expected) in reference.iter().enumerate() {
            let t = Instant::now();
            let out = pool.par_map(&bots, 1, |&b| think(&walls, b, tick, searches));
            if tick >= WARMUP_TICKS {
                samples.push(t.elapsed());
            }
            assert_eq!(&out, expected, "results differ with {threads} threads");
        }
        let (med, p99) = stats(samples);
        println!(
            "| {threads:>7} | {:>16.3} | {:>13.3} | {:>15.2}x |",
            ms(med),
            ms(p99),
            serial_med.as_secs_f64() / med.as_secs_f64()
        );
    }

    let iters = 100_000;
    let pool = JobPool::new(max);
    let t = Instant::now();
    for i in 0..iters {
        black_box(pool.scope(|_| black_box(i)));
    }
    println!(
        "\nempty scope (no jobs, pool of {max}): {:.3} us",
        t.elapsed().as_secs_f64() * 1e6 / iters as f64
    );
    drop(pool);

    println!("\nfork-join round trip: one scope spawning (threads - 1) empty jobs; par_map of `threads` trivial items");
    println!("\n| threads | fork-join warm median / p99 (us) | fork-join parked median / p99 (us) | par_map warm median / p99 (us) |");
    println!("|--------:|---------------------------------:|-----------------------------------:|-------------------------------:|");
    let us = |(med, p99): (Duration, Duration)| {
        format!(
            "{:.1} / {:.1}",
            med.as_secs_f64() * 1e6,
            p99.as_secs_f64() * 1e6
        )
    };
    for threads in [2, 4, 8, 14, max] {
        let pool = JobPool::new(threads);
        let round_trip = || {
            pool.scope(|s| {
                for _ in 1..threads {
                    s.spawn(|_| {
                        black_box(0);
                    });
                }
            })
        };
        let iters = 20_000;
        let mut warm = Vec::with_capacity(iters);
        for _ in 0..iters {
            let t = Instant::now();
            round_trip();
            warm.push(t.elapsed());
        }
        let mut cold = Vec::new();
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(2)); // workers park after ~50 us idle
            let t = Instant::now();
            round_trip();
            cold.push(t.elapsed());
        }
        let items: Vec<u32> = (0..threads as u32).collect();
        let mut map = Vec::with_capacity(iters);
        for _ in 0..iters {
            let t = Instant::now();
            black_box(pool.par_map(&items, 1, |x| x + 1));
            map.push(t.elapsed());
        }
        println!(
            "| {threads:>7} | {:>32} | {:>34} | {:>30} |",
            us(stats(warm)),
            us(stats(cold)),
            us(stats(map))
        );
    }
}
