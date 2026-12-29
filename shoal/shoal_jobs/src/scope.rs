//! Scoped fork-join: jobs that may borrow from the caller's stack.

use shoal_os::thread::{self, Thread};
use shoal_os::time::{Duration, Instant};
use std::any::Any;
use std::hint;
use std::marker::PhantomData;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::pool::{Job, JobPool, Shared};

/// How long the waiting thread yields before it parks.
const OWNER_SPIN: Duration = Duration::from_micros(50);

/// Jobs hold an `Arc`, so the last decrement-and-unpark never touches memory the owner may free.
struct ScopeState {
    pending: AtomicUsize,
    /// The first job panic, rethrown by [`JobPool::scope`].
    panic: Mutex<Option<Box<dyn Any + Send + 'static>>>,
    owner: Thread,
}

impl ScopeState {
    fn job_done(&self) {
        if self.pending.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.owner.unpark();
        }
    }
}

/// Raw, not a reference: one would stay live past `job_done`, after which the owner may free it.
struct Payload<T>(*mut T);

// SAFETY: it owns a boxed `T: Send`, moved out by the one thread that runs the job.
unsafe impl<T: Send> Send for Payload<T> {}

impl<T> Payload<T> {
    /// A method (not field access) so closures capture the whole wrapper.
    fn take(self) -> T {
        // SAFETY: from `Box::into_raw` in `Scope::wrap`; `self` is consumed, so rebuilt once.
        *unsafe { Box::from_raw(self.0) }
    }
}

/// As [`std::thread::scope`]: borrows of data that does not outlive the scope are rejected.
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
    /// A panic in `f` is caught and resumed on the thread that called [`JobPool::scope`].
    pub fn spawn<F>(&'scope self, f: F)
    where
        F: FnOnce(&'scope Scope<'scope, 'env>) + Send + 'scope,
    {
        let job = self.wrap(f);
        self.shared.push(std::iter::once(job));
    }

    pub(crate) fn spawn_n<F>(&'scope self, n: usize, f: &'scope F)
    where
        F: Fn() + Sync,
    {
        self.shared.push((0..n).map(|_| self.wrap(move |_| f())));
    }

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
            // Nothing borrowed from 'scope is used past here; `state` is reference counted.
            state.job_done();
        };
        let job: Box<dyn FnOnce() + Send + 'scope> = Box::new(job);
        // SAFETY: lifetime erased only; `JobPool::scope` waits for `pending` 0, after this job ran.
        unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + 'scope>, Job>(job) }
    }

    /// Helps with any job of the pool, not only ours, until this scope's are done.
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
                // The last job unparks us; the timeout lets the owner help if more work shows up.
                thread::park_timeout(Duration::from_millis(1));
            }
        }
    }
}

impl JobPool {
    /// Scopes nest. Panics resume here once every job has finished, `f`'s before a job's.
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
