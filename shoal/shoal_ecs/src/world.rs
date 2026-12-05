//! The world: entities, archetype tables and structural changes.

use std::any::{type_name, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::mem::ManuallyDrop;
use std::ptr;

use crate::bundle::Bundle;
use crate::component::{Component, ComponentId, Components};
use crate::entity::{Entities, Entity, Location};
use crate::query::{Query, QueryData, ReadOnlyQueryData};
use crate::storage::Archetype;

/// Where a bundle type's components go: its archetype and, for each tuple
/// field, the column index in that archetype.
struct BundleInfo {
    archetype: usize,
    columns: Box<[usize]>,
}

/// Owns every entity and component.
///
/// Entities with the same set of component types share an archetype table
/// with one column per component (structure of arrays). Iteration order is
/// deterministic: archetypes in creation order, and within an archetype the
/// order in which entities arrived there (spawn order, or the order they were
/// moved in by [`World::insert`] / [`World::remove`]). Removing an entity
/// keeps the order of the others (ordered remove, `O(rows after it)`).
///
/// ```
/// use shoal_ecs::World;
///
/// struct Pos(f32);
/// struct Vel(f32);
///
/// let mut world = World::new();
/// let e = world.spawn((Pos(0.0), Vel(2.0)));
/// world.query::<(&mut Pos, &Vel)>().for_each(|_, (p, v)| p.0 += v.0);
/// assert_eq!(world.get::<Pos>(e).unwrap().0, 2.0);
/// ```
pub struct World {
    pub(crate) entities: Entities,
    pub(crate) components: Components,
    pub(crate) archetypes: Vec<Archetype>,
    archetype_index: HashMap<Box<[ComponentId]>, usize>,
    bundles: HashMap<TypeId, BundleInfo>,
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("World")
            .field("entities", &self.len())
            .field("archetypes", &self.archetypes.len())
            .finish()
    }
}

impl World {
    /// An empty world.
    pub fn new() -> Self {
        let mut world = World {
            entities: Entities::default(),
            components: Components::default(),
            archetypes: Vec::new(),
            archetype_index: HashMap::new(),
            bundles: HashMap::new(),
        };
        world.archetype_for(Box::new([])); // archetype 0: no components
        world
    }

    /// Number of live entities.
    pub fn len(&self) -> usize {
        self.entities.alive()
    }

    /// `true` if there is no live entity.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Number of archetype tables created so far (they are never freed).
    pub fn archetype_count(&self) -> usize {
        self.archetypes.len()
    }

