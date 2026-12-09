//! Work-stealing job system for game ticks, std only: a [`JobPool`] whose workers park when
//! idle, scoped fork-join ([`JobPool::scope`]) and `par_*` helpers whose results are laid out by
//! index, identical for 1 or 20 threads. [`Task`] runs work across frames.
//! ```
//! use shoal_jobs::JobPool;
//!
//! let pool = JobPool::new(4);
//! let bots: Vec<u64> = (0..128).collect();
//! // Each bot "thinks" in parallel; the plans come back in bot order.
//! let plans = pool.par_map(&bots, 1, |id| id * 2 + 1);
//! assert_eq!(plans[5], 11);
//! ```

#![warn(missing_docs)]

mod par;
mod pool;
mod scope;
mod task;

pub use pool::{JobPool, Priority};
pub use scope::Scope;
pub use task::Task;
