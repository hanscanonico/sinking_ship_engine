//! The pool itself: worker threads, their queues, stealing, and parking.

use std::cell::Cell;
use std::collections::VecDeque;
use std::hint;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// A queued unit of work. Lifetimes are erased by [`crate::Scope::spawn`], which
/// guarantees the job runs before the data it borrows goes away.
pub(crate) type Job = Box<dyn FnOnce() + Send + 'static>;

/// How long an idle worker keeps looking for work before it parks: a tick forks and joins many
/// times a frame, so the next phase skips an OS wake-up, and an idle game burns no core.
const WORKER_SPIN: Duration = Duration::from_micros(50);

/// Keeps a hot field on its own cache line so workers polling it do not
/// false-share with the queues.
#[repr(align(128))]
struct Padded<T>(T);

/// State shared between the [`JobPool`] handle and its workers.
pub(crate) struct Shared {
    /// One deque per worker. The owner pushes and pops at the back (LIFO, cache
    /// friendly); thieves take from the front (oldest, usually the biggest job).
    deques: Box<[Padded<Mutex<VecDeque<Job>>>]>,
    /// Jobs pushed by threads that are not workers of this pool.
    injector: Padded<Mutex<VecDeque<Job>>>,
    /// Upper bound on the number of queued jobs: incremented *before* a push,
    /// decremented after a pop. Zero means every queue is empty, so idle threads
    /// poll this one word instead of locking every deque.
    queued: Padded<AtomicUsize>,
    /// Number of workers parked (or about to park) on `wake`.
    sleepers: Padded<AtomicUsize>,
    sleep_lock: Mutex<()>,
    wake: Condvar,
    shutdown: AtomicBool,
    /// Total participating threads: the workers plus the thread that waits.
    threads: usize,
}

thread_local! {
    /// The pool this thread works for and its deque index, if it is a worker.
    static WORKER: Cell<(*const Shared, usize)> = const { Cell::new((ptr::null(), 0)) };
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // No user code runs while a pool lock is held, so poisoning cannot carry a
    // broken invariant; recover instead of propagating.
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
    /// The deque index of the current thread if it is one of our workers.
    pub(crate) fn current_worker(&self) -> Option<usize> {
        WORKER.with(|w| {
            let (pool, index) = w.get();
            ptr::eq(pool, self).then_some(index)
        })
    }

    /// Queues jobs on the current worker's deque (or the injector) under one
    /// lock and wakes as many parked workers as there are new jobs.
    pub(crate) fn push(&self, jobs: impl ExactSizeIterator<Item = Job>) {
        let n = jobs.len();
        if n == 0 {
            return;
        }
        // Count first so `queued == 0` really means "nothing queued": a thread
        // may see the count before the job, never the job without the count.
        self.queued.0.fetch_add(n, Ordering::SeqCst);
        let queue = match self.current_worker() {
            Some(i) => &self.deques[i].0,
            None => &self.injector.0,
        };
        lock(queue).extend(jobs);
        // Pairs with `sleep`: either the sleeper sees `queued > 0` and does not
        // wait, or we see `sleepers > 0` and notify under the lock (SeqCst on
        // both sides rules out both threads missing each other).
        let sleepers = self.sleepers.0.load(Ordering::SeqCst);
        if sleepers > 0 {
            let _guard = lock(&self.sleep_lock);
            if n >= sleepers {
                self.wake.notify_all();
            } else {
                (0..n).for_each(|_| self.wake.notify_one());
            }
        }
    }

    /// Takes a job: own deque first (newest), then the injector, then steals
    /// the oldest job of another worker.
    pub(crate) fn find_job(&self, me: Option<usize>) -> Option<Job> {
        if self.queued.0.load(Ordering::Acquire) == 0 {
            return None;
        }
        if let Some(i) = me {
            if let Some(job) = lock(&self.deques[i].0).pop_back() {
                return Some(self.took(job));
            }
        }
        // try_lock from here on: a contended queue is being served by someone
        // who will find work anyway, and blocking on it could put this thread
        // to sleep in the kernel. Callers loop while `queued > 0`.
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

    /// Spins (politely) for up to [`WORKER_SPIN`] waiting for work to appear.
    /// Returns `true` if work (or shutdown) showed up.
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

    /// Parks the calling worker until a job is queued or the pool shuts down.
    fn sleep(&self) {
        let mut guard = lock(&self.sleep_lock);
        self.sleepers.0.fetch_add(1, Ordering::SeqCst);
        while self.queued.0.load(Ordering::SeqCst) == 0 && !self.shutdown.load(Ordering::SeqCst) {
            guard = self
                .wake
                .wait(guard)
                .unwrap_or_else(PoisonError::into_inner);
        }
        self.sleepers.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// How a pool's worker threads are scheduled beside the process's other threads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    /// As every other thread.
    #[default]
    Normal,
    /// Just below the process's other threads, so a frame's threads never wait on this pool's
    /// workers: for work with a far deadline (a 33 ms tick) beside a near one. Windows only;
    /// elsewhere [`Priority::Normal`]. The thread calling into the pool keeps its own priority.
    Background,
}

/// Lowers the calling thread's priority as `priority` asks.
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
        // SAFETY: `GetCurrentThread` takes nothing and returns the calling thread's
        // pseudo-handle, always valid on that thread and never closed.
        let thread = unsafe { GetCurrentThread() };
        // SAFETY: `SetThreadPriority` only changes that thread's scheduling. A failure leaves
        // the thread as it was, which is harmless.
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
            shared.sleep();
        }
    }
    WORKER.with(|w| w.set((ptr::null(), 0)));
}

/// A work-stealing thread pool for fork-join game ticks: `threads - 1` workers plus the caller,
/// which runs jobs while it waits (`JobPool::new(1)` runs everything on it, in order). Results
/// are written by index, so they are identical for every thread count.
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
    /// Creates a pool of `threads` threads, the caller included: `threads - 1` workers kept
    /// until the pool is dropped. Panics if `threads` is 0 or a worker cannot be spawned.
    pub fn new(threads: usize) -> Self {
        Self::with_priority(threads, Priority::Normal)
    }

    /// [`JobPool::new`], its worker threads scheduled as `priority` says: only when results
    /// are computed changes, never what they are. Panics as [`JobPool::new`] does.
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
            sleep_lock: Mutex::new(()),
            wake: Condvar::new(),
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

    /// Number of threads that share the work, the caller included.
    pub fn threads(&self) -> usize {
        self.shared.threads
    }

    pub(crate) fn shared(&self) -> &Shared {
        &self.shared
    }
}

impl Default for JobPool {
    /// A pool using every hardware thread ([`thread::available_parallelism`]).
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
        {
            let _guard = lock(&self.shared.sleep_lock);
            self.shared.wake.notify_all();
        }
        for worker in self.workers.drain(..) {
            // Workers never unwind (jobs catch panics), so join cannot fail in practice.
            let _ = worker.join();
        }
    }
}
