# Shoal

The engine under *Last One Dry*. Each crate has a narrow contract; engine crates never depend on `game/*`.

## shoal_jobs

Work-stealing thread pool for game ticks, std only.

```rust
let pool = shoal_jobs::JobPool::new(20);          // or JobPool::default()
let plans = pool.par_map(&bots, 1, |bot| think(bot)); // plans[i] belongs to bots[i]
pool.par_for(0..n, 64, |i| update(i));
pool.par_chunks_mut(&mut grid, 4096, |chunk_index, cells| relax(chunk_index, cells));
pool.scope(|s| {
    s.spawn(|_| physics(&mut a));   // jobs may borrow stack data
    s.spawn(|_| audio(&mut b));
});                                   // returns when every job is done
```

- `JobPool::new(n)`: `n - 1` persistent workers **plus the calling thread**, which runs jobs while it waits instead of blocking (`new(1)` runs everything on the caller). Workers spin ~50 µs when idle, then park on a condvar: an idle game burns no CPU.
- One `Mutex<VecDeque>` per worker (owner LIFO, thieves FIFO with `try_lock`), an injector for outside threads, a single `queued` counter idle threads poll instead of locking every deque, and batched pushes.
- `par_*` helpers spawn at most `threads - 1` helper jobs that claim `grain`-sized chunks from a shared counter, and write results by index: **output never depends on the thread count**.
- A panic in any job is resumed on the caller after the other jobs finish; the pool stays usable.
- Benchmark: `cargo run -p shoal_jobs --release --example bots` (128 bots × ~0.2 ms of A* per tick, plus fork-join overhead).

## shoal_ecs

Archetype ECS with deterministic, parallel queries on `shoal_jobs`.

```rust
let mut world = shoal_ecs::World::new();
let e = world.spawn((Pos(0.0, 0.0), Vel(1.0, 0.0)));
world.insert(e, Frozen);                       // moves e to another archetype
world.query::<(&mut Pos, &Vel)>()
    .without::<Frozen>()
    .par_for_each(&pool, 1024, |entity, (p, v)| p.0 += v.0);
let mut cmds = world.query::<(Entity, &Health)>()
    .par_for_each_with_commands(&pool, 256, |e, (_, hp), cmds| if hp.0 <= 0 { cmds.despawn(e) });
cmds.apply(&mut world);                        // same order whatever the thread count
```

- `Entity` = index + generation; any `'static + Send + Sync` type is a component; tuples of up to 12 are bundles.
- Archetype tables store one type-erased column per component (SoA). `insert` / `remove` move the entity between tables (cached edges).
- Queries: `&T`, `&mut T`, `Option<&T>`, `Option<&mut T>`, `Entity` and tuples, with `.with::<T>()` / `.without::<T>()`. `world.query` borrows the world mutably; `world.query_ref` takes read-only queries through `&World` so they coexist with `world.get` (e.g. bots reading each other in parallel).
- Aliasing (`(&mut A, &A)`, `(&mut A, &mut A)`, `(Option<&mut A>, &A)`, …) panics when the query is created.
- Determinism: archetypes iterate in creation order, rows in arrival order (spawn order; despawn is an ordered remove that keeps the others' order), freed ids are reused LIFO, parallel chunks depend only on the grain, and parallel `Commands` are concatenated in chunk order.
- Benchmark: `cargo run -p shoal_ecs --release --example pos_vel` (100k Position/Velocity, serial vs parallel).

## shoal_ui

Immediate-mode 2D UI drawn over the tonemapped frame through `Renderer::render_with` /
`capture_with`: text (ab_glyph, GPOS kerning, wrapping, shadows, outlines) from an on-demand
glyph atlas, rounded panels, images and nine-slices, clips and layers in one draw per image,
and menu widgets (button, slider, toggle, list) with keyboard/pad focus. Details and the demo's
command: [`shoal_ui/README.md`](shoal_ui/README.md).
