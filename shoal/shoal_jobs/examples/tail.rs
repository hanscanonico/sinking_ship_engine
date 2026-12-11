//! The tail of a fork-join whose workers were parked (`--release`): a tick's phase comes
//! every 33 ms, long after the workers went to sleep, so each one starts by waking them.
//! `tail [THREADS] [ROUNDS]`: a scope of empty jobs, then a `par_for` of 20 us items.

use std::hint::black_box;
use std::time::{Duration, Instant};

use shoal_jobs::JobPool;

/// Median, p99, max and how many rounds took over 2 ms.
fn report(name: &str, mut all: Vec<Duration>) {
    all.sort_unstable();
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    let slow = all
        .iter()
        .filter(|d| **d > Duration::from_millis(2))
        .count();
    println!(
        "| {name} | {:.1} | {:.1} | {:.1} | {slow} of {} |",
        us(all[all.len() / 2]),
        us(all[all.len() * 99 / 100]),
        us(all[all.len() - 1]),
        all.len()
    );
}

/// About 20 us of work nothing can fold away.
fn busy(i: usize) -> u64 {
    let mut s = i as u64 | 1;
    for _ in 0..12_000 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
    }
    black_box(s)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let max = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads: usize = args.next().map_or(max, |a| a.parse().expect("THREADS"));
    let rounds: usize = args.next().map_or(2000, |a| a.parse().expect("ROUNDS"));
    let pool = JobPool::new(threads);
    let timed = |round: &dyn Fn()| -> Vec<Duration> {
        (0..rounds)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(2)); // the workers park meanwhile
                let t = Instant::now();
                round();
                t.elapsed()
            })
            .collect()
    };
    println!("{threads} threads, workers parked before each round\n");
    println!("| round | median (us) | p99 (us) | max (us) | over 2 ms |");
    println!("|---|---:|---:|---:|---:|");
    let scope = timed(&|| {
        pool.scope(|s| {
            for _ in 1..threads {
                s.spawn(|_| {
                    black_box(0);
                });
            }
        });
    });
    report("scope of empty jobs", scope);
    let par = timed(&|| {
        pool.par_for(0..threads * 4, 1, |i| {
            busy(i);
        });
    });
    report("par_for, 20 us an item", par);
}
