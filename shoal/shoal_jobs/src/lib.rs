//! Work-stealing jobs, std only; `par_*` results laid out by index, the same for 1 or 20 threads.
//! ```
//! use shoal_jobs::JobPool;
//!
//! let pool = JobPool::new(4);
//! let bots: Vec<u64> = (0..128).collect();
//! // Each bot "thinks" in parallel; the plans come back in bot order.
//! let plans = pool.par_map(&bots, 1, |id| id * 2 + 1);
//! assert_eq!(plans[5], 11);
//! ```

mod cores;
mod memory;
mod par;
mod pool;
mod scope;
mod task;

pub use cores::{behind_others, give_way, on_any_core};
pub use memory::memory_left;
pub use pool::{JobPool, Priority};
pub use scope::Scope;
pub use task::Task;
