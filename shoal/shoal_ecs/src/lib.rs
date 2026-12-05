//! Archetype ECS with parallel queries scheduled on shoal_jobs.
//!
//! - [`World`] owns entities ([`Entity`]: index + generation) and their
//!   components: any `'static + Send + Sync` type ([`Component`]).
//! - Entities with the same component set share an archetype table stored as
//!   columns (structure of arrays); adding/removing a component moves the
//!   entity to another table.
//! - [`World::query`] gives typed queries (`&T`, `&mut T`, `Option<&T>`,
//!   `Option<&mut T>`, [`Entity`], tuples) with [`Query::with`] /
//!   [`Query::without`] filters, iterated serially or in parallel on a
//!   [`shoal_jobs::JobPool`] ([`Query::par_for_each`]).
//! - [`Commands`] record structural changes during parallel work; they are
//!   applied in an order that does not depend on thread scheduling.
//!
//! Everything is deterministic: iteration visits archetypes in creation order
//! and rows in arrival order, entity ids are reused in a fixed order, and
//! parallel passes partition rows by a fixed grain.
//!
//! ```
//! use shoal_ecs::{Entity, World};
//! use shoal_jobs::JobPool;
//!
//! #[derive(Debug, PartialEq)]
//! struct Pos(f32, f32);
//! struct Vel(f32, f32);
//! struct Frozen;
//!
//! let pool = JobPool::new(4);
//! let mut world = World::new();
//! let a = world.spawn((Pos(0.0, 0.0), Vel(1.0, 0.5)));
//! let b = world.spawn((Pos(5.0, 5.0), Vel(1.0, 1.0), Frozen));
//!
//! world
//!     .query::<(&mut Pos, &Vel)>()
//!     .without::<Frozen>()
//!     .par_for_each(&pool, 256, |_, (p, v)| {
//!         p.0 += v.0;
//!         p.1 += v.1;
//!     });
//!
//! assert_eq!(world.get::<Pos>(a), Some(&Pos(1.0, 0.5)));
//! assert_eq!(world.get::<Pos>(b), Some(&Pos(5.0, 5.0)));
//! ```

#![warn(missing_docs)]

mod bundle;
mod commands;
mod component;
mod entity;
mod query;
mod storage;
mod world;

pub use bundle::Bundle;
pub use commands::Commands;
pub use component::Component;
pub use entity::Entity;
pub use query::{Query, QueryData, QueryIter, ReadOnlyQueryData};
pub use world::World;
