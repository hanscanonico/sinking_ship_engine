//! Deferred structural changes.

use std::fmt;

use crate::bundle::Bundle;
use crate::component::Component;
use crate::entity::Entity;
use crate::world::World;

type Command = Box<dyn FnOnce(&mut World) + Send + 'static>;

/// A buffer of structural changes (spawn, despawn, insert, remove) recorded
/// while the world is borrowed, e.g. during a parallel query, and applied
/// later, in recording order, by [`Commands::apply`].
///
/// A `Commands` is a plain owned list (`Send`, not shared between threads):
/// parallel code gives each chunk its own buffer and concatenates them in
/// chunk order, as [`crate::Query::par_for_each_with_commands`] does, so the
/// applied order never depends on thread scheduling. For the same reason
/// [`Commands::spawn`] returns no [`Entity`]: ids are allocated at apply time,
/// in order.
///
/// Commands aimed at an entity that is dead by the time they apply do nothing.
#[derive(Default)]
pub struct Commands {
    commands: Vec<Command>,
}

impl Commands {
    /// An empty buffer (allocates nothing until the first command).
    pub fn new() -> Self {
        Commands {
            commands: Vec::new(),
        }
    }

    /// Records [`World::spawn`] of `bundle`.
    pub fn spawn<B: Bundle>(&mut self, bundle: B) {
        self.add(move |world| {
            world.spawn(bundle);
        });
    }

    /// Records [`World::despawn`] of `entity`.
    pub fn despawn(&mut self, entity: Entity) {
        self.add(move |world| {
            world.despawn(entity);
        });
    }

    /// Records [`World::insert`] of `component` on `entity`.
    pub fn insert<T: Component>(&mut self, entity: Entity, component: T) {
        self.add(move |world| {
            world.insert(entity, component);
        });
    }

    /// Records [`World::remove`] of the `T` component of `entity` (the removed
    /// value is dropped).
    pub fn remove<T: Component>(&mut self, entity: Entity) {
        self.add(move |world| {
            world.remove::<T>(entity);
        });
    }

    /// Records an arbitrary change.
    pub fn add<F>(&mut self, command: F)
    where
        F: FnOnce(&mut World) + Send + 'static,
    {
        self.commands.push(Box::new(command));
    }

    /// Moves all commands of `other` to the end of `self`, leaving `other` empty.
    pub fn append(&mut self, other: &mut Commands) {
        self.commands.append(&mut other.commands);
    }

    /// Number of recorded commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// `true` if no command is recorded.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Applies every command to `world` in recording order and empties the buffer.
    pub fn apply(&mut self, world: &mut World) {
        for command in self.commands.drain(..) {
            command(world);
        }
    }
}

impl fmt::Debug for Commands {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Commands")
            .field("len", &self.commands.len())
            .finish()
    }
}
