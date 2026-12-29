//! The pool itself: worker threads, their queues, stealing, and parking.

use shoal_os::thread::{self, JoinHandle, Thread};
use shoal_os::time::{Duration, Instant};
use std::cell::Cell;
use std::collections::VecDeque;
use std::hint;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};

/// Lifetimes erased by [`crate::Scope::spawn`], which runs the job before its borrows end.
pub(crate) type Job = Box<dyn FnOnce() + Send + 'static>;

/// Idle spin before parking: a tick forks and joins many times a frame, so skip an OS wake-up.
const WORKER_SPIN: Duration = Duration::from_micros(50);

/// Its own cache line, so workers polling a hot field do not false-share with the queues.
#[repr(align(128))]
struct Padded<T>(T);

pub(crate) struct Shared {
    /// Owner pushes and pops at the back (LIFO); thieves take the front (oldest, usually biggest).
    deques: Box<[Padded<Mutex<VecDeque<Job>>>]>,
    /// Jobs pushed by threads that are not workers of this pool.
    injector: Padded<Mutex<VecDeque<Job>>>,
    /// Upper bound, raised before a push and lowered after a pop: zero means every queue is empty.
    queued: Padded<AtomicUsize>,
    sleepers: Padded<AtomicUsize>,
    /// Woken without a lock: under one, a fork-join from sleep took 23 ms and more (ADR 0102).
    sleeps: Box<[Sleep]>,
    shutdown: AtomicBool,
    /// The workers plus the thread that waits.
    threads: usize,
}

thread_local! {
    static WORKER: Cell<(*const Shared, usize)> = const { Cell::new((ptr::null(), 0)) };
}

#[derive(Default)]
struct Sleep {
    /// Whoever clears it counts the worker out of `sleepers`; a waker then unparks it.
    asleep: AtomicBool,
    thread: OnceLock<Thread>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // No user code runs under a pool lock, so poisoning carries no broken invariant.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn try_lock<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match m.try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

impl Shared {
    pub(crate) fn current_worker(&self) -> Option<usize> {
        WORKER.with(|w| {
            let (pool, index) = w.get();
            ptr::eq(pool, self).then_some(index)
        })
    }

    pub(crate) fn push(&self, jobs: impl ExactSizeIterator<Item = Job>) {
        let n = jobs.len();
        if n == 0 {
            return;
        }
        // Count first: a thread may see the count before the job, never the job without it.
        self.queued.0.fetch_add(n, Ordering::SeqCst);
        let queue = match self.current_worker() {
            Some(i) => &self.deques[i].0,
            None => &self.injector.0,
        };
        lock(queue).extend(jobs);
        // Pairs with `sleep` (SeqCst both sides): the sleeper sees `queued` or we see its flag.
        if self.sleepers.0.load(Ordering::SeqCst) > 0 {
            self.wake(n);
        }
    }

    fn wake(&self, n: usize) {
        let mut left = n;
        for sleep in &self.sleeps {
            if left == 0 {
                break;
            }
            if sleep.asleep.load(Ordering::SeqCst) && sleep.asleep.swap(false, Ordering::SeqCst) {
                self.sleepers.0.fetch_sub(1, Ordering::SeqCst);
                if let Some(thread) = sleep.thread.get() {
                    thread.unpark();
                }
                left -= 1;
            }
        }
    }

    pub(crate) fn find_job(&self, me: Option<usize>) -> Option<Job> {
        if self.queued.0.load(Ordering::Acquire) == 0 {
            return None;
        }
        if let Some(i) = me {
            if let Some(job) = lock(&self.deques[i].0).pop_back() {
                return Some(self.took(job));
            }
        }
        // try_lock from here: a contended queue is being served; blocking could sleep in the kernel.
        if let Some(mut injector) = try_lock(&self.injector.0) {
            if let Some(job) = injector.pop_front() {
                drop(injector);
                return Some(self.took(job));
            }
        }
        let n = self.deques.len();
        let start = me.map_or(0, |i| i + 1);
        for k in 0..n {
            let victim = (start + k) % n;
            if Some(victim) == me {
                continue;
            }
            if let Some(mut deque) = try_lock(&self.deques[victim].0) {
                if let Some(job) = deque.pop_front() {
                    drop(deque);
                    return Some(self.took(job));
                }
            }
        }
        None
    }

    fn took(&self, job: Job) -> Job {
        self.queued.0.fetch_sub(1, Ordering::Relaxed);
        job
    }

    fn spin_for_work(&self) -> bool {
        let start = Instant::now();
        let mut round = 0u32;
        loop {
            if self.queued.0.load(Ordering::Relaxed) > 0 || self.shutdown.load(Ordering::Relaxed) {
                return true;
            }
            round += 1;
            if round < 64 {
                hint::spin_loop();
            } else {
                thread::yield_now();
                if start.elapsed() >= WORKER_SPIN {
                    return false;
                }
            }
        }
    }

