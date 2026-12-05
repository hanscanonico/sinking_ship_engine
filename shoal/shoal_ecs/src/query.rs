//! Typed queries over archetype tables, serial and parallel.

use std::any::{type_name, TypeId};
use std::marker::PhantomData;

use shoal_jobs::JobPool;

use crate::commands::Commands;
use crate::component::{Component, ComponentId, Components};
use crate::entity::Entity;
use crate::storage::Archetype;
use crate::world::World;

/// One component access of a query, used to reject aliasing at creation.
#[doc(hidden)]
pub struct Access {
    type_id: TypeId,
    name: &'static str,
    mutable: bool,
}

impl Access {
    fn of<T: 'static>(mutable: bool) -> Self {
        Access {
            type_id: TypeId::of::<T>(),
            name: type_name::<T>(),
            mutable,
        }
    }
}

/// What a query fetches per entity. Implemented for:
///
/// - `&T` and `&mut T`: entities must have a `T`;
/// - `Option<&T>` and `Option<&mut T>`: `T` is optional;
/// - [`Entity`]: the entity's handle;
/// - tuples of the above, up to 12 elements.
///
/// # Safety
///
/// Implemented by this crate only (its methods use crate-private types).
/// Items must only reach component storage the `access` list declares, and
/// only through component types (`Send + Sync`), so the conflict check and
/// row-disjoint chunks make parallel iteration sound.
pub unsafe trait QueryData {
    /// The value handed out per entity, borrowing the world for `'a`.
    type Item<'a>;
    #[doc(hidden)]
    type State: Copy + Send + Sync;
    #[doc(hidden)]
    type Fetch: Copy;
    #[doc(hidden)]
    fn init(components: &Components) -> Self::State;
    #[doc(hidden)]
    fn access(out: &mut Vec<Access>);
    #[doc(hidden)]
    fn matches(state: &Self::State, archetype: &Archetype) -> bool;
    /// # Safety
    ///
    /// `archetype` must match (`matches` returned true).
    #[doc(hidden)]
    unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch;
    /// # Safety
    ///
    /// `row` is a live row of the fetched archetype, not handed out elsewhere
    /// for the lifetime `'a` if the item is mutable, and the archetype is not
    /// structurally changed during `'a`.
    #[doc(hidden)]
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a>;
}

/// A [`QueryData`] that only reads, usable through [`World::query_ref`].
///
/// # Safety
///
/// Implementors never hand out mutable access.
pub unsafe trait ReadOnlyQueryData: QueryData {}

fn column<T>(state: Option<ComponentId>, archetype: &Archetype) -> Option<*mut T> {
    state
        .and_then(|id| archetype.column_ptr(id))
        .map(|p| p.cast::<T>())
}

// SAFETY: reads only column `T`, declared as a shared access.
unsafe impl<T: Component> QueryData for &T {
    type Item<'a> = &'a T;
    type State = Option<ComponentId>;
    type Fetch = *const T;
    fn init(components: &Components) -> Self::State {
        components.id::<T>()
    }
    fn access(out: &mut Vec<Access>) {
        out.push(Access::of::<T>(false));
    }
    fn matches(state: &Self::State, archetype: &Archetype) -> bool {
        state.is_some_and(|id| archetype.has(id))
    }
    unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch {
        column::<T>(*state, archetype).expect("matched archetype has the column")
    }
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
        // SAFETY: `row` is live in this column (caller contract) and no
        // mutable access to this column exists (conflict check).
        unsafe { &*fetch.add(row) }
    }
}
// SAFETY: shared access only.
unsafe impl<T: Component> ReadOnlyQueryData for &T {}

