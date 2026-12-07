//! Determinism: the same parallel computation gives bit-identical results with
//! 1, 2, 7 and 20 threads.

use shoal_jobs::JobPool;

const THREADS: [usize; 4] = [1, 2, 7, 20];

/// Some float work whose result depends on evaluation order if summed naively.
fn think(seed: &u64) -> f64 {
    let mut x = *seed as f64 * 0.618_033_988_75 + 1.0;
    let mut acc = 0.0f64;
    for k in 0..200 {
        x = (x * 1.000_3 + k as f64).sin() * 1000.0;
        acc += x / (k as f64 + 1.0);
    }
    acc
}

/// Reduction by index: per-chunk partial sums (chunk layout fixed by the
/// grain), then a sequential fold over chunks in index order.
fn reduce_by_index(pool: &JobPool, items: &[u64]) -> f64 {
    let mut partials = vec![0.0f64; items.len().div_ceil(64)];
    let values = pool.par_map(items, 16, think);
    pool.par_chunks_mut(&mut partials, 1, |c, slot| {
        slot[0] = values[c * 64..((c + 1) * 64).min(values.len())]
            .iter()
            .sum();
    });
    partials.iter().sum()
}

#[test]
fn par_map_and_reduction_are_identical_for_every_thread_count() {
    let items: Vec<u64> = (0..10_000).map(|i| i * 2_654_435_761 % 1_000_003).collect();
    let mut reference: Option<(Vec<u64>, u64)> = None;
    for threads in THREADS {
        let pool = JobPool::new(threads);
        for _ in 0..3 {
            let mapped: Vec<u64> = pool
                .par_map(&items, 7, think)
                .into_iter()
                .map(f64::to_bits)
                .collect();
            let reduced = reduce_by_index(&pool, &items).to_bits();
            match &reference {
                None => reference = Some((mapped, reduced)),
                Some((m, r)) => {
                    assert_eq!(&mapped, m, "par_map differs with {threads} threads");
                    assert_eq!(reduced, *r, "reduction differs with {threads} threads");
                }
            }
        }
    }
    // And it matches a plain sequential map.
    let serial: Vec<u64> = items.iter().map(think).map(f64::to_bits).collect();
    assert_eq!(reference.unwrap().0, serial);
}

#[test]
fn par_for_writes_by_index_are_identical_for_every_thread_count() {
    let mut reference: Option<Vec<u32>> = None;
    for threads in THREADS {
        let pool = JobPool::new(threads);
        let out: Vec<std::sync::atomic::AtomicU32> =
            (0..5000).map(|_| Default::default()).collect();
        pool.par_for(0..5000, 3, |i| {
            let v = (i as u32).wrapping_mul(2_654_435_761).rotate_left(7);
            out[i].store(v, std::sync::atomic::Ordering::Relaxed);
        });
        let out: Vec<u32> = out.into_iter().map(|a| a.into_inner()).collect();
        match &reference {
            None => reference = Some(out),
            Some(r) => assert_eq!(&out, r, "par_for differs with {threads} threads"),
        }
    }
}

#[test]
fn a_background_pool_computes_what_a_normal_one_does() {
    use shoal_jobs::Priority;
    let items: Vec<u64> = (0..5_000).map(|i| i * 2_654_435_761 % 1_000_003).collect();
    let normal = JobPool::new(7);
    let background = JobPool::with_priority(7, Priority::Background);
    let a = reduce_by_index(&normal, &items);
    let b = reduce_by_index(&background, &items);
    assert_eq!(a.to_bits(), b.to_bits());
}

#[test]
fn par_extend_appends_what_a_serial_extend_does() {
    let f = |r: std::ops::Range<usize>| r.map(|i| think(&(i as u64)));
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    for n in [0usize, 1, 5, 1000, 4097] {
        let mut serial = vec![1.0f64, 2.0];
        serial.extend(f(0..n));
        for threads in THREADS {
            let pool = JobPool::new(threads);
            for grain in [0, 1, 64, 5000] {
                let mut out = vec![1.0f64, 2.0];
                pool.par_extend(&mut out, n, grain, f);
                assert_eq!(
                    bits(&out),
                    bits(&serial),
                    "{n} items, {threads} threads, grain {grain}"
                );
            }
        }
    }
}

#[test]
#[should_panic(expected = "yields an item for every place")]
fn par_extend_refuses_a_short_chunk() {
    let pool = JobPool::new(4);
    let mut out: Vec<u32> = Vec::new();
    pool.par_extend(&mut out, 100, 10, |r| r.skip(1).map(|i| i as u32));
}