    fn sleep(&self, index: usize) {
        let asleep = &self.sleeps[index].asleep;
        // Counted before the flag is set: a waker that clears the flag counts it out again.
        self.sleepers.0.fetch_add(1, Ordering::SeqCst);
        asleep.store(true, Ordering::SeqCst);
        loop {
            if self.queued.0.load(Ordering::SeqCst) > 0 || self.shutdown.load(Ordering::SeqCst) {
                if asleep.swap(false, Ordering::SeqCst) {
                    self.sleepers.0.fetch_sub(1, Ordering::SeqCst);
                }
                return;
            }
            // An unpark left over from an earlier sleep only brings it round the loop once.
            thread::park();
            if !asleep.load(Ordering::SeqCst) {
                return;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    #[default]
    Normal,
    /// Below the frame's threads, for far deadlines (a 33 ms tick); Windows only, else Normal.
    Background,
}

fn set_priority(priority: Priority) {
    // Miri cannot call into kernel32: under it the thread keeps its priority.
    #[cfg(all(windows, not(miri)))]
    if priority == Priority::Background {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
        }
        const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
        // SAFETY: takes nothing; the pseudo-handle is always valid on this thread, never closed.
        let thread = unsafe { GetCurrentThread() };
        // SAFETY: only changes this thread's scheduling; a failure leaves it as it was.
        unsafe {
            SetThreadPriority(thread, THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
    #[cfg(any(not(windows), miri))]
    let _ = priority;
}

fn worker_main(shared: Arc<Shared>, index: usize, priority: Priority) {
    set_priority(priority);
    WORKER.with(|w| w.set((Arc::as_ptr(&shared), index)));
    let _ = shared.sleeps[index].thread.set(thread::current());
    let me = Some(index);
    loop {
        if let Some(job) = shared.find_job(me) {
            // Jobs catch their own panics (see `Scope::spawn`), so a worker never unwinds.
            job();
            continue;
        }
        if shared.shutdown.load(Ordering::Acquire) {
            break;
        }
        if !shared.spin_for_work() {
            shared.sleep(index);
        }
    }
    WORKER.with(|w| w.set((ptr::null(), 0)));
}

/// `threads - 1` workers plus the caller, which runs jobs while it waits; results by index.
/// ```
/// let pool = shoal_jobs::JobPool::new(4);
/// let squares = pool.par_map(&[1, 2, 3, 4], 1, |x| x * x);
/// assert_eq!(squares, [1, 4, 9, 16]);
/// ```
pub struct JobPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl JobPool {
    /// `threads` counts the caller. Panics if 0 or a worker cannot be spawned.
    pub fn new(threads: usize) -> Self {
        Self::with_priority(threads, Priority::Normal)
    }

    /// Priority changes only when results are computed, never what they are.
    pub fn with_priority(threads: usize, priority: Priority) -> Self {
        assert!(threads > 0, "a JobPool needs at least one thread");
        let workers = threads - 1;
        let shared = Arc::new(Shared {
            deques: (0..workers)
                .map(|_| Padded(Mutex::new(VecDeque::new())))
                .collect(),
            injector: Padded(Mutex::new(VecDeque::new())),
            queued: Padded(AtomicUsize::new(0)),
            sleepers: Padded(AtomicUsize::new(0)),
            sleeps: (0..workers).map(|_| Sleep::default()).collect(),
            shutdown: AtomicBool::new(false),
            threads,
        });
        let workers = (0..workers)
            .map(|index| {
                let shared = Arc::clone(&shared);
                thread::Builder::new()
                    .name(format!("shoal-worker-{index}"))
                    .spawn(move || worker_main(shared, index, priority))
                    .expect("failed to spawn a shoal_jobs worker thread")
            })
            .collect();
        JobPool { shared, workers }
    }

    /// The caller included.
    pub fn threads(&self) -> usize {
        self.shared.threads
    }

    pub(crate) fn shared(&self) -> &Shared {
        &self.shared
    }
}

impl Default for JobPool {
    fn default() -> Self {
        JobPool::new(thread::available_parallelism().map_or(1, |n| n.get()))
    }
}

impl std::fmt::Debug for JobPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobPool")
            .field("threads", &self.threads())
            .finish()
    }
}

impl Drop for JobPool {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        self.shared.wake(usize::MAX);
        for worker in self.workers.drain(..) {
            // Workers never unwind (jobs catch panics), so join cannot fail in practice.
            let _ = worker.join();
        }
    }
}