// SAFETY: writes only column `T`, declared as a mutable access.
unsafe impl<T: Component> QueryData for &mut T {
    type Item<'a> = &'a mut T;
    type State = Option<ComponentId>;
    type Fetch = *mut T;
    fn init(components: &Components) -> Self::State {
        components.id::<T>()
    }
    fn access(out: &mut Vec<Access>) {
        out.push(Access::of::<T>(true));
    }
    fn matches(state: &Self::State, archetype: &Archetype) -> bool {
        state.is_some_and(|id| archetype.has(id))
    }
    unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch {
        column::<T>(*state, archetype).expect("matched archetype has the column")
    }
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
        // SAFETY: `row` is live and handed out once (caller contract); the
        // conflict check guarantees no other access to this column.
        unsafe { &mut *fetch.add(row) }
    }
}

// SAFETY: reads only column `T` when present, declared as a shared access.
unsafe impl<T: Component> QueryData for Option<&T> {
    type Item<'a> = Option<&'a T>;
    type State = Option<ComponentId>;
    type Fetch = Option<*const T>;
    fn init(components: &Components) -> Self::State {
        components.id::<T>()
    }
    fn access(out: &mut Vec<Access>) {
        out.push(Access::of::<T>(false));
    }
    fn matches(_: &Self::State, _: &Archetype) -> bool {
        true
    }
    unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch {
        column::<T>(*state, archetype).map(<*mut T>::cast_const)
    }
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
        // SAFETY: as for `&T`.
        fetch.map(|p| unsafe { &*p.add(row) })
    }
}
// SAFETY: shared access only.
unsafe impl<T: Component> ReadOnlyQueryData for Option<&T> {}

// SAFETY: writes only column `T` when present, declared as a mutable access.
unsafe impl<T: Component> QueryData for Option<&mut T> {
    type Item<'a> = Option<&'a mut T>;
    type State = Option<ComponentId>;
    type Fetch = Option<*mut T>;
    fn init(components: &Components) -> Self::State {
        components.id::<T>()
    }
    fn access(out: &mut Vec<Access>) {
        out.push(Access::of::<T>(true));
    }
    fn matches(_: &Self::State, _: &Archetype) -> bool {
        true
    }
    unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch {
        column::<T>(*state, archetype)
    }
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
        // SAFETY: as for `&mut T`.
        fetch.map(|p| unsafe { &mut *p.add(row) })
    }
}

// SAFETY: reads the archetype's entity list, which no query mutates.
unsafe impl QueryData for Entity {
    type Item<'a> = Entity;
    type State = ();
    type Fetch = *const Entity;
    fn init(_: &Components) -> Self::State {}
    fn access(_: &mut Vec<Access>) {}
    fn matches(_: &Self::State, _: &Archetype) -> bool {
        true
    }
    unsafe fn fetch(_: &Self::State, archetype: &Archetype) -> Self::Fetch {
        archetype.entities.as_ptr()
    }
    unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
        // SAFETY: `row < len` of the entity list (caller contract).
        unsafe { *fetch.add(row) }
    }
}
// SAFETY: read only.
unsafe impl ReadOnlyQueryData for Entity {}

macro_rules! tuple_query {
    ($($name:ident $idx:tt),*) => {
        // SAFETY: the tuple accesses exactly the union of its elements' accesses.
        #[allow(unused_variables, unused_unsafe, clippy::unused_unit)] // for `()`
        unsafe impl<$($name: QueryData),*> QueryData for ($($name,)*) {
            type Item<'a> = ($($name::Item<'a>,)*);
            type State = ($($name::State,)*);
            type Fetch = ($($name::Fetch,)*);
            fn init(components: &Components) -> Self::State {
                ($($name::init(components),)*)
            }
            fn access(out: &mut Vec<Access>) {
                $($name::access(out);)*
            }
            fn matches(state: &Self::State, archetype: &Archetype) -> bool {
                true $(&& $name::matches(&state.$idx, archetype))*
            }
            unsafe fn fetch(state: &Self::State, archetype: &Archetype) -> Self::Fetch {
                // SAFETY: the tuple matches only if every element matches.
                unsafe { ($($name::fetch(&state.$idx, archetype),)*) }
            }
            unsafe fn item<'a>(fetch: Self::Fetch, row: usize) -> Self::Item<'a> {
                // SAFETY: forwarded caller contract; elements touch distinct
                // columns or only share reads (conflict check).
                unsafe { ($($name::item(fetch.$idx, row),)*) }
            }
        }
        // SAFETY: every element is read-only.
        unsafe impl<$($name: ReadOnlyQueryData),*> ReadOnlyQueryData for ($($name,)*) {}
    };
}

