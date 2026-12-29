//! Threads on web workers: a worker is slow to come up, so one that is done takes the next thread.

use std::any::Any;
use std::collections::VecDeque;
use std::io;
use std::marker::PhantomData;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

pub use std::thread::{current, panicking, park, park_timeout, sleep, yield_now, Thread, ThreadId};

use super::js;

pub type Result<T> = std::result::Result<T, Box<dyn Any + Send + 'static>>;

type Work = Box<dyn FnOnce() + Send + 'static>;

pub(super) static CORES: AtomicUsize = AtomicUsize::new(4);

struct Workers {
    waiting: VecDeque<Work>,
    idle: usize,
    /// Asked of the page and not up yet.
    coming: usize,
}

static WORKERS: Mutex<Workers> = Mutex::new(Workers {
    waiting: VecDeque::new(),
    idle: 0,
    coming: 0,
});
static WORK: Condvar = Condvar::new();

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn hand_out(work: Work) {
    let mut workers = held(&WORKERS);
    workers.waiting.push_back(work);
    let short = workers.waiting.len() > workers.idle + workers.coming;
    workers.coming += usize::from(short);
    drop(workers);
    if short {
        js::more_workers();
    } else {
        WORK.notify_one();
    }
}

/// So many workers are on their way before any is asked for.
pub(super) fn expect(workers: usize) {
    held(&WORKERS).coming += workers;
}

/// A worker's whole life.
pub fn serve() -> ! {
    held(&WORKERS).coming -= 1;
    loop {
        let mut workers = held(&WORKERS);
        let work = loop {
            if let Some(work) = workers.waiting.pop_front() {
                break work;
            }
            workers.idle += 1;
            workers = WORK.wait(workers).unwrap_or_else(PoisonError::into_inner);
            workers.idle -= 1;
        };
        drop(workers);
        work();
    }
}

pub fn available_parallelism() -> io::Result<NonZeroUsize> {
    NonZeroUsize::new(CORES.load(Ordering::Relaxed))
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Where a thread leaves what it made.
struct Left<T> {
    made: Mutex<Option<T>>,
    done: Condvar,
    finished: AtomicBool,
}

impl<T> Left<T> {
    fn new() -> Arc<Left<T>> {
        Arc::new(Left {
            made: Mutex::new(None),
            done: Condvar::new(),
            finished: AtomicBool::new(false),
        })
    }

    fn leave(&self, made: T) {
        *held(&self.made) = Some(made);
        self.finished.store(true, Ordering::Release);
        self.done.notify_all();
    }

    fn wait(&self) -> T {
        let mut made = held(&self.made);
        loop {
            if let Some(made) = made.take() {
                return made;
            }
            made = self.done.wait(made).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub struct JoinHandle<T>(Arc<Left<T>>);

impl<T> JoinHandle<T> {
    /// Never an error: a panic ends the whole game here.
    pub fn join(self) -> Result<T> {
        Ok(self.0.wait())
    }

    pub fn is_finished(&self) -> bool {
        self.0.finished.load(Ordering::Acquire)
    }
}

/// Names are not kept: a worker is a thread after a thread.
#[derive(Debug, Default)]
pub struct Builder;

impl Builder {
    pub fn new() -> Builder {
        Builder
    }

    pub fn name(self, _name: String) -> Builder {
        self
    }

    pub fn spawn<F, T>(self, work: F) -> io::Result<JoinHandle<T>>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let left = Left::new();
        let theirs = Arc::clone(&left);
        hand_out(Box::new(move || theirs.leave(work())));
        Ok(JoinHandle(left))
    }

    pub fn spawn_scoped<'scope, 'env, F, T>(
        self,
        scope: &'scope Scope<'scope, 'env>,
        work: F,
    ) -> io::Result<ScopedJoinHandle<'scope, T>>
    where
        F: FnOnce() -> T + Send + 'scope,
        T: Send + 'scope,
    {
        Ok(scope.spawn(work))
    }
}

pub fn spawn<F, T>(work: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let left = Left::new();
    let theirs = Arc::clone(&left);
    hand_out(Box::new(move || theirs.leave(work())));
    JoinHandle(left)
}

#[derive(Default)]
struct Running {
    threads: Mutex<usize>,
    none: Condvar,
}

/// As [`std::thread::Scope`].
pub struct Scope<'scope, 'env: 'scope> {
    running: Arc<Running>,
    scope: PhantomData<&'scope mut &'scope ()>,
    env: PhantomData<&'env mut &'env ()>,
}

pub struct ScopedJoinHandle<'scope, T> {
    left: Arc<Left<T>>,
    scope: PhantomData<&'scope mut &'scope ()>,
}

impl<T> ScopedJoinHandle<'_, T> {
    pub fn join(self) -> Result<T> {
        Ok(self.left.wait())
    }

    pub fn is_finished(&self) -> bool {
        self.left.finished.load(Ordering::Acquire)
    }
}

impl<'scope> Scope<'scope, '_> {
    pub fn spawn<F, T>(&'scope self, work: F) -> ScopedJoinHandle<'scope, T>
    where
        F: FnOnce() -> T + Send + 'scope,
        T: Send + 'scope,
    {
        *held(&self.running.threads) += 1;
        let left = Left::new();
        let (theirs, running) = (Arc::clone(&left), Arc::clone(&self.running));
        let work: Box<dyn FnOnce() + Send + 'scope> = Box::new(move || {
            theirs.leave(work());
            // What is left may borrow: let go before the scope is told it is over.
            drop(theirs);
            *held(&running.threads) -= 1;
            running.none.notify_all();
        });
        // SAFETY: only the lifetime changes, and `scope` returns after every thread of it is over.
        let work = unsafe {
            std::mem::transmute::<Box<dyn FnOnce() + Send + 'scope>, Box<dyn FnOnce() + Send>>(work)
        };
        hand_out(work);
        ScopedJoinHandle {
            left,
            scope: PhantomData,
        }
    }
}

/// As [`std::thread::scope`]: over once its threads are.
pub fn scope<'env, F, T>(work: F) -> T
where
    F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
{
    let scope = Scope {
        running: Arc::default(),
        scope: PhantomData,
        env: PhantomData,
    };
    let made = work(&scope);
    let mut threads = held(&scope.running.threads);
    while *threads > 0 {
        threads = (scope.running.none.wait(threads)).unwrap_or_else(PoisonError::into_inner);
    }
    drop(threads);
    made
}
