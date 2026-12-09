//! Scoped fork-join: jobs that may borrow from the caller's stack.

use std::any::Any;
use std::hint;
use std::marker::PhantomData;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use crate::pool::{Job, JobPool, Shared};

/// How long the waiting thread yields before it parks while the last jobs of
/// its scope finish elsewhere.
const OWNER_SPIN: Duration = Duration::from_micros(50);

/// Completion state of one scope. Jobs hold an `Arc` to it, so the final
/// decrement-and-unpark never touches memory the waiting thread may free.
struct ScopeState {
    /// Spawned jobs that have not finished yet.
    pending: AtomicUsize,
    /// The first panic payload of a job, rethrown by [`JobPool::scope`].
    panic: Mutex<Option<Box<dyn Any + Send + 'static>>>,
    /// The thread waiting in [`JobPool::scope`].
    owner: Thread,
}

impl ScopeState {
    fn job_done(&self) {
        if self.pending.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.owner.unpark();
        }
    }
}

/// A job's closure and its scope, boxed behind a raw pointer: the queued job holds no
/// reference, which would stay live (protected) until the job returns, past the `job_done`
/// after which the scope's owner may free what it points to. Taken once, when the job runs.
struct Payload<T>(*mut T);

// SAFETY: it owns a boxed `T: Send`, moved out by the one thread that runs the job.
unsafe impl<T: Send> Send for Payload<T> {}

impl<T> Payload<T> {
    /// A method (not field access) so closures capture the whole wrapper.
    fn take(self) -> T {
        // SAFETY: `self.0` came from `Box::into_raw` in `Scope::wrap`, and `self` is
        // consumed here, so the box is rebuilt exactly once.
        *unsafe { Box::from_raw(self.0) }
    }
}

/// A fork-join scope, created by [`JobPool::scope`].
///
/// Jobs spawned on it may borrow anything that outlives the scope (`'env`),
/// exactly like [`std::thread::scope`]: the scope does not return until every
/// job spawned on it, directly or from another job, has finished.
///
/// Borrows of data that does not outlive the scope are rejected at compile time:
///
/// ```compile_fail
/// let pool = shoal_jobs::JobPool::new(2);
/// pool.scope(|s| {
///     let local = 5;
///     s.spawn(|_| println!("{local}")); // `local` dies before the scope ends
/// });
/// ```
pub struct Scope<'scope, 'env: 'scope> {
    shared: &'scope Shared,
    state: Arc<ScopeState>,
    /// Invariance over `'scope`, as in `std::thread::Scope`.
    _scope: PhantomData<&'scope mut &'scope ()>,
    _env: PhantomData<&'env mut &'env ()>,
}

impl<'scope, 'env> Scope<'scope, 'env> {
    /// Queues `f` to run on the pool. `f` gets the scope back so it can spawn
    /// more jobs that the same scope waits for.
    ///
    /// A panic in `f` is caught, the other jobs still run, and the panic is
    /// resumed on the thread that called [`JobPool::scope`].
    pub fn spawn<F>(&'scope self, f: F)
    where
        F: FnOnce(&'scope Scope<'scope, 'env>) + Send + 'scope,
    {
        let job = self.wrap(f);
        self.shared.push(std::iter::once(job));
    }

    /// Spawns `n` jobs that each call `f`, queued under a single lock.
    pub(crate) fn spawn_n<F>(&'scope self, n: usize, f: &'scope F)
    where
        F: Fn() + Sync,
    {
        self.shared.push((0..n).map(|_| self.wrap(move |_| f())));
    }

    /// Turns `f` into a queueable job that reports to this scope.
    fn wrap<F>(&'scope self, f: F) -> Job
    where
        F: FnOnce(&'scope Scope<'scope, 'env>) + Send + 'scope,
    {
        let state = Arc::clone(&self.state);
        state.pending.fetch_add(1, Ordering::Relaxed);
        let payload = Payload(Box::into_raw(Box::new((f, self))));
        let job = move || {
            let (f, scope) = payload.take();
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| f(scope))) {
                let mut slot = state.panic.lock().unwrap_or_else(PoisonError::into_inner);
                slot.get_or_insert(payload);
            }
            // Nothing borrowed from 'scope is used past this point: `f` was
            // consumed above, the job holds no reference, and `state` is reference counted.
            state.job_done();
        };
        let job: Box<dyn FnOnce() + Send + 'scope> = Box::new(job);
        // SAFETY: only the lifetime is erased. `JobPool::scope` waits until
        // `pending` drops to zero, which happens after this job ran (or after
        // its panic was caught), so everything it borrows from `'scope`
        // outlives its execution.
        unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + 'scope>, Job>(job) }
    }

    /// Runs queued jobs (any job of the pool, not only ours) until every job of
    /// this scope has finished; parks when there is nothing left to help with.
    fn wait(&self) {
        let me = self.shared.current_worker();
        let mut spins = 0u32;
        let mut idle_since: Option<Instant> = None;
        while self.state.pending.load(Ordering::Acquire) != 0 {
            if let Some(job) = self.shared.find_job(me) {
                job();
                spins = 0;
                idle_since = None;
                continue;
            }
            if spins < 64 {
                spins += 1;
                hint::spin_loop();
                continue;
            }
            let since = *idle_since.get_or_insert_with(Instant::now);
            if since.elapsed() < OWNER_SPIN {
                thread::yield_now();
            } else {
                // The last job unparks us. The timeout only lets a parked
                // owner come back to help if more work shows up meanwhile.
                thread::park_timeout(Duration::from_millis(1));
            }
        }
    }
}

impl JobPool {
    /// Runs `f` with a [`Scope`] on which jobs borrowing local data can be
    /// spawned, and returns once all of them have finished.
    ///
    /// The calling thread does not block: it runs `f`, then executes queued
    /// jobs until the scope's jobs are done. Scopes nest (a job may open its
    /// own scope) and may be opened from several threads at once.
    ///
    /// # Panics
    ///
    /// If `f` or any job panics, the panic is resumed here once every job has
    /// finished (a panic of `f` itself takes precedence over a job's).
    ///
    /// ```
    /// let pool = shoal_jobs::JobPool::new(4);
    /// let mut halves = [0u64; 2];
    /// let (lo, hi) = halves.split_at_mut(1);
    /// pool.scope(|s| {
    ///     s.spawn(|_| lo[0] = (0..1000).sum());
    ///     s.spawn(|_| hi[0] = (1000..2000).sum());
    /// });
    /// assert_eq!(halves[0] + halves[1], (0..2000).sum::<u64>());
    /// ```
    pub fn scope<'env, F, R>(&self, f: F) -> R
    where
        F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> R,
    {
        let scope = Scope {
            shared: self.shared(),
            state: Arc::new(ScopeState {
                pending: AtomicUsize::new(0),
                panic: Mutex::new(None),
                owner: thread::current(),
            }),
            _scope: PhantomData,
            _env: PhantomData,
        };
        let result = panic::catch_unwind(AssertUnwindSafe(|| f(&scope)));
        scope.wait();
        let job_panic = scope
            .state
            .panic
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match (result, job_panic) {
            (Err(payload), _) | (Ok(_), Some(payload)) => panic::resume_unwind(payload),
            (Ok(value), None) => value,
        }
    }
}