    /// `true` if `entity` has not been despawned.
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.entities.location(entity).is_some()
    }

    /// Creates an entity with the components of `bundle` (a tuple).
    ///
    /// # Panics
    ///
    /// If the bundle contains the same component type twice.
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> Entity {
        let type_id = TypeId::of::<B>();
        if !self.bundles.contains_key(&type_id) {
            let info = self.bundle_info::<B>();
            self.bundles.insert(type_id, info);
        }
        let info = &self.bundles[&type_id];
        let archetype = &mut self.archetypes[info.archetype];
        // Reserve everything first so nothing below can fail halfway.
        archetype.entities.reserve(1);
        for &c in info.columns.iter() {
            archetype.columns[c].reserve(1);
        }
        let row = archetype.len();
        let entity = self.entities.alloc(Location {
            archetype: info.archetype,
            row,
        });
        archetype.entities.push(entity);
        let columns = &info.columns;
        // SAFETY: `take` passes each component of the bundle once with its
        // index in `register` order; `columns[i]` is the column of exactly
        // that component type in this archetype, so `push` copies a valid
        // value of the column's type, which the bundle then forgets.
        unsafe { bundle.take(&mut |i, src| archetype.columns[columns[i]].push(src)) };
        entity
    }

    fn bundle_info<B: Bundle>(&mut self) -> BundleInfo {
        let mut ids = Vec::new();
        B::register(&mut self.components, &mut ids);
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        if let Some(w) = sorted.windows(2).find(|w| w[0] == w[1]) {
            panic!(
                "bundle {} contains the component {} twice",
                type_name::<B>(),
                self.components.info(w[0]).name
            );
        }
        let archetype = self.archetype_for(sorted.into_boxed_slice());
        let table = &self.archetypes[archetype];
        let columns = ids
            .iter()
            .map(|&id| {
                table
                    .column_index(id)
                    .expect("bundle archetype has every bundle column")
            })
            .collect();
        BundleInfo { archetype, columns }
    }

    /// The archetype for exactly this sorted set of components, created on first use.
    fn archetype_for(&mut self, ids: Box<[ComponentId]>) -> usize {
        if let Some(&a) = self.archetype_index.get(&ids) {
            return a;
        }
        let a = self.archetypes.len();
        self.archetypes
            .push(Archetype::new(ids.clone(), &self.components));
        self.archetype_index.insert(ids, a);
        a
    }

    fn archetype_with(&mut self, from: usize, id: ComponentId) -> usize {
        if let Some(&a) = self.archetypes[from].add_edges.get(&id) {
            return a;
        }
        let mut ids = self.archetypes[from].ids.to_vec();
        let at = ids
            .binary_search(&id)
            .expect_err("component not present yet");
        ids.insert(at, id);
        let to = self.archetype_for(ids.into_boxed_slice());
        self.archetypes[from].add_edges.insert(id, to);
        self.archetypes[to].remove_edges.insert(id, from);
        to
    }

    fn archetype_without(&mut self, from: usize, id: ComponentId) -> usize {
        if let Some(&a) = self.archetypes[from].remove_edges.get(&id) {
            return a;
        }
        let mut ids = self.archetypes[from].ids.to_vec();
        ids.retain(|&c| c != id);
        let to = self.archetype_for(ids.into_boxed_slice());
        self.archetypes[from].remove_edges.insert(id, to);
        self.archetypes[to].add_edges.insert(id, from);
        to
    }

    /// Removes the entity and drops its components. Returns `false` if it was
    /// already dead. Later entities of its archetype keep their order.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        let Some(loc) = self.entities.location(entity) else {
            return false;
        };
        let table = &mut self.archetypes[loc.archetype];
        for column in table.columns.iter_mut() {
            column.reserve(1);
        }
        for column in table.columns.iter_mut() {
            // SAFETY: `loc.row` is this entity's row, `< len` of every column.
            unsafe { column.remove_to_spare(loc.row) };
        }
        table.entities.remove(loc.row);
        for (offset, moved) in table.entities[loc.row..].iter().enumerate() {
            self.entities.set_location(
                moved.index(),
                Location {
                    archetype: loc.archetype,
                    row: loc.row + offset,
                },
            );
        }
        self.entities.free(entity);
        // The world is consistent again; only now run user destructors, so a
        // panicking `Drop` leaks the remaining values instead of corrupting tables.
        for column in table.columns.iter_mut() {
            // SAFETY: each column just had `remove_to_spare` with nothing in between.
            unsafe { column.drop_removed() };
        }
        true
    }

    /// Moves `entity` from its archetype to `to`, keeping the order of the
    /// rows it leaves. Components missing from `to` (at most one) are left in
    /// the source column's spare slot, whose pointer is returned: the caller
    /// must read or drop it before touching that column again.
    fn move_entity(&mut self, entity: Entity, loc: Location, to: usize) -> Option<*mut u8> {
        let [src, dst] = self
            .archetypes
            .get_disjoint_mut([loc.archetype, to])
            .expect("source and target archetypes differ");
        dst.entities.reserve(1);
        for column in dst.columns.iter_mut() {
            column.reserve(1);
        }
        for (s, id) in src.ids.iter().enumerate() {
            if !dst.has(*id) {
                src.columns[s].reserve(1); // spare slot for the left-behind value
            }
        }
        let row = loc.row;
        let mut removed = None;
        for (s, id) in src.ids.iter().enumerate() {
            let column = &mut src.columns[s];
            match dst.column_index(*id) {
                // SAFETY: same component type on both sides, `row < len`;
                // the value is copied into `dst` and then treated as moved in `src`.
                Some(d) => unsafe {
                    dst.columns[d].push(column.at(row));
                    column.remove_moved(row);
                },
                // SAFETY: `row < len`; the caller consumes the spare value.
                None => removed = Some(unsafe { column.remove_to_spare(row) }),
            }
        }
        src.entities.remove(row);
        for (offset, moved) in src.entities[row..].iter().enumerate() {
            self.entities.set_location(
                moved.index(),
                Location {
                    archetype: loc.archetype,
                    row: row + offset,
                },
            );
        }
        let dst_row = dst.entities.len();
        dst.entities.push(entity);
        self.entities.set_location(
            entity.index(),
            Location {
                archetype: to,
                row: dst_row,
            },
        );
        removed
    }

    /// Adds `component` to `entity`, replacing (and dropping) any previous
    /// value of the same type. Adding a new type moves the entity to the end
    /// of another archetype. Returns `false` (and drops `component`) if the
    /// entity is dead.
    ///
    /// A tuple is stored as a single component here; use [`World::spawn`] for bundles.
    pub fn insert<T: Component>(&mut self, entity: Entity, component: T) -> bool {
        let Some(loc) = self.entities.location(entity) else {
            return false;
        };
        let id = self.components.register::<T>();
        if let Some(c) = self.archetypes[loc.archetype].column_index(id) {
            // SAFETY: column `c` stores `T`, and `loc.row` is a live row.
            let slot = unsafe { self.archetypes[loc.archetype].columns[c].at(loc.row) }.cast::<T>();
            // SAFETY: `slot` points to a valid `T` we have exclusive access to
            // (`&mut self`); `replace` leaves it valid before the old value is dropped.
            drop(unsafe { ptr::replace(slot, component) });
            return true;
        }
        let to = self.archetype_with(loc.archetype, id);
        let c = self.archetypes[to]
            .column_index(id)
            .expect("target archetype has the new component");
        self.archetypes[to].columns[c].reserve(1);
        let removed = self.move_entity(entity, loc, to);
        debug_assert!(removed.is_none());
        let component = ManuallyDrop::new(component);
        // SAFETY: column `c` of `to` stores `T`; the value is moved bitwise
        // and `ManuallyDrop` keeps it from being dropped here.
        unsafe { self.archetypes[to].columns[c].push(ptr::from_ref::<T>(&component).cast()) };
        true
    }

    /// Removes the `T` component of `entity` and returns it, moving the entity
    /// to the end of another archetype. `None` if the entity is dead or has no `T`.
    pub fn remove<T: Component>(&mut self, entity: Entity) -> Option<T> {
        let loc = self.entities.location(entity)?;
        let id = self.components.id::<T>()?;
        if !self.archetypes[loc.archetype].has(id) {
            return None;
        }
        let to = self.archetype_without(loc.archetype, id);
        let removed = self
            .move_entity(entity, loc, to)
            .expect("the removed component is left behind");
        // SAFETY: the only component missing from `to` is `T`, so `removed`
        // points to the entity's `T`, moved out of its column and owned by us.
        Some(unsafe { removed.cast::<T>().read() })
    }

    /// The `T` component of `entity`, if it is alive and has one.
    pub fn get<T: Component>(&self, entity: Entity) -> Option<&T> {
        let loc = self.entities.location(entity)?;
        let table = &self.archetypes[loc.archetype];
        let c = table.column_index(self.components.id::<T>()?)?;
        // SAFETY: column `c` stores `T` and `loc.row` is a live row; the
        // borrow of `self` keeps it from being moved or mutated.
        Some(unsafe { &*table.columns[c].at(loc.row).cast::<T>() })
    }

    /// Mutable access to the `T` component of `entity`.
    pub fn get_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        let loc = self.entities.location(entity)?;
        let table = &self.archetypes[loc.archetype];
        let c = table.column_index(self.components.id::<T>()?)?;
        // SAFETY: as in `get`, and `&mut self` makes this the only reference.
        Some(unsafe { &mut *table.columns[c].at(loc.row).cast::<T>() })
    }

    /// `true` if `entity` is alive and has a `T`.
    pub fn has<T: Component>(&self, entity: Entity) -> bool {
        self.get::<T>(entity).is_some()
    }

    /// A query over every entity that has the components named by `Q`, e.g.
    /// `world.query::<(Entity, &mut Pos, &Vel, Option<&Tag>)>()`.
    ///
    /// # Panics
    ///
    /// If `Q` accesses a component mutably and also accesses it again
    /// (`(&mut A, &A)`, `(&mut A, &mut A)`, `(Option<&mut A>, &A)`, ...).
    pub fn query<Q: QueryData>(&mut self) -> Query<'_, Q> {
        Query::new(self)
    }

    /// A read-only query through a shared borrow, so several can coexist with
    /// each other and with [`World::get`] (e.g. bots reading other entities
    /// while iterating in parallel). Mutable access does not compile:
    ///
    /// ```compile_fail
    /// let world = shoal_ecs::World::new();
    /// world.query_ref::<&mut u32>();
    /// ```
    pub fn query_ref<Q: ReadOnlyQueryData>(&self) -> Query<'_, Q> {
        Query::new(self)
    }
}
