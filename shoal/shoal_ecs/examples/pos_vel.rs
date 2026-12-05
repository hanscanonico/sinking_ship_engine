//! Benchmark: 100k entities with Position/Velocity, serial vs parallel update.
//!
//! ```sh
//! cargo run -p shoal_ecs --release --example pos_vel
//! ```
//!
//! Two workloads: the classic `pos += vel * dt` (memory bound: ~2.4 MB read,
//! 1.2 MB written per pass) and a heavier per-entity "steering" update
//! (compute bound) that shows how the parallel pass scales.

use std::hint::black_box;
use std::time::{Duration, Instant};

use shoal_ecs::World;
use shoal_jobs::JobPool;

const ENTITIES: usize = 100_000;
const PASSES: usize = 300;
const GRAIN: usize = 2048;

#[derive(Clone, Copy)]
struct Position([f32; 3]);
#[derive(Clone, Copy)]
struct Velocity([f32; 3]);

fn integrate(p: &mut Position, v: &Velocity) {
    const DT: f32 = 1.0 / 30.0;
    for k in 0..3 {
        p.0[k] += v.0[k] * DT;
    }
}

/// Some float work per entity (a few dozen flops plus sqrt/sin).
fn steer(p: &mut Position, v: &Velocity) {
    let mut d = [p.0[0] - 50.0, p.0[1] - 20.0, p.0[2]];
    for _ in 0..8 {
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
        for k in 0..3 {
            d[k] = d[k] / len * (v.0[k] + 1.0).sin() + v.0[k] * 0.01;
        }
    }
    for k in 0..3 {
        p.0[k] += d[k] * 0.001;
    }
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

fn us(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

fn time(mut f: impl FnMut()) -> Duration {
    for _ in 0..20 {
        f();
    }
    median(
        (0..PASSES)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed()
            })
            .collect(),
    )
}

fn main() {
    let t = Instant::now();
    let mut world = World::new();
    for i in 0..ENTITIES {
        let f = i as f32;
        world.spawn((
            Position([f, f * 0.5, 0.0]),
            Velocity([(f * 0.1).sin(), (f * 0.1).cos(), 0.1]),
        ));
    }
    println!(
        "spawned {ENTITIES} entities in {:.2} ms",
        t.elapsed().as_secs_f64() * 1e3
    );

    let serial_iter = time(|| {
        for (p, v) in world.query::<(&mut Position, &Velocity)>().iter() {
            integrate(p, v);
        }
    });
    let serial = time(|| {
        world
            .query::<(&mut Position, &Velocity)>()
            .for_each(|_, (p, v)| integrate(p, v))
    });
    let serial_heavy = time(|| {
        world
            .query::<(&mut Position, &Velocity)>()
            .for_each(|_, (p, v)| steer(p, v))
    });
    println!(
        "\nserial: iter() {:.1} us, for_each {:.1} us (integrate); for_each {:.1} us (steer)",
        us(serial_iter),
        us(serial),
        us(serial_heavy)
    );

    println!(
        "\npar_for_each, grain {GRAIN} ({} chunks), median of {PASSES} passes:",
        ENTITIES.div_ceil(GRAIN)
    );
    println!("\n| threads | integrate (us) | speedup | steer (us) | speedup |");
    println!("|--------:|---------------:|--------:|-----------:|--------:|");
    let max = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut counts = vec![1, 2, 4, 6, 8, 12, 14, 20];
    counts.retain(|&c| c <= max);
    for threads in counts {
        let pool = JobPool::new(threads);
        let light = time(|| {
            world
                .query::<(&mut Position, &Velocity)>()
                .par_for_each(&pool, GRAIN, |_, (p, v)| integrate(p, v))
        });
        let heavy = time(|| {
            world
                .query::<(&mut Position, &Velocity)>()
                .par_for_each(&pool, GRAIN, |_, (p, v)| steer(p, v))
        });
        println!(
            "| {threads:>7} | {:>14.1} | {:>6.2}x | {:>10.1} | {:>6.2}x |",
            us(light),
            serial.as_secs_f64() / light.as_secs_f64(),
            us(heavy),
            serial_heavy.as_secs_f64() / heavy.as_secs_f64()
        );
    }
    black_box(&world);
}
