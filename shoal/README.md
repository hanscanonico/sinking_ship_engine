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

- `JobPool::new(n)`: `n - 1` persistent workers **plus the calling thread**, which runs jobs while it waits instead of blocking (`new(1)` runs everything on the caller). Workers spin ~50 µs when idle, then park, each on a flag of its own, and a push wakes as many as it queued jobs without taking a lock (ADR 0102): an idle game burns no CPU.
- One `Mutex<VecDeque>` per worker (owner LIFO, thieves FIFO with `try_lock`), an injector for outside threads, a single `queued` counter idle threads poll instead of locking every deque, and batched pushes.
- `par_*` helpers spawn at most `threads - 1` helper jobs that claim `grain`-sized chunks from a shared counter, and write results by index: **output never depends on the thread count**.
- A panic in any job is resumed on the caller after the other jobs finish; the pool stays usable.
- Benchmark: `cargo run -p shoal_jobs --release --example bots` (128 bots × ~0.2 ms of A* per tick, plus fork-join overhead); `--example tail` times the fork-join whose workers were asleep, its worst rounds counted.

## shoal_audio

Sounds, a mixer on the audio callback, buses, 3D voices; output through `cpal` (WASAPI on Windows) or a silent backend.

```rust
let mut audio = AudioEngine::new(EngineConfig::default()); // a device; silent with none, or SHOAL_AUDIO=silent
let thud = audio.load("assets/audio/brawl/impact_0.wav")?;  // decoded once, resampled to the device rate
audio.set_listener(Listener { position, forward, up });
let v = audio.play(&thud, VoiceParams::on(Bus::Sfx).pitch(0.9).priority(120)
    .at(Spatial::new(at, 4.0, 40.0)));                       // full within 4 m, silent past 40 m
audio.set_listener_lowpass(Some(500.0));                     // under water: every positional voice muffled
audio.set_bus_volume(Bus::Music, 0.5, 1.5);                  // ramps over 1.5 s
audio.stop(v, 0.2);
audio.update();                                              // once a frame: frees the clips of ended voices
```

- `Clip`: WAV (`hound`) and Ogg Vorbis (`lewton`) decoded to f32 at load, cubic-resampled to the mixer's rate.
- Voices: gain (ramped), pitch, pan, loop, start offset, fade in, stop with a fade-out, a per-voice one-pole low-pass, a priority. Buses `Master`, `Music`, `Sfx`, `Ambience`, `Ui`. When every voice is busy a new one replaces the lowest-priority voice of no higher priority (one fading out first, then the oldest), or is refused.
- 3D: a listener (position, forward, up); a positional voice is full within `near`, falls off as `near / d`, fades to silence over the last eighth before `far`, pans by constant power (unity at the centre) and goes through the listener-wide low-pass.
- The callback never allocates, frees or locks: commands come through a bounded `std::sync::mpsc::sync_channel` drained with `try_recv` into voice slots allocated up front, and an ended voice sends its `Clip` back so the buffer is freed on the game's thread. `tests/no_alloc.rs` holds it to zero allocations and frees with a counting allocator. Gains, fades and filters update every 128 frames and ramp linearly in between.
- `mixer(config)` gives the `Controller`/`Mixer` pair without a device: `Mixer::render` pulls samples directly, which is how the mixer is tested.
- Examples: `cargo run -p shoal_audio --example play -- assets/audio/brawl/impact_0.wav`, `--example orbit` (a loop circling the listener, under water for a second), `--release --example bench` (µs per 10 ms buffer with 1–256 voices).

## shoal_ui

Immediate-mode 2D UI drawn over the tonemapped frame through `Renderer::render_with` /
`capture_with`: text (ab_glyph, GPOS kerning, wrapping, shadows, outlines) from an on-demand
glyph atlas, rounded panels, images and nine-slices, clips and layers in one draw per image,
and menu widgets (button, slider, toggle, list) with keyboard/pad focus. Details and the demo's
command: [`shoal_ui/README.md`](shoal_ui/README.md).
