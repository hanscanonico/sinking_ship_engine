//! `Mixer::render` neither allocates nor frees, whatever it does to its voices.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::Vec3;
use shoal_audio::{mixer, Bus, Clip, Listener, MixerConfig, Space, Spatial, VoiceParams};

struct Counting;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

fn watching() -> bool {
    WATCHING.try_with(|w| w.get()).unwrap_or(false)
}

// SAFETY: every call is passed on to the system allocator as it came; counting never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if watching() {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's layout, passed on unchanged.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if watching() {
            FREES.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's pointer and layout, passed on unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if watching() {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's pointer, layout and size, passed on unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn watched(f: impl FnOnce()) -> (usize, usize) {
    let (a, b) = (
        ALLOCS.load(Ordering::Relaxed),
        FREES.load(Ordering::Relaxed),
    );
    WATCHING.with(|w| w.set(true));
    f();
    WATCHING.with(|w| w.set(false));
    (
        ALLOCS.load(Ordering::Relaxed) - a,
        FREES.load(Ordering::Relaxed) - b,
    )
}

#[test]
fn the_callback_neither_allocates_nor_frees() {
    let rate = 48_000;
    let (mut ctl, mut mix) = mixer(MixerConfig {
        sample_rate: rate,
        max_voices: 16,
        command_capacity: 256,
    });
    let mut out = vec![0.0f32; 1024 * 2];
    mix.render(&mut out);

    for round in 0..20 {
        // Clips dropped at once: voices hold the last references, so ending one must not free.
        for i in 0..24 {
            let short: Vec<f32> = (0..300 + i * 40).map(|k| (k as f32 * 0.01).sin()).collect();
            let clip = Clip::from_interleaved(1 + i % 2, rate, &short, rate);
            let mut params = VoiceParams::on(if i % 3 == 0 { Bus::Music } else { Bus::Sfx })
                .priority(((i * 37) % 256) as u8)
                .pitch(0.7 + i as f32 * 0.05);
            if i % 4 == 0 {
                params = params
                    .at(Spatial::new(Vec3::new(i as f32, 0.0, -2.0), 1.0, 30.0))
                    .lowpass(800.0);
            }
            if i % 3 == 0 {
                params = params.send(0.8).duck(0.5);
            }
            if i % 5 == 0 {
                params = params.looping().fade_in(0.01);
            }
            let id = ctl.play(&clip, params);
            if i % 6 == 0 {
                ctl.stop(id, 0.005);
            }
            ctl.set_gain(id, 0.5, 0.01);
            ctl.set_pitch(id, 1.1);
            ctl.set_position(id, Vec3::new(-1.0, 0.0, 0.0));
        }
        ctl.set_listener(Listener {
            position: Vec3::new(round as f32, 0.0, 0.0),
            ..Listener::default()
        });
        ctl.set_listener_lowpass(Some(500.0 + round as f32));
        ctl.set_bus_volume(Bus::Sfx, 0.9, 0.05);
        let space = Space {
            level: 0.5,
            decay: 0.5 + round as f32 * 0.2,
            ..Space::OPEN
        };
        ctl.set_space(space, 0.01 * (round % 3) as f32);
        if round % 7 == 6 {
            ctl.stop_bus(None, 0.0);
        }
        let (allocs, frees) = watched(|| {
            for _ in 0..8 {
                mix.render(&mut out);
            }
        });
        assert_eq!(
            (allocs, frees),
            (0, 0),
            "round {round}: the callback allocated {allocs} and freed {frees} times"
        );
        ctl.update();
    }
    let stats = ctl.stats();
    assert!(
        stats.stolen > 0 && stats.refused > 0,
        "the rounds exercised stealing: {stats:?}"
    );
}
