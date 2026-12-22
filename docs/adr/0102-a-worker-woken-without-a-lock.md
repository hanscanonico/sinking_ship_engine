# 0102 — A worker woken without a lock

Status: accepted (2026-12-11)

Summary: A worker woken without a lock: each of `shoal_jobs`'s workers sleeps by a flag of its own and `thread::park`, and a push unparks as many as it queued jobs; the condvar and its lock, on which one fork-join in 200 from sleeping workers took 23 to 101 ms, are gone

## Context

`shoal_jobs`'s idle workers slept on one condvar under one lock (`sleep_lock`), and a push
took that lock to wake them: once for a batch (`par_*`'s helpers), once per job for jobs
spawned one at a time (`Scope::spawn`).

The renderer spawns one at a time, twice a frame, from the window's thread (`prepare.rs`:
the culling and the instances' upload), and by then its workers are asleep: they spin 50 µs
and a frame is 7 ms or more. The pool's bench timed that case (`bots`, "fork-join parked")
and its p99 at 20 threads came out between 0.7 and 36 ms from run to run, against a median
of 50 µs.

A new example, `tail`, times it apart, 2000 rounds with the workers asleep before each
(i7-13650HX, 20 threads, Windows 11, nothing else running). About one round in 200 on 20
threads, and one in 700 on 10, took 23 to 101 ms: a frame or several. Timed inside, a slow
round was one of two things: the caller held up for all of it while still spawning, or
every job begun at once but one, begun at the end. A `par_for` (one push, one `notify_all`)
showed none.

What held the lock that long was not traced. The lengths are whole scheduler quanta, and
the path has woken workers taking the lock back, one after another, as the caller takes it
again for its next job: a thread taken off its core while it holds the lock would stall the
others that long.

## Decision

1. **Each worker sleeps by itself**: a flag it sets (`Sleep::asleep`) and `thread::park`.
   It counts itself in `sleepers`, sets its flag, reads `queued` again, and parks; a wake
   that finds its flag still set parks it again.
2. **A push wakes without a lock**: it reads `sleepers`, and for up to as many workers as
   it queued jobs, clears a set flag, counts the worker out and unparks it, the first
   workers first. Whoever clears a flag counts it out, the worker itself if it saw a job
   before parking. `SeqCst` on the count, the flags and `queued` keeps a push and a worker
   on its way to sleep from missing each other, as the lock's version did.
3. **`sleep_lock` and the condvar are gone**; shutting down wakes every worker the same way.

## Measured

`cargo run -p shoal_jobs --release --example tail -- THREADS 2000`, two runs each, the scope
of `THREADS - 1` empty jobs spawned one at a time:

| threads | | median (µs) | p99 (µs) | max (ms) | rounds over 2 ms |
|---:|---|---:|---:|---:|---:|
| 20 | before | 29, 26 | 446, 321 | 101, 93 | 10, 9 |
| 20 | now | 42, 54 | 108, 119 | 0.2, 2.0 | 0, 0 |
| 10 | before | 60, 35 | 352, 147 | 32, 28 | 3, 3 |
| 10 | now | 24, 21 | 70, 62 | 0.4, 0.1 | 0, 0 |

`par_for` with the workers asleep is as it was (median 200 to 320 µs, none over 2 ms either
way), and so is the bots' bench (12.5× on 20 threads; warm fork-join 13.8 µs).

## Consequences

- The pool's answers are untouched: only when a worker wakes changed.
- A test wakes sleeping workers through a barrier that needs every thread
  (`sleeping_workers_wake_for_jobs_spawned_one_by_one`); Miri runs it with the rest.
- Not measured in the game: a frame's hitch of this kind would have shown as a rare long
  frame on the window's thread, and no playtest was run before and after for it.

## Evaluated, not done

- **A job in the hands of a worker the system holds off its core** still keeps its scope
  waiting: `par_*`'s helpers could be let go when the caller has claimed every chunk, but
  `par_for` showed no such round in 8000.
- **The renderer's two scopes as `par_*` calls**: they would queue under one push; with the
  lock gone the gain is the pushes' own cost, a few microseconds.