tuple_query!();
tuple_query!(A 0);
tuple_query!(A 0, B 1);
tuple_query!(A 0, B 1, C 2);
tuple_query!(A 0, B 1, C 2, D 3);
tuple_query!(A 0, B 1, C 2, D 3, E 4);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
tuple_query!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

/// Panics if `Q` would alias a component mutably.
fn check_access<Q: QueryData>() {
    let mut accesses = Vec::new();
    Q::access(&mut accesses);
    for (i, a) in accesses.iter().enumerate() {
        for b in &accesses[i + 1..] {
            if a.type_id == b.type_id && (a.mutable || b.mutable) {
                panic!(
                    "query {} accesses component {} more than once with at least one mutable access",
                    type_name::<Q>(),
                    a.name
                );
            }
        }
    }
}

/// A query over the entities whose components match `Q`, created by
/// [`World::query`] or [`World::query_ref`].
///
/// Iteration order is deterministic: matching archetypes in creation order,
/// rows in archetype order. Items borrow the query, so they cannot outlive it:
///
/// ```compile_fail
/// # use shoal_ecs::World;
/// let mut world = World::new();
/// world.spawn((1u32,));
/// let first = world.query::<&mut u32>().iter().next(); // temporary query dropped
/// *first.unwrap() += 1;
/// ```
///
/// and a mutable query borrows the world exclusively:
///
/// ```compile_fail
/// # use shoal_ecs::World;
/// let mut world = World::new();
/// let mut a = world.query::<&mut u32>();
/// let mut b = world.query::<&mut u32>(); // second mutable borrow of `world`
/// a.for_each(|_, _| {});
/// ```
pub struct Query<'w, Q: QueryData> {
    world: &'w World,
    archetypes: Vec<usize>,
    state: Q::State,
    _q: PhantomData<fn() -> Q>,
}

impl<'w, Q: QueryData> Query<'w, Q> {
    /// Callers must hold `&mut World` if `Q` is not read-only (enforced by
    /// `World::query` / `World::query_ref`).
    pub(crate) fn new(world: &'w World) -> Self {
        check_access::<Q>();
        let state = Q::init(&world.components);
        let archetypes = world
            .archetypes
            .iter()
            .enumerate()
            .filter(|(_, a)| Q::matches(&state, a))
            .map(|(i, _)| i)
            .collect();
        Query {
            world,
            archetypes,
            state,
            _q: PhantomData,
        }
    }

    /// Keeps only entities that also have a `T` (without fetching it).
    pub fn with<T: Component>(mut self) -> Self {
        match self.world.components.id::<T>() {
            Some(id) => self
                .archetypes
                .retain(|&a| self.world.archetypes[a].has(id)),
            None => self.archetypes.clear(),
        }
        self
    }

    /// Keeps only entities that do not have a `T`.
    pub fn without<T: Component>(mut self) -> Self {
        if let Some(id) = self.world.components.id::<T>() {
            self.archetypes
                .retain(|&a| !self.world.archetypes[a].has(id));
        }
        self
    }

    /// Number of matching entities.
    pub fn count(&self) -> usize {
        self.archetypes
            .iter()
            .map(|&a| self.world.archetypes[a].len())
            .sum()
    }

