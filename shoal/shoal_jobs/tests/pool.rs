//! Behaviour of the pool: scopes, nesting, panics, concurrency, shutdown.

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex};
use std::thread;
use std::time::Duration;

use shoal_jobs::JobPool;

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic>".to_string()
    }
}

#[test]
fn scope_borrows_stack_data_mutably() {
    let pool = JobPool::new(4);
    let mut data = vec![0u32; 1000];
    let label = String::from("borrowed");
    pool.scope(|s| {
        for (i, chunk) in data.chunks_mut(100).enumerate() {
            let label = &label;
            s.spawn(move |_| {
                assert_eq!(label, "borrowed");
                chunk.iter_mut().for_each(|x| *x = i as u32);
            });
        }
    });
    for (i, x) in data.iter().enumerate() {
        assert_eq!(*x, (i / 100) as u32);
    }
}

#[test]
fn scope_returns_closure_value_and_waits_for_all_jobs() {
    let pool = JobPool::new(3);
    let done = AtomicUsize::new(0);
    let r = pool.scope(|s| {
        for _ in 0..64 {
            s.spawn(|_| {
                thread::sleep(Duration::from_micros(200));
                done.fetch_add(1, Ordering::SeqCst);
            });
        }
        42
    });
    assert_eq!(r, 42);
    assert_eq!(done.load(Ordering::SeqCst), 64);
}

#[test]
fn empty_scope_returns_immediately() {
    let pool = JobPool::new(4);
    for i in 0..1000 {
        assert_eq!(pool.scope(|_| i), i);
    }
}

#[test]
fn jobs_spawn_jobs_on_the_same_scope() {
    let pool = JobPool::new(4);
    let count = AtomicUsize::new(0);
    pool.scope(|s| {
        for _ in 0..8 {
            s.spawn(|s| {
                for _ in 0..8 {
                    s.spawn(|_| {
                        count.fetch_add(1, Ordering::Relaxed);
                    });
                }
            });
        }
    });
    assert_eq!(count.into_inner(), 64);
}

fn fib(pool: &JobPool, n: u64) -> u64 {
    if n < 12 {
        return if n < 2 {
            n
        } else {
            fib(pool, n - 1) + fib(pool, n - 2)
        };
    }
    let (mut a, mut b) = (0, 0);
    pool.scope(|s| {
        s.spawn(|_| a = fib(pool, n - 1));
        b = fib(pool, n - 2);
    });
    a + b
}

#[test]
fn nested_scopes_recurse_without_deadlock() {
    for threads in [1, 2, 5, 8] {
        let pool = JobPool::new(threads);
        assert_eq!(fib(&pool, 24), 46368, "threads = {threads}");
    }
}

#[test]
fn nested_par_helpers() {
    let pool = JobPool::new(6);
    let rows: Vec<u32> = (0..40).collect();
    let sums = pool.par_map(&rows, 1, |&r| {
        pool.par_map(&(0..100).collect::<Vec<u32>>(), 7, |&c| r * c)
            .iter()
            .sum::<u32>()
    });
    for (r, s) in sums.iter().enumerate() {
        assert_eq!(*s, r as u32 * 4950);
    }
}

#[test]
fn one_thread_pool_runs_everything_on_the_caller() {
    let pool = JobPool::new(1);
    let me = thread::current().id();
    let ids = Mutex::new(HashSet::new());
    pool.scope(|s| {
        for _ in 0..16 {
            s.spawn(|_| {
                ids.lock().unwrap().insert(thread::current().id());
            });
        }
    });
    pool.par_for(0..100, 1, |_| {
        ids.lock().unwrap().insert(thread::current().id());
    });
    let ids = ids.into_inner().unwrap();
    assert_eq!(ids.len(), 1);
    assert!(ids.contains(&me));
}

#[test]
fn pool_provides_full_concurrency() {
    // Every one of `threads` jobs blocks on a barrier of `threads`: this only
    // completes if the caller and all workers run a job at the same time.
    for threads in [2, 4, 8] {
        let pool = JobPool::new(threads);
        let barrier = Barrier::new(threads);
        let ids = Mutex::new(HashSet::new());
        pool.scope(|s| {
            for _ in 0..threads {
                s.spawn(|_| {
                    ids.lock().unwrap().insert(thread::current().id());
                    barrier.wait();
                });
            }
        });
        assert_eq!(ids.into_inner().unwrap().len(), threads);
    }
}

