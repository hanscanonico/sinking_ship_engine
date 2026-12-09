//! Data-parallel helpers whose results never depend on the thread count.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::JobPool;

/// A raw pointer that may cross threads. Every use hands disjoint indices to
/// different threads, which is what makes sharing it sound.
struct SendPtr<T>(*mut T);

// SAFETY: see the type docs; callers only touch disjoint elements, and the
// element type is `Send` at every use site.
unsafe impl<T: Send> Send for SendPtr<T> {}
// SAFETY: as above, the pointer is only used to reach disjoint elements.
unsafe impl<T: Send> Sync for SendPtr<T> {}

impl<T> SendPtr<T> {
    /// A method (not field access) so closures capture the whole wrapper.
    fn get(&self) -> *mut T {
        self.0
    }
}

/// Number of `grain`-sized chunks covering `len` items.
fn chunk_count(len: usize, grain: usize) -> usize {
    len.div_ceil(grain)
}

/// Item range of chunk `c`.
fn chunk_range(c: usize, len: usize, grain: usize) -> Range<usize> {
    let start = c * grain;
    start..(start + grain).min(len)
}

/// Stops other threads from claiming chunks once one chunk has panicked.
struct StopOnPanic<'a> {
    next: &'a AtomicUsize,
    chunks: usize,
}

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.next.store(self.chunks, Ordering::Relaxed);
        }
    }
}

impl JobPool {
    /// Calls `f(c)` once for every chunk index `c` in `0..chunks`, spread over
    /// the pool. Threads claim chunks from a shared counter, so load balances
    /// itself without one job per chunk.
    fn run_chunks<F>(&self, chunks: usize, f: F)
    where
        F: Fn(usize) + Sync,
    {
        let helpers = self.threads().min(chunks).saturating_sub(1);
        if helpers == 0 {
            (0..chunks).for_each(f);
            return;
        }
        let next = AtomicUsize::new(0);
        let work = || {
            let _stop = StopOnPanic {
                next: &next,
                chunks,
            };
            loop {
                let c = next.fetch_add(1, Ordering::Relaxed);
                if c >= chunks {
                    break;
                }
                f(c);
            }
        };
        self.scope(|s| {
            s.spawn_n(helpers, &work);
            work();
        });
    }

    /// Calls `f(i)` for every `i` in `range`, in parallel, in chunks of `grain` indices (0 is
    /// treated as 1): pick a grain whose work is well above a microsecond. Panics with `f`'s
    /// first panic once the other threads have stopped.
    /// ```
    /// use std::sync::atomic::{AtomicU64, Ordering};
    /// let pool = shoal_jobs::JobPool::new(4);
    /// let total = AtomicU64::new(0);
    /// pool.par_for(0..100, 8, |i| { total.fetch_add(i as u64, Ordering::Relaxed); });
    /// assert_eq!(total.into_inner(), 4950);
    /// ```
    pub fn par_for<F>(&self, range: Range<usize>, grain: usize, f: F)
    where
        F: Fn(usize) + Sync,
    {
        let grain = grain.max(1);
        let len = range.len();
        let start = range.start;
        self.run_chunks(chunk_count(len, grain), |c| {
            for i in chunk_range(c, len, grain) {
                f(start + i);
            }
        });
    }

    /// Maps `items` through `f` in parallel, `grain` items a chunk (0 is treated as 1):
    /// `out[i] == f(&items[i])` whatever the thread count. Panics with `f`'s first panic,
    /// leaking (not dropping) the results already computed.
    /// ```
    /// let pool = shoal_jobs::JobPool::new(3);
    /// let names = pool.par_map(&[3, 1, 2], 1, |n| "x".repeat(*n));
    /// assert_eq!(names, ["xxx", "x", "xx"]);
    /// ```
    pub fn par_map<T, U, F>(&self, items: &[T], grain: usize, f: F) -> Vec<U>
    where
        T: Sync,
        U: Send,
        F: Fn(&T) -> U + Sync,
    {
        let grain = grain.max(1);
        let len = items.len();
        let mut out: Vec<U> = Vec::with_capacity(len);
        let dst = SendPtr(out.as_mut_ptr());
        self.run_chunks(chunk_count(len, grain), |c| {
            for i in chunk_range(c, len, grain) {
                // SAFETY: `i < len <= capacity`, and each index belongs to
                // exactly one chunk, claimed by exactly one thread, so no two
                // writes touch the same slot.
                unsafe { dst.get().add(i).write(f(&items[i])) };
            }
        });
        // SAFETY: `run_chunks` returned normally, so every chunk ran to
        // completion and all `len` slots were initialised.
        unsafe { out.set_len(len) };
        out
    }

    /// Appends `n` items to `out` in parallel, places `r` written by `f(r)` in chunks of `grain`
    /// (0 is treated as 1): as `out.extend(f(0..n))` when items depend only on their places.
    /// Panics if `f(r)` yields under `r.len()` items or panics; `out` then keeps what it had.
    /// ```
    /// let pool = shoal_jobs::JobPool::new(4);
    /// let mut v = vec![7u32];
    /// pool.par_extend(&mut v, 5, 2, |r| r.map(|i| i as u32 * 10));
    /// assert_eq!(v, [7, 0, 10, 20, 30, 40]);
    /// ```
    pub fn par_extend<T, I, F>(&self, out: &mut Vec<T>, n: usize, grain: usize, f: F)
    where
        T: Send,
        I: Iterator<Item = T>,
        F: Fn(Range<usize>) -> I + Sync,
    {
        let grain = grain.max(1);
        out.reserve(n);
        let len = out.len();
        // SAFETY: `reserve` made room for `n` more past `len`.
        let base = SendPtr(unsafe { out.as_mut_ptr().add(len) });
        self.run_chunks(chunk_count(n, grain), |c| {
            let range = chunk_range(c, n, grain);
            let mut items = f(range.clone());
            for i in range {
                let item = items
                    .next()
                    .expect("par_extend: f(range) yields an item for every place of its range");
                // SAFETY: `i < n`, inside the reserved room, and each place belongs
                // to exactly one chunk, claimed by exactly one thread.
                unsafe { base.get().add(i).write(item) };
            }
        });
        // SAFETY: `run_chunks` returned normally, so every chunk ran to completion
        // and all `n` places past `len` were written.
        unsafe { out.set_len(len + n) };
    }

    /// Calls `f(chunk_index, chunk)` in parallel on consecutive chunks of `chunk_size` items
    /// (the last may be shorter; 0 is treated as 1), never cut by the thread count.
    /// ```
    /// let pool = shoal_jobs::JobPool::new(4);
    /// let mut v = vec![1u32; 10];
    /// pool.par_chunks_mut(&mut v, 3, |c, chunk| chunk.iter_mut().for_each(|x| *x += c as u32));
    /// assert_eq!(v, [1, 1, 1, 2, 2, 2, 3, 3, 3, 4]);
    /// ```
    pub fn par_chunks_mut<T, F>(&self, items: &mut [T], chunk_size: usize, f: F)
    where
        T: Send,
        F: Fn(usize, &mut [T]) + Sync,
    {
        let grain = chunk_size.max(1);
        let len = items.len();
        let base = SendPtr(items.as_mut_ptr());
        self.run_chunks(chunk_count(len, grain), |c| {
            let range = chunk_range(c, len, grain);
            // SAFETY: the range lies inside `items` (exclusively borrowed for
            // this call) and chunks are disjoint and each claimed once, so no
            // two live `&mut` slices overlap.
            let chunk =
                unsafe { std::slice::from_raw_parts_mut(base.get().add(range.start), range.len()) };
            f(c, chunk);
        });
    }
}