    /// Iterates over the items in deterministic order.
    pub fn iter(&mut self) -> QueryIter<'_, Q> {
        QueryIter {
            world: self.world,
            archetypes: &self.archetypes,
            state: self.state,
            next: 0,
            fetch: None,
            row: 0,
            len: 0,
        }
    }

    /// Calls `f(entity, item)` for every match, in order. Faster than
    /// [`Query::iter`] for tight loops (one inner loop per archetype).
    pub fn for_each<F>(&mut self, mut f: F)
    where
        F: for<'a> FnMut(Entity, Q::Item<'a>),
    {
        for &a in &self.archetypes {
            let table = &self.world.archetypes[a];
            // SAFETY: `a` matched at creation and archetypes are never
            // changed structurally while the query borrows the world.
            let fetch = unsafe { Q::fetch(&self.state, table) };
            let entities = table.entities.as_ptr();
            for row in 0..table.len() {
                // SAFETY: `row < len`; each live row is handed out once, and
                // the items cannot escape this call (`&mut self` + higher-ranked `f`).
                unsafe { f(*entities.add(row), Q::item(fetch, row)) };
            }
        }
    }

    /// Cuts the matches into chunks of at most `grain` rows (never spanning
    /// two archetypes), in iteration order.
    fn plan(&self, grain: usize) -> Plan<Q> {
        let grain = grain.max(1);
        let mut fetches = Vec::new();
        let mut chunks = Vec::new();
        for &a in &self.archetypes {
            let table = &self.world.archetypes[a];
            if table.len() == 0 {
                continue;
            }
            // SAFETY: `a` matched at creation; see `for_each`.
            fetches.push((
                unsafe { Q::fetch(&self.state, table) },
                table.entities.as_ptr(),
            ));
            let mut start = 0;
            while start < table.len() {
                let end = (start + grain).min(table.len());
                chunks.push(Chunk {
                    fetch: fetches.len() - 1,
                    start,
                    end,
                });
                start = end;
            }
        }
        Plan { fetches, chunks }
    }

    /// Calls `f(entity, item)` for every match, spread over `pool`.
    ///
    /// Matches are cut into chunks of `grain` rows within each archetype (0 is
    /// treated as 1); threads claim whole chunks. Each entity is visited
    /// exactly once; `f` must not depend on visit order across entities.
    ///
    /// # Panics
    ///
    /// Resumes the first panic of `f`.
    ///
    /// ```
    /// use shoal_ecs::World;
    /// use shoal_jobs::JobPool;
    ///
    /// struct Pos(f32);
    /// struct Vel(f32);
    ///
    /// let pool = JobPool::new(4);
    /// let mut world = World::new();
    /// for i in 0..1000 {
    ///     world.spawn((Pos(0.0), Vel(i as f32)));
    /// }
    /// world.query::<(&mut Pos, &Vel)>().par_for_each(&pool, 64, |_, (p, v)| p.0 += v.0);
    /// let total: f32 = world.query::<&Pos>().iter().map(|p| p.0).sum();
    /// assert_eq!(total, 499_500.0);
    /// ```
    pub fn par_for_each<F>(&mut self, pool: &JobPool, grain: usize, f: F)
    where
        F: for<'a> Fn(Entity, Q::Item<'a>) + Sync,
    {
        let plan = self.plan(grain);
        pool.par_for(0..plan.chunks.len(), 1, |c| {
            // SAFETY: `par_for` runs each chunk index exactly once.
            unsafe { plan.run(c, &f) }
        });
    }

    /// Like [`Query::par_for_each`], with a [`Commands`] buffer to record
    /// structural changes (spawn, despawn, insert, remove) during the
    /// parallel pass. Returns the commands of all chunks concatenated in
    /// chunk order, i.e. exactly the order a serial loop would have issued
    /// them, whatever the thread count; apply them with [`Commands::apply`].
    ///
    /// ```
    /// use shoal_ecs::{Entity, World};
    /// use shoal_jobs::JobPool;
    ///
    /// struct Health(i32);
    ///
    /// let pool = JobPool::new(4);
    /// let mut world = World::new();
    /// for hp in [5, -1, 3, 0] {
    ///     world.spawn((Health(hp),));
    /// }
    /// let mut commands = world
    ///     .query::<&Health>()
    ///     .par_for_each_with_commands(&pool, 1, |e, hp, cmds| {
    ///         if hp.0 <= 0 {
    ///             cmds.despawn(e);
    ///         }
    ///     });
    /// commands.apply(&mut world);
    /// assert_eq!(world.len(), 2);
    /// ```
    pub fn par_for_each_with_commands<F>(&mut self, pool: &JobPool, grain: usize, f: F) -> Commands
    where
        F: for<'a> Fn(Entity, Q::Item<'a>, &mut Commands) + Sync,
    {
        let plan = self.plan(grain);
        let mut buffers: Vec<Commands> = (0..plan.chunks.len()).map(|_| Commands::new()).collect();
        pool.par_chunks_mut(&mut buffers, 1, |c, buffer| {
            let commands = &mut buffer[0];
            // SAFETY: `par_chunks_mut` hands out each chunk index exactly once.
            unsafe { plan.run(c, |e, item| f(e, item, commands)) }
        });
        let mut all = Commands::new();
        for mut buffer in buffers {
            all.append(&mut buffer);
        }
        all
    }
}