#[test]
fn sleeping_workers_wake_for_jobs_spawned_one_by_one() {
    // As above, after the workers went to sleep, round after round: a job that woke nobody
    // would leave the barrier short of a thread for good.
    const ROUNDS: usize = if cfg!(miri) { 3 } else { 40 };
    let threads = 6;
    let pool = JobPool::new(threads);
    for _ in 0..ROUNDS {
        thread::sleep(Duration::from_millis(2));
        let barrier = Barrier::new(threads);
        pool.scope(|s| {
            for _ in 0..threads {
                s.spawn(|_| {
                    barrier.wait();
                });
            }
        });
    }
}

#[test]
fn job_panic_propagates_after_all_jobs_finish() {
    let pool = JobPool::new(4);
    let finished = AtomicUsize::new(0);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        pool.scope(|s| {
            for i in 0..32 {
                let finished = &finished;
                s.spawn(move |_| {
                    assert!(i != 7, "bot 7 exploded");
                    thread::sleep(Duration::from_micros(100));
                    finished.fetch_add(1, Ordering::SeqCst);
                });
            }
        });
    }));
    assert_eq!(panic_message(result.unwrap_err()), "bot 7 exploded");
    assert_eq!(finished.load(Ordering::SeqCst), 31);
    // The pool keeps working after a panic.
    assert_eq!(pool.par_map(&[1, 2, 3], 1, |x| x + 1), [2, 3, 4]);
}

#[test]
fn scope_closure_panic_still_waits_for_jobs() {
    let pool = JobPool::new(4);
    let finished = AtomicUsize::new(0);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        pool.scope(|s| {
            for _ in 0..8 {
                s.spawn(|_| {
                    thread::sleep(Duration::from_millis(2));
                    finished.fetch_add(1, Ordering::SeqCst);
                });
            }
            panic!("caller failed");
        })
    }));
    assert_eq!(panic_message(result.unwrap_err()), "caller failed");
    assert_eq!(finished.load(Ordering::SeqCst), 8);
}

#[test]
fn par_helpers_propagate_panics() {
    for threads in [1, 3, 8] {
        let pool = JobPool::new(threads);
        let r = panic::catch_unwind(AssertUnwindSafe(|| {
            pool.par_for(0..1000, 3, |i| assert!(i != 500, "index 500"));
        }));
        assert_eq!(panic_message(r.unwrap_err()), "index 500");
        let items: Vec<String> = (0..200).map(|i| i.to_string()).collect();
        let r = panic::catch_unwind(AssertUnwindSafe(|| {
            pool.par_map(&items, 4, |s| {
                assert!(s != "123", "item 123");
                s.clone()
            })
        }));
        assert_eq!(panic_message(r.unwrap_err()), "item 123");
        let mut v = vec![0u8; 100];
        let r = panic::catch_unwind(AssertUnwindSafe(|| {
            pool.par_chunks_mut(&mut v, 10, |c, _| assert!(c != 9, "chunk 9"));
        }));
        assert_eq!(panic_message(r.unwrap_err()), "chunk 9");
    }
}

/// Counts itself made and dropped, so a test can see nothing leaks.
#[derive(Debug)]
struct Counted<'a>(&'a AtomicUsize);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn par_helpers_drop_what_they_made_when_one_panics() {
    for threads in [1, 3, 8] {
        let pool = JobPool::new(threads);
        for grain in [1, 4, 70] {
            let (made, dropped) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let items: Vec<usize> = (0..200).collect();
            let r = panic::catch_unwind(AssertUnwindSafe(|| {
                pool.par_map(&items, grain, |&i| {
                    assert!(i != 123, "item 123");
                    made.fetch_add(1, Ordering::Relaxed);
                    Counted(&dropped)
                })
            }));
            assert_eq!(panic_message(r.unwrap_err()), "item 123");
            assert_eq!(
                made.load(Ordering::Relaxed),
                dropped.load(Ordering::Relaxed)
            );

            let (made, dropped) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let mut out = vec![Counted(&dropped)];
            let r = panic::catch_unwind(AssertUnwindSafe(|| {
                pool.par_extend(&mut out, 200, grain, |r| {
                    let short = r.contains(&150);
                    r.take_while(move |&i| !short || i != 150).map(|_| {
                        made.fetch_add(1, Ordering::Relaxed);
                        Counted(&dropped)
                    })
                });
            }));
            assert!(panic_message(r.unwrap_err()).starts_with("par_extend"));
            assert_eq!(out.len(), 1);
            assert_eq!(
                made.load(Ordering::Relaxed),
                dropped.load(Ordering::Relaxed)
            );
            drop(out);
            assert_eq!(
                dropped.load(Ordering::Relaxed),
                made.load(Ordering::Relaxed) + 1
            );
        }
    }
}

