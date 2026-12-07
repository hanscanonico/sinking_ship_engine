//! Work-stealing job system: fork-join over all cores with deterministic result ordering.
//!
//! Built for game ticks: a persistent [`JobPool`] whose workers park when idle,
//! scoped fork-join ([`JobPool::scope`]) that may borrow stack data, and data
//! parallel helpers ([`JobPool::par_for`], [`JobPool::par_map`],
//! [`JobPool::par_chunks_mut`]) whose results are laid out by index, so they are
//! identical for 1 or 20 threads.
//!
//! ```
//! use shoal_jobs::JobPool;
//!
//! let pool = JobPool::new(4);
//! let bots: Vec<u64> = (0..128).collect();
//! // Each bot "thinks" in parallel; the plans come back in bot order.
//! let plans = pool.par_map(&bots, 1, |id| id * 2 + 1);
//! assert_eq!(plans[5], 11);
//! ```
//!
//! [`Task`] is the other half: work begun on a thread of its own that runs across frames.
//!
//! Std only: no scheduler crates.

#![warn(missing_docs)]

mod par;
mod pool;
mod scope;
mod task;

pub use pool::{JobPool, Priority};
pub use scope::Scope;
pub use task::Task;