impl<Q: QueryData> std::fmt::Debug for Query<'_, Q> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Query")
            .field("query", &type_name::<Q>())
            .field("archetypes", &self.archetypes.len())
            .finish()
    }
}

struct Chunk {
    fetch: usize,
    start: usize,
    end: usize,
}

/// Pre-fetched column pointers and the chunk partition of one parallel pass.
struct Plan<Q: QueryData> {
    fetches: Vec<(Q::Fetch, *const Entity)>,
    chunks: Vec<Chunk>,
}

// SAFETY: a plan is shared by the threads of one parallel pass. Chunks
// partition the rows, so distinct chunks never touch the same component
// value; `check_access` rules out aliasing inside a row; component types are
// `Send + Sync`, so handing out `&T` / `&mut T` on another thread is fine; and
// the query's world borrow keeps the tables alive and unchanged meanwhile.
unsafe impl<Q: QueryData> Sync for Plan<Q> {}

impl<Q: QueryData> Plan<Q> {
    /// Visits the rows of chunk `c`.
    ///
    /// # Safety
    ///
    /// Each chunk index is run at most once per plan.
    unsafe fn run<'a>(&self, c: usize, mut f: impl FnMut(Entity, Q::Item<'a>)) {
        let chunk = &self.chunks[c];
        let (fetch, entities) = self.fetches[chunk.fetch];
        for row in chunk.start..chunk.end {
            // SAFETY: `row < len` of this archetype; the chunk (hence row) is
            // visited once, so mutable items are unique.
            unsafe { f(*entities.add(row), Q::item(fetch, row)) };
        }
    }
}

/// Iterator returned by [`Query::iter`].
pub struct QueryIter<'q, Q: QueryData> {
    world: &'q World,
    archetypes: &'q [usize],
    state: Q::State,
    next: usize,
    fetch: Option<Q::Fetch>,
    row: usize,
    len: usize,
}

impl<'q, Q: QueryData> Iterator for QueryIter<'q, Q> {
    type Item = Q::Item<'q>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.row < self.len {
                if let Some(fetch) = self.fetch {
                    let row = self.row;
                    self.row += 1;
                    // SAFETY: each live row is yielded once and the iterator
                    // borrows the query (hence the world) for `'q`.
                    return Some(unsafe { Q::item(fetch, row) });
                }
            }
            let &a = self.archetypes.get(self.next)?;
            self.next += 1;
            let table = &self.world.archetypes[a];
            // SAFETY: `a` matched at query creation.
            self.fetch = Some(unsafe { Q::fetch(&self.state, table) });
            self.row = 0;
            self.len = table.len();
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rest: usize = self.archetypes[self.next..]
            .iter()
            .map(|&a| self.world.archetypes[a].len())
            .sum();
        let n = self.len - self.row + rest;
        (n, Some(n))
    }
}

impl<Q: QueryData> ExactSizeIterator for QueryIter<'_, Q> {}