#[test]
fn par_for_covers_every_index_once() {
    for threads in [1, 2, 7] {
        let pool = JobPool::new(threads);
        for (start, end, grain) in [
            (0, 0, 1),
            (5, 6, 1),
            (3, 1003, 1),
            (0, 1000, 7),
            (10, 20, 100),
            (0, 64, 0),
        ] {
            let hits: Vec<AtomicUsize> = (0..end).map(|_| AtomicUsize::new(0)).collect();
            pool.par_for(start..end, grain, |i| {
                hits[i].fetch_add(1, Ordering::Relaxed);
            });
            for (i, h) in hits.iter().enumerate() {
                assert_eq!(
                    h.load(Ordering::Relaxed),
                    usize::from(i >= start),
                    "i={i} range={start}..{end} grain={grain}"
                );
            }
        }
    }
}

#[test]
fn par_map_handles_empty_and_drop_types() {
    let pool = JobPool::new(4);
    let empty: Vec<String> = pool.par_map(&[] as &[u8], 1, |x| x.to_string());
    assert!(empty.is_empty());
    let words: Vec<String> = pool.par_map(&(0..1000).collect::<Vec<_>>(), 13, |i| format!("w{i}"));
    assert_eq!(words.len(), 1000);
    assert_eq!(words[999], "w999");
}

#[test]
fn par_chunks_mut_sees_fixed_chunks() {
    let pool = JobPool::new(5);
    let mut v: Vec<usize> = vec![0; 1001];
    pool.par_chunks_mut(&mut v, 10, |c, chunk| {
        assert!(chunk.len() == 10 || (c == 100 && chunk.len() == 1));
        chunk.iter_mut().for_each(|x| *x = c);
    });
    for (i, x) in v.iter().enumerate() {
        assert_eq!(*x, i / 10);
    }
}

#[test]
fn many_external_threads_share_one_pool() {
    let pool = JobPool::new(4);
    thread::scope(|ts| {
        for t in 0..6u64 {
            let pool = &pool;
            ts.spawn(move || {
                for round in 0..50u64 {
                    let input: Vec<u64> = (0..256).collect();
                    let out = pool.par_map(&input, 8, |x| x * t + round);
                    assert!(out
                        .iter()
                        .enumerate()
                        .all(|(i, &y)| y == i as u64 * t + round));
                }
            });
        }
    });
}

#[test]
fn rapid_fork_join_does_not_lose_wakeups() {
    // Many tiny scopes, some separated by pauses long enough for workers to
    // park, to shake out lost-wakeup races between parking and pushing.
    // Under Miri a quarter of the rounds: CI runs it under four seeds side by side (ci.yml).
    const ROUNDS: usize = if cfg!(miri) { 750 } else { 3000 };
    let pool = JobPool::new(8);
    let count = AtomicUsize::new(0);
    for round in 0..ROUNDS {
        pool.scope(|s| {
            for _ in 0..7 {
                s.spawn(|_| {
                    count.fetch_add(1, Ordering::Relaxed);
                });
            }
        });
        if round % 500 == 0 {
            thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(count.into_inner(), ROUNDS * 7);
}

#[test]
fn pools_start_and_stop_cleanly() {
    for _ in 0..50 {
        let pool = JobPool::new(6);
        pool.par_for(0..10, 1, |_| {});
        drop(pool);
    }
    let idle = JobPool::new(4);
    thread::sleep(Duration::from_millis(5)); // let workers park
    drop(idle);
}

#[test]
fn default_pool_uses_available_parallelism() {
    let pool = JobPool::default();
    assert_eq!(
        pool.threads(),
        thread::available_parallelism().map_or(1, |n| n.get())
    );
}

#[test]
#[should_panic(expected = "at least one thread")]
fn zero_threads_is_rejected() {
    let _ = JobPool::new(0);
}
